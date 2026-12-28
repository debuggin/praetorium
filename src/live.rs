//! Which agents are alive, and which of them work. Told only by what can be seen: the programs that run, what each app
//! writes about itself, and which program holds a conversation's file open.

use crate::homes::{App, Home};
use crate::index::Index;
use crate::when;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Running,
    Idle,
    Ended,
    Unknown,
}

/// The state of an agent that lives, in one word, and how that is known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Told {
    pub state: State,
    pub why: String,
}

pub type Living = HashMap<String, Told>;

/// So many of the files written last are asked who holds them open, and those of so many days.
const LOOKED_AT: usize = 40;
const DAYS: i64 = 3;

/// The marks by which an app tells the programs it starts which conversation started them.
const MARKS: [&str; 3] = ["CLAUDE_CODE_SESSION_ID", "CODEX_THREAD_ID", "ANTIGRAVITY_CONVERSATION_ID"];

pub struct Watch {
    system: System,
    /// What the environment of each program said, so that it is read once.
    marks: HashMap<(u32, u64), HashMap<String, String>>,
    held: Held,
}

/// Who held which file when it was last asked: the question takes the system long.
#[derive(Default)]
struct Held {
    at: Option<Instant>,
    asked: HashSet<PathBuf>,
    by: Vec<(PathBuf, u32)>,
}

impl Watch {
    pub fn new() -> Result<Self, String> {
        let system = System::new().map_err(|e| format!("the programs that run cannot be listed: {e}"))?;
        Ok(Self { system, marks: HashMap::new(), held: Held::default() })
    }

    /// Who holds these files open. A file that was not asked about yet is asked about at once, all of them every ten
    /// seconds; that a program has ended shows without asking.
    fn holders(&mut self, files: &[PathBuf]) -> Vec<(PathBuf, u32)> {
        let known = self.held.at.is_some_and(|at| at.elapsed() < Duration::from_secs(10))
            && files.iter().all(|file| self.held.asked.contains(file));
        if !known {
            // Those that were held probably still are: each is asked for by itself, so that the others are one question.
            let (likely, others): (Vec<PathBuf>, Vec<PathBuf>) =
                files.iter().cloned().partition(|file| self.held.by.iter().any(|(held, _)| held == file));
            let mut by = crate::held::holders(&others);
            by.extend(likely.chunks(1).flat_map(crate::held::holders));
            self.held = Held { at: Some(Instant::now()), asked: files.iter().cloned().collect(), by };
        }
        let runs = |pid: &u32| self.system.process(Pid::from_u32(*pid)).is_some();
        self.held.by.iter().filter(|(file, pid)| files.contains(file) && runs(pid)).cloned().collect()
    }

    pub fn look(&mut self) {
        self.system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    }

    /// Homes that running agents were given by their environment.
    pub fn homes(&mut self) -> Vec<(App, PathBuf)> {
        let of_agents = |name: &str| ["claude", "codex"].iter().any(|app| name.to_ascii_lowercase().starts_with(app));
        let pids: Vec<u32> = self
            .system
            .processes()
            .iter()
            .filter(|(_, p)| of_agents(&p.name().to_string_lossy()))
            .map(|(pid, _)| pid.as_u32())
            .collect();
        let all = pids.into_iter().filter_map(|pid| self.environment(pid));
        let mut homes: Vec<_> = all.flat_map(|marks| crate::homes::named_by(|name| marks.get(name).cloned())).collect();
        homes.dedup();
        homes
    }

    /// Only the few names we know are taken from a program's environment; the rest is not kept.
    fn environment(&mut self, pid: u32) -> Option<HashMap<String, String>> {
        let started = self.system.process(Pid::from_u32(pid))?.start_time();
        if let Some(known) = self.marks.get(&(pid, started)) {
            return Some(known.clone());
        }
        let kind = ProcessRefreshKind::nothing().with_environ(UpdateKind::Always);
        self.system.refresh_processes_specifics(ProcessesToUpdate::Some(&[Pid::from_u32(pid)]), false, kind);
        let all = self.system.process(Pid::from_u32(pid))?.environ();
        let wanted = |name: &str| MARKS.contains(&name) || matches!(name, "CLAUDE_CONFIG_DIR" | "CODEX_HOME");
        let pairs = all.iter().filter_map(|pair| pair.to_str()?.split_once('='));
        let marks: HashMap<_, _> =
            pairs.filter(|(name, _)| wanted(name)).map(|(name, value)| (name.into(), value.into())).collect();
        self.marks.insert((pid, started), marks.clone());
        Some(marks)
    }

