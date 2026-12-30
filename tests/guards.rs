//! The pages answer this machine's own browser and devices with the key only, and take no writing request.

mod served;

use served::{Served, ask};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

#[test]
fn only_its_own_pages_are_answered() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("guards-{}", std::process::id()));
    let served = Served::new(&folder, 0);
    let port = served.port;

    let own = format!("127.0.0.1:{port}");
    let own_page = format!("http://{own}");
    assert_eq!(ask(port, "GET /api/state", &[("Host", &own)]).0, 200);
    assert_eq!(ask(port, "GET /api/state", &[("Host", &own), ("Origin", &own_page), ("Sec-Fetch-Site", "same-origin")]).0, 200);
    // Another name that leads here, another page, and a page that hides its origin.
    assert_eq!(ask(port, "GET /api/state", &[("Host", "harbour.example")]).0, 403);
    assert_eq!(ask(port, "GET /api/state", &[("Host", &own), ("Origin", "http://harbour.example")]).0, 403);
    assert_eq!(ask(port, "GET /api/state", &[("Host", &own), ("Origin", "null")]).0, 403);
    assert_eq!(ask(port, "GET /api/state", &[("Host", &own), ("Sec-Fetch-Site", "cross-site")]).0, 403);
    for method in ["POST", "PUT", "DELETE", "PATCH"] {
        assert_eq!(ask(port, &format!("{method} /api/tasks"), &[("Host", &own)]).0, 405, "{method}");
    }
    assert_eq!(ask(port, "POST /api/stop", &[("Host", &own)]).0, 403, "it is ended only by who knows its secret");
    assert_eq!(ask(port, "POST /api/stop", &[("Host", &own), ("Praetorium-Secret", "known")]).0, 200);
    let (status, page) = ask(port, "GET /", &[("Host", &own)]);
    assert_eq!(status, 200);
    let page = page.to_lowercase();
    assert!(page.contains("content-security-policy: default-src 'self'") && !page.contains("access-control-allow-origin"));
    assert_eq!(ask(port, "GET /api/tasks", &[("Host", &own)]).0, 200, "without any tool and any home it answers all the same");
    // What is sent may come later than the head, and the line is good for the next request all the same.
    for path in ["stop", "hand-over", "network/forget"] {
        let mut line = TcpStream::connect((served::HERE, port)).unwrap();
        write!(line, "POST /api/{path} HTTP/1.1\r\nHost: {own}\r\nContent-Length: 2\r\n\r\n").unwrap();
        std::thread::sleep(Duration::from_millis(50));
        write!(line, "{{}}GET /api/hello HTTP/1.1\r\nHost: {own}\r\nConnection: close\r\n\r\n").unwrap();
        let mut answers = String::new();
        line.read_to_string(&mut answers).unwrap();
        assert!(answers.contains(r#"{"praetorium""#), "{path}: {answers}");
    }
    drop(served);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn docker_health_checks_the_server_on_its_chosen_port() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("health-{}", std::process::id()));
    let check = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_praetorium"))
            .arg("docker-health")
            .env("PRAETORIUM_CONTAINER", "linux")
            .env("PRAETORIUM_DATA", &folder)
            .env("PRAETORIUM_PORT", "0")
            .output()
            .unwrap()
    };
    let server = Served::new(&folder, 0);
    assert!(!check().status.success());
    let running = serde_json::json!({"port": server.port, "secret": "known"});
    std::fs::write(folder.join("running.json"), running.to_string()).unwrap();
    assert!(check().status.success());
    drop(server);
    assert!(!check().status.success(), "the file alone does not mean that pages are served");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn version_matches_the_package() {
    let said = std::process::Command::new(env!("CARGO_BIN_EXE_praetorium")).arg("--version").output().unwrap();
    assert!(said.status.success());
    assert_eq!(String::from_utf8(said.stdout).unwrap().trim(), concat!("praetorium ", env!("CARGO_PKG_VERSION")));
}

/// Only who asks for the browser gets it, and what is not known is answered with what there is.
#[test]
fn an_unknown_option_starts_nothing() {
    for option in ["--no-open", "open"] {
        let folder = std::env::temp_dir().join(format!("praetorium-option-{}{option}", std::process::id()));
        let mut program = std::process::Command::new(env!("CARGO_BIN_EXE_praetorium"));
        let said = program.arg(option).env("PRAETORIUM_DATA", &folder).output().unwrap();
        let why = String::from_utf8(said.stderr).unwrap();
        assert!(!said.status.success() && said.stdout.is_empty() && why.contains("praetorium --open"), "{option}: {why}");
        assert!(!folder.exists(), "{option}");
    }
}
