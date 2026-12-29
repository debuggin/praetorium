//! The three tools: where they listen, and the one way to ask them. Only calls that read can be sent.

pub mod forma;
pub mod pensum;
pub mod tabula;

use crate::homes::{App, Home};
use crate::settings::{Place, Settings};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Pensum,
    Tabula,
    Forma,
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Pensum, Tool::Tabula, Tool::Forma];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Pensum => "pensum",
            Tool::Tabula => "tabula",
            Tool::Forma => "forma",
        }
    }

    /// The calls that change nothing. No other is ever sent.
    pub const fn reads(self) -> &'static [&'static str] {
        match self {
            Tool::Pensum => &["read", "find"],
            Tool::Tabula => &["recall", "read", "list"],
            Tool::Forma => &["grep", "searches"],
        }
    }

    /// Where it listens when nobody set it up otherwise.
    fn usual(self) -> &'static str {
        match self {
            Tool::Pensum => "http://127.0.0.1:8770/mcp",
            Tool::Tabula => "http://127.0.0.1:8769/mcp",
            Tool::Forma => "http://127.0.0.1:8771/mcp",
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Seat {
    pub url: String,
    /// The whole header. It is never shown, so this type has no Debug.
    authorization: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    /// The tool cannot be reached, and why.
    Away(String),
    /// The tool answered that it cannot do this.
    Said(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (Refusal::Away(text) | Refusal::Said(text)) = self;
        f.write_str(text)
    }
}

pub struct Tools {
    http: ureq::Agent,
    seats: RwLock<HashMap<Tool, Seat>>,
}

impl Tools {
    pub fn new(seats: HashMap<Tool, Seat>) -> Self {
        Self { http: agent(Duration::from_secs(90), 3), seats: RwLock::new(seats) }
    }

    pub fn seat(&self, seats: HashMap<Tool, Seat>) {
        *self.seats.write().unwrap() = seats;
    }

    pub fn url(&self, tool: Tool) -> Option<String> {
        self.seats.read().unwrap().get(&tool).map(|seat| seat.url.clone())
    }

    /// Asks a tool and gives the text of its answer. This is the only place that sends anything to a tool.
    pub fn ask(&self, tool: Tool, call: &str, arguments: Value) -> Result<String, Refusal> {
        if !tool.reads().contains(&call) {
            return Err(Refusal::Said(format!("Praetorium only reads, so it does not send {call} to {}.", tool.name())));
        }
        let name = tool.name();
        let seat = self.seats.read().unwrap().get(&tool).cloned();
        let seat =
            seat.ok_or_else(|| Refusal::Away(format!("No address of {name} is known. The file settings.toml can name one.")))?;
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": call, "arguments": arguments}});
        let mut request = self
            .http
            .post(&seat.url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream");
        if let Some(authorization) = &seat.authorization {
            request = request.header("Authorization", authorization);
        }
        let away = |why: String| Refusal::Away(format!("{name} does not answer at {}: {why}", seat.url));
        let mut answer = request.send(body.to_string()).map_err(|e| away(reason(&e)))?;
        let status = answer.status();
        let text = answer.body_mut().with_config().limit(1 << 28).read_to_string().map_err(|e| away(e.to_string()))?;
        if status == 401 || status == 403 {
            return Err(Refusal::Away(format!(
                "{name} at {} refuses the token. Name a file with the right one in settings.toml, as token_file below [{name}].",
                seat.url
            )));
        }
        let message = said(&text).ok_or_else(|| away(format!("status {status}, and no answer that can be read")))?;
        if let Some(error) = message["error"]["message"].as_str() {
            return Err(Refusal::Said(error.to_string()));
        }
        let result = &message["result"];
        let text = crate::readers::text_of(&result["content"]);
        if result["isError"] == true { Err(Refusal::Said(text)) } else { Ok(text) }
    }
}

/// What asks a tool, or the source of a plugin, and waits so long at most. No proxy: what is asked and answered stays between
/// this program and the one it asks. So many lines to each are kept for the next question. That is only for one that never closes
/// a line by itself: it could do so just when that question goes out, which would be lost.
pub(crate) fn agent(longest: Duration, kept: usize) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .proxy(None)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(3)))
        .timeout_global(Some(longest))
        .max_idle_connections_per_host(kept)
        .max_redirects(0);
    #[cfg(any(windows, target_os = "macos"))]
    let config = {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
        let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
        config.tls_config(tls)
    };
    config.build().into()
}

