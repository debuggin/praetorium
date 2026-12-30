//! The pages and what they ask, for this machine, and for other devices that have the key.

use crate::ask;
use crate::boards::{Boards, Change};
use crate::network::{Ends, Network};
use crate::office::Office;
use crate::plugins::{No, live};
use crate::private::Names;
use crate::run::End;
use crate::settings::Listen;
use crate::spoken;
use crate::tools::{Refusal, Tool, forma, pensum, tabula};
use crate::when;
use axum::body::Bytes;
use axum::extract::connect_info::IntoMakeServiceWithConnectInfo;
use axum::extract::{ConnectInfo, Path, Query, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::SystemTime;
use tokio::sync::Mutex;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

#[derive(rust_embed::Embed)]
#[folder = "ui/dist"]
struct Pages;

#[derive(Clone)]
pub struct Site {
    pub office: Arc<Office>,
    pub network: Arc<Network>,
    /// What opens a board from a command line, with {id} where the board's id belongs.
    pub command: Option<String>,
    /// Who knows it may end the program: it stands in a file that only this user can read.
    pub secret: Arc<str>,
    pub stop: Arc<End>,
}

pub fn site(site: Site) -> IntoMakeServiceWithConnectInfo<Router, Ends> {
    Router::new()
        .route("/api/hello", get(hello))
        .route("/api/stop", post(stop))
        .route("/api/hand-over", post(hand_over))
        .route("/api/network", get(network).post(listen))
        .route("/api/network/forget", post(forget))
        .route("/api/boards", get(boards))
        .route("/api/boards/screen", post(screen))
        .route("/api/boards/change", post(change_board))
        .route("/api/news", get(news))
        .route("/api/state", get(state))
        .route("/api/tasks", get(tasks))
        .route("/api/task/{id}", get(task))
        .route("/api/memories", get(memories))
        .route("/api/memories/find", get(find_memories))
        .route("/api/memory/{id}", get(memory))
        .route("/api/code", get(code))
        .route("/api/roots", get(roots))
        .route("/api/agents", get(agents))
        .route("/api/agent", get(agent))
        .route("/api/calls", get(calls))
        .route("/api/call/{n}", get(one_call))
        .route("/api/call_at", get(call_at))
        .route("/api/claims", get(claims))
        .route("/api/strip", get(strip))
        .route("/api/flow", get(flow))
        .route("/api/counts", get(counts))
        .route("/api/load", get(load))
        .route("/api/used", get(used))
        .route("/api/allowances", get(allowances))
        .route("/api/search/{what}", get(search))
        .route("/api/spoken/{what}", get(speaks))
        .route("/api/plugins", get(plugins))
        .route("/api/plugins/leave", get(leave))
        .route("/api/plugin/{plugin}/{query}", get(query))
        .route("/plugins/{plugin}/{*file}", get(plugin_file))
        .fallback(page)
        .layer(middleware::from_fn_with_state((site.clone(), Arc::new(Mutex::new(Names::default()))), only_who_may))
        .with_state(site)
        .into_make_service_with_connect_info::<Ends>()
}

/// What only the machine itself may ask, and the only things that change anything.
const OWN: [&str; 6] =
    ["/api/boards/screen", "/api/boards/change", "/api/stop", "/api/hand-over", "/api/network", "/api/network/forget"];

type Pictures = Arc<Mutex<Names>>;

fn private(uri: &Uri) -> bool {
    uri.query().is_some_and(|query| query.split('&').any(|part| part == "private=1"))
}

/// Another site that a browser shows can send requests here too, also under a name that leads to this machine. Those
/// carry a foreign Host or Origin and are refused. Another device is let in with the key: from the link, once, and from
/// then on by the cookie it was given for it.
async fn only_who_may(
    State((site, pictures)): State<(Site, Pictures)>,
    ConnectInfo(ends): ConnectInfo<Ends>,
    request: Request,
    next: Next,
) -> Response {
    let port = site.network.port;
    let headers = request.headers();
    let text = |name| headers.get(name).map(|value: &header::HeaderValue| value.to_str().unwrap_or("?").to_lowercase());
    let host = text(header::HOST).unwrap_or_default();
    let https = if ends.here() { &site.network.https } else { &site.network.lan_https };
    let domain = https.as_ref().filter(|https| ends.here() && !ends.tls && https.http_host(port, &host));
    let own = if domain.is_some() {
        vec![host.clone()]
    } else if ends.tls {
        vec![https.as_ref().unwrap().authority(port)]
    } else if ends.here() {
        vec![format!("127.0.0.1:{port}"), format!("[::1]:{port}"), format!("localhost:{port}")]
    } else {
        let name = sysinfo::System::host_name().unwrap_or_default().to_lowercase();
        let mut names = vec![ends.at.to_string(), format!("{name}:{port}"), format!("{name}.local:{port}")];
        names.extend(site.network.published.iter().map(|ip| format!("{ip}:{port}")));
        names
    };
    let path = request.uri().path();
    let private = private(request.uri());
    let host_fits = own.contains(&host);
    let scheme = if ends.tls { "https" } else { "http" };
    let origin_fits = text(header::ORIGIN).is_none_or(|origin| own.iter().any(|own| origin == format!("{scheme}://{own}")));
    let site_fits =
        headers.get("sec-fetch-site").is_none_or(|from| from == "same-origin" || from == "none") || !path.starts_with("/api/");
    if !(host_fits && origin_fits && site_fits) {
        return (StatusCode::FORBIDDEN, "Praetorium answers only its own pages.").into_response();
    }
    if let Some(https) = domain
        && https.acceptor().is_ok()
    {
        let path = request.uri().path_and_query().map_or("/", |part| part.as_str());
        let url = format!("https://{}{path}", https.authority(port));
        return (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, url.as_str()), (header::CACHE_CONTROL, "no-store")])
            .into_response();
    }
    if !ends.here() {
        // A cookie belongs to a host with all its ports, and another praetorium may run there.
        let cookie = format!("praetorium-{port}");
        let cookies = headers.get_all(header::COOKIE).iter().filter_map(|value| value.to_str().ok());
        let known = cookies
            .flat_map(|all| all.split(';'))
            .filter_map(|one| one.trim().split_once('='))
            .any(|(name, value)| name == cookie && site.network.opens(value));
        let given = request.uri().query().unwrap_or_default().split('&').find_map(|part| part.strip_prefix("key="));
        if path == "/"
            && let Some(key) = given
            && (known || !private && site.network.opens(key))
        {
            let page = if private { "/?private=1" } else { "/" };
            let mut response =
                (StatusCode::SEE_OTHER, [(header::LOCATION, page), (header::CACHE_CONTROL, "no-store")]).into_response();
            let policy = if ends.tls { "None; Secure" } else { "Lax" };
            if !private
                && site.network.opens(key)
                && let Ok(kept) = format!("{cookie}={key}; Path=/; Max-Age=34560000; HttpOnly; SameSite={policy}").parse()
            {
                response.headers_mut().insert(header::SET_COOKIE, kept);
            }
            return response;
        }
        if !known {
            return (StatusCode::FORBIDDEN, "Scan the QR code that Praetorium shows on its own machine.").into_response();
        }
        if OWN.contains(&path) {
            return (StatusCode::FORBIDDEN, "Only Praetorium's own machine can do this.").into_response();
        }
    }
    if !matches!(*request.method(), Method::GET | Method::HEAD) && !OWN.contains(&path) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let mut response = if private && path.starts_with("/api/") {
        picture(site, pictures, request, next).await.unwrap_or_else(|_| {
            Wrong(StatusCode::INTERNAL_SERVER_ERROR, "Praetorium could not hide the names.".into()).into_response()
        })
    } else {
        if private && matches!(path, "/" | "/index.html") {
            // Read the machine and Git while the browser loads the pages. Each data answer checks again.
            tokio::task::spawn_blocking(move || pictures.blocking_lock().learn(&site.office, &site.network));
        }
        next.run(request).await
    };
    let headers = response.headers_mut();
    for (name, value) in [
        (
            "content-security-policy",
            "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; base-uri 'none'; form-action 'none'",
        ),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("cross-origin-resource-policy", "same-origin"),
    ] {
        headers.insert(name, header::HeaderValue::from_static(value));
    }
    headers.entry(header::CACHE_CONTROL).or_insert(header::HeaderValue::from_static("no-store"));
    response
}

