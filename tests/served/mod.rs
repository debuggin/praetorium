//! Officina's pages, served as the program serves them. Instead of all addresses it opens 127.0.0.2: that is another
//! address for it, and no firewall asks about it.

#![allow(dead_code)]

use officina::network::{self, Network};
use officina::office::Office;
use officina::settings::Listen;
use officina::web::{Site, site};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::Path;
use std::sync::Arc;

pub const HERE: Ipv4Addr = Ipv4Addr::LOCALHOST;
pub const OUTSIDE: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

pub struct Served {
    pub port: u16,
    pub office: Arc<Office>,
    pub network: Arc<Network>,
    _runtime: tokio::runtime::Runtime,
}

impl Served {
    /// Starts on what the folder holds. With port 0 the system chooses one.
    pub fn new(folder: &Path, port: u16) -> Self {
        std::fs::create_dir_all(folder).unwrap();
        if !folder.join("settings.toml").exists() {
            std::fs::write(folder.join("settings.toml"), "find = false\n").unwrap();
        }
        let office = Office::open(folder.into(), folder.into()).unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let resolve = |name: &str| match name {
            "localhost.example.net" => vec![HERE.into(), std::net::Ipv6Addr::LOCALHOST.into()],
            "officina.example.net" => vec![HERE.into(), Ipv4Addr::new(192, 0, 2, 1).into()],
            _ => vec![],
        };
        let (door, network) =
            runtime.block_on(network::open_with(folder, Some(port), &office.settings, OUTSIDE, resolve)).unwrap();
        let stop = Arc::new(tokio::sync::Notify::new());
        let site = site(Site { office: office.clone(), network: network.clone(), secret: "known".into(), stop });
        runtime.spawn(async move { axum::serve(door, site).await });
        Self { port: network.port, office, network, _runtime: runtime }
    }

    /// Sets it as the page does, and gives what the page is told.
    pub fn set(&self, listen: Listen) -> serde_json::Value {
        let body = serde_json::json!({ "listen": listen }).to_string();
        let own = format!("{HERE}:{}", self.port);
        let mut stream = TcpStream::connect((HERE, self.port)).unwrap();
        let length = body.len();
        write!(stream, "POST /api/network HTTP/1.1\r\nHost: {own}\r\nOrigin: http://{own}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}").unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap()
    }
}

pub fn ask(port: u16, request: &str, headers: &[(&str, &str)]) -> (u16, String) {
    ask_at(HERE, port, request, headers)
}

pub fn ask_at(address: Ipv4Addr, port: u16, request: &str, headers: &[(&str, &str)]) -> (u16, String) {
    let mut stream = TcpStream::connect((address, port)).unwrap();
    let headers: String = headers.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
    write!(stream, "{request} HTTP/1.1\r\n{headers}Content-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    // One that streams is asked only for how it begins.
    let mut answer = Vec::new();
    let mut part = [0; 4096];
    while !(request.contains("/api/news") && answer.starts_with(b"HTTP/1.1 200")) {
        match stream.read(&mut part).unwrap() {
            0 => break,
            n => answer.extend_from_slice(&part[..n]),
        }
    }
    let answer = String::from_utf8_lossy(&answer).into_owned();
    (answer.split(' ').nth(1).unwrap().parse().unwrap(), answer)
}
