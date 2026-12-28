//! A fresh certificate for each test. Only this client trusts it.
mod served;

use rcgen::{Certificate, CertificateParams, KeyPair, date_time_ymd};
use served::{HERE, Served, ask};
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;
use tokio_rustls::rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

const DOMAIN: &str = "officina.example.net";

struct Trial(PathBuf);
impl Trial {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("https-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = |file: &str| dir.join(file).display().to_string();
        let settings = format!("find = false\ndomain = '{DOMAIN}'\ncertificate = '{}'\nkey = '{}'\n", path("chain"), path("key"));
        fs::write(dir.join("settings.toml"), settings).unwrap();
        Self(dir)
    }

    fn issue(&self, names: &str, expired: bool) -> Certificate {
        let key = KeyPair::generate().unwrap();
        let mut params = CertificateParams::new(vec![names.to_owned()]).unwrap();
        if expired {
            params.not_after = date_time_ymd(2001, 1, 1);
        }
        let cert = params.self_signed(&key).unwrap();
        for (name, text) in [("chain", cert.pem()), ("key", key.serialize_pem())] {
            fs::write(self.0.join("new"), text).unwrap();
            fs::rename(self.0.join("new"), self.0.join(name)).unwrap();
        }
        cert
    }
}
impl Drop for Trial {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn get(server: &Served, ip: Ipv4Addr, cert: &Certificate, path: &str, headers: &str) -> String {
    let mut roots = RootCertStore::empty();
    roots.add(cert.der().clone()).unwrap();
    #[allow(deprecated)]
    let config = ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
    let client = ClientConnection::new(config.into(), DOMAIN.try_into().unwrap()).unwrap();
    let tcp = TcpStream::connect((ip, server.port)).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut stream = StreamOwned::new(client, tcp);
    write!(stream, "GET {path} HTTP/1.1\r\nHost: {DOMAIN}:{}\r\n{headers}Connection: close\r\n\r\n", server.port).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    assert_eq!(stream.conn.peer_certificates().unwrap()[0], *cert.der());
    answer
}

#[test]
fn loopback_keeps_http_and_reports_faults_until_the_files_are_right() {
    let trial = Trial::new("local");
    let server = Served::new(&trial.0, 0);
    let _idle = TcpStream::connect((HERE, server.port)).unwrap();
    let host = format!("{HERE}:{}", server.port);
    let panel = || {
        let (status, answer) = ask(server.port, "GET /api/network", &[("Host", &host)]);
        assert_eq!(status, 200);
        answer
    };
    assert!(panel().contains("certificate file is missing"));
    fs::write(trial.0.join("chain"), "not PEM").unwrap();
    assert!(panel().contains("No PEM certificate"));
    trial.issue(DOMAIN, true);
    assert!(panel().contains("expired"));
    trial.issue("other.example.net", false);
    assert!(panel().contains("does not cover"));
    let cert = trial.issue("*.example.net", false);
    assert!(panel().contains(r#""wrong":null"#));
    let page = get(&server, HERE, &cert, "/", "");
    assert!(page.contains("data-local") && page.contains(&format!("https://{DOMAIN}:{}", server.port)));
    let next = trial.issue(DOMAIN, false);
    assert!(get(&server, HERE, &next, "/api/state", "").starts_with("HTTP/1.1 200"));
    assert!(get(&server, HERE, &next, "/", "Origin: http://officina.example.net\r\n").starts_with("HTTP/1.1 403"));
    assert_eq!(ask(server.port, "GET /", &[("Host", &format!("{DOMAIN}:{}", server.port))]).0, 403);
    fs::write(trial.0.join("key"), KeyPair::generate().unwrap().serialize_pem()).unwrap();
    assert!(panel().contains("does not match"));
}

#[cfg(target_os = "linux")]
#[test]
fn the_domain_does_not_make_another_device_local() {
    use officina::settings::Listen;
    use served::OUTSIDE;
    let trial = Trial::new("other");
    let cert = trial.issue(DOMAIN, false);
    let server = Served::new(&trial.0, 0);
    let told = server.set(Listen::All);
    let link = &told["links"][0];
    let base = format!("https://{DOMAIN}:{}", server.port);
    let path = link["url"].as_str().unwrap().strip_prefix(&base).unwrap();
    assert!(path.starts_with("/?key=") && link["qr"]["side"].is_number());
    assert_eq!(told["links"].as_array().unwrap().len(), 1);
    assert!(!get(&server, HERE, &cert, "/api/network?private=1", "").contains(DOMAIN));
    let phone = |path, headers| get(&server, OUTSIDE, &cert, path, headers);
    assert!(phone("/", "").starts_with("HTTP/1.1 403"));
    let paired = phone(path, "");
    assert!(paired.starts_with("HTTP/1.1 303") && paired.contains("HttpOnly; SameSite=None; Secure"));
    let cookie = paired.split_once("set-cookie: ").unwrap().1.split(';').next().unwrap();
    let headers = format!("Cookie: {cookie}\r\nOrigin: {base}\r\n");
    let page = phone("/", &headers);
    assert!(page.starts_with("HTTP/1.1 200") && !page.contains("data-local"));
    assert!(phone("/api/network", &headers).starts_with("HTTP/1.1 403"));
    server.network.forget().unwrap();
    assert!(phone("/", &headers).starts_with("HTTP/1.1 403"));
}
