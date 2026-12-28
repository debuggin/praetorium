//! How much of its limits each account has used, asked of the apps themselves: each has a way to tell it that starts no
//! conversation and asks no model. The app fetches the answer from its maker, as whoever is signed in there; officina sees
//! nothing of that sign-in. What it cannot read it says so of, and never guesses.

use crate::homes::{App, Home};
use crate::index::{self, Allowance, Index};
use crate::when;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// So long an account is not asked again, whoever looks: the makers refuse those who ask too often.
pub const REST: i64 = 300_000;
const LONGEST: Duration = Duration::from_secs(60);
/// The first versions that answer. An older one would take the words for a prompt, and spend tokens on it.
const CLAUDE_SINCE: [u32; 3] = [2, 1, 273];
const AGY_SINCE: [u32; 3] = [1, 5, 22];
/// The version that was seen to say as whom one is signed in. One that does not know the word might open a sign-in instead,
/// so none before it is asked.
const AGY_NAMES_SINCE: [u32; 3] = [1, 6, 4];

/// When accounts were asked last, and what came of it when that was no answer.
#[derive(Default)]
pub struct Asked {
    pub at: HashMap<(App, String), i64>,
    pub wrong: HashMap<(App, String), String>,
    /// Those that are asked now, the first of them just now and the others after it.
    pub now: Vec<(App, String)>,
    /// Those that were asked for their name since officina began.
    pub named: HashSet<(App, String)>,
}

/// Whether this home has an app that can be asked. Of Antigravity only the command line can, for its own home.
pub fn answers(home: &Home, user: &Path) -> bool {
    let apps = crate::homes::apps();
    if apps.as_ref().is_some_and(|root| !home.path.starts_with(root)) {
        return false;
    }
    let user = apps.as_deref().unwrap_or(user);
    home.app != App::Antigravity || home.path == user.join(".gemini/antigravity-cli")
}

/// The homes that stand for one account. Antigravity's app and its command line have a home each and are two ways into one
/// Google account: on a desktop they share one sign-in. The app does not say as whom, so that is not checked.
pub fn accounts(homes: &[Home]) -> Vec<Vec<&Home>> {
    let named = |home: &Home, name: &str| home.app == App::Antigravity && home.path.file_name().is_some_and(|own| own == name);
    let mut all: Vec<Vec<&Home>> = Vec::new();
    for home in homes {
        let with = all.iter_mut().find(|one| {
            let both = |a: &Home, b: &Home| named(a, "antigravity") && named(b, "antigravity-cli");
            one[0].path.parent() == home.path.parent() && (both(one[0], home) || both(home, one[0]))
        });
        match with {
            Some(one) => one.push(home),
            None => all.push(vec![home]),
        }
    }
    all
}

/// Folder names on the two systems need not agree. Only join accounts that the same app has named alike.
pub fn displayed<'a>(index: &Index, homes: &'a [Home]) -> rusqlite::Result<Vec<Vec<&'a Home>>> {
    let groups = accounts(homes);
    if crate::homes::apps().is_none() {
        return Ok(groups);
    }
    by_name(index, groups)
}

fn by_name<'a>(index: &Index, groups: Vec<Vec<&'a Home>>) -> rusqlite::Result<Vec<Vec<&'a Home>>> {
    index.read(|c| {
        let mut names = HashMap::new();
        let mut rows: Vec<Vec<&Home>> = Vec::new();
        for group in groups {
            let home = group[0];
            let called = index::name_of(c, home.app.key(), &home.account)?;
            let at = match called.filter(|s| !s.is_empty()) {
                Some(name) => *names.entry((home.app, name.to_lowercase())).or_insert(rows.len()),
                None => rows.len(),
            };
            if at == rows.len() {
                rows.push(group);
            } else {
                rows[at].extend(group);
            }
        }
        Ok(rows)
    })
}

