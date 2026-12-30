//! Praetorium on made-up homes: every mixture of apps and accounts, each tool missing, and nothing changed in any home.

mod harbour;

use harbour::*;
use praetorium::ask::{self, AgentsAsked, CallsAsked};
use praetorium::homes::{self, App, Home};
use praetorium::index::Index;
use praetorium::live::{Living, State, Told, Watch};
use praetorium::mirror::Mirror;
use praetorium::office::Office;
use praetorium::scan::{self, Progress, Which};
use praetorium::settings::{Place, Settings};
use praetorium::spoken;
use praetorium::tools::{self, Tools};
use praetorium::when;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A folder of its own for each test, gone when the test is over.
struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!("setup-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Seen {
    index: Index,
    homes: Vec<Home>,
    living: Living,
}

fn look(folder: &Folder, harbour: &Harbour, watch: Option<&mut Watch>) -> Seen {
    let data = folder.0.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let index = Index::open(&data).unwrap();
    let homes = homes::find(&harbour.user, &[], &Settings::default());
    let found = scan::pass(&index, &homes, &data.join("copies"), &Progress::default(), Which::All).unwrap();
    assert!(found.wrong.is_empty(), "{:?}", found.wrong);
    let mut none = Watch::new(Some(&[])).unwrap();
    let living = watch.unwrap_or(&mut none).living(&index, &homes).unwrap();
    Seen { index, homes, living }
}

impl Seen {
    fn agents(&self) -> Value {
        ask::agents(&self.index, &self.living, &AgentsAsked::default()).unwrap()
    }
    fn agent(&self, id: &str) -> Value {
        ask::agent(&self.index, &self.living, id).unwrap()
    }
    fn calls(&self, asked: CallsAsked) -> Value {
        ask::calls(&self.index, &asked).unwrap()
    }
    fn total(&self, app: &str) -> i64 {
        self.calls(CallsAsked { app: app.into(), ..Default::default() })["total"].as_i64().unwrap()
    }
}

fn sub(id: &str) -> String {
    format!("{MAIN}/{id}")
}

/// Every file below a folder with its size, its time of change and what is in it.
fn all_of(folder: &Path) -> BTreeMap<PathBuf, (std::time::SystemTime, Vec<u8>)> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        if entry.path().is_dir() {
            found.extend(all_of(&entry.path()));
        } else {
            found.insert(
                entry.path(),
                (entry.metadata().unwrap().modified().unwrap(), std::fs::read(entry.path()).unwrap_or_default()),
            );
        }
    }
    found
}

#[test]
fn all_apps_together_and_who_started_whom() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let seen = look(&folder, &harbour, None);
    let accounts: Vec<(App, &str)> = seen.homes.iter().map(|home| (home.app, home.account.as_str())).collect();
    assert_eq!(
        accounts,
        [(App::Claude, "claude"), (App::Claude, "claude-night"), (App::Codex, "codex"), (App::Antigravity, "antigravity-cli")]
    );
    assert_eq!(seen.agents()["total"], 10);
    assert_eq!((seen.total("claude"), seen.total("codex"), seen.total("antigravity")), (7, 3, 3));

    // A Codex agent below a Claude main, with a Codex subagent of its own; and a Claude agent below a Codex main.
    for (child, parent) in [
        (sub(FARES), MAIN),
        (sub(SIGNS), MAIN),
        (REFUNDS.into(), MAIN),
        (READER.into(), REFUNDS),
        (HELPED.into(), KEEPER),
        (TERN.into(), GULL),
    ] {
        assert_eq!(seen.agent(&child)["agent"]["parent"], parent, "{child}");
    }
    // All together with the most first: those that live are among them.
    let most = |by: &str| {
        let of = |account: &str| {
            ask::agents(&seen.index, &seen.living, &AgentsAsked { account: account.into(), ..Default::default() }).unwrap()["total"].as_i64().unwrap()
        };
        assert_eq!(of("codex|claude-night"), of("codex") + of("claude-night"));
        let all = ask::agents(&seen.index, &seen.living, &AgentsAsked { most: by.into(), ..Default::default() }).unwrap();
        let each = |agent: &Value| {
            (agent["id"].as_str().unwrap().to_string(), agent["children"].as_u64().unwrap(), agent["calls"].as_u64().unwrap())
        };
        (all["total"].as_u64().unwrap(), all["ended"].as_array().unwrap().iter().map(each).collect::<Vec<_>>())
    };
    let (n, started) = most("started");
    assert_eq!((n, started[0].0.as_str(), started[0].1), (4, MAIN, 3));
    let (n, called) = most("calls");
    assert!(n > 0 && called.iter().all(|one| one.2 > 0) && called.is_sorted_by(|a, b| a.2 >= b.2));
    let (n, linked) = most("links");
    let every: u64 = seen.agents()["homes"].as_array().unwrap().iter().map(|home| home["agents"].as_u64().unwrap()).sum();
    assert_eq!(n, every);
    assert!(linked.is_sorted_by(|a, b| a.1 + a.2 >= b.1 + b.2));
    let main = seen.agent(MAIN);
    assert_eq!((main["agent"]["children"].as_u64(), &main["parent"]), (Some(3), &Value::Null));
    assert_eq!(main["agent"]["name"], "Spring at the ticket office");
    assert_eq!((&main["agent"]["model"], &main["agent"]["project"]), (&json!("claude-opus-5-6"), &json!("harbour")));
    assert_eq!(seen.agent(GULL)["agent"]["model"], "gemini-4-helium");
    assert_eq!(seen.agent(GULL)["agent"]["prompt"], "Keep the gulls off the roof");
    assert_eq!(seen.agent(READER)["agent"]["name"], "Rule reader");
    assert_eq!(seen.agent(REFUNDS)["agent"]["model"], "gpt-6.3-astra");

    // Each app marks a failure in its own way.
    let failed = seen.calls(CallsAsked { hide: "answered,unanswered".into(), ..Default::default() });
    let mut failed: Vec<[&str; 3]> = failed["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| ["app", "name", "outcome"].map(|name| call[name].as_str().unwrap()))
        .collect();
    failed.sort();
    assert_eq!(failed, [["antigravity", "recall", "failed"], ["claude", "claim", "refused"], ["codex", "recall", "failed"]]);
    let gulls = seen.calls(CallsAsked { q: "gulls moved".into(), ..Default::default() });
    assert_eq!(
        (&gulls["total"], &gulls["calls"][0]["answer"]),
        (&json!(1), &json!("calling \"tools/call\": Tabula could not be reached."))
    );
}

#[test]
fn a_call_is_found_again_by_the_line_it_stands_in() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let seen = look(&folder, &harbour, None);
    for call in seen.calls(CallsAsked::default())["calls"].as_array().unwrap() {
        let (agent, line, name) =
            (call["agent"].as_str().unwrap(), call["line"].as_i64().unwrap(), call["name"].as_str().unwrap());
        assert_eq!(ask::call_at(&seen.index, agent, line).unwrap()["n"], call["n"]);
        if call["app"] != "antigravity" {
            let text = std::fs::read_to_string(call["file"].as_str().unwrap()).unwrap();
            assert!(text.lines().nth(line as usize - 1).unwrap().contains(name), "{agent}:{line}");
        }
    }
}

#[test]
fn what_was_read_in_two_parts_is_the_same_as_in_one() {
    let now = when::now();
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, now, &ALL);
    let files: Vec<PathBuf> =
        all_of(&harbour.user).into_keys().filter(|file| file.extension().is_some_and(|end| end == "jsonl")).collect();
    let texts: Vec<String> = files.iter().map(|file| std::fs::read_to_string(file).unwrap()).collect();
    for part in [0.2, 0.45, 0.7, 0.9] {
        // Cut in the middle of a line, as a program that is just writing leaves it.
        for (file, text) in files.iter().zip(&texts) {
            std::fs::write(file, &text.as_bytes()[..(text.len() as f64 * part) as usize]).unwrap();
        }
        look(&folder, &harbour, None);
    }
    for (file, text) in files.iter().zip(&texts) {
        std::fs::write(file, text).unwrap();
    }

    // A title can precede the first message. The title alone is no conversation.
    let parent = harbour.user.join(".claude/projects/harbour/deliveries.jsonl");
    let title = json!({"type":"custom-title", "customTitle":"The ticket office is ready"});
    std::fs::write(&parent, format!("{title}\n")).unwrap();
    let early = look(&folder, &harbour, None);
    assert!(!early.index.read(|c| c.prepare("SELECT 1 FROM agent WHERE id='deliveries'")?.exists([])).unwrap());
    drop(early);

    // A queue entry and an attachment can each arrive alone, after the last message.
    let note = |id| format!("<task-notification>\n<task-id>{id}</task-id>\n</task-notification>");
    let first = json!({"type":"user", "timestamp":iso(now - 1), "message":{"role":"user", "content":note(SIGNS)}});
    let queued = json!({"type":"queue-operation", "timestamp":iso(now), "content":note(FARES)});
    let attached = json!({"type":"attachment", "timestamp":iso(now), "rendered":note(SIGNS)});
    let text = format!("{title}\n{first}\n{queued}\n{attached}\n");
    for end in [text.find(FARES).unwrap(), text.rfind(SIGNS).unwrap(), text.len() - 1] {
        std::fs::write(&parent, &text[..end]).unwrap();
        look(&folder, &harbour, None);
    }
    std::fs::write(&parent, text).unwrap();
    let parts = look(&folder, &harbour, None);

    // Read the same files into a fresh index so even the paths and stamps can be compared.
    let whole = Folder::new();
    let once = look(&whole, &harbour, None);
    let table = |seen: &Seen, sql: &str| -> Vec<Vec<rusqlite::types::Value>> {
        seen.index
            .read(|c| {
                let mut all = c.prepare(sql)?;
                let count = all.column_count();
                all.query_map([], |r| (0..count).map(|n| r.get(n)).collect())?.collect()
            })
            .unwrap()
    };
    assert_eq!(table(&once, "SELECT at FROM handed WHERE child LIKE 'deliveries/%'"), [vec![now.into()], vec![now.into()]]);
    for sql in [
        "SELECT * FROM handed ORDER BY child",
        "SELECT * FROM spawn ORDER BY id",
        "SELECT * FROM launch ORDER BY id",
        "SELECT * FROM told ORDER BY child, agent",
        "SELECT id, agent, app, model, tool, name, at, took, state, args, answer, line FROM call ORDER BY id",
        "SELECT * FROM words ORDER BY args, answer",
        // As for calls, the order of insertion can differ between the two indexes.
        "SELECT id, app, account, sub, parent, name, role, model, cwd, project, prompt, latest, started, updated,
                turn, file, last_line, turned, scripted, name_source FROM agent ORDER BY id",
        "SELECT * FROM file ORDER BY path",
        "SELECT * FROM used ORDER BY at, agent, model, label",
        "SELECT * FROM counted ORDER BY id",
        "SELECT * FROM allowance ORDER BY app, account, name, minutes",
    ] {
        assert_eq!(table(&once, sql), table(&parts, sql), "{sql}");
    }
}

