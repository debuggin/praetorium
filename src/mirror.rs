//! What pensum and tabula hold, kept near for the lists and graphs. Lists come in one answer; links only stand in the
//! answer about a single item, so each is read once and again when its line in the list changes.

use crate::index::Index;
use crate::tools::pensum::{self, Item, Links};
use crate::tools::tabula::{self, Memory};
use crate::tools::{Refusal, Tool, Tools};
use rusqlite::params;
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, RwLock};

/// So many single items are asked for at the same time.
const HANDS: usize = 6;
/// More than any store has; the tools take any number.
const ALL: usize = 1_000_000;

#[derive(Default)]
pub struct Mirror {
    pub tasks: RwLock<Tasks>,
    pub memories: RwLock<Memories>,
}

#[derive(Default, Clone, Serialize)]
pub struct Tasks {
    /// The first answer has arrived, even if the list was empty.
    pub ready: bool,
    /// Why pensum cannot be asked, and since when. What was known stays.
    pub away: Option<String>,
    pub since: Option<i64>,
    pub projects: Vec<String>,
    /// The memories that hold for all of a project; everything in it has them too.
    pub held_by_all: HashMap<String, Vec<String>>,
    pub items: Vec<Task>,
    /// So many of the items' links are not read yet.
    pub unread: usize,
}

#[derive(Clone, Serialize, PartialEq)]
pub struct Task {
    pub project: String,
    #[serde(flatten)]
    pub item: Item,
    #[serde(flatten)]
    pub links: Links,
}

#[derive(Default, Clone, Serialize)]
pub struct Memories {
    pub ready: bool,
    pub away: Option<String>,
    pub since: Option<i64>,
    pub all: Vec<Memory>,
    pub links: HashMap<String, Vec<String>>,
    pub unread: usize,
}

type Known = HashMap<String, (String, String)>;

fn known(index: &Index, start: &str) -> Result<Known, String> {
    let read = index.read(|c| {
        let mut all = c.prepare("SELECT id, stamp, links FROM linked WHERE id >= ?1 AND id < ?2")?;
        all.query_map([format!("{start} "), format!("{start}!")], |r| {
            Ok((r.get::<_, String>(0)?[start.len() + 1..].to_string(), (r.get(1)?, r.get(2)?)))
        })?
        .collect()
    });
    read.map_err(|e| e.to_string())
}

/// Asks for each of `ids`, several at a time, and keeps what `read` takes from it.
fn read_each(
    index: &Index,
    start: &str,
    wanted: &[(String, String)],
    left: &(dyn Fn(usize) + Sync),
    read: &(dyn Fn(&str) -> Option<String> + Sync),
) {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(&String, &String, String)>> = Mutex::default();
    let keep = |full: usize| {
        let mut done = done.lock().unwrap();
        if done.len() < full.max(1) {
            return;
        }
        // What cannot be kept is asked for again the next time.
        let _ = index.write(|c| {
            for (id, stamp, links) in done.drain(..) {
                c.prepare_cached("INSERT OR REPLACE INTO linked VALUES(?1,?2,?3)")?.execute(params![
                    format!("{start} {id}"),
                    stamp,
                    links
                ])?;
            }
            Ok(())
        });
    };
    std::thread::scope(|scope| {
        for _ in 0..HANDS.min(wanted.len()) {
            scope.spawn(|| {
                while let Some((id, stamp)) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Some(links) = read(id) {
                        done.lock().unwrap().push((id, stamp, links));
                    }
                    left(wanted.len().saturating_sub(next.load(Ordering::Relaxed)));
                    keep(100);
                }
            });
        }
    });
    keep(1);
}

