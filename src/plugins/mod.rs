//! Plugins: folders in the data folder with a settings file and JavaScript, which bring pages, widgets and details. What they
//! show they get by the queries in that file. Only those are ever sent, and only from here; a page gives a query's name and
//! its values.

mod greptimedb;
mod http;
pub mod live;

use crate::settings::Place;
use crate::tools;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// What a plugin can rely on. It goes up when something is added; a plugin says in its settings file which it needs.
pub const INTERFACE: u32 = 2;
pub const FILE: &str = "plugin.toml";
pub const SCRIPT: &str = "plugin.js";

/// An answer that takes longer does not come any more, and one that is larger is no page's.
const LONGEST: Duration = Duration::from_secs(30);
const LARGEST: u64 = 32 << 20;
/// So many queries of one plugin are asked at the same time. The others wait, and nothing else of praetorium does.
const AT_ONCE: usize = 8;

/// The kinds of sources there are, each in a file of its own.
const KINDS: [&dyn Kind; 2] = [&greptimedb::Greptimedb, &http::Http];

pub trait Kind: Sync {
    /// Its name in a plugin's settings file.
    fn name(&self) -> &'static str;
    /// What a query for it has beside what every query has.
    fn keys(&self) -> &'static [&'static str];
    /// Reads what a query says for this kind of source, or tells what is wrong with it.
    fn query(&self, said: toml::Table, values: &Values) -> Result<Box<dyn Asks>, String>;
    /// The header for what stands in the token file.
    fn authorization(&self, token: &str) -> String;
}

/// A query as its kind of source takes it.
pub trait Asks: Send + Sync {
    /// Puts the values in. They have been held against their kinds.
    fn request(&self, given: &Given) -> Result<Request, String>;
    /// What the page gets, from the answer of the source.
    fn read(&self, status: u16, body: &str) -> Result<Value, String>;
}

/// Goes to the address of the source.
#[derive(Debug, Default, PartialEq)]
pub struct Request {
    pub path: String,
    pub params: Vec<(String, String)>,
    pub body: Option<Body>,
}
#[derive(Debug, PartialEq)]
pub enum Body {
    Form(Vec<(String, String)>),
    Json(Value),
}

/// What the user sets for a plugin, in praetorium's own settings.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Own {
    pub settings: toml::Table,
    pub sources: BTreeMap<String, Place>,
}

impl Own {
    /// What is wrong in it concerns the plugin alone, so it is read only here and not with the other settings.
    pub fn read(name: &str, own: &toml::Value) -> Result<Self, String> {
        let failed = |e: toml::de::Error| format!("What settings.toml has in [plugins.{name}] is not right. {}", e.message());
        own.clone().try_into().map_err(failed)
    }
}

/// The values a query takes, by name.
pub type Values = BTreeMap<String, Takes>;
pub type Given = BTreeMap<String, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Is {
    Text,
    Texts,
    Number,
    /// Of a table or a column.
    Name,
    /// A length of time, in seconds.
    Span,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "Said")]
pub struct Takes {
    pub kind: Is,
    pub usual: Option<Value>,
}
#[derive(Deserialize)]
#[serde(untagged, expecting = "a value is text, texts, number, name or span, or { kind = \"text\", usual = \"\" }")]
enum Said {
    Kind(Is),
    Whole(Whole),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Whole {
    kind: Is,
    usual: Option<Value>,
}
impl From<Said> for Takes {
    fn from(said: Said) -> Self {
        match said {
            Said::Kind(kind) => Self { kind, usual: None },
            Said::Whole(Whole { kind, usual }) => Self { kind, usual },
        }
    }
}

impl Is {
    fn takes(self, value: &Value) -> Result<(), &'static str> {
        // No source takes a zero in a text, and some end the text there.
        let text = |value: &Value| value.as_str().is_some_and(|text| !text.contains('\0'));
        match self {
            Self::Text if !text(value) => Err("a text"),
            Self::Texts if !value.as_array().is_some_and(|all| all.iter().all(text)) => Err("a list of texts"),
            Self::Number if !value.is_number() => Err("a number"),
            Self::Name if !text(value) || value == "" => Err("a name"),
            Self::Span if !value.as_u64().is_some_and(|seconds| (1..=10 * 366 * 86_400).contains(&seconds)) => {
                Err("a whole number of seconds, from 1 to ten years")
            }
            _ => Ok(()),
        }
    }
}

