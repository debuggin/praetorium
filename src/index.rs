//! Praetorium's own index: what the readers took from the apps' files, so that each byte is read once.
//!
//! The folders' repositories come from the machine that holds them. The index can be made anew.

use crate::homes::App;
use rusqlite::{Connection, OptionalExtension, Result, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Goes up when the tables or what the readers take change; an index of another version is made anew.
const VERSION: i64 = 16;

const TABLES: &str = "
CREATE TABLE file(path TEXT PRIMARY KEY, stamp TEXT NOT NULL, at INTEGER NOT NULL, line INTEGER NOT NULL, doing TEXT NOT NULL, updated INTEGER) WITHOUT ROWID;
-- A new agent must never inherit a deleted agent's place in a check of running programs.
CREATE TABLE agent(
    rowid INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE, app TEXT NOT NULL, account TEXT NOT NULL, sub INTEGER NOT NULL DEFAULT 0, parent TEXT, name TEXT, role TEXT,
    model TEXT, cwd TEXT, project TEXT, prompt TEXT, latest TEXT, started INTEGER, updated INTEGER, turn TEXT, file TEXT, last_line TEXT, turned INTEGER, scripted INTEGER NOT NULL DEFAULT 0,
    name_source INTEGER NOT NULL DEFAULT 0);
-- What calls are counted by, without the long prompts beside it.
CREATE INDEX agent_about ON agent(id, account, project);
CREATE INDEX agent_updated ON agent(updated);
CREATE INDEX agent_parent ON agent(parent);
CREATE INDEX agent_file ON agent(file);
CREATE INDEX agent_work ON agent(app) WHERE turn = 'open';
CREATE TABLE call(
    n INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, agent TEXT NOT NULL, app TEXT NOT NULL, model TEXT, tool TEXT NOT NULL,
    name TEXT NOT NULL, at INTEGER NOT NULL, took INTEGER, state INTEGER NOT NULL, args TEXT NOT NULL, answer TEXT, line INTEGER);
CREATE INDEX call_agent ON call(agent);
-- Which failures of a tool are told by its marks.
CREATE INDEX call_end ON call(state, tool, app, at);
CREATE INDEX call_about ON call(at, agent, app, model, tool, name, state);
CREATE VIRTUAL TABLE words USING fts5(args, answer, content='call', content_rowid='n');
CREATE TRIGGER call_in AFTER INSERT ON call BEGIN INSERT INTO words(rowid, args, answer) VALUES(new.n, new.args, new.answer); END;
CREATE TRIGGER call_new AFTER UPDATE OF args, answer ON call BEGIN
    INSERT INTO words(words, rowid, args, answer) VALUES('delete', old.n, old.args, old.answer);
    INSERT INTO words(rowid, args, answer) VALUES(new.n, new.args, new.answer); END;
-- Commands that may start another agent, until they are answered; and the agents whose ids such a command printed.
CREATE TABLE launch(id TEXT PRIMARY KEY, agent TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE told(child TEXT, agent TEXT, since INTEGER, until INTEGER, PRIMARY KEY(child, agent)) WITHOUT ROWID;
-- The calls by which an agent started one of its own subagents, and those that had handed in their answer.
CREATE TABLE spawn(id TEXT PRIMARY KEY, agent TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE handed(child TEXT PRIMARY KEY, at INTEGER NOT NULL) WITHOUT ROWID;
-- The answers of models whose tokens are counted, by their own ids, so that one that stands in several records counts once;
-- and the tokens of each agent, model and label in every five minutes.
CREATE TABLE counted(id TEXT PRIMARY KEY, output INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE used(at INTEGER, agent TEXT, model TEXT, fresh INTEGER NOT NULL, cached INTEGER NOT NULL, written INTEGER NOT NULL,
    output INTEGER NOT NULL, answers INTEGER NOT NULL, label TEXT, PRIMARY KEY(at, agent, model, label)) WITHOUT ROWID;
CREATE TABLE linked(id TEXT PRIMARY KEY, stamp TEXT NOT NULL, links TEXT NOT NULL) WITHOUT ROWID;
";

/// What only running programs can tell us stays in `accounts.db` when the index is made anew.
const ACCOUNTS: &str = "
-- Who started an agent, from the process tree or its environment.
CREATE TABLE IF NOT EXISTS apps.started_by(child TEXT PRIMARY KEY, parent TEXT NOT NULL) WITHOUT ROWID;
-- Antigravity closes its files even while thinking. Keep the program seen holding each unfinished conversation.
CREATE TABLE IF NOT EXISTS apps.antigravity(id TEXT PRIMARY KEY, side INTEGER NOT NULL, pid INTEGER NOT NULL, started INTEGER NOT NULL) WITHOUT ROWID;
-- What an app last said of the limits of an account.
CREATE TABLE IF NOT EXISTS apps.allowance(app TEXT, account TEXT, name TEXT, minutes INTEGER, used REAL NOT NULL, until INTEGER,
    plan TEXT, at INTEGER NOT NULL, about TEXT, PRIMARY KEY(app, account, name, minutes)) WITHOUT ROWID;
-- When the app was asked, as whom one is signed in and why the limits could not be read.
CREATE TABLE IF NOT EXISTS apps.called(app TEXT, account TEXT, at INTEGER NOT NULL, name TEXT, wrong TEXT,
    PRIMARY KEY(app, account)) WITHOUT ROWID;
";

/// Claude's names in increasing order of precedence, even across separate readings.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum NameSource {
    #[default]
    Automatic,
    Session,
    Given,
}

/// What is known of an agent; what is not told stays as it was.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Agent {
    pub id: String,
    pub sub: bool,
    pub parent: Option<String>,
    pub name: Option<String>,
    pub name_source: NameSource,
    pub role: Option<String>,
    pub model: Option<String>,
    pub cwd: Option<String>,
    /// The first thing it was asked, and the last.
    pub prompt: Option<String>,
    pub latest: Option<String>,
    pub started: Option<i64>,
    pub updated: Option<i64>,
    /// Whether it is in the middle of its work, by its own record.
    pub turn: Option<Turn>,
    /// The last line the agent itself gave on ending this turn.
    pub last_line: Option<String>,
    pub turned: Option<i64>,
    pub scripted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Open,
    Done,
    Killed,
}

impl Turn {
    pub fn key(self) -> &'static str {
        match self {
            Turn::Open => "open",
            Turn::Done => "done",
            Turn::Killed => "killed",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub id: String,
    pub model: Option<String>,
    pub tool: &'static str,
    pub name: String,
    pub at: i64,
    pub args: String,
    pub answer: Option<Answer>,
    /// The line of its file it stands in, or the number of the step.
    pub line: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub at: Option<i64>,
    pub end: End,
    pub text: String,
}

/// How a call ended, with its number in the index, where 0 is a call that has no answer yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Answered = 1,
    /// The tool broke, was away or didn't answer.
    Failed = 2,
    /// The tool said no.
    Refused = 3,
    /// The app didn't make the call, or cut it off.
    NotRun = 4,
    /// It failed or was refused, and the record doesn't say which.
    Untold = 5,
}

/// So many milliseconds of tokens are one sum.
pub const SLOT: i64 = 300_000;

/// The tokens of one answer of a model.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Used {
    pub id: String,
    pub model: Option<String>,
    /// What the app calls this variant, including the effort or role.
    pub label: Option<String>,
    pub at: i64,
    /// What was read anew, what came from the cache, and what was put into it.
    pub fresh: i64,
    pub cached: i64,
    pub written: i64,
    /// With what the model thought.
    pub output: i64,
}

impl Used {
    /// Adds it to those of a reading. An answer may come in several parts that all name its tokens, the last all of them.
    pub fn join(self, all: &mut Vec<Used>) {
        match all.last_mut().filter(|last| last.id == self.id) {
            Some(last) => last.output = last.output.max(self.output),
            None if self.fresh + self.cached + self.written + self.output > 0 => all.push(self),
            None => {}
        }
    }
}

/// How much of a limit is used, as the app itself was told.
#[derive(Debug, Clone, PartialEq)]
pub struct Allowance {
    pub name: String,
    /// So long the limit counts, and when it begins anew.
    pub minutes: i64,
    pub until: Option<i64>,
    pub percent: f64,
    pub plan: Option<String>,
    pub at: i64,
    /// What it holds for, in the words of the app.
    pub about: Option<String>,
}

/// What one reading of one file gave.
#[derive(Debug, Default)]
pub struct Batch {
    pub agent: Agent,
    pub calls: Vec<Call>,
    /// Answers to calls that an earlier reading had seen, by the id of the call.
    pub answers: Vec<(String, Answer)>,
    pub launches: Vec<(String, i64)>,
    /// The answer to a launch: its id, when, and the ids of agents in it.
    pub told: Vec<(String, i64, Vec<String>)>,
    pub spawns: Vec<String>,
    pub handed: Vec<(String, i64)>,
    pub used: Vec<Used>,
    pub allowances: Vec<Allowance>,
}

/// A step that an agent has begun and that has no result yet: a command, a file, a call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Doing {
    pub id: String,
    /// The message that asked for it: a later one shows that it is over.
    pub message: String,
    pub tool: String,
    /// The command, path or question itself, and what the agent said it is for.
    pub text: String,
    pub note: Option<String>,
    /// Only explicit calls for user input carry questions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<String>,
    pub at: i64,
}