    /// Whether the program that wrote its number at `at` still runs, and is not another that got the number later.
    fn lives(&self, pid: u32, at: i64) -> bool {
        self.system.process(Pid::from_u32(pid)).is_some_and(|p| (p.start_time() as i64) * 1000 <= at + 2000)
    }

    /// All agents that live, by their ids. Who started them is noted in the index, since only a running program tells.
    pub fn living(&mut self, index: &Index, homes: &[Home]) -> Result<Living, String> {
        let mut living = Living::new();
        let mut programs: Vec<(u32, String)> = Vec::new();
        for home in homes.iter().filter(|home| home.app == App::Claude) {
            for session in sessions(&home.path) {
                let (Some(id), Some(pid)) = (session["sessionId"].as_str(), session["pid"].as_u64()) else { continue };
                let started = session["startedAt"].as_i64().unwrap_or(i64::MAX - 2000);
                if elsewhere(&session) {
                    living.insert(
                        id.into(),
                        Told { state: State::Unknown, why: "It runs in another system, where officina cannot look".into() },
                    );
                    continue;
                }
                if !self.lives(pid as u32, started) {
                    continue;
                }
                let (state, why) = match session["status"].as_str() {
                    Some("busy") => (State::Running, "Its program runs and says it is busy".to_string()),
                    Some("idle") => (State::Idle, "Its program runs and waits for a prompt".to_string()),
                    Some(other) => (State::Idle, format!("Its program runs and says \"{other}\"")),
                    None => (State::Unknown, "Its program runs, but does not say what it does".to_string()),
                };
                living.insert(id.into(), Told { state, why });
                programs.push((pid as u32, id.into()));
                note_new(index, home, id, &session)?;
            }
        }
        let recent = recent(index).map_err(|e| e.to_string())?;
        let main: Vec<String> = living.keys().cloned().collect();
        for sub in subagents(index, &main).map_err(|e| e.to_string())? {
            living.insert(
                sub,
                Told { state: State::Running, why: "The agent it belongs to runs, and it has not answered yet".into() },
            );
        }
        // Codex and Antigravity do not say whether they run, but they hold the files of open conversations.
        let mut files: Vec<PathBuf> = Vec::new();
        let mut owner: HashMap<PathBuf, &Recent> = HashMap::new();
        for agent in &recent {
            let file = PathBuf::from(&agent.file);
            let mut held = vec![file.clone()];
            if let (App::Antigravity, Some(home)) = (agent.app, file.parent().and_then(Path::parent)) {
                held.push(home.join("presence").join(format!("{}.lock", agent.id)));
            }
            for file in held.into_iter().filter(|file| file.exists()) {
                files.push(file.clone());
                owner.insert(file, agent);
            }
        }
        for (file, pid) in self.holders(&files) {
            let Some(agent) = owner.get(&file) else { continue };
            let (state, why) = match agent.turn.as_deref() {
                Some("open") => (State::Running, "Its program holds the conversation open, and a turn is not over"),
                Some("done") => (State::Idle, "Its program holds the conversation open, and its last turn is over"),
                Some("killed") => continue,
                _ => (State::Unknown, "Its program holds the conversation open, but whether it works is not recorded"),
            };
            living.insert(agent.id.clone(), Told { state, why: why.into() });
            programs.push((pid, agent.id.clone()));
        }
        self.note_starters(index, &programs)?;
        Ok(living)
    }