#[test]
fn only_an_outstanding_request_asks_the_user() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let mut seen = look(&folder, &harbour, None);
    for id in [MAIN, REFUNDS] {
        seen.living.agents.insert(id.into(), Told::Known { state: State::Running, why: "At work".into() });
    }
    let append = |id: &str, line: Value| {
        use std::io::Write;
        let path = PathBuf::from(seen.agent(id)["agent"]["file"].as_str().unwrap());
        let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(file, "{line}").unwrap();
        scan::pass(&seen.index, &seen.homes, &folder.0.join("data/copies"), &Progress::default(), Which::These(&[path])).unwrap();
        seen.agent(id)["agent"].clone()
    };
    let at = iso(harbour.now);
    let input = json!({"questions":[{"question":"Which pier?"},{"question":"When?"}]});
    let said = |part: Value, stop: &str| {
        json!({"type":"assistant","timestamp":at,"message":{
            "id":format!("msg_{}", part["name"].as_str().unwrap_or("end")),"role":"assistant","content":[part],"stop_reason":stop
        }})
    };
    let ask = |name: &str, id: &str| said(json!({"type":"tool_use","id":id,"name":name,"input":input}), "tool_use");
    assert!(append(MAIN, ask("mcp__tabula__recall", "memory"))["doing"][0]["questions"].is_null());
    let agent = append(MAIN, ask("AskUserQuestion", "pier"));
    assert_eq!(agent["doing"][0]["questions"], json!(["Which pier?", "When?"]));
    let answered = json!({"type":"user","timestamp":at,"message":{"role":"user",
        "content":[{"type":"tool_result","tool_use_id":"pier","content":"North, tomorrow"}]}});
    assert_eq!(append(MAIN, answered)["doing"], json!([]));
    let done = append(MAIN, said(json!({"type":"text","text":"Done.\nThe sign reads Where to?\n "}), "end_turn"));
    assert_eq!(done["last_line"], "The sign reads Where to?");
    assert_eq!(done["turn"], "done");
    assert_ne!(done["latest"], done["last_line"]);
    assert_eq!(done["turned"], when::parse(&at).unwrap());
    assert_eq!(done["scripted"], false);
    let mut scripted = said(json!({"type":"text","text":"Done."}), "end_turn");
    scripted["entrypoint"] = json!("sdk-cli");
    assert_eq!(append(MAIN, scripted)["scripted"], true);

    let call = json!({"type":"function_call","call_id":"pier","name":"request_user_input","arguments":input.to_string()});
    let agent = append(REFUNDS, json!({"type":"response_item","timestamp":at,"payload":call}));
    assert_eq!(agent["doing"].as_array().unwrap().last().unwrap()["questions"], json!(["Which pier?", "When?"]));
    let event = |payload: Value| json!({"type":"event_msg","timestamp":at,"payload":payload});
    let done = append(REFUNDS, event(json!({"type":"task_complete","last_agent_message":"Finished.\nRefund issued."})));
    assert_eq!(done["last_line"], "Refund issued.");
    assert_eq!(done["turned"], when::parse(&at).unwrap());
    assert_eq!(done["doing"], json!([]));
    assert!(append(REFUNDS, event(json!({"type":"task_started"})))["last_line"].is_null());
}

#[test]
fn a_file_that_grew_is_read_alone_and_says_what_it_changed() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let seen = look(&folder, &harbour, None);
    let read = |files: &[PathBuf]| {
        scan::pass(&seen.index, &seen.homes, &folder.0.join("data/copies"), &Progress::default(), Which::These(files)).unwrap()
    };
    let file = |id: &str| {
        all_of(&harbour.user).into_keys().find(|file| file.to_string_lossy().contains(&format!("{id}.jsonl"))).unwrap()
    };
    let main = file(MAIN);
    assert_eq!(read(std::slice::from_ref(&main)).files, 0, "nothing was added");
    let add = |file: &Path, lines: &[Value]| {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().append(true).open(file).unwrap();
        lines.iter().for_each(|line| writeln!(file, "{line}").unwrap());
    };
    let at = iso(harbour.now);
    let asked = |id: &str, name: &str| json!({"type": "assistant", "timestamp": at, "message": {"id": format!("msg_{id}"), "role": "assistant", "content": [{"type": "tool_use", "id": id, "name": name, "input": {"id": "p-5tb8e"}}]}});
    let answered = |id: &str| json!({"type": "user", "timestamp": at, "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": id, "content": "Done."}]}});
    add(&main, &[asked("toolu_x1", "mcp__pensum__claim")]);
    let found = read(std::slice::from_ref(&main));
    assert_eq!((found.files, found.calls, found.wrote.len()), (1, true, 0), "it has no answer yet");
    add(&main, &[answered("toolu_x1"), asked("toolu_x2", "mcp__tabula__read"), answered("toolu_x2")]);
    assert_eq!(
        read(&[main.clone(), folder.0.join("home/.claude/settings.json")]).wrote,
        ["pensum"],
        "a call that only reads changes nothing"
    );
    assert_eq!(seen.total("claude"), 9);
}

#[test]
fn a_share_finds_new_folders_and_follows_appends_without_walking_again() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let seen = look(&folder, &harbour, None);
    let mut share = praetorium::eyes::Share::default();
    let first = share.first(&seen.index, &seen.homes).unwrap();
    for file in seen.index.marks().unwrap().keys() {
        assert!(first.contains(&PathBuf::from(file)), "missed {file}");
    }
    let path = harbour.user.join(".claude/projects/new").join(format!("{GULL}1.jsonl"));
    let sub = path.with_extension("").join("subagents/deeper/agent-deck.jsonl");
    let day = harbour.user.join(".codex/sessions/2027/01/01/new.jsonl");
    let read = |paths: &[PathBuf]| {
        scan::pass(&seen.index, &seen.homes, &folder.0.join("copies"), &Progress::default(), Which::These(paths)).unwrap()
    };
    std::thread::sleep(std::time::Duration::from_millis(20));
    for p in [&path, &sub, &day] {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "").unwrap();
    }
    let next = share.poll(&seen.index, &seen.homes, &Living::default(), true).unwrap();
    assert!(next.contains(&path) && next.contains(&sub) && next.contains(&day));
    assert_eq!(read(&next).files, 3);
    let line = json!({"type":"assistant","timestamp":iso(when::now()),"message":{"role":"assistant","id":"msg_tide","content":[{"type":"tool_use","id":"tide","name":"mcp__pensum__read","input":{}}]}});
    std::fs::write(&path, format!("{line}\n")).unwrap();
    assert!(read(&share.poll(&seen.index, &seen.homes, &Living::default(), false).unwrap()).calls);
    assert!(share.poll(&seen.index, &seen.homes, &Living::default(), false).unwrap().contains(&path));
}

