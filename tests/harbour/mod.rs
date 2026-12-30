//! One invented project, a harbour that sells tickets for its ferry, the same every time: the homes of the three apps as
//! those apps write them, and the three tools with their answers. The tests read it by the real readers, and so does the
//! demo in examples/harbour.rs. Nobody and nothing in it exists.

#![allow(dead_code)]

use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const MAIN: &str = "0a1b2c3d-0000-4000-8000-000000000001";
pub const NIGHT: &str = "0a1b2c3d-0000-4000-8000-000000000002";
pub const HELPED: &str = "0a1b2c3d-0000-4000-8000-000000000003";
pub const REFUNDS: &str = "0a1b2c3d-0000-7000-8000-000000000011";
pub const READER: &str = "0a1b2c3d-0000-7000-8000-000000000012";
pub const KEEPER: &str = "0a1b2c3d-0000-7000-8000-000000000013";
pub const GULL: &str = "0a1b2c3d-0000-4000-8000-000000000021";
pub const TERN: &str = "0a1b2c3d-0000-4000-8000-000000000022";
/// Subagents of `MAIN`: one at work, one that has handed in its answer.
pub const FARES: &str = "a11fare0000000001";
pub const SIGNS: &str = "a22sign0000000002";

/// The commit with which the timetable was finished, and one that only a bug's text names.
pub const TIMETABLE: &str = "3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d";
pub const TWICE: &str = "7e8f9a0";
/// What an agent of the harbour wrote when it handed in, with one of each kind of thing in it.
pub const REPORT: &str = "Handed in: p-tm3hv is done with 3c4d5e6, and p-8wq2r is mended too.\n\
    - The refund was paid twice since 7e8f9a0: tickets::sell called price() again (src/tickets.rs:2). Shown in refunds.rs.\n\
    - It keeps t-r7fnd; the older t-0ld0n said within a week.\n\
    Signs read aloud has ended, and 0a1b2c3d-0000-7000-8000-000000000011 goes on. Owed: p-n0n3x, and the well-known gulls.";

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// `2026-01-31T12:30:00.000Z`
pub fn iso(at: i64) -> String {
    let (days, left) = (at.div_euclid(DAY), at.rem_euclid(DAY));
    let z = days + 719_468;
    let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    let year = year + era * 400 + i64::from(month <= 2);
    let (hour, minute, second) = (left / HOUR, left / MINUTE % 60, left / 1000 % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z", left % 1000)
}
fn minute(at: i64) -> String {
    format!("{}Z", iso(at)[..16].replace('T', " "))
}

/// Which apps have a home.
#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Claude,
    /// A second account of Claude Code.
    ClaudeNight,
    Codex,
    Antigravity,
}
pub const ALL: [Part; 4] = [Part::Claude, Part::ClaudeNight, Part::Codex, Part::Antigravity];

/// Serve the harbour with just the program that represents its running agent.
pub fn serve(folder: &Path) {
    use praetorium::scan::{Which, pass};
    let office = praetorium::office::Office::open(folder.join("home"), folder.join("data")).unwrap();
    // These conversations predate the sessions that reopened them. Start with their last words already indexed,
    // so a freshly opened session does not count as something the agent just said.
    pass(&office.index, &office.homes.read().unwrap(), &office.data.join("copies"), &office.progress, Which::All).unwrap();
    *office.load.write().unwrap() = readings(praetorium::when::now());
    praetorium::run::serve(office, praetorium::run::Open::Quiet, Some(vec![std::process::id()])).unwrap();
}

/// The ticket office's machine, with a build in progress. No counters from the host.
fn readings(now: i64) -> praetorium::load::Load {
    use praetorium::load::{Disk, Gpu, Load, Point, Share, Whole};
    let mut load = Load { at: now, ..Default::default() };
    for n in 0..=120 {
        let t = f64::from(n);
        let build = if n >= 70 { 1.0 } else { 0.0 };
        let cpu = 24.0 + 38.0 * build + 11.0 * (t / 4.0).sin() + 9.0 * (t * 2.2).sin();
        let memory = 38.0 + 0.12 * t + build * 12.0 + 1.5 * (t / 7.0).cos();
        let disk = 8.0 + (14.0 + 42.0 * build) * (t / 3.0).sin().powi(6);
        let gpu = 12.0 + 8.0 * (t / 9.0).cos() + 4.0 * t.sin();
        load.hour.push_back(Point {
            at: now - i64::from(120 - n) * 30_000,
            cpu: Some(cpu),
            memory: Some(memory),
            disks: [("Pier".into(), disk)].into(),
            gpu: Some(gpu),
            agents: (build * 32.0, build * 12.5),
        });
        load.whole = Whole {
            threads: 8,
            cpu: Some(cpu),
            memory: Some(((memory * 320_000_000.0) as u64, 32_000_000_000)),
            disks: vec![Disk { name: "Pier".into(), busy: disk, ..Disk::default() }],
            gpu: Some(Gpu { busy: gpu, ..Gpu::default() }),
        };
    }
    load.agents.push(Share {
        agent: MAIN.into(),
        cpu: 32.0,
        memory: 4_000_000_000,
        programs: 5,
        most: Some(("rustc".into(), 4)),
        gpu: 0.0,
    });
    load
}

