//! The pages answer this machine's own browser only, and take no writing request.

mod harbour;

use officina::office::Office;
use officina::web::{Site, site};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;

fn ask(port: u16, request: &str, headers: &[(&str, &str)]) -> (u16, String) {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let headers: String = headers.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
    write!(stream, "{request} HTTP/1.1\r\n{headers}Content-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    (answer.split(' ').nth(1).unwrap().parse().unwrap(), answer)
}

#[test]
fn only_its_own_pages_are_answered() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("guards-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("settings.toml"), "find = false").unwrap();
    let office = Office::open(folder.clone(), folder.clone()).unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop = Arc::new(tokio::sync::Notify::new());
    runtime.spawn(async move { axum::serve(listener, site(Site { office, port, secret: "known".into(), stop })).await });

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
    assert_eq!(ask(port, "POST /api/stop", &[("Host", &own), ("Officina-Secret", "known")]).0, 200);
    let (status, page) = ask(port, "GET /", &[("Host", &own)]);
    assert_eq!(status, 200);
    let page = page.to_lowercase();
    assert!(page.contains("content-security-policy: default-src 'self'") && !page.contains("access-control-allow-origin"));
    assert_eq!(ask(port, "GET /api/tasks", &[("Host", &own)]).0, 200, "without any tool and any home it answers all the same");
    drop(runtime);
    let _ = std::fs::remove_dir_all(folder);
}

/// Only who asks for the browser gets it, and what is not known is answered with what there is.
#[test]
fn an_unknown_option_starts_nothing() {
    for option in ["--no-open", "open"] {
        let folder = std::env::temp_dir().join(format!("officina-option-{}{option}", std::process::id()));
        let mut program = std::process::Command::new(env!("CARGO_BIN_EXE_officina"));
        let said = program.arg(option).env("OFFICINA_DATA", &folder).output().unwrap();
        let why = String::from_utf8(said.stderr).unwrap();
        assert!(!said.status.success() && said.stdout.is_empty() && why.contains("officina --open"), "{option}: {why}");
        assert!(!folder.exists(), "{option}");
    }
}
