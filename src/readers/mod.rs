//! The readers of the apps' files. They only read, and give what they found as a `Batch`.

pub mod antigravity;
pub mod claude;
pub mod codex;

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

/// Hands each whole line from `from` on to `each`, and says where the last whole line ends. What a program is just
/// writing has no line end yet and is left for the next reading.
pub fn lines(path: &Path, from: i64, mut each: impl FnMut(&[u8])) -> std::io::Result<i64> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(from as u64))?;
    let mut reader = BufReader::with_capacity(1 << 20, file);
    let (mut line, mut at) = (Vec::new(), from);
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line)?;
        if line.last() != Some(&b'\n') {
            return Ok(at);
        }
        at += read as i64;
        each(&line[..line.len() - 1]);
    }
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
