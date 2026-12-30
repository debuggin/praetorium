//! The readers of the apps' files. They only read, and give what they found as a `Batch`.

pub mod antigravity;
pub mod claude;
pub mod codex;

use crate::index::{Batch, Doing, Stand};
use memchr::memmem;
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::Path;

/// The three tools whose calls are kept.
pub const TOOLS: [&str; 3] = ["pensum", "tabula", "forma"];
/// So much of a prompt is kept.
const PROMPT: usize = 20_000;

/// The tool that a server's name stands for, whatever stands around it, as in `plugin_x_pensum`.
pub fn tool_of(server: &str) -> Option<&'static str> {
    TOOLS.into_iter().find(|tool| server.split(|c: char| !c.is_ascii_alphanumeric()).any(|part| part == *tool))
}

/// Tool and call of a name such as `mcp__pensum__read`.
pub fn ours(name: &str) -> Option<(&'static str, &str)> {
    let (server, call) = name.strip_prefix("mcp__")?.rsplit_once("__")?;
    Some((tool_of(server)?, call))
}

pub fn has(text: &[u8], part: &str) -> bool {
    memmem::find(text, part.as_bytes()).is_some()
}

/// The text of a plain string field, wherever in the line it first stands, without parsing the line.
pub fn field<'a>(line: &'a [u8], name: &str) -> Option<&'a str> {
    let from = memmem::find(line, name.as_bytes())? + name.len();
    let rest = &line[from..];
    std::str::from_utf8(&rest[..memchr::memchr(b'"', rest)?]).ok()
}

/// Hands each whole line after `from` on to `each` with its number, and says where the last whole line ends and which
/// it is. What a program is just writing has no line end yet and is left for the next reading.
pub fn lines(path: &Path, from: &Stand, mut each: impl FnMut(&[u8], i64)) -> std::io::Result<(i64, i64)> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(from.at as u64))?;
    let mut reader = BufReader::with_capacity(1 << 20, file);
    let (mut line, mut at, mut number) = (Vec::new(), from.at, from.line);
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line)?;
        if line.last() != Some(&b'\n') {
            return Ok((at, number));
        }
        at += read as i64;
        number += 1;
        each(&line[..line.len() - 1], number);
    }
}

/// A conversation counts from its first message. Until then leave its header to be read with that message.
/// After it, even a reading with only titles or notifications belongs to the same conversation.
fn transcript(mut batch: Batch, from: &Stand, at: i64, line: i64, doing: Vec<Doing>) -> (Batch, Stand) {
    let updated = from.updated.max(batch.agent.updated);
    batch.agent.updated = updated;
    let stand = if updated.is_some() { Stand { at, line, doing, updated } } else { Stand::default() };
    (batch, stand)
}

/// A step that has begun, told in the words of its command, path or question.
pub fn doing(id: &str, message: &str, name: &str, input: &Value, at: i64) -> Doing {
    const LONGEST: usize = 600;
    let said = |names: &[&str]| {
        names.iter().find_map(|name| match &input[*name] {
            Value::String(text) if !text.is_empty() => Some(text.clone()),
            // A command as a list of words: the shell and its switches come first, the command itself last.
            Value::Array(words) => words.last().and_then(Value::as_str).map(str::to_string),
            _ => None,
        })
    };
    let text =
        said(&["command", "cmd", "CommandLine", "file_path", "path", "AbsolutePath", "TargetFile", "notebook_path", "pattern"])
            .or_else(|| said(&["query", "Query", "questions", "url", "Url", "id", "title", "prompt", "message"]))
            .or_else(|| input.as_str().map(str::to_string))
            .unwrap_or_else(
                || if input.as_object().is_some_and(|all| all.is_empty()) { String::new() } else { input.to_string() },
            );
    let tool = match name.strip_prefix("mcp__").and_then(|rest| rest.rsplit_once("__")) {
        Some((server, call)) => format!("{} {call}", tool_of(server).unwrap_or(server)),
        None => name.to_string(),
    };
    let cut = |text: String| text.trim().chars().take(LONGEST).collect::<String>();
    let questions = match name {
        "AskUserQuestion" | "request_user_input" | "functions__request_user_input" => input["questions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one["question"].as_str())
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    };
    Doing {
        id: id.into(),
        message: message.into(),
        tool,
        text: cut(text),
        note: said(&["description", "justification", "toolSummary"]).map(cut),
        questions,
        at,
    }
}

pub fn last_line(text: &str) -> Option<String> {
    text.lines().rev().map(str::trim).find(|line| !line.is_empty()).map(|line| line.chars().take(PROMPT).collect())
}

/// The text of a content that is a string or a list of parts.
pub fn text_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => {
            let texts = parts.iter().filter_map(|part| part["text"].as_str().or(part.as_str()));
            texts.collect::<Vec<_>>().join("\n")
        }
        _ => String::new(),
    }
}