/// An address on the user's machine as it is reached from here. In Docker on a Mac that machine has another name.
pub(crate) fn reached(url: String) -> String {
    if std::env::var_os("PRAETORIUM_PUBLISH").is_some() {
        for host in ["127.0.0.1", "localhost"] {
            if let Some(rest) = url.strip_prefix(&format!("http://{host}:")) {
                return format!("http://host.docker.internal:{rest}");
            }
        }
    }
    url
}

/// Why nobody answered, in plain words where the usual reasons are known.
pub(crate) fn reason(e: &ureq::Error) -> String {
    use std::io::ErrorKind;
    match e {
        ureq::Error::Io(io) if io.kind() == ErrorKind::ConnectionRefused => "nothing listens there, so it is not running".into(),
        ureq::Error::ConnectionFailed | ureq::Error::Timeout(_) => "it cannot be reached in time".into(),
        e => e.to_string(),
    }
}

/// The JSON-RPC message of an answer, which comes as it is or as the last event of a stream.
fn said(text: &str) -> Option<Value> {
    serde_json::from_str(text).ok().or_else(|| {
        text.lines().rev().filter_map(|line| line.strip_prefix("data:")).find_map(|data| serde_json::from_str(data.trim()).ok())
    })
}

/// Finds where the tools listen: what the settings say, else what an agent's own settings say, else the usual address.
pub fn locate(user: &Path, homes: &[Home], projects: &[PathBuf], settings: &Settings) -> Result<HashMap<Tool, Seat>, String> {
    let mut known: Vec<(String, Seat)> = Vec::new();
    let mut files = Vec::new();
    // In the WSL container Claude's settings are for the account address alone.
    if crate::homes::apps().is_none() {
        files.push(user.join(".claude.json"));
        files.extend(homes.iter().filter(|h| h.app == App::Claude).map(|h| h.path.join(".claude.json")));
    }
    files.extend([user.join(".gemini/config/mcp_config.json"), user.join(".gemini/settings.json")]);
    files.extend(homes.iter().filter(|h| h.app == App::Antigravity).map(|h| h.path.join("mcp_config.json")));
    files.extend(projects.iter().map(|p| p.join(".mcp.json")));
    if !settings.finds() {
        files.clear();
    }
    for home in homes.iter().filter(|h| h.app == App::Codex && settings.finds()) {
        from_codex(&home.path.join("config.toml"), &mut known);
    }
    for file in files {
        let Some(value) = std::fs::read(file).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok()) else { continue };
        from_json(&value["mcpServers"], &mut known);
        for project in value["projects"].as_object().into_iter().flat_map(|all| all.values()) {
            from_json(&project["mcpServers"], &mut known);
        }
    }
    let mut seats = HashMap::new();
    for (tool, set) in Tool::ALL.into_iter().zip([&settings.pensum, &settings.tabula, &settings.forma]) {
        let of_tool = |(name, _): &&(String, Seat)| crate::readers::tool_of(name) == Some(tool.name());
        // One with a token before one without.
        let found =
            known.iter().filter(of_tool).max_by_key(|(_, seat)| seat.authorization.is_some()).map(|(_, seat)| seat.clone());
        let Some(url) = found
            .as_ref()
            .map(|seat| seat.url.clone())
            .or_else(|| settings.finds().then(|| tool.usual().into()))
            .or_else(|| set.as_ref()?.url.clone())
        else {
            continue;
        };
        let mut seat = found.unwrap_or(Seat { url, authorization: None });
        if let Some(Place { url, token_file }) = set {
            seat.url = url.clone().unwrap_or(seat.url);
            if let Some(file) = token_file {
                let token = std::fs::read_to_string(file)
                    .map_err(|e| format!("settings.toml, [{}]: {}: {e}", tool.name(), file.display()))?;
                seat.authorization = Some(format!("Bearer {}", token.trim()));
            }
        }
        seat.url = reached(seat.url);
        seats.insert(tool, seat);
    }
    Ok(seats)
}

