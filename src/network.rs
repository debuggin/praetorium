//! Where praetorium listens: on this machine alone, or on all its addresses, for the devices that have the key.
//!
//! What comes to 127.0.0.1 or ::1 on loopback comes from the machine itself. Every other connection counts as another device: it
//! needs the key, and it is cut when the key changes or when only Loopback is left.

use crate::https::Https;
use crate::run;
use crate::settings::{self, Listen, Settings};
use axum::extract::connect_info::Connected;
use axum::serve::{IncomingStream, Listener};
use serde_json::{Value, json};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinSet;

const HERE: Ipv4Addr = Ipv4Addr::LOCALHOST;
/// Without those that are easily taken for another when a key is typed.
const SIGNS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
const KEY: usize = 16;

/// The setting as it stands, and the key.
pub struct Network {
    pub port: u16,
    pub(crate) local: IpAddr,
    pub(crate) https: Option<Arc<Https>>,
    pub(crate) lan_https: Option<Arc<Https>>,
    pub(crate) published: Vec<Ipv4Addr>,
    data: PathBuf,
    now: Mutex<Now>,
    /// Held while the setting or the key changes, so that two pages do it one after the other.
    changing: Mutex<()>,
    cut: watch::Sender<()>,
    orders: mpsc::Sender<Order>,
}

struct Now {
    listen: Listen,
    key: Option<String>,
    opened: Opened,
}

struct Opened {
    v4: bool,
    v6: bool,
    wrong: Option<String>,
}

type Order = (Listen, oneshot::Sender<Result<Opened, String>>);

/// Takes in the connections, wherever it listens at the moment.
pub struct Door {
    port: u16,
    all: Ipv4Addr,
    gateway: Option<IpAddr>,
    // Docker's forwarded loopback port (or the separate address used by tests) stays open across switches.
    separate: Option<TcpListener>,
    v4: Option<TcpListener>,
    v6: Option<TcpListener>,
    https: Option<Arc<Https>>,
    lan_https: Option<Arc<Https>>,
    handshakes: JoinSet<Option<(Line, Ends)>>,
    cut: watch::Sender<()>,
    orders: mpsc::Receiver<Order>,
}

/// In the program, `all` is the wildcard and we listen on both families. Tests may restrict it to one IPv4 address.
pub async fn open(data: &Path, port: Option<u16>, settings: &Settings, all: Ipv4Addr) -> Result<(Door, Arc<Network>), String> {
    // Docker forwards the host's 127.0.0.1 to a separate port. Even the gateway needs a key on the LAN port.
    let published = std::env::var("PRAETORIUM_PUBLISH").ok();
    let port = port.or_else(|| published.as_ref().map(|_| settings::PORT));
    let gateway = if published.is_some() {
        Some(
            ("praetorium-host", 0)
                .to_socket_addrs()
                .map_err(|e| e.to_string())?
                .find(|a| a.is_ipv4())
                .ok_or("No Docker gateway")?
                .ip(),
        )
    } else {
        None
    };
    let published = published
        .unwrap_or_default()
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<Vec<Ipv4Addr>, _>>()
        .map_err(|e| e.to_string())?;
    let mut port_number = port.unwrap_or(settings::PORT);
    let mut here = if gateway.is_some() {
        let local = docker_loopback(port_number).ok_or("No port left for Docker loopback")?;
        Some(TcpListener::bind((all, local)).await.map_err(|e| e.to_string())?)
    } else if port.is_none() || port_number == 0 || !all.is_unspecified() {
        let listener = local_port(port_number, port.is_none()).map_err(|e| format!("port {port_number}: {e}"))?;
        port_number = listener.local_addr().map_err(|e| e.to_string())?.port();
        Some(listener)
    } else {
        None
    };
    let port = port_number;
    let separate = if gateway.is_some() || !all.is_unspecified() { here.take() } else { None };
    let (ordering, orders) = mpsc::channel(1);
    let cut = watch::Sender::new(());
    let listen = settings.network;
    let tls = |name: &str| Arc::new(Https::new(settings, name));
    let lan_https = settings.lan_domain.as_deref().map(tls);
    let https = match settings.domain.as_deref() {
        Some(name) => Some(tls(name)),
        None if lan_https.is_none() && (settings.certificate.is_some() || settings.key.is_some()) => Some(tls("")),
        None => None,
    };
    let mut door = Door {
        port,
        all,
        gateway,
        separate,
        v4: here,
        v6: None,
        https: https.clone(),
        lan_https: lan_https.clone(),
        handshakes: JoinSet::new(),
        cut: cut.clone(),
        orders,
    };
    let opened = door.turn(Listen::Loopback).map_err(|why| format!("port {port}: {why}"))?;
    let local = if opened.v4 { IpAddr::V4(HERE) } else { IpAddr::V6(Ipv6Addr::LOCALHOST) };
    let key =
        std::fs::read_to_string(key_file(data)).ok().filter(|key| key.len() == KEY && key.bytes().all(|b| SIGNS.contains(&b)));
    let network = Network {
        port,
        local,
        https,
        lan_https,
        published,
        data: data.into(),
        now: Mutex::new(Now { listen: Listen::Loopback, key, opened }),
        changing: Mutex::new(()),
        cut,
        orders: ordering,
    };
    if listen == Listen::All {
        let opened = match network.need_key() {
            Ok(()) => door.turn(listen),
            Err(why) => Err(why),
        };
        network.became(listen, opened);
    }
    Ok((door, Arc::new(network)))
}