/// Where the reading of a file stands: how far, how many lines that is, and what was not over there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stand {
    pub at: i64,
    pub line: i64,
    pub doing: Vec<Doing>,
    /// The latest message time in the transcript up to this position.
    pub updated: Option<i64>,
}

/// `stamp` changes when the file does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mark {
    pub stamp: String,
    pub stand: Stand,
}

pub struct Index {
    file: PathBuf,
    writer: Mutex<Connection>,
    readers: Mutex<Vec<Connection>>,
    /// Which agent started which, and the numbers of records it was made from.
    kin: Mutex<Kin>,
}

type Kin = ([i64; 4], Arc<HashMap<String, String>>);

fn attach(c: &Connection, index: &Path) -> Result<()> {
    c.execute("ATTACH ?1 AS apps", [index.with_file_name("accounts.db").to_string_lossy()]).map(drop)
}

fn open_accounts(writer: &Connection, file: &Path, version: i64) -> Result<()> {
    attach(writer, file)?;
    writer.execute_batch(&format!("PRAGMA apps.journal_mode=WAL; {ACCOUNTS}"))?;
    let changes = writer.unchecked_transaction()?;
    let has_reason = "SELECT count(*) > 0 FROM pragma_table_info('called', 'apps') WHERE name = 'wrong'";
    let mut older = !changes.query_row(has_reason, [], |r| r.get::<_, bool>(0))?;
    if older {
        changes.execute_batch("ALTER TABLE apps.called ADD COLUMN wrong TEXT")?;
    }
    for (table, columns) in [("started_by", ""), ("allowance", ""), ("called", "(app, account, at, name)")] {
        // Before version 6 the account columns varied. started_by has always had the same two.
        if version < 6 && table != "started_by" {
            continue;
        }
        let there = "SELECT count(*) > 0 FROM main.sqlite_master WHERE type = 'table' AND name = ?1";
        if changes.query_row(there, [table], |r| r.get(0))? {
            changes.execute_batch(&format!(
                "INSERT OR IGNORE INTO apps.{table}{columns} SELECT * FROM main.{table}; DROP TABLE main.{table};"
            ))?;
            older |= table == "called";
        }
    }
    if older {
        changes.execute_batch(
            "UPDATE apps.called SET wrong = 'The result of the last limits check was not recorded.'
             WHERE at > 0 AND wrong IS NULL AND NOT EXISTS
             (SELECT 1 FROM apps.allowance WHERE app = called.app AND account = called.account)",
        )?;
    }
    changes.commit()
}

