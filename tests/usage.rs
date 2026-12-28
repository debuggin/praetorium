//! Tokens, limits and load, on the same made-up homes.

mod harbour;

use harbour::*;
use officina::homes;
use officina::index::Index;
use officina::live::Watch;
use officina::scan::{self, Progress, Which};
use officina::settings::Settings;
use officina::used::{self, Asked};
use officina::when;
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

fn used(index: &Index, asked: Asked) -> Value {
    used::used(index, &asked).unwrap()
}
/// The sum that a list has for a name: read anew, from the cache, put into it, written, and in how many answers.
fn of(told: &Value, list: &str, name: &str) -> Option<[i64; 5]> {
    let one = told[list]["all"].as_array().unwrap().iter().find(|one| one["name"] == name)?;
    Some(["fresh", "cached", "written", "output", "answers"].map(|part| one["sum"][part].as_i64().unwrap()))
}

#[test]
fn each_answer_counts_once_and_accounts_are_told_apart() {
    let folder = Folder::new("once");
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    // The night's conversation taken up again under another name, with all that was said before.
    let night = harbour.user.join(format!(".claude-night/projects/harbour/{NIGHT}.jsonl"));
    std::fs::copy(&night, night.with_file_name("0a1b2c3d-0000-4000-8000-0000000000ff.jsonl")).unwrap();
    let (index, _) = read(&folder, &harbour);
    let all = used(&index, Asked::default());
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
    let lists = ["account", "model", "project", "task", "agent"];
    for list in lists {
        let sum: i64 = all[list]["all"].as_array().unwrap().iter().map(|one| one["sum"]["output"].as_i64().unwrap()).sum();
        assert_eq!(sum, all["whole"]["output"].as_i64().unwrap(), "{list} has all of it");
    }
}

#[test]
fn tokens_are_told_by_day_and_task_and_by_what_is_chosen() {
    let folder = Folder::new("days");
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let (index, _) = read(&folder, &harbour);
    let all = used(&index, Asked::default());
    // What an agent claimed is also the work of those that it started and that claimed nothing.
    assert_eq!(of(&all, "task", "p-8wq2r"), Some([1200, 2400, 0, 160, 4]), "of Codex and its subagent");
    let day = 86_400_000;
    let days = format!("{},{}", harbour.now - 2 * day, harbour.now - day);
    let one = used(&index, Asked { days, since: harbour.now - day, account: "codex/codex".into(), ..Default::default() });
    assert_eq!(
        one["days"][0]["of"],
        json!([{"name": "codex/codex", "sum": {"fresh": 300, "cached": 600, "written": 0, "output": 40, "answers": 1}}])
    );
    assert_eq!(one["days"][1]["of"][0]["sum"]["answers"], 4);
    assert_eq!(one["whole"]["answers"], 4, "the lists speak of the last day alone");
    assert!(of(&one, "account", "claude/claude").is_some(), "the other accounts are still there to be chosen");
    assert_eq!(of(&one, "model", "claude-opus-5-6"), None);
}

#[test]
fn limits_are_told_as_the_apps_were_told_and_nothing_is_made_up() {
    let folder = Folder::new("limits");
    let harbour = Harbour::make(&folder.0, when::now(), &ALL);
    let (index, homes) = read(&folder, &harbour);
    let told = used::allowances(&index, &homes).unwrap();
    let one = |account: &str| told.as_array().unwrap().iter().find(|one| one["account"] == account).unwrap();
    let limit = &one("codex")["limits"][0];
    assert_eq!((&limit["used"], &limit["minutes"], &limit["plan"]), (&json!(42.0), &json!(10080), &json!("harbour")));
    assert!(limit["until"].as_i64().unwrap() > harbour.now);
    let night = &one("claude-night")["limits"];
    assert_eq!((&night[0]["used"], &night[0]["minutes"], &night[1]["used"]), (&json!(23.5), &json!(300), &json!(71.0)));
    for account in ["claude", "antigravity-cli"] {
        assert_eq!(one(account)["limits"], json!([]));
        assert!(one(account)["why"].as_str().unwrap().contains("limit"));
    }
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
    let mut build = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "keeps_busy", "--ignored"])
        .env("BUSY", "yes")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut watch = Watch::new().unwrap();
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
    assert!(share.programs >= 2, "itself and what it started: {share:?}");
    // On a busy machine it gets less than the whole of one processor.
    let one = 100.0 / load.whole.threads as f64;
    assert!(share.cpu > one * 0.1 && share.memory > 0, "{share:?} of {} threads", load.whole.threads);
    let (in_use, all) = load.whole.memory.unwrap();
    assert!(load.whole.cpu.unwrap() > 0.0 && in_use > share.memory && in_use < all);
    // A point for each quarter of a minute in which it looked.
    assert!((1..=4).contains(&load.hour.len()));
}
