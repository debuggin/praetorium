//! Tokens, limits and load, on the same made-up homes.

mod harbour;

use harbour::*;
use praetorium::ask::{self, CallsAsked};
use praetorium::homes::{self, App};
use praetorium::index::{self, Allowance, Index};
use praetorium::limits::Asked;
use praetorium::live::Watch;
use praetorium::scan::{self, Progress, Which};
use praetorium::settings::Settings;
use praetorium::used::{self, Asked as Tokens};
use praetorium::when;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("usage-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn read(folder: &Folder, harbour: &Harbour) -> (Index, Vec<homes::Home>) {
    let data = folder.0.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let index = Index::open(&data).unwrap();
    let homes = homes::find(&harbour.user, &[], &Settings::default());
    let found = scan::pass(&index, &homes, &data.join("copies"), &Progress::default(), Which::All).unwrap();
    assert!(found.wrong.is_empty(), "{:?}", found.wrong);
    (index, homes)
}

fn used(index: &Index, asked: Tokens) -> Value {
    used::used(index, &asked).unwrap()
}
/// The sum that a list has for a name: read anew, from the cache, put into it, written, and in how many answers.
fn of(told: &Value, list: &str, name: &str) -> Option<[i64; 5]> {
    let one = told[list]["all"].as_array().unwrap().iter().find(|one| one["name"] == name)?;
    Some(["fresh", "cached", "written", "output", "answers"].map(|part| one["sum"][part].as_i64().unwrap()))
}

/// Every list and the parts of the whole have as many tokens as the whole: what is not known and what is cut off as well.
fn adds_up(told: &Value) {
    let total =
        |sum: &Value| ["output", "fresh", "written", "cached"].map(|part| sum[part].as_i64().unwrap()).iter().sum::<i64>();
    let whole = total(&told["whole"]);
    assert!(whole > 0);
    for list in ["account", "model", "project", "task", "agent"] {
        let all = told[list]["all"].as_array().unwrap();
        assert!(all.is_sorted_by(|a, b| total(&a["sum"]) >= total(&b["sum"])), "{list}");
        assert_eq!(all.iter().map(|one| total(&one["sum"])).sum::<i64>() + total(&told[list]["more"]), whole, "{list}");
    }
}

#[test]
fn each_answer_counts_once_and_accounts_are_told_apart() {
    let folder = Folder::new("once");
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    // The night's conversation taken up again under another name, with all that was said before.
    let night = harbour.user.join(format!(".claude-night/projects/harbour/{NIGHT}.jsonl"));
    std::fs::copy(&night, night.with_file_name("0a1b2c3d-0000-4000-8000-0000000000ff.jsonl")).unwrap();
    let (index, _) = read(&folder, &harbour);
    let all = used(&index, Tokens::default());
    // Two answers, each in two lines and in two files.
    assert_eq!(of(&all, "account", "claude/claude-night"), Some([6, 3000, 400, 100, 2]));
    // The input that Codex names has what came from the cache in it. One thread tells each answer and its sums as well,
    // one only its sums, some of them twice.
    assert_eq!(of(&all, "agent", REFUNDS), Some([900, 1800, 0, 120, 3]));
    assert_eq!(of(&all, "agent", KEEPER), Some([300, 600, 0, 40, 1]));
    assert_eq!(of(&all, "model", "gpt-6.3-astra"), Some([1500, 3000, 0, 200, 5]));
    // One of the two records is longer than what is read of it at first.
    assert_eq!(of(&all, "account", "antigravity/antigravity-cli"), Some([2800, 1000, 0, 120, 4]));
    assert_eq!(of(&all, "agent", GULL), Some([1400, 500, 0, 60, 2]));
    adds_up(&all);
    adds_up(&used(
        &index,
        Tokens { days: format!("{}", harbour.now - 86_400_000), since: harbour.now - 86_400_000, ..Default::default() },
    ));
}

