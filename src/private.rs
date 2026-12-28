//! Names for pictures. Only private requests use this table. An alias can come back in a filter or a path.
use crate::homes::App;
use crate::network::{self, Network};
use crate::office::Office;
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::process::Command;
use std::sync::LazyLock;

static MAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)(?:[\w!#$%&'*+/=?^{}|~+-]+(?:\.[\w!#$%&'*+/=?^{}|~+-]+)*|"[^"\r\n]+")@(?:[\w-]+(?:\.[\w-]+)*|\[[\da-f:.]+\])"#,
    )
    .unwrap()
});
static LAN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:(?:10|192\.168|169\.254|172\.(?:1[6-9]|2[0-9]|3[01])|100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7]))(?:\.\d{1,3}){2,3}|(?:f[cd][0-9a-f]{2}|fe[89ab][0-9a-f]):[0-9a-f:]+)\b").unwrap()
});

#[derive(Default)]
pub struct Names {
    // A spelling as found on the machine, and its replacement. Keys are folded so the same name always looks the same.
    known: HashMap<String, (String, String)>,
    words: Option<Regex>,
    addresses: HashMap<String, String>,
}

fn app(name: &str) -> bool {
    App::ALL.iter().any(|one| one.key() == name)
}

impl Names {
    fn add(&mut self, name: &str, kind: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let key = name.to_lowercase();
        let n = self.known.len() + 1;
        if let std::collections::hash_map::Entry::Vacant(place) = self.known.entry(key) {
            place.insert((name.to_owned(), format!("{kind}{n:02}")));
            self.words = None;
        }
    }

    fn login(&mut self, name: &str) {
        self.add(name.split_once('@').map_or(name, |(login, _)| login), "river");
    }

    /// The name and address in effect here, including settings that Git includes from other files.
    fn machine(&mut self, office: &Office) -> rusqlite::Result<()> {
        if let Some(user) = office.user.file_name() {
            self.add(&user.to_string_lossy(), "river");
        }
        for key in ["USER", "USERNAME", "LOGNAME"] {
            if let Ok(user) = std::env::var(key) {
                self.add(&user, "river");
            }
        }
        for host in [sysinfo::System::host_name().ok(), std::env::var("COMPUTERNAME").ok(), std::env::var("HOSTNAME").ok()]
            .into_iter()
            .flatten()
        {
            self.add(&host, "studio");
            if let Some((short, _)) = host.split_once('.') {
                self.add(short, "studio");
            }
        }
        let mut git = Command::new("git");
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut git, windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
        if let Ok(out) = git.args(["config", "--null", "--get-regexp", r"^user\.(name|email)$"]).output() {
            for pair in String::from_utf8_lossy(&out.stdout).split('\0') {
                if let Some((_, name)) = pair.split_once('\n') {
                    self.login(name);
                }
            }
        }
        if let Ok(networks) = sysinfo::Networks::new_with_refreshed_list() {
            for ip in networks.values().flat_map(|card| card.ip_networks()).map(|ip| ip.addr) {
                if !ip.is_loopback() && !ip.is_unspecified() {
                    let address = ip.to_string();
                    let alias = self.address(&address);
                    self.known.insert(address.clone(), (address, alias));
                }
            }
        }
        // A home that has gone may still be named in the history.
        office.index.read(|c| {
            let mut old = c.prepare("SELECT DISTINCT account FROM agent ORDER BY account")?;
            for name in old.query_map([], |row| row.get::<_, String>(0))? {
                self.add(&name?, "harbour");
            }
            Ok(())
        })
    }

    /// Homes may arrive, accounts may sign in, and the network key can change while the program runs.
    pub fn learn(&mut self, office: &Office, network: &Network) -> Result<(), ()> {
        if self.known.is_empty() {
            self.machine(office).map_err(|_| ())?;
        }
        for home in office.homes.read().unwrap().iter() {
            self.add(&home.account, "harbour");
            if let Some(folder) = home.path.file_name() {
                self.add(folder.to_string_lossy().trim_start_matches('.'), "harbour");
            }
            if let Some((_, parent)) = home.account.split_once(" in ") {
                self.add(parent, "harbour");
            }
        }
        office
            .index
            .read(|c| {
                let mut called = c.prepare_cached("SELECT account, name FROM called")?;
                let mut rows = called.query([])?;
                while let Some(row) = rows.next()? {
                    self.add(row.get_ref(0)?.as_str()?, "harbour");
                    if let Some(name) = row.get::<_, Option<String>>(1)? {
                        self.login(&name);
                    }
                }
                Ok(())
            })
            .map_err(|_| ())?;
        if let Some(key) = network.key() {
            self.add(&key, "samplelink");
        }
        if self.words.is_none() {
            // The app's public name is also its default account. As a name for the app it must stay.
            let mut words: Vec<_> = self.known.keys().filter(|word| !app(word)).map(|word| regex::escape(word)).collect();
            words.sort_by_key(|word| std::cmp::Reverse(word.len()));
            self.words = Some(Regex::new(&format!(r"(?i)\b(?:{})\b", words.join("|"))).map_err(|_| ())?);
        }
        Ok(())
    }

    fn address(&mut self, real: &str) -> String {
        let n = self.addresses.len() + 1;
        self.addresses
            .entry(real.to_lowercase())
            .or_insert_with(|| {
                if real.contains('@') {
                    format!("sailor{n:02}@example.org")
                } else if real.contains(':') {
                    format!("2001:db8::{n:x}")
                } else {
                    format!("192.0.2.{n}")
                }
            })
            .clone()
    }

    pub fn text(&mut self, text: &mut String) {
        if text.contains('@') {
            *text = MAIL.replace_all(text, |m: &regex::Captures| self.address(&m[0])).into_owned();
        }
        if text.contains('.') || text.contains(':') {
            if let std::borrow::Cow::Owned(changed) = LAN.replace_all(text, |m: &regex::Captures| self.address(&m[0])) {
                *text = changed;
            }
        }
        let words = self.words.as_ref().unwrap();
        if let std::borrow::Cow::Owned(changed) = words.replace_all(text, |m: &regex::Captures| {
            self.known.get(&m[0].to_lowercase()).map_or_else(|| "river".into(), |(_, alias)| alias.clone())
        }) {
            *text = changed;
        }
    }

    /// Work on decoded strings, so that the slashes of paths and the escapes in a second JSON text need no special case.
    pub fn hide(&mut self, value: &mut Value, field: &str) {
        match value {
            Value::Object(map) => {
                for (key, value) in map.iter_mut() {
                    self.hide(value, key);
                }
                if map.contains_key("qr")
                    && let Some(link) = map["links"][0].as_str()
                {
                    map["qr"] = network::drawn(link).unwrap_or_default();
                }
            }
            Value::Array(list) => list.iter_mut().for_each(|one| self.hide(one, field)),
            Value::String(text) => {
                if matches!(field, "account" | "homes" | "called") && app(text) {
                    if let Some((_, alias)) = self.known.get(text) {
                        *text = alias.clone();
                    }
                } else if field == "name"
                    && let Some((key, folder)) = text.split_once('/')
                    && app(key)
                    && app(folder)
                    && let Some((_, alias)) = self.known.get(folder)
                {
                    *text = format!("{key}/{alias}");
                } else {
                    self.text(text);
                }
            }
            _ => {}
        }
    }

    /// The browser can send a displayed folder back alone, among several accounts, or inside a path.
    pub fn original(&self, value: &str) -> String {
        let mut original = value.to_owned();
        for (name, alias) in self.known.values() {
            if original.contains(alias) {
                original = original.replace(alias, name);
            }
        }
        original
    }
}