/// On a bridge, run.sh forwards the host's loopback port to this separate listener.
pub(crate) fn docker_loopback(port: u16) -> Option<u16> {
    port.checked_add(1)
}

fn key_file(data: &Path) -> PathBuf {
    data.join("network-key")
}

impl Network {
    /// Changes where it listens, at once, and keeps that for the next start. It waits for the door and the disk, so it
    /// is called beside the threads that serve the pages.
    pub fn set(&self, listen: Listen) {
        let _one = self.changing.lock().unwrap();
        let turned = self.turn(listen);
        let opened = turned.is_ok();
        self.became(listen, turned);
        if opened && let Err(why) = settings::keep_listen(&self.data, listen) {
            self.now.lock().unwrap().opened.wrong = Some(format!("This is not saved for the next start. {why}"));
        }
    }

    fn turn(&self, listen: Listen) -> Result<Opened, String> {
        if listen == Listen::All {
            self.need_key()?;
        }
        let (done, heard) = oneshot::channel();
        self.orders.blocking_send((listen, done)).map_err(|e| e.to_string())?;
        heard.blocking_recv().map_err(|e| e.to_string())?
    }

    fn became(&self, listen: Listen, turned: Result<Opened, String>) {
        let mut now = self.now.lock().unwrap();
        match turned {
            Ok(opened) => {
                now.listen = listen;
                now.opened = opened;
            }
            Err(why) => now.opened.wrong = Some(format!("{listen:?} could not be opened: {why}")),
        }
    }

    /// The address for this machine itself, and why it isn't the domain that is set.
    pub fn address(&self) -> (String, Option<String>) {
        let plain = || format!("http://{}", SocketAddr::new(self.local, self.port));
        match self.https.as_ref().map(|https| (https.acceptor(), https)) {
            Some((Ok(_), https)) => (format!("https://{}", https.authority(self.port)), None),
            Some((Err(why), _)) => (plain(), Some(why)),
            None => (plain(), None),
        }
    }

    pub fn wrong(&self) -> Option<String> {
        self.now.lock().unwrap().opened.wrong.clone()
    }

    pub(crate) fn key(&self) -> Option<String> {
        self.now.lock().unwrap().key.clone()
    }

    fn need_key(&self) -> Result<(), String> {
        if self.now.lock().unwrap().key.is_none() { self.new_key() } else { Ok(()) }
    }

