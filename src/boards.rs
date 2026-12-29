//! A board stores places and references. The six cards without fixed places take the shape of the window.
use crate::plugins::is_name;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boards {
    version: u32,
    pub boards: Vec<Board>,
}

/// What a board is asked for by.
#[derive(Deserialize)]
pub struct Name {
    pub id: String,
    pub name: String,
}

/// The id of the board that is meant. The id is what the page copies: it stays when the board gets another name.
pub fn find(all: Vec<Name>, name: &str) -> Option<String> {
    let same = |one: &Name| one.name.trim().to_lowercase() == name.trim().to_lowercase();
    let at = all.iter().position(|one| one.id == name).or_else(|| all.iter().position(same))?;
    all.into_iter().nth(at).map(|one| one.id)
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub id: String,
    pub name: String,
    /// In the files of before, and of no use any more.
    #[serde(default, skip_serializing)]
    main: serde::de::IgnoredAny,
    cards: Option<Vec<Card>>,
    #[serde(default)]
    shelf: Vec<String>,
    /// The pages beside the cards, in their order: pages of plugins, written as their widgets are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pages: Vec<String>,
    /// The screen it was laid out for. It is shown the same in any window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    screen: Option<Screen>,
}

/// In the points a browser has there.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Screen {
    name: String,
    width: u16,
    height: u16,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Card {
    source: String,
    x: u8,
    y: u8,
    w: u8,
    h: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    was: Option<Board>,
    board: Option<Board>,
}

/// A widget or a page of a plugin. Whether it is there now does not count: its place says so itself, and it comes back with
/// the plugin.
fn of_plugin(s: &str) -> bool {
    s.split_once('/').is_some_and(|(plugin, part)| is_name(plugin) && is_name(part))
}

fn source(s: &str) -> bool {
    matches!(s, "waiting" | "crew" | "queue" | "day" | "load")
        || s.split_once(':').is_some_and(|(kind, what)| {
            let (view, query) = what.split_once('?').unwrap_or((what, ""));
            match kind {
                "plugin" => of_plugin(view),
                "task" | "agent" | "memory" | "search" => !what.trim().is_empty(),
                "list" => {
                    matches!(what, "work" | "claimed" | "next" | "finished" | "loaded")
                        || matches!(view, "tasks" | "agents" | "history" | "memories" | "code")
                }
                "chart" => {
                    matches!(what, "cpu" | "memory" | "gpu" | "disks" | "left" | "speed" | "asked" | "heat")
                        || matches!(view, "pace" | "course")
                }
                "graph" => {
                    view == "objects" && query.split('&').any(|q| q.strip_prefix("from=").is_some_and(|id| !id.is_empty()))
                }
                _ => false,
            }
        })
}

impl Boards {
    fn check(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!("boards.toml has an unknown version ({}).", self.version));
        }
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for board in &self.boards {
            if board.id.is_empty() || !board.id.bytes().all(|c| c.is_ascii_hexdigit()) || !ids.insert(&board.id) {
                return Err("boards.toml needs a different hexadecimal id for each board.".into());
            }
            if board.name.trim().is_empty() || !names.insert(board.name.trim().to_lowercase()) {
                return Err("Give each board in boards.toml a different name.".into());
            }
            if board.screen.as_ref().is_some_and(|s| s.name.trim().is_empty() || s.width == 0 || s.height == 0) {
                return Err("Give each screen in boards.toml a name, a width and a height.".into());
            }
            let mut sources = HashSet::new();
            let mut used = HashSet::new();
            for card in board.cards.iter().flatten() {
                let Card { source: s, x, y, w, h } = card;
                if !source(s)
                    || !sources.insert(s)
                    || *w == 0
                    || *h == 0
                    || x.saturating_add(*w) > 12
                    || y.saturating_add(*h) > 12
                    || (*x..x + w).any(|i| (*y..y + h).any(|j| !used.insert((i, j))))
                {
                    return Err("Check boards.toml for unknown, repeated or overlapping cards outside the 12 by 12 grid.".into());
                }
            }
            if board.shelf.iter().any(|s| !source(s) || !sources.insert(s)) {
                return Err("Check boards.toml for unknown or repeated pins.".into());
            }
            let mut pages = HashSet::new();
            if board.pages.iter().any(|s| !s.strip_prefix("plugin:").is_some_and(of_plugin) || !pages.insert(s)) {
                return Err("Check boards.toml for unknown or repeated pages.".into());
            }
        }
        Ok(())
    }

    pub fn read(data: &Path) -> Result<Self, String> {
        let text = match fs::read_to_string(data.join("boards.toml")) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self { version: 1, boards: vec![] }),
            Err(e) => return Err(format!("Cannot read boards.toml. {e}")),
        };
        let all: Self = toml::from_str(&text).map_err(|_| "Cannot read boards.toml. Check its contents.")?;
        all.check()?;
        Ok(all)
    }

    /// Compare just the board being edited, under the same lock as the read and replacement.
    /// A change to a different board in another window survives without a retry.
    pub fn change(data: &Path, change: Change) -> Result<Self, String> {
        static WRITE: Mutex<()> = Mutex::new(());
        let _guard = WRITE.lock().map_err(|_| "Cannot write boards.toml.")?;
        let mut all = Self::read(data)?;
        let Change { was, board } = change;
        let id = &was.as_ref().or(board.as_ref()).ok_or("No board given.")?.id;
        let at = all.boards.iter().position(|b| &b.id == id);
        if at.map(|n| &all.boards[n]) != was.as_ref() || board.as_ref().is_some_and(|b| &b.id != id) {
            return Err("This board changed in another window. Your change was not saved. Reopen the board and try again.".into());
        }
        match (at, board) {
            (Some(n), Some(board)) => all.boards[n] = board,
            (None, Some(board)) => all.boards.push(board),
            (Some(n), None) => {
                all.boards.remove(n);
            }
            _ => return Err("No such board.".into()),
        }
        all.check()?;
        let text = toml::to_string_pretty(&all).map_err(|e| format!("Cannot save boards.toml. {e}"))?;
        let new = data.join("boards.toml.new");
        fs::write(&new, text)
            .and_then(|()| fs::rename(new, data.join("boards.toml")))
            .map_err(|e| format!("Cannot save boards.toml. {e}"))?;
        Ok(all)
    }
}