#[test]
fn one_model_has_all_its_labels_and_calls_even_when_the_agent_changes_models() {
    let folder = Folder::new("models");
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Antigravity]);
    let db = harbour.open.as_ref().unwrap();
    let record = field(1, &[field(19, b"wind"), field(21, b"Wind (High)")].concat());
    db.execute("INSERT INTO gen_metadata(data) VALUES(?1)", [record]).unwrap();
    let (index, _) = read(&folder, &harbour);
    let all = used(&index, Tokens::default());
    assert_eq!(all["model"]["count"], 1);
    let name = "gemini-4-helium";
    assert_eq!(of(&all, "model", name), Some([2800, 1000, 0, 120, 4]));
    let variants = &all["model"]["all"][0]["variants"];
    let part = |name: &str, fresh, cached, output, answers| json!({"name": name, "sum": {"fresh": fresh, "cached": cached, "written": 0, "output": output, "answers": answers}});
    assert_eq!(
        *variants,
        json!([
            part("Orchestrator", 1400, 500, 60, 2),
            part("Gemini Helium (Medium)", 700, 500, 30, 1),
            part("Gemini Helium (High)", 700, 0, 30, 1)
        ])
    );
    let chosen = used(&index, Tokens { days: "0".into(), model: name.into(), ..Default::default() });
    assert_eq!(chosen["whole"], all["whole"]);
    assert_eq!(chosen["days"][0]["of"][0]["sum"], all["whole"]);
    assert_eq!(used::about(&index, GULL).unwrap()["model"], "wind");
    let calls = ask::calls(&index, &CallsAsked { model: name.into(), ..Default::default() }).unwrap();
    assert_eq!(calls["total"], 3);
    assert_eq!(calls["facets"]["model"], json!([[name, 3]]));
    assert!(ask::flow(&index, 0).unwrap().as_array().unwrap().iter().all(|way| way["model"] == name));
}

#[test]
fn a_model_in_two_apps_drops_only_the_effort_confirmed_by_the_label() {
    let folder = Folder::new("shared");
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Antigravity, Part::ClaudeNight]);
    let db = harbour.open.as_ref().unwrap();
    for (id, model, label) in
        [(1, "claude-opus-5-6-high", "Claude Opus 5.6 (High)"), (2, "water-high", "Water High (Medium)"), (3, "", "Tide")]
    {
        let usage = [vec![16, 12, 24, 7, 40, 80], field(7, &[id])].concat();
        let mut request = field(4, &usage);
        if !model.is_empty() {
            request.extend(field(19, model.as_bytes()));
        }
        request.extend(field(21, label.as_bytes()));
        let record = [field(2, &[3]), field(1, &request)].concat();
        db.execute("INSERT INTO gen_metadata(data) VALUES(?1)", [record]).unwrap();
    }
    let (index, _) = read(&folder, &harbour);
    let all = used(&index, Tokens::default());
    adds_up(&all);
    assert_eq!(of(&all, "model", "water-high"), Some([12, 80, 0, 7, 1]));
    assert_eq!(of(&all, "model", "Tide"), Some([12, 80, 0, 7, 1]));
    assert_eq!(used::about(&index, GULL).unwrap()["model"], "Tide");
    let name = "claude-opus-5-6";
    assert_eq!(of(&all, "model", name), Some([18, 3080, 400, 107, 3]));
    let chosen = used(&index, Tokens { model: name.into(), ..Default::default() });
    let one = chosen["model"]["all"].as_array().unwrap().iter().find(|row| row["name"] == name).unwrap();
    assert_eq!(one["sum"], chosen["whole"]);
    assert_eq!(one["variants"][0]["name"], "Claude Code");
    assert_eq!(one["variants"][0]["sum"]["answers"], 2);
    assert_eq!(one["variants"][1]["name"], "Claude Opus 5.6 (High)");
    assert_eq!(one["variants"][1]["sum"]["answers"], 1);
    assert_eq!(chosen["account"]["count"], 2);
}

