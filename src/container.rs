//! The Praetorium that runs in a container on this computer. Its boards open in windows of the program that is installed
//! here, which needs no server of its own for that.

use crate::{boards, run, settings, window};
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

/// Holds the port it was last found at. A board may be opened before the container is there, as after a restart of the
/// computer, and then nobody else could tell that there is one.
const FILE: &str = "container-port";

#[derive(Deserialize)]
struct Hello {
    url: String,
    container: bool,
}

fn get(port: u16, what: &str) -> Option<String> {
    let mut answer = run::http().get(format!("http://127.0.0.1:{port}/api/{what}")).call().ok()?;
    answer.body_mut().read_to_string().ok()
}

/// Whoever answers there, when it is a Praetorium that says where it is.
fn hello(port: u16) -> Option<Hello> {
    serde_json::from_str(&get(port, "hello")?).ok()
}

/// Its port, when boards are to be had from it. Without a word about it that is the one at the port where the program itself
/// would listen. Whoever names another data folder means just that one.
pub fn port(user: &Path, data: &Path) -> Result<Option<u16>, String> {
    if let Some(known) = std::fs::read_to_string(data.join(FILE)).ok().and_then(|text| text.trim().parse().ok()) {
        return Ok(Some(known));
    }
    if data != settings::usual(user) {
        return Ok(None);
    }
    let own = settings::Settings::read(data)?.own_port()?.unwrap_or(settings::PORT);
    Ok(hello(own).is_some_and(|found| found.container).then_some(own))
}

/// A server was started here by hand, so from now on the boards are its own.
pub fn forget(data: &Path) {
    let _ = std::fs::remove_file(data.join(FILE));
}

/// Opens a board of the Praetorium at that port, and waits for it if it is still to come. `data` only keeps what the window
/// remembers.
pub fn open(data: &Path, port: u16, name: &str) -> Result<(), String> {
    let mut found = hello(port);
    if found.is_none() {
        println!("Praetorium at http://127.0.0.1:{port} does not answer. This goes on when it does.");
        println!("To run it without a container again, start it with `praetorium`.");
    }
    let Hello { url, container } = loop {
        match found {
            Some(found) => break found,
            None => std::thread::sleep(Duration::from_secs(1)),
        }
        found = hello(port);
    };
    if container {
        let file = data.join(FILE);
        std::fs::write(&file, port.to_string()).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    #[derive(Deserialize)]
    struct Told {
        boards: Vec<boards::Name>,
    }
    let told = get(port, "boards").ok_or_else(|| format!("Praetorium at {url} does not say which boards it has."))?;
    let told: Told =
        serde_json::from_str(&told).map_err(|e| format!("Praetorium at {url} says its boards in another way. {e}"))?;
    let id =
        boards::find(told.boards, name).ok_or_else(|| format!("No board named {name} at {url}. Open Boards to make one."))?;
    window::open(data, &url, &id);
    Ok(())
}