/// All answers that can contain the user's data pass here, including errors from the request extractors.
async fn picture(site: Site, pictures: Pictures, mut request: Request, next: Next) -> Result<Response, ()> {
    let path = request.uri().path().to_owned();
    request.extensions_mut().insert(pictures.clone());
    let response = next.run(request).await;
    let (mut parts, body) = response.into_parts();
    let Some(kind) = parts.headers.get(header::CONTENT_TYPE) else { return Ok(Response::from_parts(parts, body)) };
    let json = kind == "application/json";
    if !json && !kind.as_bytes().starts_with(b"text/plain") {
        return Ok(Response::from_parts(parts, body));
    }
    let bytes = axum::body::to_bytes(body, usize::MAX).await.map_err(|_| ())?;
    let body = tokio::task::spawn_blocking(move || {
        let mut value = if json {
            serde_json::from_slice(&bytes).map_err(|_| ())?
        } else {
            Value::String(String::from_utf8(bytes.to_vec()).map_err(|_| ())?)
        };
        {
            let mut names = pictures.blocking_lock();
            names.learn(&site.office, &site.network)?;
            names.usage_keys(&path, &mut value);
            names.code_paths(&path, &value);
            names.hide(&mut value, "");
        }
        if json { serde_json::to_vec(&value).map_err(|_| ()) } else { Ok(value.as_str().ok_or(())?.as_bytes().to_vec()) }
    })
    .await
    .map_err(|_| ())??;
    parts.headers.remove(header::CONTENT_LENGTH);
    Ok(Response::from_parts(parts, body.into()))
}

