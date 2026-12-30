//! All that the pages are made from, and the two threads that keep it up to date.

use crate::eyes::{Eyes, Share};
use crate::homes::{self, Home};
use crate::index::{self, Index};
use crate::limits;
use crate::live::{Living, Watch};
use crate::load::Load;
use crate::mirror::Mirror;
use crate::plugins::Plugins;
use crate::scan::{self, Progress, Which};
use crate::settings::Settings;
use crate::tools::{self, Tools};
use crate::when;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::broadcast;

pub struct Office {
    pub user: PathBuf,
    pub data: PathBuf,
    pub settings: Settings,
    pub index: Index,
    pub tools: Tools,
    pub mirror: Mirror,
    pub plugins: Plugins,
    pub homes: RwLock<Vec<Home>>,
    pub living: RwLock<Living>,
    /// Why it isn't known which programs run.
    pub unseen: RwLock<Option<String>>,
    pub load: RwLock<Load>,
    pub progress: Progress,
    /// What could not be read or found, for people.
    pub wrong: RwLock<Vec<String>>,
    /// What changed: "agents", "calls", "tasks", "memories", "code", "roots", "load", "limits", "boards" or "network"; or
    /// "checked" for newly checked agents, or "answer" with the number of a plugin's live query.
    pub news: broadcast::Sender<Cow<'static, str>>,
    /// How many pages are open. Without one there is little to do.
    pub watchers: AtomicUsize,
    /// When all files had been read for the first time since the start, in milliseconds after it.
    pub ready: AtomicUsize,
    /// The tools in which an agent has just changed something, and who waits to hear of it.
    rung: Mutex<Vec<&'static str>>,
    bell: Condvar,
    /// Which accounts were asked for their limits, and when.
    asked: Mutex<limits::Asked>,
    /// Held while an app is asked, so that it is one at a time.
    asking: Mutex<()>,
    /// The files of the code that the pages asked for last, and when each was changed.
    shown: Mutex<VecDeque<Shown>>,
}

/// The files of one answer about code, each with the time of its last change.
type Shown = Vec<(PathBuf, Option<SystemTime>)>;

/// So long nothing is asked while somebody looks, when no agent is seen to change anything. Changes by a script or an app
/// that is not known here are found then.
const TOOLS_ASKED: Duration = Duration::from_secs(5);

