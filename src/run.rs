//! Starting, finding the one that runs, and ending.

use crate::boards::Name;
use crate::container;
use crate::network;
use crate::office::Office;
use crate::settings;
use crate::web::{self, Site};
use serde::{Deserialize, Serialize};
use std::fs::{File, TryLockError};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};
use tokio::sync::Notify;

/// What a running praetorium leaves for the next one to find.
#[derive(Serialize, Deserialize)]
struct Running {
    port: u16,
    #[serde(default)]
    ipv6: bool,
    #[serde(default)]
    url: Option<String>,
    secret: String,
    #[serde(default)]
    pid: Option<u32>,
}

impl Running {
    fn local(&self) -> SocketAddr {
        if self.ipv6 { (Ipv6Addr::LOCALHOST, self.port).into() } else { (Ipv4Addr::LOCALHOST, self.port).into() }
    }

    fn address(&self) -> String {
        self.url.clone().unwrap_or_else(|| format!("http://{}", self.local()))
    }
}

pub(crate) fn places() -> Result<(PathBuf, PathBuf), String> {
    let user = settings::home()?;
    let data = settings::data(&user);
    Ok((user, data))
}

pub(crate) fn http() -> ureq::Agent {
    let config = ureq::Agent::config_builder().proxy(None).timeout_global(Some(Duration::from_secs(3)));
    config.build().into()
}

fn told(data: &Path) -> Option<Running> {
    serde_json::from_slice(&std::fs::read(data.join("running.json")).ok()?).ok()
}

/// The one that runs, if one does. What a crashed one left behind answers to nobody.
fn running(data: &Path) -> Option<Running> {
    let running = told(data)?;
    let mut at = running.local();
    // Inside the bridge we reach the forwarded listener directly, with the Host the browser would send.
    if std::env::var_os("PRAETORIUM_PUBLISH").is_some() {
        at.set_port(network::docker_loopback(running.port)?);
    }
    let mut answer = http().get(format!("http://{at}/api/hello")).header("Host", running.local().to_string()).call().ok()?;
    answer.body_mut().read_to_string().ok()?.contains("\"praetorium\"").then_some(running)
}

pub fn health() -> Result<(), String> {
    let (_, data) = places()?;
    running(&data).ok_or("Praetorium does not answer.")?;
    println!("ok");
    Ok(())
}

/// The locks on a data folder that let one server run on it. The system holds them for a program and lets them go when it
/// ends, however it ends, so nothing is left behind that would have to be told from a server that lives.
struct Place {
    /// Held by who looks for a server, and by a server until it has told where it is. So nobody looks in between.
    looking: File,
    /// Held by the server for as long as it lives.
    server: File,
}

impl Place {
    /// Waits for one that is just starting. Then it is known whether there is a server, and which; if there is none, the
    /// place is ours.
    fn enter(data: &Path) -> Result<(Self, Option<Running>), String> {
        let failed = |e: std::io::Error| format!("The data folder {} cannot be locked. {e}", data.display());
        let open = |name| File::options().create(true).truncate(false).write(true).open(data.join(name)).map_err(failed);
        let place = Self { looking: open("looking.lock")?, server: open("server.lock")? };
        place.looking.lock().map_err(failed)?;
        let there = match place.server.try_lock() {
            // One from before there were locks.
            Ok(()) => running(data),
            Err(TryLockError::WouldBlock) => {
                // While it lives its port takes connections, however busy it is. Else it is just ending.
                let there = told(data).filter(|one| TcpStream::connect(one.local()).is_ok());
                if there.is_none() {
                    println!("Praetorium is just ending. This goes on when it has.");
                    place.server.lock().map_err(failed)?;
                }
                there
            }
            Err(TryLockError::Error(e)) => return Err(failed(e)),
        };
        Ok((place, there))
    }
}

/// How the server is told to end, and what takes its place then.
#[derive(Default)]
pub struct End {
    told: Notify,
    #[cfg(unix)]
    next: std::sync::Mutex<Option<Command>>,
}

impl End {
    pub fn now(&self) {
        self.told.notify_one();
    }

    /// The installed program follows, started as this one was: with its environment, its output and its port. Nothing comes
    /// from whoever asks for it. Gives the number of the process that will be the server.
    pub fn and_hand_over(&self, office: &Office, port: u16) -> Result<u32, String> {
        let program = crate::install::program(&office.user);
        let mut next = Command::new(&program);
        next.env("PRAETORIUM_PORT", port.to_string());
        if settings::data(&office.user) != office.data {
            next.env(settings::DATA, &office.data);
        }
        let pid = self.follow(next, &office.data).map_err(|e| format!("{} does not start. {e}", program.display()))?;
        self.now();
        Ok(pid)
    }

