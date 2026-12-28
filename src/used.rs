//! What the pages ask about tokens and limits: by day, account, model, project, task and agent.

use crate::homes::Home;
use crate::index::{Index, SLOT};
use crate::limits;
use rusqlite::{OptionalExtension, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// When each day of the chart begins, parted by commas: only the page knows the days of who looks at it.
    pub days: String,
    /// The time that the lists speak of.
    pub since: i64,
    pub until: Option<i64>,
    /// `app/account`, or several of them with `|` between, for one that has several homes. `?` asks for what is not known.
    pub account: String,
    pub model: String,
    pub project: String,
    pub task: String,
    pub agent: String,
}

/// Tokens: read anew, from the cache, put into the cache, and written by the model; and in how many answers.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize)]
pub struct Sum {
    pub fresh: i64,
    pub cached: i64,
    pub written: i64,
    pub output: i64,
    pub answers: i64,
}

impl Sum {
    fn add(&mut self, one: &Sum) {
        self.fresh += one.fresh;
        self.cached += one.cached;
        self.written += one.written;
        self.output += one.output;
        self.answers += one.answers;
    }

    /// All tokens; the lists go by it.
    fn total(&self) -> i64 {
        self.output + self.fresh + self.written + self.cached
    }
}

const PARTS: [&str; 5] = ["account", "model", "project", "task", "agent"];
/// So many of each list are told one by one; the page says how many there are.
const LONGEST: usize = 200;

struct Agent {
    id: String,
    account: String,
    project: String,
    model: String,
}

#[derive(Default)]
struct Variants {
    labelled: bool,
    sums: HashMap<String, Sum>,
}

pub fn used(index: &Index, asked: &Asked) -> Result<Value> {
    let days: Vec<i64> = asked.days.split(',').filter_map(|day| day.parse().ok()).collect();
    let wanted = [&asked.account, &asked.model, &asked.project, &asked.task, &asked.agent];
    let begin = days.first().copied().unwrap_or(asked.since).min(asked.since);
    let until = asked.until.unwrap_or(i64::MAX);
    let work = Work::read(index)?;
    let parents = index.parents()?;
    let mut by_day: Vec<HashMap<String, Sum>> = vec![HashMap::new(); days.len()];
    let mut lists: [HashMap<String, Sum>; 5] = Default::default();
    let mut variants: HashMap<String, Variants> = HashMap::new();
    let mut whole = Sum::default();
    index.read(|c| {
        let mut agents: HashMap<String, Agent> = HashMap::new();
        let mut one = c.prepare_cached("SELECT app, account, project, model FROM agent WHERE id = ?1")?;
        let mut all =
            c.prepare_cached("SELECT agent, model, at, fresh, cached, written, output, answers, label FROM used WHERE at >= ?1")?;
        let mut rows = all.query([begin])?;
        while let Some(row) = rows.next()? {
            let id = row.get_ref(0)?.as_str()?;
            if !agents.contains_key(id) {
                let known = one.query_row([id], |r| {
                    let text =
                        |at: usize| Ok::<_, rusqlite::Error>(r.get::<_, Option<String>>(at)?.unwrap_or_else(|| "?".into()));
                    let account = format!("{}/{}", r.get::<_, String>(0)?, r.get::<_, String>(1)?);
                    Ok(Agent { id: id.into(), account, project: text(2)?, model: text(3)? })
                });
                let unknown = || "?".to_string();
                let agent =
                    known.unwrap_or_else(|_| Agent { id: id.into(), account: unknown(), project: unknown(), model: unknown() });
                agents.insert(id.to_string(), agent);
            }
            let agent = &agents[id];
            let at: i64 = row.get(2)?;
            let model = Some(row.get_ref(1)?.as_str()?).filter(|model| !model.is_empty()).unwrap_or(&agent.model);
            // What it claimed or finished within these minutes counts for all of them.
            let task = [at, at + SLOT].into_iter().find_map(|at| work.at(&agent.id, at, &parents)).unwrap_or("?");
            let parts = [agent.account.as_str(), model, &agent.project, task, &agent.id];
            let fits = std::array::from_fn::<bool, 5, _>(|n| {
                wanted[n].is_empty() || wanted[n] == parts[n] || n == 0 && wanted[n].split('|').any(|one| one == parts[n])
            });
            let missed = fits.iter().filter(|fits| !**fits).count();
            let sum =
                Sum { fresh: row.get(3)?, cached: row.get(4)?, written: row.get(5)?, output: row.get(6)?, answers: row.get(7)? };
            if missed == 0
                && let Some(day) = days.partition_point(|day| *day <= at).checked_sub(1)
            {
                add(&mut by_day[day], parts[0], &sum);
            }
            if at < asked.since || at >= until || missed > 1 {
                continue;
            }
            for (n, list) in lists.iter_mut().enumerate() {
                // A list shows what else there is beside the one that is chosen in it.
                if missed == 0 || !fits[n] {
                    add(list, parts[n], &sum);
                    if PARTS[n] == "model" {
                        let label = row.get_ref(8)?.as_str()?;
                        let parts = variants.entry(model.to_string()).or_default();
                        // Beside a named variant, the answers without a label stand under their app.
                        let name = if label.is_empty() {
                            match agent.account.split_once('/') {
                                Some(("claude", _)) => "Claude Code",
                                Some(("codex", _)) => "Codex",
                                Some(("antigravity", _)) => "Antigravity",
                                _ => model,
                            }
                        } else {
                            parts.labelled |= label != model;
                            label
                        };
                        add(&mut parts.sums, name, &sum);
                    }
                }
            }
            if missed == 0 {
                whole.add(&sum);
            }
        }
        Ok(())
    })?;
    let first: Option<i64> = index.read(|c| c.query_row("SELECT min(at) FROM used", [], |r| r.get(0)))?;
    let day = |(at, sums): (&i64, HashMap<String, Sum>)| json!({"at": at, "of": listed(sums, usize::MAX).0});
    let mut answer = json!({"whole": whole, "first": first, "days": days.iter().zip(by_day).map(day).collect::<Vec<_>>()});
    for (name, list) in PARTS.iter().zip(lists) {
        let count = list.len();
        let (mut all, more) = listed(list, LONGEST);
        if *name == "agent" {
            for one in &mut all {
                one["about"] = about(index, one["name"].as_str().unwrap_or_default())?;
            }
        } else if *name == "model" {
            for one in &mut all {
                let model = one["name"].as_str().unwrap_or_default();
                if let Some(parts) = variants.remove(model)
                    && parts.labelled
                {
                    one["variants"] = listed(parts.sums, usize::MAX).0.into();
                }
            }
        }
        answer[*name] = json!({"count": count, "all": all, "more": more});
    }
    Ok(answer)
}