/// What a person or an agent asked for, without what the program put around it; None when nothing is left.
pub fn asked(text: &str) -> Option<String> {
    let mut left = text.to_string();
    while let Some(from) = left.find("<system-reminder") {
        let end = "</system-reminder>";
        let to = left[from..].find(end).map_or(left.len(), |to| from + to + end.len());
        left.replace_range(from..to, "");
    }
    if let Some(from) = left.find("<command-name>") {
        let part = |name: &str| {
            let (open, close) = (format!("<{name}>"), format!("</{name}>"));
            let from = left.find(&open)? + open.len();
            Some(left[from..].split(&close).next()?.trim().to_string())
        };
        let said = [part("command-name"), part("command-args")].into_iter().flatten().collect::<Vec<_>>().join(" ");
        return (from < 400).then(|| said.trim().to_string()).filter(|said| !said.is_empty());
    }
    let left = left.trim();
    let from_program = ["<", "# AGENTS.md", "Caveat: The messages below", "[Request interrupted"];
    if left.is_empty() || from_program.iter().any(|start| left.starts_with(start)) {
        return None;
    }
    Some(left.chars().take(PROMPT).collect())
}

/// Whether a tool marked its answer as a refusal, beside the text that the agent reads.
pub fn marked(meta: &Value) -> bool {
    meta["outcome"] == "refused"
}

/// Whether a command may start an agent of one of the apps.
pub fn may_launch(command: &[u8]) -> bool {
    ["claude", "codex", "agy", "antigravity"].iter().any(|name| has(command, name))
}

/// The ids of conversations that a text names as such, as the apps print them when they start.
pub fn conversations(text: &[u8]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for name in [
        "session id",
        "session_id",
        "sessionId",
        "thread_id",
        "thread id",
        "conversation_id",
        "conversation id",
        "conversationId",
    ] {
        for at in memmem::find_iter(text, name.as_bytes()) {
            let rest = &text[at + name.len()..];
            let gap = rest.iter().take(8).take_while(|b| !b.is_ascii_hexdigit()).count();
            if let Some(id) = rest.get(gap..gap + 36).and_then(uuid)
                && !found.contains(&id)
            {
                found.push(id);
            }
        }
    }
    found
}

pub fn uuid(text: &[u8]) -> Option<String> {
    let right = text.len() == 36
        && text.iter().enumerate().all(|(at, b)| if matches!(at, 8 | 13 | 18 | 23) { *b == b'-' } else { b.is_ascii_hexdigit() });
    right.then(|| String::from_utf8_lossy(text).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_is_known_by_its_own_word_only() {
        assert_eq!(ours("mcp__pensum__read"), Some(("pensum", "read")));
        assert_eq!(ours("mcp__plugin_x_forma__ast_grep"), Some(("forma", "ast_grep")));
        assert_eq!(ours("mcp__performance__run"), None);
        assert_eq!(ours("Read"), None);
    }

    #[test]
    fn what_a_program_adds_is_no_prompt() {
        assert_eq!(asked("<system-reminder>\nx\n</system-reminder>\nPaint the boat").as_deref(), Some("Paint the boat"));
        assert_eq!(asked("<task-notification>done</task-notification>"), None);
        assert_eq!(
            asked("<command-name>/model</command-name><command-args>small</command-args>").as_deref(),
            Some("/model small")
        );
    }

    #[test]
    fn printed_ids_are_found() {
        let id = "0a1b2c3d-0000-4000-8000-000000000001";
        for text in [format!("session id: {id}\n"), format!("{{\\\"thread_id\\\":\\\"{id}\\\"}}")] {
            assert_eq!(conversations(text.as_bytes()), [id]);
        }
        assert!(conversations(format!("file {id}").as_bytes()).is_empty());
    }
}
