//! One-way substitutions for pictures, only on private requests.
use crate::homes::App;
use crate::network::{self, Network};
use crate::office::Office;
use regex::{Captures, Regex};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;
use std::process::Command;
use std::sync::LazyLock;

static MAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:[\w!#$%&'*+=?^{}|~-]+(?:\.[\w!#$%&'*+=?^{}|~-]+)*|"[^"\r\n]+")@(?:[\w-]+(?:\.[\w-]+)*|\[[\da-f:.]+\])"#)
        .unwrap()
});
static LAN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:(?:10\.\d{1,3}|192\.168|169\.254|172\.(?:1[6-9]|2[0-9]|3[01])|",
        r"100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7]))(?:\.\d{1,3}){2}|(?:f[cd][0-9a-f]{2}|fe[89ab][0-9a-f]):[0-9a-f:]+)\b"
    ))
    .unwrap()
});

#[derive(Default)]
pub struct Names {
    known: HashMap<String, String>,
    words: Option<Regex>,
    addresses: HashMap<String, String>,
    /// Private Usage keys refer to folders, even when several share a display name.
    homes: Vec<String>,
    /// Only paths returned by Code and its folder list. Two paths can look the same in a picture.
    paths: HashMap<String, Option<String>>,
}

impl Names {
    fn add(&mut self, name: &str, stand_in: &str) {
        let name = name.trim();
        if !name.is_empty()
            && let std::collections::hash_map::Entry::Vacant(place) = self.known.entry(name.to_lowercase())
        {
            place.insert(stand_in.into());
            self.words = None;
        }
    }

    fn login(&mut self, name: &str) {
        self.add(name.split_once('@').map_or(name, |(login, _)| login), "username");
    }

    /// The name and address in effect here, including settings that Git includes from other files.
    fn machine(&mut self, office: &Office) -> rusqlite::Result<()> {
        for (name, stand_in) in &office.settings.private {
            self.add(name, stand_in);
        }
        if let Some(domain) = &office.settings.domain {
            self.add(domain, "localhost");
        }
        if let Some(domain) = &office.settings.lan_domain {
            self.add(domain, "MACHINE");
        }
        if let Some(user) = office.user.file_name() {
            self.add(&user.to_string_lossy(), "username");
        }
        for key in ["USER", "USERNAME", "LOGNAME"] {
            if let Ok(user) = std::env::var(key) {
                self.add(&user, "username");
            }
        }
        for host in [sysinfo::System::host_name().ok(), std::env::var("COMPUTERNAME").ok(), std::env::var("HOSTNAME").ok()]
            .into_iter()
            .flatten()
        {
            self.add(&host, "MACHINE");
            if let Some((short, _)) = host.split_once('.') {
                self.add(short, "MACHINE");
            }
        }
        let mut git = Command::new("git");
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut git, windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
        if let Ok(out) = git.args(["config", "--null", "--get-regexp", r"^user\.(name|email)$"]).output() {
            for pair in String::from_utf8_lossy(&out.stdout).split('\0') {
                match pair.split_once('\n') {
                    Some(("user.name", name)) => self.add(name, "User"),
                    Some(("user.email", mail)) => self.login(mail),
                    _ => {}
                }
            }
        }
        if let Ok(networks) = sysinfo::Networks::new_with_refreshed_list() {
            for ip in networks.values().flat_map(|card| card.ip_networks()).map(|ip| ip.addr) {
                if !ip.is_loopback() && !ip.is_unspecified() {
                    let address = ip.to_string();
                    let alias = self.address(&address);
                    self.known.insert(address, alias);
                }
            }
        }
        // A home that has gone may still be named in the history.
        office.index.read(|c| {
            let mut old = c.prepare("SELECT DISTINCT account FROM agent")?;
            for name in old.query_map([], |row| row.get::<_, String>(0))? {
                self.add(&name?, "account");
            }
            Ok(())
        })
    }