#[test]
fn a_call_and_its_agent_find_the_model_by_number_then_by_label_in_the_same_conversation() {
    let folder = Folder::new("labels");
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Antigravity]);
    let db = harbour.open.as_ref().unwrap();
    let generation = |step, number, model: &str, label: &str| {
        let request = [field(4, &[8, number]), field(19, model.as_bytes()), field(21, label.as_bytes())].concat();
        let record = [field(2, &[step]), field(1, &request)].concat();
        db.execute("INSERT INTO gen_metadata(data) VALUES(?1)", [record]).unwrap();
    };
    generation(0, 1, "claude-opus-5-5-high", "Claude Opus 5.5 (High)");
    generation(0, 2, "wind", "Pilot");
    generation(0, 3, "tide", "Pilot");
    generation(1, 4, "", "Pilot");
    generation(2, 1, "", "Pilot");
    let (index, homes) = read(&folder, &harbour);
    let calls = |tool: &str| {
        let asked = CallsAsked { agent: GULL.into(), tool: tool.into(), ..Default::default() };
        ask::calls(&index, &asked).unwrap()["calls"][0]["model"].clone()
    };
    assert_eq!(calls("pensum"), "tide");
    assert_eq!(calls("tabula"), "claude-opus-5-5");
    assert_eq!(used::about(&index, GULL).unwrap()["model"], "claude-opus-5-5");

    // On a later scan the matching generations can precede the first new record.
    let scan = || {
        let pass = scan::pass(&index, &homes, &folder.0.join("copies"), &Progress::default(), Which::All).unwrap();
        assert!(pass.wrong.is_empty());
        used::about(&index, GULL).unwrap()["model"].clone()
    };
    generation(3, 0, "", "Gemini Helium (High)");
    assert_eq!(scan(), "gemini-4-helium");
    // Only the other conversation has this label.
    generation(3, 0, "", "Orchestrator");
    assert_eq!(scan(), "Orchestrator");
}

#[test]
fn what_codex_does_in_a_later_reading_belongs_to_the_model_that_held_then() {
    use std::io::Write;
    let folder = Folder::new("later");
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Codex]);
    let (index, homes) = read(&folder, &harbour);
    let about = "SELECT file, model FROM agent WHERE id = ?1";
    let (file, old): (String, String) = index.read(|c| c.query_row(about, [KEEPER], |r| Ok((r.get(0)?, r.get(1)?)))).unwrap();
    let file = PathBuf::from(file);
    let at = iso(harbour.now);
    let record = |kind: &str, payload: Value| json!({"type": kind, "timestamp": at, "payload": payload});
    let call = |id: &str| {
        let words = json!({"type": "function_call", "call_id": id, "name": "mcp__tabula__recall", "arguments": "{}"});
        record("response_item", words)
    };
    // Older versions tell the tokens without the model.
    let tokens = |until: i64| {
        let last = json!({"input_tokens": 7, "output_tokens": 1});
        record(
            "event_msg",
            json!({"type": "token_count", "info": {"total_token_usage": {"total_tokens": until}, "last_token_usage": last}}),
        )
    };
    let add = |lines: &[Value]| {
        let mut end = std::fs::OpenOptions::new().append(true).open(&file).unwrap();
        lines.iter().for_each(|line| writeln!(end, "{line}").unwrap());
        let copies = folder.0.join("data/copies");
        scan::pass(&index, &homes, &copies, &Progress::default(), Which::These(std::slice::from_ref(&file))).unwrap();
    };
    let before = of(&used(&index, Tokens::default()), "model", &old).unwrap();
    add(&[call("same")]);
    add(&[call("before"), tokens(1_000_001), record("turn_context", json!({"model": "tide"})), call("after")]);
    add(&[call("later"), tokens(1_000_002)]);
    let model = |id: &str| {
        index.read(|c| c.query_row("SELECT model FROM call WHERE id = ?1", [id], |r| r.get::<_, Option<String>>(0))).unwrap()
    };
    let models = ["same", "before", "after", "later"].map(model);
    assert_eq!(models.each_ref().map(|one| one.as_deref()), [Some(&*old), Some(&*old), Some("tide"), Some("tide")]);
    let told = used(&index, Tokens::default());
    assert_eq!(of(&told, "model", &old).unwrap()[4], before[4] + 1);
    assert_eq!(of(&told, "model", "tide").unwrap()[4], 1);
}