    fn new_key(&self) -> Result<(), String> {
        let mut bytes = [0u8; KEY];
        getrandom::fill(&mut bytes).map_err(|e| format!("no random number from the system: {e}"))?;
        let key: String = bytes.iter().map(|byte| char::from(SIGNS[usize::from(byte % 32)])).collect();
        let file = key_file(&self.data);
        run::keep(&file, key.as_bytes()).map_err(|e| format!("{}: {e}", file.display()))?;
        self.now.lock().unwrap().key = Some(key);
        Ok(())
    }

    /// Makes a new key and cuts who came with the old one.
    pub fn forget(&self) -> Result<(), String> {
        let _one = self.changing.lock().unwrap();
        self.new_key()?;
        self.cut.send_replace(());
        Ok(())
    }

    /// Whether this is the key. How long the answer takes does not tell how much of it was right.
    pub fn opens(&self, given: &str) -> bool {
        let now = self.now.lock().unwrap();
        let Some(key) = &now.key else { return false };
        key.len() == given.len() && key.bytes().zip(given.bytes()).fold(0, |differs, (a, b)| differs | (a ^ b)) == 0
    }

    /// What the page at the machine itself shows. It holds the key, so nobody else is told.
    pub fn told(&self) -> Value {
        let (listen, mut wrong, key, v4, v6) = {
            let now = self.now.lock().unwrap();
            (now.listen, now.opened.wrong.clone(), now.key.clone(), now.opened.v4, now.opened.v6)
        };
        let mut report = |why: String| {
            wrong = Some(match wrong.take() {
                Some(first) => format!("{first} {why}"),
                None => why,
            });
        };
        if let Some(https) = &self.https
            && let Err(why) = https.acceptor()
        {
            report(why);
        }
        let key = key.filter(|_| listen == Listen::All);
        if let Some(https) = &self.lan_https {
            let mut links = Vec::new();
            if let Err(why) = https.acceptor() {
                report(format!("lan_domain: {why}"));
            } else if let Some(key) = key {
                let url = format!("https://{}/?key={key}", https.authority(self.port));
                links.push(json!({"address": https.domain, "qr": drawn(&url), "url": url}));
            }
            return json!({"listen": listen, "wrong": wrong, "links": links});
        }
        let Some(key) = key else {
            return json!({"listen": listen, "wrong": wrong, "links": []});
        };
        let places = if self.published.is_empty() {
            addresses(v4, v6)
        } else {
            Ok(self.published.iter().copied().map(IpAddr::V4).collect())
        };
        let (addresses, none) = match places {
            Ok(found) if found.is_empty() => (found, Some("This machine is in no network.".to_string())),
            Ok(found) => (found, None),
            Err(why) => (Vec::new(), Some(why)),
        };
        let link = |address: &IpAddr| {
            let url = format!("http://{}/?key={key}", SocketAddr::new(*address, self.port));
            json!({"address": address, "qr": drawn(&url), "url": url})
        };
        json!({"listen": listen, "wrong": wrong.or(none), "links": addresses.iter().map(link).collect::<Vec<_>>()})
    }
}

impl Door {
    fn turn(&mut self, listen: Listen) -> Result<Opened, String> {
        let all = listen == Listen::All;
        if !all {
            self.cut.send_replace(());
        }
        if self.separate.is_some() {
            if all {
                switch(&mut self.v4, (self.all, self.port).into()).map_err(|e| e.to_string())?;
            } else {
                self.v4 = None;
            }
            return Ok(Opened { v4: true, v6: false, wrong: None });
        }
        let v4 = switch(&mut self.v4, (if all { self.all } else { HERE }, self.port).into());
        let v6 = switch(&mut self.v6, (if all { Ipv6Addr::UNSPECIFIED } else { Ipv6Addr::LOCALHOST }, self.port).into());
        let wrong = match (&v4, &v6) {
            (Ok(()), Ok(())) => None,
            (Err(e), Ok(())) => Some(format!("IPv4 {listen:?} is unavailable. {e}")),
            (Ok(()), Err(e)) => Some(format!("IPv6 {listen:?} is unavailable. {e}")),
            (Err(a), Err(b)) => return Err(format!("IPv4: {a}. IPv6: {b}")),
        };
        Ok(Opened { v4: v4.is_ok(), v6: v6.is_ok(), wrong })
    }
}

