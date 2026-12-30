//! Hears from the system which files of the homes change, so that they are read at once and nothing is searched through
//! for it. What the system leaves out, a look at intervals finds.

use crate::homes::{App, Home};
use crate::index::Index;
use crate::live::Living;
use crate::when;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant, SystemTime};

pub struct Eyes {
    /// None when the system offers nothing of the kind; the looks at intervals are enough then.
    watcher: Option<RecommendedWatcher>,
    heard: Receiver<PathBuf>,
    on: HashSet<PathBuf>,
}

impl Eyes {
    pub fn new() -> Self {
        let (send, heard) = channel();
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event
                && !matches!(event.kind, EventKind::Access(_))
            {
                for path in event.paths {
                    let _ = send.send(path);
                }
            }
        });
        Self { watcher: watcher.ok(), heard, on: HashSet::new() }
    }

    /// Looks at the folders of these homes too, as far as they are there.
    pub fn open(&mut self, homes: &[Home]) {
        use RecursiveMode::{NonRecursive, Recursive};
        if std::env::var("PRAETORIUM_CONTAINER").as_deref() == Ok("windows") {
            return;
        }
        let Some(watcher) = &mut self.watcher else { return };
        for home in homes {
            let folders: &[(&str, RecursiveMode)] = match home.app {
                App::Claude => &[("projects", Recursive), ("sessions", NonRecursive)],
                App::Codex => &[("sessions", Recursive)],
                App::Antigravity => &[("", NonRecursive), ("conversations", NonRecursive)],
            };
            for (name, mode) in folders {
                let folder = if name.is_empty() { home.path.clone() } else { home.path.join(name) };
                if !self.on.contains(&folder) && folder.is_dir() && watcher.watch(&folder, *mode).is_ok() {
                    self.on.insert(folder);
                }
            }
        }
    }

    /// The files that changed. It waits for the first at most as long as `most` says, and then a moment for those that
    /// come together with it.
    pub fn wait(&self, most: impl Fn() -> Duration) -> Vec<PathBuf> {
        let since = Instant::now();
        let mut found = HashSet::new();
        while found.is_empty() {
            match self.heard.recv_timeout(Duration::from_millis(250)) {
                Ok(path) => {
                    found.insert(path);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(250)),
            }
            if since.elapsed() >= most() {
                break;
            }
        }
        if !found.is_empty() {
            std::thread::sleep(Duration::from_millis(60));
        }
        found.extend(self.heard.try_iter());
        found.into_iter().collect()
    }
}

impl Default for Eyes {
    fn default() -> Self {
        Self::new()
    }
}

/// A Windows share sends no notifications. A folder's time tells of new names, but says nothing about
/// appends. Follow growing records separately and check a few of the rest on each turn.
#[derive(Default)]
pub struct Share {
    folders: HashMap<PathBuf, SystemTime>,
    known: HashSet<PathBuf>,
    older: VecDeque<PathBuf>,
    quiet: VecDeque<(PathBuf, usize)>,
    // An app can create an empty file well before it writes the first line.
    new: HashMap<PathBuf, Instant>,
}

impl Share {
    pub fn first(&mut self, index: &Index, homes: &[Home]) -> rusqlite::Result<Vec<PathBuf>> {
        let marks = index.marks()?;
        let since = when::now() - 86_400_000;
        let mut files = self.discover(homes);
        files.retain(|file| {
            marks.get(file.to_string_lossy().as_ref()).is_none_or(|mark| crate::scan::changed_at(&mark.stamp) >= since)
        });
        // Include transcripts that disappeared while the server was away.
        files.extend(marks.keys().filter(|name| name.ends_with(".jsonl")).map(PathBuf::from).filter(|p| !self.known.contains(p)));
        Ok(files)
    }

    /// `living` are those that work as far as is known. Their records are looked at on every turn however long they are
    /// silent, since one can write again after an hour in a long step.
    pub fn poll(&mut self, index: &Index, homes: &[Home], living: &Living, discover: bool) -> rusqlite::Result<Vec<PathBuf>> {
        if discover {
            let paths = self.discover(homes);
            self.new.extend(paths.into_iter().map(|path| (path, Instant::now())));
        }
        self.new.retain(|_, at| at.elapsed() < Duration::from_secs(300));
        let mut files: Vec<_> = self.new.keys().cloned().collect();
        let count = self.older.len().min(4);
        files.extend(self.older.iter().take(count).cloned());
        self.older.rotate_left(count);
        index.read(|c| {
            let mut active = c.prepare_cached("SELECT file FROM agent WHERE updated > ? AND file IS NOT NULL")?;
            for file in active.query_map([when::now() - 600_000], |r| r.get::<_, String>(0))? {
                files.push(file?.into());
            }
            // Each with its subagents that have not answered yet.
            let mut works = c.prepare_cached(
                "SELECT file FROM agent WHERE file IS NOT NULL AND (id = ?1 OR id > ?1 || '/' AND id < ?1 || '0' AND turn = 'open')",
            )?;
            for id in living.agents.keys() {
                for file in works.query_map([id], |r| r.get::<_, String>(0))? {
                    files.push(file?.into());
                }
            }
            Ok(files)
        })
    }

    fn discover(&mut self, homes: &[Home]) -> Vec<PathBuf> {
        let mut files = Vec::new();
        // The directories below a Claude project belong to individual conversations. After a quiet
        // hour look at these in turn. A new project or a new conversation still shows on every look.
        for _ in 0..self.quiet.len().min(6) {
            let (folder, depth) = self.quiet.pop_front().unwrap();
            self.list(&folder, depth, &mut files);
            if self.folders.contains_key(&folder) {
                self.quiet.push_back((folder, depth));
            }
        }
        for home in homes {
            let roots: &[(&str, usize)] = match home.app {
                App::Claude => &[("projects", 7)],
                App::Codex => &[("sessions", 4), ("archived_sessions", 4)],
                App::Antigravity => {
                    files.push(home.path.join("conversation_summaries.db"));
                    &[("conversations", 0)]
                }
            };
            for &(root, depth) in roots {
                let root = home.path.join(root);
                let mut folders = vec![root.clone()];
                for (path, time) in &self.folders {
                    if path != &root
                        && path.starts_with(&root)
                        && (home.app != App::Claude
                            || path.parent() == Some(&root)
                            || time.elapsed().is_ok_and(|age| age.as_secs() < 3600))
                    {
                        folders.push(path.clone());
                    }
                }
                for folder in folders {
                    let below = folder.strip_prefix(&root).unwrap().components().count();
                    self.list(&folder, depth - below, &mut files);
                }
            }
        }
        files
    }

    fn list(&mut self, folder: &Path, depth: usize, files: &mut Vec<PathBuf>) {
        let time = std::fs::symlink_metadata(folder).ok().filter(|m| m.is_dir()).and_then(|m| m.modified().ok());
        let Some(time) = time else {
            self.folders.remove(folder);
            return;
        };
        if self.folders.get(folder) == Some(&time) {
            return;
        }
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        self.folders.insert(folder.into(), time);
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            if kind.is_dir() && depth > 0 && entry.file_name() != "tool-results" {
                if !self.folders.contains_key(&path) {
                    self.list(&path, depth - 1, files);
                    if depth < 7 && self.folders.contains_key(&path) {
                        self.quiet.push_back((path, depth - 1));
                    }
                }
            } else if kind.is_file()
                && path.extension().is_some_and(|ext| ext == "db" || ext == "jsonl")
                && self.known.insert(path.clone())
            {
                self.older.push_back(path.clone());
                files.push(path);
            }
        }
    }
}