#[test]
fn antigravity_counts_a_step_even_when_the_generation_log_omits_it() {
    for logged in [true, false] {
        let folder = Folder::new(if logged { "both" } else { "step" });
        let harbour = Harbour::make(&folder.0, when::now(), &[Part::Antigravity]);
        let db = harbour.open.as_ref().unwrap();
        let step = |idx, kind, model, name: &str, log: bool| {
            let model = if model == 0 { vec![] } else { vec![8, model] };
            let usage = [model, vec![16, 12, 24, 7, 40, 80], field(7, &[b'a' + idx])].concat();
            let time = [vec![8], number(harbour.now as u64 / 1000)].concat();
            let metadata = [field(1, &time), field(9, &usage)].concat();
            db.execute("INSERT INTO steps(idx,step_type,status,metadata) VALUES(?1,?2,3,?3)", (idx, kind, metadata)).unwrap();
            if log {
                // The name of the second model can be beyond the first read of the record.
                let padding = if idx == 6 { field(3, &vec![b'x'; 9000]) } else { vec![] };
                let request = [field(4, &usage), padding, field(19, name.as_bytes()), field(21, b"Pilot")].concat();
                let record = [field(2, &[idx]), field(1, &request)].concat();
                db.execute("INSERT INTO gen_metadata(data) VALUES(?1)", [record]).unwrap();
            }
        };
        step(4, 15, 1, "Tide", true);
        step(5, 23, 2, "Wind", logged);
        step(6, 15, 2, "Wind", true);
        step(7, 15, 1, "Tide", true);
        // An unfinished generation repeats the number and label without telling the model.
        let pending = field(1, &[field(4, &[8, 2]), field(21, b"Pilot")].concat());
        db.execute("INSERT INTO gen_metadata(data) VALUES(?1)", [pending]).unwrap();
        // Neither the last model nor a generation with no model number identifies this answer.
        step(8, 23, 0, "", false);
        let (index, homes) = read(&folder, &harbour);
        let recent = || used(&index, Tokens { since: harbour.now - 600_000, ..Default::default() });
        assert_eq!(of(&recent(), "model", "Tide"), Some([24, 160, 0, 14, 2]));
        assert_eq!(of(&recent(), "model", "Wind"), Some([24, 160, 0, 14, 2]), "logged = {logged}");
        assert_eq!(of(&recent(), "model", "?"), Some([12, 80, 0, 7, 1]));

        // In the step-only case a later pass has no new generation from which to learn the model.
        step(9, 23, 2, "Wind", logged);
        let pass = scan::pass(&index, &homes, &folder.0.join("copies"), &Progress::default(), Which::All).unwrap();
        assert!(pass.wrong.is_empty());
        assert_eq!(of(&recent(), "model", "Wind"), Some([36, 240, 0, 21, 3]));
        assert_eq!(of(&recent(), "model", "?"), Some([12, 80, 0, 7, 1]));
        let told = recent();
        let wind = told["model"]["all"].as_array().unwrap().iter().find(|row| row["name"] == "Wind").unwrap();
        assert_eq!(wind["variants"][0]["name"], "Pilot");
        assert_eq!(wind["variants"][0]["sum"], wind["sum"]);
    }
}