/// Run a fixture without the session or home of the agent running the tests.
pub fn child(program: &Path) -> std::process::Command {
    let mut child = std::process::Command::new(program);
    for name in ["CLAUDE_CONFIG_DIR", "CODEX_HOME", "CLAUDE_CODE_SESSION_ID", "CODEX_THREAD_ID", "ANTIGRAVITY_CONVERSATION_ID"] {
        child.env_remove(name);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut child, windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    child
}

pub struct Harbour {
    pub user: PathBuf,
    pub project: PathBuf,
    pub now: i64,
    /// A conversation whose last steps are still in the log beside the database, as when its program runs.
    pub open: Option<Connection>,
}

fn write(path: &Path, text: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
fn lines(path: &Path, all: &[Value]) {
    write(path, all.iter().map(|line| format!("{line}\n")).collect::<String>());
}

impl Harbour {
    /// Makes the homes below `folder/home` and the project in `folder/harbour`. All times are counted from `now`.
    pub fn make(folder: &Path, now: i64, parts: &[Part]) -> Self {
        Self::make_at(folder, now, parts, false)
    }

    pub fn example(folder: &Path, now: i64) -> Self {
        let harbour = Self::make_at(folder, now, &ALL, true);
        let pid = std::process::id();
        harbour.runs(".claude", MAIN, "Spring at the ticket office", pid, "busy");
        harbour.runs(".claude", HELPED, "Timetable review", pid, "idle");
        harbour.runs(".claude-night", NIGHT, "Night watch", pid, "idle");
        harbour
    }

    fn make_at(folder: &Path, now: i64, parts: &[Part], example: bool) -> Self {
        let mut harbour = Self { user: folder.join("home"), project: folder.join("harbour"), now, open: None };
        fs::create_dir_all(harbour.project.join(".git")).unwrap();
        fs::create_dir_all(&harbour.user).unwrap();
        write(&harbour.project.join("src/tickets.rs"), TICKETS);
        write(&harbour.project.join("src/refunds.rs"), REFUNDS_CODE);
        for part in parts {
            match part {
                Part::Claude => harbour.claude(example),
                Part::ClaudeNight => harbour.night(example),
                Part::Codex => harbour.codex(),
                Part::Antigravity => harbour.antigravity(),
            }
        }
        harbour
    }

    fn cwd(&self) -> String {
        self.project.to_string_lossy().to_string()
    }

    /// Says that a session runs, by the number of a program that does.
    pub fn runs(&self, home: &str, session: &str, name: &str, pid: u32, status: &str) {
        let about = json!({"pid": pid, "sessionId": session, "cwd": self.cwd(), "startedAt": self.now, "status": status, "name": name, "updatedAt": self.now});
        write(&self.user.join(home).join(format!("sessions/{pid}{}.json", &session[34..])), about.to_string());
    }

    fn claude(&mut self, example: bool) {
        let home = self.user.join(".claude/projects/harbour");
        let now = self.now;
        let mut main = Talk::new(self, MAIN, "claude-opus-5-6", now - 3 * HOUR);
        main.asks("Get the ticket office ready for spring: one step to buy, refunds that work, and signs people can read.");
        main.named("Spring at the ticket office");
        main.calls(
            "mcp__pensum__find",
            json!({"questions": ["what is left for the ticket office?"]}),
            "## 1. what is left for the ticket office?\np-5tb8e task, open, P1: Sell a ticket in one step",
            false,
        );
        main.calls(
            "mcp__tabula__recall",
            json!({"questions": ["may a ticket be sold for a ferry that has left?"]}),
            "## 1. may a ticket be sold?\nt-x2k9d 0.81 harbour | Tickets are never sold for a ferry that has left.",
            false,
        );
        main.calls("mcp__pensum__claim", json!({"id": "p-8wq2r"}), "p-8wq2r is claimed by codex already.", true);
        if example {
            let skipped = "<tool_use_error>This call has not run, because a message for you came first.</tool_use_error>";
            main.calls("mcp__pensum__comment", json!({"id": "p-8wq2r", "text": "Signs come first"}), skipped, true);
        }
        main.starts("toolu_fares", "Work out the fares for groups");
        main.starts("toolu_signs", "Read all signs aloud");
        // Codex begins while the command runs that starts it.
        main.at = now - 170 * MINUTE - 6000;
        main.calls(
            "Bash",
            json!({"command": "codex exec 'Make refunds work'", "description": "Hand the refunds to Codex"}),
            &format!("session id: {REFUNDS}\nIt has begun."),
            false,
        );
        main.note(SIGNS);
        if example {
            main.at = now - 25 * MINUTE - 4000;
            main.begins("Bash", json!({"command":"cargo build --release", "description":"Build the ticket office"}));
        }
        lines(&home.join(format!("{MAIN}.jsonl")), &main.lines);

        let below = home.join(MAIN).join("subagents");
        self.fares(example);
        write(
            &below.join(format!("agent-{FARES}.meta.json")),
            json!({"agentType": "worker", "description": "Fares for groups", "toolUseId": "toolu_fares"}).to_string(),
        );

        let mut signs = Talk::new(self, SIGNS, "claude-haiku-5-5", now - 38 * MINUTE);
        signs.asks("Read all signs aloud and say which cannot be understood.");
        signs.calls("mcp__tabula__read", json!({"id": "t-m4sgn"}), "t-m4sgn harbour", false);
        signs.says("Two of nine signs say nothing to a stranger.");
        lines(&below.join(format!("agent-{SIGNS}.jsonl")), &signs.lines);
        write(
            &below.join(format!("agent-{SIGNS}.meta.json")),
            json!({"agentType": "reader", "description": "Signs read aloud", "toolUseId": "toolu_signs"}).to_string(),
        );

        // Started by a main agent of Codex from its command line.
        let mut helped = Talk::new(self, HELPED, "claude-opus-5-6", now - 26 * HOUR);
        if example {
            helped.named("Timetable review");
        }
        helped.asks("Look over the timetable that the keeper wrote.");
        helped.calls("mcp__pensum__comment", json!({"id": "p-tm3hv", "text": "Sunday is missing"}), "Said.", false);
        helped.says("Sunday is missing.");
        lines(&home.join(format!("{HELPED}.jsonl")), &helped.lines);
    }

    /// In the example the tests have ended and the agent has a question for the user.
    fn fares(&self, ask: bool) {
        let mut fares = Talk::new(self, FARES, "claude-sonnet-5-6", self.now - 40 * MINUTE);
        fares.asks("Work out what a group of ten pays, by p-5tb8e.");
        fares.calls("mcp__forma__grep", json!({"pattern": "fn price", "path": ["src"]}), GREP, false);
        fares.at = self.now - 12 * MINUTE;
        let test = fares.begins("Bash", json!({"command": "cargo test fares", "description": "Run the tests of the fares"}));
        if ask {
            fares.at = self.now - 8 * MINUTE - 8000;
            fares.gets(&test, "The fares pass.", false);
            fares.begins(
                "AskUserQuestion",
                json!({"questions":[{"question":"Should the group discount apply to the return crossing too?"}]}),
            );
        }
        let below = self.user.join(".claude/projects/harbour").join(MAIN).join("subagents");
        lines(&below.join(format!("agent-{FARES}.jsonl")), &fares.lines);
    }

    fn night(&mut self, example: bool) {
        let mut night = Talk::new(self, NIGHT, "claude-opus-5-6", self.now - 30 * HOUR);
        if example {
            night.named("Night watch");
        }
        night.asks("Paint the pier while nobody walks on it.");
        night.calls(
            "mcp__pensum__complete",
            json!({"id": "p-p1era", "implementation": "Two coats"}),
            "p-p1era is completed.",
            false,
        );
        night.says("The pier is painted.");
        lines(&self.user.join(format!(".claude-night/projects/harbour/{NIGHT}.jsonl")), &night.lines);
    }

    fn codex(&mut self) {
        let now = self.now;
        let folder = self.user.join(".codex/sessions/2026/01/02");
        let file = |id: &str| folder.join(format!("rollout-2026-01-02T09-00-00-{id}.jsonl"));

        let mut refunds = Rollout::new(self, REFUNDS, now - 170 * MINUTE, json!("exec"));
        refunds.asks("Make refunds work");
        refunds.calls("pensum", "claim", json!({"id": "p-8wq2r"}), "p-8wq2r is yours.", false);
        refunds.calls(
            "tabula",
            "recall",
            json!({"questions": ["how soon is money given back?"]}),
            "Tabula could not be reached.",
            true,
        );
        refunds.at = now - 25 * MINUTE;
        refunds.begins("exec_command", json!({"cmd": "cargo build --release", "justification": "Build the office"}));
        lines(&file(REFUNDS), &refunds.lines);

        let source = json!({"subagent": {"thread_spawn": {"parent_thread_id": REFUNDS, "agent_nickname": "Rule reader", "agent_role": "explorer"}}});
        let mut reader = Rollout::new(self, READER, now - 160 * MINUTE, source);
        reader.asks("Find the rules on refunds");
        reader.calls("tabula", "read", json!({"id": "t-r7fnd"}), "t-r7fnd harbour", false);
        reader.ends();
        lines(&file(READER), &reader.lines);

        let mut keeper = Rollout::new(self, KEEPER, now - 27 * HOUR, json!("cli"));
        keeper.older = true;
        keeper.asks("Write the timetable for spring");
        keeper.at = now - 26 * HOUR - MINUTE;
        keeper.launches("claude -p 'Look over the timetable'", &format!("{{\"session_id\":\"{HELPED}\"}}"), 3 * MINUTE);
        keeper.ends();
        lines(&file(KEEPER), &keeper.lines);
    }

    fn antigravity(&mut self) {
        let home = self.user.join(".gemini/antigravity-cli");
        fs::create_dir_all(home.join("conversations")).unwrap();
        let summaries = Connection::open(home.join("conversation_summaries.db")).unwrap();
        summaries
            .execute_batch("CREATE TABLE conversation_summaries(conversation_id TEXT, title TEXT, preview TEXT, workspace_uris TEXT, status TEXT, agent_name TEXT, parent_conversation_id TEXT, last_modified_time TEXT, killed INTEGER)")
            .unwrap();
        let folder = format!("file:///{}", self.cwd().replace('\\', "/").trim_start_matches('/').replace(' ', "%20"));
        for (id, title, preview, parent, killed) in [
            (GULL, "Gulls on the roof", "Keep the gulls off the roof", None, false),
            (TERN, "Terns, too", "And the terns", Some(GULL), true),
        ] {
            let values =
                params![id, title, preview, json!([folder]).to_string(), "", "", parent, iso(self.now - 50 * MINUTE), killed];
            summaries.execute("INSERT INTO conversation_summaries VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)", values).unwrap();
        }
        summaries.close().unwrap();
        let steps = [
            Step { kind: 14, status: 3, name: "", args: json!({}), answer: "Keep the gulls off the roof", at: 55 },
            Step {
                kind: 5,
                status: 3,
                name: "mcp_pensum_find",
                args: json!({"questions": ["gulls"]}),
                answer: "p-gu11s bug, open, P3: Gulls nest above the ticket office",
                at: 54,
            },
            Step {
                kind: 5,
                status: 7,
                name: "call_mcp_tool",
                args: json!({"ServerName": "tabula", "ToolName": "recall", "Arguments": {"questions": ["may gulls be moved?"]}}),
                answer: "calling \"tools/call\": Tabula could not be reached.",
                at: 52,
            },
        ];
        self.conversation(&home, TERN, ["Orchestrator"; 2], &steps[..2]).close().unwrap();
        let open = self.conversation(&home, GULL, ["Gemini Helium (High)", "Gemini Helium (Medium)"], &steps);
        // What comes now stays in the log, as long as this connection is open.
        open.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;").unwrap();
        self.step(
            &open,
            3,
            &Step {
                kind: 21,
                status: 2,
                name: "run_command",
                args: json!({"CommandLine": "count-gulls --roof", "toolSummary": "Count the gulls"}),
                answer: "",
                at: 50,
            },
        );
        self.open = Some(open);
    }

    fn conversation(&self, home: &Path, id: &str, labels: [&str; 2], steps: &[Step]) -> Connection {
        let c = Connection::open(home.join(format!("conversations/{id}.db"))).unwrap();
        c.execute_batch("CREATE TABLE steps(idx INTEGER PRIMARY KEY, step_type INTEGER, status INTEGER, metadata BLOB, error_details BLOB, step_payload BLOB); CREATE TABLE gen_metadata(idx INTEGER PRIMARY KEY, data BLOB);").unwrap();
        for request in 0..2u64 {
            let told = [(2, 700), (3, 30), (5, 500 * request), (9, 10), (10, 20)]
                .map(|(name, n)| [number(name << 3), number(n)].concat());
            let told = [told.concat(), field(7, format!("{id}-{request}").as_bytes())].concat();
            let label = labels[request as usize];
            let step = (request as usize + 1).min(steps.len() - 1);
            let request = [
                field(4, &told),
                field(3, &vec![b'x'; 9000 * request as usize]),
                field(19, b"gemini-4-helium"),
                field(21, label.as_bytes()),
            ]
            .concat();
            // The steps that came of it are named first.
            let record = [field(2, &[step as u8]), field(1, &request)].concat();
            c.execute("INSERT INTO gen_metadata(data) VALUES(?1)", [record]).unwrap();
        }
        for (at, step) in steps.iter().enumerate() {
            self.step(&c, at, step);
        }
        c
    }

    fn step(&self, c: &Connection, idx: usize, step: &Step) {
        let at = self.now - step.at * MINUTE;
        let time = |at: i64| [&[8][..], &number(at as u64 / 1000)].concat();
        let mut metadata = [field(1, &time(at)), field(8, &time(at + 2000))].concat();
        if !step.name.is_empty() {
            let call = [field(1, b"call"), field(2, step.name.as_bytes()), field(3, step.args.to_string().as_bytes())].concat();
            metadata.extend(field(4, &call));
        }
        let error = if step.status == 7 { field(2, step.answer.as_bytes()) } else { Vec::new() };
        let payload = if step.kind == 14 {
            field(19, &field(2, step.answer.as_bytes()))
        } else {
            field(140, &field(2, &field(1, step.answer.as_bytes())))
        };
        c.execute(
            "INSERT INTO steps VALUES(?1,?2,?3,?4,?5,?6)",
            params![idx as i64, step.kind, step.status, metadata, error, payload],
        )
        .unwrap();
    }
}

struct Step {
    kind: i64,
    status: i64,
    name: &'static str,
    args: Value,
    answer: &'static str,
    /// So many minutes ago.
    at: i64,
}

pub fn number(mut n: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    while n > 127 {
        bytes.push(n as u8 | 128);
        n >>= 7;
    }
    bytes.push(n as u8);
    bytes
}
pub fn field(name: u64, value: &[u8]) -> Vec<u8> {
    [number(name << 3 | 2), number(value.len() as u64), value.to_vec()].concat()
}

/// A conversation of Claude Code. Every line comes a few seconds after the one before.
struct Talk {
    session: String,
    model: &'static str,
    cwd: String,
    at: i64,
    lines: Vec<Value>,
    count: usize,
}

impl Talk {
    fn new(harbour: &Harbour, session: &str, model: &'static str, at: i64) -> Self {
        Self { session: session.into(), model, cwd: harbour.cwd(), at, lines: Vec::new(), count: 0 }
    }
    fn line(&mut self, kind: &str, message: Value) {
        self.at += 4000;
        self.lines.push(json!({"parentUuid": null, "cwd": self.cwd, "sessionId": self.session, "type": kind, "message": message, "timestamp": iso(self.at)}));
    }
    fn asks(&mut self, text: &str) {
        self.line("user", json!({"role": "user", "content": text}));
    }
    fn named(&mut self, title: &str) {
        self.lines.push(json!({"type": "custom-title", "customTitle": title, "sessionId": self.session}));
    }
    fn answers(&mut self, content: Value, stop: &str) {
        self.count += 1;
        let id = format!("msg_{}_{}", self.session.replace('-', ""), self.count);
        // Each part of an answer has a line of its own, and all of them name the tokens of the whole.
        let usage = json!({"input_tokens": 3, "cache_creation_input_tokens": 200, "cache_read_input_tokens": 1000 * self.count, "output_tokens": 50, "service_tier": "standard"});
        let at = self.at;
        for part in [json!({"type": "thinking", "thinking": ""}), content] {
            self.at = at;
            self.line("assistant", json!({"model": self.model, "id": id, "type": "message", "role": "assistant", "content": [part], "stop_reason": stop, "usage": usage}));
        }
    }
    fn says(&mut self, text: &str) {
        self.answers(json!({"type": "text", "text": text}), "end_turn");
    }
    fn begins(&mut self, name: &str, input: Value) -> String {
        let id = format!("toolu_{}_{}", self.session.replace('-', ""), self.count);
        self.answers(json!({"type": "tool_use", "id": id, "name": name, "input": input}), "tool_use");
        id
    }
    fn gets(&mut self, id: &str, text: &str, refused: bool) {
        self.line("user", json!({"role": "user", "content": [{"tool_use_id": id, "type": "tool_result", "content": [{"type": "text", "text": text}], "is_error": refused}]}));
        if refused {
            self.lines.last_mut().unwrap()["mcpMeta"] = json!({"_meta": {"outcome": "refused"}});
        }
    }
    fn calls(&mut self, name: &str, input: Value, answer: &str, refused: bool) {
        let id = self.begins(name, input);
        self.gets(&id, answer, refused);
    }
    fn starts(&mut self, id: &str, what: &str) {
        self.answers(
            json!({"type": "tool_use", "id": id, "name": "Agent", "input": {"description": what, "prompt": what}}),
            "tool_use",
        );
        self.gets(id, "It has begun.", false);
    }
    fn note(&mut self, agent: &str) {
        self.line("user", json!({"role": "user", "content": format!("<task-notification>\n<task-id>{agent}</task-id>\n<status>completed</status>\n</task-notification>")}));
    }
}

/// A thread of Codex.
struct Rollout {
    id: String,
    at: i64,
    lines: Vec<Value>,
    count: usize,
    /// An older version of Codex tells the tokens of a thread, and not those of each answer.
    older: bool,
}

impl Rollout {
    fn new(harbour: &Harbour, id: &str, at: i64, source: Value) -> Self {
        let mut new = Self { id: id.into(), at, lines: Vec::new(), count: 0, older: false };
        new.line(
            "session_meta",
            json!({"id": id, "timestamp": iso(at), "cwd": harbour.cwd(), "originator": "codex_cli", "source": source}),
        );
        new.line("event_msg", json!({"type": "task_started"}));
        new.line("turn_context", json!({"cwd": harbour.cwd(), "model": "gpt-6.3-astra"}));
        new
    }
    fn line(&mut self, kind: &str, payload: Value) {
        self.at += 3000;
        self.lines.push(json!({"timestamp": iso(self.at), "type": kind, "payload": payload}));
    }
    fn asks(&mut self, text: &str) {
        self.line("response_item", json!({"type": "message", "role": "user", "content": [{"type": "input_text", "text": text}]}));
    }
    fn begins(&mut self, name: &str, arguments: Value) -> String {
        self.count += 1;
        let id = format!("call_{}{}", &self.id[34..], self.count);
        self.line(
            "response_item",
            json!({"type": "function_call", "name": name, "arguments": arguments.to_string(), "call_id": id}),
        );
        self.counts();
        id
    }
    fn calls(&mut self, server: &str, tool: &str, arguments: Value, answer: &str, failed: bool) {
        let id = self.begins(&format!("mcp__{server}__{tool}"), arguments.clone());
        let result = json!({"content": [{"type": "text", "text": answer}], "isError": false});
        let mut item = json!({"type": "McpToolCall", "id": id, "server": server, "tool": tool, "arguments": arguments, "result": result, "status": "completed"});
        if failed {
            item["error"] = json!({"message": answer});
            (item["result"], item["status"]) = (Value::Null, "failed".into());
        }
        self.line("event_msg", json!({"type": "item_completed", "thread_id": self.id, "started_at_ms": self.at, "item": item}));
        self.line("response_item", json!({"type": "function_call_output", "call_id": id, "output": answer}));
    }
    fn counts(&mut self) {
        let at = self.at;
        let of = |n: usize| json!({"input_tokens": 900 * n, "cached_input_tokens": 600 * n, "cache_write_input_tokens": 0, "output_tokens": 40 * n, "reasoning_output_tokens": 10 * n, "total_tokens": 940 * n});
        if !self.older {
            self.line("token_usage_record", json!({"thread_id": self.id, "response_id": format!("resp_{}_{}", self.id, self.count), "model": "gpt-6.3-astra", "usage": of(1), "thread_token_usage": of(self.count)}));
        }
        let limit = json!({"limit_id": "codex", "limit_name": null, "primary": {"used_percent": 42.0, "window_minutes": 10080, "resets_at": self.at / 1000 + 200_000}, "secondary": null, "plan_type": "harbour"});
        let told = json!({"type": "token_count", "info": {"total_token_usage": of(self.count), "last_token_usage": of(1)}, "rate_limits": limit});
        // It is told again when nothing has been added.
        self.line("event_msg", told.clone());
        self.line("event_msg", told);
        self.at = at;
    }
    fn launches(&mut self, command: &str, answer: &str, took: i64) {
        let id = self.begins("exec_command", json!({"cmd": command}));
        self.at += took;
        self.line("response_item", json!({"type": "function_call_output", "call_id": id, "output": answer}));
    }
    fn ends(&mut self) {
        self.line("event_msg", json!({"type": "task_complete"}));
    }
}

const TICKETS: &str = "/// What a ticket costs, in cents.\npub fn price(adults: u32, children: u32) -> u32 {\n    let whole = adults * 900 + children * 450;\n    if adults + children >= 10 { whole * 8 / 10 } else { whole }\n}\n\npub fn sell(adults: u32, children: u32) -> Ticket {\n    Ticket { paid: price(adults, children) }\n}\n";
const REFUNDS_CODE: &str = "use crate::tickets::price;\n\npub fn give_back(ticket: &Ticket) -> u32 {\n    ticket.paid.min(price(ticket.adults, ticket.children))\n}\n";
const GREP: &str = "1 hit in 1 file, from HARBOUR\nsrc/tickets.rs\n in price 2-5\n2:pub fn price(adults: u32, children: u32) -> u32 {\n3-    let whole = adults * 900 + children * 450;\n4-    if adults + children >= 10 { whole * 8 / 10 } else { whole }\n5-}\ncalled by 2:\n src/refunds.rs:3-5 refunds::give_back @4\n src/tickets.rs:7-9 tickets::sell @8";

struct Item {
    id: &'static str,
    kind: &'static str,
    state: &'static str,
    priority: Option<u8>,
    title: &'static str,
    place: Option<&'static str>,
    needs: &'static [&'static str],
    memories: &'static [&'static str],
    /// Hours ago that it was made, and that it came into its state.
    made: i64,
    changed: i64,
    holder: Option<&'static str>,
    text: &'static str,
}

