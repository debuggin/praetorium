//! Codex: a "rollout" file of JSON lines for each thread, subagents included.

use super::{asked, conversations, field, has, lines, may_launch, text_of, tool_of};
use crate::index::{Agent, Answer, Batch, Call, Mark, Turn};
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

/// The thread's id: the last 36 characters of the file's name.
pub fn id_of(path: &Path) -> Option<String> {
    let name = path.file_stem()?.to_str()?;
    super::uuid(name.as_bytes().get(name.len().checked_sub(36)?..)?)
}

pub fn read(path: &Path, from: &Mark, waiting: &[String]) -> std::io::Result<(Batch, i64)> {
    let Some(id) = id_of(path) else { return Ok((Batch::default(), from.at)) };
    let mut batch = Batch { agent: Agent { id, ..Default::default() }, ..Default::default() };
    let mut open: HashSet<String> = waiting.iter().cloned().collect();
    let mut told_of_itself = from.at > 0;
    let end = lines(path, from.at, |line| {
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
        } else if is("\"type\":\"task_started\"") || is("\"type\":\"turn_started\"") {
            batch.agent.turn = Some(Turn::Open);
        } else if is("\"type\":\"task_complete\"") || is("\"type\":\"turn_complete\"") || is("\"type\":\"turn_aborted\"") {
            batch.agent.turn = Some(Turn::Done);
        } else if is("\"type\":\"message\"") && is("\"role\":\"user\"") {
            if let Ok(value) = serde_json::from_slice::<Value>(line)
                && let Some(text) = asked(&text_of(&value["payload"]["content"]))
            {
                batch.agent.prompt.get_or_insert_with(|| text.clone());
                batch.agent.latest = Some(text);
            }
        } else if has(line, "\"type\":\"McpToolCall\"") || is("\"type\":\"mcp_tool_call_end\"") {
            if let Ok(value) = serde_json::from_slice(line) {
                ended(&value, at.unwrap_or_default(), &mut batch, &mut open);
            }
        } else if (is("\"type\":\"function_call\"") || is("\"type\":\"custom_tool_call\""))
            && (has(line, "mcp__") || may_launch(line))
        {
            if let Ok(value) = serde_json::from_slice(line) {
                began(&value, at.unwrap_or_default(), &mut batch, &mut open);
            }
        } else if (is("\"type\":\"function_call_output\"") || is("\"type\":\"custom_tool_call_output\""))
            && !open.is_empty()
            && let Ok(value) = serde_json::from_slice(line)
        {
            answered(&value, at, &mut batch, &open);
        }
    })?;
    Ok((batch, end))
}

fn about(line: &Value, agent: &mut Agent) {
    let about = &line["payload"];
    let text = |value: &Value| value.as_str().filter(|text| !text.is_empty()).map(str::to_string);
    agent.cwd = text(&about["cwd"]);
    agent.started = about["timestamp"].as_str().or(line["timestamp"].as_str()).and_then(when::parse);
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
fn ended(line: &Value, at: i64, batch: &mut Batch, open: &mut HashSet<String>) {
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
    let failed = error.is_some() || result["isError"] == true || item["status"] == "failed";
    let text = error.map_or_else(|| text_of(&result["content"]), str::to_string);
    let answer = Answer { at: Some(at), failed, text };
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
    batch.calls.push(Call { id: id.to_string(), model, tool, name, at: started, args, answer: Some(answer) });
}

/// A call that the model asked for. Its answer follows as a record of its own.
fn began(line: &Value, at: i64, batch: &mut Batch, open: &mut HashSet<String>) {
    let payload = &line["payload"];
    let Some(id) = payload["call_id"].as_str() else { return };
    let args = payload["arguments"].as_str().or(payload["input"].as_str()).unwrap_or_default();
    let name = payload["name"].as_str().unwrap_or_default();
    let space = payload["namespace"].as_str().unwrap_or_default();
    let full = if space.is_empty() { name.to_string() } else { format!("{space}__{name}") };
    if let Some((tool, call)) = super::ours(&full) {
        let (id, name, args) = (id.to_string(), call.to_string(), args.to_string());
        batch.calls.push(Call { id, model: model(batch), tool, name, at, args, answer: None });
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
    let failed = output["success"] == false;
    if let Some(call) = batch.calls.iter_mut().find(|call| call.id == id) {
        call.answer.get_or_insert(Answer { at, failed, text });
    } else {
        batch.told.push((id.to_string(), at.unwrap_or_default(), conversations(text.as_bytes())));
        batch.answers.push((id.to_string(), Answer { at, failed, text }));
    }
}
