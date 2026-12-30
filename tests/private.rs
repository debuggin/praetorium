//! The same server, data, requests and live stream, with and without the choice in the address.
mod harbour;
mod served;

use harbour::{ALL, Harbour, MAIN, desk};
use praetorium::homes::App;
use praetorium::index;
use praetorium::scan::{self, Which};
use praetorium::settings::Listen;
use serde_json::{Value, json};
use served::{HERE, OUTSIDE, Served, ask_at};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::time::Duration;

const PERSONAL: &str = r#"Ed emailed the editor from /home/WREN72 and C:\Users\wReN72\.CLAUDE-NIGHT.
{"command":"cd C:\\Users\\Wren72\\.claude-night"} At DOCK-PC, MáRIN Tide uses Mate+Fares@jetty.example,
boatman@pier.example and SKIPPER39, 192.168.57.25:8000, 10.15.5.32, 172.29.1.49, [fd01:af::1].
Version 10.2.3 on p-5tb8e. In /home/Wren72/.codex/ and C:\Users\Wren72\.claude\.
Visit PIER.berth.example and localhost.berth.example."#;
const NEEDLES: &[&str] = &[
    "wren72",
    "claude-night",
    "dock-pc",
    "márin tide",
    "mate+fares",
    "boatman",
    "skipper39",
    "berth.example",
    "192.168.57.25",
    "10.15.5.32",
    "172.29.1.49",
    "fd01:af::1",
];

fn hits(text: &str) -> usize {
    let text = text.to_lowercase();
    NEEDLES.iter().filter(|word| text.contains(**word)).count()
}

fn address(path: &str, private: bool) -> String {
    if !private {
        return path.into();
    }
    let sep = if path.contains('?') { '&' } else { '?' };
    format!("{path}{sep}private=1")
}

