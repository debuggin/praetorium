//! Finds the home folders of the apps that agents run in: any number of accounts of each, or none.

use crate::settings::Settings;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum App {
    Claude,
    Codex,
    Antigravity,
}

impl App {
    pub const ALL: [App; 3] = [App::Claude, App::Codex, App::Antigravity];

    pub fn key(self) -> &'static str {
        match self {
            App::Claude => "claude",
            App::Codex => "codex",
            App::Antigravity => "antigravity",
        }
    }
}

/// The home of one account of one app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Home {
    pub app: App,
    pub path: PathBuf,
    /// What tells this account from the others of the app: the name of its folder.
    pub account: String,
}

/// In WSL the Linux apps share their own homes with the container. The other homes are records only.
pub fn apps() -> Option<PathBuf> {
    std::env::var_os("PRAETORIUM_APPS").map(PathBuf::from)
}

/// Whether a folder has what the app keeps in its home.
fn is_home(app: App, path: &Path) -> bool {
    let has = |name: &str| path.join(name).exists();
    match app {
        App::Claude => has("projects") || has("sessions"),
        App::Codex => has("sessions") || has("archived_sessions"),
        App::Antigravity => has("conversations") || has("conversation_summaries.db"),
    }
}

fn folders(of: &Path, start: &str) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(of).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> =
        entries.filter(|e| e.file_name().to_string_lossy().starts_with(start)).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    found.sort();
    found
}

/// All homes there are: at the usual places, where `named` points (the apps' own environment variables, seen in this
/// program or in a running agent), and where the settings say.
pub fn find(user: &Path, named: &[(App, PathBuf)], settings: &Settings) -> Vec<Home> {
    let apps = apps();
    let mut places: Vec<(App, PathBuf)> = Vec::new();
    if settings.finds() {
        for root in std::iter::once(user).chain(apps.as_deref()) {
            places.extend(folders(root, ".claude").into_iter().map(|p| (App::Claude, p)));
            places.push((App::Claude, root.join(".config/claude")));
            places.extend(folders(root, ".codex").into_iter().map(|p| (App::Codex, p)));
            let gemini = if apps.is_some() { folders(root, ".gemini") } else { vec![root.join(".gemini")] };
            for dir in gemini {
                places.extend(folders(&dir, "antigravity").into_iter().map(|p| (App::Antigravity, p)));
            }
        }
        places.extend(named.iter().cloned());
    }
    for (app, set) in [(App::Claude, &settings.claude), (App::Codex, &settings.codex), (App::Antigravity, &settings.antigravity)]
    {
        places.extend(set.iter().map(|p| (app, p.clone())));
    }
    let mut homes: Vec<Home> = Vec::new();
    let mut known = Vec::new();
    for (app, path) in places {
        // A signed-in app need never have started a conversation.
        let linux = apps.as_ref().is_some_and(|root| path.starts_with(root));
        if !is_home(app, &path) && !(linux && path.is_dir()) {
            continue;
        }
        let real = path.canonicalize().unwrap_or_else(|_| path.clone());
        if known.contains(&(app, real.clone())) {
            continue;
        }
        known.push((app, real));
        let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().trim_start_matches('.').to_string()).unwrap_or_default();
        let taken = |account: &str| homes.iter().any(|h| h.app == app && h.account == account);
        let mut account = name(&path);
        if linux {
            account.push_str(" in WSL");
        }
        if taken(&account) {
            let base = format!("{account} in {}", path.parent().map(name).unwrap_or_default());
            account = base.clone();
            let mut n = 2;
            while taken(&account) {
                account = format!("{base} {n}");
                n += 1;
            }
        }
        homes.push(Home { app, path, account });
    }
    homes
}

/// Where the apps' own environment variables point.
pub fn named_by(value: impl Fn(&str) -> Option<String>) -> Vec<(App, PathBuf)> {
    [("CLAUDE_CONFIG_DIR", App::Claude), ("CODEX_HOME", App::Codex)]
        .into_iter()
        .filter_map(|(name, app)| value(name).filter(|v| !v.is_empty()).map(|v| (app, PathBuf::from(v))))
        .collect()
}
