//! The command line that the page copies for a board, run as it is from shells that know nothing of the server. The browser
//! it starts is this program itself, which writes down what it was asked to open.

mod served;

use praetorium::boards::Boards;
use served::{HERE, ask};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const SAYS: &str = "PRAETORIUM_TEST_OPENED";
/// A number to a shell that looks at it, and still an id.
const ID: &str = "12e4567890123456";

fn main() {
    if let Some(file) = std::env::var_os(SAYS) {
        let new = Path::new(&file).with_extension("new");
        std::fs::write(&new, std::env::args().skip(1).collect::<Vec<_>>().join("\n")).unwrap();
        return std::fs::rename(new, file).unwrap();
    }
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("command-{}", std::process::id()));
    for (program, data) in [("plain", "data"), ("it's a place", "my data")] {
        a_board_opens(&folder.join(program), data, None);
    }
    if cfg!(target_os = "linux") {
        a_board_opens(&folder.join("container"), "data", Some("linux"));
    }
    std::fs::remove_dir_all(folder).unwrap();
    println!("The copied command opens its board.");
}

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// With nothing of praetorium's set, and with homes of its own in place of the user's.
fn program(name: impl AsRef<std::ffi::OsStr>, folder: &Path) -> Command {
    let mut program = Command::new(name);
    for name in ["PRAETORIUM_DATA", "PRAETORIUM_PORT", "PRAETORIUM_CONTAINER"] {
        program.env_remove(name);
    }
    // Windows gives every new program ProgramFiles anew, out of ProgramW6432.
    let places = ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"];
    for name in ["HOME", "USERPROFILE", "LOCALAPPDATA", "XDG_DATA_HOME"].into_iter().chain(places) {
        program.env(name, folder);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut program, windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    program
}

fn wait<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let since = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(since.elapsed() < Duration::from_secs(30), "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn a_board_opens(folder: &Path, data: &str, container: Option<&str>) {
    let end = std::env::consts::EXE_SUFFIX;
    let praetorium = folder.join(format!("praetorium{end}"));
    let data = folder.join(data);
    let browser = folder.join(if cfg!(windows) { "Google/Chrome/Application/chrome.exe" } else { "bin/google-chrome" });
    for place in [&data, browser.parent().unwrap()] {
        std::fs::create_dir_all(place).unwrap();
    }
    std::fs::copy(env!("CARGO_BIN_EXE_praetorium"), &praetorium).unwrap();
    std::fs::copy(std::env::current_exe().unwrap(), &browser).unwrap();
    #[cfg(windows)]
    {
        let seen =
            program("powershell", folder).args(["-NoProfile", "-Command", "cmd /d /c 'echo %ProgramFiles%'"]).output().unwrap();
        let seen = String::from_utf8(seen.stdout).unwrap();
        assert_eq!(seen.trim(), folder.to_str().unwrap(), "the user's own browser would open");
    }
    std::fs::write(data.join("settings.toml"), "find = false\n").unwrap();
    let change = |change| Boards::change(&data, serde_json::from_value(change).unwrap()).unwrap();
    let boards = change(serde_json::json!({ "board": { "id": ID, "name": "North quay" } }));

    let start = || {
        let port = std::net::TcpListener::bind((HERE, 0)).unwrap().local_addr().unwrap().port();
        let mut server = program(&praetorium, folder);
        server.env("PRAETORIUM_DATA", &data).env("PRAETORIUM_PORT", port.to_string());
        if let Some(system) = container {
            server.env("PRAETORIUM_CONTAINER", system);
        }
        let server = Server(server.stdout(Stdio::null()).spawn().unwrap());
        wait("the server answers", || std::net::TcpStream::connect((HERE, port)).ok());
        (server, port)
    };
    let copied = |port| {
        let (status, answer) = ask(port, "GET /api/boards", &[("Host", &format!("{HERE}:{port}"))]);
        assert_eq!(status, 200, "{answer}");
        let told: serde_json::Value = serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap();
        format!("{}{ID}", told["command"].as_str().unwrap())
    };

    let (server, port) = start();
    let text = copied(port);
    opens(&text, folder, port, container);
    change(serde_json::json!({ "was": boards.boards[0], "board": { "id": ID, "name": "South quay" } }));
    opens(&text, folder, port, container);
    drop(server);
    let (_server, port) = start();
    // In a container the address is all there is, and it has the port in it.
    let text = if container.is_some() { copied(port) } else { text };
    opens(&text, folder, port, container);

    let said = program(&praetorium, folder).arg("--data").arg(&data).args(["board", "East quay"]).output().unwrap();
    let why = String::from_utf8(said.stderr).unwrap();
    assert!(!said.status.success() && why.contains(&format!("No board named East quay in {}.", data.display())), "{why}");
}

fn opens(text: &str, folder: &Path, port: u16, container: Option<&str>) {
    for shell in if cfg!(windows) { &["cmd", "powershell"][..] } else { &["sh"] } {
        let file: PathBuf = folder.join("opened.txt");
        let mut run = program(shell, folder);
        run.env(SAYS, &file);
        #[cfg(windows)]
        match *shell {
            "cmd" => std::os::windows::process::CommandExt::raw_arg(&mut run, format!("/d /c {text}")),
            _ => run.args(["-NoProfile", "-Command", text]),
        };
        #[cfg(not(windows))]
        run.args(["-c", text]).env("PATH", format!("{}:/usr/bin:/bin", folder.join("bin").display()));
        let done = run.stdin(Stdio::null()).output().unwrap();
        assert!(done.status.success(), "{shell}: {text}\n{done:?}");
        let opened = wait("the board opens", || std::fs::read_to_string(&file).ok());
        std::fs::remove_file(&file).unwrap();
        let query = if container.is_some() { "" } else { "?app=1" };
        assert_eq!(opened, format!("--app=http://{HERE}:{port}/{query}#/board/{ID}"), "{shell}: {text}");
    }
}