/// An agent in a long step writes nothing for an hour, and then goes on. On a share that tells of no change its record is
/// looked at on every turn all the same, with those of its subagents that are still at work.
#[test]
fn a_share_follows_whoever_works_however_long_the_silence() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let seen = look(&folder, &harbour, None);
    let mut share = praetorium::eyes::Share::default();
    share.first(&seen.index, &seen.homes).unwrap();
    let sub = format!("{MAIN}/a1ongs1ence");
    let (main, below): (String, String) = seen
        .index
        .write(|c| {
            c.execute("INSERT INTO agent(id, app, account, sub, turn, file) SELECT ?1, app, account, 1, 'open', 'below.jsonl' FROM agent WHERE id = ?2", [&sub, MAIN])?;
            c.execute("UPDATE agent SET updated = ?1", [when::now() - 3_600_000])?;
            let file = |id: &str| c.query_row("SELECT file FROM agent WHERE id = ?1", [id], |r| r.get(0));
            Ok((file(MAIN)?, file(&sub)?))
        })
        .unwrap();
    let told = Told::Known { state: State::Unknown, why: String::new() };
    let living = Living { agents: [(MAIN.to_string(), told)].into(), ..Living::default() };
    let turns = seen.index.marks().unwrap().len().div_ceil(4) + 1;
    let mut looked = |living: &Living| {
        let all: Vec<_> = (0..turns).map(|_| share.poll(&seen.index, &seen.homes, living, false).unwrap()).collect();
        [&main, &below].map(|file| all.iter().filter(|files| files.contains(&PathBuf::from(file))).count())
    };
    assert!(looked(&Living::default())[0] < turns, "a record of nobody at work waits for its turn");
    assert_eq!(looked(&living), [turns, turns]);
}

#[cfg(windows)]
#[test]
fn a_rollback_cannot_serve_an_index_windows_wont_let_it_replace() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

    let folder = Folder::new();
    let file = folder.0.join("index.db");
    let index = Index::open(&folder.0).unwrap();
    let version = |c: &rusqlite::Connection| c.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0));
    let expected = index.read(version).unwrap();
    index
        .write(|c| {
            c.execute_batch("ALTER TABLE file ADD COLUMN newer INTEGER")?;
            c.pragma_update(None, "user_version", expected + 1)
        })
        .unwrap();
    drop(index);

    let held = std::fs::File::options().read(true).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE).open(&file).unwrap();
    let open = || Office::open(folder.0.join("home"), folder.0.clone());
    let why = open().err().expect("served an incompatible index");
    assert!(why.contains("index.db") && why.contains("replace"), "{why}");
    drop(held);

    let office = open().unwrap();
    assert!(office.progress.first.load(Ordering::Relaxed));
    assert_eq!(office.index.read(version).unwrap(), expected);
    office.index.write(|c| praetorium::index::put_mark(c, "new", &Default::default())).unwrap();
}

#[test]
fn only_a_new_or_rebuilt_index_announces_the_first_reading() {
    use std::time::{Duration, Instant};
    // Each start gets its own process, as it would after an upgrade.
    if let Some(root) = std::env::var_os("PRAETORIUM_TEST_START") {
        let root = PathBuf::from(root);
        let office = Office::open(root.join("home"), root.join("data")).unwrap();
        office.start(Some(vec![]));
        let since = Instant::now();
        while office.ready.load(Ordering::Relaxed) == 0 {
            assert!(since.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(office.wrong.read().unwrap().is_empty());
        return;
    }
    let folder = Folder::new();
    let data = folder.0.join("data");
    let home = folder.0.join("home/.codex");
    std::fs::create_dir_all(home.join("sessions")).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("settings.toml"), format!("find = false\ncodex = ['{}']\n", home.display())).unwrap();
    let start = |total: Option<usize>| {
        let result = child(&std::env::current_exe().unwrap())
            .args(["--exact", "only_a_new_or_rebuilt_index_announces_the_first_reading", "--nocapture"])
            .env("PRAETORIUM_TEST_START", &folder.0)
            .output()
            .unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let log = String::from_utf8(result.stdout).unwrap();
        let first = total.is_some();
        assert_eq!(log.contains("a few minutes"), first, "{log}");
        assert_eq!(log.contains("open the address now"), first, "{log}");
        assert_eq!(log.contains("Finished reading"), first, "{log}");
        assert_eq!(log.contains(" of "), first, "{log}");
        if let Some(n) = total {
            assert!(log.contains(&format!("0 of {n}")), "{log}");
        }
    };
    std::fs::write(home.join(format!("sessions/{MAIN}.jsonl")), "{}\n").unwrap();
    start(Some(1));
    std::fs::write(home.join(format!("sessions/{NIGHT}.jsonl")), "{}\n").unwrap();
    start(None);
    Index::open(&data).unwrap().write(|c| c.execute_batch("PRAGMA user_version = 7")).unwrap();
    start(Some(2));
    start(None);
}

#[test]
fn a_watched_share_announces_a_new_conversation_its_folder_a_call_and_changed_code() {
    use std::io::Write;
    use std::time::{Duration, Instant};
    // The child has its own environment and takes the background threads with it when it exits.
    let Some(root) = std::env::var_os("PRAETORIUM_TEST_SHARE") else {
        let folder = Folder::new();
        let status = child(&std::env::current_exe().unwrap())
            .args(["--exact", "a_watched_share_announces_a_new_conversation_its_folder_a_call_and_changed_code", "--nocapture"])
            .env("PRAETORIUM_TEST_SHARE", folder.0.as_os_str())
            .env("PRAETORIUM_CONTAINER", "windows")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    };
    let root = PathBuf::from(root);
    let user = root.join("home");
    let data = root.join("data");
    let home = user.join(".claude");
    let folder = home.join("projects/pier");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    let settings = format!("find = false\nclaude = ['{}']\n", home.display());
    std::fs::write(data.join("settings.toml"), settings).unwrap();
    let office = Office::open(user, data).unwrap();
    office.watchers.store(1, Ordering::Relaxed);
    office.start(Some(vec![]));
    let wait = |what: &str, seconds, seen: &mut dyn FnMut() -> bool| {
        let begin = Instant::now();
        while !seen() {
            assert!(begin.elapsed() < Duration::from_secs(seconds), "{what}");
            std::thread::sleep(Duration::from_millis(50));
        }
        println!("{what} after {} ms", begin.elapsed().as_millis());
    };
    wait("ready", 10, &mut || office.ready.load(Ordering::Relaxed) != 0);
    let mut news = office.news.subscribe();
    let mut file = std::fs::File::create(folder.join(format!("{MAIN}.jsonl"))).unwrap();
    let first =
        json!({"type":"user","cwd":root,"timestamp":iso(when::now()),"message":{"role":"user","content":"When is the ferry?"}});
    writeln!(file, "{first}").unwrap();
    wait("new conversation", 11, &mut || {
        office.index.read(|c| c.query_row("SELECT count(*) FROM agent", [], |r| r.get::<_, i64>(0))).unwrap() == 1
    });
    wait("its folder", 11, &mut || news.try_recv().ok().as_deref() == Some("roots"));
    let call = json!({"type":"assistant","timestamp":iso(when::now()),"message":{"role":"assistant","content":[{"type":"tool_use","id":"ferry","name":"mcp__pensum__read","input":{}}]}});
    writeln!(file, "{call}").unwrap();
    wait("call", 5, &mut || news.try_recv().ok().as_deref() == Some("calls"));
    // A page that shows code was answered with the file as it was a moment before.
    let (asked, code) = (std::time::SystemTime::now(), root.join("pier.rs"));
    std::fs::File::create(&code).unwrap().set_modified(asked).unwrap();
    office.show_code(vec![code], asked);
    wait("code that changed while it was searched", 5, &mut || news.try_recv().ok().as_deref() == Some("code"));
}

#[test]
fn one_app_alone_or_none_at_all() {
    for (parts, agents, calls) in [
        (&[Part::Claude, Part::ClaudeNight][..], 5, 7),
        (&[Part::Codex][..], 3, 3),
        (&[Part::Antigravity][..], 2, 3),
        (&[][..], 0, 0),
    ] {
        let folder = Folder::new();
        let harbour = Harbour::make(&folder.0, when::now(), parts);
        let seen = look(&folder, &harbour, None);
        assert_eq!(seen.agents()["total"], agents);
        assert_eq!(seen.calls(CallsAsked::default())["total"], calls);
        if parts == [Part::Codex] {
            // Its main is known only by an id that no home here has: the agent stands alone and nothing breaks.
            assert_eq!(seen.agent(REFUNDS)["agent"]["parent"], Value::Null);
        }
    }
}

#[test]
fn each_app_can_head_its_own_tree() {
    for (part, main, child) in
        [(Part::Claude, MAIN, sub(FARES)), (Part::Codex, REFUNDS, READER.into()), (Part::Antigravity, GULL, TERN.into())]
    {
        let folder = Folder::new();
        let seen = look(&folder, &Harbour::make(&folder.0, when::now(), &[part]), None);
        assert_eq!(seen.agent(main)["agent"]["parent"], Value::Null);
        assert_eq!(seen.agent(&child)["agent"]["parent"], main);
    }
}

#[test]
fn antigravity_prefers_the_first_prompt_to_the_preview_in_either_order() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Antigravity]);
    let homes = homes::find(&harbour.user, &[], &Settings::default());
    let summary = homes[0].path.join("conversation_summaries.db");
    let conversation = homes[0].path.join(format!("conversations/{TERN}.db"));
    for files in [[&conversation, &summary], [&summary, &conversation]] {
        let data = Folder::new();
        let index = Index::open(&data.0).unwrap();
        let mut full = false;
        for file in files {
            let which = Which::These(std::slice::from_ref(file));
            let found = scan::pass(&index, &homes, &data.0.join("copies"), &Progress::default(), which).unwrap();
            assert!(found.wrong.is_empty(), "{:?}", found.wrong);
            full |= file == &conversation;
            let agent = ask::agent(&index, &Living::default(), TERN).unwrap();
            assert_eq!(agent["agent"]["prompt"], if full { "Keep the gulls off the roof" } else { "And the terns" });
        }
    }
}

