//! The invented harbour, to look at praetorium without any data of one's own:
//!
//!     cargo run --example harbour -- <an empty folder>
//!
//! It makes the homes there, answers as the three tools until it is ended, and says how to start praetorium on it.

#[path = "../tests/harbour/mod.rs"]
mod harbour;

use harbour::{Harbour, desk};

fn copy(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let (from, to) = (entry.as_ref().unwrap().path(), to.join(entry?.file_name()));
        if from.is_dir() { copy(&from, &to)? } else { std::fs::copy(from, to).map(drop)? }
    }
    Ok(())
}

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
    let harbour = Harbour::example(&folder, praetorium::when::now());
    let tools = desk(harbour.now, &harbour.project);
    let port = std::env::args().nth(2).map(|port| port.parse::<u16>().unwrap());
    let home = |name: &str| format!("'{}'", harbour.user.join(name).display());
    let mut settings = format!(
        "find = false\nport = {}\nclaude = [{}, {}]\ncodex = [{}]\nantigravity = [{}]\n{}",
        port.unwrap_or(8791),
        home(".claude"),
        home(".claude-night"),
        home(".codex"),
        home(".gemini/antigravity-cli"),
        ["pensum", "tabula", "forma"].map(|tool| format!("[{tool}]\nurl = '{}/{tool}'\n", tools.url)).concat()
    );
    let data = folder.join("data");
    // A test gives the plugins it needs, and what is set for them.
    if let Some(given) = std::env::var_os("HARBOUR_PLUGINS").map(std::path::PathBuf::from) {
        copy(&given.join("plugins"), &data.join("plugins")).expect("the plugins can be copied");
        settings += &std::fs::read_to_string(given.join("settings.toml")).unwrap_or_default();
    }
    std::fs::create_dir_all(&data)
        .and_then(|()| std::fs::write(data.join("settings.toml"), settings))
        .expect("the settings can be written");
    // Browser tests supply a port and run the server in this same, isolated harbour.
    if port.is_some() {
        return harbour::serve(&folder);
    }
    println!("The harbour is open. Start praetorium in another window with PRAETORIUM_DATA={}", data.display());
    println!("Ctrl+C shuts it.");
    loop {
        std::thread::park();
    }
}
