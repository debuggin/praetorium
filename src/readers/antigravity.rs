//! Antigravity: one database with a summary of each conversation, and one database for each with its steps, as protobuf.
//!
//! Its format is not published. The numbers here are those seen in version 2 of the program; what does not look like
//! that is left out, and shown as not known.

use super::{asked, conversations, doing, may_launch, tool_of};
use crate::index::{Agent, Answer, Batch, Call, End, Stand, Turn, Used};
use crate::when;
use rusqlite::{Connection, OpenFlags, Result, params};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The files of a home's conversations.
pub fn files(home: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(home.join("conversations")).into_iter().flatten().flatten();
    entries.map(|e| e.path()).filter(|p| p.extension().is_some_and(|end| end == "db")).collect()
}

/// The database a changed file belongs to: that itself, or the log beside it.
pub fn file_of(home: &Path, changed: &Path) -> Option<PathBuf> {
    let name = changed.to_str()?.trim_end_matches("-wal");
    let file = PathBuf::from(name);
    (file.parent()? == home.join("conversations") && file.extension()? == "db").then_some(file)
}

/// Size and time of a file and of the log beside it, so that every write changes it.
pub fn stamp(path: &Path) -> String {
    let log = beside(path, "-wal");
    let filled = std::fs::metadata(&log).is_ok_and(|about| about.len() > 0);
    format!("{} {}", written(path).unwrap_or_default(), if filled { written(&log).unwrap_or_default() } else { String::new() })
}

