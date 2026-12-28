//! Starting, finding the one that runs, and ending.

use crate::office::Office;
use crate::settings;
use crate::web::{self, Site};
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

/// What a running officina leaves for the next one to find.
#[derive(Serialize, Deserialize)]
struct Running {
    port: u16,
    secret: String,
}

fn places() -> Result<(PathBuf, PathBuf), String> {
    let user = settings::home()?;
    let data = settings::data(&user);
    Ok((user, data))
}

fn http() -> ureq::Agent {
    let config = ureq::Agent::config_builder().proxy(None).timeout_global(Some(Duration::from_secs(3)));
    config.build().into()
}

/// The one that runs, if one does. What a crashed one left behind answers to nobody.
fn running(data: &Path) -> Option<Running> {
    let running: Running = serde_json::from_slice(&std::fs::read(data.join("running.json")).ok()?).ok()?;
    let mut answer = http().get(format!("http://127.0.0.1:{}/api/hello", running.port)).call().ok()?;
    answer.body_mut().read_to_string().ok()?.contains("\"officina\"").then_some(running)
}

pub fn start(open: bool) -> Result<(), String> {
    let (user, data) = places()?;
    if let Some(running) = running(&data) {
        let url = format!("http://127.0.0.1:{}", running.port);
        println!("Officina runs already at {url}");
        if open {
            browse(&url);
        }
        return Ok(());
    }
    let office = Office::open(user, data.clone())?;
    let runtime =
        tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|e| e.to_string())?;
    runtime.block_on(serve(office, &data, open))?;
    // The threads that read files have nothing to finish: what they had not kept is read again.
    runtime.shutdown_background();
    Ok(())
}

async fn serve(office: Arc<Office>, data: &Path, open: bool) -> Result<(), String> {
    let on = |port| tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port)));
    let listener = match office.settings.port {
        Some(port) => on(port).await.map_err(|e| format!("port {port}, which settings.toml names: {e}"))?,
        // Another program may have the usual one.
        None => match on(settings::PORT).await {
            Ok(listener) => listener,
            Err(_) => on(0).await.map_err(|e| e.to_string())?,
        },
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let stop = Arc::new(Notify::new());
    let secret = secret().map_err(|e| format!("no random number from the system: {e}"))?;
    let file = data.join("running.json");
    keep(&file, &serde_json::to_vec(&Running { port, secret: secret.clone() }).unwrap_or_default())
        .map_err(|e| format!("{}: {e}", file.display()))?;
    office.start();
    let url = format!("http://127.0.0.1:{port}");
    println!("Officina is at {url}\nCtrl+C or `officina stop` ends it.");
    if open {
        browse(&url);
    }
    let site = web::site(Site { office, port, secret: secret.into(), stop: stop.clone() });
    let served = tokio::select! {
        served = async { axum::serve(listener, site).await } => served.map_err(|e| e.to_string()),
        _ = tokio::signal::ctrl_c() => Ok(()),
        // The answer to the one who asked for it goes out first.
        _ = async { stop.notified().await; tokio::time::sleep(Duration::from_millis(100)).await } => Ok(()),
    };
    let _ = std::fs::remove_file(file);
    served
}

pub fn stop() -> Result<(), String> {
    let (_, data) = places()?;
    let Some(running) = running(&data) else {
        println!("Officina does not run.");
        return Ok(());
    };
    let url = format!("http://127.0.0.1:{}/api/stop", running.port);
    http().post(url).header("officina-secret", &running.secret).send_empty().map_err(|e| format!("it does not stop: {e}"))?;
    for _ in 0..50 {
        if std::net::TcpStream::connect((Ipv4Addr::LOCALHOST, running.port)).is_err() {
            println!("Officina has ended.");
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("it was told to stop, but still answers".into())
}

/// Writes a file that only this user may read. On Windows the folder of the user's own data already sees to that.
fn keep(file: &Path, text: &[u8]) -> std::io::Result<()> {
    let _ = std::fs::remove_file(file);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    std::io::Write::write_all(&mut options.open(file)?, text)
}

fn secret() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn browse(url: &str) {
    let (program, words): (&str, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    let quiet = std::process::Stdio::null;
    let opened = std::process::Command::new(program).args(words).arg(url).stdin(quiet()).stdout(quiet()).stderr(quiet()).spawn();
    if opened.is_err() {
        println!("No browser could be opened; the address above works in any.");
    }
}
