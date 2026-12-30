//! Plugins as the program reads and serves them: a value reaches the source as a value, only the queries of a settings file are
//! sent, and what is wrong with one plugin is told of that one alone.

mod served;

use serde_json::{Value, json};
use served::{HERE, OUTSIDE, Served, ask_at};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A source that takes down what it is asked, and answers what it is told to.
struct Source {
    url: String,
    heard: Arc<Mutex<Vec<(String, String)>>>,
    says: Arc<Mutex<(u16, String)>>,
    /// So long it takes over each answer.
    slow: Arc<Mutex<Duration>>,
}

impl Source {
    fn open(says: &str) -> Self {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let (heard, says) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new((200, says.to_string()))));
        let slow = Arc::new(Mutex::new(Duration::ZERO));
        let (list, answer, rest) = (heard.clone(), says.clone(), slow.clone());
        std::thread::spawn(move || {
            for stream in server.incoming().flatten() {
                let mut stream = BufReader::new(stream);
                let (mut head, mut length) = (String::new(), 0);
                while !head.ends_with("\r\n\r\n") {
                    let from = head.len();
                    if stream.read_line(&mut head).unwrap_or(0) == 0 {
                        break;
                    }
                    if let Some(n) = head[from..].to_lowercase().strip_prefix("content-length:") {
                        length = n.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                let _ = stream.read_exact(&mut body);
                list.lock().unwrap().push((head, String::from_utf8(body).unwrap()));
                let rest = *rest.lock().unwrap();
                std::thread::sleep(rest);
                let (status, says) = answer.lock().unwrap().clone();
                let _ = write!(
                    stream.get_mut(),
                    "HTTP/1.1 {status} So\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{says}",
                    says.len()
                );
            }
        });
        Self { url, heard, says, slow }
    }
    fn count(&self) -> usize {
        self.heard.lock().unwrap().len()
    }
    fn last(&self) -> (String, String) {
        self.heard.lock().unwrap().last().cloned().unwrap()
    }
}

/// What a form has under a name, as the source reads it.
fn form(body: &str, name: &str) -> String {
    let value = body.split('&').find_map(|pair| pair.strip_prefix(name)?.strip_prefix('=')).unwrap();
    let mut bytes = Vec::new();
    let mut rest = value.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'+' => b' ',
            b'%' => {
                let code = [rest.next().unwrap(), rest.next().unwrap()];
                u8::from_str_radix(std::str::from_utf8(&code).unwrap(), 16).unwrap()
            }
            byte => byte,
        });
    }
    String::from_utf8(bytes).unwrap()
}

fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("plugins-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn plugin(data: &Path, name: &str, about: &str) {
    let own = data.join("plugins").join(name);
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("plugin.toml"), about).unwrap();
    std::fs::write(own.join("plugin.js"), "export const pages = {}").unwrap();
}