impl Mirror {
    /// Brings the tasks up to date. `epics` reads all open items that hold others again, since a list does not show
    /// that something moved. `changed` is called whenever there is something new to show.
    pub fn sync_tasks(&self, tools: &Tools, index: &Index, epics: bool, changed: &(dyn Fn() + Sync)) {
        if let Err(e) = self.tasks_from(tools, index, epics, changed) {
            let mut tasks = self.tasks.write().unwrap();
            if tasks.away.as_ref() != Some(&e) {
                tasks.ready = true;
                tasks.since = tasks.since.or(Some(crate::when::now()));
                tasks.away = Some(e);
                drop(tasks);
                changed();
            }
        }
    }

    fn tasks_from(&self, tools: &Tools, index: &Index, epics: bool, changed: &(dyn Fn() + Sync)) -> Result<(), String> {
        // No answer lists the projects, but the refusal of one that does not exist names all there are.
        let projects = match tools.ask(Tool::Pensum, "find", json!({"project": "?", "limit": 1})) {
            Err(Refusal::Said(text)) => pensum::projects(&text),
            Err(e) => return Err(e.to_string()),
            Ok(_) => vec!["?".into()],
        };
        let mut lines: Vec<(String, String)> = Vec::new();
        for project in &projects {
            let answer = tools.ask(Tool::Pensum, "find", json!({"project": project, "limit": ALL})).map_err(|e| e.to_string())?;
            lines.extend(answer.lines().skip(1).map(|line| (project.clone(), line.to_string())));
        }
        let parsed: Vec<(String, Item, String)> =
            lines.into_iter().filter_map(|(project, line)| Some((project, pensum::listed(&line)?, line))).collect();
        let mut wanted: Vec<(String, String)> = Vec::new();
        {
            let known = known(index, "item")?;
            for (_, item, line) in &parsed {
                let is_new = known.get(&item.id).is_none_or(|(stamp, _)| stamp != line);
                let is_place = epics && item.kind == "epic" && item.waits.is_empty() && item.state == "open";
                if is_new || is_place {
                    wanted.push((item.id.clone(), line.clone()));
                }
            }
        }
        let mut held_by_all = self.tasks.read().unwrap().held_by_all.clone();
        held_by_all.retain(|project, _| projects.contains(project));
        for project in &projects {
            if epics || !held_by_all.contains_key(project) {
                let answer = tools.ask(Tool::Pensum, "read", json!({"id": project})).map_err(|e| e.to_string())?;
                held_by_all.insert(project.clone(), pensum::held_by_all(&answer));
            }
        }
        self.show_tasks(index, &projects, &held_by_all, &parsed, wanted.len(), changed)?;
        if wanted.is_empty() {
            return Ok(());
        }
        // An item that moved is told by the epic it is in now, whose list of what it holds names it.
        let moved: Mutex<Vec<(String, String)>> = Mutex::default();
        let places: HashMap<String, Option<String>> = {
            let tasks = self.tasks.read().unwrap();
            tasks.items.iter().map(|task| (task.item.id.clone(), task.links.place.clone())).collect()
        };
        let read = |id: &str| {
            let brief = pensum::brief(&tools.ask(Tool::Pensum, "read", json!({"id": id})).ok()?)?;
            for held in &brief.holds {
                if places.get(&held.id).is_some_and(|place| place.is_some() && place.as_deref() != Some(id)) {
                    let line = parsed.iter().find(|(_, item, _)| item.id == held.id).map(|(_, _, line)| line.clone());
                    moved.lock().unwrap().extend(line.map(|line| (held.id.clone(), line)));
                }
            }
            serde_json::to_string(&brief.links()).ok()
        };
        let left = |left: usize| self.tasks.write().unwrap().unread = left;
        read_each(index, "item", &wanted, &left, &read);
        let again = std::mem::take(&mut *moved.lock().unwrap());
        read_each(index, "item", &again, &left, &read);
        self.show_tasks(index, &projects, &held_by_all, &parsed, 0, changed)
    }

