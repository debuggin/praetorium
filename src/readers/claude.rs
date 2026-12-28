//! Claude Code: a file of JSON lines for each conversation, and one for each subagent in a folder beside it.

use super::{asked, conversations, doing, field, has, lines, may_launch, ours, text_of};
use crate::index::{Agent, Allowance, Answer, Batch, Call, Doing, Stand, Turn, Used};
use crate::when;
use memchr::memmem;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The files of conversations in a home: `projects/<folder>/<session>.jsonl` and `.../<session>/subagents/**/agent-<id>.jsonl`.
pub fn files(home: &Path) -> Vec<PathBuf> {
    fn walk(folder: &Path, in_subagents: bool, depth: usize, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, name) = (entry.path(), entry.file_name().to_string_lossy().to_string());
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if depth < 7 && name != "tool-results" {
                    walk(&path, in_subagents || name == "subagents", depth + 1, found);
                }
            } else if name.ends_with(".jsonl") && if in_subagents { name.starts_with("agent-") } else { depth == 1 } {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    walk(&home.join("projects"), false, 0, &mut found);
    found
}

/// The conversation a changed file belongs to.
pub fn file_of(home: &Path, changed: &Path) -> Option<PathBuf> {
    let parts: Vec<_> = changed.strip_prefix(home.join("projects")).ok()?.iter().map(|part| part.to_string_lossy()).collect();
    let name = parts.last().filter(|name| name.ends_with(".jsonl"))?;
    let is_one = if parts.iter().any(|part| part == "subagents") { name.starts_with("agent-") } else { parts.len() == 2 };
    is_one.then(|| changed.to_path_buf())
}

/// The id of the agent whose file this is: that of its session, for a subagent with its own behind it.
pub fn id_of(path: &Path) -> Option<(String, bool)> {
    let name = path.file_stem()?.to_str()?;
    let Some(own) = name.strip_prefix("agent-") else { return Some((name.to_string(), false)) };
    let folders: Vec<&str> = path.iter().filter_map(|part| part.to_str()).collect();
    let at = folders.iter().rposition(|part| *part == "subagents")?;
    Some((format!("{}/{own}", folders.get(at.checked_sub(1)?)?), true))
}

pub fn read(path: &Path, from: &Stand, waiting: &[String]) -> std::io::Result<(Batch, Stand)> {
    let Some((id, sub)) = id_of(path) else { return Ok((Batch::default(), from.clone())) };
    let mut batch = Batch { agent: Agent { id, sub, ..Default::default() }, ..Default::default() };
    if sub && from.at == 0 {
        about_sub(path, &mut batch.agent);
    }
    let mut open: HashSet<String> = waiting.iter().cloned().collect();
    let mut last: Vec<u8> = Vec::new();
    let mut answer: Vec<u8> = Vec::new();
    let mut steps = Steps { known: from.doing.clone(), ..Default::default() };
    let (at, line) = lines(path, from, |line, number| {
        // What is sent to the model is written a second time; those lines are long and say nothing new.
        if line.starts_with(b"{\"type\":\"api-request") {
            return;
        }
        let said = has(line, "\"type\":\"assistant\"") && has(line, "\"role\":\"assistant\"");
        let heard = !said && has(line, "\"type\":\"user\"") && has(line, "\"role\":\"user\"");
        if said || heard {
            if let Some(at) = field(line, "\"timestamp\":\"").and_then(when::parse) {
                batch.agent.started.get_or_insert(at);
                batch.agent.updated = batch.agent.updated.max(Some(at));
            }
            if batch.agent.cwd.is_none()
                && let Some(cwd) = field(line, "\"cwd\":\"")
            {
                batch.agent.cwd = Some(cwd.replace("\\\\", "\\"));
            }
            last.clear();
            last.extend_from_slice(line);
        }
        if said {
            answer.clear();
            answer.extend_from_slice(line);
            if has(line, "\"type\":\"tool_use\"") && (has(line, "\"mcp__") || starts_agent(line) || may_launch(line)) {
                calls(line, number, &mut batch, &mut open);
            }
            steps.said(line);
            if let Some(used) = used(line) {
                used.join(&mut batch.used);
            }
        } else if heard && has(line, "\"type\":\"tool_result\"") {
            steps.over(line);
            if !open.is_empty() && memmem::find_iter(line, b"\"tool_use_id\":\"").any(|at| waits(&open, &line[at + 15..])) {
                answers(line, &mut batch, &mut open);
            }
        } else if heard && !has(line, "\"isMeta\":true") && !has(line, "\"isCompactSummary\":true") {
            steps = Steps::default();
            if let Ok(value) = serde_json::from_slice::<Value>(line)
                && let Some(text) = asked(&text_of(&value["message"]["content"]))
            {
                batch.agent.prompt.get_or_insert_with(|| text.clone());
                batch.agent.latest = Some(text);
            }
        } else if line.starts_with(b"{\"type\":\"custom-title\"") || line.starts_with(b"{\"type\":\"agent-name\"") {
            title(line, &mut batch.agent, true);
        } else if line.starts_with(b"{\"type\":\"ai-title\"") {
            title(line, &mut batch.agent, false);
        }
        if !sub && has(line, "<task-notification>") {
            handed(line, &mut batch);
        }
    })?;
    if let Ok(value) = serde_json::from_slice::<Value>(&answer) {
        batch.agent.model = model(&value);
    }
    if let Ok(value) = serde_json::from_slice::<Value>(&last) {
        batch.agent.turn = Some(turn(&value));
    }
    Ok((batch, Stand { at, line, doing: steps.left() }))
}