#[test]
fn tokens_are_told_by_day_and_task_and_by_what_is_chosen() {
    let folder = Folder::new("days");
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let (index, _) = read(&folder, &harbour);
    let all = used(&index, Tokens::default());
    // What an agent claimed is also the work of those that it started and that claimed nothing.
    assert_eq!(of(&all, "task", "p-8wq2r"), Some([1200, 2400, 0, 160, 4]), "of Codex and its subagent");
    let day = 86_400_000;
    let days = format!("{},{}", harbour.now - 2 * day, harbour.now - day);
    let one = used(&index, Tokens { days, since: harbour.now - day, account: "codex/codex".into(), ..Default::default() });
    assert_eq!(
        one["days"][0]["of"],
        json!([{"name": "codex/codex", "sum": {"fresh": 300, "cached": 600, "written": 0, "output": 40, "answers": 1}}])
    );
    assert_eq!(one["days"][1]["of"][0]["sum"]["answers"], 4);
    let two = used(&index, Tokens { account: "codex/codex|claude/claude-night".into(), ..Default::default() });
    let sum = |told: &Value| told["whole"]["output"].as_i64().unwrap();
    assert_eq!(
        sum(&two),
        of(&all, "account", "codex/codex").unwrap()[3] + of(&all, "account", "claude/claude-night").unwrap()[3]
    );
    assert_eq!(one["whole"]["answers"], 4, "the lists speak of the last day alone");
    assert!(of(&one, "account", "claude/claude").is_some(), "the other accounts are still there to be chosen");
    assert_eq!(of(&one, "model", "claude-opus-5-6"), None);
}

#[test]
fn limits_are_told_as_the_apps_told_them_and_nothing_is_made_up() {
    let folder = Folder::new("limits");
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    std::fs::create_dir_all(harbour.user.join(".gemini/antigravity/conversations")).unwrap();
    let (index, homes) = read(&folder, &harbour);
    let day = 86_400_000;
    let night = |name: &str, percent| Allowance {
        name: name.into(),
        minutes: 10080,
        until: None,
        percent,
        plan: None,
        at: harbour.now - day,
        about: None,
    };
    let put = |all: &[Allowance]| index.write(|c| index::put_allowances(c, App::Claude, "claude-night", all)).unwrap();
    put(&[night("All models", 61.0), night("Lantern", 3.0)]);
    put(&[night("All models", 62.0)]);
    let mut asked = Asked::default();
    asked.at.insert((App::Claude, "claude-night".into()), harbour.now - 1000);
    asked.wrong.insert((App::Claude, "claude-night".into()), "It did not answer.".into());
    asked.now = vec![(App::Claude, "claude".into())];
    let told = used::allowances(&index, &homes, &asked, &harbour.user, true).unwrap();
    let one = |account: &str| told.as_array().unwrap().iter().find(|one| one["account"] == account).unwrap();
    // Codex writes its limits down with its answers.
    let limit = &one("codex")["limits"][0];
    assert_eq!((&limit["used"], &limit["minutes"], &limit["plan"]), (&json!(42.0), &json!(10080), &json!("harbour")));
    // What was known stays, with its time, beside the reason why it is no newer; a limit that is gone is gone.
    let night = one("claude-night");
    let limits = night["limits"].as_array().unwrap();
    assert_eq!((limits.len(), &limits[0]["used"], &limits[0]["at"]), (1, &json!(62.0), &json!(harbour.now - day)));
    assert_eq!(night["why"], "It did not answer.");
    assert_eq!((&one("claude")["limits"], &one("claude")["why"]), (&json!([]), &json!("being asked for now")));
    // The app and the command line of Antigravity are one account.
    let both = one("antigravity");
    assert_eq!(both["homes"], json!(["antigravity", "antigravity-cli"]));
    assert!(told.as_array().unwrap().iter().all(|one| one["account"] != "antigravity-cli"));
    let quiet = used::allowances(&index, &homes, &Asked::default(), &harbour.user, false).unwrap();
    assert!(quiet[0]["why"].as_str().unwrap().contains("find = false"), "{}", quiet[0]);
}