impl Index {
    pub fn open(folder: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let file = folder.join("index.db");
        let version = |c: &Connection| c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0));
        let mut writer = Connection::open(&file)?;
        let previous = version(&writer);
        if !matches!(previous, Ok(0 | VERSION)) {
            if let Ok(v) = previous {
                open_accounts(&writer, &file, v)?;
            }
            drop(writer);
            // Leave the old version in place until its side files are gone too.
            for end in ["-shm", "-wal", ""] {
                if let Err(e) = std::fs::remove_file(folder.join(format!("index.db{end}")))
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    return Err(format!("Cannot replace index.db{end} to rebuild the index. {e}").into());
                }
            }
            writer = Connection::open(&file)?;
        }
        writer.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        match version(&writer)? {
            0 => writer.execute_batch(&format!("BEGIN; {TABLES} PRAGMA user_version={VERSION}; COMMIT;"))?,
            VERSION => {}
            other => return Err(format!("Cannot use index version {other}. This version of Praetorium needs {VERSION}.").into()),
        }
        // An existing index can learn the repositories without reading the records again.
        writer.execute_batch(
            "CREATE INDEX IF NOT EXISTS agent_cwd ON agent(cwd);
             CREATE TABLE IF NOT EXISTS repository(cwd TEXT PRIMARY KEY, root TEXT, project TEXT NOT NULL) WITHOUT ROWID;",
        )?;
        open_accounts(&writer, &file, VERSION)?;
        Ok(Self { file, writer: Mutex::new(writer), readers: Mutex::default(), kin: Mutex::default() })
    }

    pub fn read<T>(&self, ask: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let idle = self.readers.lock().unwrap().pop();
        let reader = match idle {
            Some(reader) => reader,
            None => {
                let reader = Connection::open(&self.file)?;
                attach(&reader, &self.file)?;
                reader.execute_batch("PRAGMA query_only=1; PRAGMA busy_timeout=5000;")?;
                reader
            }
        };
        let answer = ask(&reader);
        self.readers.lock().unwrap().push(reader);
        answer
    }

    /// Which agent started which, for all of them. It is made anew when there are more records that tell of it.
    pub fn parents(&self) -> Result<Arc<HashMap<String, String>>> {
        self.read(|c| {
            let mut counts = [0; 4];
            for (count, table) in counts.iter_mut().zip(["agent", "spawn", "told", "started_by"]) {
                *count = c.prepare_cached(&format!("SELECT count(*) FROM {table}"))?.query_row([], |r| r.get(0))?;
            }
            let known = self.kin.lock().unwrap().clone();
            if known.0 == counts {
                return Ok(known.1);
            }
            let mut all = c.prepare_cached(&format!("SELECT a.id, {PARENT} FROM agent a"))?;
            let pairs = all.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))?;
            let made = pairs
                .filter_map(|pair| pair.map(|(id, parent)| Some((id, parent?))).transpose())
                .collect::<Result<HashMap<_, _>>>()?;
            let made = Arc::new(made);
            *self.kin.lock().unwrap() = (counts, made.clone());
            Ok(made)
        })
    }

    pub fn write<T>(&self, change: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut writer = self.writer.lock().unwrap();
        let all = writer.transaction()?;
        let answer = change(&all)?;
        all.commit()?;
        Ok(answer)
    }

    /// A removal and an arrival can leave all four counts in the parent cache unchanged.
    pub(crate) fn remove_agents(&self, change: impl FnOnce(&Connection) -> Result<usize>) -> Result<usize> {
        let removed = self.write(change)?;
        if removed > 0 {
            self.forget_parents();
        }
        Ok(removed)
    }

    pub(crate) fn forget_parents(&self) {
        *self.kin.lock().unwrap() = Kin::default();
    }

    pub fn marks(&self) -> Result<HashMap<String, Mark>> {
        self.read(|c| {
            let mut all = c.prepare("SELECT path, stamp, at, line, doing, updated FROM file")?;
            all.query_map([], mark)?.collect()
        })
    }

    pub fn marks_of(&self, files: &[PathBuf]) -> Result<HashMap<String, Mark>> {
        // The log beside a database speaks of the database, and the summaries have a mark of their own.
        let mut names: Vec<String> =
            files.iter().map(|file| file.to_string_lossy().trim_end_matches("-wal").to_string()).collect();
        names.extend(
            files.iter().filter_map(|file| Some(file.parent()?.join("conversation_summaries.db").to_string_lossy().to_string())),
        );
        self.read(|c| {
            let mut one = c.prepare_cached("SELECT path, stamp, at, line, doing, updated FROM file WHERE path = ?1")?;
            let found = names.iter().map(|name| one.query_row([name], mark).optional());
            found.filter_map(Result::transpose).collect()
        })
    }

    /// Tool and name of calls that are known by their ids.
    pub fn named(&self, ids: &[&String]) -> Result<Vec<(String, String)>> {
        self.read(|c| {
            let mut one = c.prepare_cached("SELECT tool, name FROM call WHERE id = ?1")?;
            ids.iter().filter_map(|id| one.query_row([id], |r| Ok((r.get(0)?, r.get(1)?))).optional().transpose()).collect()
        })
    }

    /// The calls and launches without an answer, by the file of their agent.
    pub fn waiting(&self) -> Result<HashMap<String, Vec<String>>> {
        self.read(|c| {
            let mut all = c.prepare(
                "SELECT a.file, c.id FROM call c JOIN agent a ON a.id = c.agent WHERE c.state = 0 AND a.file IS NOT NULL
                 UNION ALL SELECT a.file, l.id FROM launch l JOIN agent a ON a.id = l.agent WHERE a.file IS NOT NULL",
            )?;
            let mut waiting: HashMap<String, Vec<String>> = HashMap::new();
            for pair in all.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? {
                let (file, id): (String, String) = pair?;
                waiting.entry(file).or_default().push(id);
            }
            Ok(waiting)
        })
    }

    /// Puts in what a reading gave, together with where it stands, so that both are there or neither.
    pub fn put(&self, app: App, account: &str, file: &str, project: Option<&str>, batch: &Batch, mark: &Mark) -> Result<()> {
        self.write(|c| {
            put_mark(c, file, mark)?;
            if batch.agent.id.is_empty() {
                return Ok(());
            }
            let agent = &batch.agent.id;
            // Codex names its model only where a turn begins. What comes before the first name in this reading belongs to the
            // model that held at the end of the last one.
            let held: Option<String> = c
                .prepare_cached("SELECT model FROM agent WHERE id = ?1")?
                .query_row([agent], |r| r.get(0))
                .optional()?
                .flatten();
            put_agent(c, app, account, Some(file), project, &batch.agent)?;
            for call in &batch.calls {
                // A copied conversation holds the calls of the first one again: they stay with that.
                c.prepare_cached(
                    "INSERT INTO call(id, agent, app, model, tool, name, at, state, args, line) VALUES(?1,?2,?3,?4,?5,?6,?7,0,?8,?9)
                     ON CONFLICT(id) DO NOTHING",
                )?
                .execute(params![
                    call.id,
                    agent,
                    app.key(),
                    call.model.as_ref().or(held.as_ref()),
                    call.tool,
                    call.name,
                    call.at,
                    call.args,
                    call.line
                ])?;
                if let Some(answer) = &call.answer {
                    put_answer(c, &call.id, answer)?;
                }
            }
            for (id, answer) in &batch.answers {
                put_answer(c, id, answer)?;
            }
            for (id, at) in &batch.launches {
                c.prepare_cached("INSERT OR IGNORE INTO launch VALUES(?1,?2,?3)")?.execute(params![id, agent, at])?;
            }
            for (id, until, children) in &batch.told {
                let since: Option<i64> =
                    c.query_row("DELETE FROM launch WHERE id = ?1 RETURNING at", [id], |r| r.get(0)).optional()?;
                let Some(since) = since else { continue };
                for child in children.iter().filter(|child| *child != agent) {
                    c.prepare_cached("INSERT OR IGNORE INTO told VALUES(?1,?2,?3,?4)")?
                        .execute(params![child, agent, since, until])?;
                }
            }
            for id in &batch.spawns {
                c.prepare_cached("INSERT OR IGNORE INTO spawn VALUES(?1,?2)")?.execute(params![id, agent])?;
            }
            for (child, at) in &batch.handed {
                c.prepare_cached("INSERT INTO handed VALUES(?1,?2) ON CONFLICT(child) DO UPDATE SET at=max(at, excluded.at)")?
                    .execute(params![child, at])?;
            }
            for used in &batch.used {
                put_used(c, agent, used, held.as_ref())?;
            }
            for allowance in &batch.allowances {
                put_allowance(c, app, account, allowance)?;
            }
            Ok(())
        })
    }
}