    /// Each agent whose program was started from the command line of another one.
    fn note_starters(&mut self, index: &Index, programs: &[(u32, String)]) -> Result<(), String> {
        let by_pid: HashMap<u32, &String> = programs.iter().map(|(pid, id)| (*pid, id)).collect();
        for (pid, id) in programs {
            let marks = self.environment(*pid).unwrap_or_default();
            let named: Vec<&String> = MARKS.iter().filter_map(|name| marks.get(*name)).filter(|other| *other != id).collect();
            // The nearest agent among the programs above it; when that is gone, the one its environment names. With several
            // names there the agent that began last is the nearest.
            let mut above = self.system.process(Pid::from_u32(*pid)).and_then(|p| p.parent());
            let mut nearest = None;
            for _ in 0..32 {
                let Some(up) = above else { break };
                if let Some(found) = by_pid.get(&up.as_u32()).filter(|found| **found != id) {
                    nearest = Some((*found).clone());
                    break;
                }
                above = self.system.process(up).and_then(|p| p.parent());
            }
            let parent = nearest.or_else(|| {
                let began = |id: &str| {
                    index
                        .read(|c| c.query_row("SELECT started FROM agent WHERE id = ?1", [id], |r| r.get::<_, Option<i64>>(0)))
                        .ok()
                        .flatten()
                };
                named.iter().max_by_key(|id| began(id)).map(|id| (*id).clone())
            });
            if let Some(parent) = parent {
                index
                    .write(|c| c.execute("INSERT OR IGNORE INTO started_by SELECT ?1, ?2 WHERE NOT EXISTS (SELECT 1 FROM started_by WHERE child = ?1)", [id, &parent]))
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
}

/// What Claude Code writes about each of its running programs. A file it has emptied belongs to none.
fn sessions(home: &Path) -> Vec<Value> {
    let entries = std::fs::read_dir(home.join("sessions")).into_iter().flatten().flatten();
    let files = entries.map(|e| e.path()).filter(|p| p.extension().is_some_and(|end| end == "json"));
    files.filter_map(|file| serde_json::from_slice(&std::fs::read(file).ok()?).ok()).collect()
}

/// Whether the number of a program is one of another system that shares the home folder, as with WSL.
fn elsewhere(session: &Value) -> bool {
    let here = match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        other => other,
    };
    session["pidDomain"].as_str().and_then(|domain| domain.split(':').next()).is_some_and(|system| system != here)
}

/// An agent that has just begun has written nothing yet, but it runs.
fn note_new(index: &Index, home: &Home, id: &str, session: &Value) -> Result<(), String> {
    let known = index
        .read(|c| c.query_row("SELECT count(*) FROM agent WHERE id = ?1 AND name IS NOT NULL", [id], |r| r.get::<_, i64>(0)));
    if known.is_ok_and(|n| n > 0) {
        return Ok(());
    }
    let started = session["startedAt"].as_i64();
    let agent = crate::index::Agent {
        id: id.into(),
        name: session["name"].as_str().map(str::to_string),
        cwd: session["cwd"].as_str().map(str::to_string),
        started,
        updated: started,
        ..Default::default()
    };
    let project = agent.cwd.as_deref().map(|cwd| crate::scan::Projects::default().of(cwd));
    index
        .write(|c| crate::index::put_agent(c, home.app, &home.account, None, project.as_deref(), &agent))
        .map_err(|e| e.to_string())
}

struct Recent {
    id: String,
    app: App,
    turn: Option<String>,
    file: String,
}

/// The conversations of the apps that do not say what runs, the last written first.
fn recent(index: &Index) -> rusqlite::Result<Vec<Recent>> {
    let mut found = Vec::new();
    for app in [App::Codex, App::Antigravity] {
        found.extend(index.read(|c| {
            let mut all = c.prepare_cached(
                "SELECT id, turn, file FROM agent WHERE app = ?1 AND file IS NOT NULL AND updated > ?2 ORDER BY updated DESC LIMIT ?3",
            )?;
            let since = when::now() - DAYS * 86_400_000;
            all.query_map(rusqlite::params![app.key(), since, LOOKED_AT as i64], |r| {
                Ok(Recent { id: r.get(0)?, app, turn: r.get(1)?, file: r.get(2)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()
        })?);
    }
    Ok(found)
}

/// The subagents of these conversations that have not answered yet.
fn subagents(index: &Index, main: &[String]) -> rusqlite::Result<HashSet<String>> {
    index.read(|c| {
        let mut all = c.prepare_cached(
            "SELECT a.id FROM agent a LEFT JOIN handed h ON h.child = a.id
             WHERE a.id > ?1 || '/' AND a.id < ?1 || '0' AND a.turn = 'open' AND coalesce(h.at, 0) < a.updated",
        )?;
        let mut found = HashSet::new();
        for id in main {
            found.extend(all.query_map([id], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        Ok(found)
    })
}