#[test]
fn the_reason_limits_could_not_be_read_survives_a_restart() {
    use praetorium::{limits, office::Office};
    let folder = Folder::new("restart");
    let home = folder.0.join("home");
    let data = folder.0.join("data");
    std::fs::create_dir_all(home.join(".codex/sessions")).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("settings.toml"), "find = false\n").unwrap();
    // The app cannot be started if its working folder is a file.
    std::fs::write(data.join(limits::FOLDER), "").unwrap();
    let open = || {
        let mut office = Office::open(home.clone(), data.clone()).unwrap();
        *office.homes.write().unwrap() = homes::find(&home, &[], &Settings::default());
        std::sync::Arc::get_mut(&mut office).unwrap().settings.find = Some(true);
        office
    };
    let office = open();
    let mut news = office.news.subscribe();
    assert_eq!(office.allowances().unwrap()[0]["why"], "being asked for now");
    assert_eq!(news.blocking_recv().unwrap(), "limits");
    let first = office.allowances().unwrap();
    assert!(first[0]["why"].as_str().unwrap().contains(limits::FOLDER));
    drop(office);
    let second = open();
    let again = second.allowances().unwrap();
    assert!(again == first, "reason after restart: {}", again[0]["why"]);
    second.index.write(|c| index::put_asked(c, App::Codex, "codex", when::now(), None, None)).unwrap();
    drop(second);
    assert_eq!(open().allowances().unwrap()[0]["why"], "This account has no limits, by its app.");

    // A database that kept just the time cannot tell an empty reply from a failed check.
    let old = rusqlite::Connection::open(data.join("accounts.db")).unwrap();
    old.execute_batch("ALTER TABLE called DROP COLUMN wrong").unwrap();
    drop(old);
    let unknown = open().allowances().unwrap();
    assert_eq!(unknown[0]["why"], "The result of the last limits check was not recorded.");
}

#[test]
fn what_the_apps_told_stays_when_the_index_is_made_anew() {
    let folder = Folder::new("anew");
    let one = Allowance { name: "All models".into(), minutes: 10080, percent: 61.0, until: None, plan: None, at: 7, about: None };
    let index = Index::open(&folder.0).unwrap();
    index
        .write(|c| {
            index::put_asked(c, App::Claude, "claude-night", 7, Some("mate@harbour.example"), Some("No answer"))?;
            index::put_allowances(c, App::Claude, "claude-night", &[one])?;
            c.execute_batch("PRAGMA user_version = 1")
        })
        .unwrap();
    drop(index);
    let index = Index::open(&folder.0).unwrap();
    let limit =
        index.read(|c| c.query_row("SELECT used, at FROM allowance", [], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, i64>(1)?))));
    assert_eq!(limit.unwrap(), (61.0, 7), "with its time");
    let name = index.read(|c| index::name_of(c, "claude", "claude-night")).unwrap();
    assert_eq!(name.as_deref(), Some("mate@harbour.example"));
    let last = index.read(|c| index::last_asked(c, App::Claude, "claude-night")).unwrap();
    assert_eq!(last, Some((7, Some("No answer".into()))));
}

#[test]
fn an_index_of_before_gives_away_what_the_apps_told() {
    let folder = Folder::new("before");
    drop(Index::open(&folder.0).unwrap());
    let old = rusqlite::Connection::open(folder.0.join("index.db")).unwrap();
    old.execute_batch(
        "CREATE TABLE called(app TEXT, account TEXT, at INTEGER NOT NULL, name TEXT, PRIMARY KEY(app, account)) WITHOUT ROWID;
         INSERT INTO called VALUES('codex', 'codex', 7, 'mate@harbour.example');",
    )
    .unwrap();
    drop(old);
    for _ in 0..2 {
        let index = Index::open(&folder.0).unwrap();
        let name = index.read(|c| index::name_of(c, "codex", "codex")).unwrap();
        assert_eq!(name.as_deref(), Some("mate@harbour.example"));
    }
}