#[test]
fn antigravity_can_open_a_turn_before_its_summary_has_a_date() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Antigravity]);
    let gemini = harbour.user.join(".gemini");
    let conversation = gemini.join(format!("antigravity-cli/conversations/{TERN}.db"));
    let summary = gemini.join("antigravity-cli/conversation_summaries.db");
    let other = gemini.join("antigravity/conversation_summaries.db");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::copy(&summary, &other).unwrap();
    rusqlite::Connection::open(&other)
        .unwrap()
        .execute_batch("UPDATE conversation_summaries SET status='IDLE', killed=0, last_modified_time='2025-01-01 00:00:00'")
        .unwrap();
    rusqlite::Connection::open(&summary)
        .unwrap()
        .execute_batch(
            "UPDATE conversation_summaries SET status='RUNNING', killed=0, last_modified_time='0001-01-01 00:00:00+00:00'",
        )
        .unwrap();
    let homes = homes::find(&harbour.user, &[], &Settings::default());
    for files in [
        vec![&conversation, &summary],
        vec![&conversation, &other, &summary],
        vec![&conversation, &summary, &other],
        vec![&other, &summary, &conversation],
        vec![&summary, &other, &conversation],
    ] {
        let data = Folder::new();
        let index = Index::open(&data.0).unwrap();
        for (n, &file) in files.iter().enumerate() {
            let which = Which::These(std::slice::from_ref(file));
            let found = scan::pass(&index, &homes, &data.0.join("copies"), &Progress::default(), which).unwrap();
            assert!(found.wrong.is_empty(), "{:?}", found.wrong);
            if n == 0 && file == &conversation {
                let first = ask::agent(&index, &Living::default(), TERN).unwrap();
                assert!(first["agent"]["started"].is_number());
                assert!(first["agent"]["updated"].is_null());
            }
        }
        let agent = ask::agent(&index, &Living::default(), TERN).unwrap();
        assert_eq!(agent["agent"]["turn"], "open", "{files:?}");
        assert_eq!(agent["agent"]["account"], "antigravity-cli");
    }
}

#[test]
fn antigravity_uses_the_newest_summary_in_either_order() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Antigravity]);
    let gemini = harbour.user.join(".gemini");
    let new = gemini.join("antigravity-cli/conversation_summaries.db");
    let old = gemini.join("antigravity/conversation_summaries.db");
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    rusqlite::Connection::open(&new).unwrap().execute_batch("UPDATE conversation_summaries SET status='RUNNING'").unwrap();
    std::fs::copy(&new, &old).unwrap();
    rusqlite::Connection::open(&old)
        .unwrap()
        .execute_batch(
            "UPDATE conversation_summaries SET status='IDLE', title='Old', agent_name='Other', preview='Old preview',
             workspace_uris='[\"file:///old\"]', parent_conversation_id='old-parent', last_modified_time='2025-01-01 00:00:00'",
        )
        .unwrap();
    let homes = homes::find(&harbour.user, &[], &Settings::default());
    let read = |files: &[&PathBuf]| {
        let data = Folder::new();
        let index = Index::open(&data.0).unwrap();
        for &file in files {
            let which = Which::These(std::slice::from_ref(file));
            let found = scan::pass(&index, &homes, &data.0.join("copies"), &Progress::default(), which).unwrap();
            assert!(found.wrong.is_empty(), "{:?}", found.wrong);
            index.parents().unwrap();
        }
        ask::agent(&index, &Living::default(), GULL).unwrap()["agent"].take()
    };
    let newest = read(&[&new]);
    assert_eq!(newest["turn"], "open");
    for files in [[&new, &old], [&old, &new]] {
        let agent = read(&files);
        assert_eq!(agent["turn"], "open");
        assert_eq!(agent, newest);
    }
}

#[test]
fn ended_agents_exclude_claude_sessions_that_never_had_a_message() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Claude]);
    let pid = std::process::id();
    let mut watch = Watch::new(Some(&[pid])).unwrap();
    harbour.runs(".claude", NIGHT, "Waiting", pid, "idle");
    harbour.runs(".claude", MAIN, "Sailing", pid, "busy");
    let mut seen = look(&folder, &harbour, Some(&mut watch));
    assert_eq!(seen.agent(NIGHT)["agent"]["state"], "idle");

    std::fs::remove_dir_all(harbour.user.join(".claude/sessions")).unwrap();
    seen.living = watch.living(&seen.index, &seen.homes).unwrap();
    let fresh = look(&Folder::new(), &harbour, None).agents();
    assert_eq!(seen.agent(MAIN)["agent"]["state"], "ended");
    assert_eq!(seen.agents()["total"], fresh["total"]);
    assert_eq!(seen.agents()["homes"], fresh["homes"]);
}

#[test]
fn deleting_the_last_agent_does_not_pass_its_check_to_a_new_one() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[]);
    let files = harbour.user.join(".claude/projects/harbour");
    std::fs::create_dir_all(&files).unwrap();
    let old = files.join(format!("{MAIN}.jsonl"));
    let line = json!({"type":"user","timestamp":iso(harbour.now),"message":{"role":"user","content":"New voyage"}});
    std::fs::write(&old, format!("{line}\n")).unwrap();
    let mut seen = look(&folder, &harbour, None);
    assert_eq!(seen.agents()["total"], 1);
    let scan = || scan::pass(&seen.index, &seen.homes, &folder.0.join("copies"), &Progress::default(), Which::All).unwrap();
    std::fs::remove_file(old).unwrap();
    scan();
    assert_eq!(seen.agents()["total"], 0);
    std::fs::write(files.join(format!("{NIGHT}.jsonl")), format!("{line}\n")).unwrap();
    scan();
    assert_eq!(seen.agent(NIGHT)["agent"]["state"], "unknown");
    assert_eq!(seen.agents()["total"], 0);
    seen.living = Watch::new(Some(&[])).unwrap().living(&seen.index, &seen.homes).unwrap();
    assert_eq!(seen.agents()["ended"][0]["id"], NIGHT);
}

#[test]
fn ended_agents_follow_removed_and_moved_records() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Claude]);
    let mut seen = look(&folder, &harbour, None);
    let files = harbour.user.join(".claude/projects/harbour");
    let from = files.join(format!("{MAIN}.jsonl"));
    let to = files.with_file_name("pier").join(from.file_name().unwrap());
    std::fs::create_dir(to.parent().unwrap()).unwrap();
    let scan = |which| scan::pass(&seen.index, &seen.homes, &folder.0.join("copies"), &Progress::default(), which).unwrap();
    std::fs::copy(&from, &to).unwrap();
    scan(Which::All);
    let indexed = || PathBuf::from(seen.agent(MAIN)["agent"]["file"].as_str().unwrap());
    let held = indexed();
    let other = if held == from { &to } else { &from };
    std::fs::remove_file(&held).unwrap();
    scan(Which::All);
    assert_eq!(&indexed(), other);
    std::fs::rename(other, &held).unwrap();
    scan(Which::All);
    assert_eq!(indexed(), held);
    let replacement = held.with_file_name(format!("{NIGHT}.jsonl"));
    let line = json!({"type":"user","timestamp":iso(harbour.now),"message":{"role":"user","content":"New voyage"}});
    std::fs::write(replacement, format!("{line}\n")).unwrap();
    let parent = "remembered";
    seen.index.write(|c| c.execute("INSERT INTO started_by VALUES(?1,?2)", [NIGHT, parent])).unwrap();
    assert!(!seen.index.parents().unwrap().contains_key(NIGHT));
    std::fs::remove_file(&held).unwrap();
    let files = praetorium::eyes::Share::default().first(&seen.index, &seen.homes).unwrap();
    scan(Which::These(&files));
    seen.living = Watch::new(Some(&[])).unwrap().living(&seen.index, &seen.homes).unwrap();
    let fresh = look(&Folder::new(), &harbour, None).agents();
    assert_eq!(seen.agent(NIGHT)["agent"]["parent"], parent);
    assert_eq!(seen.agents()["total"], fresh["total"]);
    assert_eq!(seen.agents()["homes"], fresh["homes"]);
}