    fn show_tasks(
        &self,
        index: &Index,
        projects: &[String],
        held_by_all: &HashMap<String, Vec<String>>,
        parsed: &[(String, Item, String)],
        unread: usize,
        changed: &(dyn Fn() + Sync),
    ) -> Result<(), String> {
        let known = known(index, "item")?;
        let items: Vec<Task> = parsed
            .iter()
            .map(|(project, item, _)| Task {
                project: project.clone(),
                item: item.clone(),
                links: known.get(&item.id).and_then(|(_, links)| serde_json::from_str(links).ok()).unwrap_or_default(),
            })
            .collect();
        let mut tasks = self.tasks.write().unwrap();
        let is_new = !tasks.ready
            || tasks.away.is_some()
            || tasks.projects != projects
            || tasks.items != items
            || tasks.held_by_all != *held_by_all;
        *tasks = Tasks {
            ready: true,
            away: None,
            since: None,
            projects: projects.to_vec(),
            held_by_all: held_by_all.clone(),
            items,
            unread,
        };
        drop(tasks);
        if is_new {
            changed();
        }
        Ok(())
    }

    /// Brings the memories up to date, and reads the links of those that are new or changed.
    pub fn sync_memories(&self, tools: &Tools, index: &Index, changed: &(dyn Fn() + Sync)) {
        let page = |offset: usize| {
            tools.ask(Tool::Tabula, "list", json!({"limit": ALL, "offset": offset})).map(|text| tabula::page(&text))
        };
        let (total, first) = match page(0) {
            Ok(page) => page,
            Err(e) => {
                let mut memories = self.memories.write().unwrap();
                if memories.away.is_none() {
                    memories.ready = true;
                    (memories.away, memories.since) = (Some(e.to_string()), Some(crate::when::now()));
                    drop(memories);
                    changed();
                }
                return;
            }
        };
        let mut all = first;
        {
            // The newest come first, and one that changed keeps its place, so the first page alone does not tell.
            let before = self.memories.read().unwrap();
            if before.ready
                && before.away.is_none()
                && before.all.len() == total
                && before.all.starts_with(&all)
                && before.unread == 0
                && !due()
            {
                return;
            }
        }
        while all.len() < total {
            match page(all.len()) {
                Ok((_, more)) if !more.is_empty() => all.extend(more),
                _ => break,
            }
        }
        let stamp = |memory: &Memory| format!("{:x}", hash(&memory.text));
        let Ok(before) = known(index, "memory") else { return };
        let links = |known: &Known| -> HashMap<String, Vec<String>> {
            let links =
                known.iter().filter_map(|(id, (_, links))| Some((id.clone(), serde_json::from_str::<Vec<String>>(links).ok()?)));
            links.filter(|(_, links)| !links.is_empty()).collect()
        };
        let wanted: Vec<(String, String)> = all
            .iter()
            .map(|memory| (memory.id.clone(), stamp(memory)))
            .filter(|(id, stamp)| before.get(id).is_none_or(|(known, _)| known != stamp))
            .collect();
        *self.memories.write().unwrap() =
            Memories { ready: true, away: None, since: None, all, links: links(&before), unread: wanted.len() };
        changed();
        if wanted.is_empty() {
            return;
        }
        let left = |left: usize| self.memories.write().unwrap().unread = left;
        read_each(index, "memory", &wanted, &left, &|id| {
            let whole = tabula::whole(&tools.ask(Tool::Tabula, "read", json!({"id": id})).ok()?)?;
            serde_json::to_string(&whole.links.iter().map(|other| &other.id).collect::<Vec<_>>()).ok()
        });
        if let Ok(now) = known(index, "memory") {
            let mut memories = self.memories.write().unwrap();
            (memories.links, memories.unread) = (links(&now), 0);
        }
        changed();
    }
}

/// Once a minute everything is looked at again.
fn due() -> bool {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    let due = last.is_none_or(|last| last.elapsed().as_secs() >= 60);
    if due {
        *last = Some(std::time::Instant::now());
    }
    due
}

fn hash(text: &str) -> u64 {
    // FNV-1a: the same in every version of the program, which the standard library's is not said to be.
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}
