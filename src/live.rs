//! Which agents are alive, and which of them work. Told only by what can be seen: the programs that run, what each app
//! writes about itself, and which program holds a conversation's file open.

use crate::beyond::Beyond;
use crate::counters::Counters;
use crate::homes::{App, Home};
use crate::index::{Index, NameSource};
use crate::load::{Load, Meter, Program, Programs, Side, Whole};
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

/// What the program check established. A holder says nothing about whether a turn is over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Told {
    Held,
    Known { state: State, why: String },
}

impl Told {
    /// The turn can change several times between checks of who holds the file.
    pub fn state(&self, turn: Option<&str>) -> (State, &str) {
        match self {
            Self::Known { state, why } => (*state, why),
            Self::Held => match turn {
                Some("open") => (State::Running, "Its program holds the conversation open, and a turn is not over"),
                Some("done") => (State::Idle, "Its program holds the conversation open, and its last turn is over"),
                Some("killed") => (State::Ended, "It was stopped"),
                _ => (State::Unknown, "Its program holds the conversation open, but whether it works is not recorded"),
            },
        }
    }
}

/// An absence is evidence only for agents already indexed when the system was asked.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Living {
    pub agents: HashMap<String, Told>,
    pub through: i64,
}

// Updates keep the row number. New agents get a higher one even after a deletion.
fn last_agent(index: &Index) -> rusqlite::Result<i64> {
    index.read(|c| c.query_row("SELECT coalesce(max(rowid), 0) FROM agent", [], |r| r.get(0)))
}

/// So many of the files written last are asked who holds them open, and those of so many days.
const LOOKED_AT: usize = 40;
const DAYS: i64 = 3;

/// The marks by which an app tells the programs it starts which conversation started them.
const ANTIGRAVITY: &str = "ANTIGRAVITY_CONVERSATION_ID";
const MARKS: [&str; 3] = ["CLAUDE_CODE_SESSION_ID", "CODEX_THREAD_ID", ANTIGRAVITY];

pub struct Watch {
    system: System,
    pub(crate) only: Option<Vec<Pid>>,
    /// What the environment of each program said, so that it is read once.
    marks: HashMap<(u32, u64), HashMap<String, String>>,
    held: Held,
    /// Whether it runs in a container that has none of the machine's programs beside it.
    shut_in: bool,
    /// Why it isn't known which programs run, or what they have open.
    pub unseen: Option<String>,
    /// A session can change its name without changing its state.
    pub(crate) renamed: bool,
    /// Whether it runs in a container, beside the machine's programs or not.
    contained: bool,
    /// Claude leaves empty session files behind. Opening each over a Windows mount costs a round trip.
    empty_sessions: Option<(Instant, HashSet<PathBuf>)>,
    counters: Option<Counters>,
    /// The Windows around this Linux, when it is that of WSL; and what that said last.
    beyond: Option<Beyond>,
    /// Its last answer is not measured yet.
    is_new: bool,
    /// The records name an agent that began after the last answer.
    is_missed: bool,
    /// The programs that are an agent themselves.
    agents: HashMap<(Side, u32), String>,
    measured: Option<Instant>,
    meter: Meter,
}