#[test]
fn resumed_claude_takes_the_current_session_name_unless_explicitly_named() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Claude]);
    let pid = std::process::id();
    let mut watch = Watch::new(Some(&[pid])).unwrap();
    let id = "0a1b2c3d-0000-4000-8000-000000000044";
    let file = harbour.user.join(format!(".claude/projects/harbour/{id}.jsonl"));
    let first = json!({"type":"user","timestamp":iso(harbour.now),"message":{"role":"user","content":"Set sail"}});
    std::fs::write(&file, format!("{first}\n")).unwrap();
    let resume = |name: &str, watch: &mut Watch| {
        harbour.runs(".claude", id, name, pid, "idle");
        harbour.runs(".claude", MAIN, name, pid, "idle");
        let seen = look(&folder, &harbour, Some(watch));
        assert_eq!(seen.agent(MAIN)["agent"]["name"], "Spring at the ticket office");
        seen.agent(id)["agent"]["name"].clone()
    };
    assert_eq!(resume("North", &mut watch), "North");
    assert_eq!(resume("South", &mut watch), "South");

    use std::io::Write;
    let mut record = std::fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(record, "{}", json!({"type":"agent-name","agentName":"The ferry"})).unwrap();
    assert_eq!(resume("East", &mut watch), "The ferry");
    writeln!(record, "{}", json!({"type":"ai-title","aiTitle":"Automatic"})).unwrap();
    assert_eq!(resume("West", &mut watch), "The ferry");
}

#[test]
fn one_two_and_four_accounts_filter_separately() {
    for count in [1, 2, 4] {
        let folder = Folder::new();
        let harbour = Harbour::make(&folder.0, when::now(), &[]);
        for n in 1..=count {
            let projects = harbour.user.join(format!(".claude-{n}/projects/boats"));
            std::fs::create_dir_all(&projects).unwrap();
            let user = json!({"type":"user", "timestamp":iso(harbour.now), "message":{"role":"user","content":"Set sail"}});
            std::fs::write(projects.join(format!("0a1b2c3d-0000-4000-8000-{n:012}.jsonl")), format!("{user}\n")).unwrap();
        }
        let seen = look(&folder, &harbour, None);
        assert_eq!(seen.homes.len(), count);
        for home in &seen.homes {
            let asked = AgentsAsked { account: home.account.clone(), ..Default::default() };
            assert_eq!(ask::agents(&seen.index, &seen.living, &asked).unwrap()["total"], 1);
        }
    }
}

#[test]
fn accounts_with_the_same_folder_and_parent_filter_separately() {
    let folder = Folder::new();
    let mut settings = Settings { find: Some(false), ..Default::default() };
    for n in 1..=4 {
        let home = folder.0.join(format!("{n}/home/.codex"));
        let sessions = home.join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        let record = json!({"type":"session_meta", "timestamp":iso(when::now()), "payload":{}});
        std::fs::write(sessions.join(format!("0a1b2c3d-0000-4000-8000-{n:012}.jsonl")), format!("{record}\n")).unwrap();
        settings.codex.push(home);
    }
    let homes = homes::find(&folder.0, &[], &settings);
    assert_eq!(homes.len(), 4);
    // An existing index grouped three accounts under the same name. The files themselves have not changed.
    let index = Index::open(&folder.0).unwrap();
    let mut old = homes.clone();
    for home in &mut old[1..] {
        home.account = "codex in home".into();
    }
    scan::pass(&index, &old, &folder.0, &Progress::default(), Which::All).unwrap();
    index.write(|c| c.execute_batch("PRAGMA user_version = 6")).unwrap();
    drop(index);
    let index = Index::open(&folder.0).unwrap();
    scan::pass(&index, &homes, &folder.0, &Progress::default(), Which::All).unwrap();
    let living = Watch::new(Some(&[])).unwrap().living(&index, &homes).unwrap();
    for home in &homes {
        let asked = AgentsAsked { account: home.account.clone(), ..Default::default() };
        assert_eq!(ask::agents(&index, &living, &asked).unwrap()["total"], 1);
    }
}

#[test]
fn code_can_be_found_where_an_agent_worked_without_git() {
    let folder = Folder::new();
    let user = folder.0.join("home");
    let data = folder.0.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("settings.toml"), "find = false\n").unwrap();
    let office = Office::open(user, data).unwrap();
    let project = std::env::temp_dir().join(format!("港 船-{}", std::process::id()));
    std::fs::create_dir(&project).unwrap();
    let file = project.join("fare.rs");
    std::fs::write(&file, "fn fare() {}").unwrap();
    office
        .index
        .write(|c| {
            c.execute("INSERT INTO agent(id, app, account, cwd) VALUES ('one','codex','dock',?1)", [project.to_string_lossy()])?;
            Ok(())
        })
        .unwrap();
    // Some builders place even their temporary files within a checkout.
    let expected = scan::root_of(&project).unwrap_or_else(|| project.clone());
    let roots = office.roots();
    if expected == project {
        assert_eq!(spoken::files(&office, "fare.rs", None, "").unwrap().len(), 1);
    }
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(project).unwrap();
    assert_eq!(roots, [expected]);
}

#[test]
fn older_summaries_and_a_damaged_conversation_do_not_hide_other_work() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Codex]);
    let home = harbour.user.join(".gemini/antigravity");
    std::fs::create_dir_all(home.join("conversations")).unwrap();
    let db = rusqlite::Connection::open(home.join("conversation_summaries.db")).unwrap();
    db.execute_batch("CREATE TABLE conversation_summaries(conversation_id TEXT, title TEXT, workspace_uris TEXT)").unwrap();
    db.execute("INSERT INTO conversation_summaries VALUES (?1, 'Old boats', ?2)", [GULL, r#"["file:///R:/%E6%B8%AF%20boats"]"#])
        .unwrap();
    drop(db);
    std::fs::write(home.join("conversations/broken.db"), "incomplete").unwrap();
    let data = folder.0.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let index = Index::open(&data).unwrap();
    let homes = homes::find(&harbour.user, &[], &Settings::default());
    let found = scan::pass(&index, &homes, &data.join("copies"), &Progress::default(), Which::All).unwrap();
    assert_eq!(found.wrong.len(), 1);
    assert!(found.wrong[0].contains("broken.db"));
    let seen = Seen { index, homes, living: Living::default() };
    assert_eq!(seen.agent(GULL)["agent"]["project"], "港 boats");
    assert_eq!(seen.total("codex"), 3);
}

#[test]
#[ignore = "large index, run separately"]
fn ten_thousand_agents_are_paged() {
    let folder = Folder::new();
    let seen = look(&folder, &Harbour::make(&folder.0, when::now(), &[]), None);
    assert_eq!(seen.agents()["total"], 0);
    seen.index
        .write(|c| {
            c.execute_batch(
                "WITH RECURSIVE ids(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM ids WHERE n < 10000)
                 INSERT INTO agent(id, app, account, started, updated) SELECT n,'codex','dock',n,n FROM ids",
            )
        })
        .unwrap();
    let last = AgentsAsked { offset: 9900, ..Default::default() };
    let living = Watch::new(Some(&[])).unwrap().living(&seen.index, &seen.homes).unwrap();
    let page = ask::agents(&seen.index, &living, &last).unwrap();
    assert_eq!(page["total"], 10000);
    assert_eq!(page["ended"][99]["id"], "1");
}

/// Another program that holds a file open until told to close it, then lives until its input ends.
#[test]
#[ignore = "started by another test"]
fn holds_a_file_open() {
    let file = std::env::var_os("HELD").map(|file| std::fs::File::open(file).unwrap());
    println!("holding");
    if std::io::stdin().read_line(&mut String::new()).unwrap() != 0 {
        drop(file);
        println!("closed");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
}

#[test]
fn a_held_antigravity_conversation_shows_its_current_turn_between_program_checks() {
    use std::io::BufRead;
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Antigravity]);
    let home = harbour.user.join(".gemini/antigravity-cli");
    let db = rusqlite::Connection::open(home.join("conversation_summaries.db")).unwrap();
    db.execute_batch("UPDATE conversation_summaries SET status='IDLE', killed=0").unwrap();
    let lock = home.join(format!("conversations/{TERN}.db-shm"));
    std::fs::write(&lock, []).unwrap();
    let mut program = child(&std::env::current_exe().unwrap())
        .args(["--exact", "holds_a_file_open", "--ignored", "--nocapture"])
        .env("HELD", &lock)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = std::io::BufReader::new(program.stdout.take().unwrap()).lines();
    while !said.next().unwrap().unwrap().contains("holding") {}
    let mut watch = Watch::new(Some(&[program.id()])).unwrap();
    let mut seen = look(&folder, &harbour, Some(&mut watch));
    assert_eq!(seen.agent(TERN)["agent"]["state"], "idle");
    for (status, turn, state) in [("RUNNING", "open", "running"), ("IDLE", "done", "idle")] {
        db.execute("UPDATE conversation_summaries SET status=?1", [status]).unwrap();
        let found = scan::pass(&seen.index, &seen.homes, &folder.0.join("copies"), &Progress::default(), Which::All).unwrap();
        assert!(found.wrong.is_empty(), "{:?}", found.wrong);
        let agent = seen.agent(TERN)["agent"].take();
        assert_eq!(agent["turn"], turn);
        assert_eq!(agent["state"], state);
        let list = seen.agents();
        let row = list["live"].as_array().unwrap().iter().find(|a| a["id"] == TERN).unwrap();
        assert_eq!(row["state"], state);
        let claims = ask::claims(&seen.index, &seen.living, &[("a-task".into(), Some(TERN.into()))]).unwrap();
        assert_eq!(claims[0]["state"], state);
        seen.living = watch.living(&seen.index, &seen.homes).unwrap();
    }
    drop(program.stdin.take());
    program.wait().unwrap();
}