/// The steps that are not over: those of the last message, but for those that have a result.
#[derive(Default)]
struct Steps {
    /// Those of an earlier reading.
    known: Vec<Doing>,
    message: String,
    lines: Vec<Vec<u8>>,
    over: HashSet<String>,
}

impl Steps {
    fn said(&mut self, line: &[u8]) {
        let message = field(line, "\"id\":\"msg_").unwrap_or_default();
        if message.is_empty() || message != self.message {
            self.lines.clear();
            self.known.retain(|step| step.message == message);
            self.message = message.to_string();
        }
        if has(line, "\"type\":\"tool_use\"") {
            self.lines.push(line.to_vec());
        }
    }

    fn over(&mut self, line: &[u8]) {
        if self.lines.is_empty() && self.known.is_empty() {
            return;
        }
        for at in memmem::find_iter(line, b"\"tool_use_id\":\"") {
            let id = line[at + 15..].split(|b| *b == b'"').next().and_then(|id| std::str::from_utf8(id).ok());
            self.over.extend(id.map(str::to_string));
        }
    }

    fn left(self) -> Vec<Doing> {
        let Self { mut known, message, lines, over } = self;
        for line in lines {
            let Ok(value) = serde_json::from_slice::<Value>(&line) else { continue };
            let at = value["timestamp"].as_str().and_then(when::parse).unwrap_or_default();
            for part in value["message"]["content"].as_array().into_iter().flatten().filter(|part| part["type"] == "tool_use") {
                let (Some(id), Some(name)) = (part["id"].as_str(), part["name"].as_str()) else { continue };
                known.push(doing(id, &message, name, &part["input"], at));
            }
        }
        known.retain(|step| !over.contains(&step.id));
        known
    }
}

/// What the file beside a subagent's own says of it.
fn about_sub(path: &Path, agent: &mut Agent) {
    let beside = path.with_extension("meta.json");
    let Some(about) = std::fs::read(beside).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok()) else { return };
    let text = |name: &str| about[name].as_str().filter(|text| !text.is_empty()).map(str::to_string);
    agent.name = text("name").or(text("description"));
    agent.role = text("agentType");
    agent.parent = text("toolUseId");
}

/// The tokens of an answer. Only that part of the line is parsed; nothing that was said stands after it.
fn used(line: &[u8]) -> Option<Used> {
    #[derive(Default, serde::Deserialize)]
    #[serde(default)]
    struct Told {
        input_tokens: i64,
        cache_read_input_tokens: Option<i64>,
        cache_creation_input_tokens: Option<i64>,
        output_tokens: i64,
    }
    let name = b"\"usage\":";
    let at = memmem::rfind(line, name)? + name.len();
    let told: Told = serde_json::Deserializer::from_slice(&line[at..]).into_iter().next()?.ok()?;
    Some(Used {
        id: format!("msg_{}", field(line, "\"id\":\"msg_")?),
        model: field(line, "\"model\":\"").map(str::to_string),
        at: field(line, "\"timestamp\":\"").and_then(when::parse)?,
        fresh: told.input_tokens,
        cached: told.cache_read_input_tokens.unwrap_or(0),
        written: told.cache_creation_input_tokens.unwrap_or(0),
        output: told.output_tokens,
    })
}

/// The file in which a status line that the user has set up leaves what Claude Code hands it: only there does it tell how
/// much of an account's limits is used. The readme has the line for the settings.
pub const LIMITS: &str = "officina-limits.json";

pub fn allowances(home: &Path) -> Vec<Allowance> {
    let file = home.join(LIMITS);
    let Some(at) = std::fs::metadata(&file).ok().and_then(|about| about.modified().ok()).map(when::of) else { return Vec::new() };
    // One that is just being written is read the next time.
    let told: Value = std::fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
    let limits = told["rate_limits"].as_object().into_iter().flatten();
    let all = limits.filter_map(|(name, limit)| {
        let minutes = match name.as_str() {
            "five_hour" => 300,
            "seven_day" => 7 * 24 * 60,
            _ => 0,
        };
        let until = limit["resets_at"].as_f64().map(|seconds| (seconds * 1000.0) as i64);
        Some(Allowance { name: name.clone(), minutes, until, percent: limit["used_percentage"].as_f64()?, plan: None, at })
    });
    all.collect()
}