fn add(to: &mut HashMap<String, Sum>, name: &str, sum: &Sum) {
    match to.get_mut(name) {
        Some(known) => known.add(sum),
        None => drop(to.insert(name.to_string(), *sum)),
    }
}

/// The largest first, and the sum of those after so many.
fn listed(sums: HashMap<String, Sum>, most: usize) -> (Vec<Value>, Sum) {
    let mut all: Vec<(String, Sum)> = sums.into_iter().collect();
    all.sort_by(|a, b| b.1.total().cmp(&a.1.total()).then_with(|| a.0.cmp(&b.0)));
    let mut more = Sum::default();
    all.iter().skip(most).for_each(|(_, sum)| more.add(sum));
    (all.into_iter().take(most).map(|(name, sum)| json!({"name": name, "sum": sum})).collect(), more)
}

/// The little of an agent that a row shows and a reference names; null for one that is not known.
pub fn about(index: &Index, id: &str) -> Result<Value> {
    index.read(|c| {
        let mut one = c.prepare_cached(
            "SELECT app, account, project, name, role, model, substr(prompt, 1, 200), started, file FROM agent WHERE id = ?1",
        )?;
        let found = one.query_row([id], |r| {
            let text = |at: usize| r.get::<_, Option<String>>(at);
            Ok(json!({"id": id, "app": text(0)?, "account": text(1)?, "project": text(2)?, "name": text(3)?, "role": text(4)?,
                "model": text(5)?, "prompt": text(6)?, "started": r.get::<_, Option<i64>>(7)?, "file": text(8)?}))
        });
        Ok(found.optional()?.unwrap_or_default())
    })
}

/// Which task each agent had claimed when, by its own calls to pensum: the one it claimed last of those it still holds.
struct Work(HashMap<String, Vec<(i64, Option<String>)>>);