#[test]
fn an_open_antigravity_turn_with_no_known_holder() {
    use std::io::BufRead;
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Antigravity]);
    let home = harbour.user.join(".gemini/antigravity-cli");
    let db = rusqlite::Connection::open(home.join("conversation_summaries.db")).unwrap();
    // The test helper has the CLI's name, but never opens either conversation.
    let exe = folder.0.join(format!("agy{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
    let mut program = child(&exe)
        .args(["--exact", "holds_a_file_open", "--ignored", "--nocapture"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = std::io::BufReader::new(program.stdout.take().unwrap()).lines();
    while !said.next().unwrap().unwrap().contains("holding") {}
    db.execute_batch("UPDATE conversation_summaries SET status='CASCADE_RUN_STATUS_RUNNING', killed=0").unwrap();
    db.execute(
        "UPDATE conversation_summaries SET last_modified_time=?1 WHERE conversation_id=?2",
        [iso(when::now()), GULL.into()],
    )
    .unwrap();
    let mut watch = Watch::new(Some(&[program.id()])).unwrap();
    let seen = look(&folder, &harbour, Some(&mut watch));
    drop(program.stdin.take());
    program.wait().unwrap();
    // The earlier, interrupted turn predates every possible owner.
    assert_eq!(seen.agent(TERN)["agent"]["state"], "ended");
    assert_eq!(seen.agent(GULL)["agent"]["state"], "unknown");
    assert_eq!(look(&folder, &harbour, Some(&mut watch)).agent(GULL)["agent"]["state"], "ended");
}

#[test]
fn antigravity_lets_go_of_the_database_while_a_command_runs() {
    use std::io::{BufRead, Write};
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Antigravity]);
    let home = harbour.user.join(".gemini/antigravity-cli");
    let db = rusqlite::Connection::open(home.join("conversation_summaries.db")).unwrap();
    db.execute_batch(
        "ALTER TABLE conversation_summaries ADD COLUMN not_fully_idle INTEGER;
        UPDATE conversation_summaries SET status='CASCADE_RUN_STATUS_IDLE', not_fully_idle=1, killed=0;
        UPDATE conversation_summaries SET last_modified_time='0001-01-01 00:00:00+00:00',
        status='CASCADE_RUN_STATUS_RUNNING' WHERE parent_conversation_id IS NOT NULL",
    )
    .unwrap();
    let lock = home.join(format!("conversations/{TERN}.db-shm"));
    std::fs::write(&lock, []).unwrap();
    let mut program = child(&std::env::current_exe().unwrap())
        .args(["--exact", "holds_a_file_open", "--ignored", "--nocapture"])
        .env("HELD", &lock)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = std::io::BufReader::new(program.stdout.take().unwrap()).lines();
    while !said.next().unwrap().unwrap().contains("holding") {}
    let mut watch = Watch::new(Some(&[program.id()])).unwrap();
    let states = |watch: &mut Watch| {
        let seen = look(&folder, &harbour, Some(watch));
        [GULL, TERN].map(|id| seen.agent(id)["agent"]["state"].clone())
    };
    assert_eq!(states(&mut watch), ["running", "running"]);
    db.execute_batch("UPDATE conversation_summaries SET status='CASCADE_RUN_STATUS_IDLE'").unwrap();
    writeln!(program.stdin.as_mut().unwrap()).unwrap();
    assert_eq!(said.next().unwrap().unwrap(), "closed");
    std::fs::remove_file(lock).unwrap();
    assert_eq!(states(&mut watch), ["running", "running"]);
    // Praetorium restarts while the same program thinks, with no database open or command running.
    let mut watch = Watch::new(Some(&[program.id()])).unwrap();
    assert_eq!(states(&mut watch), ["running", "running"]);
    // Rebuilding the index keeps the observation, but a different program with the same PID cannot inherit it.
    let data = folder.0.join("data");
    rusqlite::Connection::open(data.join("index.db")).unwrap().execute_batch("PRAGMA user_version=1").unwrap();
    let mut watch = Watch::new(Some(&[program.id()])).unwrap();
    assert_eq!(states(&mut watch), ["running", "running"]);
    let accounts = rusqlite::Connection::open(data.join("accounts.db")).unwrap();
    accounts.execute("UPDATE antigravity SET started=started-1", []).unwrap();
    assert_eq!(states(&mut watch), ["ended", "ended"]);
    accounts.execute("UPDATE antigravity SET started=started+1", []).unwrap();
    assert_eq!(states(&mut watch), ["running", "running"]);
    // An interrupted agent can leave an open turn in its summary.
    drop(program.stdin.take());
    program.wait().unwrap();
    assert_eq!(states(&mut watch), ["ended", "ended"]);

    // A fresh watcher has seen no holder. The command Antigravity started names its conversation.
    let mut command = child(&std::env::current_exe().unwrap())
        .args(["--exact", "holds_a_file_open", "--ignored", "--nocapture"])
        .env("ANTIGRAVITY_CONVERSATION_ID", TERN)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = std::io::BufReader::new(command.stdout.take().unwrap()).lines();
    while !said.next().unwrap().unwrap().contains("holding") {}
    let mut watch = Watch::new(Some(&[command.id()])).unwrap();
    assert_eq!(states(&mut watch), ["running", "running"]);
    db.execute_batch("UPDATE conversation_summaries SET not_fully_idle=0").unwrap();
    assert_eq!(states(&mut watch), ["ended", "ended"]);
    assert_eq!(accounts.query_row("SELECT count(*) FROM antigravity", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    drop(command.stdin.take());
    command.wait().unwrap();
}

#[test]
fn new_agents_have_not_ended_before_the_first_look_at_them() {
    let folder = Folder::new();
    let mut watch = Watch::new(Some(&[std::process::id()])).unwrap();
    let empty = Harbour::make(&folder.0, when::now(), &[]);
    let mut seen = look(&folder, &empty, Some(&mut watch));
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    harbour.runs(".claude", MAIN, "Tickets", std::process::id(), "busy");
    let homes = homes::find(&harbour.user, &[], &Settings::default());
    let found = scan::pass(&seen.index, &homes, &folder.0.join("copies"), &Progress::default(), Which::All).unwrap();
    assert!(found.wrong.is_empty());

    let list = seen.agents();
    assert_eq!(list["total"], 0);
    assert_eq!(list["live"], json!([]));
    assert_eq!(list["ended"], json!([]));
    let ranked = AgentsAsked { most: "links".into(), ..Default::default() };
    let all = ask::agents(&seen.index, &seen.living, &ranked).unwrap();
    assert!(all["ended"].as_array().unwrap().iter().all(|a| a["state"] == "unknown" && a["ended"] == 0));
    for id in [GULL, MAIN, REFUNDS] {
        assert_eq!(seen.agent(id)["agent"]["state"], "unknown");
        assert_eq!(ask::find_agents(&seen.index, &seen.living, id).unwrap()[0].state, State::Unknown);
        let claims = ask::claims(&seen.index, &seen.living, &[("a-task".into(), Some(id.into()))]).unwrap();
        assert_eq!(claims[0]["state"], "unknown");
    }

    seen.living = watch.living(&seen.index, &homes).unwrap();
    assert_eq!(seen.agent(MAIN)["agent"]["state"], "running");
    assert_eq!(seen.agent(REFUNDS)["agent"]["turn"], "open");
    assert_eq!(seen.agent(REFUNDS)["agent"]["state"], "ended");
    assert_eq!(seen.agent(GULL)["agent"]["state"], "ended");
}

#[test]
fn a_running_an_idle_and_an_ended_agent() {
    use std::io::BufRead;
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    harbour.runs(".claude", MAIN, "Spring at the ticket office", std::process::id(), "busy");
    harbour.runs(".claude-night", NIGHT, "Night", std::process::id(), "idle");
    // A program that has ended leaves its file behind now and then.
    harbour.runs(".claude", HELPED, "Gone", u32::MAX - 7, "busy");
    let file = all_of(&harbour.user).into_keys().find(|file| file.to_string_lossy().contains(REFUNDS)).unwrap();
    // A live Codex outside the first look has a home of its own. The second look includes it.
    let program = folder.0.join(format!("codex-holder{}", std::env::consts::EXE_SUFFIX));
    // On Linux by another program: whatever test starts something while this one writes the copy would hand it on open for
    // writing, and such a file can't be started ("Text file busy").
    if cfg!(windows) {
        std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
    } else {
        assert!(child(Path::new("cp")).arg(std::env::current_exe().unwrap()).arg(&program).status().unwrap().success());
    }
    let other = folder.0.join("another");
    std::fs::create_dir_all(other.join("sessions")).unwrap();
    let mut holder = child(&program)
        .args(["--exact", "holds_a_file_open", "--ignored", "--nocapture"])
        .env("HELD", &file)
        .env("CODEX_HOME", &other)
        .env("CLAUDE_CODE_SESSION_ID", NIGHT)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = std::io::BufReader::new(holder.stdout.take().unwrap()).lines();
    while !said.next().unwrap().unwrap().contains("holding") {}

    let own = std::process::id();
    let mut watch = Watch::new(Some(&[own])).unwrap();
    watch.look();
    assert!(watch.homes().is_empty());
    let mut watch = Watch::new(Some(&[own, holder.id()])).unwrap();
    let seen = look(&folder, &harbour, Some(&mut watch));
    assert!(watch.homes() == [(App::Codex, other)]);
    let state = |id: &str| seen.agent(id)["agent"]["state"].as_str().unwrap().to_string();
    let doing = |id: &str| seen.agent(id)["agent"]["doing"][0].clone();
    assert_eq!((state(MAIN), state(NIGHT), state(HELPED)), ("running".into(), "idle".into(), "ended".into()));
    assert_eq!((state(&sub(FARES)), state(&sub(SIGNS))), ("running".into(), "ended".into()));
    assert_eq!((state(REFUNDS), state(KEEPER)), ("running".into(), "ended".into()));

    // What it is in, since when, and nothing for one that has ended in the middle.
    let fares = doing(&sub(FARES));
    assert_eq!(
        (&fares["tool"], &fares["text"], &fares["note"]),
        (&json!("Bash"), &json!("cargo test fares"), &json!("Run the tests of the fares"))
    );
    assert!((harbour.now - fares["at"].as_i64().unwrap() - 12 * 60_000).abs() < 10_000);
    assert_eq!(doing(REFUNDS)["text"], "cargo build --release");
    assert_eq!(doing(MAIN), Value::Null, "all its steps have a result");
    // The command that printed its id comes after what the running program itself says about who started it.
    assert_eq!(seen.agent(REFUNDS)["agent"]["parent"], NIGHT);

    drop(seen);
    drop(holder.stdin.take());
    holder.wait().unwrap();
    let seen = look(&folder, &harbour, Some(&mut watch));
    assert_eq!(seen.agent(REFUNDS)["agent"]["state"], "ended");
    assert_eq!(seen.agent(REFUNDS)["agent"]["doing"], json!([]));
    assert_eq!(seen.agent(REFUNDS)["agent"]["parent"], NIGHT);

    // Only the program that ended could tell us this. Read all the files again without it.
    seen.index.write(|c| c.execute_batch("PRAGMA user_version = 6")).unwrap();
    drop(seen);
    let rebuilt = look(&folder, &harbour, None);
    assert_eq!(rebuilt.agent(REFUNDS)["agent"]["parent"], NIGHT);
}

#[test]
fn an_existing_index_gives_up_its_starters_even_when_it_needs_no_rebuild() {
    for version in [1, 6, 7] {
        let folder = Folder::new();
        let old = Index::open(&folder.0).unwrap();
        old.write(|c| {
            c.execute_batch(&format!(
                "PRAGMA user_version = {version};
                 CREATE TABLE main.started_by(child TEXT PRIMARY KEY, parent TEXT NOT NULL) WITHOUT ROWID;"
            ))?;
            c.execute("INSERT INTO main.started_by VALUES(?1, ?2)", [REFUNDS, NIGHT])
        })
        .unwrap();
        drop(old);
        let index = Index::open(&folder.0).unwrap();
        let parent = index
            .read(|c| c.query_row("SELECT parent FROM apps.started_by WHERE child = ?1", [REFUNDS], |r| r.get::<_, String>(0)));
        assert_eq!(parent.unwrap(), NIGHT);
    }
}

#[test]
fn no_home_is_changed_by_reading_it() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let before = all_of(&harbour.user);
    assert!(
        before.keys().any(|file| file.to_string_lossy().ends_with(".db-wal")),
        "one conversation has its last steps in the log"
    );
    let seen = look(&folder, &harbour, None);
    // The step that stands only in the log was read all the same.
    let mut living = seen.living.clone();
    living.agents.insert(GULL.into(), Told::Known { state: State::Running, why: String::new() });
    assert_eq!(ask::agent(&seen.index, &living, GULL).unwrap()["agent"]["doing"][0]["text"], "count-gulls --roof");
    let after = all_of(&harbour.user);
    assert_eq!(before.keys().collect::<Vec<_>>(), after.keys().collect::<Vec<_>>(), "no file came or went");
    assert!(before == after, "no file was written");
}

fn asks(harbour: &Harbour, tools: &str, missing: &str) -> Tools {
    let place = |tool: &str| {
        let url = if tool == missing { "http://127.0.0.1:1/mcp".to_string() } else { format!("{tools}/{tool}") };
        Some(Place { url: Some(url), token_file: None })
    };
    let settings = Settings {
        find: Some(false),
        pensum: place("pensum"),
        tabula: place("tabula"),
        forma: place("forma"),
        ..Default::default()
    };
    Tools::new(tools::locate(&harbour.user, &[], &[], &settings).unwrap())
}

#[test]
fn default_settings_find_the_three_tools_in_the_record_homes() {
    // An agent that runs the tests names its own home, and in that stand the tools of its user.
    if std::env::var_os("PRAETORIUM_TEST_HOMES").is_none() {
        let mut own = harbour::child(&std::env::current_exe().unwrap());
        own.args(["--exact", "default_settings_find_the_three_tools_in_the_record_homes", "--nocapture"]);
        assert!(own.env("PRAETORIUM_TEST_HOMES", "1").status().unwrap().success());
        return;
    }
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let desk = desk(harbour.now, &harbour.project);
    let codex = format!("[mcp_servers.pensum]\nurl = '{}/pensum'\nhttp_headers = {{ Authorization = 'fixture' }}", desk.url);
    std::fs::write(harbour.user.join(".codex/config.toml"), codex).unwrap();
    let mcp = json!({"mcpServers":{
        "pensum":{"url":"http://127.0.0.1:1/mcp"},
        "tabula":{"url":format!("{}/tabula",desk.url)},
        "forma":{"url":format!("{}/forma",desk.url),"headers":{"Authorization":"fixture"}}
    }});
    std::fs::write(harbour.user.join(".claude/.claude.json"), mcp.to_string()).unwrap();
    let office = Office::open(harbour.user, folder.0.join("data")).unwrap();
    office.mirror.sync_tasks(&office.tools, &office.index, true, &|| {});
    office.mirror.sync_memories(&office.tools, &office.index, &|| {});
    assert_eq!(office.mirror.tasks.read().unwrap().items.len(), 14);
    assert_eq!(office.mirror.memories.read().unwrap().all.len(), 7);
    assert!(office.tools.ask(tools::Tool::Forma, "grep", json!({"pattern":"price"})).is_ok());
}

#[test]
fn each_tool_may_be_missing_and_only_reading_calls_are_sent() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let seen = look(&folder, &harbour, None);
    let desk = desk(harbour.now, &harbour.project);
    for missing in ["", "pensum", "tabula", "forma"] {
        let tools = asks(&harbour, &desk.url, missing);
        let mirror = Mirror::default();
        mirror.sync_tasks(&tools, &seen.index, true, &|| {});
        mirror.sync_memories(&tools, &seen.index, &|| {});
        let (tasks, memories) = (mirror.tasks.read().unwrap(), mirror.memories.read().unwrap());
        assert_eq!((tasks.away.is_some(), tasks.items.len()), (missing == "pensum", if missing == "pensum" { 0 } else { 14 }));
        assert_eq!((memories.away.is_some(), memories.all.len()), (missing == "tabula", if missing == "tabula" { 0 } else { 7 }));
        for away in tasks.away.iter().chain(memories.away.iter()) {
            assert!(away.contains(missing) && away.contains("does not answer"), "{away}");
        }
        let code = tools.ask(tools::Tool::Forma, "grep", json!({"pattern": "price"}));
        assert_eq!(code.is_err(), missing == "forma");
        assert_eq!(seen.agents()["total"], 10, "the agents are there without any tool");
    }
    let mut heard = desk.heard.lock().unwrap().clone();
    heard.sort();
    heard.dedup();
    assert_eq!(heard, ["forma grep", "pensum find", "pensum read", "tabula list", "tabula read"]);
}

#[test]
fn a_first_empty_answer_reaches_the_page() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[]);
    let seen = look(&folder, &harbour, None);
    let desk = desk(harbour.now, &harbour.project);
    let place = |tool| Some(Place { url: Some(format!("{}/empty-{tool}", desk.url)), token_file: None });
    let settings = Settings { find: Some(false), pensum: place("pensum"), tabula: place("tabula"), ..Default::default() };
    let tools = Tools::new(tools::locate(&harbour.user, &[], &[], &settings).unwrap());
    let mirror = Mirror::default();
    let sent = AtomicUsize::new(0);
    let changed = || {
        sent.fetch_add(1, Ordering::Relaxed);
    };
    mirror.sync_tasks(&tools, &seen.index, false, &changed);
    mirror.sync_memories(&tools, &seen.index, &changed);
    assert_eq!(sent.load(Ordering::Relaxed), 2);
    let tasks = mirror.tasks.read().unwrap();
    let memories = mirror.memories.read().unwrap();
    assert!(tasks.items.is_empty() && memories.all.is_empty());
    assert_eq!(json!(*tasks)["ready"], true);
    assert_eq!(json!(*memories)["ready"], true);
}