    /// Homes may arrive, accounts may sign in, and the network key can change while the program runs.
    pub fn learn(&mut self, office: &Office, network: &Network) -> Result<(), ()> {
        if self.known.is_empty() {
            let mut machine = Names::default();
            machine.machine(office).map_err(|_| ())?;
            for home in office.homes.read().unwrap().iter() {
                machine.home_key(&format!("{}/{}", home.app.key(), home.account));
            }
            *self = machine;
        }
        for home in office.homes.read().unwrap().iter() {
            self.add(&home.account, "account");
            if let Some(folder) = home.path.file_name() {
                self.add(folder.to_string_lossy().trim_start_matches('.'), "account");
            }
            if let Some((_, parent)) = home.account.split_once(" in ") {
                self.add(parent, "account");
            }
        }
        office
            .index
            .read(|c| {
                let mut called = c.prepare_cached("SELECT account, name FROM called")?;
                let mut rows = called.query([])?;
                while let Some(row) = rows.next()? {
                    self.add(row.get_ref(0)?.as_str()?, "account");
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
            // Take whole ids first. Even a one-letter login must not change a link in the middle of a sentence.
            let ids = r"[pt]-[a-z0-9]{4,}|[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}";
            let mut words: Vec<_> = self.known.keys().map(|word| regex::escape(word)).collect();
            words.sort_by_key(|word| std::cmp::Reverse(word.len()));
            self.words = Some(Regex::new(&format!(r"(?i)\b(?:{ids}|{})\b", words.join("|"))).map_err(|_| ())?);
        }
        Ok(())
    }

    fn home_key(&mut self, home: &str) -> String {
        let slot = self.homes.iter().position(|known| known == home).unwrap_or_else(|| {
            self.homes.push(home.into());
            self.homes.len() - 1
        });
        format!("~{slot}")
    }

    /// Join the two Usage answers before replacing every folder name with "account".
    pub fn usage_keys(&mut self, path: &str, answer: &mut Value) {
        if path == "/api/allowances" {
            for row in answer.as_array_mut().into_iter().flatten() {
                let Some(app) = row["app"].as_str() else { continue };
                let homes = row["homes"].as_array().into_iter().flatten().filter_map(Value::as_str);
                row["keys"] = homes.map(|home| self.home_key(&format!("{app}/{home}"))).collect();
            }
        } else if path == "/api/used"
            && let Some(rows) = answer.pointer_mut("/account/all").and_then(Value::as_array_mut)
        {
            for row in rows {
                if let Some(name) = row["name"].as_str() {
                    row["key"] = self.home_key(name).into();
                }
            }
        }
    }

    pub fn account_filter(&self, filter: &str) -> String {
        filter
            .split('|')
            .map(|key| {
                let slot = key.strip_prefix('~').and_then(|n| n.parse::<usize>().ok());
                slot.and_then(|i| self.homes.get(i)).map_or(key, String::as_str)
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    /// Code sends back a folder, or a file below the base returned by Forma. Keep only paths
    /// that changed, never a general translation of words like "User" in arbitrary text.
    pub fn code_paths(&mut self, path: &str, answer: &Value) {
        if path == "/api/roots" {
            for root in answer.as_array().into_iter().flatten().filter_map(Value::as_str) {
                let mut shown = root.to_owned();
                self.text(&mut shown, "path");
                self.note_path(root, &shown);
            }
        } else if path == "/api/code"
            && let Some(base) = answer["base"].as_str()
        {
            let mut folder = base.to_owned();
            self.text(&mut folder, "base");
            self.note_path(base, &folder);
            for file in answer["files"].as_array().into_iter().flatten().filter_map(|file| file["path"].as_str()) {
                let mut shown = file.to_owned();
                self.text(&mut shown, "path");
                if file != shown {
                    self.note_path(&format!("{base}/{file}"), &format!("{folder}/{shown}"));
                }
            }
        }
    }

    fn note_path(&mut self, real: &str, shown: &str) {
        if shown != real {
            let real = real.replace('\\', "/");
            let known = self.paths.entry(shown.replace('\\', "/")).or_insert_with(|| Some(real.clone()));
            if known.as_ref() != Some(&real) {
                *known = None;
            }
        }
    }

    pub fn code_path(&self, asked: &str) -> Result<String, String> {
        let path = asked.replace('\\', "/");
        let mut base = path.as_str();
        loop {
            if let Some(real) = self.paths.get(base) {
                let real = real.as_ref().ok_or("Several folders have this name in private mode.")?;
                return Ok(format!("{real}{}", &path[base.len()..]));
            }
            let Some((parent, _)) = base.rsplit_once('/') else { return Ok(asked.into()) };
            base = parent;
        }
    }

    fn address(&mut self, real: &str) -> String {
        let n = self.addresses.len() + 1;
        self.addresses
            .entry(real.to_lowercase())
            .or_insert_with(|| if real.contains(':') { format!("2001:db8::{n:x}") } else { format!("192.0.2.{n}") })
            .clone()
    }

    fn text(&mut self, text: &mut String, field: &str) {
        if text.contains('@')
            && let Cow::Owned(changed) = MAIL.replace_all(text, "username@localhost")
        {
            *text = changed;
        }
        if (text.contains('.') || text.contains(':'))
            && let Cow::Owned(changed) = LAN.replace_all(text, |m: &Captures| self.address(&m[0]))
        {
            *text = changed;
        }
        let words = self.words.as_ref().unwrap();
        if let Cow::Owned(changed) = words.replace_all(text, |m: &Captures| {
            let key = m[0].to_lowercase();
            // An app's public name is also its default account. Keep the app, hide the folder and the account.
            if App::ALL.iter().any(|one| one.key() == key) && !matches!(field, "account" | "homes" | "called") {
                let before = &text[..m.get(0).unwrap().start()];
                if !before.ends_with(['.', '/', '\\']) {
                    return m[0].to_string();
                }
            }
            self.known.get(&key).cloned().unwrap_or_else(|| m[0].to_string())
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
                    && let Some(link) = map["url"].as_str()
                {
                    map["qr"] = network::drawn(link).unwrap_or_default();
                }
            }
            Value::Array(list) => list.iter_mut().for_each(|one| self.hide(one, field)),
            Value::String(text) => self.text(text, field),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn code_paths_match_whole_folders_and_never_guess_between_two() {
        let mut names = Names::default();
        names.add("North", "User");
        names.add("South", "User");
        names.words = Some(Regex::new(r"North|South").unwrap());
        names.code_paths("/api/code", &json!({"base": "D:/work", "files": [{"path":"North/src/main.rs"}]}));
        assert_eq!(names.code_path("D:/work/User/src/main.rs").unwrap(), "D:/work/North/src/main.rs");
        names.code_paths("/api/roots", &json!(["D:/North/port"]));
        assert_eq!(names.code_path(r"D:\User\port\a.rs").unwrap(), "D:/North/port/a.rs");
        assert_eq!(names.code_path("D:/User/portal/a.rs").unwrap(), "D:/User/portal/a.rs");
        names.code_paths("/api/roots", &json!(["D:/South/port"]));
        assert!(names.code_path("D:/User/port/a.rs").is_err());
    }
}
