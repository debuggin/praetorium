//! What the machine is loaded with, now and over the last hour, and how much of it is by programs that agents started.
//!
//! The system's own counters say how loaded the whole is. Which agent a program belongs to is told by the tree of
//! programs; all that belongs to none is one sum, the whole less the agents' part.

use serde::Serialize;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::Instant;

/// The state of the whole machine. What the system does not tell is None.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Whole {
    /// So many threads its processors have.
    pub threads: usize,
    /// In percent of all processors.
    pub cpu: Option<f64>,
    /// In bytes: what is in use, and all there is.
    pub memory: Option<(u64, u64)>,
    /// Every one there is, in the order of their names; none when the system does not tell.
    pub disks: Vec<Disk>,
    pub gpu: Option<Gpu>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Disk {
    pub name: String,
    /// In how many percent of the time it had something to do.
    pub busy: f64,
    /// Bytes in a second.
    pub read: f64,
    pub written: f64,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Gpu {
    pub busy: f64,
    pub memory: Option<u64>,
    /// The same by program.
    #[serde(skip)]
    pub by: HashMap<u32, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub parent: Option<u32>,
    /// In seconds since 1970.
    pub started: u64,
    /// What it has used of the processors since then, in milliseconds.
    pub cpu: u64,
    pub memory: u64,
    pub name: String,
}

/// All programs of one system, by their numbers.
pub type Programs = HashMap<u32, Program>;

/// What the programs of one agent use.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Share {
    pub agent: String,
    pub cpu: f64,
    pub memory: u64,
    pub gpu: f64,
    pub programs: usize,
    /// The name that uses most of the processors among them, and how many have it.
    pub most: Option<(String, usize)>,
}

/// The mean of some seconds.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Point {
    pub at: i64,
    pub cpu: Option<f64>,
    pub memory: Option<f64>,
    /// By their names. One that was not there has none.
    pub disks: BTreeMap<String, f64>,
    pub gpu: Option<f64>,
    /// The agents' part of the processors and of the memory, in percent of all.
    pub agents: (f64, f64),
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct Load {
    /// 0 until something was measured.
    pub at: i64,
    pub whole: Whole,
    pub agents: Vec<Share>,
    pub hour: VecDeque<Point>,
    /// Why something is not told, for people.
    pub untold: Vec<String>,
}

/// How long a point of the last hour is, in milliseconds.
const STEP: i64 = 15_000;
const HOUR: i64 = 3_600_000;

/// One of the systems whose programs are seen: this one, and beside it Windows for the one in WSL.
pub type Side = usize;
type Key = (Side, u32, u64);

/// What the programs of each name have used, and how many there are.
type Names<'a> = HashMap<&'a str, (u64, usize)>;