fn written(path: &Path) -> Option<String> {
    let about = std::fs::metadata(path).ok()?;
    Some(format!("{}@{}", about.len(), about.modified().map_or(0, when::of)))
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// Opens a database of another program without a trace: no lock, and no file made beside it. When its log holds
/// something, a copy of both in our own folder is read. In Docker even a database without a log is copied first.
/// `ask` runs again when the file changed meanwhile, and nothing comes back when it did so every time: it is read again at
/// its next change anyway.
pub fn look<T>(path: &Path, copies: &Path, ask: impl Fn(&Connection) -> Result<T>) -> std::result::Result<Option<T>, String> {
    let mut wrong = None;
    for _ in 0..4 {
        let filled = std::fs::metadata(beside(path, "-wal")).is_ok_and(|about| about.len() > 0);
        let state = || if filled { base(path) } else { stamp(path) };
        let before = state();
        let answer = if filled || std::env::var_os("PRAETORIUM_CONTAINER").is_some() {
            from_copy(path, copies, filled, &ask)
        } else {
            in_place(path, &ask)
        };
        wrong = match answer {
            _ if state() != before => None,
            Ok(answer) => return Ok(Some(answer)),
            Err(e) => Some(e),
        }
    }
    wrong.map_or(Ok(None), |wrong| Err(format!("{}: {wrong}", path.display())))
}

/// What must not change while a database and its log are copied. The log may grow: SQLite reads a copy of it up to the last
/// whole change. Its head is another one when it begins anew, after all of it went into the database.
fn base(path: &Path) -> String {
    let mut head = Vec::new();
    let _ = File::open(beside(path, "-wal")).and_then(|log| log.take(32).read_to_end(&mut head));
    format!("{} {head:?}", written(path).unwrap_or_default())
}

fn in_place<T>(path: &Path, ask: impl Fn(&Connection) -> Result<T>) -> std::result::Result<T, String> {
    let mut name = String::from("file:");
    if cfg!(windows) {
        name.push('/');
    }
    for c in path.to_string_lossy().replace('\\', "/").chars() {
        match c {
            '%' | '?' | '#' => name.push_str(&format!("%{:02x}", c as u32)),
            _ => name.push(c),
        }
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let open = Connection::open_with_flags(format!("{name}?immutable=1"), flags);
    open.and_then(|c| ask(&c)).map_err(|e| e.to_string())
}

fn from_copy<T>(path: &Path, copies: &Path, log: bool, ask: impl Fn(&Connection) -> Result<T>) -> std::result::Result<T, String> {
    // A container can restart with the same pid and a log left from another conversation.
    let number = getrandom::u64().map_err(|e| e.to_string())?;
    let copy = copies.join(format!("{number}.db"));
    let result = (|| {
        std::fs::create_dir_all(copies).map_err(|e| e.to_string())?;
        std::fs::copy(path, &copy).map_err(|e| e.to_string())?;
        if log {
            std::fs::copy(beside(path, "-wal"), beside(&copy, "-wal")).map_err(|e| e.to_string())?;
        }
        Connection::open(&copy).and_then(|c| ask(&c)).map_err(|e| e.to_string())
    })();
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(beside(&copy, end));
    }
    result
}

/// What the summaries say of every conversation of a home.
pub fn summaries(home: &Path, copies: &Path) -> std::result::Result<Option<Vec<Agent>>, String> {
    look(&home.join("conversation_summaries.db"), copies, |c| {
        // Older versions have fewer columns; `*` and a look at the names cope with both.
        let mut all = c.prepare("SELECT * FROM conversation_summaries")?;
        let names: Vec<String> = all.column_names().map(str::to_string).collect();
        let at = |name: &str| names.iter().position(|known| known == name);
        let columns =
            ["conversation_id", "title", "preview", "workspace_uris", "status", "agent_name", "parent_conversation_id"].map(at);
        let (changed, killed, busy) = (at("last_modified_time"), at("killed"), at("not_fully_idle"));
        let rows = all.query_map([], |row| {
            let text = |column: Option<usize>| -> Option<String> {
                column.and_then(|c| row.get::<_, Option<String>>(c).ok().flatten()).filter(|text| !text.is_empty())
            };
            let [id, title, preview, folders, status, name, parent] = columns.map(text);
            let folders: Vec<String> = folders.and_then(|list| serde_json::from_str(&list).ok()).unwrap_or_default();
            let set = |column: Option<usize>| column.is_some_and(|c| row.get::<_, i64>(c).unwrap_or(0) != 0);
            let turn = match status.as_deref().map(|s| s.trim_start_matches("CASCADE_RUN_STATUS_")) {
                _ if set(killed) => Some(Turn::Killed),
                // While a command or subagent works the model itself can be idle.
                Some("IDLE") if set(busy) => Some(Turn::Open),
                Some("IDLE") => Some(Turn::Done),
                Some("RUNNING" | "BUSY" | "CANCELING") => Some(Turn::Open),
                _ => None,
            };
            Ok(Agent {
                id: id.unwrap_or_default(),
                sub: parent.is_some(),
                parent,
                name: title,
                role: name,
                cwd: folders.first().map(|uri| folder(uri)),
                prompt: preview.as_deref().and_then(asked),
                updated: text(changed).as_deref().and_then(when::parse),
                turn,
                ..Default::default()
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>>>()?.into_iter().filter(|agent| !agent.id.is_empty()).collect())
    })
}

/// The folder a `file:///C:/a%20b` names.
fn folder(uri: &str) -> String {
    let path = uri.strip_prefix("file://").unwrap_or(uri);
    let path = if path.as_bytes().get(2) == Some(&b':') { &path[1..] } else { path };
    let (bytes, mut plain, mut at) = (path.as_bytes(), Vec::new(), 0);
    while at < bytes.len() {
        let coded =
            (bytes[at] == b'%').then(|| path.get(at + 1..at + 3)).flatten().and_then(|hex| u8::from_str_radix(hex, 16).ok());
        plain.push(coded.unwrap_or(bytes[at]));
        at += if coded.is_some() { 3 } else { 1 };
    }
    let plain = String::from_utf8_lossy(&plain).to_string();
    if plain.as_bytes().get(1) == Some(&b':') { plain.replace('/', "\\") } else { plain }
}

pub fn read(path: &Path, from: &Stand, copies: &Path) -> std::result::Result<Option<(Batch, Stand)>, String> {
    let id = path.file_stem().and_then(|name| name.to_str()).unwrap_or_default().to_string();
    look(path, copies, |c| {
        let mut batch = Batch { agent: Agent { id: id.clone(), ..Default::default() }, ..Default::default() };
        let said: Option<Vec<u8>> =
            c.query_row("SELECT data FROM gen_metadata WHERE data IS NOT NULL ORDER BY idx DESC LIMIT 1", [], |r| r.get(0)).ok();
        let last_model = said.as_deref().map(model);
        batch.agent.model = last_model.as_ref().and_then(Model::name);
        if from.at == 0
            && let Ok((metadata, payload)) =
                c.query_row("SELECT metadata, step_payload FROM steps WHERE step_type = 14 ORDER BY idx LIMIT 1", [], |r| {
                    Ok((r.get::<_, Option<Vec<u8>>>(0)?.unwrap_or_default(), r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default()))
                })
        {
            batch.agent.started = time(&metadata, 1);
            batch.agent.prompt = bytes(&payload, &[19, 2]).map(words).as_deref().and_then(asked);
        }
        // Steps up to the last one that was not over are read again.
        let mut steps = c.prepare(
            "SELECT idx, status, metadata, error_details, step_payload, step_type FROM steps WHERE idx >= ?1 AND
             (step_type = 23 OR instr(metadata, CAST('mcp' AS BLOB)) OR instr(metadata, CAST('run_command' AS BLOB))) ORDER BY idx",
        )?;
        let mut extra = Vec::new();
        let mut at = from.at;
        let mut open_at = None;
        let mut rows = steps.query(params![from.at])?;
        while let Some(row) = rows.next()? {
            let index: i64 = row.get(0)?;
            at = index + 1;
            let status: i64 = row.get(1)?;
            let metadata: Vec<u8> = row.get::<_, Option<Vec<u8>>>(2)?.unwrap_or_default();
            let over = is_over(status);
            // Type 23 has its own model answer, usually absent from gen_metadata. Type 15 repeats a generation.
            if row.get::<_, i64>(5)? == 23 {
                if !over {
                    open_at.get_or_insert(index);
                } else if let Some(told) = bytes(&metadata, &[9])
                    && let Some(at) = time(&metadata, 1)
                    && let Some(answer) = used(told, at)
                {
                    extra.push((number(told, 1), answer));
                }
                continue;
            }
            let Some(step) = step(&metadata) else { continue };
            if !over {
                open_at.get_or_insert(index);
            }
            let payload = || Ok::<_, rusqlite::Error>(row.get::<_, Option<Vec<u8>>>(4)?.unwrap_or_default());
            if let Some((tool, name, args)) = our_call(&step) {
                let answer = if over {
                    let error: Vec<u8> = row.get::<_, Option<Vec<u8>>>(3)?.unwrap_or_default();
                    let text = bytes(&error, &[2]).filter(|_| status != 3).map(words);
                    let payload = payload()?;
                    let text = text.or_else(|| bytes(&payload, &[140, 2, 1]).map(words)).unwrap_or_default();
                    Some(Answer { at: time(&metadata, 8), end: end(status, &payload, &text), text })
                } else {
                    None
                };
                // Ids of calls are the model's own and may come again in another conversation.
                let call = Call { id: format!("{id}#{index}"), model: None, tool, name, at: step.at, args, answer, line: index };
                if let Some(answer) = call.answer.clone() {
                    batch.answers.push((call.id.clone(), answer));
                }
                batch.calls.push(call);
            } else if step.name == "run_command" && over && may_launch(step.args.as_bytes()) {
                let launch = format!("{id}#{index}");
                batch.launches.push((launch.clone(), step.at));
                batch.told.push((launch, time(&metadata, 8).unwrap_or(step.at), conversations(&payload()?)));
            }
        }
        // What it does now is its last step, when that is not over.
        let last = c.query_row("SELECT idx, status, metadata FROM steps ORDER BY idx DESC LIMIT 1", [], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<Vec<u8>>>(2)?.unwrap_or_default()))
        });
        let now = last.ok().filter(|(_, status, _)| !is_over(*status)).and_then(|(index, _, metadata)| {
            let step = step(&metadata)?;
            let input = serde_json::from_str(&step.args).unwrap_or_else(|_| Value::String(step.args.clone()));
            Some(doing(&index.to_string(), "", &step.name, &input, step.at))
        });
        let at = open_at.unwrap_or(at);
        // Its steps have numbers and no lines, so that place keeps how many of its requests to the model were read.
        let calls = batch.calls.iter().map(|call| (call.line, None)).collect();
        let mut names = Models { calls, ..Default::default() };
        let line = requests(c, from.line, &mut batch, &mut names)?;
        // A step can change models before the next generation. Match its number, even on a later scan.
        let missing = |names: &Models| {
            extra.iter().any(|(id, _)| *id != 0 && names.by_number(*id).is_none())
                || last_model.iter().chain(names.calls.values().flatten()).any(|m| names.missing(m))
        };
        if from.line > 0 && missing(&names) {
            let mut previous =
                c.prepare("SELECT data FROM gen_metadata WHERE idx < ?1 AND data IS NOT NULL ORDER BY idx DESC")?;
            let mut rows = previous.query([from.line])?;
            while let Some(row) = rows.next()? {
                let record = row.get_ref(0)?.as_blob()?;
                names.remember(model(record), true);
                if !missing(&names) {
                    break;
                }
            }
        }
        batch.agent.model = last_model.as_ref().and_then(|m| names.resolve(m));
        for call in &mut batch.calls {
            let model = names.calls[&call.line].as_ref().or(last_model.as_ref());
            call.model = model.and_then(|m| names.resolve(m));
        }
        for (id, mut answer) in extra {
            answer.model = Some(names.numbers.get(&id).and_then(Model::name).unwrap_or_else(|| "?".into()));
            answer.label = names.numbers.get(&id).and_then(|model| model.label.clone());
            answer.join(&mut batch.used);
        }
        Ok((batch, Stand { at, line, doing: now.into_iter().collect(), updated: None }))
    })
}

/// The tokens of the requests to the model from the one with this number on; and the number to go on from. The last one is
/// read again while its answer is not told.
fn requests(c: &Connection, from: i64, batch: &mut Batch, names: &mut Models) -> Result<i64> {
    let mut next = from;
    let Ok(mut rows) = c.prepare("SELECT rowid, idx FROM gen_metadata WHERE idx >= ?1 AND data IS NOT NULL ORDER BY idx") else {
        return Ok(from);
    };
    let mut time_of = c.prepare("SELECT metadata FROM steps WHERE idx = ?1")?;
    let rows = rows.query_map([from], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?.collect::<Result<Vec<_>>>()?;
    let mut at = batch.agent.started;
    for (row, index) in rows {
        // The prompt can be long. Only read the rest if the tokens or the model are still missing.
        let blob = c.blob_open(rusqlite::MAIN_DB, "gen_metadata", "data", row, true)?;
        let mut record = vec![0; blob.len().min(8192)];
        blob.read_at_exact(&mut record, 0)?;
        if record.len() < blob.len() && (told(&record).is_none() || bytes(&record, &[1]).is_none()) {
            record.resize(blob.len(), 0);
            blob.read_at_exact(&mut record, 0)?;
        }
        let model = model(&record);
        // Field 2 lists the steps of this generation. A call can precede a change of model in the same conversation.
        let mut steps = Fields(bytes(&record, &[2]).unwrap_or_default());
        let first = steps.number();
        for step in first.into_iter().chain(std::iter::from_fn(|| steps.number())) {
            if let Some(call) = names.calls.get_mut(&(step as i64)) {
                *call = Some(model.clone());
            }
        }
        let step = first.and_then(|step| time_of.query_row([step as i64], |r| r.get::<_, Option<Vec<u8>>>(0)).ok().flatten());
        at = step.and_then(|step| time(&step, 1)).or(at);
        if let Some(told) = told(&record)
            && let Some(mut used) = at.and_then(|at| used(told, at))
        {
            used.model = model.name().or_else(|| batch.agent.model.clone());
            used.label = model.label.clone();
            used.join(&mut batch.used);
            next = index + 1;
        }
        names.remember(model, false);
    }
    Ok(next)
}

/// The part of a request's record that has its tokens, also when the end of the record is missing.
fn told(record: &[u8]) -> Option<&[u8]> {
    let mut fields = Fields(record);
    loop {
        let left = fields.0;
        if fields.number()? == 1 << 3 | 2 {
            let length = fields.number()? as usize;
            return bytes(&fields.0[..length.min(fields.0.len())], &[4]);
        }
        fields.0 = left;
        fields.next()?;
    }
}

fn number(told: &[u8], wanted: u64) -> u64 {
    Fields(told)
        .find_map(|(field, value)| if let (true, Field::Number(n)) = (field == wanted, value) { Some(n) } else { None })
        .unwrap_or(0)
}

/// Shown on thousands of records: 2 is what was read anew, 5 what came from the cache (each request finds there all that the
/// ones before it had), 3 the whole output, 7 the answer's own id.
fn used(told: &[u8], at: i64) -> Option<Used> {
    let id = bytes(told, &[7]).map(words).filter(|id| !id.is_empty())?;
    let [fresh, cached, output] = [2, 5, 3].map(|field| number(told, field) as i64);
    Some(Used { id: format!("agy_{id}"), at, fresh, cached, output, ..Default::default() })
}

/// A step is done, was asked for wrongly, was cut off, or ended with an error.
fn is_over(status: i64) -> bool {
    matches!(status, 3 | 4 | 6 | 7 | 8)
}

/// How a call ended. A call that was not made has no field for what came of it. Where that names the tool, it has the tool's
/// answer as well, if there was one; elsewhere the app itself puts its own words before an error of the connection.
fn end(status: i64, payload: &[u8], text: &str) -> End {
    let made = bytes(payload, &[140, 2]);
    match (status, made.map(|made| bytes(made, &[6, 2]))) {
        (3, _) => End::Answered,
        (6, _) | (_, None) => End::NotRun,
        (_, Some(Some(tool))) if bytes(tool, &[3]).is_none() => End::Failed,
        _ if text.starts_with("calling \"tools/call\": ") => End::Failed,
        _ => End::Refused,
    }
}

struct Step {
    name: String,
    args: String,
    at: i64,
}

fn step(metadata: &[u8]) -> Option<Step> {
    let call = bytes(metadata, &[4])?;
    let text = |field| bytes(call, &[field]).map(words);
    Some(Step { name: text(2)?, args: text(3).unwrap_or_default(), at: time(metadata, 1)? })
}

/// The call to one of the three tools that a step is: its own (`mcp_<server>_<call>`), or one through `call_mcp_tool`.
fn our_call(step: &Step) -> Option<(&'static str, String, String)> {
    if step.name == "call_mcp_tool" {
        let asked: Value = serde_json::from_str(&step.args).ok()?;
        let given = &asked["Arguments"];
        let args = given.as_str().map_or_else(|| given.to_string(), str::to_string);
        return Some((tool_of(asked["ServerName"].as_str()?)?, asked["ToolName"].as_str()?.to_string(), args));
    }
    let rest = step.name.strip_prefix("mcp_")?;
    super::TOOLS.into_iter().find_map(|tool| {
        let at = rest.find(&format!("{tool}_"))?;
        let own_word = at == 0 || !rest.as_bytes()[at - 1].is_ascii_alphanumeric();
        own_word.then(|| (tool, rest[at + tool.len() + 1..].to_string(), step.args.clone()))
    })
}

/// The model and what the app calls it in this generation. Some records have only the label.
#[derive(Clone)]
struct Model {
    id: Option<String>,
    label: Option<String>,
    number: u64,
}

fn model(record: &[u8]) -> Model {
    let text = |field| bytes(record, &[1, field]).filter(|value| !value.is_empty()).map(words);
    let (mut id, label) = (text(19), text(21));
    // The last word can belong to the name. Drop it only when the label repeats it as the effort.
    if let Some((name, end)) = id.as_deref().and_then(|id| id.rsplit_once('-'))
        && let Some((_, effort)) = label.as_deref().and_then(|l| l.strip_suffix(')')?.rsplit_once('('))
        && !name.is_empty()
        && !end.is_empty()
        && end.eq_ignore_ascii_case(effort)
    {
        id = Some(name.to_string());
    }
    Model { id, label, number: told(record).map_or(0, |usage| number(usage, 1)) }
}

impl Model {
    fn name(&self) -> Option<String> {
        self.id.as_ref().or(self.label.as_ref()).cloned()
    }
}

/// Only generations of this conversation can tell what a number or a label stands for.
#[derive(Default)]
struct Models {
    numbers: HashMap<u64, Model>,
    labels: HashMap<String, String>,
    calls: HashMap<i64, Option<Model>>,
}

impl Models {
    fn by_number(&self, number: u64) -> Option<&String> {
        self.numbers.get(&number)?.id.as_ref()
    }

    fn missing(&self, model: &Model) -> bool {
        if model.id.is_some() {
            return false;
        }
        if model.number != 0 {
            return self.by_number(model.number).is_none();
        }
        model.label.as_ref().is_some_and(|label| !self.labels.contains_key(label))
    }

    fn resolve(&self, model: &Model) -> Option<String> {
        model
            .id
            .as_ref()
            .or_else(|| self.by_number(model.number))
            .or_else(|| self.labels.get(model.label.as_ref()?))
            .or(model.label.as_ref())
            .cloned()
    }

    // New records come first to last. Earlier ones are read backwards, so only fill gaps there.
    fn remember(&mut self, model: Model, earlier: bool) {
        if let (Some(label), Some(id)) = (&model.label, &model.id)
            && (!earlier || !self.labels.contains_key(label))
        {
            self.labels.insert(label.clone(), id.clone());
        }
        let n = model.number;
        if n == 0 {
            return;
        }
        if model.id.is_some() {
            if !earlier || self.by_number(n).is_none() {
                self.numbers.insert(n, model);
            }
        } else if model.label.is_some() {
            self.numbers.entry(n).or_insert(model);
        }
    }
}

fn words(text: &[u8]) -> String {
    String::from_utf8_lossy(text).to_string()
}

/// A time of seconds and nanoseconds in a field.
fn time(record: &[u8], field: u64) -> Option<i64> {
    let time = bytes(record, &[field])?;
    let part = |wanted| Fields(time).find(|(field, _)| *field == wanted).map(|(_, value)| value);
    let Some(Field::Number(seconds)) = part(1) else { return None };
    let nanos = if let Some(Field::Number(nanos)) = part(2) { nanos } else { 0 };
    Some(seconds as i64 * 1000 + nanos as i64 / 1_000_000)
}

/// The first field at a path of numbers.
fn bytes<'a>(record: &'a [u8], path: &[u64]) -> Option<&'a [u8]> {
    path.iter().try_fold(record, |record, wanted| {
        Fields(record).find_map(
            |(field, value)| if let (true, Field::Bytes(value)) = (field == *wanted, value) { Some(value) } else { None },
        )
    })
}

#[derive(Clone, Copy)]
enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

/// The fields of a protobuf message, as far as they make sense.
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn number(&mut self) -> Option<u64> {
        let mut number = 0;
        for at in 0..10 {
            let byte = *self.0.get(at)?;
            number |= u64::from(byte & 127).checked_shl(at as u32 * 7)?;
            if byte < 128 {
                self.0 = &self.0[at + 1..];
                return Some(number);
            }
        }
        None
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let taken = self.0.get(..length)?;
        self.0 = &self.0[length..];
        Some(taken)
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = (u64, Field<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        let key = self.number()?;
        let value = match key & 7 {
            0 => Field::Number(self.number()?),
            1 => Field::Bytes(self.take(8)?),
            2 => {
                let length = self.number()? as usize;
                Field::Bytes(self.take(length)?)
            }
            5 => Field::Bytes(self.take(4)?),
            _ => return None,
        };
        Some((key >> 3, value))
    }
}
