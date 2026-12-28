//! The same server, data, requests and live stream, with and without the choice in the address.
mod harbour;
mod served;

use harbour::{ALL, Harbour, MAIN, desk};
use officina::homes::App;
use officina::index;
use officina::scan::{self, Which};
use officina::settings::Listen;
use serde_json::{Value, json};
use served::{HERE, OUTSIDE, Served, ask_at};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::time::Duration;

const PERSONAL: &str = r#"Ed emailed the editor from /home/WREN72 and C:\Users\wReN72\.CLAUDE-NIGHT.
{"command":"cd C:\\Users\\Wren72\\.claude-night"} At DOCK-PC, MáRIN Tide uses Mate+Fares@jetty.example,
boatman@pier.example and SKIPPER39, 192.168.57.25:8000, 10.15.5.32, 172.29.1.49, [fd01:af::1].
Version 10.2.3 on p-5tb8e. In /home/Wren72/.codex/ and C:\Users\Wren72\.claude\."#;
const NEEDLES: &[&str] = &[
    "wren72",
    "claude-night",
    "dock-pc",
    "márin tide",
    "mate+fares",
    "boatman",
    "skipper39",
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
    if std::env::var_os("OFFICINA_TEST_PICTURE").is_none() {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(
            &mut child,
            windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
        );
        let done = child
            .args(["--exact", "every_answer", "--nocapture"])
            .env("OFFICINA_TEST_PICTURE", "1")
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
    let harbour = Harbour::make(&root, officina::when::now(), &ALL);
    let tools = desk(harbour.now, &harbour.project);
    let home = |name: &str| format!("'{}'", harbour.user.join(name).display());
    let settings = format!(
        "find = false\nclaude = [{}, {}]\ncodex = [{}]\n{}",
        home(".claude"),
        home(".claude-night"),
        home(".codex"),
        ["pensum", "tabula", "forma"].map(|tool| format!("[{tool}]\nurl = '{}/{tool}'\n", tools.url)).concat()
    );
    std::fs::write(root.join("settings.toml"), settings).unwrap();
    let served = Served::new(&root, 0);
    let office = &served.office;
    scan::pass(&office.index, &office.homes.read().unwrap(), &root.join("copies"), &office.progress, Which::All).unwrap();
    office.mirror.sync_tasks(&office.tools, &office.index, true, &|| {});
    office.mirror.sync_memories(&office.tools, &office.index, &|| {});
    office.mirror.tasks.write().unwrap().items[0].item.title = PERSONAL.into();
    office.mirror.memories.write().unwrap().all[0].text = PERSONAL.into();
    office
        .index
        .write(|c| {
            c.execute("UPDATE agent SET prompt=?1,name=?1 WHERE id=?2", [PERSONAL, MAIN])?;
            c.execute("UPDATE call SET args=?1,answer=?2 WHERE n=1", [&json!({"command": PERSONAL}).to_string(), PERSONAL])?;
            index::put_name(c, App::Claude, "claude-night", "Skipper39")?;
            index::put_name(c, App::Claude, "claude", "Mate+Fares@jetty.example")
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
    let routes = [
        "/",
        "/icon.svg",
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
    assert_eq!(hits(&get(&agent, false).1), NEEDLES.len());
    let hidden = json(&agent, true);
    let prompt = hidden["agent"]["prompt"].as_str().unwrap();
    let example = prompt.split(" uses ").nth(1).unwrap().split(',').next().unwrap();
    let found = json(&format!("/api/search/agents?q={example}"), true);
    assert!(found.as_array().is_some_and(|all| all.iter().any(|one| one["id"] == MAIN)), "search by displayed mail");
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
    // An account choice, and the app/account choice from the usage chart, are sent back as displayed.
    let homes = json("/api/agents", true)["homes"].clone();
    let original = json("/api/agents", false);
    assert_ne!(homes[0]["account"], homes[1]["account"]);
    for (index, home) in homes.as_array().unwrap().iter().enumerate() {
        let account = home["account"].as_str().unwrap();
        let real = original["homes"][index]["account"].as_str().unwrap();
        assert_ne!(real, account);
        let count = json(&format!("/api/agents?account={account}"), true)["total"].clone();
        assert_eq!(count, home["agents"]);
        let app = home["app"].as_str().unwrap();
        let used = |folder: &str, private| json(&format!("/api/used?account={app}/{folder}"), private);
        assert_eq!(used(account, true)["whole"], used(real, false)["whole"]);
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
                .header("officina-secret", "known")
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
    if let Some(real) = told["links"][0].as_str() {
        let key = real.split_once("?key=").unwrap().1;
        assert!(!menu.to_string().contains(key));
        assert!(menu["qr"].is_object() && menu["qr"] != told["qr"]);
        assert!(!served.network.opens(menu["links"][0].as_str().unwrap().split_once("?key=").unwrap().1));
        let host = format!("{OUTSIDE}:{}", served.port);
        let (status, answer) = ask_at(OUTSIDE, served.port, &format!("GET /?key={key}&private=1"), &[("Host", &host)]);
        assert_eq!(status, 403);
        assert!(!answer.contains(key));
    }
    println!("GET pairs={} with plain matches={seen} private matches=0, errors=3, POST pairs=3, streams=2", routes.len());
}