/// A table whose parts keep the order in which they were written.
struct Ordered<T>(Vec<(String, T)>);
impl<T> Default for Ordered<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Ordered<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for All<T> {
            type Value = Ordered<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a table")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut all = Vec::new();
                while let Some(one) = map.next_entry()? {
                    all.push(one);
                }
                Ok(Ordered(all))
            }
        }
        from.deserialize_map(All(std::marker::PhantomData))
    }
}

/// `plugin.toml`
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct About {
    #[serde(rename = "interface")]
    _interface: u32,
    name: String,
    style: Option<String>,
    #[serde(default)]
    settings: toml::Table,
    #[serde(default)]
    pages: Ordered<Page>,
    #[serde(default)]
    widgets: Ordered<Widget>,
    #[serde(default)]
    details: Ordered<Detail>,
    #[serde(default)]
    sources: BTreeMap<String, SourceSaid>,
    #[serde(default)]
    queries: BTreeMap<String, QuerySaid>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    name: String,
    /// One path on a grid of 20.
    icon: Option<String>,
    /// Whether a board can have it beside its cards.
    #[serde(default)]
    board: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Widget {
    name: String,
    /// The size its content is good in, for Auto.
    size: Option<[u16; 2]>,
    /// The page that the link in its header leads to.
    page: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Detail {
    name: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceSaid {
    kind: String,
    url: String,
}
#[derive(Deserialize)]
struct QuerySaid {
    source: String,
    every: Option<u32>,
    #[serde(default)]
    values: Values,
    /// What only its kind of source knows.
    #[serde(flatten)]
    rest: toml::Table,
}

struct Source {
    name: String,
    kind: &'static dyn Kind,
    url: String,
    token_file: Option<PathBuf>,
}

pub struct Query {
    source: Arc<Source>,
    pub every: Duration,
    values: Values,
    asks: Box<dyn Asks>,
}

struct Known {
    /// For the page.
    told: Value,
    queries: HashMap<String, Arc<Query>>,
}

pub struct Plugin {
    name: String,
    folder: PathBuf,
    /// What its settings file says, or what is wrong with that.
    known: Result<Known, String>,
    turns: tokio::sync::Semaphore,
}

/// Why there is no answer.
#[derive(Debug, Clone, PartialEq)]
pub enum No {
    /// Such a thing is not there.
    Unknown(String),
    /// It was asked in a wrong way.
    Asked(String),
    /// The source does not answer, or not with an answer.
    Source(String),
}

pub struct Plugins {
    all: BTreeMap<String, Arc<Plugin>>,
    /// Why the folder could not be read.
    wrong: Option<String>,
    http: ureq::Agent,
    pub live: live::Live,
}

/// How the parts of a plugin may be called: they stand in addresses and in boards.toml.
pub fn is_name(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

impl Plugins {
    /// Reads the settings files of all plugins. One that is wrong is there all the same, and says what is wrong.
    pub fn open(data: &Path, own: &BTreeMap<String, toml::Value>) -> Self {
        let mut all = BTreeMap::new();
        let mut wrong = None;
        let folder = data.join("plugins");
        match std::fs::read_dir(&folder) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let (name, folder) = (entry.file_name().to_string_lossy().into_owned(), entry.path());
                    // A folder may be a link to where the plugin is written.
                    if name.starts_with('.') || !folder.is_dir() {
                        continue;
                    }
                    let own = own.get(&name).map_or(Ok(Own::default()), |own| Own::read(&name, own));
                    let known = own.and_then(|own| Known::read(&name, &folder, &own));
                    if let Err(why) = &known {
                        println!("The plugin {name} cannot be used. {why}");
                    }
                    let turns = tokio::sync::Semaphore::new(AT_ONCE);
                    all.insert(name.clone(), Arc::new(Plugin { name, folder, known, turns }));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => wrong = Some(format!("The plugins cannot be read. {}: {e}", folder.display())),
        }
        Self { all, wrong, http: tools::agent(LONGEST, 0), live: live::Live::default() }
    }

    /// All of them as the page is told.
    pub fn told(&self) -> Value {
        let one = |plugin: &Arc<Plugin>| {
            let mut told = match &plugin.known {
                Ok(known) => known.told.clone(),
                Err(why) => json!({"name": plugin.name, "wrong": why}),
            };
            told["key"] = plugin.name.as_str().into();
            told
        };
        json!({"interface": INTERFACE, "wrong": self.wrong, "all": self.all.values().map(one).collect::<Vec<_>>()})
    }

    /// A file of a plugin that a page may load, with its type. Whatever else lies in the folder is not given out.
    pub fn file(&self, plugin: &str, path: &str) -> Option<(&'static str, Vec<u8>)> {
        let kind = match Path::new(path).extension()?.to_str()? {
            "js" | "mjs" => "text/javascript",
            "css" => "text/css",
            "json" => "application/json",
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "woff2" => "font/woff2",
            _ => return None,
        };
        if path.split(['/', '\\']).any(|part| part.is_empty() || part.starts_with('.') || part.contains(':')) {
            return None;
        }
        let folder = self.all.get(plugin)?.folder.canonicalize().ok()?;
        let file = folder.join(path).canonicalize().ok()?;
        // A link in it may lead out of it.
        file.starts_with(&folder).then(|| std::fs::read(file).ok()).flatten().map(|bytes| (kind, bytes))
    }

    /// The query of this name, and its values as they will be sent. Nothing that is not in the settings file gets past here.
    pub fn find(&self, plugin: &str, query: &str, given: Given) -> Result<(Arc<Plugin>, Arc<Query>, Given), No> {
        let of = self.all.get(plugin).ok_or_else(|| No::Unknown(format!("There is no plugin {plugin}.")))?;
        let known = of.known.as_ref().map_err(|why| No::Unknown(why.clone()))?;
        let found = known.queries.get(query);
        let found = found.ok_or_else(|| No::Unknown(format!("The {FILE} of {plugin} has no query {query}.")))?;
        let given = found.filled(given).map_err(|why| No::Asked(format!("The query {query} {why}.")))?;
        Ok((of.clone(), found.clone(), given))
    }

    /// Sends a query and gives its answer.
    pub async fn ask(&self, plugin: &Plugin, query: Arc<Query>, given: Given) -> Result<Value, No> {
        let _turn = plugin.turns.acquire().await.map_err(|e| No::Source(e.to_string()))?;
        let http = self.http.clone();
        let done = tokio::task::spawn_blocking(move || query.ask(&http, &given)).await;
        done.unwrap_or_else(|e| Err(No::Source(e.to_string())))
    }
}

impl Known {
    fn read(name: &str, folder: &Path, own: &Own) -> Result<Self, String> {
        if !is_name(name) {
            return Err("Its folder needs a name of letters, digits, - and _ alone.".into());
        }
        let file = folder.join(FILE);
        let text = std::fs::read_to_string(&file).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => format!("There is no {FILE} in its folder."),
            _ => format!("Its {FILE} cannot be read. {e}"),
        })?;
        let failed = |e: toml::de::Error| format!("Its {FILE} is not right.\n{}", e.to_string().trim_end());
        // One that needs more may also say more than is known here, so this comes first.
        let Some(interface) = text.parse::<toml::Table>().map_err(failed)?.get("interface").and_then(|n| n.as_integer()) else {
            return Err(format!("Its {FILE} does not say which interface it is written for, as in interface = {INTERFACE}."));
        };
        if interface > INTERFACE.into() {
            return Err(format!(
                "It is written for interface {interface} of plugins, and this Praetorium has {INTERFACE}. A newer Praetorium may have it."
            ));
        }
        let about: About = toml::from_str(&text).map_err(failed)?;
        let wrong = |why: String| format!("Its {FILE} is not right. {why}");
        let names = [
            ("pages", about.pages.0.iter().map(|(name, _)| name).collect::<Vec<_>>()),
            ("widgets", about.widgets.0.iter().map(|(name, _)| name).collect()),
            ("details", about.details.0.iter().map(|(name, _)| name).collect()),
            ("sources", about.sources.keys().collect()),
            ("queries", about.queries.keys().collect()),
            ("values", about.queries.values().flat_map(|query| query.values.keys()).collect()),
        ];
        for (table, names) in names {
            if let Some(bad) = names.into_iter().find(|name| !is_name(name)) {
                return Err(wrong(format!("In {table}, \"{bad}\" needs a name of letters, digits, - and _ alone.")));
            }
        }
        for (name, widget) in &about.widgets.0 {
            if let Some(page) = widget.page.as_ref().filter(|page| !about.pages.0.iter().any(|(name, _)| name == *page)) {
                return Err(wrong(format!("The widget {name} leads to a page {page} that is not there.")));
            }
        }
        for file in [Some(SCRIPT), about.style.as_deref()].into_iter().flatten() {
            if !folder.join(file).is_file() {
                return Err(format!("There is no {file} in its folder."));
            }
        }
        let settings = about.settings(name, own)?;
        let mut sources = HashMap::new();
        for (name_of, said) in about.sources {
            let kind = KINDS.into_iter().find(|kind| kind.name() == said.kind).ok_or_else(|| {
                let known = KINDS.map(|kind| kind.name()).join(" and ");
                wrong(format!("The source {name_of} is of the kind \"{}\". Known are {known}.", said.kind))
            })?;
            let set = own.sources.get(&name_of).cloned().unwrap_or_default();
            let url = tools::reached(set.url.unwrap_or(said.url));
            if !url.starts_with("http://") && !url.starts_with("https://") {
                return Err(format!("The address of its source {name_of} has to begin with http:// or https://."));
            }
            sources.insert(name_of.clone(), Arc::new(Source { name: name_of, kind, url, token_file: set.token_file }));
        }
        if let Some(unknown) = own.sources.keys().find(|name| !sources.contains_key(*name)) {
            return Err(format!("settings.toml names a source {unknown} below [plugins.{name}], and it has none of that name."));
        }
        let mut queries = HashMap::new();
        for (name, said) in about.queries {
            let wrong = |why: String| wrong(format!("The query {name}: {why}."));
            let source = sources.get(&said.source).ok_or_else(|| wrong(format!("there is no source {}", said.source)))?.clone();
            for (value, takes) in &said.values {
                if let Some(Err(what)) = takes.usual.as_ref().map(|usual| takes.kind.takes(usual)) {
                    return Err(wrong(format!("the usual one for {value} has to be {what}")));
                }
            }
            let keys = source.kind.keys();
            if let Some(unknown) = said.rest.keys().find(|key| !keys.contains(&key.as_str())) {
                let known = ["source", "every", "values"].iter().chain(keys).copied().collect::<Vec<_>>().join(", ");
                return Err(wrong(format!(
                    "{unknown} is not known there. For a source of the kind {} there are {known}",
                    source.kind.name()
                )));
            }
            let asks = source.kind.query(said.rest, &said.values).map_err(wrong)?;
            let every = Duration::from_secs(said.every.unwrap_or(5).max(1).into());
            queries.insert(name, Arc::new(Query { source, every, values: said.values, asks }));
        }
        let all = |parts: Vec<(String, Value)>| -> Value {
            let named = parts.into_iter().map(|(key, mut part)| {
                part["key"] = key.into();
                part
            });
            named.collect()
        };
        let told = json!({
            "name": about.name,
            "style": about.style,
            "settings": settings,
            "pages": all(about.pages.0.into_iter().map(|(key, one)| (key, json!(one))).collect()),
            "widgets": all(about.widgets.0.into_iter().map(|(key, one)| (key, json!(one))).collect()),
            "details": all(about.details.0.into_iter().map(|(key, one)| (key, json!(one))).collect()),
        });
        Ok(Self { told, queries })
    }
}

impl About {
    /// Its own settings, with those that the user has set.
    fn settings(&self, name: &str, own: &Own) -> Result<Value, String> {
        let mut settings = self.settings.clone();
        for (key, value) in &own.settings {
            let Some(usual) = settings.get_mut(key) else {
                let known = self.settings.keys().map(String::as_str).collect::<Vec<_>>().join(", ");
                return Err(format!("settings.toml sets {key} in [plugins.{name}.settings]. It has {known}, and not that."));
            };
            // Who writes 3 for 3.5 means a number too.
            let is_number = |value: &toml::Value| value.is_integer() || value.is_float();
            if !usual.same_type(value) && !(is_number(usual) && is_number(value)) {
                let (is, given) = (usual.type_str(), value.type_str());
                return Err(format!("settings.toml sets {key} in [plugins.{name}.settings] to {given}, and it has to be {is}."));
            }
            *usual = value.clone();
        }
        Ok(json!(settings))
    }
}

impl Query {
    fn filled(&self, mut given: Given) -> Result<Given, String> {
        if let Some(unknown) = given.keys().find(|name| !self.values.contains_key(*name)) {
            return Err(format!("takes no value {unknown}"));
        }
        for (name, takes) in &self.values {
            match given.get(name) {
                Some(value) => takes.kind.takes(value).map_err(|what| format!("needs {what} for {name}"))?,
                None => {
                    let usual = takes.usual.clone().ok_or_else(|| format!("needs a value for {name}"))?;
                    given.insert(name.clone(), usual);
                }
            }
        }
        Ok(given)
    }

    /// The only place that sends anything to a source.
    fn ask(&self, http: &ureq::Agent, given: &Given) -> Result<Value, No> {
        let Source { name, kind, url, token_file } = &*self.source;
        let away = |why: String| No::Source(format!("{name} does not answer at {url}: {why}"));
        let request = self.asks.request(given).map_err(No::Asked)?;
        let token = match token_file {
            // Read each time, so that a new one counts at once.
            Some(file) => Some(
                std::fs::read_to_string(file)
                    .map_err(|e| No::Source(format!("The token for {name} cannot be read. {}: {e}", file.display())))?,
            ),
            None => None,
        };
        let to = with_path(url, &request.path);
        let params = request.params.iter().map(|(name, value)| (name, value));
        let headers =
            |name: &str| token.as_ref().filter(|_| name == "authorization").map(|token| kind.authorization(token.trim()));
        let answer = match &request.body {
            None => {
                let mut asked = http.get(&to).query_pairs(params).header("accept", "application/json");
                if let Some(value) = headers("authorization") {
                    asked = asked.header("authorization", value);
                }
                asked.call()
            }
            Some(body) => {
                let mut asked = http.post(&to).query_pairs(params).header("accept", "application/json");
                if let Some(value) = headers("authorization") {
                    asked = asked.header("authorization", value);
                }
                match body {
                    Body::Form(form) => asked.send_form(form.iter().map(|(name, value)| (name, value))),
                    Body::Json(json) => asked.header("content-type", "application/json").send(json.to_string()),
                }
            }
        };
        let mut answer = answer.map_err(|e| away(tools::reason(&e)))?;
        let status = answer.status().as_u16();
        let body = answer.body_mut().with_config().limit(LARGEST).read_to_string().map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) => {
                No::Source(format!("The answer of {name} is larger than {} MB. Ask for fewer rows.", LARGEST >> 20))
            }
            e => away(tools::reason(&e)),
        })?;
        if status == 401 || status == 403 {
            let what = if token.is_some() { "refuses the token" } else { "wants a token" };
            return Err(No::Source(format!("{name} at {url} {what}. settings.toml names the file with it, as token_file.")));
        }
        self.asks.read(status, &body).map_err(|why| No::Source(format!("{name}: {why}")))
    }
}

/// The address of a source may have parameters of its own.
fn with_path(url: &str, path: &str) -> String {
    let (before, after) = url.split_once('?').map_or((url, None), |(before, after)| (before, Some(after)));
    let before = if path.is_empty() { before } else { before.trim_end_matches('/') };
    after.map_or_else(|| format!("{before}{path}"), |after| format!("{before}{path}?{after}"))
}

/// JavaScript keeps whole numbers exactly up to 2^53. Larger ones, such as nanoseconds since 1970, go to the page as text.
fn exact(value: &mut Value) {
    const MOST: u64 = 1 << 53;
    match value {
        Value::Number(n) if n.as_u64().or(n.as_i64().map(i64::unsigned_abs)).is_some_and(|n| n > MOST) => {
            *value = n.to_string().into();
        }
        Value::Array(all) => all.iter_mut().for_each(exact),
        Value::Object(all) => all.values_mut().for_each(exact),
        _ => (),
    }
}

/// The beginning of an answer that nobody can read, for people.
fn beginning(body: &str) -> String {
    let line = body.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(300) {
        Some((at, _)) => format!("{}...", &line[..at]),
        None => line,
    }
}