// A wildcard may not share its port with the loopback listener. Existing connections survive the switch.
fn switch(slot: &mut Option<TcpListener>, target: SocketAddr) -> io::Result<()> {
    let before = slot.as_ref().and_then(|listener| listener.local_addr().ok());
    if before == Some(target) {
        return Ok(());
    }
    *slot = None;
    match bind(target) {
        Ok(listener) => {
            *slot = Some(listener);
            Ok(())
        }
        Err(e) => {
            // Never reopen the wildcard when the user chose Loopback.
            if let Some(local) = before.filter(|a| a.ip().is_loopback()) {
                *slot = Some(bind(local)?);
            }
            Err(e)
        }
    }
}

fn local_port(port: u16, fallback: bool) -> io::Result<TcpListener> {
    match bind((HERE, port).into()) {
        Err(_) if fallback => bind((HERE, 0).into()),
        result => result,
    }
}

fn socket(address: SocketAddr) -> io::Result<TcpSocket> {
    let socket = if address.is_ipv6() {
        let socket = TcpSocket::new_v6()?;
        socket2::SockRef::from(&socket).set_only_v6(true)?;
        socket
    } else {
        TcpSocket::new_v4()?
    };
    // The connections already accepted on this port survive a switch.
    #[cfg(not(windows))]
    socket.set_reuseaddr(true)?;
    Ok(socket)
}

fn bind(address: SocketAddr) -> io::Result<TcpListener> {
    reserve(address)?.listen(1024)
}

fn reserve(address: SocketAddr) -> io::Result<TcpSocket> {
    let listener = socket(address)?;
    // On macOS and Windows an existing exact listener can keep taking connections beside a wildcard.
    if address.ip().is_unspecified() {
        check_addresses(address)?;
    }
    listener.bind(address)?;
    // Windows and macOS let a loopback listener take precedence over an existing wildcard. Check that
    // bind too, without ever listening on the network, before accepting local connections.
    #[cfg(any(windows, target_os = "macos"))]
    if address.ip().is_loopback() {
        let port = listener.local_addr()?.port();
        let any = if address.is_ipv6() { (Ipv6Addr::UNSPECIFIED, port).into() } else { (Ipv4Addr::UNSPECIFIED, port).into() };
        socket(any)?.bind(any)?;
    }
    Ok(listener)
}