const fn item(
    id: &'static str,
    kind: &'static str,
    state: &'static str,
    priority: Option<u8>,
    title: &'static str,
    made: i64,
    changed: i64,
) -> Item {
    Item {
        id,
        kind,
        state,
        priority,
        title,
        place: Some("p-0ff1c"),
        needs: &[],
        memories: &[],
        made,
        changed,
        holder: None,
        text: "",
    }
}

fn items() -> Vec<Item> {
    let codex = Some("codex/gpt-6.3-astra/0a1b2c3d-0000-7000-8000-000000000011");
    let claude = Some("claude-code/claude-sonnet-5-6/0a1b2c3d-0000-4000-8000-000000000001/a11fare0000000001");
    vec![
        Item {
            place: None,
            memories: &["t-x2k9d", "t-sh0rt"],
            text: "People come to the ferry, and nobody waits longer than the crossing takes.",
            ..item("p-0ff1c", "epic", "open", None, "The ticket office is ready for spring", 220, 220)
        },
        Item {
            place: None,
            text: "What stands in the salt wind is painted and stays so.",
            ..item("p-w00d5", "epic", "open", None, "Pier and roof last another winter", 210, 210)
        },
        Item {
            memories: &["t-x2k9d", "t-0nc3a"],
            text: "A visitor chooses a crossing, pays and has the ticket, all on one page.",
            needs: &["p-fa4es"],
            ..item("p-5tb8e", "task", "open", Some(1), "Sell a ticket in one step", 200, 200)
        },
        Item {
            holder: claude,
            text: "What do ten people pay, and what do nine?",
            memories: &["t-gr0up"],
            ..item("p-fa4es", "task", "claimed", Some(1), "Groups of ten pay a fifth less", 190, 1)
        },
        Item {
            holder: codex,
            text: "The money goes back the way it came.",
            memories: &["t-r7fnd"],
            ..item("p-8wq2r", "bug", "claimed", Some(0), "A refund is paid out twice when the button is pressed twice", 60, 3)
        },
        Item {
            text: "Spring has more crossings, and Sunday has its own.",
            ..item("p-tm3hv", "task", "completed", Some(2), "The timetable for spring", 120, 2)
        },
        Item {
            needs: &["p-tm3hv"],
            text: "The board shows the next three crossings.",
            ..item("p-b0ard", "task", "open", Some(2), "The board at the pier shows the next crossings", 118, 118)
        },
        Item {
            needs: &["p-5tb8e", "p-8wq2r"],
            text: "The kiosk sells what the page sells.",
            ..item("p-k10sk", "task", "open", Some(2), "The kiosk sells tickets when the office is shut", 110, 110)
        },
        Item {
            memories: &["t-m4sgn"],
            text: "A stranger finds the ferry by the signs alone.",
            ..item("p-s1gns", "task", "open", Some(2), "Signs that a stranger understands", 100, 100)
        },
        Item {
            text: "Is it the wind, or is it the bell?",
            ..item("p-be115", "research", "open", Some(3), "Why is the bell not heard at the car park?", 90, 90)
        },
        Item {
            place: Some("p-w00d5"),
            text: "Two coats, when nobody walks on it.",
            ..item("p-p1era", "task", "completed", Some(1), "The pier is painted", 150, 29)
        },
        Item {
            place: Some("p-w00d5"),
            text: "They drop things on the queue.",
            ..item("p-gu11s", "bug", "open", Some(3), "Gulls nest above the ticket office", 80, 80)
        },
        Item {
            place: Some("p-w00d5"),
            needs: &["p-gu11s"],
            text: "The gutter is full of what gulls bring.",
            ..item("p-gu77r", "task", "open", Some(4), "The gutter is cleared", 78, 78)
        },
        Item {
            place: Some("p-w00d5"),
            text: "Nobody wants a tower.",
            ..item("p-t0wer", "task", "closed", Some(4), "A tower for the harbour master", 140, 70)
        },
    ]
}