    /// This process becomes the next one when it has ended its work, so for whoever started it, it goes on.
    #[cfg(unix)]
    fn follow(&self, next: Command, _: &Path) -> std::io::Result<u32> {
        std::fs::metadata(next.get_program())?;
        *self.next.lock().unwrap() = Some(next);
        Ok(std::process::id())
    }

    /// The next one finds nobody who says where he is, but the place still taken. So it waits for the end of this one.
    #[cfg(windows)]
    fn follow(&self, mut next: Command, data: &Path) -> std::io::Result<u32> {
        let file = data.join("running.json");
        let told = std::fs::read(&file)?;
        std::fs::remove_file(&file)?;
        std::os::windows::process::CommandExt::creation_flags(&mut next, windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
        match next.spawn() {
            Ok(next) => Ok(next.id()),
            Err(e) => keep(&file, &told).and(Err(e)),
        }
    }
}

pub enum Open {
    Quiet,
    Browser,
    Board(String),
}

impl Open {
    fn show(self, data: &Path, url: &str) {
        match self {
            Self::Quiet => (),
            Self::Browser => browse(url),
            Self::Board(id) => crate::window::open(data, url, &id),
        }
    }

    /// A board by its id, whether it was asked for by that or by its name.
    fn by_id(self, data: &Path) -> Result<Self, String> {
        let Self::Board(name) = self else { return Ok(self) };
        let all = crate::boards::Boards::read(data)?.boards.into_iter().map(|b| Name { id: b.id, name: b.name });
        let id = crate::boards::find(all.collect(), &name)
            .ok_or_else(|| format!("No board named {name} in {}. Open Boards to make one.", data.display()))?;
        Ok(Self::Board(id))
    }
}

/// Which Praetorium is meant.
pub enum Which {
    Usual,
    /// The one that runs on this data folder, and no other.
    On(PathBuf),
    /// The one that answers at this port of this machine, whoever runs it.
    At(u16),
}

pub fn start(open: Open, which: Which) -> Result<(), String> {
    let (user, usual) = places()?;
    let (data, port) = match which {
        Which::Usual => (usual, None),
        Which::On(folder) => (folder, None),
        Which::At(port) => (usual, Some(port)),
    };
    let data = std::path::absolute(data).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    // On Windows nobody can move or delete the folder that a program was started in, such as the one it was built in.
    std::env::set_current_dir(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    if let (Open::Board(name), Some(port)) = (&open, port) {
        return container::open(&data, port, name);
    }
    let (place, there) = Place::enter(&data)?;
    if let Some(running) = there {
        drop(place);
        let open = open.by_id(&data)?;
        let url = running.address();
        println!("Praetorium runs already at {url}");
        open.show(&data, &url);
        return Ok(());
    }
    match &open {
        Open::Board(name) => {
            if let Some(port) = container::port(&user, &data)? {
                // Whoever starts a server here meanwhile need not wait for the container.
                drop(place);
                return container::open(&data, port, name);
            }
        }
        _ => container::forget(&data),
    }
    let open = open.by_id(&data)?;
    run(Office::open(user, data)?, open, None, Some(place))
}

/// Run the server with all programs in view, or just those of an invented setup.
pub fn serve(office: Arc<Office>, open: Open, only: Option<Vec<u32>>) -> Result<(), String> {
    run(office, open, only, None)
}

fn run(office: Arc<Office>, open: Open, only: Option<Vec<u32>>, place: Option<Place>) -> Result<(), String> {
    let runtime =
        tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|e| e.to_string())?;
    let (looking, _server) = place.map(|place| (place.looking, place.server)).unzip();
    let stop = Arc::new(End::default());
    runtime.block_on(listen(office, open, only, looking, stop.clone()))?;
    // The threads that read files have nothing to finish: what they had not kept is read again.
    runtime.shutdown_background();
    #[cfg(unix)]
    if let Some(mut next) = stop.next.lock().unwrap().take() {
        return Err(std::os::unix::process::CommandExt::exec(&mut next).to_string());
    }
    Ok(())
}

async fn listen(
    office: Arc<Office>,
    open: Open,
    only: Option<Vec<u32>>,
    looking: Option<File>,
    stop: Arc<End>,
) -> Result<(), String> {
    let port = office.settings.own_port()?;
    let (door, network) = network::open(&office.data, port, &office.settings, Ipv4Addr::UNSPECIFIED).await?;
    let port = network.port;
    let secret = secret().map_err(|e| format!("no random number from the system: {e}"))?;
    let file = office.data.join("running.json");
    if let Some(https) = &network.lan_https
        && let Err(why) = https.acceptor()
    {
        println!("HTTPS is unavailable for lan_domain. {why}");
    }
    let (url, why) = network.address();
    if let Some(why) = why {
        println!("HTTPS is unavailable. {why}");
    }
    let running = Running {
        port,
        ipv6: network.local.is_ipv6(),
        url: Some(url.clone()),
        secret: secret.clone(),
        pid: Some(std::process::id()),
    };
    keep(&file, &serde_json::to_vec(&running).unwrap_or_default()).map_err(|e| format!("{}: {e}", file.display()))?;
    // Who waited finds this one now.
    drop(looking);
    println!("Praetorium is at {url}\nCtrl+C or `praetorium stop` ends it.");
    if let Some(wrong) = network.wrong() {
        println!("{wrong}");
    }
    office.start(only);
    // It waits for the board's window, and that for the page that is served below.
    let (data, shown) = (office.data.clone(), url.clone());
    tokio::task::spawn_blocking(move || open.show(&data, &shown));
    let command = crate::window::command(&office.data, &url, port);
    let site = web::site(Site { office, network, command, secret: secret.into(), stop: stop.clone() });
    let served = tokio::select! {
        served = async { axum::serve(door, site).await } => served.map_err(|e| e.to_string()),
        _ = tokio::signal::ctrl_c() => Ok(()),
        // The answer to the one who asked for it goes out first.
        _ = async { stop.told.notified().await; tokio::time::sleep(Duration::from_millis(100)).await } => Ok(()),
    };
    let _ = std::fs::remove_file(file);
    served
}

pub fn stop() -> Result<(), String> {
    let (_, data) = places()?;
    let there = if data.is_dir() { Place::enter(&data)?.1 } else { None };
    let Some(running) = there else {
        println!("Praetorium does not run.");
        return Ok(());
    };
    let url = format!("http://{}/api/stop", running.local());
    http().post(url).header("praetorium-secret", &running.secret).send_empty().map_err(|e| format!("it does not stop: {e}"))?;
    for _ in 0..50 {
        if TcpStream::connect(running.local()).is_err() {
            println!("Praetorium has ended.");
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("it was told to stop, but still answers".into())
}

/// The process that runs on this data.
pub(crate) fn pid(data: &Path) -> Option<u32> {
    running(data)?.pid
}

/// One that has ended is still listed on Linux and macOS until whoever started it takes notice.
pub(crate) fn lives(system: &mut System, pid: Pid) -> bool {
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    system.process(pid).is_some_and(|program| program.status() != ProcessStatus::Zombie)
}

/// Lets the installed program take the place of the one that runs. False when none does.
pub(crate) fn hand_over(data: &Path) -> Result<bool, String> {
    let there = if data.is_dir() { Place::enter(data)?.1 } else { None };
    let Some(old) = there else { return Ok(false) };
    let asked = http().post(format!("http://{}/api/hand-over", old.local())).config().http_status_as_error(false).build();
    let failed = |e| format!("The Praetorium that runs does not hand over. {e}");
    let mut answer = asked.header("praetorium-secret", &old.secret).send_empty().map_err(failed)?;
    if answer.status() == 405 {
        return Err(
            "The Praetorium that runs is too old to hand over. End it with `praetorium stop`, then start the installed one."
                .into(),
        );
    }
    let said = answer.body_mut().read_to_string().map_err(failed)?;
    let pid = said.parse().map(Pid::from_u32).map_err(|_| format!("The Praetorium that runs does not hand over. {said}"))?;
    let mut system = System::new().map_err(|e| e.to_string())?;
    loop {
        let lives = lives(&mut system, pid);
        if let Some(new) = told(data).filter(|new| new.secret != old.secret) {
            println!("It has taken the place of the one that ran, at {}", new.address());
            return Ok(true);
        }
        if !lives {
            return Err("It has ended the one that ran, but does not start. Start it yourself to see why.".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Writes a file that only this user may read. On Windows the folder of the user's own data already sees to that.
pub fn keep(file: &Path, text: &[u8]) -> std::io::Result<()> {
    let _ = std::fs::remove_file(file);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    std::io::Write::write_all(&mut options.open(file)?, text)
}

fn secret() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub(crate) fn browse(url: &str) {
    let (program, words): (&str, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    let quiet = std::process::Stdio::null;
    let opened = Command::new(program).args(words).arg(url).stdin(quiet()).stdout(quiet()).stderr(quiet()).spawn();
    if opened.is_err() {
        println!("No browser could be opened; the address above works in any.");
    }
}