fn from_json(servers: &Value, known: &mut Vec<(String, Seat)>) {
    for (name, server) in servers.as_object().into_iter().flatten() {
        let url = ["url", "serverUrl", "httpUrl"].iter().find_map(|key| server[*key].as_str());
        let headers = server["headers"].as_object();
        let header = headers.and_then(|all| all.iter().find(|(name, _)| name.eq_ignore_ascii_case("authorization")));
        let authorization = header.and_then(|(_, value)| value.as_str()).map(filled);
        known.extend(url.map(|url| (name.clone(), Seat { url: filled(url), authorization })));
    }
}

fn from_codex(file: &Path, known: &mut Vec<(String, Seat)>) {
    let Some(config) = std::fs::read_to_string(file).ok().and_then(|text| text.parse::<toml::Table>().ok()) else { return };
    let servers = config.get("mcp_servers").and_then(|all| all.as_table());
    for (name, server) in servers.into_iter().flatten() {
        let text = |value: Option<&toml::Value>| value.and_then(|v| v.as_str()).map(str::to_string);
        let headers = server.get("http_headers").and_then(|all| all.as_table());
        let header = headers.and_then(|all| all.iter().find(|(name, _)| name.eq_ignore_ascii_case("authorization")));
        let named = text(server.get("bearer_token_env_var")).and_then(|name| std::env::var(name).ok());
        let authorization = text(header.map(|(_, value)| value)).or(named.map(|token| format!("Bearer {token}")));
        known.extend(text(server.get("url")).map(|url| (name.clone(), Seat { url, authorization })));
    }
}

/// Puts the values of environment variables where a setting names them as `${NAME}`.
fn filled(text: &str) -> String {
    let mut full = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("${") {
        let Some((name, behind)) = after.split_once('}') else { break };
        let (name, otherwise) = name.split_once(":-").unwrap_or((name, ""));
        full.push_str(before);
        full.push_str(&std::env::var(name).unwrap_or_else(|_| otherwise.to_string()));
        rest = behind;
    }
    full + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// A server that takes down every request it gets and answers "ok".
    fn listener() -> (String, std::sync::mpsc::Receiver<String>) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/mcp", server.local_addr().unwrap());
        let (send, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for mut stream in server.incoming().flatten() {
                let (mut request, mut part) = (String::new(), [0; 4096]);
                while !request.ends_with("}}}") {
                    let read = stream.read(&mut part).unwrap_or(0);
                    if read == 0 {
                        break;
                    }
                    request.push_str(&String::from_utf8_lossy(&part[..read]));
                }
                let body = r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"ok"}],"isError":false}}"#;
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = send.send(request);
            }
        });
        (url, heard)
    }

    #[test]
    fn no_writing_call_can_be_sent() {
        let (url, heard) = listener();
        let seats = Tool::ALL.map(|tool| (tool, Seat { url: url.clone(), authorization: None }));
        let tools = Tools::new(seats.into());
        let writing = [
            (Tool::Pensum, &["add", "change", "claim", "close", "comment", "complete"][..]),
            (Tool::Tabula, &["remember", "change", "forget", "link"][..]),
            (Tool::Forma, &["check_change", "write"][..]),
        ];
        for (tool, calls) in writing {
            for call in calls.iter().chain(&["", "READ", "read ", "tools/list"]) {
                assert!(matches!(tools.ask(tool, call, json!({"id": "x"})), Err(Refusal::Said(_))), "{call}");
            }
        }
        assert!(heard.try_recv().is_err(), "nothing reached the server");
        for tool in Tool::ALL {
            for call in tool.reads() {
                assert_eq!(tools.ask(tool, call, json!({"x": {}})), Ok("ok".into()));
                assert!(heard.recv().unwrap().contains(&format!("\"name\":\"{call}\"")));
            }
        }
    }

    #[test]
    fn a_tool_that_is_away_says_so() {
        let seat = Seat { url: "http://127.0.0.1:1/mcp".into(), authorization: None };
        let tools = Tools::new([(Tool::Pensum, seat)].into());
        let Err(Refusal::Away(why)) = tools.ask(Tool::Pensum, "read", json!({})) else { panic!("nobody is there") };
        assert!(why.starts_with("pensum does not answer at http://127.0.0.1:1/mcp: ") && !why.contains("os error"), "{why}");
        assert!(matches!(tools.ask(Tool::Tabula, "read", json!({})), Err(Refusal::Away(_))));
    }
}