fn put_used(c: &Connection, agent: &str, used: &Used, held: Option<&String>) -> Result<()> {
    // Older versions of Codex tell only what a thread has used until then: `<thread>#<tokens>`. Newer ones tell each answer
    // as well, which `<thread>#` notes, and then those sums say nothing new.
    let told_by_answer = format!("{agent}#");
    if !used.id.contains('#') {
        c.prepare_cached("INSERT OR IGNORE INTO counted VALUES(?1, 0)")?.execute([&told_by_answer])?;
    } else if c.prepare_cached("SELECT 1 FROM counted WHERE id = ?1")?.exists([&told_by_answer])? {
        return Ok(());
    }
    let known: Option<i64> =
        c.prepare_cached("SELECT output FROM counted WHERE id = ?1")?.query_row([&used.id], |r| r.get(0)).optional()?;
    let new = match known {
        Some(output) if output >= used.output => return Ok(()),
        // The rest of an answer of which the beginning was read before.
        Some(output) => Used { fresh: 0, cached: 0, written: 0, output: used.output - output, ..used.clone() },
        None => used.clone(),
    };
    c.prepare_cached("INSERT INTO counted VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET output=excluded.output")?
        .execute(params![used.id, used.output])?;
    c.prepare_cached(
        "INSERT INTO used VALUES(?1,?2,coalesce(?3,(SELECT model FROM agent WHERE id = ?2),''),?4,?5,?6,?7,?8,?9)
         ON CONFLICT(at, agent, model, label) DO UPDATE SET fresh=fresh+excluded.fresh,
         cached=cached+excluded.cached, written=written+excluded.written, output=output+excluded.output, answers=answers+excluded.answers",
    )?
    .execute(params![
        used.at / SLOT * SLOT,
        agent,
        used.model.as_ref().or(held),
        new.fresh,
        new.cached,
        new.written,
        new.output,
        known.is_none(),
        used.label.as_deref().unwrap_or_default()
    ])?;
    Ok(())
}

