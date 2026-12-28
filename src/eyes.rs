//! Hears from the system which files of the homes change, so that they are read at once and nothing is searched through
//! for it. What the system leaves out, a look at intervals finds.

use crate::homes::{App, Home};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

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
        if std::env::var("OFFICINA_CONTAINER").as_deref() == Ok("windows") {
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
