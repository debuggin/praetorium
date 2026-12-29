//! Where praetorium's own data lies, and the one small settings file in that folder.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Another place for the data folder than the system's usual one.
pub const DATA: &str = "PRAETORIUM_DATA";
/// The port it listens on when nothing else is set and nobody has it.
pub const PORT: u16 = 8790;

/// `settings.toml`. All of it may be left out: it only says what cannot be found.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub port: Option<u16>,
    pub domain: Option<String>,
    pub lan_domain: Option<String>,
    pub certificate: Option<PathBuf>,
    pub key: Option<PathBuf>,
    /// The pages change this one themselves.
    pub network: Listen,
    /// `false`: only the homes and tools that are named here are looked at, and nothing is searched for.
    pub find: Option<bool>,
    /// More home folders of the three apps.
    pub claude: Vec<PathBuf>,
    pub codex: Vec<PathBuf>,
    pub antigravity: Vec<PathBuf>,
    /// Extra names and their stand-ins for pictures.
    pub private: std::collections::HashMap<String, String>,
    /// Where a tool listens and with which token, when no agent's settings say so.
    pub pensum: Option<Place>,
    pub tabula: Option<Place>,
    pub forma: Option<Place>,
    /// What is set for each plugin, by the name of its folder. src/plugins reads it.
    pub plugins: std::collections::BTreeMap<String, toml::Value>,
}

/// Where it listens: on loopback, or on all addresses of the machine.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Listen {
    #[default]
    Loopback,
    All,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Place {
    pub url: Option<String>,
    /// A file with the token and nothing else.
    pub token_file: Option<PathBuf>,
}

impl Settings {
    pub fn finds(&self) -> bool {
        self.find != Some(false)
    }

    /// The port that is set for this start or for all.
    pub fn own_port(&self) -> Result<Option<u16>, String> {
        let set = std::env::var("PRAETORIUM_PORT").ok().map(|port| port.parse()).transpose();
        Ok(set.map_err(|e: std::num::ParseIntError| e.to_string())?.or(self.port))
    }

    pub fn read(data: &Path) -> Result<Self, String> {
        let file = data.join("settings.toml");
        match std::fs::read_to_string(&file) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        }
    }
}

/// Writes this one setting. All else that the user wrote there, comments too, stays as it is.
pub fn keep_listen(data: &Path, listen: Listen) -> Result<(), String> {
    let file = data.join("settings.toml");
    let failed = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
    let text = match std::fs::read_to_string(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        text => text.map_err(|e| failed(&e))?,
    };
    let mut settings: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| failed(&e))?;
    settings["network"] = toml_edit::value(if listen == Listen::All { "all" } else { "loopback" });
    // Whole under another name first: a half-written file would keep praetorium from starting.
    let new = data.join("settings.toml.new");
    std::fs::write(&new, settings.to_string()).and_then(|()| std::fs::rename(&new, &file)).map_err(|e| failed(&e))
}

/// The user's home folder.
pub fn home() -> Result<PathBuf, String> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(name).map(PathBuf::from).ok_or_else(|| format!("{name} is not set, so there is no home folder to look in"))
}

/// The folder with the index, the settings and what says that praetorium runs.
pub fn data(home: &Path) -> PathBuf {
    set(DATA).unwrap_or_else(|| usual(home))
}

fn set(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from)
}

/// That folder when nobody names another.
pub fn usual(home: &Path) -> PathBuf {
    let base = if cfg!(windows) {
        set("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData/Local"))
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        set("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"))
    };
    base.join("praetorium")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_user_wrote_stays() {
        let folder = std::env::temp_dir().join(format!("praetorium-settings-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("settings.toml");
        assert_eq!(Settings::read(&folder).unwrap().network, Listen::Loopback, "without the file");
        let own = "# mine\nport = 8791 # not the usual one\n\n[pensum] # at home\nurl = \"http://127.0.0.1:1/mcp\"\n";
        std::fs::write(&file, own).unwrap();
        for listen in [Listen::All, Listen::Loopback] {
            keep_listen(&folder, listen).unwrap();
            let read = Settings::read(&folder).unwrap();
            assert_eq!((read.network, read.port), (listen, Some(8791)));
            let text = std::fs::read_to_string(&file).unwrap();
            let rest: String = text.split_inclusive('\n').filter(|line| !line.starts_with("network")).collect();
            assert_eq!(rest, own);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