fn escaped(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

/// Asks from this machine, or as a phone that was let in.
fn get(served: &Served, from: Ipv4Addr, path: &str) -> (u16, Value) {
    let host = format!("{from}:{}", served.port);
    let told = served.network.told();
    let key = told["links"][0]["url"].as_str().and_then(|url| url.split_once("/?key=")).map_or("", |(_, key)| key);
    let cookie = format!("praetorium-{}={key}", served.port);
    let (status, answer) = ask_at(from, served.port, &format!("GET {path}"), &[("Host", &host), ("Cookie", &cookie)]);
    let body = answer.split_once("\r\n\r\n").unwrap().1;
    // An answer may come in pieces, each after its length.
    (status, serde_json::from_str(body).unwrap_or_else(|_| body.into()))
}

const ROWS: &str = r#"{"output":[{"records":{"schema":{"column_schemas":[{"name":"body","data_type":"String"}]},"rows":[["cast off"]]}}],"execution_time_ms":1}"#;

#[test]
fn a_value_stays_a_value_and_only_known_queries_are_sent() {
    let source = Source::open(ROWS);
    let data = folder("values");
    std::fs::write(data.join("token.txt"), "ferry:tide\n").unwrap();
    let settings = format!(
        "find = false\nnetwork = 'all'\n[plugins.quay.settings]\ntop = ['a']\n[plugins.quay.sources.store]\nurl = '{}/v1/sql?db=public'\ntoken_file = '{}'\n[plugins.gone.settings]\nx = 1\n",
        source.url,
        data.join("token.txt").display()
    );
    std::fs::write(data.join("settings.toml"), settings).unwrap();
    plugin(
        &data,
        "quay",
        r#"
interface = 1
name = "Quay"
[settings]
top = []
long = 60
[sources.store]
kind = "greptimedb"
url = "http://127.0.0.1:1/v1/sql"
[queries.logs]
source = "store"
values = { text = "text", limit = { kind = "number", usual = 5 } }
sql = "SELECT body FROM logs WHERE body = {{text}} LIMIT {{limit}}"
"#,
    );
    let served = Served::new(&data, 0);
    let evil = r#"it's "low"; DROP TABLE logs; -- \"#;
    let values = escaped(&json!({"text": evil}).to_string());
    for from in [HERE, OUTSIDE] {
        let (status, answer) = get(&served, from, &format!("/api/plugin/quay/logs?values={values}"));
        assert_eq!((status, &answer["rows"]), (200, &json!([["cast off"]])), "{answer}");
        assert_eq!(answer["columns"], json!([{"name": "body", "type": "String"}]));
        let (head, body) = source.last();
        assert!(head.starts_with("POST /v1/sql?db=public HTTP/1.1"), "{head}");
        assert!(head.to_lowercase().contains("authorization: basic zmvycnk6dglkzq=="), "{head}");
        assert_eq!(form(&body, "sql"), r#"SELECT body FROM logs WHERE body = 'it''s "low"; DROP TABLE logs; -- \' LIMIT 5"#);
    }
    let asked = source.count();
    for (path, status, why) in [
        ("quay/drop?values=%7B%7D".into(), 404, "The plugin.toml of quay has no query drop."),
        ("quay/logs".into(), 400, "The query logs needs a value for text."),
        (format!("quay/logs?values={}", escaped(r#"{"text":"a","sql":"DROP"}"#)), 400, "The query logs takes no value sql."),
        (
            format!("quay/logs?values={}", escaped(r#"{"text":"a","limit":"1; DROP"}"#)),
            400,
            "The query logs needs a number for limit.",
        ),
        ("quay/logs?values=DROP".into(), 400, "The values for logs are not readable."),
        ("pier/logs".into(), 404, "There is no plugin pier."),
    ] {
        for from in [HERE, OUTSIDE] {
            let (is, answer) = get(&served, from, &format!("/api/plugin/{path}"));
            assert_eq!((is, answer["error"].as_str()), (status, Some(why)), "{path}");
        }
    }
    assert_eq!(source.count(), asked, "none of these reached the source");
    let host = format!("{OUTSIDE}:{}", served.port);
    assert_eq!(ask_at(OUTSIDE, served.port, "GET /api/plugin/quay/logs", &[("Host", &host)]).0, 403, "a device without the key");

    let told = get(&served, HERE, "/api/plugins").1;
    assert_eq!(told["all"].as_array().unwrap().len(), 1, "one that is only named in the settings is none");
    assert_eq!(told["all"][0]["settings"], json!({"top": ["a"], "long": 60}));
    // What the source itself refuses, and that it is away, is told in its words.
    *source.says.lock().unwrap() = (400, r#"{"code":4001,"error":"Table not found: logs"}"#.into());
    let (status, answer) = get(&served, HERE, &format!("/api/plugin/quay/logs?values={values}"));
    assert_eq!((status, answer["error"].as_str()), (502, Some("store: Table not found: logs")));
    *source.says.lock().unwrap() = (401, String::new());
    let (_, answer) = get(&served, HERE, &format!("/api/plugin/quay/logs?values={values}"));
    assert!(answer["error"].as_str().unwrap().contains("refuses the token"), "{answer}");
    drop(served);
    let _ = std::fs::remove_dir_all(data);
}

/// The page's news, line by line, until the page is closed.
struct News(BufReader<TcpStream>);
impl News {
    fn open(port: u16, page: &str) -> Self {
        let mut stream = TcpStream::connect((HERE, port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        write!(stream, "GET /api/news?page={page} HTTP/1.1\r\nHost: {HERE}:{port}\r\n\r\n").unwrap();
        let mut news = Self(BufReader::new(stream));
        while news.line() != "" {}
        news
    }
    fn line(&mut self) -> String {
        let mut line = String::new();
        self.0.read_line(&mut line).unwrap();
        line.trim_end().into()
    }
    fn answer(&mut self) -> u64 {
        loop {
            if let Some(n) = self.line().strip_prefix("data: answer ") {
                return n.parse().unwrap();
            }
        }
    }
}

fn until(what: &str, is: impl Fn() -> bool) {
    let begin = Instant::now();
    while !is() {
        assert!(begin.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_live_query_is_asked_once_for_all_and_ends_with_the_last_page() {
    let source = Source::open("[1]");
    let data = folder("live");
    let about = format!(
        "interface = 1\nname = 'Tide'\n[sources.gauge]\nkind = 'http'\nurl = '{}'\n[queries.now]\nsource = 'gauge'\nevery = 1\npath = '/now'\nparams = {{ at = '{{{{at}}}}' }}\nvalues = {{ at = 'text' }}\n",
        source.url
    );
    plugin(&data, "tide", &about);
    let served = Served::new(&data, 0);
    let live = &served.office.plugins.live;
    let at = escaped(&json!({"at": "quay & pier"}).to_string());
    let watch = |page: &str| get(&served, HERE, &format!("/api/plugin/tide/now?page={page}&values={at}"));
    assert_eq!(watch("one").0, 400, "a page that does not listen cannot be told");
    assert_eq!(live.count(), 0);

    let mut one = News::open(served.port, "one");
    let mut first = watch("one").1;
    let n = first["n"].as_u64().unwrap();
    // Even the local source can miss the first reply. The page then gets its answer through the news.
    if first == json!({"n": n}) {
        assert_eq!(one.answer(), n);
        first = watch("one").1;
    }
    let mut two = News::open(served.port, "two");
    let second = watch("two").1;
    assert_eq!((&first["answer"]["json"], &first["n"]), (&json!([1]), &second["n"]));
    assert_eq!(live.count(), 1, "the same question of two pages is one");
    assert!(source.last().0.starts_with("GET /now?at=quay%20%26%20pier "), "{}", source.last().0);
    let asked = source.count();
    until("it is asked again by itself", || source.count() >= asked + 2);

    *source.says.lock().unwrap() = (200, "[2]".into());
    assert_eq!((one.answer(), two.answer()), (n, n), "only another answer is told, and to both");
    assert_eq!(watch("one").1["answer"]["json"], json!([2]));
    // That the source is away is told as well, and that it is back.
    *source.says.lock().unwrap() = (500, "low tide".into());
    assert_eq!(one.answer(), n);
    assert_eq!(watch("one").1["wrong"], "gauge: it answers 500. low tide");
    *source.says.lock().unwrap() = (200, "[3]".into());
    assert_eq!(one.answer(), n);
    assert_eq!(watch("one").1["answer"]["json"], json!([3]));

    // A slow source keeps no page waiting. Its answer comes by the news.
    *source.slow.lock().unwrap() = Duration::from_millis(1500);
    let late = escaped(&json!({"at": "sea"}).to_string());
    let begin = Instant::now();
    let told = get(&served, HERE, &format!("/api/plugin/tide/now?page=one&values={late}")).1;
    assert!(begin.elapsed() < Duration::from_millis(1400), "{:?}", begin.elapsed());
    let own = told["n"].as_u64().unwrap();
    assert_eq!(told, json!({"n": own}));
    while one.answer() != own {}
    assert_eq!(get(&served, HERE, &format!("/api/plugin/tide/now?page=one&values={late}")).1["answer"]["json"], json!([3]));
    assert_eq!(get(&served, HERE, &format!("/api/plugins/leave?page=one&n={own}")).0, 200);
    *source.slow.lock().unwrap() = Duration::ZERO;

    assert_eq!(get(&served, HERE, &format!("/api/plugins/leave?page=one&n={n}")).0, 200);
    assert_eq!(live.count(), 1, "the other page still shows it");
    drop(two);
    // The server notices at the next thing it wants to say.
    until("with the last page it ends", || {
        served.office.tell("tasks");
        live.count() == 0
    });
    let asked = source.count();
    std::thread::sleep(Duration::from_millis(2500));
    assert!(source.count() <= asked + 1, "nobody looks, and nothing is asked");
    drop(served);
    let _ = std::fs::remove_dir_all(data);
}

/// A source may close a line that has been idle in the moment in which it is used again. Here it always does.
#[test]
fn a_line_that_the_source_closes_costs_no_answer() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in server.incoming().flatten() {
            std::thread::spawn(move || {
                let mut stream = BufReader::new(stream);
                let mut line = String::new();
                while stream.read_line(&mut line).unwrap_or(0) > 2 {
                    line.clear();
                }
                let _ = write!(stream.get_mut(), "HTTP/1.1 200 OK\r\nContent-Length: 1\r\nConnection: keep-alive\r\n\r\n1");
                let _ = stream.read_line(&mut line);
            });
        }
    });
    let data = folder("lines");
    let about = "interface = 1\nname = 'Tide'\n[sources.gauge]\nkind = 'http'\nurl = 'URL'\n[queries.now]\nsource = 'gauge'\n";
    plugin(&data, "tide", &about.replace("URL", &url));
    let served = Served::new(&data, 0);
    for n in 0..4 {
        let (status, answer) = get(&served, HERE, "/api/plugin/tide/now");
        assert_eq!((status, &answer["json"]), (200, &json!(1)), "question {n}: {answer}");
    }
    drop(served);
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn what_is_wrong_with_one_is_told_of_that_one() {
    let data = folder("wrong");
    let good = "interface = 1\nname = 'Good'\n[pages.one]\nname = 'One'\n[pages.another]\nname = 'Another'\nboard = true\n[widgets.two]\nname = 'Two'\npage = 'one'\n";
    plugin(&data, "good", good);
    plugin(&data, "board", "interface = 2\nname = 'Board'");
    plugin(&data, "filters", "interface = 3\nname = 'Filters'");
    let source = "[sources.s]\nkind = 'greptimedb'\nurl = 'http://127.0.0.1:1'\n";
    let query = |rest: &str| format!("interface = 1\nname = 'x'\n{source}[queries.q]\nsource = 's'\n{rest}");
    let wrong = [
        (
            "a-newer",
            "interface = 4\nname = 'x'\nholograms = true".to_string(),
            "It is written for interface 4 of plugins, and this Praetorium has 3.",
        ),
        ("b-none", "name = 'x'".into(), "does not say which interface"),
        ("c-broken", "interface = 1\nname = 'x".into(), "line 2"),
        ("d-unknown", "interface = 1\nname = 'x'\npage = 1".into(), "unknown field `page`"),
        (
            "e-kind",
            "interface = 1\nname = 'x'\n[sources.s]\nkind = 'oracle'\nurl = 'http://a'".into(),
            "Known are greptimedb and http.",
        ),
        ("f-source", "interface = 1\nname = 'x'\n[queries.q]\nsource = 't'\nsql = 'SELECT 1'".into(), "there is no source t"),
        ("g-quotes", query("values = { v = 'text' }\nsql = \"SELECT '{{v}}'\""), "The query q: a value stands within quotes"),
        ("h-writes", query("sql = 'DROP TABLE a'"), "has to begin with one of SELECT"),
        ("i-value", query("values = { v = 'colour' }\nsql = 'SELECT {{v}}'"), "a value is text, texts, number"),
        (
            "j-page",
            "interface = 1\nname = 'x'\n[widgets.w]\nname = 'w'\npage = 'nowhere'".into(),
            "a page nowhere that is not there",
        ),
        (
            "k-set",
            "interface = 1\nname = 'x'\n[settings]\nrows = 3".into(),
            "sets rows in [plugins.k-set.settings] to string, and it has to be integer",
        ),
        ("l-style", "interface = 1\nname = 'x'\nstyle = 'no.css'".into(), "There is no no.css in its folder."),
        (
            "n-key",
            query("evry = 3\nsql = 'SELECT 1'"),
            "The query q: evry is not known there. For a source of the kind greptimedb there are source, every, values, sql.",
        ),
        ("o-own", good.into(), "What settings.toml has in [plugins.o-own] is not right. unknown field `rows`"),
        ("m n", good.into(), "Its folder needs a name of letters"),
    ];
    std::fs::write(
        data.join("settings.toml"),
        "find = false\n[plugins.k-set.settings]\nrows = 'many'\n[plugins.o-own]\nrows = 3\n",
    )
    .unwrap();
    for (name, about, _) in &wrong {
        plugin(&data, name, about);
    }
    std::fs::create_dir_all(data.join("plugins/.git")).unwrap();
    std::fs::create_dir_all(data.join("plugins/empty")).unwrap();
    std::fs::write(data.join("plugins/notes.txt"), "").unwrap();
    let served = Served::new(&data, 0);
    let told = get(&served, HERE, "/api/plugins").1;
    let all = told["all"].as_array().unwrap();
    assert_eq!(all.len(), wrong.len() + 4, "{told}");
    let one = |name: &str| all.iter().find(|one| one["key"] == name).unwrap();
    assert_eq!(one("good")["wrong"], Value::Null);
    assert_eq!(one("board")["wrong"], Value::Null);
    assert_eq!(one("filters")["wrong"], Value::Null);
    assert_eq!(told["interface"], 3);
    assert_eq!(
        one("good")["pages"],
        json!([{"name": "One", "icon": null, "board": false, "key": "one"}, {"name": "Another", "icon": null, "board": true, "key": "another"}]),
        "in their order"
    );
    assert_eq!(one("empty")["wrong"], "There is no plugin.toml in its folder.");
    for (name, _, why) in &wrong {
        let said = one(name)["wrong"].as_str().unwrap_or_default();
        assert!(said.contains(why), "{name}: {said}");
    }
    drop(served);
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn only_what_a_page_needs_is_given_out() {
    let data = folder("files");
    plugin(&data, "quay", "interface = 1\nname = 'Quay'");
    let own = data.join("plugins/quay");
    std::fs::create_dir_all(own.join(".git")).unwrap();
    std::fs::create_dir_all(own.join("parts")).unwrap();
    for file in ["parts/a.js", "look.css", ".git/x.js", "token.txt", "page.html"] {
        std::fs::write(own.join(file), "own").unwrap();
    }
    std::fs::write(data.join("plugins/other.js"), "other").unwrap();
    let served = Served::new(&data, 0);
    let host = format!("{HERE}:{}", served.port);
    let file = |path: &str| ask_at(HERE, served.port, &format!("GET /plugins/{path}"), &[("Host", &host)]);
    for (path, kind) in
        [("quay/plugin.js", "text/javascript"), ("quay/parts/a.js", "text/javascript"), ("quay/look.css", "text/css")]
    {
        let (status, answer) = file(path);
        assert!(status == 200 && answer.to_lowercase().contains(&format!("content-type: {kind}\r\n")), "{path}: {answer}");
        assert!(answer.contains("nosniff") && answer.to_lowercase().contains("cross-origin-resource-policy: same-origin"));
    }
    for path in [
        "quay/plugin.toml",
        "quay/token.txt",
        "quay/page.html",
        "quay/.git/x.js",
        "quay/../other.js",
        "quay/..%2Fother.js",
        "quay/..%5Cother.js",
        "quay/parts",
        "pier/plugin.js",
    ] {
        assert_eq!(file(path).0, 404, "{path}");
    }
    drop(served);
    let _ = std::fs::remove_dir_all(data);
}