async fn page(State(site): State<Site>, ConnectInfo(ends): ConnectInfo<Ends>, uri: Uri) -> Response {
    let name = uri.path().trim_start_matches('/');
    let name = if name.is_empty() { "index.html" } else { name };
    match Pages::get(name) {
        Some(file) => {
            let kind = file.metadata.mimetype().to_string();
            // Names of built files change with what is in them.
            let keep = if name.starts_with("assets/") { "max-age=31536000, immutable" } else { "no-cache" };
            let headers = [(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, keep.into())];
            // Both domains may be the same. Only the connection tells them apart.
            if name == "index.html"
                && ends.here()
                && let Some(https) = &site.network.https
            {
                let mut local = String::from("<html data-local ");
                if !private(&uri) && (ends.tls || https.acceptor().is_ok()) {
                    local.push_str(&format!(r#"data-origin="https://{}" "#, https.authority(site.network.port)));
                }
                let page = String::from_utf8_lossy(&file.data).replacen("<html ", &local, 1);
                return (headers, page).into_response();
            }
            (headers, file.data).into_response()
        }
        None => (StatusCode::NOT_FOUND, "There is no such page.").into_response(),
    }
}

/// Who is sent something takes it in, here as `Bytes`, also where it says nothing: whoever answers without that closes the line,
/// and the answer can be lost while the rest still comes.
fn knows_the_secret(site: &Site, headers: &HeaderMap) -> bool {
    headers.get("praetorium-secret").is_some_and(|given| given.as_bytes() == site.secret.as_bytes())
}

/// Says to who looks for it on this machine where its pages are, and whether it runs in a container.
async fn hello(State(site): State<Site>, ConnectInfo(ends): ConnectInfo<Ends>) -> Answer {
    let mut told = json!({"praetorium": env!("CARGO_PKG_VERSION")});
    if ends.here() {
        told["container"] = std::env::var_os("PRAETORIUM_CONTAINER").is_some().into();
        let network = site.network.clone();
        told["url"] = aside(site, move |_| Ok(network.address().0.into())).await?.0;
    }
    Ok(Json(told))
}

async fn stop(State(site): State<Site>, headers: HeaderMap, _: Bytes) -> StatusCode {
    if !knows_the_secret(&site, &headers) {
        return StatusCode::FORBIDDEN;
    }
    site.stop.now();
    StatusCode::OK
}

/// Ends it as well, and the installed program takes its place. The answer is the number of the process that this will be.
async fn hand_over(State(site): State<Site>, headers: HeaderMap, _: Bytes) -> Response {
    if !knows_the_secret(&site, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    match site.stop.and_hand_over(&site.office, site.network.port) {
        Ok(pid) => pid.to_string().into_response(),
        Err(why) => (StatusCode::CONFLICT, why).into_response(),
    }
}

async fn boards(State(site): State<Site>, ConnectInfo(ends): ConnectInfo<Ends>) -> Answer {
    // Only of use on this machine, and it names folders of it.
    let command = site.command.clone().filter(|_| ends.here());
    aside(site, move |office| {
        let mut told = json!(Boards::read(&office.data).map_err(|why| Wrong(StatusCode::CONFLICT, why))?);
        if let Some(command) = command {
            told["command"] = command.into();
        }
        Ok(told)
    })
    .await
}

async fn screen(State(site): State<Site>, Json(screen): Json<crate::window::Screen>) -> Answer {
    aside(site, move |office| {
        screen.save(&office.data).map_err(|why| Wrong(StatusCode::BAD_REQUEST, why))?;
        Ok(json!({}))
    })
    .await
}

async fn change_board(State(site): State<Site>, Json(change): Json<Change>) -> Answer {
    aside(site, move |office| {
        let all = Boards::change(&office.data, change).map_err(|why| Wrong(StatusCode::CONFLICT, why))?;
        office.tell("boards");
        Ok(json!(all))
    })
    .await
}

async fn network(State(site): State<Site>) -> Answer {
    let network = site.network.clone();
    aside(site, move |_| Ok(network.told())).await
}

#[derive(Deserialize)]
struct Set {
    listen: Listen,
}

async fn listen(State(site): State<Site>, Json(asked): Json<Set>) -> Answer {
    let network = site.network.clone();
    aside(site, move |office| {
        network.set(asked.listen);
        office.tell("network");
        Ok(network.told())
    })
    .await
}

async fn forget(State(site): State<Site>, _: Bytes) -> Answer {
    let network = site.network.clone();
    aside(site, move |office| {
        network.forget().map_err(|why| Wrong(StatusCode::INTERNAL_SERVER_ERROR, why))?;
        office.tell("network");
        Ok(network.told())
    })
    .await
}

/// Tells a page what changed, for as long as it is open.
async fn news(
    State(site): State<Site>,
    Query(listener): Query<Listener>,
    uri: Uri,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    struct Watching(Arc<Office>, Listener);
    impl Drop for Watching {
        fn drop(&mut self) {
            self.0.watchers.fetch_sub(1, Ordering::Relaxed);
            if let Some(page) = &self.1.page {
                self.0.plugins.live.gone(page);
            }
        }
    }
    site.office.watchers.fetch_add(1, Ordering::Relaxed);
    if let Some(page) = &listener.page {
        site.office.plugins.live.comes(page);
    }
    let watching = Watching(site.office.clone(), listener);
    let picture = private(&uri);
    let heard = BroadcastStream::new(site.office.news.subscribe()).filter_map(move |what| {
        let answer = what.as_ref().ok().and_then(|what| what.strip_prefix(live::ANSWER)?.parse::<u64>().ok());
        // Only these refresh instructions go over a private stream. A missed or unknown one refreshes everything.
        let what = match &what {
            Ok(what) => match &**what {
                // It is of use only to a page that shows this answer.
                what if let Some(n) = answer => {
                    let page = watching.1.page.as_ref();
                    return page.filter(|page| watching.0.plugins.live.shows(page, n)).map(|_| Ok(Event::default().data(what)));
                }
                what @ ("tasks" | "memories" | "agents" | "calls" | "code" | "limits" | "load" | "network" | "boards"
                | "roots") => what,
                what if !picture => what,
                _ => "all",
            },
            _ => "all",
        };
        Some(Ok(Event::default().data(what)))
    });
    Sse::new(heard).keep_alive(KeepAlive::default())
}

/// A page that listens, by a name it has given itself. What it shows of plugins is asked for while it does.
#[derive(Deserialize)]
struct Listener {
    page: Option<String>,
}

async fn plugins(State(site): State<Site>) -> Answer {
    Ok(Json(site.office.plugins.told()))
}

#[derive(Deserialize)]
struct Asked {
    /// The values, by name, as one JSON.
    #[serde(default)]
    values: String,
    /// Who wants to hear of it when the answer is another one.
    page: Option<String>,
    /// Seconds, when it need not be asked as often as the plugin's settings file says.
    every: Option<u32>,
}

async fn query(State(site): State<Site>, Path((plugin, query)): Path<(String, String)>, Query(asked): Query<Asked>) -> Answer {
    let given = if asked.values.is_empty() { Ok(Default::default()) } else { serde_json::from_str(&asked.values) };
    let given = given.map_err(|_| No::Asked(format!("The values for {query} are not readable.")))?;
    let plugins = &site.office.plugins;
    let (of, found, given) = plugins.find(&plugin, &query, given)?;
    match asked.page {
        Some(page) => Ok(Json(live::watch(&site.office, &page, of, &query, found, given, asked.every).await?)),
        None => {
            let mut answer = plugins.ask(&of, found, given).await?;
            answer["at"] = when::now().into();
            Ok(Json(answer))
        }
    }
}

#[derive(Deserialize)]
struct Leaves {
    page: String,
    n: u64,
}

/// A page shows this answer no more.
async fn leave(State(site): State<Site>, Query(asked): Query<Leaves>) -> Answer {
    site.office.plugins.live.leaves(&asked.page, asked.n);
    Ok(Json(json!({})))
}

async fn plugin_file(State(site): State<Site>, Path((plugin, file)): Path<(String, String)>) -> Response {
    let found = tokio::task::spawn_blocking(move || site.office.plugins.file(&plugin, &file)).await;
    match found.ok().flatten() {
        Some((kind, bytes)) => ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "no-cache")], bytes).into_response(),
        None => (StatusCode::NOT_FOUND, "No plugin has such a file.").into_response(),
    }
}