/// The programs of each system, with the moment in which they were looked at.
pub type Sides<'a> = &'a [(Instant, &'a Programs)];

/// Puts the programs down to the agents, look by look.
#[derive(Default)]
pub struct Meter {
    last: Vec<Instant>,
    /// Whose each program is: that stays so when the shell between it and its agent has ended.
    owners: HashMap<Key, String>,
    /// What each had used at the last look.
    before: HashMap<Key, u64>,
    sum: (i64, Vec<Point>),
    pub now: Load,
}

impl Meter {
    /// Takes in one look: the state of the whole, the programs of each system, those that are an agent themselves, and
    /// what the environment of a program that stands below none of them says about who started it.
    pub fn take(
        &mut self,
        at: i64,
        whole: Whole,
        sides: Sides,
        agents: &HashMap<(Side, u32), String>,
        said: impl Fn(Side, u32) -> Option<String>,
    ) {
        let last = std::mem::replace(&mut self.last, sides.iter().map(|(at, _)| *at).collect());
        let compared = last.len() == sides.len();
        let mut owners = HashMap::new();
        let mut before = HashMap::new();
        let mut shares: HashMap<String, (Share, Names)> = HashMap::new();
        for (side, (looked, programs)) in sides.iter().enumerate() {
            // The time that all processors together had since the last look, in milliseconds.
            let had = last.get(side).map_or(0.0, |last| (*looked - *last).as_secs_f64() * 1000.0) * whole.threads as f64;
            for (pid, program) in *programs {
                let key = (side, *pid, program.started);
                before.insert(key, program.cpu);
                let Some(owner) = self.owner(side, *pid, programs, agents).or_else(|| said(side, *pid)) else { continue };
                // One that is new since the last look has used all of its time since then.
                let used = program.cpu.saturating_sub(self.before.get(&key).copied().unwrap_or(0));
                let (share, names) = shares.entry(owner.clone()).or_default();
                if had > 0.0 {
                    share.cpu += used as f64 / had * 100.0;
                }
                share.memory += program.memory;
                share.gpu +=
                    whole.gpu.as_ref().filter(|_| side + 1 == sides.len()).and_then(|gpu| gpu.by.get(pid)).unwrap_or(&0.0);
                share.programs += 1;
                let name = names.entry(&program.name).or_default();
                *name = (name.0 + used, name.1 + 1);
                owners.insert(key, owner);
            }
        }
        (self.owners, self.before) = (owners, before);
        let mut agents: Vec<Share> = shares
            .into_iter()
            .map(|(agent, (share, names))| {
                let most =
                    names.into_iter().max_by_key(|(name, (used, _))| (*used, *name)).map(|(name, (_, n))| (name.into(), n));
                Share { agent, most, ..share }
            })
            .collect();
        agents.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then_with(|| b.memory.cmp(&a.memory)));
        // The first look has nothing to compare the processors with.
        if compared {
            self.keep(at, &whole, &agents);
            self.now = Load {
                at,
                whole,
                agents,
                hour: std::mem::take(&mut self.now.hour),
                untold: std::mem::take(&mut self.now.untold),
            };
        }
    }

    /// The programs that the tree puts down to no agent.
    pub fn alone(&self, side: Side, programs: &Programs, agents: &HashMap<(Side, u32), String>) -> Vec<u32> {
        programs.keys().filter(|pid| self.owner(side, **pid, programs, agents).is_none()).copied().collect()
    }

    /// The nearest agent above a program.
    fn owner(&self, side: Side, pid: u32, programs: &Programs, agents: &HashMap<(Side, u32), String>) -> Option<String> {
        let (mut pid, mut program) = (pid, programs.get(&pid)?);
        for _ in 0..64 {
            if let Some(agent) = agents.get(&(side, pid)).or_else(|| self.owners.get(&(side, pid, program.started))) {
                return Some(agent.clone());
            }
            // A number is given again when its program has ended: no parent is younger than its child.
            let above = program.parent.and_then(|up| Some((up, programs.get(&up)?)));
            (pid, program) = above.filter(|(up, parent)| *up != pid && parent.started <= program.started)?;
        }
        None
    }

    /// Adds a look to the last hour.
    fn keep(&mut self, at: i64, whole: &Whole, agents: &[Share]) {
        let of = |memory: u64| whole.memory.map_or(0.0, |(_, all)| memory as f64 / all.max(1) as f64 * 100.0);
        let point = Point {
            at,
            cpu: whole.cpu,
            memory: whole.memory.map(|(used, _)| of(used)),
            disks: whole.disks.iter().map(|disk| (disk.name.clone(), disk.busy)).collect(),
            gpu: whole.gpu.as_ref().map(|gpu| gpu.busy),
            agents: (agents.iter().map(|share| share.cpu).sum(), of(agents.iter().map(|share| share.memory).sum())),
        };
        if self.sum.0 != at / STEP {
            self.sum = (at / STEP, Vec::new());
            self.now.hour.push_back(Point::default());
        }
        self.sum.1.push(point);
        if let Some(last) = self.now.hour.back_mut() {
            *last = mean(at / STEP * STEP, &self.sum.1);
        }
        while self.now.hour.front().is_some_and(|point| point.at < at - HOUR) {
            self.now.hour.pop_front();
        }
    }
}

fn mean(at: i64, of: &[Point]) -> Point {
    let all = |part: &dyn Fn(&Point) -> Option<f64>| {
        let told: Vec<f64> = of.iter().filter_map(part).collect();
        (!told.is_empty()).then(|| told.iter().sum::<f64>() / told.len() as f64)
    };
    let mut disks: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for (name, busy) in of.iter().flat_map(|point| &point.disks) {
        let sum = disks.entry(name.clone()).or_default();
        *sum = (sum.0 + busy, sum.1 + 1.0);
    }
    Point {
        at,
        cpu: all(&|p| p.cpu),
        memory: all(&|p| p.memory),
        disks: disks.into_iter().map(|(name, (sum, count))| (name, sum / count)).collect(),
        gpu: all(&|p| p.gpu),
        agents: (all(&|p| Some(p.agents.0)).unwrap_or(0.0), all(&|p| Some(p.agents.1)).unwrap_or(0.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn program(parent: u32, started: u64, cpu: u64, name: &str) -> Program {
        Program { parent: Some(parent), started, cpu, memory: 100, name: name.into() }
    }

    fn shares(meter: &Meter) -> Vec<(&str, i64, usize)> {
        meter.now.agents.iter().map(|share| (share.agent.as_str(), share.cpu.round() as i64, share.programs)).collect()
    }

    #[test]
    fn a_build_counts_to_the_nearest_agent_above_it() {
        let agents = HashMap::from([((0, 10), "main".to_string()), ((0, 20), "helper".to_string())]);
        let whole = || Whole { threads: 4, cpu: Some(90.0), memory: Some((800, 1000)), ..Default::default() };
        let said = |_, pid| (pid == 50).then(|| "helper".to_string());
        let mut meter = Meter::default();
        let begin = Instant::now();
        let mut programs: Programs = [
            (1, program(0, 1, 0, "system")),
            (10, program(1, 100, 1000, "agent")),
            (11, program(10, 101, 0, "shell")),
            (12, program(11, 102, 0, "compiler")),
            // Started by the first agent, and an agent itself.
            (20, program(11, 103, 0, "agent")),
            // It names a number that a younger program has now: that did not start it.
            (30, program(12, 50, 0, "old")),
            // Its parent is gone, or is a shell that says nothing, but its environment names who started it.
            (49, program(48, 103, 0, "shell")),
            (50, program(49, 104, 0, "left")),
        ]
        .into();
        meter.take(60_000, whole(), &[(begin, &programs)], &agents, said);
        assert_eq!(meter.now.at, 0, "one look alone says nothing of the processors");

        // The shell has ended and the compiler goes on; another compiler began and used one second.
        programs.remove(&11);
        programs.get_mut(&12).unwrap().cpu = 2000;
        programs.insert(13, program(12, 110, 1000, "compiler"));
        let next = begin + Duration::from_secs(1);
        meter.take(61_000, whole(), &[(next, &programs)], &agents, said);
        assert_eq!(shares(&meter), [("main", 75, 3), ("helper", 0, 2)]);
        assert_eq!(meter.now.agents[0].most, Some(("compiler".into(), 2)));
        assert_eq!(meter.now.hour[0].agents, (75.0, 50.0));
    }

    #[test]
    fn the_last_hour_has_a_mean_for_every_quarter_of_a_minute() {
        let mut meter = Meter::default();
        let begin = Instant::now();
        let none = Programs::new();
        for look in 0..=750u64 {
            let whole = Whole { threads: 1, cpu: Some((look % 3) as f64 * 30.0), ..Default::default() };
            let at = begin + Duration::from_secs(look * 5);
            meter.take(look as i64 * 5000, whole, &[(at, &none)], &HashMap::new(), |_, _| None);
        }
        assert_eq!(meter.now.hour.len(), 241);
        assert_eq!((meter.now.hour[7].cpu, meter.now.hour[7].memory), (Some(30.0), None));
    }

    #[test]
    fn a_disk_that_goes_away_leaves_a_gap_and_no_zero() {
        let mut meter = Meter::default();
        let begin = Instant::now();
        let none = Programs::new();
        // The third is there in the first and the last quarter of a minute only.
        for (look, names) in [&["C:", "D:", "E:"][..], &["C:", "D:", "E:"], &["C:", "D:"], &["C:", "D:", "E:"]].iter().enumerate()
        {
            let disk =
                |name: &&str| Disk { name: name.to_string(), busy: if *name == "D:" { 0.0 } else { 40.0 }, ..Default::default() };
            let whole = Whole { threads: 1, disks: names.iter().map(disk).collect(), ..Default::default() };
            let look = look as u64 * 15;
            meter.take(
                60_000 + look as i64 * 1000,
                whole,
                &[(begin + Duration::from_secs(look), &none)],
                &HashMap::new(),
                |_, _| None,
            );
        }
        let hour: Vec<Option<f64>> = meter.now.hour.iter().map(|point| point.disks.get("E:").copied()).collect();
        assert_eq!(hour, [Some(40.0), None, Some(40.0)]);
        assert!(meter.now.hour.iter().all(|point| point.disks["D:"] == 0.0), "one at rest is there");
    }
}