fn key(home: &Home) -> (homes::App, String) {
    (home.app, home.account.clone())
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
        // An empty index can still be current. Compare the version before and after opening it.
        let version = |c: &rusqlite::Connection| c.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0));
        let previous = rusqlite::Connection::open_with_flags(data.join("index.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .and_then(|c| version(&c))
            .ok();
        let index = Index::open(&data).map_err(|e| format!("{}: {e}", data.join("index.db").display()))?;
        let first = previous != index.read(version).ok();
        let named = homes::named_by(|name| std::env::var(name).ok());
        let homes = homes::find(&user, &named, &settings);
        if settings.finds()
            && let Some(apps) = homes::apps()
        {
            limits::claude_names(&index, &homes, &user, &apps).map_err(|e| e.to_string())?;
        }
        let tools = Tools::new(tools::locate(&user, &homes, &[], &settings)?);
        let plugins = Plugins::open(&data, &settings.plugins);
        Ok(Arc::new(Self {
            user,
            data,
            settings,
            index,
            tools,
            mirror: Mirror::default(),
            plugins,
            homes: RwLock::new(homes),
            living: RwLock::default(),
            unseen: RwLock::default(),
            load: RwLock::default(),
            progress: Progress { first: first.into(), ..Progress::default() },
            wrong: RwLock::default(),
            news: broadcast::channel(64).0,
            watchers: AtomicUsize::new(0),
            ready: AtomicUsize::new(0),
            rung: Mutex::default(),
            bell: Condvar::new(),
            asked: Mutex::default(),
            asking: Mutex::default(),
            shown: Mutex::default(),
        }))
    }

    pub fn start(self: &Arc<Self>, only: Option<Vec<u32>>) {
        let office = self.clone();
        std::thread::spawn(move || office.follow_agents(only.as_deref()));
        let office = self.clone();
        std::thread::spawn(move || office.follow_tools());
    }

    pub fn tell(&self, what: impl Into<Cow<'static, str>>) {
        // Nobody may be listening.
        let _ = self.news.send(what.into());
    }

    fn watched(&self) -> bool {
        self.watchers.load(Ordering::Relaxed) > 0
    }

    fn follow_agents(self: &Arc<Self>, only: Option<&[u32]>) {
        let since = Instant::now();
        if self.progress.first.load(Ordering::Relaxed) {
            println!("Reading records for the first time can take a few minutes. You can open the address now.");
        }
        let mut watch = match Watch::new(only) {
            Ok(watch) => watch,
            Err(e) => {
                self.progress.first.store(false, Ordering::Relaxed);
                return self.wrong.write().unwrap().push(e);
            }
        };
        watch.keep_in(&self.data);
        let mut eyes = Eyes::new();
        let system = std::env::var("PRAETORIUM_CONTAINER");
        let windows = system.as_deref() == Ok("windows");
        let ask_projects = only.is_none() && (windows || system.as_deref() == Ok("macos"));
        let projects = crate::beyond::Repositories::default();
        let mut share = windows.then(Share::default);
        self.round(&mut watch, &mut eyes, share.as_mut());
        let elapsed = since.elapsed();
        if self.progress.first.swap(false, Ordering::Relaxed) {
            println!("Finished reading records in {:.1} seconds.", elapsed.as_secs_f64());
        }
        self.ready.store(elapsed.as_millis().max(1) as usize, Ordering::Relaxed);
        self.tell("agents");
        let (mut all, mut recent, mut living) = (Instant::now(), Instant::now(), Instant::now());
        loop {
            // A Mac answers on its own schedule. Keep following the records while it does.
            if ask_projects && projects.ready(self.watched(), Instant::now()) {
                self.ask_projects(windows, &projects);
            }
            // While somebody looks, what the system tells is read at once; else it is gathered.
            let files = eyes.wait(|| {
                Duration::from_secs(if !self.watched() {
                    20
                } else if windows {
                    3
                } else {
                    1
                })
            });
            if all.elapsed() >= Duration::from_secs(60) {
                all = Instant::now();
                if !windows {
                    (recent, living) = (all, all);
                    self.round(&mut watch, &mut eyes, None);
                    continue;
                }
                self.find_homes(&mut watch, &mut eyes);
            }
            let homes = self.homes.read().unwrap().clone();
            let changed = if let Some(share) = &mut share {
                let discover = recent.elapsed() >= Duration::from_secs(7);
                if discover {
                    recent = Instant::now();
                }
                let living = self.living.read().unwrap().clone();
                match share.poll(&self.index, &homes, &living, discover) {
                    Ok(paths) => self.read(&homes, Which::These(&paths)),
                    Err(e) => {
                        self.wrong.write().unwrap().push(e.to_string());
                        false
                    }
                }
            } else if recent.elapsed() >= Duration::from_secs(10) {
                recent = Instant::now();
                self.read(&homes, Which::Recent)
            } else {
                !files.is_empty() && self.read(&homes, Which::These(&files))
            };
            // Those of a system beyond are asked for only while somebody looks.
            let is_answered = watch.ask(self.watched(), &self.index);
            let due = if is_answered {
                0
            } else if windows {
                7
            } else if changed || !files.is_empty() {
                1
            } else {
                3
            };
            if living.elapsed() >= Duration::from_secs(due) {
                living = Instant::now();
                self.see_living(&mut watch, &homes);
            }
            self.see_code();
        }
    }

    fn ask_projects(self: &Arc<Self>, windows: bool, projects: &crate::beyond::Repositories) {
        let folders = match scan::unknown(&self.index) {
            Ok(folders) => folders,
            Err(e) => return println!("Cannot read the working folders: {e}"),
        };
        if folders.is_empty() {
            return;
        }
        let office = self.clone();
        projects.ask(move || {
            let roots = crate::beyond::repositories(&folders, windows)?;
            scan::repositories(&office.index, &folders, &roots).map_err(|e| e.to_string())?;
            office.tell("agents");
            office.tell("calls");
            Ok(())
        });
    }

    fn find_homes(self: &Arc<Self>, watch: &mut Watch, eyes: &mut Eyes) -> Vec<Home> {
        let mut named = homes::named_by(|name| std::env::var(name).ok());
        named.extend(watch.homes());
        let homes = homes::find(&self.user, &named, &self.settings);
        *self.homes.write().unwrap() = homes.clone();
        self.ask_names(&homes);
        // Whoever writes from now on is heard, so nothing is lost between this look and the next.
        eyes.open(&homes);
        homes
    }

    /// One look at everything: which homes there are, who lives, and what was added to the files.
    fn round(self: &Arc<Self>, watch: &mut Watch, eyes: &mut Eyes, share: Option<&mut Share>) {
        // The first answer of a system beyond is worth its few seconds: reading all records can take minutes after it.
        while !watch.ask(self.watched(), &self.index) && watch.waits() {
            std::thread::sleep(Duration::from_millis(100));
        }
        watch.look();
        let homes = self.find_homes(watch, eyes);
        // Who lives is known at once; what they said takes longer the first time.
        self.see_living(watch, &homes);
        let files = share.and_then(|s| s.first(&self.index, &homes).ok());
        if self.read(&homes, files.as_deref().map_or(Which::All, Which::These)) {
            self.see_living(watch, &homes);
        }
    }

    /// Reads what changed, and tells it.
    fn read(&self, homes: &[Home], which: Which) -> bool {
        match scan::pass(&self.index, homes, &self.data.join("copies"), &self.progress, which) {
            Ok(found) => {
                // One file that cannot be read now may be readable the next time all are looked at.
                if !matches!(which, Which::These(_)) || !found.wrong.is_empty() {
                    *self.wrong.write().unwrap() = found.wrong;
                }
                if found.calls {
                    self.tell("calls");
                }
                if found.files > 0 {
                    self.tell("agents");
                }
                if !found.wrote.is_empty() {
                    self.rung.lock().unwrap().extend(found.wrote);
                    self.bell.notify_all();
                }
                found.files > 0
            }
            Err(e) => {
                *self.wrong.write().unwrap() = vec![e];
                false
            }
        }
    }

    /// Notes the files of code that a page shows; when one of them changes, the page is told.
    /// One that changed after `asked`, while the answer was looked for, may be in it as it was before, and is told as well.
    pub fn show_code(&self, files: Vec<PathBuf>, asked: SystemTime) {
        let mut shown = self.shown.lock().unwrap();
        let now = SystemTime::now();
        let known = |file: &PathBuf| changed(file).filter(|at| !(asked..=now).contains(at));
        let times = files.into_iter().map(|file| (known(&file), file)).map(|(at, file)| (file, at));
        shown.push_back(times.collect());
        if shown.len() > 8 {
            shown.pop_front();
        }
    }

    fn see_code(&self) {
        if !self.watched() {
            return;
        }
        let mut is_new = false;
        for (file, at) in self.shown.lock().unwrap().iter_mut().flatten() {
            let now = changed(file);
            is_new |= now != *at;
            *at = now;
        }
        if is_new {
            self.tell("code");
        }
    }

    /// The limits of all accounts. Whoever asks for them has a page open that shows them: only then the apps are asked, those
    /// whose last word is old enough. They are asked one after the other to the last, also when nobody looks any more.
    pub fn allowances(self: &Arc<Self>) -> rusqlite::Result<serde_json::Value> {
        let homes = self.homes.read().unwrap().clone();
        let mut asked = self.asked.lock().unwrap();
        if self.settings.finds() && asked.now.is_empty() {
            let since = when::now() - limits::REST;
            // Also before this start of praetorium an account may have been asked a moment ago.
            for home in &homes {
                if !asked.at.contains_key(&key(home))
                    && let Some((at, wrong)) = self.index.read(|c| index::last_asked(c, home.app, &home.account))?
                {
                    asked.at.insert(key(home), at);
                    if let Some(wrong) = wrong {
                        asked.wrong.insert(key(home), wrong);
                    }
                }
            }
            let due = |home: &&Home| limits::answers(home, &self.user) && asked.at.get(&key(home)).is_none_or(|at| *at < since);
            let due: Vec<Home> = homes.iter().filter(due).cloned().collect();
            if !due.is_empty() {
                asked.now = due.iter().map(key).collect();
                let office = self.clone();
                std::thread::spawn(move || due.iter().for_each(|home| office.ask(home)));
            }
        }
        crate::used::allowances(&self.index, &homes, &asked, &self.user, self.settings.finds())
    }

    /// Asks one account. An app that fails or hangs ends within its time, and the reason stands beside its account.
    fn ask(&self, home: &Home) {
        self.asked.lock().unwrap().at.insert(key(home), when::now());
        let told = {
            let _one = self.asking.lock().unwrap();
            limits::ask(home, &self.user, &self.data.join(limits::FOLDER))
        };
        let put = self.index.write(|c| {
            let wrong = told.limits.as_ref().err().map(String::as_str);
            let put = |own: &Home| index::put_asked(c, own.app, &own.account, when::now(), told.name.as_deref(), wrong);
            self.same(home).iter().try_for_each(put)?;
            told.limits.as_ref().map_or(Ok(()), |all| index::put_allowances(c, home.app, &home.account, all))
        });
        let wrong = put.map_err(|e| e.to_string()).err().or(told.limits.err());
        let mut asked = self.asked.lock().unwrap();
        asked.now.retain(|one| *one != key(home));
        match wrong {
            None => drop(asked.wrong.remove(&key(home))),
            Some(wrong) => drop(asked.wrong.insert(key(home), wrong)),
        }
        drop(asked);
        self.tell("limits");
    }

    /// All homes that stand for the same account as this one.
    fn same(&self, home: &Home) -> Vec<Home> {
        let homes = self.homes.read().unwrap();
        let of = limits::accounts(&homes).into_iter().find(|one| one.iter().any(|own| own.path == home.path));
        of.unwrap_or_default().into_iter().cloned().collect()
    }

    /// Asks for the names of accounts that are not known yet: every page shows them, so nobody has to look at the limits
    /// first. Each is asked for once while praetorium runs.
    fn ask_names(self: &Arc<Self>, homes: &[Home]) {
        if !self.settings.finds() {
            return;
        }
        let mut asked = self.asked.lock().unwrap();
        let unknown = |home: &Home| {
            let known = self.index.read(|c| index::name_of(c, home.app.key(), &home.account));
            limits::answers(home, &self.user) && matches!(known, Ok(None)) && !asked.named.contains(&key(home))
        };
        let unknown: Vec<Home> = homes.iter().filter(|home| unknown(home)).cloned().collect();
        asked.named.extend(unknown.iter().map(key));
        drop(asked);
        if unknown.is_empty() {
            return;
        }
        let office = self.clone();
        std::thread::spawn(move || {
            for home in unknown {
                let one = office.asking.lock().unwrap();
                let name = limits::name(&home, &office.user, &office.data.join(limits::FOLDER));
                drop(one);
                let Some(name) = name else { continue };
                let put = office
                    .index
                    .write(|c| office.same(&home).iter().try_for_each(|own| index::put_name(c, own.app, &own.account, &name)));
                match put {
                    Ok(()) => office.tell("limits"),
                    Err(e) => office.wrong.write().unwrap().push(e.to_string()),
                }
            }
        });
    }

    fn see_living(&self, watch: &mut Watch, homes: &[Home]) {
        let was = std::mem::replace(&mut *self.unseen.write().unwrap(), watch.unseen.clone());
        match watch.living(&self.index, homes) {
            Ok(living) => {
                let mut known = self.living.write().unwrap();
                let checked = known.through != living.through;
                let is_new = watch.renamed || was != watch.unseen || *known != living;
                *known = living;
                drop(known);
                // The first check can find nobody running. The ended list and claims still changed.
                if checked {
                    self.tell("checked");
                }
                if is_new {
                    self.tell("agents");
                }
            }
            Err(e) => self.wrong.write().unwrap().push(e),
        }
        let every = Duration::from_secs(if self.watched() { 3 } else { 15 });
        // An isolated server supplies its own readings. Its process is not a measure of the machine.
        if watch.only.is_none()
            && let Some(load) = watch.measure(&self.index, every)
        {
            *self.load.write().unwrap() = load.clone();
            self.tell("load");
        }
    }

    fn follow_tools(&self) {
        let mut last_epics = Instant::now();
        let mut rung: Vec<&'static str> = Vec::new();
        let mut known = Vec::new();
        loop {
            // An agent's settings may have changed, or a home may be new.
            let homes = self.homes.read().unwrap().clone();
            let mut roots = self.roots();
            let seats = tools::locate(&self.user, &homes, &roots, &self.settings);
            // Which was used last changes all the time; a page is told when there is another one.
            roots.sort();
            if roots != known {
                known = roots;
                self.tell("roots");
            }
            if let Ok(seats) = seats {
                self.tools.seat(seats);
            }
            let asked = |tool: &str| rung.is_empty() || rung.contains(&tool);
            if asked("pensum") {
                let epics = last_epics.elapsed().as_secs() >= 60;
                if epics {
                    last_epics = Instant::now();
                }
                self.mirror.sync_tasks(&self.tools, &self.index, epics, &|| self.tell("tasks"));
            }
            if asked("tabula") {
                self.mirror.sync_memories(&self.tools, &self.index, &|| self.tell("memories"));
            }
            // A comment does not show in a list, but it does in the item that a page has open.
            for (tool, what) in [("pensum", "tasks"), ("tabula", "memories")] {
                if rung.contains(&tool) {
                    self.tell(what);
                }
            }
            rung = self.listen();
        }
    }

    /// Waits until an agent has changed something in a tool, and says in which; or until it is time to ask all.
    fn listen(&self) -> Vec<&'static str> {
        let since = Instant::now();
        let mut rung = self.rung.lock().unwrap();
        loop {
            let watched = self.watched();
            if watched && !rung.is_empty() {
                return std::mem::take(&mut *rung);
            }
            if since.elapsed() >= if watched { TOOLS_ASKED } else { Duration::from_secs(600) } {
                rung.clear();
                return Vec::new();
            }
            rung = self.bell.wait_timeout(rung, Duration::from_millis(250)).unwrap().0;
        }
    }

    /// The repositories or plain folders that agents worked in, the last used first.
    pub fn roots(&self) -> Vec<PathBuf> {
        let folders = self.index.read(|c| {
            let mut all = c.prepare(
                "SELECT coalesce(root, cwd) FROM agent LEFT JOIN repository USING(cwd)
                 WHERE cwd IS NOT NULL GROUP BY 1 ORDER BY max(updated) DESC LIMIT 400",
            )?;
            all.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()
        });
        let mut roots = Vec::new();
        let container = std::env::var_os("PRAETORIUM_CONTAINER").is_some();
        for folder in folders.unwrap_or_default().into_iter().map(PathBuf::from) {
            // In Docker it is forma on the host that can see the working folders.
            let root = if container { folder } else { scan::root_of(&folder).unwrap_or(folder) };
            let known = if container {
                root.is_absolute() || matches!(root.to_string_lossy().as_bytes(), [_, b':', b'/' | b'\\', ..])
            } else {
                root.is_absolute() && root.is_dir()
            };
            if known && !roots.contains(&root) {
                roots.push(root);
            }
        }
        roots.truncate(40);
        roots
    }
}

fn changed(file: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(file).ok()?.modified().ok()
}
