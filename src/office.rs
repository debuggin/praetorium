//! All that the pages are made from, and the two threads that keep it up to date.

use crate::homes::{self, Home};
use crate::index::Index;
use crate::live::{Living, Watch};
use crate::mirror::Mirror;
use crate::scan::{self, Progress};
use crate::settings::Settings;
use crate::tools::{self, Tools};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

pub struct Office {
    pub user: PathBuf,
    pub data: PathBuf,
    pub settings: Settings,
    pub index: Index,
    pub tools: Tools,
    pub mirror: Mirror,
    pub homes: RwLock<Vec<Home>>,
    pub living: RwLock<Living>,
    pub progress: Progress,
    /// What could not be read or found, for people.
    pub wrong: RwLock<Vec<String>>,
    /// What changed: "agents", "calls", "tasks" or "memories".
    pub news: broadcast::Sender<&'static str>,
    /// How many pages are open. Without one there is little to do.
    pub watchers: AtomicUsize,
    /// When all files had been read for the first time since the start, in milliseconds after it.
    pub ready: AtomicUsize,
}

impl Office {
    pub fn open(user: PathBuf, data: PathBuf) -> Result<Arc<Self>, String> {
        std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
        // It holds what agents were asked, so no other user of the machine may look into it. On Windows the usual place
        // is closed to others already.
        #[cfg(unix)]
        std::fs::set_permissions(&data, std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .map_err(|e| format!("{}: {e}", data.display()))?;
        let settings = Settings::read(&data)?;
        let index = Index::open(&data).map_err(|e| format!("{}: {e}", data.join("index.db").display()))?;
        let named = homes::named_by(|name| std::env::var(name).ok());
        let homes = homes::find(&user, &named, &settings);
        let tools = Tools::new(tools::locate(&user, &homes, &[], &settings)?);
        Ok(Arc::new(Self {
            user,
            data,
            settings,
            index,
            tools,
            mirror: Mirror::default(),
            homes: RwLock::new(homes),
            living: RwLock::default(),
            progress: Progress::default(),
            wrong: RwLock::default(),
            news: broadcast::channel(64).0,
            watchers: AtomicUsize::new(0),
            ready: AtomicUsize::new(0),
        }))
    }

    pub fn start(self: &Arc<Self>) {
        let office = self.clone();
        std::thread::spawn(move || office.follow_agents());
        let office = self.clone();
        std::thread::spawn(move || office.follow_tools());
    }

    fn tell(&self, what: &'static str) {
        // Nobody may be listening.
        let _ = self.news.send(what);
    }

    /// Waits until the next round is due: soon while somebody looks, else seldom.
    fn rest(&self, watched: Duration, alone: Duration) {
        let since = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let due = if self.watchers.load(Ordering::Relaxed) > 0 { watched } else { alone };
            if since.elapsed() >= due {
                return;
            }
        }
    }

    fn follow_agents(&self) {
        let since = Instant::now();
        let mut last = None;
        let mut watch = match Watch::new() {
            Ok(watch) => watch,
            Err(e) => return self.wrong.write().unwrap().push(e),
        };
        loop {
            let whole = last.is_none_or(|last: Instant| last.elapsed().as_secs() >= 30);
            if whole {
                last = Some(Instant::now());
            }
            self.round(&mut watch, whole);
            if self.ready.load(Ordering::Relaxed) == 0 {
                self.ready.store(since.elapsed().as_millis().max(1) as usize, Ordering::Relaxed);
                self.tell("agents");
            }
            self.rest(Duration::from_secs(2), Duration::from_secs(20));
        }
    }

    /// One look at all homes: what was added to their files, and who lives.
    pub fn round(&self, watch: &mut Watch, whole: bool) {
        watch.look();
        let mut named = homes::named_by(|name| std::env::var(name).ok());
        named.extend(watch.homes());
        let homes = homes::find(&self.user, &named, &self.settings);
        *self.homes.write().unwrap() = homes.clone();
        // Who lives is known at once; what they said takes longer the first time.
        self.see_living(watch, &homes);
        match scan::pass(&self.index, &homes, &self.data.join("copies"), &self.progress, whole) {
            Ok((changed, wrong)) => {
                *self.wrong.write().unwrap() = wrong;
                if changed > 0 {
                    self.tell("calls");
                    self.see_living(watch, &homes);
                }
            }
            Err(e) => *self.wrong.write().unwrap() = vec![e],
        }
    }

    fn see_living(&self, watch: &mut Watch, homes: &[Home]) {
        match watch.living(&self.index, homes) {
            Ok(living) => {
                let is_new = *self.living.read().unwrap() != living;
                *self.living.write().unwrap() = living;
                if is_new {
                    self.tell("agents");
                }
            }
            Err(e) => self.wrong.write().unwrap().push(e),
        }
    }

    fn follow_tools(&self) {
        let mut last_epics = Instant::now();
        loop {
            // An agent's settings may have changed, or a home may be new.
            let homes = self.homes.read().unwrap().clone();
            if let Ok(seats) = tools::locate(&self.user, &homes, &self.roots(), &self.settings) {
                self.tools.seat(seats);
            }
            let epics = last_epics.elapsed().as_secs() >= 60;
            if epics {
                last_epics = Instant::now();
            }
            self.mirror.sync_tasks(&self.tools, &self.index, epics, &|| self.tell("tasks"));
            self.mirror.sync_memories(&self.tools, &self.index, &|| self.tell("memories"));
            self.rest(Duration::from_secs(5), Duration::from_secs(600));
        }
    }

    /// The repositories that agents worked in, the last used first.
    pub fn roots(&self) -> Vec<PathBuf> {
        let folders = self.index.read(|c| {
            let mut all =
                c.prepare("SELECT cwd FROM agent WHERE cwd IS NOT NULL GROUP BY cwd ORDER BY max(updated) DESC LIMIT 400")?;
            all.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()
        });
        let mut roots = Vec::new();
        for folder in folders.unwrap_or_default() {
            if let Some(root) = scan::root_of(folder.as_ref())
                && !roots.contains(&root)
            {
                roots.push(root);
            }
        }
        roots.truncate(40);
        roots
    }
}