#[test]
fn one_tool_at_its_own_address_without_any_app() {
    for only in tools::Tool::ALL {
        let folder = Folder::new();
        let harbour = Harbour::make(&folder.0, when::now(), &[]);
        let desk = desk(harbour.now, &harbour.project);
        let settings = format!("find = false\n[{}]\nurl = '{}/{}'\n", only.name(), desk.url, only.name());
        let settings = toml::from_str(&settings).unwrap();
        let tools = Tools::new(tools::locate(&harbour.user, &[], &[], &settings).unwrap());
        for tool in tools::Tool::ALL {
            let call = match tool {
                tools::Tool::Pensum => "find",
                tools::Tool::Tabula => "list",
                tools::Tool::Forma => "grep",
            };
            let answer = tools.ask(tool, call, json!({"pattern":"price"}));
            if tool == only {
                assert!(!answer.unwrap().is_empty());
            } else {
                assert!(answer.unwrap_err().to_string().contains("No address"));
            }
        }
    }
}

#[test]
fn codex_without_a_subscription() {
    // Confine PATH to the invented installation in a separate process, even while other tests run.
    const CASE: &str = "PRAETORIUM_TEST_CODEX";
    if let Ok(reason) = std::env::var(CASE) {
        let user = std::env::current_dir().unwrap();
        let home = Home { app: App::Codex, account: "codex".into(), path: user.join(".codex") };
        let said = praetorium::limits::ask(&home, &user, &user.join("ask")).limits.unwrap_err();
        assert!(said.contains(&reason), "{said}");
        return;
    }
    for (account, reason) in [("null", "not signed in"), (r#"{"type":"apiKey"}"#, "API key"), ("", "was not found")] {
        let folder = Folder::new();
        let bin = folder.0.join("bin");
        std::fs::create_dir(&bin).unwrap();
        std::fs::create_dir_all(folder.0.join(".codex/sessions")).unwrap();
        if !account.is_empty() {
            let user = format!(r#"{{"id":3,"result":{{"account":{account}}}}}"#);
            let error = json!({"id":2,"error":{"message":reason}});
            #[cfg(windows)]
            std::fs::write(bin.join("codex.cmd"), format!("@echo off\r\necho {user}\r\necho {error}\r\n")).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let file = bin.join("codex");
                std::fs::write(&file, format!("#!/bin/sh\necho '{user}'\necho '{error}'\n")).unwrap();
                std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o700)).unwrap();
            }
        }
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "codex_without_a_subscription"])
            .current_dir(&folder.0)
            .env(CASE, reason)
            .env("PATH", bin)
            .output()
            .unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stdout));
    }
}

