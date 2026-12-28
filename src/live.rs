//! Which agents are alive, and which of them work. Told only by what can be seen: the programs that run, what each app
//! writes about itself, and which program holds a conversation's file open.

use crate::beyond::{Beyond, Seen};
use crate::counters::Counters;
use crate::homes::{App, Home};
use crate::index::Index;
use crate::load::{Load, Meter, Program, Programs, Side, Whole};
use crate::when;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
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
    pub(crate) only: Option<Vec<Pid>>,
    /// What the environment of each program said, so that it is read once.
    marks: HashMap<(u32, u64), HashMap<String, String>>,
    held: Held,
    records_only: bool,
    /// Claude leaves empty session files behind. Opening each over a Windows mount costs a round trip.
    empty_sessions: Option<(Instant, HashSet<PathBuf>)>,
    counters: Option<Counters>,
    /// The Windows around this Linux, when it is that of WSL; and what that said last.
    beyond: Option<Beyond>,
    seen: (u64, Arc<Seen>),
    /// The programs that are an agent themselves.
    agents: HashMap<(Side, u32), String>,
    measured: Option<Instant>,
    meter: Meter,
}

const HERE: Side = 0;
const BEYOND: Side = 1;

/// Who held which file when it was last asked: the question takes the system long.
#[derive(Default)]
struct Held {
    at: Option<Instant>,
    asked: HashSet<PathBuf>,
    by: Vec<(PathBuf, u32)>,
}