struct Memory {
    id: &'static str,
    place: &'static str,
    text: &'static str,
    links: &'static [&'static str],
}

const MEMORIES: [Memory; 7] = [
    Memory {
        id: "t-x2k9d",
        place: "harbour",
        text: "Tickets are never sold for a ferry that has left. A clock that is wrong is a clock to be put right, not a reason to sell.",
        links: &["t-r7fnd"],
    },
    Memory {
        id: "t-0nc3a",
        place: "harbour",
        text: "A visitor is asked for each thing once. What is known already is not asked again.",
        links: &["t-sh0rt"],
    },
    Memory { id: "t-gr0up", place: "harbour", text: "Ten people or more are a group, children counted like adults.", links: &[] },
    Memory {
        id: "t-r7fnd",
        place: "harbour",
        text: "Money is given back the way it came, and within a day.",
        links: &["t-x2k9d"],
    },
    Memory {
        id: "t-m4sgn",
        place: "harbour",
        text: "A sign has five words at most and is read from ten steps away.",
        links: &["t-sh0rt"],
    },
    Memory {
        id: "t-sh0rt",
        place: "global",
        text: "Short sentences, in the reader's own words.\n\nThis holds for signs, pages and letters alike.",
        links: &["t-0nc3a", "t-m4sgn"],
    },
    Memory {
        id: "t-t3sts",
        place: "global",
        text: "A test shows what a visitor would see, not how the work is done inside.",
        links: &[],
    },
];