struct Wrong(StatusCode, String);

impl From<No> for Wrong {
    fn from(no: No) -> Self {
        match no {
            No::Unknown(why) => Wrong(StatusCode::NOT_FOUND, why),
            No::Asked(why) => Wrong(StatusCode::BAD_REQUEST, why),
            No::Source(why) => Wrong(StatusCode::BAD_GATEWAY, why),
        }
    }
}

impl IntoResponse for Wrong {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}

impl From<Refusal> for Wrong {
    fn from(refusal: Refusal) -> Self {
        let status = if matches!(refusal, Refusal::Away(_)) { StatusCode::BAD_GATEWAY } else { StatusCode::BAD_REQUEST };
        Wrong(status, refusal.to_string())
    }
}

impl From<rusqlite::Error> for Wrong {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::QueryReturnedNoRows => Wrong(StatusCode::NOT_FOUND, "Praetorium knows nothing by this name.".into()),
            e => Wrong(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        }
    }
}

type Answer = Result<Json<Value>, Wrong>;

/// Runs what waits for a tool or the disk beside the threads that serve the pages.
async fn aside(site: Site, work: impl FnOnce(&Office) -> Result<Value, Wrong> + Send + 'static) -> Answer {
    let done = tokio::task::spawn_blocking(move || work(&site.office)).await;
    done.map_err(|e| Wrong(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?.map(Json)
}

fn unread(what: &str) -> Wrong {
    Wrong(StatusCode::BAD_GATEWAY, format!("{what} answered in a way that praetorium cannot read."))
}

async fn state(State(site): State<Site>) -> Answer {
    aside(site, |office| {
        let tools = Tool::ALL.map(|tool| json!({"name": tool.name(), "url": office.tools.url(tool)}));
        Ok(json!({
            "tools": tools,
            "homes": *office.homes.read().unwrap(),
            "reading": {
                "first": office.progress.first.load(Ordering::Relaxed),
                "done": office.progress.done.load(Ordering::Relaxed),
                "total": office.progress.total.load(Ordering::Relaxed)
            },
            "ready": office.ready.load(Ordering::Relaxed),
            "wrong": *office.wrong.read().unwrap(),
            "unseen": *office.unseen.read().unwrap(),
            "data": office.data,
        }))
    })
    .await
}

async fn tasks(State(site): State<Site>) -> Answer {
    aside(site, |office| Ok(json!(*office.mirror.tasks.read().unwrap()))).await
}

async fn task(State(site): State<Site>, Path(id): Path<String>) -> Answer {
    aside(site, move |office| {
        let answer = office.tools.ask(Tool::Pensum, "read", json!({"id": id}))?;
        pensum::brief(&answer).map(|brief| json!(brief)).ok_or_else(|| unread("Pensum"))
    })
    .await
}

async fn memories(State(site): State<Site>) -> Answer {
    aside(site, |office| Ok(json!(*office.mirror.memories.read().unwrap()))).await
}

#[derive(Deserialize)]
struct FindMemories {
    q: String,
    #[serde(default)]
    exact: bool,
    #[serde(default)]
    project: String,
}

async fn find_memories(State(site): State<Site>, Query(asked): Query<FindMemories>) -> Answer {
    aside(site, move |office| {
        let mut arguments = json!({"questions": [asked.q], "limit": 40, "exact": asked.exact});
        if !asked.project.is_empty() {
            arguments["project"] = asked.project.into();
        }
        Ok(json!(tabula::recalled(&office.tools.ask(Tool::Tabula, "recall", arguments)?)))
    })
    .await
}

async fn memory(State(site): State<Site>, Path(id): Path<String>) -> Answer {
    aside(site, move |office| {
        let answer = office.tools.ask(Tool::Tabula, "read", json!({"id": id, "old_texts": true}))?;
        tabula::whole(&answer).map(|whole| json!(whole)).ok_or_else(|| unread("Tabula"))
    })
    .await
}

#[derive(Deserialize)]
struct FindCode {
    pattern: String,
    path: String,
    #[serde(default)]
    glob: String,
    /// A language: then the pattern is a piece of its code.
    #[serde(default)]
    lang: String,
    #[serde(default)]
    ignore_case: bool,
}

async fn code(State(site): State<Site>, Query(mut asked): Query<FindCode>, pictures: Option<Extension<Pictures>>) -> Answer {
    if let Some(Extension(names)) = pictures {
        asked.path = names.lock().await.code_path(&asked.path).map_err(|why| Wrong(StatusCode::BAD_REQUEST, why))?;
    }
    aside(site, move |office| {
        let asked_at = SystemTime::now();
        let globs: Vec<&str> = asked.glob.split_whitespace().collect();
        let found = if asked.lang.is_empty() {
            let mut arguments = json!({"pattern": asked.pattern, "path": [asked.path], "head_limit": 400});
            if !globs.is_empty() {
                arguments["glob"] = json!(globs);
            }
            if asked.ignore_case {
                arguments["-i"] = true.into();
            }
            forma::found(&office.tools.ask(Tool::Forma, "grep", arguments)?)
        } else {
            forma::found(&forma::by_syntax(&office.tools, &asked.pattern, &asked.lang, &globs, &asked.path)?)
        };
        // When one file alone was searched, what is told as the folder is the file itself.
        let base = std::path::Path::new(&found.base);
        let whole = |path: &String| if base.is_file() { base.to_path_buf() } else { base.join(path) };
        office.show_code(found.files.iter().map(|file| whole(&file.path)).collect(), asked_at);
        Ok(json!(found))
    })
    .await
}

async fn roots(State(site): State<Site>) -> Answer {
    aside(site, |office| Ok(json!(office.roots()))).await
}

async fn agents(State(site): State<Site>, Query(asked): Query<ask::AgentsAsked>) -> Answer {
    aside(site, move |office| {
        let mut told = ask::agents(&office.index, &office.living.read().unwrap().clone(), &asked)?;
        ask::joined(&mut told, &crate::limits::displayed(&office.index, &office.homes.read().unwrap(), &office.user)?);
        Ok(told)
    })
    .await
}

#[derive(Deserialize)]
struct One {
    id: String,
}

async fn agent(State(site): State<Site>, Query(one): Query<One>) -> Answer {
    aside(site, move |office| Ok(ask::agent(&office.index, &office.living.read().unwrap().clone(), &one.id)?)).await
}

async fn calls(State(site): State<Site>, Query(asked): Query<ask::CallsAsked>) -> Answer {
    aside(site, move |office| Ok(ask::calls(&office.index, &asked)?)).await
}

async fn one_call(State(site): State<Site>, Path(n): Path<i64>) -> Answer {
    aside(site, move |office| Ok(ask::one_call(&office.index, n)?)).await
}

#[derive(Deserialize)]
struct At {
    agent: String,
    line: i64,
}

async fn call_at(State(site): State<Site>, Query(at): Query<At>) -> Answer {
    aside(site, move |office| Ok(ask::call_at(&office.index, &at.agent, at.line)?)).await
}

async fn claims(State(site): State<Site>) -> Answer {
    aside(site, |office| {
        let tasks = office.mirror.tasks.read().unwrap();
        let claimed = tasks.items.iter().filter(|task| task.item.state == "claimed");
        let claimed: Vec<_> = claimed.map(|task| (task.item.id.clone(), task.item.holder_id())).collect();
        drop(tasks);
        Ok(ask::claims(&office.index, &office.living.read().unwrap().clone(), &claimed)?)
    })
    .await
}

#[derive(Deserialize)]
struct Hours {
    hours: i64,
}

async fn strip(State(site): State<Site>, Query(asked): Query<Hours>) -> Answer {
    aside(site, move |office| Ok(ask::strip(&office.index, when::now() - asked.hours.clamp(1, 24 * 400) * 3_600_000)?)).await
}

#[derive(Deserialize)]
struct Since {
    since: i64,
}

async fn flow(State(site): State<Site>, Query(asked): Query<Since>) -> Answer {
    aside(site, move |office| Ok(ask::flow(&office.index, asked.since)?)).await
}

async fn counts(State(site): State<Site>) -> Answer {
    aside(site, |office| Ok(ask::counts(&office.index)?)).await
}

async fn load(State(site): State<Site>) -> Answer {
    aside(site, |office| {
        let mut load = json!(*office.load.read().unwrap());
        for share in load["agents"].as_array_mut().into_iter().flatten() {
            share["about"] = crate::used::about(&office.index, share["agent"].as_str().unwrap_or_default())?;
        }
        Ok(load)
    })
    .await
}

async fn used(
    State(site): State<Site>,
    Query(mut asked): Query<crate::used::Asked>,
    pictures: Option<Extension<Pictures>>,
) -> Answer {
    if let Some(Extension(names)) = pictures {
        asked.account = names.lock().await.account_filter(&asked.account);
    }
    aside(site, move |office| Ok(crate::used::used(&office.index, &asked)?)).await
}

async fn allowances(State(site): State<Site>) -> Answer {
    let office = site.office.clone();
    aside(site, move |_| Ok(office.allowances()?)).await
}

#[derive(Deserialize)]
struct Search {
    q: String,
}

async fn search(State(site): State<Site>, Path(what): Path<String>, Query(asked): Query<Search>) -> Answer {
    aside(site, move |office| {
        let q = asked.q.trim().to_string();
        match what.as_str() {
            "tasks" => {
                // Those whose title or id has the words are here already; pensum finds more by what they mean.
                let words: Vec<String> = q.to_lowercase().split_whitespace().map(str::to_string).collect();
                let tasks = office.mirror.tasks.read().unwrap().clone();
                let fits = |text: String| words.iter().all(|word| text.contains(word));
                let named = tasks.items.iter().filter(|t| fits(format!("{} {}", t.item.id, t.item.title).to_lowercase()));
                let mut found: Vec<Value> = named.take(6).map(|task| json!(task)).collect();
                for project in &tasks.projects {
                    if found.len() >= 6 {
                        break;
                    }
                    let answer =
                        office.tools.ask(Tool::Pensum, "find", json!({"questions": [q], "project": project, "limit": 3}))?;
                    let more = answer
                        .lines()
                        .filter_map(pensum::listed)
                        .filter_map(|item| tasks.items.iter().find(|t| t.item.id == item.id));
                    let new: Vec<Value> = more.map(|task| json!(task)).filter(|task| !found.contains(task)).collect();
                    found.extend(new);
                }
                Ok(found.into())
            }
            "memories" => {
                let answer = office.tools.ask(Tool::Tabula, "recall", json!({"questions": [q], "limit": 6}))?;
                Ok(json!(tabula::recalled(&answer)))
            }
            "agents" => Ok(json!(ask::find_agents(&office.index, &office.living.read().unwrap().clone(), &q)?)),
            "calls" => {
                let mut found =
                    ask::calls(&office.index, &ask::CallsAsked { q, at: Some(i64::MAX), n: Some(0), ..Default::default() })?;
                Ok(found["calls"].as_array_mut().map(|calls| calls.drain(..calls.len().min(6)).collect()).unwrap_or_default())
            }
            _ => Err(Wrong(StatusCode::NOT_FOUND, format!("Nothing can be searched as {what}."))),
        }
    })
    .await
}

#[derive(Deserialize)]
struct Spoken {
    #[serde(default)]
    q: String,
    line: Option<usize>,
    /// What else the text names that says where to look: projects and whole paths, one on each line.
    #[serde(default)]
    about: String,
}

/// What a word in a text stands for.
async fn speaks(State(site): State<Site>, Path(what): Path<String>, Query(asked): Query<Spoken>) -> Answer {
    aside(site, move |office| match what.as_str() {
        "commit" => {
            let tasks = office.mirror.tasks.read().unwrap().clone();
            match tasks.away {
                Some(why) => Err(Refusal::Away(why).into()),
                None => Ok(json!(spoken::commit(&office.tools, &tasks.projects, &asked.q)?)),
            }
        }
        "agent" => Ok(json!(spoken::agents(&office.index, &asked.q)?)),
        "names" => Ok(json!(spoken::names(&office.index)?)),
        "file" => Ok(json!(spoken::files(office, &asked.q, asked.line, &asked.about)?)),
        "functions" => Ok(json!(spoken::functions(office, &asked.q.split('\n').collect::<Vec<_>>(), &asked.about)?)),
        _ => Err(Wrong(StatusCode::NOT_FOUND, format!("Nothing in a text is looked for as {what}."))),
    })
    .await
}
