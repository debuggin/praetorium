//! What the pages ask the index: agents, calls and counts.

use crate::index::{Doing, Index};
use crate::limits::Account;
use crate::live::{Living, State};
use rusqlite::types::Value as Sql;
use rusqlite::{OptionalExtension, Result, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize)]
pub struct Shown {
    pub id: String,
    pub app: String,
    pub account: String,
    pub sub: bool,
    pub parent: Option<String>,
    pub name: Option<String>,
    pub role: Option<String>,
    pub model: Option<String>,
    pub project: Option<String>,
    pub cwd: Option<String>,
    pub prompt: Option<String>,
    pub latest: Option<String>,
    pub turn: Option<String>,
    pub last_line: Option<String>,
    pub turned: Option<i64>,
    pub scripted: bool,
    pub started: Option<i64>,
    pub updated: Option<i64>,
    pub state: State,
    pub why: String,
    pub calls: i64,
    /// So many it started, and so many of them have ended.
    pub children: usize,
    pub ended: usize,
    pub file: Option<String>,
    /// What it has begun and what is not over, while it runs.
    pub doing: Vec<Doing>,
}

const COLUMNS: &str = "a.id, a.app, a.account, a.sub, a.name, a.role, a.model, a.project, a.cwd, a.started, a.updated, a.turn,
    (SELECT count(*) FROM call c WHERE c.agent = a.id), a.file, (SELECT f.doing FROM file f WHERE f.path = a.file), a.last_line, a.turned, a.scripted, a.rowid";