fn check_addresses(any: SocketAddr) -> io::Result<()> {
    let networks = sysinfo::Networks::new_with_refreshed_list().map_err(io::Error::other)?;
    let addresses = networks.values().flat_map(|network| network.ip_networks()).map(|ip| ip.addr);
    // On Windows sysinfo omits the loopback interface.
    for ip in addresses.chain([IpAddr::V4(HERE), IpAddr::V6(Ipv6Addr::LOCALHOST)]) {
        if ip.is_ipv4() != any.is_ipv4() || ip.is_unspecified() {
            continue;
        }
        // sysinfo drops the interface scope needed to bind link-local IPv6 addresses.
        if matches!(ip, IpAddr::V6(v6) if v6.is_unicast_link_local()) {
            continue;
        }
        let local = SocketAddr::new(ip, any.port());
        match socket(local)?.bind(local) {
            Ok(()) => (),
            // An address can disappear between reading the interfaces and binding.
            Err(e) if e.kind() == io::ErrorKind::AddrNotAvailable => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

async fn next(listener: &mut Option<TcpListener>) -> (TcpStream, SocketAddr) {
    match listener {
        Some(listener) => Listener::accept(listener).await,
        None => std::future::pending().await,
    }
}

impl Listener for Door {
    type Io = Line;
    type Addr = Ends;

    async fn accept(&mut self) -> (Line, Ends) {
        loop {
            let (stream, peer) = tokio::select! {
                Some((listen, done)) = self.orders.recv() => {
                    let _ = done.send(self.turn(listen));
                    continue;
                }
                ready = self.handshakes.join_next(), if !self.handshakes.is_empty() => {
                    if let Some(Ok(Some(line))) = ready {
                        return line;
                    }
                    continue;
                }
                came = next(&mut self.separate) => came,
                came = next(&mut self.v4) => came,
                came = next(&mut self.v6) => came,
            };
            // One that is gone already has no address any more.
            let Ok(at) = stream.local_addr() else { continue };
            let here = match self.gateway {
                Some(ip) if at.port() != self.port => {
                    if peer.ip() != ip && !peer.ip().is_loopback() {
                        continue;
                    }
                    true
                }
                Some(_) => false,
                None => (at.ip() == HERE || at.ip() == Ipv6Addr::LOCALHOST) && peer.ip().is_loopback(),
            };
            let mut ends = Ends { here, at, tls: false };
            let cut: Option<Cut> = (!ends.here()).then(|| {
                let mut cut = self.cut.subscribe();
                Box::pin(async move { drop(cut.changed().await) }) as Cut
            });
            let https = if here { &self.https } else { &self.lan_https };
            let Some(https) = https.clone() else {
                return (Line { stream: Box::new(stream), cut }, ends);
            };
            // A browser can open a socket long before using it. Don't make other connections or the switch wait.
            self.handshakes.spawn(async move {
                let connect = async {
                    // Locally we take both. A TLS handshake starts with record type 22.
                    if here {
                        let mut first = [0];
                        if stream.peek(&mut first).await.ok()? == 0 {
                            return None;
                        }
                        if first[0] != 22 {
                            return Some((Line { stream: Box::new(stream), cut }, ends));
                        }
                    }
                    let acceptor = tokio::task::spawn_blocking(move || https.acceptor()).await.ok()?.ok()?;
                    let stream = acceptor.accept(stream).await.ok()?;
                    ends.tls = true;
                    Some((Line { stream: Box::new(stream), cut }, ends))
                };
                tokio::time::timeout(std::time::Duration::from_secs(10), connect).await.ok()?
            });
        }
    }

    fn local_addr(&self) -> io::Result<Ends> {
        let at = self
            .separate
            .as_ref()
            .or(self.v4.as_ref())
            .or(self.v6.as_ref())
            .ok_or(io::ErrorKind::AddrNotAvailable)?
            .local_addr()?;
        Ok(Ends { here: true, at, tls: false })
    }
}

/// Who is at the other end of a connection, and which address of this machine they came to.
#[derive(Clone, Copy, Debug)]
pub struct Ends {
    here: bool,
    pub(crate) tls: bool,
    pub at: SocketAddr,
}

impl Ends {
    /// Whether it is the machine itself that asks.
    pub fn here(&self) -> bool {
        self.here
    }
}

impl Connected<IncomingStream<'_, Door>> for Ends {
    fn connect_info(stream: IncomingStream<'_, Door>) -> Self {
        *stream.remote_addr()
    }
}

type Cut = Pin<Box<dyn Future<Output = ()> + Send>>;

trait Socket: AsyncRead + AsyncWrite + Send + Unpin {}
impl Socket for TcpStream {}
impl Socket for tokio_rustls::server::TlsStream<TcpStream> {}

/// A connection that ends when it is cut, also in the middle of an answer.
pub struct Line {
    stream: Box<dyn Socket>,
    cut: Option<Cut>,
}

impl Line {
    fn whole(&mut self, context: &mut Context<'_>) -> io::Result<()> {
        if self.cut.as_mut().is_some_and(|cut| cut.as_mut().poll(context).is_ready()) {
            self.cut = Some(Box::pin(std::future::ready(())));
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        Ok(())
    }
}

impl AsyncRead for Line {
    fn poll_read(mut self: Pin<&mut Self>, context: &mut Context<'_>, into: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        self.whole(context)?;
        Pin::new(&mut self.stream).poll_read(context, into)
    }
}

impl AsyncWrite for Line {
    fn poll_write(mut self: Pin<&mut Self>, context: &mut Context<'_>, from: &[u8]) -> Poll<io::Result<usize>> {
        self.whole(context)?;
        Pin::new(&mut self.stream).poll_write(context, from)
    }
    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(context)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(context)
    }
}

/// The addresses at which other devices may find this machine, first the one that is most likely right.
fn addresses(v4: bool, v6: bool) -> Result<Vec<IpAddr>, String> {
    let networks = sysinfo::Networks::new_with_refreshed_list().map_err(|e| format!("No network address could be read: {e}"))?;
    let mut four = Vec::new();
    let mut six = Vec::new();
    for network in networks.values() {
        for ip in network.ip_networks() {
            match ip.addr {
                IpAddr::V4(address) if v4 => four.push((address, network.mac_address().0)),
                IpAddr::V6(address)
                    if v6
                        && !address.is_loopback()
                        && !address.is_unspecified()
                        && !address.is_unicast_link_local()
                        && !address.is_multicast() =>
                {
                    six.push(address)
                }
                _ => {}
            }
        }
    }
    // Keep the usual IPv4 QR first. An IPv6 link-local address would need the other device's interface name.
    six.sort_by_key(|a| (!a.is_unique_local(), *a));
    six.dedup();
    Ok(in_order(four, outward()).into_iter().map(IpAddr::V4).chain(six.into_iter().map(IpAddr::V6)).collect())
}

/// First those of a real network card: a virtual switch, a container network or a VPN has a hardware address that was
/// made up, or none. Among these first the one that leads out. No other device reaches this machine by a switch or a
/// container network of its own, so those are left out where there is anything else.
fn in_order(mut all: Vec<(Ipv4Addr, [u8; 6])>, outward: Option<Ipv4Addr>) -> Vec<Ipv4Addr> {
    const HYPER_V: [u8; 3] = [0x00, 0x15, 0x5d];
    const DOCKER: [u8; 2] = [0x02, 0x42];
    let made_up = |mac: &[u8; 6]| *mac == [0; 6] || mac[0] & 2 != 0 || mac[..3] == HYPER_V;
    // A link-local address is what a card has that is not connected.
    all.retain(|(address, _)| !address.is_loopback() && !address.is_link_local() && !address.is_unspecified());
    let inner = |(address, mac): &(Ipv4Addr, [u8; 6])| (mac[..3] == HYPER_V || mac[..2] == DOCKER) && Some(*address) != outward;
    if !all.iter().all(inner) {
        all.retain(|one| !inner(one));
    }
    all.sort_by_key(|(address, mac)| (made_up(mac), Some(*address) != outward, *address));
    all.dedup_by_key(|(address, _)| *address);
    all.into_iter().map(|(address, _)| address).collect()
}

/// An address that is nobody's, kept for documents. Nothing is sent to it.
const AWAY: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);

/// The address of this machine from which it reaches others outside its own networks.
#[cfg(windows)]
fn outward() -> Option<Ipv4Addr> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetBestRoute2, MIB_IPFORWARD_ROW2};
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_INET};
    // SAFETY: both are plain numbers, for which zero is a value; the system fills what the pointers name.
    unsafe {
        let mut to: SOCKADDR_INET = std::mem::zeroed();
        to.Ipv4.sin_family = AF_INET;
        to.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(AWAY.octets());
        let mut route: MIB_IPFORWARD_ROW2 = std::mem::zeroed();
        let mut from: SOCKADDR_INET = std::mem::zeroed();
        let failed = GetBestRoute2(std::ptr::null(), 0, std::ptr::null(), &to, 0, &mut route, &mut from);
        (failed == 0).then(|| Ipv4Addr::from(from.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes()))
    }
}