/// A program of this name that says what a script tells it to.
fn stands_in(folder: &Path, name: &str, windows: &str, other: &str) {
    std::fs::create_dir_all(folder).unwrap();
    if cfg!(windows) {
        let script = format!("@echo off\r\n{}\r\n", windows.trim().replace('\n', "\r\n"));
        return std::fs::write(folder.join(format!("{name}.cmd")), script).unwrap();
    }
    let file = folder.join(name);
    std::fs::write(&file, format!("#!/bin/sh\n{}\n", other.trim())).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
}

/// Praetorium itself, with programs in the place of the apps: of Claude's two accounts the limits fail, Codex is not there.
#[test]
fn one_look_asks_all_accounts_and_one_that_fails_holds_up_none() {
    if let Some(folder) = std::env::var_os("PRAETORIUM_TEST_HARBOUR") {
        serve(Path::new(&folder));
        return;
    }
    let folder = Folder::new("row");
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let tools = desk(harbour.now, &harbour.project);
    let (data, apps) = (folder.0.join("data"), folder.0.join("apps"));
    std::fs::create_dir_all(&data).unwrap();
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let seats = ["pensum", "tabula", "forma"].map(|tool| format!("[{tool}]\nurl = '{}/{tool}'\n", tools.url)).concat();
    std::fs::write(data.join("settings.toml"), format!("port = {port}\n{seats}")).unwrap();
    stands_in(
        &apps,
        "claude",
        "if \"%~1\"==\"--version\" goto version\nif \"%~1\"==\"auth\" goto auth\nexit /b 1\n:version\necho 2.1.358\nexit /b 0\n:auth\necho {\necho \"email\": \"mate@harbour.example\"\necho }",
        "case \"$1\" in --version) echo 2.1.358;; auth) echo '{'; echo '\"email\": \"mate@harbour.example\"'; echo '}';; *) exit 1;; esac",
    );
    let usage = r#"{"status": "SUCCESS", "command": {"data": {"groups": [{"name": "Lanterns", "buckets": [{"id": "gemini-weekly", "window": "weekly", "remaining_fraction": 0.75, "reset_time": "2026-01-02T12:00:00Z"}]}]}}}"#;
    stands_in(
        &apps,
        "agy",
        &format!(
            "if \"%~1\"==\"--version\" goto version\nif \"%~1\"==\"login\" goto login\necho {usage}\nexit /b 0\n:version\necho 1.6.4\nexit /b 0\n:login\necho Signed in as gull@harbour.example ^(Google OAuth^)."
        ),
        &format!(
            "case \"$1\" in --version) echo 1.6.4;; login) echo 'Signed in as gull@harbour.example (Google OAuth).';; *) echo '{usage}';; esac"
        ),
    );
    struct Ends(std::process::Child);
    impl Drop for Ends {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let _praetorium = Ends(
        child(&std::env::current_exe().unwrap())
            .args(["--exact", "one_look_asks_all_accounts_and_one_that_fails_holds_up_none"])
            .env("PRAETORIUM_TEST_HARBOUR", &folder.0)
            .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &harbour.user)
            .env("PATH", &apps)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap(),
    );
    let ask = |path: &str| {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).ok()?;
        write!(stream, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").ok()?;
        let mut told = Vec::new();
        stream.read_to_end(&mut told).ok()?;
        Some(String::from_utf8_lossy(&told).into_owned())
    };
    let wait = |what: &str, done: &dyn Fn() -> bool| {
        let begin = std::time::Instant::now();
        while !done() {
            assert!(begin.elapsed() < Duration::from_secs(60), "{what}");
            std::thread::sleep(Duration::from_millis(200));
        }
    };
    // Nobody looks at the limits, and the names are there.
    let agents = || ask("/api/agents?live=true").unwrap_or_default();
    wait("the names are asked for at the start", &|| {
        agents().matches("mate@harbour.example").count() == 2 && agents().contains("gull@harbour.example")
    });
    assert!(ask("/api/allowances").unwrap().contains("being asked for now"));
    // From here on nobody looks any more.
    let kept = || rusqlite::Connection::open(data.join("accounts.db")).unwrap();
    wait("the last account is asked", &|| {
        kept().query_row("SELECT count(*) FROM allowance WHERE app = 'antigravity' AND used = 25", [], |r| r.get(0)) == Ok(1)
    });
    let told = ask("/api/allowances").unwrap();
    let told: Value = serde_json::from_str(told.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(told.as_array().unwrap().len(), ALL.len());
    let why = |n: usize| told[n]["why"].as_str().unwrap_or_default().to_string();
    assert!(why(0).contains("Claude Code") && why(1).contains("Claude Code"), "{:?}", [why(0), why(1)]);
    assert!(why(2).contains("codex was not found"), "{}", why(2));
    assert_eq!((&told[3]["why"], &told[3]["limits"][0]["name"]), (&Value::Null, &json!("Lanterns")));
}

#[test]
fn an_app_that_is_asked_for_its_limits_is_no_agent() {
    let folder = Folder::new("asked");
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let (index, homes) = read(&folder, &harbour);
    let id = "0a1b2c3d-0000-4000-8000-0000000000aa";
    let mut watch = Watch::new(Some(&[std::process::id()])).unwrap();
    let mut lives = |cwd: &Path| {
        let about = json!({"pid": std::process::id(), "sessionId": id, "cwd": cwd, "startedAt": when::now(), "status": "busy", "name": "asks"});
        let sessions = harbour.user.join(".claude/sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        std::fs::write(sessions.join("1.json"), about.to_string()).unwrap();
        watch.look();
        watch.living(&index, &homes).unwrap().contains_key(id)
    };
    assert!(!lives(&folder.0.join(praetorium::limits::FOLDER)));
    assert!(index.read(|c| c.query_row("SELECT count(*) = 0 FROM agent WHERE id = ?1", [id], |r| r.get::<_, bool>(0))).unwrap());
    assert!(lives(&folder.0), "in any other folder it is one");
}

/// Not a test: a program that `a_program_counts_to_the_agent_that_started_it` starts, which keeps one processor busy.
#[test]
#[ignore = "started by another test"]
fn keeps_busy() {
    if std::env::var_os("BUSY").is_none() {
        return;
    }
    // Until the one that started it closes the line or is gone, however long its looks take.
    std::thread::spawn(|| {
        std::io::copy(&mut std::io::stdin(), &mut std::io::sink()).ok();
        std::process::exit(0);
    });
    loop {
        std::hint::black_box(0);
    }
}

#[test]
fn a_program_counts_to_the_agent_that_started_it() {
    let folder = Folder::new("load");
    let harbour = Harbour::make(&folder.0, when::now(), &[Part::Claude]);
    harbour.runs(".claude", MAIN, "Spring at the ticket office", std::process::id(), "busy");
    let (index, homes) = read(&folder, &harbour);
    let mut build = child(&std::env::current_exe().unwrap())
        .args(["--exact", "keeps_busy", "--ignored"])
        .env("BUSY", "yes")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut watch = Watch::new(Some(&[std::process::id(), build.id()])).unwrap();
    let mut load = None;
    for _ in 0..4 {
        watch.look();
        watch.living(&index, &homes).unwrap();
        load = watch.measure(&index, Duration::ZERO).cloned().or(load);
        std::thread::sleep(Duration::from_millis(700));
    }
    build.kill().unwrap();
    build.wait().unwrap();
    let load = load.unwrap();
    let share = load.agents.iter().find(|share| share.agent == MAIN).unwrap();
    assert_eq!(share.programs, 2, "itself and what it started: {share:?}");
    // On a busy machine it gets less than the whole of one processor.
    let one = 100.0 / load.whole.threads as f64;
    assert!(share.cpu > one * 0.1 && share.memory > 0, "{share:?} of {} threads", load.whole.threads);
    assert_eq!(load.agents.len(), 1);
    assert!(load.whole.cpu.is_none() && load.whole.memory.is_none());
    // A point for each quarter of a minute in which it looked.
    assert!((1..=4).contains(&load.hour.len()));
}