pub fn put_allowance(c: &Connection, app: App, account: &str, one: &Allowance) -> Result<()> {
    c.prepare_cached(
        "INSERT INTO allowance VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(app, account, name, minutes) DO UPDATE SET
         used=excluded.used, until=excluded.until, plan=excluded.plan, at=excluded.at, about=coalesce(excluded.about, about) WHERE excluded.at > at",
    )?
    .execute(params![app.key(), account, one.name, one.minutes, one.percent, one.until, one.plan, one.at, one.about])?;
    Ok(())
}

/// When the app was asked for limits and why it could not answer.
pub fn last_asked(c: &Connection, app: App, account: &str) -> Result<Option<(i64, Option<String>)>> {
    c.query_row("SELECT at, wrong FROM called WHERE app = ?1 AND account = ?2", [app.key(), account], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
    .optional()
}

/// Notes that an account was asked for, and as whom one is signed in there. A name that is not told now stays as it was.
pub fn put_asked(c: &Connection, app: App, account: &str, at: i64, name: Option<&str>, wrong: Option<&str>) -> Result<()> {
    c.execute(
        "INSERT INTO called VALUES(?1, ?2, ?3, ?4, ?5) ON CONFLICT(app, account) DO UPDATE SET
         at = excluded.at, name = coalesce(excluded.name, name), wrong = excluded.wrong",
        params![app.key(), account, at, name, wrong],
    )
    .map(drop)
}

/// Notes as whom one is signed in, when only that was asked for.
pub fn put_name(c: &Connection, app: App, account: &str, name: &str) -> Result<()> {
    c.execute(
        "INSERT INTO called(app, account, at, name) VALUES(?1, ?2, 0, ?3) ON CONFLICT(app, account) DO UPDATE SET name = excluded.name",
        [app.key(), account, name],
    )
    .map(drop)
}

/// As whom an account is signed in, when its app has said so.
pub fn name_of(c: &Connection, app: &str, account: &str) -> Result<Option<String>> {
    c.prepare_cached("SELECT name FROM called WHERE app = ?1 AND account = ?2")?
        .query_row([app, account], |r| r.get(0))
        .optional()
        .map(Option::flatten)
}

/// Puts what an app has just told of all limits of an account in the place of what was known of them.
pub fn put_allowances(c: &Connection, app: App, account: &str, all: &[Allowance]) -> Result<()> {
    c.execute("DELETE FROM allowance WHERE app = ?1 AND account = ?2", [app.key(), account])?;
    all.iter().try_for_each(|one| put_allowance(c, app, account, one))
}

fn mark(r: &rusqlite::Row) -> Result<(String, Mark)> {
    let doing = serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default();
    Ok((r.get(0)?, Mark { stamp: r.get(1)?, stand: Stand { at: r.get(2)?, line: r.get(3)?, doing, updated: r.get(5)? } }))
}

pub fn put_mark(c: &Connection, file: &str, mark: &Mark) -> Result<()> {
    let doing = serde_json::to_string(&mark.stand.doing).unwrap_or_else(|_| "[]".into());
    c.prepare_cached(
        "INSERT INTO file VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(path) DO UPDATE SET
         stamp=excluded.stamp, at=excluded.at, line=excluded.line, doing=excluded.doing, updated=excluded.updated",
    )?
    .execute(params![file, mark.stamp, mark.stand.at, mark.stand.line, doing, mark.stand.updated])?;
    Ok(())
}

/// Antigravity can keep the same conversation in two homes. Take the whole newer summary
/// together, leaving the conversation file's model, start time and full prompt alone.
pub(crate) fn put_summary(
    c: &Connection,
    account: &str,
    project: Option<&str>,
    agent: &Agent,
    file: Option<&Path>,
) -> Result<()> {
    c.prepare_cached(
        "INSERT INTO agent(id,app,account,sub,parent,name,role,cwd,project,prompt,updated,turn,file)
         VALUES(?1,'antigravity',?2,?3,?4,?5,?6,?7,coalesce((SELECT project FROM repository WHERE cwd=?7),?8),?9,?10,?11,?12)
         ON CONFLICT(id) DO UPDATE SET
         account=excluded.account, sub=excluded.sub, parent=excluded.parent, name=excluded.name, role=excluded.role,
         cwd=excluded.cwd, project=excluded.project, updated=excluded.updated, turn=excluded.turn,
         file=coalesce(excluded.file,file),
         prompt=CASE WHEN file IS NULL THEN excluded.prompt ELSE coalesce(prompt,excluded.prompt) END
         -- Year 1 gives no ordering. Follow the home of the conversation over a summary alone.
         WHERE coalesce(excluded.updated >= updated,
                        account=excluded.account OR excluded.file IS NOT NULL OR (file IS NULL AND updated IS NULL))",
    )?
    .execute(params![
        agent.id,
        account,
        agent.sub,
        agent.parent,
        agent.name,
        agent.role,
        agent.cwd,
        project,
        agent.prompt,
        agent.updated,
        agent.turn.map(Turn::key),
        file.map(Path::to_string_lossy),
    ])?;
    Ok(())
}

pub fn put_agent(
    c: &Connection,
    app: App,
    account: &str,
    file: Option<&str>,
    project: Option<&str>,
    agent: &Agent,
) -> Result<()> {
    c.prepare_cached(
        "INSERT INTO agent VALUES(NULL,?1,?2,?3,?4,?5,?6,?7,?8,?9,coalesce((SELECT project FROM repository WHERE cwd=?9),?10),
         ?11,?12,?13,?14,?15,?16,?17,?18,?19,?20) ON CONFLICT(id) DO UPDATE SET
         parent=coalesce(excluded.parent,parent), role=coalesce(excluded.role,role),
         name=CASE WHEN excluded.name_source >= name_source THEN coalesce(excluded.name,name) ELSE name END,
         name_source=max(name_source,excluded.name_source),
         model=coalesce(excluded.model,model), cwd=coalesce(cwd,excluded.cwd), project=coalesce(project,excluded.project),
         -- Only Antigravity's conversation file supplies the first prompt even after a summary supplied a preview.
         prompt=CASE WHEN excluded.app='antigravity' AND excluded.file IS NOT NULL THEN coalesce(excluded.prompt,prompt)
                     ELSE coalesce(prompt,excluded.prompt) END,
         latest=coalesce(excluded.latest,latest),
         started=min(coalesce(started,excluded.started),coalesce(excluded.started,started)),
         updated=max(coalesce(updated,excluded.updated),coalesce(excluded.updated,updated)),
         turn=coalesce(excluded.turn,turn), file=coalesce(file,excluded.file),
         last_line=CASE WHEN excluded.turn IS NULL THEN last_line ELSE excluded.last_line END,
         turned=CASE WHEN excluded.turn IS NULL THEN turned ELSE excluded.turned END,
         scripted=max(scripted,excluded.scripted)",
    )?
    .execute(params![
        agent.id,
        app.key(),
        account,
        agent.sub,
        agent.parent,
        agent.name,
        agent.role,
        agent.model,
        agent.cwd,
        project,
        agent.prompt,
        agent.latest,
        agent.started,
        agent.updated,
        agent.turn.map(Turn::key),
        file,
        agent.last_line,
        agent.turned,
        agent.scripted,
        agent.name_source as i64
    ])?;
    Ok(())
}