/// During a move from Windows, take the names the native apps already reported to Officina.
/// They stay in accounts.db. Never start an app against a read-only record home.
pub fn windows_names(index: &Index, homes: &[Home], records: &Path) -> Option<()> {
    let address = format!("http://127.0.0.1:{}", crate::settings::PORT);
    let config = ureq::Agent::config_builder().proxy(None).max_redirects(0).timeout_global(Some(Duration::from_secs(2)));
    let http: ureq::Agent = config.build().into();
    let read = |path: &str| -> Option<Value> {
        let mut answer = http.get(format!("{address}/api/{path}")).call().ok()?;
        serde_json::from_slice(&answer.body_mut().read_to_vec().ok()?).ok()
    };
    read("hello")?["officina"].as_str()?;
    let agents = read("agents?live=true")?;
    let rows = agents["homes"].as_array()?;
    index
        .write(|c| {
            for home in homes.iter().filter(|home| home.path.starts_with(records)) {
                let row = rows.iter().find(|row| {
                    row["app"] == home.app.key()
                        && row["homes"].as_array().is_some_and(|paths| paths.iter().any(|p| p == &home.account))
                });
                if let Some(name) = row.and_then(|row| name_in(row, "called")) {
                    index::put_name(c, home.app, &home.account, &name)?;
                }
            }
            Ok(())
        })
        .ok()
}

/// Given to the user only. Officina itself never starts a sign-in.
pub fn sign_in(home: &Home) -> String {
    let dir = home.path.file_name().unwrap_or_default().to_string_lossy();
    let command = match home.app {
        App::Claude if dir != ".claude" => format!("CLAUDE_CONFIG_DIR=~/{dir} claude auth login"),
        App::Claude => "claude auth login".into(),
        App::Codex if dir != ".codex" => format!("CODEX_HOME=~/{dir} codex login"),
        App::Codex => "codex login".into(),
        App::Antigravity => "agy login".into(),
    };
    format!("To sign in from your WSL home, run {command}")
}

/// The folder in officina's data where the apps are asked. What runs in one of this name is no agent, whichever officina asks.
pub const FOLDER: &str = "asks-for-limits";

/// What an app has told of an account: its limits, and as whom it is signed in, when it says so.
pub struct Told {
    pub limits: Result<Vec<Allowance>, String>,
    pub name: Option<String>,
}

/// Asks one account. `folder` is an empty one of officina's own, so that no project has a say in it.
pub fn ask(home: &Home, user: &Path, folder: &Path) -> Told {
    let mut name = None;
    let limits = heard(home, user, folder, &mut name, true);
    let at = when::now();
    Told { limits: limits.map(|all| all.into_iter().map(|one| Allowance { at, ..one }).collect()), name }
}

/// As whom one is signed in, without the limits.
pub fn name(home: &Home, user: &Path, folder: &Path) -> Option<String> {
    let mut name = None;
    let _ = heard(home, user, folder, &mut name, false);
    name
}

