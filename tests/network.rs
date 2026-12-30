//! Other devices need the key for everything, and the switch works at once and is still set after a restart.

mod served;

use praetorium::settings::Listen;
use serde_json::Value;
use served::{HERE, OUTSIDE, Served, ask, ask_at};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

/// A folder of its own for each test, gone when the test is over.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        Self(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("network-{name}-{}", std::process::id())))
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn key(told: &Value) -> String {
    assert_eq!(told["listen"], "all", "{}", told["wrong"]);
    told["links"][0]["url"].as_str().unwrap().split_once("/?key=").unwrap().1.to_string()
}

/// A page's live stream.
struct Stream(TcpStream);
impl Stream {
    fn open(address: Ipv4Addr, port: u16, cookie: &str) -> Self {
        let mut stream = TcpStream::connect((address, port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(stream, "GET /api/news HTTP/1.1\r\nHost: {address}:{port}\r\nCookie: {cookie}\r\n\r\n").unwrap();
        let mut stream = Self(stream);
        assert!(stream.until("\r\n\r\n").starts_with("HTTP/1.1 200"));
        stream
    }
    fn until(&mut self, end: &str) -> String {
        let mut heard = String::new();
        let mut one = [0];
        while !heard.ends_with(end) {
            assert_eq!(self.0.read(&mut one).expect("it says something in time"), 1, "it ended after {heard:?}");
            heard.push(one[0].into());
        }
        heard
    }
    fn wait_for_cut(mut self) {
        let mut rest = [0; 4096];
        loop {
            match self.0.read(&mut rest) {
                Ok(0) => return,
                Ok(_) => {}
                Err(e) => return assert_eq!(e.kind(), std::io::ErrorKind::ConnectionReset, "it is still open"),
            }
        }
    }
}

#[test]
fn another_device_needs_the_key_for_everything() {
    let folder = Folder::new("key");
    let served = Served::new(&folder.0, 0);
    let port = served.port;
    let key = key(&served.set(Listen::All));
    let host = format!("{OUTSIDE}:{port}");
    let page = format!("http://{host}");
    let kept = format!("theme=dark; praetorium-{port}={key}");
    let wrong = format!("praetorium-{port}={}", key.chars().rev().collect::<String>());
    let from = |request: &str, headers: &[(&str, &str)]| ask_at(OUTSIDE, port, request, headers).0;

    let everything = [
        "/",
        "/index.html",
        "/licences.txt",
        "/api/hello",
        "/api/state",
        "/api/tasks",
        "/api/boards",
        "/api/news",
        "/api/spoken/names",
        "/api/agents",
        "/api/used",
        "/api/load",
        "/api/allowances",
        "/api/network",
        "/nothing",
    ];
    for path in everything {
        let request = format!("GET {path}");
        assert_eq!(from(&request, &[("Host", &host)]), 403, "{path} without a key");
        assert_eq!(from(&request, &[("Host", &host), ("Cookie", &wrong)]), 403, "{path} with a wrong key");
        assert_eq!(
            from(&request, &[("Host", &host), ("Cookie", &format!("praetorium-{port}="))]),
            403,
            "{path} with an empty key"
        );
        let status = match path {
            "/api/network" => 403,
            "/nothing" => 404,
            _ => 200,
        };
        assert_eq!(from(&request, &[("Host", &host), ("Cookie", &kept)]), status, "{path} with the key");
    }
    assert_eq!(from("GET /?key=0123456789abcdef", &[("Host", &host)]), 403); // gitleaks:allow, a made-up key for this test
    assert_eq!(from("GET /?key=", &[("Host", &host)]), 403);
    assert_eq!(from(&format!("GET /api/state?key={key}"), &[("Host", &host)]), 403, "the link leads to the page alone");

    // The link lets the device in, gives it the key to keep, and leads on to an address without it.
    let (status, answer) = ask_at(OUTSIDE, port, &format!("GET /?key={key}"), &[("Host", &host)]);
    let answer = answer.to_lowercase();
    assert_eq!(status, 303);
    assert!(answer.contains("\r\nlocation: /\r\n"), "{answer}");
    let cookie = format!("\r\nset-cookie: praetorium-{port}={key}; path=/; max-age=34560000; httponly; samesite=lax\r\n");
    assert!(answer.contains(&cookie), "{answer}");

    // Also with the key it is asked under its own names and by its own pages only, and only looked at.
    let with = |headers: &[(&str, &str)]| from("GET /api/state", &[&[("Cookie", kept.as_str())], headers].concat());
    let name = sysinfo::System::host_name().unwrap();
    assert_eq!(with(&[("Host", &format!("{name}:{port}"))]), 200);
    assert_eq!(with(&[("Host", &format!("{name}.local:{port}"))]), 200);
    assert_eq!(with(&[("Host", &host), ("Origin", &page), ("Sec-Fetch-Site", "same-origin")]), 200);
    assert_eq!(with(&[("Host", "harbour.example")]), 403);
    assert_eq!(with(&[("Host", &format!("{HERE}:{port}"))]), 403, "it does not pass for the machine itself");
    assert_eq!(with(&[("Host", &host), ("Origin", "http://harbour.example")]), 403);
    assert_eq!(with(&[("Host", &host), ("Sec-Fetch-Site", "cross-site")]), 403);
    for path in ["/api/network", "/api/network/forget", "/api/boards/change", "/api/boards/screen", "/api/stop"] {
        let headers = [("Host", host.as_str()), ("Cookie", kept.as_str()), ("Praetorium-Secret", "known")];
        assert_eq!(from(&format!("POST {path}"), &headers), 403, "{path}");
    }
    assert_eq!(from("POST /api/tasks", &[("Host", &host), ("Cookie", &kept)]), 405);

    // The machine itself needs none, and another site in its browser cannot switch.
    let own = format!("{HERE}:{port}");
    assert_eq!(ask(port, "GET /api/state", &[("Host", &own)]).0, 200);
    assert_eq!(ask(port, "GET /api/state", &[("Host", &host)]).0, 403);
    assert_eq!(ask(port, "POST /api/network/forget", &[("Host", &own), ("Origin", "http://harbour.example")]).0, 403);
    assert!(served.network.opens(&key));
}

#[test]
fn it_switches_at_once_and_open_pages_stay() {
    let folder = Folder::new("switch");
    let served = Served::new(&folder.0, 0);
    let port = served.port;
    let own = format!("{HERE}:{port}");
    let mut page = Stream::open(HERE, port, "");
    assert!(TcpStream::connect((OUTSIDE, port)).is_err(), "at first it listens on Loopback alone");

    let told = served.set(Listen::All);
    let first = key(&told);
    page.until("data: network\n\n");
    let cookie = format!("praetorium-{port}={first}");
    let phone = Stream::open(OUTSIDE, port, &cookie);

    // A new key: who has the old one is out, in the middle of a stream too.
    assert_eq!(ask(port, "POST /api/network/forget", &[("Host", &own)]).0, 200);
    phone.wait_for_cut();
    page.until("data: network\n\n");
    let host = format!("{OUTSIDE}:{port}");
    assert_eq!(ask_at(OUTSIDE, port, "GET /", &[("Host", &host), ("Cookie", &cookie)]).0, 403);
    let second = key(&served.network.told());
    assert_ne!(first, second);
    let phone = Stream::open(OUTSIDE, port, &format!("praetorium-{port}={second}"));

    let told = served.set(Listen::Loopback);
    assert_eq!((&told["listen"], &told["links"]), (&"loopback".into(), &Value::Array(vec![])));
    phone.wait_for_cut();
    assert!(TcpStream::connect((OUTSIDE, port)).is_err());
    page.until("data: network\n\n");
    served.office.tell("tasks");
    page.until("data: tasks\n\n");
}

#[test]
fn a_restart_finds_the_setting_and_the_key() {
    let folder = Folder::new("restart");
    let served = Served::new(&folder.0, 0);
    let port = served.port;
    let key = key(&served.set(Listen::All));
    drop(served);

    let served = Served::new(&folder.0, port);
    let (host, cookie) = (format!("{OUTSIDE}:{port}"), format!("praetorium-{port}={key}"));
    assert_eq!(ask_at(OUTSIDE, port, "GET /", &[("Host", &host), ("Cookie", &cookie)]).0, 200);
    assert_eq!(ask_at(OUTSIDE, port, "GET /", &[("Host", &host)]).0, 403);
    served.set(Listen::Loopback);
    drop(served);

    let served = Served::new(&folder.0, port);
    assert_eq!(served.network.told()["listen"], "loopback");
    assert!(TcpStream::connect((OUTSIDE, port)).is_err());
}

#[test]
fn without_the_other_addresses_it_runs_on_loopback() {
    let folder = Folder::new("taken");
    std::fs::create_dir_all(&folder.0).unwrap();
    std::fs::write(folder.0.join("settings.toml"), "find = false\nnetwork = \"all\"\n").unwrap();
    let taken = TcpListener::bind((OUTSIDE, 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    let served = Served::new(&folder.0, port);
    let told = served.network.told();
    assert_eq!(told["listen"], "loopback");
    assert!(told["wrong"].as_str().unwrap().starts_with("All could not be opened: "), "{told}");
    assert_eq!(ask(port, "GET /api/state", &[("Host", &format!("{HERE}:{port}"))]).0, 200);
    drop(taken);
    let told = served.set(Listen::All);
    assert_eq!((&told["listen"], &told["wrong"]), (&"all".into(), &Value::Null), "as soon as they are free it can be chosen");
}

/// On Windows the firewall would ask on the screen; there the same is shown on one other address, above.
#[cfg(unix)]
#[test]
fn all_addresses_are_really_open() {
    let folder = Folder::new("all");
    std::fs::create_dir_all(&folder.0).unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let all = Ipv4Addr::UNSPECIFIED;
    let (mut door, network) = runtime.block_on(praetorium::network::open(&folder.0, Some(0), &Default::default(), all)).unwrap();
    runtime.spawn(async move {
        loop {
            // Kept open: a switch has to work beside connections that go on.
            std::mem::forget(axum::serve::Listener::accept(&mut door).await);
        }
    });
    let reached = |address| TcpStream::connect((address, network.port)).is_ok();
    assert!(reached(HERE) && !reached(OUTSIDE));
    for _ in 0..3 {
        network.set(Listen::All);
        assert_eq!(network.told()["listen"], "all", "{:?}", network.wrong());
        assert!(reached(HERE) && reached(OUTSIDE));
        network.set(Listen::Loopback);
        if let Some(wrong) = network.wrong() {
            assert!(wrong.contains("IPv6"), "{wrong}");
        }
        assert!(reached(HERE) && !reached(OUTSIDE));
    }
    let taken = TcpListener::bind((OUTSIDE, network.port)).unwrap();
    network.set(Listen::All);
    assert!(network.wrong().is_some_and(|why| why.contains("IPv4")) && reached(HERE), "when IPv4 fails, Loopback is open again");
    drop(taken);
    assert!(!reached(OUTSIDE), "a failed switch left no IPv4 wildcard behind");
    network.set(Listen::All);
    assert!(reached(HERE) && reached(OUTSIDE));
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn both_loopbacks_keep_local_access_and_either_can_run_alone() {
    use std::net::Ipv6Addr;
    let six = Ipv6Addr::LOCALHOST;
    let folder = Folder::new("families");
    let all = Ipv4Addr::UNSPECIFIED;
    let server = Served::on(&folder.0, 0, all);
    let port = server.port;
    let panel = |port| {
        let host = format!("[::1]:{port}");
        ask_at(six, port, "GET /api/network", &[("Host", &host), ("Origin", &format!("http://{host}"))])
    };
    if TcpListener::bind((six, 0)).is_err() {
        assert!(server.network.told()["wrong"].as_str().unwrap().contains("IPv6"));
        return;
    }
    for listen in [Listen::Loopback, Listen::All, Listen::Loopback] {
        let told = server.set(listen);
        assert!(told["wrong"].is_null(), "{told}");
        assert_eq!(panel(port).0, 200);
        assert_eq!(ask_at(six, port, "GET /", &[("Host", &format!("localhost:{port}"))]).0, 200);
        assert_eq!(ask_at(six, port, "GET /", &[("Host", &format!("other.example.net:{port}"))]).0, 403);
        assert_eq!(ask(port, "GET /api/network", &[("Host", &format!("{HERE}:{port}"))]).0, 200);
    }
    drop(server);
    let busy = TcpListener::bind((six, 0)).unwrap();
    let port = busy.local_addr().unwrap().port();
    let server = Served::on(&folder.0, port, all);
    assert!(server.network.told()["wrong"].as_str().unwrap().contains("IPv6"));
    let told = server.set(Listen::All);
    assert_eq!(told["listen"], "all");
    assert!(told["wrong"].as_str().unwrap().contains("IPv6"));
    assert_eq!(ask_at(OUTSIDE, port, "GET /", &[("Host", &format!("{OUTSIDE}:{port}"))]).0, 403);
    drop(busy);
    assert!(server.set(Listen::Loopback)["wrong"].is_null());
    assert_eq!(panel(port).0, 200);
    drop(server);
    let busy = TcpListener::bind((HERE, 0)).unwrap();
    let port = busy.local_addr().unwrap().port();
    let server = Served::on(&folder.0, port, all);
    let (status, body) = panel(port);
    assert_eq!(status, 200);
    assert!(body.contains("IPv4"));
    server.network.set(Listen::All);
    assert_eq!(server.network.told()["listen"], "all");
    assert_eq!(panel(port).0, 200);
}