fn shown(r: &rusqlite::Row, living: &Living) -> Result<Shown> {
    let id: String = r.get(0)?;
    let sub: bool = r.get(3)?;
    let turn: Option<String> = r.get(11)?;
    let (state, why) = match living.agents.get(&id) {
        Some(told) => told.state(turn.as_deref()),
        None if r.get::<_, i64>(18)? > living.through => (State::Unknown, "Its program has not been checked yet"),
        None if turn.as_deref() == Some("killed") => (State::Ended, "It was stopped"),
        None if sub && turn.as_deref() == Some("done") => (State::Ended, "It handed in its answer"),
        None if turn.as_deref() == Some("open") => (State::Ended, "Its program is gone; the last turn was not finished"),
        None => (State::Ended, "Its program is gone"),
    };
    Ok(Shown {
        id,
        app: r.get(1)?,
        account: r.get(2)?,
        sub,
        parent: None,
        name: r.get(4)?,
        role: r.get(5)?,
        model: r.get(6)?,
        project: r.get(7)?,
        cwd: r.get(8)?,
        turned: r.get(16)?,
        scripted: r.get(17)?,
        prompt: r.get(19)?,
        latest: r.get(20)?,
        turn,
        last_line: r.get(15)?,
        started: r.get(9)?,
        updated: r.get(10)?,
        state,
        why: why.into(),
        calls: r.get(12)?,
        children: 0,
        ended: 0,
        file: r.get(13)?,
        doing: r
            .get::<_, Option<String>>(14)?
            .filter(|_| state == State::Running)
            .map_or_else(Vec::new, |text| serde_json::from_str(&text).unwrap_or_default()),
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct AgentsAsked {
    pub q: String,
    pub app: String,
    pub account: String,
    pub project: String,
    pub offset: usize,
    pub limit: Option<usize>,
    /// Those that began within a time.
    pub since: Option<i64>,
    pub until: Option<i64>,
    /// Only those that live: what every page keeps up to date.
    pub live: bool,
    /// All together, those that live among them, with the most `calls`, `started` agents or `links` of both kinds first.
    pub most: String,
}

/// So many of a list come at a time, unless the page asks for more to copy them all.
fn page(asked: Option<usize>, usual: usize) -> usize {
    asked.unwrap_or(usual).clamp(1, 2000)
}

/// The condition that a column has what is asked for. An account that has several homes is named by all of them, with `|`
/// between.
fn is(column: &str, asked: &str) -> (String, Sql) {
    if column == "a.account" && asked.contains('|') {
        let homes = json!(asked.split('|').collect::<Vec<_>>()).to_string();
        return (format!(" AND {column} IN (SELECT value FROM json_each(?))"), homes.into());
    }
    (format!(" AND {column} = ?"), asked.to_string().into())
}

/// Puts the homes that stand for one account together, by the name of the first.
pub fn joined(answer: &mut Value, accounts: &[Account]) {
    let Some(all) = answer["homes"].as_array_mut() else { return };
    let mut found: Vec<Value> = Vec::new();
    for mut home in std::mem::take(all) {
        let own = home["account"].clone();
        let stands = |one: &&Account| one.homes.iter().any(|of| home["app"] == of.app.key() && own == of.account.as_str());
        let row = accounts.iter().find(stands);
        let account: Value = row.map_or(own.clone(), |one| one.homes[0].account.as_str().into());
        if home["called"].is_null()
            && let Some(name) = row.and_then(|one| one.name.as_ref())
        {
            home["called"] = name.as_str().into();
        }
        match found.iter_mut().find(|one| one["app"] == home["app"] && one["account"] == account) {
            Some(one) => {
                one["agents"] = (one["agents"].as_i64().unwrap_or(0) + home["agents"].as_i64().unwrap_or(0)).into();
                one["homes"].as_array_mut().into_iter().for_each(|homes| homes.push(own.clone()));
                if one["called"].is_null() {
                    one["called"] = home["called"].take();
                }
            }
            None => {
                (home["account"], home["homes"]) = (account, json!([own]));
                found.push(home);
            }
        }
    }
    *all = found;
}

/// The agents that live, with those above them, and a page of those that have ended.
pub fn agents(index: &Index, living: &Living, asked: &AgentsAsked) -> Result<Value> {
    let page = page(asked.limit, 100);
    let parents = index.parents()?;
    let mut wanted: HashSet<&str> = living.agents.keys().map(String::as_str).collect();
    for id in living.agents.keys() {
        let mut at = id.as_str();
        while let Some(up) = parents.get(at) {
            if !wanted.insert(up) {
                break;
            }
            at = up;
        }
    }
    let cut = format!("{}, {}", beginning("a.prompt"), beginning("a.latest"));
    let ids = serde_json::to_string(&wanted).unwrap_or_default();
    let mut live: Vec<Shown> = index.read(|c| {
        let sql = format!("SELECT {COLUMNS}, {cut} FROM json_each(?1) j JOIN agent a ON a.id = j.value ORDER BY a.started DESC");
        let mut all = c.prepare_cached(&sql)?;
        all.query_map([ids], |r| shown(r, living))?.collect()
    })?;
    let mut filter = String::from("a.id NOT IN (SELECT value FROM json_each(?))");
    let alive: Vec<&String> = if asked.most.is_empty() { living.agents.keys().collect() } else { Vec::new() };
    let mut values: Vec<Sql> = vec![serde_json::to_string(&alive).unwrap_or_default().into()];
    for (column, value) in [("a.app", &asked.app), ("a.account", &asked.account), ("a.project", &asked.project)] {
        if !value.is_empty() {
            let (sql, value) = is(column, value);
            filter.push_str(&sql);
            values.push(value);
        }
    }
    for word in asked.q.split_whitespace() {
        filter.push_str(" AND (a.id || ' ' || coalesce(a.name,'') || ' ' || coalesce(a.role,'') || ' ' || coalesce(a.model,'') || ' ' || coalesce(a.prompt,'')) LIKE ? ESCAPE '\\'");
        values.push(like(word).into());
    }
    let (all, mut any) = (filter.clone(), values.clone());
    if asked.most.is_empty() {
        filter.push_str(" AND a.rowid <= ?");
        values.push(living.through.into());
    }
    for (sign, at) in [(">=", asked.since), ("<", asked.until)] {
        if let Some(at) = at {
            filter.push_str(&format!(" AND a.started {sign} ?"));
            values.push(at.into());
        }
    }
    let pending: HashSet<String> = index.read(|c| {
        c.prepare_cached("SELECT id FROM agent WHERE rowid > ?")?.query_map([living.through], |r| r.get(0))?.collect()
    })?;
    let mut below: HashMap<&str, (usize, usize)> = HashMap::new();
    for (child, parent) in parents.iter() {
        let count = below.entry(parent).or_default();
        count.0 += 1;
        count.1 += usize::from(!living.agents.contains_key(child) && !pending.contains(child));
    }
    let (calls, kin) = ("(SELECT count(*) FROM call c WHERE c.agent = a.id)", "coalesce(k.value, 0)");
    let (order, only) = match asked.most.as_str() {
        "calls" => (calls.to_string(), format!("{calls} > 0")),
        "started" => (kin.to_string(), format!("{kin} > 0")),
        "links" => (format!("{calls} + {kin}"), "1".to_string()),
        _ => ("a.updated".to_string(), "1".to_string()),
    };
    let mut times = Value::Null;
    let (total, mut ended) = index.read(|c| {
        if asked.live {
            return Ok((0, Vec::new()));
        }
        // All there are on the time they span; those that live stand among them.
        any[0] = "[]".to_string().into();
        times = begun(c, &all, &any)?;
        let started: HashMap<&str, usize> =
            if asked.most.is_empty() { HashMap::new() } else { below.iter().map(|(id, count)| (*id, count.0)).collect() };
        values.insert(0, serde_json::to_string(&started).unwrap_or_default().into());
        let kin = "WITH kin AS MATERIALIZED (SELECT key, value FROM json_each(?))";
        let from = format!("FROM agent a LEFT JOIN kin k ON k.key = a.id WHERE {filter} AND {only}");
        let total: i64 = c.query_row(&format!("{kin} SELECT count(*) {from}"), params_from_iter(&values), |r| r.get(0))?;
        let sql = format!(
            "{kin} SELECT {COLUMNS}, {cut} {from} ORDER BY {order} DESC, a.updated DESC LIMIT {page} OFFSET {}",
            asked.offset
        );
        let mut all = c.prepare(&sql)?;
        let ended = all.query_map(params_from_iter(&values), |r| shown(r, living))?.collect::<Result<Vec<_>>>()?;
        Ok((total, ended))
    })?;
    for agent in live.iter_mut().chain(&mut ended) {
        agent.parent = parents.get(&agent.id).cloned();
        (agent.children, agent.ended) = below.get(agent.id.as_str()).copied().unwrap_or_default();
    }
    let homes = index.read(|c| {
        let mut all = c.prepare("SELECT app, account, count(*) FROM agent GROUP BY app, account ORDER BY app, account")?;
        all.query_map([], |r| {
            let (app, account) = (r.get::<_, String>(0)?, r.get::<_, String>(1)?);
            let called = crate::index::name_of(c, &app, &account)?;
            Ok(json!({"app": app, "account": account, "called": called, "agents": r.get::<_, i64>(2)?}))
        })?
        .collect::<Result<Vec<_>>>()
    })?;
    let projects = index.read(|c| {
        let mut all =
            c.prepare("SELECT project, count(*) FROM agent WHERE project IS NOT NULL GROUP BY 1 ORDER BY 2 DESC LIMIT 60")?;
        all.query_map([], |r| Ok(json!({"key": r.get::<_, String>(0)?, "n": r.get::<_, i64>(1)?})))?.collect::<Result<Vec<_>>>()
    })?;
    Ok(json!({"live": live, "ended": ended, "total": total, "homes": homes, "projects": projects, "times": times}))
}

/// How the agents that fit fall on the time in which they began, in at most 120 steps.
fn begun(c: &rusqlite::Connection, filter: &str, values: &[Sql]) -> Result<Value> {
    let filter = format!("FROM agent a WHERE {filter} AND a.started IS NOT NULL");
    let span = |r: &rusqlite::Row| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<i64>>(1)?));
    let sql = format!("SELECT min(a.started), max(a.started) {filter}");
    let (Some(from), Some(to)) = c.query_row(&sql, params_from_iter(values), span)? else { return Ok(Value::Null) };
    let step = ((to - from) / 120).max(60_000) + 1;
    // The two numbers are our own, so they may stand in the question itself.
    let mut all = c.prepare(&format!("SELECT (a.started - {from}) / {step}, a.app, count(*) {filter} GROUP BY 1, 2"))?;
    let found = all
        .query_map(params_from_iter(values), |r| Ok(json!([r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?])))?;
    Ok(json!({"from": from, "step": step, "counts": found.collect::<Result<Vec<_>>>()?}))
}

/// One agent whole, with those it started and its last calls.
pub fn agent(index: &Index, living: &Living, id: &str) -> Result<Value> {
    let one = |id: &str| -> Result<Shown> {
        index.read(|c| {
            c.query_row(&format!("SELECT {COLUMNS}, a.prompt, a.latest FROM agent a WHERE a.id = ?1"), [id], |r| shown(r, living))
        })
    };
    let mut agent = one(id)?;
    let parents = index.parents()?;
    agent.parent = parents.get(id).cloned();
    let mut children: Vec<Shown> =
        parents.iter().filter(|(_, parent)| *parent == id).filter_map(|(child, _)| one(child).ok()).collect();
    children.sort_by_key(|child| -child.started.unwrap_or(0));
    (agent.children, agent.ended) = (children.len(), children.iter().filter(|child| child.state == State::Ended).count());
    for child in &mut children {
        for text in [&mut child.prompt, &mut child.latest] {
            *text = text.take().map(|text| text.chars().take(200).collect());
        }
    }
    let above = agent.parent.as_deref().and_then(|parent| one(parent).ok());
    Ok(json!({"agent": agent, "parent": above, "children": children}))
}

/// As much of a long text as a list and its tooltip show; the thing itself has all of it.
fn beginning(column: &str) -> String {
    format!("substr({column}, 1, 1200) || iif(length({column}) > 1200, '…', '')")
}

fn like(word: &str) -> String {
    format!("%{}%", word.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct CallsAsked {
    pub q: String,
    pub agent: String,
    pub app: String,
    pub account: String,
    pub model: String,
    pub tool: String,
    pub name: String,
    pub project: String,
    /// The outcomes that are left out, parted by commas: those of `OUTCOMES`.
    pub hide: String,
    pub since: Option<i64>,
    pub until: Option<i64>,
    /// Where the page before ended: time and number of its last call.
    pub at: Option<i64>,
    pub n: Option<i64>,
    pub limit: Option<usize>,
}

impl CallsAsked {
    /// The conditions of all filters but `but`, and their values.
    fn filter(&self, but: &str) -> (String, Vec<Sql>) {
        let (mut sql, mut values) = (String::from("TRUE"), Vec::<Sql>::new());
        for (name, column, value) in [
            ("agent", "c.agent", &self.agent),
            ("app", "c.app", &self.app),
            ("account", "a.account", &self.account),
            ("model", "coalesce(c.model, '')", &self.model),
            ("tool", "c.tool", &self.tool),
            ("name", "c.name", &self.name),
            ("project", "coalesce(a.project, '')", &self.project),
        ] {
            if !value.is_empty() && name != but {
                // What is not known can be asked for as well.
                let (condition, value) = is(column, if value == "?" { "" } else { value });
                sql.push_str(&condition);
                values.push(value);
            }
        }
        for (state, name) in OUTCOMES.iter().enumerate().filter(|_| but != "outcome") {
            if self.hide.split(',').any(|hidden| hidden == *name) {
                sql.push_str(" AND c.state <> ?");
                values.push((state as i64).into());
            }
        }
        for (sign, at) in [(">=", self.since), ("<", self.until)] {
            if let Some(at) = at.filter(|_| but != "time") {
                sql.push_str(&format!(" AND c.at {sign} ?"));
                values.push(at.into());
            }
        }
        let words: Vec<String> = self.q.split_whitespace().map(|word| format!("\"{}\"*", word.replace('"', "\"\""))).collect();
        if !words.is_empty() {
            sql.push_str(" AND c.n IN (SELECT rowid FROM words WHERE words MATCH ?)");
            values.push(words.join(" ").into());
        }
        (sql, values)
    }
}

/// What became of a call, by the number it has in the index.
const OUTCOMES: [&str; 6] = ["unanswered", "answered", "failed", "refused", "notrun", "untold"];
const FROM: &str = "FROM call c LEFT JOIN agent a ON a.id = c.agent";
const CALL: &str = "c.n, c.at, c.took, c.state, c.tool, c.name, c.agent, c.app, c.model, a.name, a.account, a.project, a.role, a.sub, c.line, a.file";

fn call(r: &rusqlite::Row) -> Result<Value> {
    let outcome = OUTCOMES[r.get::<_, i64>(3)? as usize];
    let agent = r.get::<_, Option<String>>(9)?.or(r.get(12)?);
    Ok(json!({
        "n": r.get::<_, i64>(0)?, "at": r.get::<_, i64>(1)?, "took": r.get::<_, Option<i64>>(2)?, "outcome": outcome,
        "tool": r.get::<_, String>(4)?, "name": r.get::<_, String>(5)?, "agent": r.get::<_, String>(6)?, "app": r.get::<_, String>(7)?,
        "model": r.get::<_, Option<String>>(8)?, "by": agent, "account": r.get::<_, Option<String>>(10)?,
        "project": r.get::<_, Option<String>>(11)?, "sub": r.get::<_, Option<bool>>(13)?,
        "line": r.get::<_, Option<i64>>(14)?, "file": r.get::<_, Option<String>>(15)?,
        "args": r.get::<_, String>(16)?, "answer": r.get::<_, Option<String>>(17)?,
    }))
}

/// A page of calls, the newest first. The first page also has how many there are, and how they fall on each filter.
pub fn calls(index: &Index, asked: &CallsAsked) -> Result<Value> {
    let size = page(asked.limit, 200);
    let (filter, mut values) = asked.filter("");
    let first = asked.at.is_none();
    let mut answer = json!({});
    if first {
        let total: i64 = index
            .read(|c| c.query_row(&format!("SELECT count(*) {FROM} WHERE {filter}"), params_from_iter(&values), |r| r.get(0)))?;
        answer["total"] = total.into();
        let mut facets = json!({});
        let outcome = OUTCOMES.iter().enumerate().map(|(state, name)| format!(" WHEN {state} THEN '{name}'"));
        let outcome = format!("CASE c.state{} END", outcome.collect::<String>());
        for (name, column) in [
            ("tool", "c.tool"),
            ("name", "c.name"),
            ("app", "c.app"),
            ("account", "a.account"),
            ("model", "c.model"),
            ("project", "a.project"),
            ("outcome", &outcome),
        ] {
            let (filter, values) = asked.filter(name);
            facets[name] = index.read(|c| {
                let sql = format!("SELECT {column}, count(*) {FROM} WHERE {filter} GROUP BY 1 ORDER BY 2 DESC LIMIT 60");
                let mut all = c.prepare_cached(&sql)?;
                let pairs = all
                    .query_map(params_from_iter(&values), |r| Ok(json!([r.get::<_, Option<String>>(0)?, r.get::<_, i64>(1)?])))?;
                Ok(Value::Array(pairs.collect::<Result<_>>()?))
            })?;
        }
        answer["facets"] = facets;
        answer["times"] = times(index, asked)?;
    }
    let mut page = filter;
    if let (Some(at), Some(n)) = (asked.at, asked.n) {
        page.push_str(" AND (c.at, c.n) < (?, ?)");
        values.extend([at.into(), n.into()]);
    }
    let rows: Vec<Value> = index.read(|c| {
        let cut = format!("{}, substr(c.answer, 1, 200)", beginning("c.args"));
        let sql = format!("SELECT {CALL}, {cut} {FROM} WHERE {page} ORDER BY c.at DESC, c.n DESC LIMIT {size}");
        c.prepare_cached(&sql)?.query_map(params_from_iter(&values), call)?.collect()
    })?;
    answer["more"] = (rows.len() == size).into();
    answer["calls"] = rows.into();
    Ok(answer)
}

/// How the calls that fit fall on the time they span, by tool, in at most 120 steps.
fn times(index: &Index, asked: &CallsAsked) -> Result<Value> {
    let (filter, mut values) = asked.filter("time");
    index.read(|c| {
        let sql = format!("SELECT min(c.at), max(c.at) {FROM} WHERE {filter}");
        let (from, to): (Option<i64>, Option<i64>) =
            c.query_row(&sql, params_from_iter(&values), |r| Ok((r.get(0)?, r.get(1)?)))?;
        let (Some(from), Some(to)) = (from, to) else { return Ok(json!(null)) };
        let step = ((to - from) / 120).max(60_000) + 1;
        let sql = format!("SELECT (c.at - ?) / ?, c.tool, count(*) {FROM} WHERE {filter} GROUP BY 1, 2");
        values.splice(0..0, [from.into(), step.into()]);
        let mut all = c.prepare_cached(&sql)?;
        let found = all.query_map(params_from_iter(&values), |r| {
            Ok(json!([r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?]))
        })?;
        Ok(json!({"from": from, "step": step, "counts": found.collect::<Result<Vec<_>>>()?}))
    })
}

pub fn one_call(index: &Index, n: i64) -> Result<Value> {
    index.read(|c| c.query_row(&format!("SELECT {CALL}, c.args, c.answer {FROM} WHERE c.n = ?1"), [n], call))
}

/// The number of the call that stands in a line of an agent's record.
pub fn call_at(index: &Index, agent: &str, line: i64) -> Result<Value> {
    index.read(|c| {
        c.query_row("SELECT n FROM call WHERE agent = ?1 AND line = ?2 ORDER BY n LIMIT 1", (agent, line), |r| {
            Ok(json!({"n": r.get::<_, i64>(0)?}))
        })
    })
}

/// Who holds each claimed item, when that agent last gave a sign, and which call last named the item.
pub fn claims(index: &Index, living: &Living, claimed: &[(String, Option<String>)]) -> Result<Value> {
    index.read(|c| {
        let mut agent = c.prepare_cached("SELECT updated, rowid, turn FROM agent WHERE id = ?1")?;
        let mut named = c.prepare_cached(
            "SELECT c.at, c.n FROM words w JOIN call c ON c.n = w.rowid WHERE words MATCH ?1 ORDER BY c.at DESC LIMIT 1",
        )?;
        let mut all = Vec::new();
        for (id, holder) in claimed {
            let (seen, row, turn): (Option<i64>, Option<i64>, Option<String>) = match holder {
                Some(holder) => agent.query_row([holder], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?,
                None => None,
            }
            .unwrap_or_default();
            let state = holder.as_ref().and_then(|id| living.agents.get(id)).map(|told| told.state(turn.as_deref()).0);
            let state = state.unwrap_or(if row.is_some_and(|row| row <= living.through) { State::Ended } else { State::Unknown });
            let call: Option<(i64, i64)> =
                named.query_row([format!("args : \"{id}\"")], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            all.push(json!({"id": id, "holder": holder, "state": state, "seen": seen,
                "named": call.map(|(at, _)| at), "call": call.map(|(_, n)| n)}));
        }
        Ok(Value::Array(all))
    })
}

/// The calls since a time, one by one: when, to which tool, and how they ended.
pub fn strip(index: &Index, since: i64) -> Result<Value> {
    index.read(|c| {
        let mut all = c.prepare_cached("SELECT at, tool, state FROM call WHERE at >= ?1 ORDER BY at")?;
        let marks = all.query_map([since], |r| Ok(json!([r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?])))?;
        Ok(Value::Array(marks.collect::<Result<_>>()?))
    })
}

/// Who asked which tool since a time: the calls of each app, account and model.
pub fn flow(index: &Index, since: i64) -> Result<Value> {
    index.read(|c| {
        let sql = format!("SELECT c.app, a.account, c.model, c.tool, count(*), sum(c.at >= ?2) {FROM} WHERE c.at >= ?1 GROUP BY 1, 2, 3, 4");
        let mut all = c.prepare_cached(&sql)?;
        let ways = all.query_map([since, crate::when::now() - 3_600_000], |r| {
            Ok(json!({"app": r.get::<_, String>(0)?, "account": r.get::<_, Option<String>>(1)?, "model": r.get::<_, Option<String>>(2)?,
                "tool": r.get::<_, String>(3)?, "count": r.get::<_, i64>(4)?, "fresh": r.get::<_, i64>(5)?}))
        })?;
        Ok(Value::Array(ways.collect::<Result<_>>()?))
    })
}

/// How many agents and calls there are, and how many agents were started by another one.
pub fn counts(index: &Index) -> Result<Value> {
    let started = index.parents()?;
    let parents: HashSet<&String> = started.values().collect();
    index.read(|c| {
        let one = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0));
        Ok(json!({
            "agents": one("SELECT count(*) FROM agent")?, "calls": one("SELECT count(*) FROM call")?,
            "callers": one("SELECT count(DISTINCT agent) FROM call")?, "started": started.len(), "starters": parents.len(),
        }))
    })
}

/// The agents whose name, prompt or id has all words.
pub fn find_agents(index: &Index, living: &Living, q: &str) -> Result<Vec<Shown>> {
    let words: Vec<String> = q.split_whitespace().map(like).collect();
    let each =
        "(a.id || ' ' || coalesce(a.name,'') || ' ' || coalesce(a.role,'') || ' ' || coalesce(a.prompt,'')) LIKE ? ESCAPE '\\'";
    let filter = vec![each; words.len().max(1)].join(" AND ");
    index.read(|c| {
        let cut = "substr(a.prompt, 1, 200), substr(a.latest, 1, 200)";
        let sql = format!("SELECT {COLUMNS}, {cut} FROM agent a WHERE {filter} ORDER BY a.updated DESC LIMIT 6");
        c.prepare(&sql)?.query_map(params_from_iter(&words), |r| shown(r, living))?.collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::{App, Home};

    #[test]
    fn homes_of_one_account_are_told_as_one() {
        let home = |app, account: &str| Home { app, path: account.into(), account: account.into() };
        let own = [home(App::Antigravity, "antigravity"), home(App::Antigravity, "antigravity-cli")];
        let mut told = json!({"homes": [
            {"app": "antigravity", "account": "antigravity", "called": null, "agents": 2},
            {"app": "antigravity", "account": "antigravity-cli", "called": "mate@harbour.example", "agents": 3},
            {"app": "codex", "account": "codex", "called": null, "agents": 1},
        ]});
        joined(&mut told, &[Account { homes: own.iter().collect(), name: None }]);
        assert_eq!(
            told["homes"],
            json!([
                {"app": "antigravity", "account": "antigravity", "called": "mate@harbour.example", "agents": 5, "homes": ["antigravity", "antigravity-cli"]},
                {"app": "codex", "account": "codex", "called": null, "agents": 1, "homes": ["codex"]},
            ])
        );
    }
}