#[test]
fn every_answer() {
    // Set the system and Git names for this process alone. No other test shares its environment.
    if std::env::var_os("PRAETORIUM_TEST_PICTURE").is_none() {
        let done = harbour::child(&std::env::current_exe().unwrap())
            .args(["--exact", "every_answer", "--nocapture"])
            .env("PRAETORIUM_TEST_PICTURE", "1")
            .env("USERNAME", "ed")
            .env("LOGNAME", "p")
            .env("COMPUTERNAME", "dock-pc")
            .env("GIT_CONFIG_COUNT", "2")
            .env("GIT_CONFIG_KEY_0", "user.name")
            .env("GIT_CONFIG_VALUE_0", "Márin Tide")
            .env("GIT_CONFIG_KEY_1", "user.email")
            .env("GIT_CONFIG_VALUE_1", "boatman@pier.example")
            .status()
            .unwrap();
        assert!(done.success());
        return;
    }

    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("picture-{}", std::process::id())).join("Wren72");
    let harbour = Harbour::make(&root.join("Márin Tide"), praetorium::when::now(), &ALL);
    let tools = desk(harbour.now, &harbour.project);
    let home = |name: &str| format!("'{}'", harbour.user.join(name).display());
    let settings = format!(
        "claude = [{}, {}]\ncodex = [{}]\n{}\
         [private]\n'pier.berth.example' = 'machine'\n'localhost.berth.example' = 'localhost'\n",
        home(".claude"),
        home(".claude-night"),
        home(".codex"),
        ["pensum", "tabula", "forma"].map(|tool| format!("[{tool}]\nurl = '{}/{tool}'\n", tools.url)).concat()
    );
    std::fs::write(root.join("settings.toml"), settings).unwrap();
    let served = Served::new(&root, 0);
    let office = &served.office;
    scan::pass(&office.index, &office.homes.read().unwrap(), &root.join("copies"), &office.progress, Which::All).unwrap();
    let mut watch = praetorium::live::Watch::new(Some(&[])).unwrap();
    *office.living.write().unwrap() = watch.living(&office.index, &office.homes.read().unwrap()).unwrap();
    office.mirror.sync_tasks(&office.tools, &office.index, true, &|| {});
    office.mirror.sync_memories(&office.tools, &office.index, &|| {});
    office.mirror.tasks.write().unwrap().items[0].item.title = PERSONAL.into();
    office.mirror.memories.write().unwrap().all[0].text = PERSONAL.into();
    // Use a plain working folder. If even the temporary directory is inside a checkout,
    // give the fixture its own root so that the enclosing checkout never enters the answer.
    let temp = std::env::temp_dir();
    let notes = temp.join(format!("notes-Wren72-{}", std::process::id()));
    std::fs::create_dir(&notes).unwrap();
    let nested = scan::root_of(&temp).is_some();
    if nested {
        std::fs::create_dir(notes.join(".git")).unwrap();
    }
    let reason = "Limits unavailable for Skipper39 at Mate+Fares@jetty.example";
    office
        .index
        .write(|c| {
            c.execute("UPDATE agent SET cwd=?1 WHERE id=?2", [notes.to_str().unwrap(), MAIN])?;
            c.execute("UPDATE agent SET prompt=?1,name=?1 WHERE id=?2", [PERSONAL, MAIN])?;
            c.execute("UPDATE call SET args=?1,answer=?2 WHERE n=1", [&json!({"command": PERSONAL}).to_string(), PERSONAL])?;
            // All three checks are recent, so the server restores their answers without starting any app.
            index::put_asked(c, App::Claude, "claude-night", harbour.now, Some("Skipper39"), Some(reason))?;
            index::put_asked(c, App::Claude, "claude", harbour.now, Some("Mate+Fares@jetty.example"), None)?;
            index::put_asked(c, App::Codex, "codex", harbour.now, None, None)
        })
        .unwrap();
    let http = ureq::Agent::config_builder()
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let url = |path: &str| format!("http://{HERE}:{}{path}", served.port);
    let get = |path: &str, private: bool| {
        let mut response = http.get(url(&address(path, private))).call().unwrap();
        let status = response.status().as_u16();
        let body = response.body_mut().read_to_string().unwrap();
        if private {
            assert_eq!(hits(&body), 0, "{path}");
        }
        (status, body)
    };
    let json = |path: &str, private: bool| {
        let (status, body) = get(path, private);
        assert_eq!(status, 200, "{path}");
        serde_json::from_str::<Value>(&body).unwrap()
    };
    let call = json("/api/call/1", false);
    let line = format!("/api/call_at?agent={}&line={}", call["agent"].as_str().unwrap(), call["line"]);
    let agent = format!("/api/agent?id={MAIN}");
    // A click in Code searches the file below the returned base, with forward slashes even on Windows.
    let search = |path: &str, private: bool| {
        let mut response = http.get(url(&address("/api/code?pattern=price", private))).query("path", path).call().unwrap();
        let body = response.body_mut().read_to_string().unwrap();
        if private {
            assert_eq!(hits(&body), 0);
        }
        serde_json::from_str::<Value>(&body).unwrap()
    };
    let found = search("src", true);
    let base = found["base"].as_str().unwrap();
    assert!(base.contains("/username/User/harbour"));
    let path = found["files"][0]["path"].as_str().unwrap();
    let file = format!("{base}/{path}");
    let opened = search(&file, true);
    assert_eq!(opened["files"][0]["parts"][0]["name"], "price");
    let project = harbour.project.to_string_lossy().replace('\\', "/");
    assert_eq!(tools.searched.lock().unwrap().last().unwrap(), &format!("{project}/{path}"));
    search(&file, false);
    assert_eq!(tools.searched.lock().unwrap().last().unwrap(), &file);
    let routes = [
        "/",
        "/index.html",
        "/licences.txt",
        "/api/hello",
        "/api/network",
        "/api/state",
        "/api/tasks",
        "/api/task/p-5tb8e",
        "/api/memories",
        "/api/memories/find?q=tickets",
        "/api/memory/t-x2k9d",
        "/api/code?path=src&pattern=price",
        "/api/roots",
        "/api/agents",
        &agent,
        "/api/calls",
        "/api/call/1",
        &line,
        "/api/claims",
        "/api/strip?hours=24",
        "/api/flow?since=0",
        "/api/counts",
        "/api/load",
        "/api/used?days=0",
        "/api/allowances",
        "/api/search/tasks?q=editor",
        "/api/search/memories?q=tickets",
        "/api/search/agents?q=editor",
        "/api/search/calls?q=editor",
        "/api/spoken/agent?q=0a1b2c3d",
        "/api/spoken/commit?q=3c4d5e6",
        "/api/spoken/names",
        "/api/plugins",
        "/api/spoken/file?q=tickets.rs",
        "/api/spoken/functions?q=price",
    ];
    let mut seen = 0;
    for path in routes {
        let (status, plain) = get(path, false);
        assert_eq!(status, 200, "{path}");
        seen += usize::from(hits(&plain) > 0);
        let (status, hidden) = get(path, true);
        assert_eq!(status, 200, "{path}");
        if !path.starts_with("/api/") {
            assert!(plain == hidden);
        }
    }
    let roots = json("/api/roots", false);
    let at = roots.as_array().unwrap().iter().position(|root| *root == json!(notes)).expect("working folder");
    let hidden = json("/api/roots", true);
    assert!(hidden[at].as_str().unwrap().contains("notes-"));
    search(hidden[at].as_str().unwrap(), true);
    assert_eq!(tools.searched.lock().unwrap().last().unwrap().replace('\\', "/"), notes.to_string_lossy().replace('\\', "/"));
    if nested {
        std::fs::remove_dir(notes.join(".git")).unwrap();
    }
    std::fs::remove_dir(&notes).unwrap();
    // A damaged record and unavailable tools can appear together.
    office.wrong.write().unwrap().push("Unreadable /home/Wren72/.claude-night/broken.db".into());
    office.mirror.tasks.write().unwrap().away = Some("Cannot reach pensum on DOCK-PC".into());
    office.mirror.memories.write().unwrap().away = Some("Cannot reach tabula at 192.168.57.25".into());
    for (path, field, message) in [
        ("/api/allowances", "/1/why", "Limits unavailable"),
        ("/api/state", "/wrong/0", "Unreadable"),
        ("/api/tasks", "/away", "Cannot reach pensum"),
        ("/api/memories", "/away", "Cannot reach tabula"),
    ] {
        for private in [false, true] {
            let answer = json(path, private);
            let text = answer.pointer(field).unwrap().as_str().unwrap();
            assert!(text.starts_with(message), "{path}");
            assert_eq!(hits(text) == 0, private, "{path}");
        }
    }
    assert_eq!(hits(&get(&agent, false).1), NEEDLES.len());
    let hidden = json(&agent, true);
    let prompt = hidden["agent"]["prompt"].as_str().unwrap();
    assert!(prompt.starts_with(r"username emailed the editor from /home/username and C:\Users\username\.account."));
    assert!(prompt.contains("At MACHINE, User uses username@localhost,\nusername@localhost and username, "));
    assert!(prompt.ends_with("Visit machine and localhost."));
    assert_eq!(json("/api/search/agents?q=username@localhost", true), json!([]));
    let found = json("/api/search/agents?q=Mate%2BFares@jetty.example", false);
    assert!(found.as_array().is_some_and(|all| all.iter().any(|one| one["id"] == MAIN)), "search by mail");
    assert!(prompt.contains("Version 10.2.3"), "three numbers are not a network address");
    assert!(prompt.contains("p-5tb8e"), "a task id is not a name");
    assert!(!prompt.contains(".codex/") && !prompt.contains(".claude\\"), "account directories");
    assert!(prompt.contains(" emailed the editor") && !prompt.starts_with("Ed "));
    assert_eq!(hidden["agent"]["id"], MAIN);
    assert_eq!(hidden["agent"]["prompt"], json("/api/call/1", true)["answer"]);
    assert!(get(&agent, false).1 == get(&format!("{agent}&private=0"), false).1);
    for path in ["/api/search/Wren72?q=1", "/api/spoken/DOCK-PC", "/api/call/Skipper39"] {
        let (status, plain) = get(path, false);
        assert!(status >= 400 && hits(&plain) > 0);
        assert_eq!(get(path, true).0, status);
    }
    // Private names are for display only. In ordinary mode each folder still filters its own agents and usage.
    let homes = json("/api/agents", true)["homes"].clone();
    let original = json("/api/agents", false);
    assert_eq!(homes.as_array().unwrap().len(), 3);
    assert_eq!(homes[0]["called"], "username@localhost");
    assert_eq!(homes[1]["called"], "username");
    assert_eq!(json("/api/agents?account=account", true)["total"], 0);
    assert_eq!(json("/api/used?account=claude/account", true)["whole"]["answers"], 0);
    let usage = json("/api/used", false);
    let hidden_usage = json("/api/used", true);
    let limits = json("/api/allowances", true);
    let mut filters = Vec::new();
    for (index, home) in homes.as_array().unwrap().iter().enumerate() {
        assert_eq!(home["account"], "account");
        assert_eq!(home["homes"], json!(["account"]));
        let real = original["homes"][index]["account"].as_str().unwrap();
        assert_ne!(real, "account");
        let count = json(&format!("/api/agents?account={real}"), false)["total"].clone();
        assert_eq!(count, home["agents"]);
        let app = home["app"].as_str().unwrap();
        let key = format!("{app}/{real}");
        let row = usage["account"]["all"].as_array().unwrap().iter().find(|one| one["name"] == key).unwrap();
        assert_eq!(json(&format!("/api/used?account={key}"), false)["whole"], row["sum"]);

        // Limits looks up each folder's tokens even when two rows have the same visible name.
        let limit = &limits[index];
        let shown = format!("{app}/{}", limit["homes"][0].as_str().unwrap());
        let filter = limit["keys"][0].as_str().unwrap_or(&shown);
        let rows = hidden_usage["account"]["all"].as_array().unwrap();
        let found = rows.iter().find(|one| one["key"].as_str().or(one["name"].as_str()) == Some(filter)).unwrap();
        assert_eq!(found["sum"], row["sum"], "tokens for {real}");
        filters.push((filter.to_string(), &row["sum"]));
    }
    for (filter, sum) in filters {
        assert_eq!(&json(&format!("/api/used?account={filter}"), true)["whole"], sum);
    }
    for private in [false, true] {
        let mut response = http.get(url(&address("/api/news", private))).call().unwrap();
        let mut stream = BufReader::new(response.body_mut().as_reader());
        office.tell("Wren72");
        office.tell("tasks");
        let mut data = String::new();
        while !data.ends_with("data: tasks\n\n") {
            assert!(stream.read_line(&mut data).unwrap() > 0);
        }
        assert_eq!(hits(&data), usize::from(!private));
        for path in ["/api/stop", "/api/network", "/api/network/forget"] {
            let mut answer = http
                .post(url(&address(path, private)))
                .header("praetorium-secret", "known")
                .header("content-type", "application/json")
                .send(r#"{"listen":"loopback"}"#)
                .unwrap();
            assert_eq!(answer.status(), 200);
            assert_eq!(hits(&answer.body_mut().read_to_string().unwrap()), 0);
        }
    }
    // The code on the menu must have been drawn anew, and the printed example must not admit a device.
    let told = served.set(Listen::All);
    let menu = json("/api/network", true);
    if let Some(real) = told["links"][0]["url"].as_str() {
        let key = real.split_once("?key=").unwrap().1;
        assert!(!menu.to_string().contains(key));
        assert!(menu["links"][0]["qr"].is_object() && menu["links"][0]["qr"] != told["links"][0]["qr"]);
        // Square by square it is the code of the address that is shown beside it, in which nothing real stands.
        let shown = menu["links"][0]["url"].as_str().unwrap();
        let address = told["links"][0]["address"].as_str().unwrap();
        assert!(shown.ends_with("/?key=samplelink") && !shown.contains(address));
        let code = qrcode::QrCode::new(shown).unwrap();
        let colours = code.to_colors();
        let squares = colours.iter().enumerate().filter(|(_, square)| **square == qrcode::Color::Dark);
        let path: String = squares.map(|(at, _)| format!("M{} {}h1v1h-1z", at % code.width(), at / code.width())).collect();
        assert_eq!(menu["links"][0]["qr"], serde_json::json!({"side": code.width(), "path": path}));
        assert!(!served.network.opens(menu["links"][0]["url"].as_str().unwrap().split_once("?key=").unwrap().1));
        let host = format!("{OUTSIDE}:{}", served.port);
        let (status, answer) = ask_at(OUTSIDE, served.port, &format!("GET /?key={key}&private=1"), &[("Host", &host)]);
        assert_eq!(status, 403);
        assert!(!answer.contains(key));
    }
    println!("GET pairs={} with plain matches={seen} private matches=0, errors=3, POST pairs=3, streams=2", routes.len());
}