impl Work {
    fn read(index: &Index) -> Result<Self> {
        let mut holds: HashMap<String, Vec<String>> = HashMap::new();
        let mut work: HashMap<String, Vec<(i64, Option<String>)>> = HashMap::new();
        index.read(|c| {
            let mut all = c.prepare_cached(
                "SELECT agent, name, at, args FROM call WHERE tool = 'pensum' AND name IN ('claim', 'complete', 'close') AND state = 1 ORDER BY at, n",
            )?;
            let mut rows = all.query([])?;
            while let Some(row) = rows.next()? {
                let (agent, name, at): (String, String, i64) = (row.get(0)?, row.get(1)?, row.get(2)?);
                let args: Value = serde_json::from_str(row.get_ref(3)?.as_str()?).unwrap_or_default();
                let Some(id) = args["id"].as_str() else { continue };
                let held = holds.entry(agent.clone()).or_default();
                held.retain(|held| held != id);
                if name == "claim" && args["give_back"].is_null() {
                    held.push(id.to_string());
                }
                work.entry(agent).or_default().push((at, held.last().cloned()));
            }
            Ok(())
        })?;
        Ok(Self(work))
    }

    /// The task of an agent at a time; one that has claimed none works for the task of the agent that started it.
    fn at<'a>(&'a self, agent: &'a str, at: i64, parents: &'a HashMap<String, String>) -> Option<&'a str> {
        let mut agent = agent;
        for _ in 0..16 {
            let own = self.0.get(agent).and_then(|all| all.get(all.partition_point(|(since, _)| *since <= at).checked_sub(1)?));
            if let Some((_, Some(task))) = own {
                return Some(task);
            }
            agent = parents.get(agent)?;
        }
        None
    }
}

/// How much of each account's limits is used, and as of when. What an app does not tell has the
/// reason in its place. `may_ask` says whether praetorium starts the apps at all.
pub fn allowances(index: &Index, homes: &[Home], asked: &limits::Asked, user: &Path, may_ask: bool) -> Result<Value> {
    let known = |home: &Home| {
        index.read(|c| {
            let mut all = c.prepare_cached(
                "SELECT name, minutes, used, until, plan, at, about FROM allowance WHERE app = ?1 AND account = ?2 ORDER BY minutes DESC, name",
            )?;
            let found = all.query_map([home.app.key(), &home.account], |r| {
                Ok(json!({"name": r.get::<_, String>(0)?, "minutes": r.get::<_, i64>(1)?, "used": r.get::<_, f64>(2)?,
                    "until": r.get::<_, Option<i64>>(3)?, "plan": r.get::<_, Option<String>>(4)?, "at": r.get::<_, i64>(5)?, "about": r.get::<_, Option<String>>(6)?}))
            })?;
            found.collect::<Result<Vec<_>>>()
        })
    };
    let told = limits::displayed(index, homes, user)?.into_iter().map(|row| {
        let own = row.homes;
        // Of several homes one has the program that tells.
        let home = own.iter().find(|home| limits::answers(home, user)).unwrap_or(&own[0]);
        let mut known = known(home)?;
        let key = (home.app, home.account.clone());
        let why = match asked.wrong.get(&key) {
            Some(wrong) => Some(wrong.as_str()),
            None if !known.is_empty() => None,
            None if !limits::answers(home, user) && crate::homes::apps().is_some() => Some("No WSL app has identified this account."),
            None if !limits::answers(home, user) => Some("Only Antigravity's command line tells them, and it has no home folder here."),
            None if !may_ask => Some("With find = false in settings.toml praetorium starts none of the apps, and so asks for no limits."),
            None if asked.now.contains(&key) => Some("being asked for now"),
            None if asked.at.contains_key(&key) => Some("This account has no limits, by its app."),
            None => Some("not asked yet"),
        };
        let why = why.map(|reason| {
            if crate::homes::apps().is_some() && may_ask && !asked.now.contains(&key) {
                known.clear();
                format!("{reason} {}", limits::sign_in(home))
            } else {
                reason.to_string()
            }
        });
        Ok(json!({"app": home.app, "account": own[0].account, "homes": own.iter().map(|home| &home.account).collect::<Vec<_>>(), "limits": known, "why": why}))
    });
    Ok(Value::Array(told.collect::<Result<_>>()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_goes_by_all_tokens_and_nothing_is_lost_where_it_is_cut_off() {
        let one = |n: i64| Sum { fresh: 1, cached: 1000 * n, written: 2, output: 100 - n, answers: 1 };
        let sums: HashMap<String, Sum> = (0..50).map(|n| (format!("boat {n}"), one(n))).collect();
        let mut whole = Sum::default();
        sums.values().for_each(|sum| whole.add(sum));
        let (all, more) = listed(sums, 20);
        assert_eq!((all.len(), &all[0]["name"], more.answers), (20, &json!("boat 49"), 30));
        let shown: i64 = all
            .iter()
            .flat_map(|one| ["fresh", "cached", "written", "output"].map(|part| one["sum"][part].as_i64().unwrap()))
            .sum();
        assert_eq!(shown + more.total(), whole.total());
    }
}