#[cfg(not(windows))]
fn outward() -> Option<Ipv4Addr> {
    let socket = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((AWAY, 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(address) => Some(address),
        std::net::IpAddr::V6(_) => None,
    }
}

/// A QR code as one path of an SVG, a unit for each square, and how many squares a side has.
pub(crate) fn drawn(text: &str) -> Option<Value> {
    let code = qrcode::QrCode::new(text).ok()?;
    let side = code.width();
    let dark = code.to_colors();
    let mut path = String::new();
    for (y, row) in dark.chunks(side).enumerate() {
        for (x, _) in row.iter().enumerate().filter(|(_, square)| **square == qrcode::Color::Dark) {
            path += &format!("M{x} {y}h1v1h-1z");
        }
    }
    Some(json!({"side": side, "path": path}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(windows, target_os = "macos"))]
    #[tokio::test]
    async fn loopback_cannot_take_a_wildcard_port() {
        // Bind without listening so the test never opens this machine to other devices.
        let all = TcpSocket::new_v4().unwrap();
        all.bind((Ipv4Addr::UNSPECIFIED, 0).into()).unwrap();
        let port = all.local_addr().unwrap().port();
        let six = TcpSocket::new_v6().unwrap();
        socket2::SockRef::from(&six).set_only_v6(true).unwrap();
        six.bind((Ipv6Addr::UNSPECIFIED, port).into()).unwrap();

        let data = std::env::temp_dir().join(format!("port-test-{}", std::process::id()));
        let second = open(&data, Some(port), &Settings::default(), Ipv4Addr::UNSPECIFIED).await;
        assert!(second.is_err_and(|why| why.contains(&format!("port {port}"))));
        assert_ne!(local_port(port, true).unwrap().local_addr().unwrap().port(), port);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn wildcard_cannot_share_a_port_with_another_listener() {
        // Only bind the sockets. A listener on the wildcard would bring up the firewall.
        for local in [IpAddr::V4(HERE), IpAddr::V6(Ipv6Addr::LOCALHOST)] {
            let taken = reserve((local, 0).into()).unwrap();
            let any = if local.is_ipv4() { IpAddr::V4(Ipv4Addr::UNSPECIFIED) } else { IpAddr::V6(Ipv6Addr::UNSPECIFIED) };
            let address = (any, taken.local_addr().unwrap().port()).into();
            assert!(reserve(address).is_err_and(|e| e.kind() == io::ErrorKind::AddrInUse), "{address} overlooks {local}");
            drop(taken);
            let _free = reserve(address).unwrap();
        }
    }

    const REAL: [u8; 6] = [0x00, 0x00, 0x5e, 1, 2, 3];
    const SWITCH: [u8; 6] = [0x00, 0x15, 0x5d, 1, 2, 3];
    const DOCKER: [u8; 6] = [0x02, 0x42, 0xac, 1, 2, 3];
    const NONE: [u8; 6] = [0; 6];

    fn ordered(all: &[(&str, [u8; 6])], outward: &str) -> String {
        let all = all.iter().map(|(address, mac)| (address.parse().unwrap(), *mac)).collect();
        in_order(all, outward.parse().ok()).iter().map(Ipv4Addr::to_string).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_address_others_reach_comes_first() {
        let home = ("192.168.10.20", REAL);
        let found = ordered(&[("127.0.0.1", NONE), ("172.24.100.1", SWITCH), ("169.254.9.12", REAL), home], "192.168.10.20");
        assert_eq!(found, "192.168.10.20");
        // A VPN takes everything that goes out.
        assert_eq!(ordered(&[("10.8.0.2", NONE), ("172.17.0.1", DOCKER), home], "10.8.0.2"), "192.168.10.20 10.8.0.2");
        assert_eq!(
            ordered(&[("10.0.0.7", REAL), home], "192.168.10.20"),
            "192.168.10.20 10.0.0.7",
            "of two cards the one that leads out"
        );
        assert_eq!(
            ordered(&[("172.17.0.1", DOCKER), ("172.20.0.9", SWITCH)], "172.20.0.9"),
            "172.20.0.9",
            "in a virtual machine"
        );
        assert_eq!(ordered(&[("172.17.0.1", DOCKER)], ""), "172.17.0.1", "better than none");
        assert_eq!(ordered(&[home], ""), "192.168.10.20");
    }
}