impl Watch {
    /// With a list of programs, look only at those programs, without machine counters or another system.
    pub fn new(only: Option<&[u32]>) -> Result<Self, String> {
        let system = System::new().map_err(|e| format!("the programs that run cannot be listed: {e}"))?;
        let machine = only.is_none();
        let in_wsl = machine && crate::beyond::in_wsl();
        let beyond = if in_wsl { Beyond::open() } else { None };
        let mut meter = Meter::default();
        if machine && std::env::var("PRAETORIUM_CONTAINER").as_deref() == Ok("macos") {
            meter.now.untold.push("Only Docker's Linux machine is seen. The Mac's load is unknown.".into());
        } else if in_wsl && beyond.is_none() {
            meter
                .now
                .untold
                .push("Only the Linux part of this PC is seen: no program of Windows can be started from here.".into());
        } else if machine && beyond.is_none() {
            meter.now.untold.extend(Counters::untold().map(str::to_string));
        }
        let records_only = machine && shut_in();
        if records_only {
            meter.now.untold.push(
                "Praetorium cannot see the host's programs. Only the agents' own records and last activity are known.".into(),
            );
        }
        Ok(Self {
            system,
            only: only.map(|pids| pids.iter().copied().map(Pid::from_u32).collect()),
            marks: HashMap::new(),
            held: Held::default(),
            records_only,
            empty_sessions: (records_only && std::env::var("PRAETORIUM_CONTAINER").as_deref() == Ok("windows"))
                .then(|| (Instant::now(), HashSet::new())),
            counters: machine.then(Counters::new),
            beyond,
            seen: Default::default(),
            agents: HashMap::new(),
            measured: None,
            meter,
        })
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
            let holders = |files: &[PathBuf]| crate::held::holders(files, self.only.as_deref());
            let mut by = holders(&others);
            by.extend(likely.chunks(1).flat_map(holders));
            self.held = Held { at: Some(Instant::now()), asked: files.iter().cloned().collect(), by };
        }
        let runs = |pid: &u32| self.system.process(Pid::from_u32(*pid)).is_some();
        self.held.by.iter().filter(|(file, pid)| files.contains(file) && runs(pid)).cloned().collect()
    }

    /// Takes up the last hour of the machine from praetorium's data, and keeps it there.
    pub fn keep_in(&mut self, data: &Path) {
        self.meter.keep_in(&data.join("load.jsonl"), when::now());
    }

    pub fn look(&mut self) {
        self.refresh(ProcessRefreshKind::nothing());
    }

    fn refresh(&mut self, kind: ProcessRefreshKind) {
        let programs = self.only.as_deref().map_or(ProcessesToUpdate::All, ProcessesToUpdate::Some);
        self.system.refresh_processes_specifics(programs, true, kind);
    }

    /// Measures how loaded the machine is and by whom, when the last time was so long ago. It goes by the agents that the
    /// last look at who lives has found.
    pub fn measure(&mut self, index: &Index, every: Duration) -> Option<&Load> {
        if self.measured.is_some_and(|at| at.elapsed() < every) {
            return None;
        }
        if let Some(beyond) = &mut self.beyond {
            match beyond.look() {
                // Nothing new was heard yet.
                Some(seen) if seen.0 == self.seen.0 => return None,
                Some(seen) => self.seen = seen,
                None => {
                    self.beyond = None;
                    self.meter
                        .now
                        .untold
                        .push("Windows does not tell any more how loaded this PC is; what is seen is its Linux part.".into());
                }
            }
        }
        self.measured = Some(Instant::now());
        let kind = ProcessRefreshKind::nothing().with_cpu().with_memory();
        self.refresh(kind);
        let looked = Instant::now();
        let here: Programs = self.system.processes().iter().filter(|(_, p)| p.thread_kind().is_none()).map(program).collect();
        // Who started a program whose parents have ended, only an environment still says. That of the shell which Windows
        // has from Git says nothing, but those of the programs started by it do, so each is asked for its own, once.
        let alone = self.meter.alone(HERE, &here, &self.agents);
        self.marks.retain(|(pid, _), _| here.contains_key(pid));
        self.learn(&alone);
        let said: HashMap<u32, String> = alone.iter().filter_map(|pid| Some((*pid, self.starter(index, *pid, "")?))).collect();

        let mut sides = vec![(looked, &here)];
        let seen = self.seen.1.clone();
        let whole = match (seen.at.filter(|_| self.beyond.is_some()), &mut self.counters) {
            (Some(at), _) => {
                sides.push((at, &seen.programs));
                seen.whole.clone()
            }
            (None, Some(counters)) => {
                self.system.refresh_memory();
                self.system.refresh_cpu_usage();
                let (disks, gpu) = counters.look();
                let all = self.system.total_memory();
                Whole {
                    threads: self.system.cpus().len().max(1),
                    cpu: Some(self.system.global_cpu_usage() as f64),
                    memory: Some((all.saturating_sub(self.system.available_memory()), all)),
                    disks,
                    gpu,
                }
            }
            // With no machine totals, express a program's CPU time in units of one processor.
            (None, None) => Whole { threads: 1, ..Default::default() },
        };
        self.meter.take(when::now(), whole, &sides, &self.agents, |side, pid| said.get(&pid).filter(|_| side == HERE).cloned());
        Some(&self.meter.now)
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
        self.learn(&pids);
        let all = pids.into_iter().filter_map(|pid| self.environment(pid));
        let mut homes: Vec<_> = all.flat_map(|marks| crate::homes::named_by(|name| marks.get(name).cloned())).collect();
        homes.dedup();
        homes
    }

    /// Reads the environment of these programs, of each once. Only the few names we know are taken; the rest is not kept.
    fn learn(&mut self, pids: &[u32]) {
        let started = |system: &System, pid: u32| system.process(Pid::from_u32(pid)).map(|p| p.start_time());
        let new = |pid: &u32| {
            // The runner's own environment was inherited from outside the listed programs.
            (self.only.is_none() || *pid != std::process::id())
                && started(&self.system, *pid).is_some_and(|at| !self.marks.contains_key(&(*pid, at)))
        };
        let new: Vec<Pid> = pids.iter().filter(|pid| new(pid)).map(|pid| Pid::from_u32(*pid)).collect();
        if new.is_empty() {
            return;
        }
        let kind = ProcessRefreshKind::nothing().with_environ(UpdateKind::Always);
        self.system.refresh_processes_specifics(ProcessesToUpdate::Some(&new), false, kind);
        for pid in new {
            let Some(program) = self.system.process(pid) else { continue };
            let wanted = |name: &str| MARKS.contains(&name) || matches!(name, "CLAUDE_CONFIG_DIR" | "CODEX_HOME");
            let pairs = program.environ().iter().filter_map(|pair| pair.to_str()?.split_once('='));
            let marks = pairs.filter(|(name, _)| wanted(name)).map(|(name, value)| (name.into(), value.into())).collect();
            self.marks.insert((pid.as_u32(), program.start_time()), marks);
        }
    }

    fn environment(&mut self, pid: u32) -> Option<HashMap<String, String>> {
        self.learn(&[pid]);
        let started = self.system.process(Pid::from_u32(pid))?.start_time();
        self.marks.get(&(pid, started)).cloned()
    }

    /// The agent that the environment of a program names, but for this one. With several names the agent that began last
    /// is the nearest.
    fn starter(&self, index: &Index, pid: u32, but: &str) -> Option<String> {
        let started = self.system.process(Pid::from_u32(pid))?.start_time();
        let marks = self.marks.get(&(pid, started))?;
        let named: Vec<&String> = MARKS.iter().filter_map(|name| marks.get(*name)).filter(|id| *id != but).collect();
        let began = |id: &str| {
            let started =
                index.read(|c| c.query_row("SELECT started FROM agent WHERE id = ?1", [id], |r| r.get::<_, Option<i64>>(0)));
            started.ok().flatten()
        };
        match named[..] {
            [] => None,
            [one] => Some(one.clone()),
            _ => named.into_iter().max_by_key(|id| began(id)).cloned(),
        }
    }

    /// Whether the program that wrote its number at `at` still runs, and is not another that got the number later.
    fn lives(&self, side: Side, pid: u32, at: i64) -> bool {
        let started = match side {
            HERE => self.system.process(Pid::from_u32(pid)).map(|program| program.start_time()),
            _ => self.seen.1.programs.get(&pid).map(|program| program.started),
        };
        started.is_some_and(|started| started as i64 * 1000 <= at + 2000)
    }

    /// All agents that live, by their ids. Keep who started them while their programs can still tell us.
    pub fn living(&mut self, index: &Index, homes: &[Home]) -> Result<Living, String> {
        let mut living = Living::new();
        let mut programs: Vec<(u32, String)> = Vec::new();
        let mut agents = HashMap::new();
        if let Some((since, empty)) = &mut self.empty_sessions
            && since.elapsed() >= Duration::from_secs(300)
        {
            *since = Instant::now();
            empty.clear();
        }
        for home in homes.iter().filter(|home| home.app == App::Claude) {
            for session in sessions(&home.path, self.empty_sessions.as_mut().map(|(_, files)| files)) {
                let (Some(id), Some(pid)) = (session["sessionId"].as_str(), session["pid"].as_u64()) else { continue };
                let started = session["startedAt"].as_i64().unwrap_or(i64::MAX - 2000);
                let beyond = elsewhere(&session);
                let side = if beyond { BEYOND } else { HERE };
                if self.records_only || beyond && !(self.beyond.is_some() && self.seen.0 > 0 && domain(&session) == Some("win32"))
                {
                    living.insert(
                        id.into(),
                        Told { state: State::Unknown, why: "It runs in another system, where praetorium cannot look".into() },
                    );
                    continue;
                }
                if !self.lives(side, pid as u32, started) {
                    continue;
                }
                let (state, why) = match session["status"].as_str() {
                    Some("busy") => (State::Running, "Its program runs and says it is busy".to_string()),
                    Some("idle") => (State::Idle, "Its program runs and waits for a prompt".to_string()),
                    Some(other) => (State::Idle, format!("Its program runs and says \"{other}\"")),
                    None => (State::Unknown, "Its program runs, but does not say what it does".to_string()),
                };
                living.insert(id.into(), Told { state, why });
                agents.insert((side, pid as u32), id.to_string());
                if side == HERE {
                    programs.push((pid as u32, id.into()));
                }
                note_new(index, home, id, &session)?;
            }
        }
        let recent = recent(index).map_err(|e| e.to_string())?;
        if self.records_only {
            for agent in recent.into_iter().filter(|a| a.turn.as_deref() == Some("open")) {
                living.insert(
                    agent.id,
                    Told {
                        state: State::Unknown,
                        why: "Its last turn is open. The container cannot see whether its program still runs.".into(),
                    },
                );
            }
            return Ok(living);
        }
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
            agents.insert((HERE, pid), agent.id.clone());
            programs.push((pid, agent.id.clone()));
        }
        self.agents = agents;
        self.note_starters(index, &programs)?;
        Ok(living)
    }

    /// Each agent whose program was started from the command line of another one.
    fn note_starters(&mut self, index: &Index, programs: &[(u32, String)]) -> Result<(), String> {
        let by_pid: HashMap<u32, &String> = programs.iter().map(|(pid, id)| (*pid, id)).collect();
        for (pid, id) in programs {
            // The nearest agent among the programs above it; when that is gone, the one its environment names.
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
            self.learn(&[*pid]);
            let parent = nearest.or_else(|| self.starter(index, *pid, id));
            if let Some(parent) = parent {
                index
                    .write(|c| c.execute("INSERT OR IGNORE INTO started_by SELECT ?1, ?2 WHERE NOT EXISTS (SELECT 1 FROM started_by WHERE child = ?1)", [id, &parent]))
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
}

/// What Claude Code writes about each of its running programs. A file it has emptied belongs to none, and one that praetorium
/// has started to ask for limits is no agent.
fn sessions(home: &Path, mut empty: Option<&mut HashSet<PathBuf>>) -> Vec<Value> {
    let entries = std::fs::read_dir(home.join("sessions")).into_iter().flatten().flatten();
    let files = entries.map(|e| e.path()).filter(|p| p.extension().is_some_and(|end| end == "json"));
    let all = files.filter_map(|file| {
        if empty.as_ref().is_some_and(|files| files.contains(&file)) {
            return None;
        }
        let bytes = std::fs::read(&file).ok()?;
        if bytes.is_empty()
            && let Some(files) = &mut empty
        {
            files.insert(file);
        }
        serde_json::from_slice(&bytes).ok()
    });
    let asks = |session: &Value| session["cwd"].as_str().is_some_and(|cwd| cwd.ends_with(crate::limits::FOLDER));
    all.filter(|session| !asks(session)).collect()
}

fn program((pid, program): (&Pid, &sysinfo::Process)) -> (u32, Program) {
    let of = Program {
        parent: program.parent().map(Pid::as_u32),
        started: program.start_time(),
        cpu: program.accumulated_cpu_time(),
        memory: program.memory(),
        name: program.name().to_string_lossy().into(),
    };
    (pid.as_u32(), of)
}

/// Whether praetorium runs in a container that does not see the programs of the machine: the kernel's own first helper has
/// this number wherever all are seen.
fn shut_in() -> bool {
    let contained = ["/.dockerenv", "/run/.containerenv"].iter().any(|mark| Path::new(mark).exists());
    contained && std::fs::read_to_string("/proc/2/comm").map_or(true, |name| name.trim() != "kthreadd")
}

/// The system that the number of a session's program belongs to.
fn domain(session: &Value) -> Option<&str> {
    session["pidDomain"].as_str()?.split(':').next()
}

/// Whether the number of a program is one of another system that shares the home folder, as with WSL.
fn elsewhere(session: &Value) -> bool {
    let here = match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        other => other,
    };
    domain(session).is_some_and(|system| system != here)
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
