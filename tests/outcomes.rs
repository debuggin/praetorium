//! How a call ended, by what each app writes down: failed, refused, not run, or no word of which.

mod harbour;

use harbour::*;
use praetorium::ask::{self, CallsAsked};
use praetorium::homes;
use praetorium::index::Index;
use praetorium::scan::{self, Progress, Which};
use praetorium::settings::Settings;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const TALK: &str = "0a1b2c3d-0000-4000-8000-0000000000a1";
const LATER: &str = "0a1b2c3d-0000-4000-8000-0000000000a2";
const THREAD: &str = "0a1b2c3d-0000-7000-8000-0000000000a3";
const NO_PIER: &str = "There is no pier 'x'. find finds one by its name";

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn folder(name: &str) -> Folder {
    let folder = Folder(Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("outcomes-{name}-{}", std::process::id())));
    std::fs::create_dir_all(folder.0.join("data")).unwrap();
    for app in [".claude/projects/harbour", ".codex/sessions/2026/01/02", ".gemini/antigravity-cli/conversations"] {
        std::fs::create_dir_all(folder.0.join("home").join(app)).unwrap();
    }
    folder
}

/// Reads the homes and gives how each call ended, by the name of the tool it was made to.
fn ends(folder: &Folder) -> Vec<(String, String)> {
    let index = Index::open(&folder.0.join("data")).unwrap();
    let homes = homes::find(&folder.0.join("home"), &[], &Settings::default());
    let found = scan::pass(&index, &homes, &folder.0.join("copies"), &Progress::default(), Which::All).unwrap();
    assert!(found.wrong.is_empty(), "{:?}", found.wrong);
    let calls = ask::calls(&index, &CallsAsked::default()).unwrap();
    let text = |call: &Value, name: &str| call[name].as_str().unwrap().to_string();
    let mut ends: Vec<_> =
        calls["calls"].as_array().unwrap().iter().map(|call| (text(call, "name"), text(call, "outcome"))).collect();
    ends.sort();
    // The filter counts the same and leaves out the same.
    for name in ["failed", "refused", "notrun", "untold", "answered", "unanswered"] {
        let n = ends.iter().filter(|(_, end)| end == name).count();
        let told = calls["facets"]["outcome"].as_array().unwrap().iter().find(|pair| pair[0] == name);
        assert_eq!(told.map_or(0, |pair| pair[1].as_u64().unwrap()), n as u64, "{name}");
        let rest = ask::calls(&index, &CallsAsked { hide: name.into(), ..Default::default() }).unwrap();
        assert_eq!(rest["total"], ends.len() - n, "without {name}");
    }
    ends
}

fn are(ends: Vec<(String, String)>, wanted: &[(&str, &str)]) {
    let ends: Vec<(&str, &str)> = ends.iter().map(|(name, end)| (name.as_str(), end.as_str())).collect();
    assert_eq!(ends, wanted);
}

/// Calls of Claude Code, one a minute: the tool, the name of the call, the text, and what else stands in the line.
fn talk(folder: &Folder, id: &str, from: i64, calls: &[(&str, &str, &str, Value)]) {
    let mut lines = Vec::new();
    for (n, (tool, name, text, more)) in calls.iter().enumerate() {
        let (at, call) = (iso(from + n as i64 * 60_000), format!("toolu_{}_{n}", &id[34..]));
        let asks = json!({"type": "tool_use", "id": call, "name": format!("mcp__{tool}__{name}"), "input": {}});
        lines.push(json!({"type": "assistant", "timestamp": at, "message": {"role": "assistant", "id": format!("msg_{call}"), "model": "claude-haiku-5-5", "content": [asks]}}));
        let is_error = more["is_error"] != false;
        let part = json!({"type": "tool_result", "content": text, "is_error": is_error, "tool_use_id": call});
        let mut line = json!({"type": "user", "timestamp": at, "message": {"role": "user", "content": [part]}});
        for (name, value) in more.as_object().unwrap().iter().filter(|(name, _)| *name != "is_error") {
            line[name] = value.clone();
        }
        lines.push(line);
    }
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(folder.0.join(format!("home/.claude/projects/harbour/{id}.jsonl")), text).unwrap();
}

fn mark() -> Value {
    json!({"mcpMeta": {"_meta": {"outcome": "refused"}}, "permissionDecision": {"decision": "accept", "source": "config"}})
}

#[test]
fn claude_code() {
    let folder = folder("claude");
    let now = praetorium::when::now();
    let skipped = "<tool_use_error>This call has not run, because a message for you came first.</tool_use_error>";
    talk(
        &folder,
        TALK,
        now - 3_600_000,
        &[
            ("pensum", "add", "p-22222 is added", json!({"is_error": false})),
            // Before the tool marked anything nobody can tell what this was.
            ("pensum", "before", NO_PIER, json!({})),
            ("pensum", "read", NO_PIER, mark()),
            ("pensum", "next", "fetch failed", json!({})),
            ("pensum", "claim", skipped, json!({})),
            ("pensum", "close", "The user doesn't want to proceed", json!({"toolDenialKind": "user-rejected"})),
            // Another tool that has not marked anything yet.
            ("tabula", "recall", "questions is missing", json!({})),
        ],
    );
    let wanted = [
        ("add", "answered"),
        ("before", "untold"),
        ("claim", "notrun"),
        ("close", "notrun"),
        ("next", "failed"),
        ("read", "refused"),
        ("recall", "untold"),
    ];
    are(ends(&folder), &wanted);

    // An older record that is read later: its mark holds for all that came after it, and only there.
    talk(&folder, LATER, now - 3_600_000 - 90_000, &[("tabula", "list", NO_PIER, mark())]);
    let mut later = wanted.to_vec();
    later[6].1 = "failed";
    later.insert(4, ("list", "refused"));
    are(ends(&folder), &later);
}