fn heard(home: &Home, user: &Path, folder: &Path, name: &mut Option<String>, limits: bool) -> Result<Vec<Allowance>, String> {
    let apps = crate::homes::apps();
    let user = apps.as_deref().unwrap_or(user);
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    match home.app {
        App::Claude => {
            let none = folder.join("no-tools.json");
            std::fs::write(&none, r#"{"mcpServers":{}}"#).map_err(|e| format!("{}: {e}", none.display()))?;
            let mut claude = Program::find("claude", "Claude Code")?.of(home, user, "CLAUDE_CONFIG_DIR", ".claude");
            claude.since(folder, CLAUDE_SINCE)?;
            // It says so on several lines, the last of which closes the whole.
            let status = claude.lines(folder, &["auth", "status", "--json"].map(String::from), &[], |line| line == "}");
            *name = status.ok().and_then(|lines| name_in(&serde_json::from_str(&lines.concat()).ok()?, "email"));
            if !limits {
                return Ok(Vec::new());
            }
            let words = ["-p", "/usage", "--output-format", "stream-json", "--verbose", "--no-session-persistence"];
            // Without the settings of anybody no hook runs, and no tool is started.
            let alone =
                ["--setting-sources", "", "--strict-mcp-config", "--mcp-config", &none.to_string_lossy()].map(String::from);
            let words: Vec<String> = words.map(String::from).into_iter().chain(alone).collect();
            of_claude(&claude.run(folder, &words, &[], |line| line["type"] == "result")?)
        }
        App::Codex => {
            let mut codex = Program::find("codex", "Codex")?.of(home, user, "CODEX_HOME", ".codex");
            let about = json!({"name": "officina", "title": "Officina", "version": env!("CARGO_PKG_VERSION")});
            let mut says = vec![
                json!({"id": 1, "method": "initialize", "params": {"clientInfo": about}}),
                json!({"method": "initialized"}),
                json!({"id": 3, "method": "account/read", "params": {"refreshToken": false}}),
            ];
            if limits {
                says.push(json!({"id": 2, "method": "account/rateLimits/read"}));
            }
            // The answers come in any order.
            let both = std::cell::Cell::new(0);
            let last = |line: &Value| {
                both.set(both.get() + usize::from(line["id"] == 2 || line["id"] == 3));
                both.get() == 1 + usize::from(limits)
            };
            let lines = codex.run(folder, &["app-server".into()], &says, last)?;
            *name = lines.iter().find(|line| line["id"] == 3).and_then(|line| name_in(&line["result"]["account"], "email"));
            if limits { of_codex(&lines) } else { Ok(Vec::new()) }
        }
        App::Antigravity => {
            let mut agy = Program::find("agy", "Antigravity")?;
            agy.since(folder, AGY_SINCE)?;
            if agy.since(folder, AGY_NAMES_SINCE).is_ok() {
                let status = agy.lines(folder, &["login", "--status"].map(String::from), &[], |_| true);
                *name = status.ok().and_then(|lines| signed_in(lines.last()?));
            }
            if !limits {
                return Ok(Vec::new());
            }
            of_antigravity(&agy.run(folder, &["usage".into(), "--json".into()], &[], |line| !line["status"].is_null())?)
        }
    }
}

/// `Signed in as mate@harbour.example (Google OAuth).`; whatever else is said names nobody.
fn signed_in(line: &str) -> Option<String> {
    let (name, way) = line.trim().strip_prefix("Signed in as ")?.split_once(" (")?;
    (way.ends_with(").") && !name.is_empty() && !name.contains(' ')).then(|| name.to_string())
}

fn name_in(told: &Value, field: &str) -> Option<String> {
    told[field].as_str().map(str::trim).filter(|name| !name.is_empty()).map(str::to_string)
}

struct Program {
    file: PathBuf,
    name: &'static str,
    home: Option<(&'static str, PathBuf)>,
}

impl Program {
    fn find(file: &str, name: &'static str) -> Result<Self, String> {
        let ends: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
        let places = std::env::var_os("PATH").unwrap_or_default();
        let files =
            std::env::split_paths(&places).flat_map(|place| ends.iter().map(move |end| place.join(format!("{file}{end}"))));
        let found = files.into_iter().find(|file| file.is_file());
        let found =
            found.ok_or_else(|| format!("Its program {file} was not found, and only that tells the limits of {name}."))?;
        Ok(Self { file: found, name, home: None })
    }

    /// The usual home is not named: Claude Code looks for its files elsewhere as soon as its variable is set.
    fn of(mut self, home: &Home, user: &Path, variable: &'static str, usual: &str) -> Self {
        self.home = (home.path != user.join(usual)).then(|| (variable, home.path.clone()));
        self
    }

    fn command(&self, folder: &Path, words: &[String]) -> Command {
        let mut command = Command::new(&self.file);
        command.args(words).current_dir(folder).stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::piped());
        // With a key it would answer for that and not for the account. The rest would tell it that an agent has started it.
        let foreign =
            ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"];
        for name in foreign.into_iter().chain([
            "CLAUDE_CONFIG_DIR",
            "CLAUDE_CODE_SESSION_ID",
            "CODEX_HOME",
            "CODEX_THREAD_ID",
            "OPENAI_API_KEY",
        ]) {
            command.env_remove(name);
        }
        // To ask is no reason to put another version in place.
        command.env("AGY_CLI_DISABLE_AUTO_UPDATE", "true").env("DISABLE_AUTOUPDATER", "1");
        if let Some(apps) = crate::homes::apps() {
            command.env("HOME", apps);
        }
        if let Some((variable, path)) = &self.home {
            command.env(variable, path);
        }
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
            std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
        }
        command
    }

    fn since(&self, folder: &Path, first: [u32; 3]) -> Result<(), String> {
        let said = self.lines(folder, &["--version".into()], &[], |_| true)?.join(" ");
        if number(&said).is_some_and(|version| version >= first) {
            return Ok(());
        }
        Err(format!(
            "{} tells its limits from version {} on; here is {}.",
            self.name,
            first.map(|n| n.to_string()).join("."),
            short(&said)
        ))
    }

    /// Runs it, says what there is to say, and gives the line that is wanted, with those before it.
    fn run(
        &mut self,
        folder: &Path,
        words: &[String],
        says: &[Value],
        last: impl Fn(&Value) -> bool,
    ) -> Result<Vec<Value>, String> {
        let read = |line: &str| serde_json::from_str::<Value>(line).unwrap_or_default();
        let lines = self.lines(folder, words, says, |line| last(&read(line)))?;
        Ok(lines.iter().map(|line| read(line)).collect())
    }

    fn lines(&self, folder: &Path, words: &[String], says: &[Value], last: impl Fn(&str) -> bool) -> Result<Vec<String>, String> {
        /// It ends with officina's question, whatever became of that.
        struct Ended(Child);
        impl Drop for Ended {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let started = self.command(folder, words).spawn().map_err(|e| format!("{} could not be started: {e}", self.name))?;
        let mut started = Ended(started);
        let mut asks = started.0.stdin.take();
        let said = started.0.stdout.take().ok_or("no answer can be heard")?;
        let (send, heard) = channel();
        std::thread::spawn(move || BufReader::new(said).lines().map_while(Result::ok).try_for_each(|line| send.send(line)));
        for line in says {
            // When it has ended already, the lines it gave say why.
            let _ = asks.as_mut().map(|asks| writeln!(asks, "{line}").and_then(|()| asks.flush()));
        }
        if says.is_empty() {
            asks = None;
        }
        let begin = Instant::now();
        let mut lines = Vec::new();
        loop {
            match heard.recv_timeout(LONGEST.saturating_sub(begin.elapsed())) {
                Ok(line) => {
                    let done = last(&line);
                    lines.push(line);
                    if done {
                        // Its own end is awaited for a moment, so that it can put away what it had open.
                        drop(asks);
                        let until = Instant::now() + Duration::from_secs(5);
                        while Instant::now() < until && matches!(started.0.try_wait(), Ok(None)) {
                            std::thread::sleep(Duration::from_millis(50));
                        }
                        return Ok(lines);
                    }
                }
                Err(RecvTimeoutError::Timeout) => return Err(format!("{} did not answer within a minute.", self.name)),
                Err(RecvTimeoutError::Disconnected) => return Err(unread(self.name, &lines.join(" "))),
            }
        }
    }
}

fn number(version: &str) -> Option<[u32; 3]> {
    version.split_whitespace().find_map(|word| {
        let mut parts = word.split('.').map(|part| part.parse().ok());
        Some([parts.next()??, parts.next()??, parts.next()??])
    })
}

/// What an app said, short enough to be shown, and without what looks like an address of somebody.
fn short(said: &str) -> String {
    let words = said.split_whitespace().filter(|word| !word.contains('@'));
    let said: String = words.collect::<Vec<_>>().join(" ").chars().take(160).collect();
    if said.is_empty() { "nothing".into() } else { said }
}

fn unread(name: &str, said: &str) -> String {
    format!("The answer of {name} could not be read. It said: {}", short(said))
}

const WEEK: i64 = 7 * 24 * 60;
const HOURS: i64 = 5 * 60;

fn limit(name: &str, minutes: i64, percent: f64, until: Option<i64>, plan: Option<&str>) -> Allowance {
    Allowance { name: name.into(), minutes, until, percent, plan: plan.map(str::to_string), at: 0, about: None }
}

/// The report that comes with the answer to `/usage`. It is described in the reference of Claude's Agent SDK.
fn of_claude(lines: &[Value]) -> Result<Vec<Allowance>, String> {
    let report = lines.iter().map(|line| &line["usage_report"]).find(|report| !report.is_null());
    let said = || {
        let result = lines.iter().rev().find_map(|line| line["result"].as_str());
        unread("Claude Code", result.unwrap_or_default())
    };
    let limits = report.map(|report| &report["rate_limits"]["limits"]).ok_or_else(said)?;
    if limits.is_null() {
        return Err("Claude Code could not get the limits of this account.".into());
    }
    let read = |one: &Value| {
        let model = one["scope"]["model"]["display_name"].as_str().or(one["scope"]["surface"]["display_name"].as_str());
        // By its kind; one that is not known yet is shown by the word that Claude Code has for it.
        let (name, minutes) = match one["kind"].as_str()? {
            "session" => (model.unwrap_or("All models"), HOURS),
            "weekly_all" => ("All models", WEEK),
            "weekly_scoped" => (model?, WEEK),
            other => (model.unwrap_or(other), if one["group"] == "weekly" { WEEK } else { 0 }),
        };
        Some(limit(name, minutes, one["percent"].as_f64()?, one["resets_at"].as_str().and_then(when::parse), None))
    };
    let all: Option<Vec<_>> = limits.as_array().and_then(|limits| limits.iter().map(read).collect());
    all.ok_or_else(said)
}

/// The answer to `account/rateLimits/read` of Codex' app server. Of what else it holds nothing is taken.
fn of_codex(lines: &[Value]) -> Result<Vec<Allowance>, String> {
    let answer = lines.iter().find(|line| line["id"] == 2).unwrap_or(&Value::Null);
    if let Some(wrong) = answer["error"]["message"].as_str() {
        return Err(format!("Codex could not get the limits of this account: {}", short(wrong)));
    }
    let result = &answer["result"];
    let each: Vec<&Value> = match result["rateLimitsByLimitId"].as_object() {
        Some(all) if !all.is_empty() => all.values().collect(),
        _ => vec![&result["rateLimits"]],
    };
    let mut found = Vec::new();
    for one in each {
        let name = one["limitName"].as_str().or(one["limitId"].as_str()).unwrap_or("codex");
        for part in [&one["primary"], &one["secondary"]].into_iter().filter(|part| !part.is_null()) {
            let (Some(percent), Some(minutes)) = (part["usedPercent"].as_f64(), part["windowDurationMins"].as_i64()) else {
                return Err(unread("Codex", "a limit without its use or its length"));
            };
            let until = part["resetsAt"].as_i64().map(|seconds| seconds * 1000);
            found.push(limit(name, minutes, percent, until, one["planType"].as_str()));
        }
    }
    if found.is_empty() { Err("Codex named no limit of this account.".into()) } else { Ok(found) }
}

/// The answer to `agy usage --json`. It tells what is left; here as everywhere stands what is used.
fn of_antigravity(lines: &[Value]) -> Result<Vec<Allowance>, String> {
    let answer = lines.iter().find(|line| !line["status"].is_null()).unwrap_or(&Value::Null);
    let said = || unread("Antigravity", answer["response"].as_str().or(answer["error"].as_str()).unwrap_or_default());
    let groups = answer["command"]["data"]["groups"].as_array().filter(|_| answer["status"] == "SUCCESS").ok_or_else(said)?;
    let mut found = Vec::new();
    for group in groups {
        for bucket in group["buckets"].as_array().ok_or_else(said)?.iter().filter(|bucket| bucket["disabled"] != true) {
            let id = bucket["id"].as_str().ok_or_else(said)?;
            let left = bucket["remaining_fraction"].as_f64().ok_or_else(said)?;
            let until = Some(bucket["reset_time"].as_str().and_then(when::parse).ok_or_else(said)?);
            let known = matches!(id, "gemini-weekly" | "gemini-5h" | "3p-weekly" | "3p-5h");
            let minutes = match bucket["window"].as_str() {
                Some("weekly") => WEEK,
                Some("5h") => HOURS,
                _ => 0,
            };
            let name = if known { &group["name"] } else { &bucket["name"] }.as_str().unwrap_or(id);
            let about = group["description"].as_str().map(str::to_string);
            found.push(Allowance { about, ..limit(name, minutes, (1.0 - left).clamp(0.0, 1.0) * 100.0, until, None) });
        }
    }
    if found.is_empty() { Err("Antigravity named no limit of this account.".into()) } else { Ok(found) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(all: Result<Vec<Allowance>, String>) -> Vec<(String, i64, f64, Option<i64>)> {
        all.unwrap().into_iter().map(|one| (one.name, one.minutes, (one.percent * 10.0).round() / 10.0, one.until)).collect()
    }
    const NOON: &str = "2026-01-02T12:00:00+00:00";

    #[test]
    fn claude_tells_every_limit_by_its_kind() {
        let row = |kind: &str, group: &str, percent: f64, scope: Value| json!({"kind": kind, "group": group, "percent": percent, "resets_at": NOON, "scope": scope, "severity": "normal", "is_active": true});
        let lines = |limits: Value| {
            vec![
                json!({"type": "system"}),
                json!({"type": "assistant", "usage_report": {"session": {}, "rate_limits": {"limits": limits}}}),
                json!({"type": "result", "result": "You are at the pier"}),
            ]
        };
        let model = json!({"model": {"display_name": "Lantern"}, "surface": null});
        let rows = json!([
            row("session", "session", 7.0, Value::Null),
            row("weekly_all", "weekly", 61.0, Value::Null),
            row("weekly_scoped", "weekly", 12.0, model),
            row("tidal", "monthly", 3.0, Value::Null)
        ]);
        let at = when::parse(NOON);
        let right =
            [("All models", 300, 7.0, at), ("All models", 10080, 61.0, at), ("Lantern", 10080, 12.0, at), ("tidal", 0, 3.0, at)];
        assert_eq!(
            told(of_claude(&lines(rows))),
            right.map(|(name, minutes, percent, at)| (name.to_string(), minutes, percent, at))
        );
        assert_eq!(of_claude(&lines(json!([]))), Ok(vec![]), "a plan without limits");
        assert!(of_claude(&lines(Value::Null)).unwrap_err().contains("could not get"));
        assert!(
            of_claude(&lines(json!([{"kind": "weekly_all"}])))
                .unwrap_err()
                .ends_with("could not be read. It said: You are at the pier")
        );
        assert!(
            of_claude(&[json!({"type": "result", "result": "Write to mate@harbour.example"})]).unwrap_err().ends_with("Write to")
        );
    }

    #[test]
    fn codex_tells_every_limit_by_its_id() {
        let part = |percent: f64, minutes: i64| json!({"usedPercent": percent, "windowDurationMins": minutes, "resetsAt": 1000});
        let limits = json!({"codex": {"limitId": "codex", "limitName": null, "primary": part(20.0, 300), "secondary": part(5.0, 10080), "planType": "harbour"}, "x": {"limitId": "x", "limitName": "Lantern", "primary": part(1.0, 10080), "secondary": null}});
        let lines = [
            json!({"id": 1, "result": {}}),
            json!({"id": 2, "result": {"accountId": "never read", "rateLimits": limits["codex"], "rateLimitsByLimitId": limits}}),
        ];
        let all = of_codex(&lines).unwrap();
        assert!(!format!("{all:?}").contains("never read"));
        assert_eq!(all[0].plan.as_deref(), Some("harbour"));
        let right = [("codex", 300, 20.0), ("codex", 10080, 5.0), ("Lantern", 10080, 1.0)];
        assert_eq!(told(Ok(all)), right.map(|(name, minutes, percent)| (name.to_string(), minutes, percent, Some(1_000_000))));
        assert!(of_codex(&[json!({"id": 2, "error": {"message": "not signed in"}})]).unwrap_err().ends_with("not signed in"));
        assert!(of_codex(&[json!({"id": 2, "result": {}})]).is_err());
    }

    #[test]
    fn antigravity_tells_what_is_left_and_officina_what_is_used() {
        let bucket = |id: &str, window: &str, left: f64| json!({"id": id, "name": "Its own name", "window": window, "remaining_fraction": left, "reset_time": "2026-01-02T12:00:00Z"});
        let answer = |status: &str, buckets: Value| {
            vec![
                json!({"status": status, "response": "Sign in at the pier", "command": {"data": {"groups": [{"name": "Boats", "description": "Oars and sails", "buckets": buckets}]}}}),
            ]
        };
        let at = when::parse(NOON);
        let all =
            json!([bucket("gemini-weekly", "weekly", 0.9949), bucket("gemini-5h", "5h", 1.0), bucket("tide", "moon", 0.25)]);
        let right = [("Boats", 10080, 0.5, at), ("Boats", 300, 0.0, at), ("Its own name", 0, 75.0, at)];
        assert_eq!(
            told(of_antigravity(&answer("SUCCESS", all))),
            right.map(|(name, minutes, percent, at)| (name.to_string(), minutes, percent, at))
        );
        let about = of_antigravity(&answer("SUCCESS", json!([bucket("gemini-5h", "5h", 1.0)]))).unwrap().remove(0).about;
        assert_eq!(about.as_deref(), Some("Oars and sails"));
        let wrong = "The answer of Antigravity could not be read. It said: Sign in at the pier";
        assert_eq!(of_antigravity(&answer("ERROR", json!([]))).unwrap_err(), wrong);
        assert_eq!(of_antigravity(&answer("SUCCESS", json!([{"id": "gemini-5h", "window": "5h"}]))).unwrap_err(), wrong);
    }

    #[test]
    fn only_a_version_that_answers_is_asked() {
        assert!(number("2.1.358 (Claude Code)").unwrap() >= CLAUDE_SINCE && number("1.10.0").unwrap() >= AGY_SINCE);
        assert!(number("1.5.21\n").unwrap() < AGY_SINCE);
        assert_eq!(number("unknown"), None);
    }

    #[test]
    fn the_app_and_the_command_line_of_antigravity_are_one_account() {
        let home = |app, path: &str| Home { app, path: path.into(), account: path.rsplit('/').next().unwrap().into() };
        let homes = [
            home(App::Claude, "/u/.claude"),
            home(App::Antigravity, "/u/.gemini/antigravity"),
            home(App::Codex, "/u/.codex"),
            home(App::Antigravity, "/u/.gemini/antigravity-cli"),
            home(App::Antigravity, "/other/antigravity-cli"),
        ];
        let all: Vec<Vec<usize>> = accounts(&homes)
            .iter()
            .map(|one| one.iter().map(|home| homes.iter().position(|own| own.path == home.path).unwrap()).collect())
            .collect();
        assert_eq!(all, [vec![0], vec![1, 3], vec![2], vec![4]]);
    }

    #[test]
    fn only_names_reported_for_the_same_app_join_homes() {
        let data = std::env::temp_dir().join(format!("officina-names-{}", std::process::id()));
        std::fs::create_dir_all(&data).unwrap();
        let index = Index::open(&data).unwrap();
        let at = |app, path: &str| Home { app, path: path.into(), account: path.into() };
        let homes = [
            at(App::Claude, "/records/.claude"),
            at(App::Claude, "/records/.claude2"),
            at(App::Claude, "/apps/.claude"),
            at(App::Claude, "/apps/.claude2"),
            at(App::Codex, "/apps/.codex"),
        ];
        index
            .write(|c| {
                for n in [0, 3, 4] {
                    index::put_name(c, homes[n].app, &homes[n].account, "mate@harbour.example")?;
                }
                Ok(())
            })
            .unwrap();
        let rows = by_name(&index, accounts(&homes)).unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0], [&homes[0], &homes[3]]);
        assert!(sign_in(&homes[3]).ends_with("CLAUDE_CONFIG_DIR=~/.claude2 claude auth login"));
        drop(index);
        std::fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn nothing_but_the_name_is_taken() {
        assert_eq!(name_in(&json!({"email": " mate@harbour.example ", "orgId": "7"}), "email").unwrap(), "mate@harbour.example");
        assert_eq!(signed_in("Signed in as mate@harbour.example (Google OAuth).").unwrap(), "mate@harbour.example");
        for other in
            ["Not signed in.", "Signed in as", "Signed in as a mate of the harbour (Google OAuth).", "", "mate@harbour.example"]
        {
            assert_eq!(signed_in(other), None, "{other}");
        }
        assert_eq!((name_in(&json!({"loggedIn": false}), "email"), name_in(&Value::Null, "email")), (None, None));
    }

    /// Not a test: the program that `a_program_is_heard_until_the_wanted_line` starts.
    #[test]
    #[ignore = "started by another test"]
    fn answers_and_waits() {
        println!("\n{{\"id\": 1}}");
        let mut asked = String::new();
        let _ = std::io::stdin().read_line(&mut asked);
        println!("\n{{\"id\": 2, \"asked\": {}, \"key\": {}}}", asked.trim(), std::env::var_os("ANTHROPIC_API_KEY").is_some());
        // It would stay, as a server does.
        std::thread::sleep(Duration::from_secs(120));
    }

    #[test]
    fn a_program_is_heard_until_the_wanted_line() {
        let mut own = Program { file: std::env::current_exe().unwrap(), name: "It", home: None };
        let words = ["--exact", "limits::tests::answers_and_waits", "--ignored", "--nocapture"].map(String::from);
        let begin = Instant::now();
        let heard = own.run(&std::env::temp_dir(), &words, &[json!({"what": "limits"})], |line| line["id"] == 2).unwrap();
        assert_eq!(heard.last().unwrap()["asked"]["what"], "limits");
        assert_eq!(heard.last().unwrap()["key"], false);
        assert!(begin.elapsed() < Duration::from_secs(30), "and it is ended then");
    }
}