const BARRED: &str = "Whether some agents of Codex or Antigravity work is not known: the system does not let this container see which conversations their programs have open.";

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
        let beyond = if machine { Beyond::open() } else { None };
        let mut meter = Meter::default();
        if machine && beyond.is_none() {
            meter.now.untold.extend(Counters::untold().map(str::to_string));
        }
        let shut_in = machine && shut_in();
        let unseen = match &beyond {
            Some(beyond) => beyond.seen.as_ref().err().cloned(),
            None => shut_in.then(|| {
                "Which programs run is not known: Docker keeps this container apart from them. Docker Desktop always does; Docker Engine shows them when the container is started with deploy/run.sh.".into()
            }),
        };
        meter.now.untold.extend(unseen.clone());
        Ok(Self {
            system,
            only: only.map(|pids| pids.iter().copied().map(Pid::from_u32).collect()),
            marks: HashMap::new(),
            held: Held::default(),
            shut_in,
            contained: machine && contained(),
            unseen,
            renamed: false,
            empty_sessions: (shut_in && std::env::var("PRAETORIUM_CONTAINER").as_deref() == Ok("windows"))
                .then(|| (Instant::now(), HashSet::new())),
            counters: machine.then(Counters::new),
            beyond,
            is_new: false,
            is_missed: false,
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

    /// Takes in what the system beyond has answered, and asks it again when it is time. Says whether an answer came.
    pub fn ask(&mut self, watched: bool, index: &Index) -> bool {
        let Some(beyond) = &mut self.beyond else { return false };
        if !beyond.look(watched, self.is_missed, last_agent(index).unwrap_or(beyond.through)) {
            return false;
        }
        let why = beyond.seen.as_ref().err().cloned();
        if why != self.unseen {
            let untold = &mut self.meter.now.untold;
            untold.retain(|line| Some(line) != self.unseen.as_ref());
            untold.extend(why.clone());
            self.unseen = why;
        }
        (self.is_new, self.is_missed) = (true, false);
        true
    }

    /// Whether a system beyond was asked and has never answered yet.
    pub fn waits(&self) -> bool {
        self.beyond.as_ref().is_some_and(Beyond::waits)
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
        if self.beyond.is_some() && !std::mem::take(&mut self.is_new) {
            return None;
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
        let seen = self.beyond.as_ref().and_then(|beyond| beyond.seen.clone().ok());
        let marked =
            alone.iter().map(|pid| (HERE, *pid)).chain(seen.iter().flat_map(|seen| seen.marks.keys().map(|pid| (BEYOND, *pid))));
        let said: HashMap<(Side, u32), String> =
            marked.filter_map(|(side, pid)| Some(((side, pid), self.starter(index, side, pid, "")?))).collect();

        let mut sides = vec![(looked, &here)];
        let whole = match (&seen, &mut self.counters) {
            (Some(seen), _) => {
                sides.push((seen.looked, &seen.programs));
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
        self.meter.take(when::now(), whole, &sides, &self.agents, |side, pid| said.get(&(side, pid)).cloned());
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
    fn starter(&self, index: &Index, side: Side, pid: u32, but: &str) -> Option<String> {
        let marks = if side == HERE {
            self.marks.get(&(pid, self.system.process(Pid::from_u32(pid))?.start_time()))?
        } else {
            self.beyond.as_ref()?.seen.as_ref().ok()?.marks.get(&pid)?
        };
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
        self.about(side, pid).is_some_and(|(started, _)| started as i64 * 1000 <= at + 2000)
    }

    /// When a program started, and the number of the one that started it.
    fn about(&self, side: Side, pid: u32) -> Option<(u64, Option<u32>)> {
        if side == HERE {
            let program = self.system.process(Pid::from_u32(pid))?;
            return Some((program.start_time(), program.parent().map(Pid::as_u32)));
        }
        let program = self.beyond.as_ref()?.seen.as_ref().ok()?.programs.get(&pid)?;
        Some((program.started, program.parent))
    }

    /// All agents that live, by their ids. Keep who started them while their programs can still tell us.
    pub fn living(&mut self, index: &Index, homes: &[Home]) -> Result<Living, String> {
        self.renamed = false;
        let through = match &self.beyond {
            Some(beyond) => beyond.through,
            None => last_agent(index).map_err(|e| e.to_string())?,
        };
        self.look();
        let mut living = HashMap::new();
        let mut runs: Vec<((Side, u32), String)> = Vec::new();
        // When the system beyond was asked last. Who began later is not known to it.
        let asked = self.beyond.as_ref().and_then(|beyond| Some(beyond.seen.as_ref().ok()?.at));
        let mut is_missed = false;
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
                let side = match (domain(&session), &self.beyond) {
                    (Some(system), Some(beyond)) if system == beyond.domain() => Some(BEYOND),
                    (None, Some(_)) if self.shut_in => Some(BEYOND),
                    _ => (!self.shut_in && !elsewhere(&session)).then_some(HERE),
                };
                let unseen = match side {
                    None => Some("It runs in another system, where praetorium cannot look".to_string()),
                    Some(side) => self.unseen.clone().filter(|_| side == BEYOND),
                };
                let (Some(side), None) = (side, &unseen) else {
                    living.insert(id.into(), Told::Known { state: State::Unknown, why: unseen.unwrap_or_default() });
                    continue;
                };
                if !self.lives(side, pid as u32, started) {
                    is_missed |= side == BEYOND && asked.is_some_and(|at| started < i64::MAX - 2000 && started > at);
                    continue;
                }
                let (state, why) = match session["status"].as_str() {
                    Some("busy") => (State::Running, "Its program runs and says it is busy".to_string()),
                    Some("idle") => (State::Idle, "Its program runs and waits for a prompt".to_string()),
                    Some(other) => (State::Idle, format!("Its program runs and says \"{other}\"")),
                    None => (State::Unknown, "Its program runs, but does not say what it does".to_string()),
                };
                living.insert(id.into(), Told::Known { state, why });
                runs.push(((side, pid as u32), id.to_string()));
                self.renamed |= note_session(index, home, id, &session)?;
            }
        }
        // Until its first message a Claude agent exists only for the life of the session.
        let sessions = serde_json::to_string(&living.keys().collect::<Vec<_>>()).unwrap();
        let ended = "DELETE FROM agent WHERE app='claude' AND file IS NULL AND id NOT IN (SELECT value FROM json_each(?1))";
        self.renamed |= index.remove_agents(|c| c.execute(ended, [sessions])).map_err(|e| e.to_string())? > 0;
        let recent = recent(index).map_err(|e| e.to_string())?;
        let main: Vec<String> = runs.iter().map(|(_, id)| id.clone()).collect();
        for sub in subagents(index, &main).map_err(|e| e.to_string())? {
            living.insert(
                sub,
                Told::Known { state: State::Running, why: "The agent it belongs to runs, and it has not answered yet".into() },
            );
        }
        // The program that has a conversation open identifies itself by holding the file.
        let mut files: Vec<PathBuf> = Vec::new();
        let mut owner: HashMap<PathBuf, &Recent> = HashMap::new();
        for agent in &recent {
            let Some(file) = agent.file.as_ref().map(PathBuf::from) else { continue };
            let held = match (lock(agent), file.parent().and_then(Path::parent)) {
                (Some(lock), _) => vec![lock],
                (None, Some(home)) if agent.app == App::Antigravity => {
                    vec![file.clone(), home.join("presence").join(format!("{}.lock", agent.id))]
                }
                _ => vec![file],
            };
            for file in held.into_iter().filter(|file| file.exists()) {
                files.push(file.clone());
                owner.insert(file, agent);
            }
        }
        let mut open: Vec<(&Recent, Side, u32)> = Vec::new();
        // Alone in a container it would only find itself.
        if !self.shut_in {
            open.extend(self.holders(&files).into_iter().filter_map(|(file, pid)| Some((*owner.get(&file)?, HERE, pid))));
        }
        if let Some(Ok(seen)) = self.beyond.as_ref().map(|beyond| &beyond.seen) {
            // The same file has another path there, but its name has the id of the conversation.
            let whose = |name: &str| recent.iter().find(|agent| name.contains(&agent.id));
            open.extend(seen.open.iter().filter_map(|(name, pid)| Some((whose(name)?, BEYOND, *pid))));
        }
        for (agent, side, pid) in open {
            if agent.turn.as_deref() == Some("killed") {
                continue;
            }
            living.insert(agent.id.clone(), Told::Held);
            runs.push(((side, pid), agent.id.clone()));
        }
        self.follow_antigravity(index, &recent, &runs, &mut living).map_err(|e| e.to_string())?;
        let missing: Vec<&Recent> =
            recent.iter().filter(|a| a.turn.as_deref() == Some("open") && !living.contains_key(&a.id)).collect();
        if self.contained && !self.shut_in {
            let is_barred = missing.iter().any(|agent| lock(agent).is_none()) && crate::held::barred();
            self.unseen = is_barred.then(|| BARRED.into());
        }
        for agent in missing {
            is_missed |= asked.is_some_and(|at| agent.started > Some(at));
            if let Some(why) = self.unseen.as_ref().filter(|_| self.shut_in || self.beyond.is_some() || lock(agent).is_none()) {
                living.insert(agent.id.clone(), Told::Known { state: State::Unknown, why: why.clone() });
            }
        }
        self.agents = runs.iter().cloned().collect();
        self.is_missed = is_missed;
        self.note_starters(index, &runs)?;
        Ok(Living { agents: living, through })
    }

    /// An open turn alone can be left behind by a crash. Follow the very same program until the turn
    /// ends or the program exits. A working child also identifies the parent waiting for it.
    fn follow_antigravity(
        &mut self,
        index: &Index,
        recent: &[Recent],
        runs: &[((Side, u32), String)],
        living: &mut HashMap<String, Told>,
    ) -> rusqlite::Result<()> {
        let mut work: HashMap<_, _> = recent
            .iter()
            .filter(|a| a.app == App::Antigravity && a.turn.as_deref() == Some("open"))
            .map(|a| (a.id.as_str(), a.parent.as_deref()))
            .collect();
        if work.is_empty() {
            return Ok(());
        }
        let mut owners = index.read(|c| {
            let mut all = c.prepare_cached("SELECT id,side,pid,started FROM apps.antigravity")?;
            all.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, (r.get::<_, u8>(1)? as Side, r.get(2)?, r.get::<_, i64>(3)? as u64)))
            })?
            .collect::<rusqlite::Result<HashMap<_, _>>>()
        })?;
        for ((side, pid), id) in runs {
            if work.contains_key(id.as_str())
                && let Some((at, _)) = self.about(*side, *pid)
                && at != 0
                && owners.get(id) != Some(&(*side, *pid, at))
            {
                index.write(|c| {
                    c.execute("INSERT OR REPLACE INTO apps.antigravity VALUES(?1,?2,?3,?4)", (id, *side as u8, pid, at as i64))
                })?;
                owners.insert(id.clone(), (*side, *pid, at));
            }
        }
        // We can have started in the middle of a command, after the database was closed.
        if !self.shut_in {
            let programs: Vec<_> =
                self.system.processes().iter().filter(|(_, p)| p.thread_kind().is_none()).map(|(pid, _)| pid.as_u32()).collect();
            self.learn(&programs);
        }
        let here = self.marks.iter().filter_map(|(&(pid, at), marks)| (self.about(HERE, pid)?.0 == at).then_some(marks));
        let beyond = self.beyond.iter().filter_map(|b| b.seen.as_ref().ok()).flat_map(|s| s.marks.values());
        let commands = here.chain(beyond).filter_map(|marks| marks.get(ANTIGRAVITY));
        let still_here =
            owners.iter().filter_map(|(id, &(side, pid, started))| (self.about(side, pid)?.0 == started).then_some(id));
        let holders = runs.iter().map(|(_, id)| id);
        let mut active: Vec<_> = holders.chain(still_here).chain(commands).map(String::as_str).collect();
        while let Some(id) = active.pop() {
            if let Some(parent) = work.remove(id) {
                living.entry(id.to_string()).or_insert_with(|| Told::Known {
                    state: State::Running,
                    why: "Antigravity is still working on this turn or on a subagent's turn".into(),
                });
                active.extend(parent);
            }
        }
        // On a first look between writes, the name alone cannot identify the conversation.
        if !work.is_empty()
            && self.unseen.is_none()
            && let Some(first) = self.antigravity_since()
        {
            for agent in recent {
                if work.contains_key(agent.id.as_str())
                    && !owners.contains_key(&agent.id)
                    && agent.updated.max(agent.started).is_none_or(|at| at >= first)
                {
                    living.insert(
                        agent.id.clone(),
                        Told::Known {
                            state: State::Unknown,
                            why: "Antigravity is running, but the program working on this turn is not known".into(),
                        },
                    );
                }
            }
        }
        Ok(())
    }

    /// An open record left by a crash can predate every running copy of the app.
    fn antigravity_since(&self) -> Option<i64> {
        let app =
            |name: &str| matches!(name.to_ascii_lowercase().as_str(), "agy" | "agy.exe" | "antigravity" | "antigravity.exe");
        let here = self.system.processes().values().filter(|p| app(&p.name().to_string_lossy())).map(|p| p.start_time());
        let beyond = self.beyond.iter().filter_map(|b| b.seen.as_ref().ok()).flat_map(|s| s.programs.values());
        here.chain(beyond.filter(|p| app(&p.name)).map(|p| p.started)).min().map(|s| s as i64 * 1000)
    }

    /// Each agent whose program was started from the command line of another one.
    fn note_starters(&mut self, index: &Index, runs: &[((Side, u32), String)]) -> Result<(), String> {
        for ((side, pid), id) in runs {
            // The nearest agent among the programs above it; when that is gone, the one its environment names.
            let above_of = |pid: u32| self.about(*side, pid).and_then(|(_, up)| up);
            let mut above = above_of(*pid);
            let mut nearest = None;
            for _ in 0..32 {
                let Some(up) = above else { break };
                if let Some(found) = self.agents.get(&(*side, up)).filter(|found| *found != id) {
                    nearest = Some(found.clone());
                    break;
                }
                above = above_of(up);
            }
            if *side == HERE {
                self.learn(&[*pid]);
            }
            let parent = nearest.or_else(|| self.starter(index, *side, *pid, id));
            if let Some(parent) = parent {
                index
                    .write(|c| c.execute("INSERT OR IGNORE INTO started_by SELECT ?1, ?2 WHERE NOT EXISTS (SELECT 1 FROM started_by WHERE child = ?1)", [id, &parent]))
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
}

/// The file on which an app keeps a lock for as long as it has the conversation open, and which it takes away with the end.
/// None where it has no such file, as with a Codex from before the summer of 2026.
fn lock(agent: &Recent) -> Option<PathBuf> {
    let file = Path::new(agent.file.as_ref()?);
    if agent.app == App::Antigravity {
        // Whoever has a database open in this way holds a lock on the memory that all its readers share.
        return file.extension().is_some_and(|end| end == "db").then(|| file.with_extension("db-shm"));
    }
    let folder = file.ancestors().find(|folder| folder.ends_with("sessions"))?.with_file_name("thread-writer-locks");
    folder.is_dir().then(|| folder.join(format!("{}.lock", agent.id)))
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
    contained() && std::fs::read_to_string("/proc/2/comm").map_or(true, |name| name.trim() != "kthreadd")
}

fn contained() -> bool {
    ["/.dockerenv", "/run/.containerenv"].iter().any(|mark| Path::new(mark).exists())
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

/// Note a session before its first message, and any new name it has on resuming.
fn note_session(index: &Index, home: &Home, id: &str, session: &Value) -> Result<bool, String> {
    let name = session["name"].as_str().filter(|s| !s.is_empty());
    let known = index.read(|c| {
        c.prepare_cached(
            "SELECT 1 FROM agent WHERE id = ?1 AND (?2 IS NULL OR name_source > ?3 OR (name_source = ?3 AND name = ?2))",
        )?
        .exists(rusqlite::params![id, name, NameSource::Session as i64])
    });
    if known.map_err(|e| e.to_string())? {
        return Ok(false);
    }
    let started = session["startedAt"].as_i64();
    let agent = crate::index::Agent {
        id: id.into(),
        name: name.map(str::to_string),
        name_source: if name.is_some() { NameSource::Session } else { NameSource::Automatic },
        cwd: session["cwd"].as_str().map(str::to_string),
        started,
        updated: started,
        ..Default::default()
    };
    let project = agent.cwd.as_deref().map(|cwd| crate::scan::Projects::default().of(cwd));
    index
        .write(|c| crate::index::put_agent(c, home.app, &home.account, None, project.as_deref(), &agent))
        .map(|()| true)
        .map_err(|e| e.to_string())
}

struct Recent {
    id: String,
    app: App,
    turn: Option<String>,
    file: Option<String>,
    started: Option<i64>,
    updated: Option<i64>,
    parent: Option<String>,
}

/// Recent conversations and every unfinished turn of Antigravity, even when it has no date yet.
fn recent(index: &Index) -> rusqlite::Result<Vec<Recent>> {
    let mut found = Vec::new();
    for app in [App::Codex, App::Antigravity] {
        found.extend(index.read(|c| {
            let mut all = c.prepare_cached(
                // Antigravity can leave last_modified_time at year 1 until well into a turn.
                "SELECT * FROM (SELECT id, turn, file, started, parent, updated FROM agent
                 WHERE app = ?1 AND file IS NOT NULL AND updated > ?2 ORDER BY updated DESC LIMIT ?3)
                 UNION SELECT id, turn, file, started, parent, updated FROM agent
                 WHERE app = ?1 AND app = 'antigravity' AND turn = 'open'",
            )?;
            let since = when::now() - DAYS * 86_400_000;
            all.query_map(rusqlite::params![app.key(), since, LOOKED_AT as i64], |r| {
                Ok(Recent {
                    id: r.get(0)?,
                    app,
                    turn: r.get(1)?,
                    file: r.get(2)?,
                    started: r.get(3)?,
                    parent: r.get(4)?,
                    updated: r.get(5)?,
                })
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