fn put_answer(c: &Connection, id: &str, answer: &Answer) -> Result<()> {
    c.prepare_cached("UPDATE call SET state=?2, answer=?3, took=max(0, ?4 - at) WHERE id=?1 AND state=0")?.execute(params![
        id,
        answer.end as i64,
        answer.text,
        answer.at
    ])?;
    // Claude Code tells a refusal only by the mark that the tool gave it. A tool that has marked one marks all from then on,
    // so what has no mark after that is a failure. Records are read in any order: this looks from both sides.
    match answer.end {
        End::Refused => c.prepare_cached(
            "UPDATE call SET state=2 WHERE state=5 AND app='claude' AND EXISTS
             (SELECT 1 FROM call r WHERE r.id=?1 AND r.app='claude' AND r.tool=call.tool AND r.at<=call.at)",
        )?,
        End::Untold => c.prepare_cached(
            "UPDATE call SET state=2 WHERE id=?1 AND state=5 AND app='claude' AND EXISTS
             (SELECT 1 FROM call r WHERE r.state=3 AND r.tool=call.tool AND r.app='claude' AND r.at<=call.at)",
        )?,
        _ => return Ok(()),
    }
    .execute([id])
    .map(drop)
}

/// Who started an agent, by all that says so; `a` is the table of agents. The call that spawned a subagent comes first, then
/// the conversation it lies in or the parent its record names, then what its environment said while it ran, then the
/// command that printed its id and during which it began.
const PARENT: &str = "coalesce(
    (SELECT s.agent FROM spawn s WHERE s.id = a.parent),
    CASE WHEN instr(a.id, '/') > 0 THEN substr(a.id, 1, instr(a.id, '/') - 1) ELSE a.parent END,
    (SELECT b.parent FROM started_by b WHERE b.child = a.id),
    (SELECT t.agent FROM told t WHERE t.child = a.id AND a.started BETWEEN t.since AND t.until ORDER BY t.until LIMIT 1))";
