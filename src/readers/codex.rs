//! Codex: a "rollout" file of JSON lines for each thread, subagents included.

use super::{asked, conversations, doing, field, has, lines, may_launch, text_of, tool_of};
use crate::index::{Agent, Allowance, Answer, Batch, Call, Doing, End, Stand, Turn, Used};
use crate::when;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn files(home: &Path) -> Vec<PathBuf> {
    fn walk(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && depth < 4 => walk(&path, depth + 1, found),
                Ok(kind) if kind.is_file() && path.extension().is_some_and(|end| end == "jsonl") => found.push(path),
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    walk(&home.join("sessions"), 0, &mut found);
    walk(&home.join("archived_sessions"), 0, &mut found);
    found
}

/// The conversation a changed file belongs to.
pub fn file_of(home: &Path, changed: &Path) -> Option<PathBuf> {
    let is_one = ["sessions", "archived_sessions"].iter().any(|folder| changed.starts_with(home.join(folder)));
    (is_one && changed.extension().is_some_and(|end| end == "jsonl")).then(|| changed.to_path_buf())
}

/// The thread's id: the last 36 characters of the file's name.
pub fn id_of(path: &Path) -> Option<String> {
    let name = path.file_stem()?.to_str()?;
    super::uuid(name.as_bytes().get(name.len().checked_sub(36)?..)?)
}

pub fn read(path: &Path, from: &Stand, waiting: &[String]) -> std::io::Result<(Batch, Stand)> {
    let Some(id) = id_of(path) else { return Ok((Batch::default(), from.clone())) };
    let mut batch = Batch { agent: Agent { id, ..Default::default() }, ..Default::default() };
    let mut open: HashSet<String> = waiting.iter().cloned().collect();
    let mut told_of_itself = from.at > 0;
    let mut known = from.doing.clone();
    let mut steps: Vec<(String, Vec<u8>)> = Vec::new();
    let (end, count) = lines(path, from, |line, number| {
        let at = field(line, "\"timestamp\":\"").and_then(when::parse);
        batch.agent.updated = batch.agent.updated.max(at);
        let is = |kind: &str| has(&line[..line.len().min(300)], kind);
        if is("\"type\":\"session_meta\"") {
            // A forked thread repeats the record of the one it came from; the first is its own.
            if !told_of_itself && let Ok(value) = serde_json::from_slice(line) {
                told_of_itself = true;
                about(&value, &mut batch.agent);
            }
        } else if is("\"type\":\"turn_context\"") {
            if let Some(model) = field(line, "\"model\":\"") {
                batch.agent.model = Some(model.to_string());
            }
        } else if is("\"type\":\"token_usage_record\"") {
            if let Ok(value) = serde_json::from_slice::<Value>(line)
                && let Some(id) = value["payload"]["response_id"].as_str()
            {
                let payload = &value["payload"];
                let model = payload["model"].as_str().map(str::to_string).or_else(|| batch.agent.model.clone());
                used(id.to_string(), model, at, &payload["usage"]).join(&mut batch.used);
            }
        } else if is("\"type\":\"token_count\"") {
            if let Ok(value) = serde_json::from_slice::<Value>(line) {
                let told = &value["payload"]["info"];
                if let Some(until_then) = told["total_token_usage"]["total_tokens"].as_i64() {
                    let id = format!("{}#{until_then}", batch.agent.id);
                    used(id, batch.agent.model.clone(), at, &told["last_token_usage"]).join(&mut batch.used);
                }
                allowances(&value["payload"]["rate_limits"], at.unwrap_or_default(), &mut batch.allowances);
            }
        } else if is("\"type\":\"task_started\"") || is("\"type\":\"turn_started\"") {
            batch.agent.turn = Some(Turn::Open);
            batch.agent.last_line = None;
            batch.agent.turned = None;
            (known, steps) = Default::default();
        } else if is("\"type\":\"task_complete\"") || is("\"type\":\"turn_complete\"") || is("\"type\":\"turn_aborted\"") {
            batch.agent.turn = Some(Turn::Done);
            batch.agent.turned = at;
            batch.agent.last_line = serde_json::from_slice::<Value>(line)
                .ok()
                .and_then(|value| value["payload"]["last_agent_message"].as_str().and_then(super::last_line));
            (known, steps) = Default::default();
        } else if is("\"type\":\"message\"") && is("\"role\":\"user\"") {
            if let Ok(value) = serde_json::from_slice::<Value>(line)
                && let Some(text) = asked(&text_of(&value["payload"]["content"]))
            {
                batch.agent.prompt.get_or_insert_with(|| text.clone());
                batch.agent.latest = Some(text);
            }
        } else if has(line, "\"type\":\"McpToolCall\"") || is("\"type\":\"mcp_tool_call_end\"") {
            if let Ok(value) = serde_json::from_slice(line) {
                ended(&value, number, at.unwrap_or_default(), &mut batch, &mut open);
            }
        } else if is("\"type\":\"function_call\"") || is("\"type\":\"custom_tool_call\"") {
            if let Some(id) = field(line, "\"call_id\":\"") {
                steps.push((id.to_string(), line.to_vec()));
            }
            if (has(line, "mcp__") || may_launch(line))
                && let Ok(value) = serde_json::from_slice(line)
            {
                began(&value, number, at.unwrap_or_default(), &mut batch, &mut open);
            }
        } else if is("\"type\":\"function_call_output\"") || is("\"type\":\"custom_tool_call_output\"") {
            if let Some(id) = field(line, "\"call_id\":\"") {
                steps.retain(|(step, _)| step != id);
                known.retain(|step| step.id != id);
            }
            if !open.is_empty()
                && let Ok(value) = serde_json::from_slice(line)
            {
                answered(&value, at, &mut batch, &open);
            }
        }
    })?;
    known.extend(steps.iter().filter_map(|(id, line)| step(id, line)));
    Ok((batch, Stand { at: end, line: count, doing: known }))
}

/// What Codex counts as input has what came from the cache in it, and its output what the model thought.
fn used(id: String, model: Option<String>, at: Option<i64>, told: &Value) -> Used {
    let number = |name: &str| told[name].as_i64().unwrap_or(0);
    let (cached, written) = (number("cached_input_tokens"), number("cache_write_input_tokens"));
    let fresh = (number("input_tokens") - cached - written).max(0);
    Used { id, model, label: None, at: at.unwrap_or_default(), fresh, cached, written, output: number("output_tokens") }
}

/// The limits that came with an answer. The last that a reading finds stand for all before them.
fn allowances(told: &Value, at: i64, all: &mut Vec<Allowance>) {
    for part in ["primary", "secondary"] {
        let limit = &told[part];
        let (Some(percent), Some(minutes)) = (limit["used_percent"].as_f64(), limit["window_minutes"].as_i64()) else { continue };
        let name = told["limit_name"].as_str().or(told["limit_id"].as_str()).unwrap_or("codex").to_string();
        all.retain(|one| (&one.name, one.minutes) != (&name, minutes));
        let until = limit["resets_at"].as_i64().map(|seconds| seconds * 1000);
        all.push(Allowance {
            name,
            minutes,
            until,
            percent,
            plan: told["plan_type"].as_str().map(str::to_string),
            at,
            about: None,
        });
    }
}

fn step(id: &str, line: &[u8]) -> Option<Doing> {
    let value: Value = serde_json::from_slice(line).ok()?;
    let payload = &value["payload"];
    let said = payload["arguments"].as_str().or(payload["input"].as_str()).unwrap_or_default();
    let input = serde_json::from_str(said).unwrap_or_else(|_| Value::String(said.into()));
    let at = value["timestamp"].as_str().and_then(when::parse)?;
    Some(doing(id, "", &full_name(payload), &input, at))
}

fn full_name(payload: &Value) -> String {
    let name = payload["name"].as_str().unwrap_or_default();
    let space = payload["namespace"].as_str().unwrap_or_default();
    if space.is_empty() { name.to_string() } else { format!("{space}__{name}") }
}

fn about(line: &Value, agent: &mut Agent) {
    let about = &line["payload"];
    let text = |value: &Value| value.as_str().filter(|text| !text.is_empty()).map(str::to_string);
    agent.cwd = text(&about["cwd"]);
    agent.started = about["timestamp"].as_str().or(line["timestamp"].as_str()).and_then(when::parse);
    agent.scripted = matches!(about["source"].as_str(), Some("exec" | "script" | "automation"));
    let source = &about["source"]["subagent"];
    if !source.is_null() {
        let spawn = &source["thread_spawn"];
        agent.sub = true;
        agent.parent = text(&spawn["parent_thread_id"]).or(text(&about["parent_thread_id"]));
        agent.name = text(&spawn["agent_nickname"]).or(text(&spawn["agent_path"]));
        agent.role = text(&spawn["agent_role"]).or(text(source));
    }
}

fn model(batch: &Batch) -> Option<String> {
    batch.agent.model.clone()
}

/// A call that is over, with its answer: in one record since version 0.150 or so, before that in an event of its own.
fn ended(line: &Value, number: i64, at: i64, batch: &mut Batch, open: &mut HashSet<String>) {
    let payload = &line["payload"];
    if payload["thread_id"].as_str().is_some_and(|thread| thread != batch.agent.id) {
        return;
    }
    let (item, asked) = match &payload["item"] {
        Value::Null => (payload, &payload["invocation"]),
        item => (item, item),
    };
    let Some(tool) = asked["server"].as_str().and_then(tool_of) else { return };
    let Some(id) = item["id"].as_str().or(item["call_id"].as_str()) else { return };
    let took =
        item["duration"]["secs"].as_i64().unwrap_or(0) * 1000 + item["duration"]["nanos"].as_i64().unwrap_or(0) / 1_000_000;
    let result = if item["result"]["Ok"].is_null() { &item["result"] } else { &item["result"]["Ok"] };
    let error = [&item["error"]["message"], &item["error"], &item["result"]["Err"]].into_iter().find_map(|text| text.as_str());
    let end = if error.is_some() {
        // A call that Codex didn't make took no time at all.
        let made = item["duration"].is_null() || item["duration"]["secs"] != 0 || item["duration"]["nanos"] != 0;
        if made { End::Failed } else { End::NotRun }
    } else if result["isError"] == true {
        End::Refused
    } else if item["status"] == "failed" {
        End::Untold
    } else {
        End::Answered
    };
    let text = error.map_or_else(|| text_of(&result["content"]), str::to_string);
    let answer = Answer { at: Some(at), end, text };
    let started = payload["started_at_ms"].as_i64().unwrap_or(at - took);
    if open.remove(id) {
        match batch.calls.iter_mut().find(|call| call.id == id) {
            Some(call) => call.answer = Some(answer),
            None => batch.answers.push((id.to_string(), answer)),
        }
        return;
    }
    let (model, name) = (model(batch), asked["tool"].as_str().unwrap_or_default().to_string());
    let args = asked["arguments"].to_string();
    batch.calls.push(Call { id: id.to_string(), model, tool, name, at: started, args, answer: Some(answer), line: number });
}

/// A call that the model asked for. Its answer follows as a record of its own.
fn began(line: &Value, number: i64, at: i64, batch: &mut Batch, open: &mut HashSet<String>) {
    let payload = &line["payload"];
    let Some(id) = payload["call_id"].as_str() else { return };
    let args = payload["arguments"].as_str().or(payload["input"].as_str()).unwrap_or_default();
    if let Some((tool, call)) = super::ours(&full_name(payload)) {
        let (id, name, args) = (id.to_string(), call.to_string(), args.to_string());
        batch.calls.push(Call { id, model: model(batch), tool, name, at, args, answer: None, line: number });
    } else if may_launch(args.as_bytes()) {
        batch.launches.push((id.to_string(), at));
    } else {
        return;
    }
    open.insert(id.to_string());
}

fn answered(line: &Value, at: Option<i64>, batch: &mut Batch, open: &HashSet<String>) {
    let payload = &line["payload"];
    let Some(id) = payload["call_id"].as_str().filter(|id| open.contains(*id)) else { return };
    let output = &payload["output"];
    let text = text_of(if output["content"].is_null() { output } else { &output["content"] });
    let end = if output["success"] == false { End::Untold } else { End::Answered };
    if let Some(call) = batch.calls.iter_mut().find(|call| call.id == id) {
        call.answer.get_or_insert(Answer { at, end, text });
    } else {
        batch.told.push((id.to_string(), at.unwrap_or_default(), conversations(text.as_bytes())));
        batch.answers.push((id.to_string(), Answer { at, end, text }));
    }
}
