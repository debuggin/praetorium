//! Where officina's own data lies, and the one small settings file in that folder.

use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Another place for the data folder than the system's usual one.
pub const DATA: &str = "OFFICINA_DATA";
/// The port it listens on when nothing else is set and nobody has it.
pub const PORT: u16 = 8790;

/// `settings.toml`. All of it may be left out: it only says what cannot be found.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub port: Option<u16>,
    /// `false`: only the homes and tools that are named here are looked at, and nothing is searched for.
    pub find: Option<bool>,
    /// More home folders of the three apps.
    pub claude: Vec<PathBuf>,
    pub codex: Vec<PathBuf>,
    pub antigravity: Vec<PathBuf>,
    /// Where a tool listens and with which token, when no agent's settings say so.
    pub pensum: Option<Place>,
    pub tabula: Option<Place>,
    pub forma: Option<Place>,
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

    pub fn read(data: &Path) -> Result<Self, String> {
        let file = data.join("settings.toml");
        match std::fs::read_to_string(&file) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        }
    }
}

/// The user's home folder.
pub fn home() -> Result<PathBuf, String> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(name).map(PathBuf::from).ok_or_else(|| format!("{name} is not set, so there is no home folder to look in"))
}

/// The folder with the index, the settings and what says that officina runs.
pub fn data(home: &Path) -> PathBuf {
    let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    if let Some(folder) = set(DATA) {
        return folder;
    }
    let base = if cfg!(windows) {
        set("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData/Local"))
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        set("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"))
    };
    base.join("officina")
}