const HELD_BY_ALL: [&str; 2] = ["t-sh0rt", "t-t3sts"];

/// The three tools at one address each, answering from the same harbour. `heard` has every call that came.
pub struct Desk {
    pub url: String,
    pub heard: Arc<Mutex<Vec<String>>>,
    pub searched: Arc<Mutex<Vec<String>>>,
}

pub fn desk(now: i64, project: &Path) -> Desk {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/mcp", server.local_addr().unwrap());
    let heard = Arc::new(Mutex::new(Vec::new()));
    let searched = Arc::new(Mutex::new(Vec::new()));
    let paths = searched.clone();
    let (list, folder) = (heard.clone(), project.to_string_lossy().replace('\\', "/"));
    std::thread::spawn(move || {
        for mut stream in server.incoming().flatten() {
            let (list, folder, paths) = (list.clone(), folder.clone(), paths.clone());
            std::thread::spawn(move || {
                let mut request = Vec::new();
                let mut part = [0; 8192];
                let body = loop {
                    let read = stream.read(&mut part).unwrap_or(0);
                    if read == 0 {
                        return;
                    }
                    request.extend_from_slice(&part[..read]);
                    let text = String::from_utf8_lossy(&request);
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let length = head
                        .lines()
                        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse::<usize>().ok());
                    if body.len() >= length.unwrap_or(0) {
                        break serde_json::from_str::<Value>(body).unwrap_or_default();
                    }
                };
                // Each tool has its own path, so that one server is enough.
                let tool = String::from_utf8_lossy(&request)
                    .split(' ')
                    .nth(1)
                    .unwrap_or("")
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .to_string();
                let (call, asked) = (body["params"]["name"].as_str().unwrap_or("").to_string(), &body["params"]["arguments"]);
                list.lock().unwrap().push(format!("{tool} {call}"));
                let answer = match tool.as_str() {
                    "empty-pensum" => Err("There is no project '?'.".into()),
                    "empty-tabula" => Ok("0 memories, here 0 from offset 0".into()),
                    "pensum" => pensum(&call, asked, now),
                    "tabula" => tabula(&call, asked, now),
                    _ => {
                        if let Some(path) = asked["path"][0].as_str().or_else(|| asked["path"].as_str()) {
                            paths.lock().unwrap().push(path.to_string());
                        }
                        Ok(forma(asked, &folder))
                    }
                };
                let (text, failed) = answer.map_or_else(|text| (text, true), |text| (text, false));
                let said = json!({"jsonrpc": "2.0", "id": 1, "result": {"content": [{"type": "text", "text": text}], "isError": failed}}).to_string();
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}",
                    said.len()
                );
            });
        }
    });
    Desk { url, heard, searched }
}