#[test]
fn tasks_have_their_links_and_claims_their_holders() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let seen = look(&folder, &harbour, None);
    let desk = desk(harbour.now, &harbour.project);
    let mirror = Mirror::default();
    mirror.sync_tasks(&asks(&harbour, &desk.url, ""), &seen.index, true, &|| {});
    let tasks = mirror.tasks.read().unwrap();
    assert_eq!((&tasks.projects[..], tasks.unread), (&["harbour".to_string()][..], 0));
    assert_eq!(tasks.held_by_all["harbour"], ["t-sh0rt", "t-t3sts"]);
    let of = |id: &str| tasks.items.iter().find(|task| task.item.id == id).unwrap();
    let ticket = of("p-5tb8e");
    assert_eq!(
        (ticket.links.place.as_deref(), &ticket.links.needs[..], &ticket.item.waits[..]),
        (Some("p-0ff1c"), &["p-fa4es".to_string()][..], &["p-fa4es".to_string()][..])
    );
    assert_eq!(ticket.links.memories, ["t-x2k9d", "t-0nc3a"], "those of its epic are not its own");
    assert_eq!(of("p-tm3hv").links.states.last().unwrap().1, "completed");

    let claimed: Vec<_> = ["p-fa4es", "p-8wq2r"].map(|id| (id.to_string(), of(id).item.holder_id())).into();
    let claims = ask::claims(&seen.index, &seen.living, &claimed).unwrap();
    assert_eq!((&claims[0]["holder"], &claims[1]["holder"]), (&json!(sub(FARES)), &json!(REFUNDS)));
    assert!(claims[1]["named"].as_i64().unwrap() < claims[1]["seen"].as_i64().unwrap());
    assert_eq!((&claims[0]["named"], &claims[0]["state"]), (&Value::Null, &json!("ended")));
}

#[test]
fn homes_are_found_where_the_environment_and_the_settings_say() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Claude, Part::Codex]);
    let elsewhere = Folder::new();
    let other = Harbour::make(&elsewhere.0, when::now(), &[Part::Claude, Part::Codex]);
    let named = homes::named_by(|name| (name == "CODEX_HOME").then(|| other.user.join(".codex").to_string_lossy().to_string()));
    let settings = Settings { claude: vec![other.user.join(".claude"), harbour.user.join(".claude")], ..Default::default() };
    let homes = homes::find(&harbour.user, &named, &settings);
    let found: Vec<(App, &str)> = homes.iter().map(|home| (home.app, home.account.as_str())).collect();
    assert_eq!(
        found,
        [(App::Claude, "claude"), (App::Codex, "codex"), (App::Codex, "codex in home"), (App::Claude, "claude in home")]
    );
    let only = Settings { find: Some(false), codex: vec![other.user.join(".codex")], ..Default::default() };
    assert_eq!(homes::find(&harbour.user, &named, &only).len(), 1);
}

#[test]
fn what_a_text_names_is_found_where_it_is() {
    let folder = Folder::new();
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let desk = desk(harbour.now, &harbour.project);
    for missing in ["", "pensum", "tabula", "forma"] {
        let data = folder.0.join(format!("data-{missing}"));
        std::fs::create_dir_all(&data).unwrap();
        let place = |tool: &str| {
            let url = if tool == missing { "http://127.0.0.1:1".into() } else { desk.url.clone() };
            format!("[{tool}]\nurl = '{url}/{tool}'\n")
        };
        let settings = format!("find = false\n{}", ["pensum", "tabula", "forma"].map(place).concat());
        std::fs::write(data.join("settings.toml"), settings).unwrap();
        let office = Office::open(harbour.user.clone(), data.clone()).unwrap();
        let homes = homes::find(&harbour.user, &[], &Settings::default());
        scan::pass(&office.index, &homes, &data.join("copies"), &Progress::default(), Which::All).unwrap();

        let commit = |hash: &str| {
            spoken::commit(&office.tools, &["harbour".into()], hash)
                .map(|all| all.into_iter().map(|one| (one.id, one.hash)).collect::<Vec<_>>())
        };
        if missing == "pensum" {
            assert!(commit("3c4d5e6").is_err(), "that nobody answers is not the same as that nobody has it");
        } else {
            assert_eq!(commit("3c4d5e6").unwrap(), [("p-tm3hv".to_string(), Some(TIMETABLE.to_string()))]);
            assert_eq!(commit(TWICE).unwrap(), [("p-8wq2r".to_string(), None)]);
            assert_eq!((commit("abcdef0123").unwrap(), commit("p-tm3hv").unwrap()), (vec![], vec![]));
        }

        let path = |end: &str| harbour.project.join(end).to_string_lossy().replace('\\', "/");
        let files = |word: &str, line| {
            spoken::files(&office, word, line, "harbour")
                .map(|all| all.into_iter().map(|one| (one.path, one.name)).collect::<Vec<_>>())
        };
        // A path as it stands needs no tool; the function at its line and the end of a path do.
        let function = (missing != "forma").then(|| "price".to_string());
        assert_eq!(files("src/tickets.rs", Some(2)).unwrap(), [(path("src/tickets.rs"), function)]);
        assert_eq!(files(&path("src/refunds.rs"), None).unwrap(), [(path("src/refunds.rs"), None)]);
        assert_eq!(files("src/none.rs", None).unwrap_or_default(), []);
        let near = spoken::files(&office, "refunds.rs", None, "harbour\nsrc/").unwrap();
        assert_eq!(near[0].path, path("src/refunds.rs"), "beside another that was named");
        let functions = spoken::functions(&office, &["price", "tickets::price", "boats::price", "nothing"], "harbour");
        if missing == "forma" {
            assert!(files("refunds.rs", None).is_err() && functions.is_err());
        } else {
            assert_eq!(files("refunds.rs", None).unwrap(), [(path("src/refunds.rs"), None)]);
            let functions = functions.unwrap();
            assert_eq!(functions.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["price", "tickets::price"]);
            assert_eq!((functions[0].1[0].line, functions[0].1[0].is_type), (Some(2), false));
        }

        assert_eq!(spoken::agents(&office.index, REFUNDS).unwrap(), [REFUNDS]);
        assert_eq!(spoken::agents(&office.index, FARES).unwrap(), [sub(FARES)], "a subagent by its own id");
        assert_eq!(spoken::agents(&office.index, "0a1b2c3d").unwrap().len(), 8, "all sessions that begin so, and no subagent");
        assert_eq!(spoken::agents(&office.index, "%%%%%%%%").unwrap(), [""; 0]);
        let names = spoken::names(&office.index).unwrap();
        assert!(names.contains(&("Signs read aloud".into(), sub(SIGNS))));
    }
}
