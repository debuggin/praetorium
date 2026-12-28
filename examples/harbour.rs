//! The invented harbour, to look at officina without any data of one's own:
//!
//!     cargo run --example harbour -- <an empty folder>
//!
//! It makes the homes there, answers as the three tools until it is ended, and says how to start officina on it.

#[path = "../tests/harbour/mod.rs"]
mod harbour;

use harbour::{ALL, HELPED, Harbour, MAIN, NIGHT, desk};

fn main() {
    let Some(folder) = std::env::args().nth(1).map(std::path::PathBuf::from) else {
        eprintln!("Name an empty folder: cargo run --example harbour -- <folder>");
        std::process::exit(2);
    };
    if std::fs::read_dir(&folder).is_ok_and(|mut entries| entries.next().is_some()) {
        eprintln!("{} is not empty.", folder.display());
        std::process::exit(2);
    }
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let folder = std::path::absolute(&folder).expect("the folder has a path");
    let harbour = Harbour::make(&folder, officina::when::now(), &ALL);
    harbour.runs(".claude", MAIN, "Spring at the ticket office", std::process::id(), "busy");
    harbour.runs(".claude", HELPED, "Timetable review", std::process::id(), "idle");
    harbour.runs(".claude-night", NIGHT, "Night watch", std::process::id(), "idle");
    harbour.fares(true);
    let _refunds = harbour.refunds();
    let tools = desk(harbour.now, &harbour.project);
    let port = std::env::args().nth(2).map(|port| port.parse::<u16>().unwrap());
    let home = |name: &str| format!("'{}'", harbour.user.join(name).display());
    let settings = format!(
        "find = false\nport = {}\nclaude = [{}, {}]\ncodex = [{}]\nantigravity = [{}]\n{}",
        port.unwrap_or(8791),
        home(".claude"),
        home(".claude-night"),
        home(".codex"),
        home(".gemini/antigravity-cli"),
        ["pensum", "tabula", "forma"].map(|tool| format!("[{tool}]\nurl = '{}/{tool}'\n", tools.url)).concat()
    );
    let data = folder.join("data");
    std::fs::create_dir_all(&data)
        .and_then(|()| std::fs::write(data.join("settings.toml"), settings))
        .expect("the settings can be written");
    // Browser tests supply a port and run the server in this same, isolated harbour.
    if port.is_some() {
        return harbour::serve(&folder);
    }
    println!("The harbour is open. Start officina in another window with OFFICINA_DATA={}", data.display());
    println!("Ctrl+C shuts it.");
    loop {
        std::thread::park();
    }
}