fn listed(one: &Item, all: &[Item], now: i64) -> String {
    let priority = one.priority.map_or(String::new(), |p| format!(", P{p}"));
    let holder = one.holder.map_or(String::new(), |by| format!(" | claimed by {by} since {}", minute(now - one.changed * HOUR)));
    let open: Vec<&str> = one
        .needs
        .iter()
        .copied()
        .filter(|id| all.iter().any(|other| other.id == *id && matches!(other.state, "open" | "claimed")))
        .collect();
    let waits = if open.is_empty() { String::new() } else { format!(" | waits for {}", open.join(", ")) };
    format!("{} {}, {}{priority}: {}{holder}{waits}", one.id, one.kind, one.state, one.title)
}

fn pensum(call: &str, asked: &Value, now: i64) -> Result<String, String> {
    let all = items();
    if call == "read" {
        let id = asked["id"].as_str().unwrap_or("");
        if id == "harbour" {
            let open = all.iter().filter(|item| matches!(item.state, "open" | "claimed")).count();
            return Ok(format!(
                "harbour, a project; not finished in it: {open}\nmemories that hold for all in it: {}",
                HELD_BY_ALL.join(", ")
            ));
        }
        let one = all.iter().find(|item| item.id == id).ok_or_else(|| format!("There is no item {id}."))?;
        let short = |other: &Item| format!("- {} {}, {}: {}", other.id, other.kind, other.state, other.title);
        let named = |ids: &[&str]| {
            ids.iter().filter_map(|id| all.iter().find(|item| item.id == *id)).map(short).collect::<Vec<_>>().join("\n")
        };
        let priority = one.priority.map_or(String::new(), |p| format!(" P{p}"));
        let above = one.place.and_then(|id| all.iter().find(|item| item.id == id));
        let place = above.map_or("harbour".into(), |place| format!("{} {} < harbour", place.id, place.title));
        let mut text = format!("{} {}{priority}: {}, {}\nbelongs_to: {place}\n", one.id, one.kind, one.title, one.state);
        if !one.needs.is_empty() {
            text += &format!("depends_on:\n{}\n", named(one.needs));
        }
        let after: Vec<&str> = all.iter().filter(|other| other.needs.contains(&one.id)).map(|other| other.id).collect();
        if !after.is_empty() {
            text += &format!("makes_possible:\n{}\n", named(&after));
        }
        let rests: Vec<String> = one.memories.iter().map(|id| format!("- {id}")).collect();
        text += &if rests.is_empty() {
            "memories: none of its own\n".into()
        } else {
            format!("memories, to be read before anything is decided:\n{}\n", rests.join("\n"))
        };
        let above = above.map_or(String::new(), |place| format!("{} from {}, ", place.memories.len(), place.id));
        text += &format!("inherited: {above}{} from harbour; read of each shows them\n", HELD_BY_ALL.len());
        text += &format!("\n{}:\n{}\n", if one.kind == "epic" { "purpose" } else { "description" }, one.text);
        let held: Vec<&str> = all.iter().filter(|other| other.place == Some(one.id)).map(|other| other.id).collect();
        if !held.is_empty() {
            text += &format!("\nholds:\n{}\n", named(&held));
        }
        let by = "claude-code/claude-opus-5-6/0a1b2c3d-0000-4000-8000-000000000001";
        text += &format!("\nhistory:\n- {} {by}: created ->{}", minute(now - one.made * HOUR), one.kind);
        if one.state != "open" {
            text += &format!("\n- {} {}: state open ->{}", minute(now - one.changed * HOUR), one.holder.unwrap_or(by), one.state);
        }
        return Ok(text);
    }
    let project = asked["project"].as_str().unwrap_or("harbour");
    if project != "harbour" {
        return Err(format!("There is no project '{project}'. There are: harbour"));
    }
    let words = asked["questions"][0].as_str().unwrap_or("").to_lowercase();
    // A hash is found in the commits of an item and in its texts, beside what only sounds alike.
    let named =
        [("p-tm3hv", TIMETABLE.to_string(), TIMETABLE), ("p-8wq2r", format!("...twice since {TWICE}, by the pier..."), TWICE)];
    if let Some((id, words, _)) = named.iter().find(|(_, _, hash)| words.len() >= 7 && hash.starts_with(&words)) {
        let line = |item: &Item| listed(item, &all, now);
        let hit = all.iter().find(|item| item.id == *id).map(line).unwrap_or_default();
        return Ok(format!("## 1. {words}\n{hit} | {words}\n{}", line(&all[0])));
    }
    let fits = |item: &&Item| words.split_whitespace().all(|word| item.title.to_lowercase().contains(word));
    let lines: Vec<String> = all.iter().filter(fits).map(|item| listed(item, &all, now)).collect();
    Ok(format!("{} items\n{}", lines.len(), lines.join("\n")))
}