#[test]
fn codex() {
    let folder = folder("codex");
    let now = praetorium::when::now();
    let text = |text: &str| json!([{"type": "text", "text": text}]);
    let calls = [
        ("add", json!({"result": {"content": text("p-22222 is added"), "isError": false}, "status": "completed"})),
        // With the mark of today and without it, as an older tool answers.
        (
            "read",
            json!({"result": {"content": text(NO_PIER), "isError": true, "_meta": {"outcome": "refused"}}, "status": "failed"}),
        ),
        ("find", json!({"result": {"content": text(NO_PIER), "isError": true}, "status": "failed"})),
        (
            "next",
            json!({"error": {"message": "tool call failed for `pensum/next`\n\nCaused by:\n    Mcp error: -32603: disk I/O error"}, "status": "failed"}),
        ),
        (
            "claim",
            json!({"error": {"message": "MCP tool call requires approval, but approval policy is never"}, "status": "failed", "duration": {"secs": 0, "nanos": 0}}),
        ),
    ];
    let mut lines = vec![
        json!({"timestamp": iso(now), "type": "session_meta", "payload": {"id": THREAD, "timestamp": iso(now), "cwd": "/harbour"}}),
    ];
    for (n, (name, more)) in calls.into_iter().enumerate() {
        let mut item = json!({"type": "McpToolCall", "id": format!("exec-{n}"), "server": "pensum", "tool": name, "arguments": {}, "duration": {"secs": 0, "nanos": 1_202_500}});
        for (name, value) in more.as_object().unwrap() {
            item[name] = value.clone();
        }
        lines.push(json!({"timestamp": iso(now), "type": "event_msg", "payload": {"type": "item_completed", "thread_id": THREAD, "item": item, "started_at_ms": now}}));
    }
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    let file = format!("home/.codex/sessions/2026/01/02/rollout-2026-01-02T09-00-00-{THREAD}.jsonl");
    std::fs::write(folder.0.join(file), text).unwrap();
    are(ends(&folder), &[("add", "answered"), ("claim", "notrun"), ("find", "refused"), ("next", "failed"), ("read", "refused")]);
}

#[test]
fn antigravity() {
    let folder = folder("antigravity");
    let now = praetorium::when::now();
    let c = Connection::open(folder.0.join(format!("home/.gemini/antigravity-cli/conversations/{GULL}.db"))).unwrap();
    c.execute_batch("CREATE TABLE steps(idx INTEGER PRIMARY KEY, step_type INTEGER, status INTEGER, metadata BLOB, error_details BLOB, step_payload BLOB); CREATE TABLE gen_metadata(idx INTEGER PRIMARY KEY, data BLOB);").unwrap();
    // What came of a call that went through call_mcp_tool names the tool, with its answer when there was one.
    let through = |answer: &str| {
        let answer = if answer.is_empty() { Vec::new() } else { field(3, answer.as_bytes()) };
        field(2, &field(6, &field(2, &[field(1, b"pensum"), answer].concat())))
    };
    let direct = field(2, &field(3, &field(5, b"Executing")));
    let away = "calling \"tools/call\": sending \"tools/call\": rejected by transport: EOF";
    let broke = "calling \"tools/call\": disk I/O error";
    let denied = "permission check failed for mcp \"pensum/claim\"";
    for (n, (name, status, error, made)) in [
        ("add", 3, "", through("p-22222 is added")),
        ("read", 7, NO_PIER, through(NO_PIER)),
        ("find", 7, NO_PIER, direct.clone()),
        ("next", 7, "server name pensum failed to load", through("")),
        ("change", 7, broke, direct.clone()),
        ("comment", 7, away, direct.clone()),
        ("claim", 7, denied, Vec::new()),
        ("close", 6, "", direct),
        // Antigravity itself found that an argument was missing.
        ("report", 4, "invalid arguments:\n- missing property 'id'", Vec::new()),
    ]
    .into_iter()
    .enumerate()
    {
        let time = [&[8][..], &number(now as u64 / 1000)].concat();
        let call = [field(2, format!("mcp_pensum_{name}").as_bytes()), field(3, b"{}")].concat();
        let metadata = [field(1, &time), field(4, &call), field(8, &time)].concat();
        let error = if error.is_empty() { Vec::new() } else { field(2, error.as_bytes()) };
        c.execute(
            "INSERT INTO steps VALUES(?1, 132, ?2, ?3, ?4, ?5)",
            params![n as i64, status, metadata, error, field(140, &made)],
        )
        .unwrap();
    }
    c.close().unwrap();
    are(
        ends(&folder),
        &[
            ("add", "answered"),
            ("change", "failed"),
            ("claim", "notrun"),
            ("close", "notrun"),
            ("comment", "failed"),
            ("find", "refused"),
            ("next", "failed"),
            ("read", "refused"),
            ("report", "notrun"),
        ],
    );
}