fn starts_agent(line: &[u8]) -> bool {
    has(line, "\"name\":\"Agent\"") || has(line, "\"name\":\"Task\"")
}

fn waits(open: &HashSet<String>, rest: &[u8]) -> bool {
    let id = rest.split(|b| *b == b'"').next().and_then(|id| std::str::from_utf8(id).ok());
    id.is_some_and(|id| open.contains(id))
}

fn model(line: &Value) -> Option<String> {
    line["message"]["model"].as_str().filter(|model| !model.starts_with('<')).map(str::to_string)
}

fn calls(line: &[u8], number: i64, batch: &mut Batch, open: &mut HashSet<String>) {
    let Ok(value) = serde_json::from_slice::<Value>(line) else { return };
    let at = value["timestamp"].as_str().and_then(when::parse).unwrap_or_default();
    for part in value["message"]["content"].as_array().into_iter().flatten().filter(|part| part["type"] == "tool_use") {
        let (Some(id), Some(name)) = (part["id"].as_str(), part["name"].as_str()) else { continue };
        if let Some((tool, call)) = ours(name) {
            let (id, name, args) = (id.to_string(), call.to_string(), part["input"].to_string());
            batch.calls.push(Call { id, model: model(&value), tool, name, at, args, answer: None, line: number });
        } else if matches!(name, "Agent" | "Task") {
            batch.spawns.push(id.to_string());
            continue;
        } else if part["input"]["command"].as_str().is_some_and(|command| may_launch(command.as_bytes())) {
            batch.launches.push((id.to_string(), at));
        } else {
            continue;
        }
        open.insert(id.to_string());
    }
}

fn answers(line: &[u8], batch: &mut Batch, open: &mut HashSet<String>) {
    let Ok(value) = serde_json::from_slice::<Value>(line) else { return };
    let at = value["timestamp"].as_str().and_then(when::parse);
    for part in value["message"]["content"].as_array().into_iter().flatten() {
        let Some(id) = part["tool_use_id"].as_str().filter(|id| open.contains(*id)) else { continue };
        open.remove(id);
        let text = text_of(&part["content"]);
        if let Some(call) = batch.calls.iter_mut().find(|call| call.id == id) {
            call.answer = Some(Answer { at, failed: part["is_error"] == true, text });
        } else {
            // A launch, or a call from before this reading: each goes only where its id is.
            batch.told.push((id.to_string(), at.unwrap_or_default(), conversations(text.as_bytes())));
            batch.answers.push((id.to_string(), Answer { at, failed: part["is_error"] == true, text }));
        }
    }
}

fn title(line: &[u8], agent: &mut Agent, by_name: bool) {
    let Ok(value) = serde_json::from_slice::<Value>(line) else { return };
    let text = ["customTitle", "agentName", "aiTitle"].iter().find_map(|name| value[*name].as_str());
    // A title that the program made up gives way to a name that somebody gave.
    if by_name || agent.name.is_none() {
        agent.name = text.map(str::to_string);
    }
}

/// A subagent handed in its answer; its parent's file says so.
fn handed(line: &[u8], batch: &mut Batch) {
    let at = field(line, "\"timestamp\":\"").and_then(when::parse);
    let text = String::from_utf8_lossy(line);
    for note in text.split("<task-notification>").skip(1) {
        let task = note.split("<task-id>").nth(1).and_then(|rest| rest.split("</task-id>").next());
        if let (Some(task), Some(at)) = (task.filter(|task| task.len() < 80), at) {
            batch.handed.push((format!("{}/{task}", batch.agent.id), at));
        }
    }
}

/// Whether the agent is in the middle of its work after this line, the last that it said or heard.
fn turn(line: &Value) -> Turn {
    let message = &line["message"];
    let last = message["content"].as_array().and_then(|parts| parts.last());
    if line["type"] == "assistant" {
        let ends = matches!(message["stop_reason"].as_str(), Some("end_turn" | "stop_sequence" | "max_tokens" | "refusal"));
        return if ends { Turn::Done } else { Turn::Open };
    }
    let text = last.and_then(|part| part["text"].as_str()).or(message["content"].as_str()).unwrap_or_default();
    let reported = line["toolUseResult"]["message"].as_str().is_some_and(|said| said.starts_with("Report delivered"));
    if text.starts_with("[Request interrupted") || reported { Turn::Done } else { Turn::Open }
}