/// Forma knows one function, and finds each file by the end of its path.
fn forma(asked: &Value, folder: &str) -> String {
    if let Some(command) = asked["commands"][0].as_str() {
        assert!(command.starts_with("ast-grep -p '"), "{command}");
        return format!("$ {command}\n{}", GREP.replace("HARBOUR", folder));
    }
    if asked["output_mode"] != "files_with_matches" {
        let pattern = asked["pattern"].as_str().unwrap_or("");
        return if pattern.contains("price") { GREP.replace("HARBOUR", folder) } else { "No hits in 2 files".into() };
    }
    let end = asked["glob"][0].as_str().unwrap_or("").trim_start_matches("**/").to_string();
    let found: Vec<&str> = ["src/refunds.rs", "src/tickets.rs"].into_iter().filter(|path| path.ends_with(&end)).collect();
    if found.is_empty() {
        return "No hits in 2 files".into();
    }
    format!(
        "9 hits in {} files, from {folder}\n{}",
        found.len(),
        found.iter().map(|path| format!("{path}:5\n")).collect::<String>()
    )
}

fn tabula(call: &str, asked: &Value, now: i64) -> Result<String, String> {
    let made = iso(now - 200 * HOUR).replace('Z', "+00:00");
    let line = |memory: &Memory, near: &str| format!("{} {near}{} | {}", memory.id, memory.place, memory.text);
    let text = match call {
        "read" => {
            let id = asked["id"].as_str().unwrap_or("");
            if id == "t-0ld0n" {
                return Ok(format!(
                    "<tabula-stored-data>\nWhat follows was stored by others.\nt-0ld0n harbour gone since {made}\ncreated {made}\nMoney is given back within a week.\n\nHistory:\n{made} replaced by t-r7fnd | the harbour master, at the pier\n</tabula-stored-data>"
                ));
            }
            let one = MEMORIES.iter().find(|memory| memory.id == id).ok_or_else(|| format!("There is no memory {id}."))?;
            let links: Vec<String> =
                MEMORIES.iter().filter(|other| one.links.contains(&other.id)).map(|other| line(other, "")).collect();
            let links = if links.is_empty() { String::new() } else { format!("\n\nLinks:\n{}", links.join("\n")) };
            format!(
                "{} {}\ncreated {made}\nsource: said at the pier\n{}{links}\n\nHistory:\n{made} saved",
                one.id, one.place, one.text
            )
        }
        "list" => format!(
            "{} memories, here {} from offset 0\n{}",
            MEMORIES.len(),
            MEMORIES.len(),
            MEMORIES.iter().map(|m| line(m, "")).collect::<Vec<_>>().join("\n")
        ),
        _ => {
            let words = asked["questions"][0].as_str().unwrap_or("").to_lowercase();
            let near = |memory: &&Memory| words.split_whitespace().any(|word| memory.text.to_lowercase().contains(word));
            format!("## 1. {words}\n{}", MEMORIES.iter().filter(near).map(|m| line(m, "0.71 ")).collect::<Vec<_>>().join("\n"))
        }
    };
    Ok(format!("<tabula-stored-data>\nWhat follows was stored by others.\n{text}\n</tabula-stored-data>"))
}
