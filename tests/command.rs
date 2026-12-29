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
    one_server_while_it_starts(&folder.join("starting"));
    one_server_of_many(&folder.join("many"));
    std::fs::remove_dir_all(folder).unwrap();
    println!("The copied command opens its board, and there is one server however many start.");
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
    // Where Windows has no WebView2 the board opens in the browser, and nothing shows on the screen of whoever tests.
    program.env("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", folder.join("none"));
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

fn free_port() -> u16 {
    std::net::TcpListener::bind((HERE, 0)).unwrap().local_addr().unwrap().port()
}

/// The program and the stand-in for the browser, with a data folder that has one board.
fn place(folder: &Path, data: &str) -> (PathBuf, PathBuf, Boards) {
    let praetorium = folder.join(format!("praetorium{}", std::env::consts::EXE_SUFFIX));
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
    let boards = change(&data, serde_json::json!({ "board": { "id": ID, "name": "North quay" } }));
    (praetorium, data, boards)
}

fn change(data: &Path, change: serde_json::Value) -> Boards {
    Boards::change(data, serde_json::from_value(change).unwrap()).unwrap()
}

fn a_board_opens(folder: &Path, data: &str, container: Option<&str>) {
    let (praetorium, data, boards) = place(folder, data);
    let start = || {
        let port = free_port();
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
    opens(&text, folder, port);
    change(&data, serde_json::json!({ "was": boards.boards[0], "board": { "id": ID, "name": "South quay" } }));
    opens(&text, folder, port);
    drop(server);
    let (_server, port) = start();
    // In a container the address is all there is, and it has the port in it.
    let text = if container.is_some() { copied(port) } else { text };
    opens(&text, folder, port);

    let said = program(&praetorium, folder).arg("--data").arg(&data).args(["board", "East quay"]).output().unwrap();
    let why = String::from_utf8(said.stderr).unwrap();
    assert!(!said.status.success() && why.contains(&format!("No board named East quay in {}.", data.display())), "{why}");
}

fn opens(text: &str, folder: &Path, port: u16) {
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
        let said = String::from_utf8_lossy(&done.stdout);
        assert_eq!(said.contains("WebView2 Runtime isn't on this Windows"), cfg!(windows), "{said}");
        let opened = wait("the board opens", || std::fs::read_to_string(&file).ok());
        std::fs::remove_file(&file).unwrap();
        assert_eq!(opened, format!("--app=http://{HERE}:{port}/?app=1#/board/{ID}"), "{shell}: {text}");
    }
}

/// Holds a server at the point where it has its port and has not yet told of itself: it reads its certificate there, and
/// this file gives nothing until it is let go.
struct Held(std::sync::mpsc::Receiver<Box<dyn std::any::Any + Send>>);
impl Held {
    #[cfg(windows)]
    fn new(name: &Path) -> Self {
        let (told, seen) = std::sync::mpsc::channel();
        let name = name.to_owned();
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let pipe = runtime.block_on(async {
            tokio::net::windows::named_pipe::ServerOptions::new().access_inbound(false).create(name).unwrap()
        });
        std::thread::spawn(move || {
            runtime.block_on(pipe.connect()).unwrap();
            let _ = told.send(Box::new((pipe, runtime)) as _);
        });
        Self(seen)
    }
    #[cfg(unix)]
    fn new(name: &Path) -> Self {
        let _ = std::fs::remove_file(name);
        assert!(Command::new("mkfifo").arg(name).status().unwrap().success());
        let (told, seen) = std::sync::mpsc::channel();
        let name = name.to_owned();
        std::thread::spawn(move || {
            // It opens when the other end is opened to be read.
            let _ = told.send(Box::new(std::fs::OpenOptions::new().write(true).open(name).unwrap()) as _);
        });
        Self(seen)
    }
    /// What is given back lets the server go on when it is dropped.
    fn reached(self) -> Box<dyn std::any::Any + Send> {
        self.0.recv_timeout(Duration::from_secs(30)).expect("the server comes to its certificate")
    }
}

fn told_port(data: &Path) -> Option<u64> {
    let told: serde_json::Value = serde_json::from_slice(&std::fs::read(data.join("running.json")).ok()?).ok()?;
    told["port"].as_u64()
}

fn one_server_while_it_starts(folder: &Path) {
    let (praetorium, data, _) = place(folder, "data");
    let certificate =
        if cfg!(windows) { format!(r"\\.\pipe\praetorium-{}", std::process::id()).into() } else { folder.join("certificate") };
    std::fs::write(
        data.join("settings.toml"),
        format!("find = false\ndomain = 'harbour.example'\ncertificate = '{}'\n", certificate.display()),
    )
    .unwrap();
    let opened = folder.join("opened.txt");
    let run = |words: &[&str]| {
        let port = free_port();
        let mut run = program(&praetorium, folder);
        run.env("PRAETORIUM_DATA", &data).env("PRAETORIUM_PORT", port.to_string()).env(SAYS, &opened);
        #[cfg(not(windows))]
        run.env("PATH", format!("{}:/usr/bin:/bin", folder.join("bin").display()));
        (Server(run.args(words).stdin(Stdio::null()).stdout(Stdio::null()).spawn().unwrap()), port)
    };
    // It neither ends nor starts anything of its own while the other one is starting.
    let waits = |command: &mut Server| {
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(told_port(&data), None, "a second server has started");
        assert!(command.0.try_wait().unwrap().is_none() && !opened.exists());
    };

    let held = Held::new(&certificate);
    let (server, port) = run(&[]);
    let hold = held.reached();
    let (mut command, _) = run(&["board", ID]);
    waits(&mut command);
    drop(hold);
    let ended = wait("the command returns", || command.0.try_wait().unwrap());
    assert!(ended.success());
    let address = |port| format!("--app=http://{HERE}:{port}/?app=1#/board/{ID}");
    assert_eq!(wait("the board opens", || std::fs::read_to_string(&opened).ok()), address(port));
    assert_eq!(told_port(&data), Some(port.into()));
    std::fs::remove_file(&opened).unwrap();
    drop(server);
    std::fs::remove_file(data.join("running.json")).unwrap();

    // One that is killed while it starts leaves its place to the next.
    let held = Held::new(&certificate);
    let (server, _) = run(&[]);
    let hold = held.reached();
    let (mut command, port) = run(&["board", ID]);
    waits(&mut command);
    // The next one finds no certificate, and is not held.
    #[cfg(unix)]
    std::fs::remove_file(&certificate).unwrap();
    drop(server);
    drop(hold);
    assert_eq!(wait("the board opens", || std::fs::read_to_string(&opened).ok()), address(port));
    assert_eq!(told_port(&data), Some(port.into()));
}

fn one_server_of_many(folder: &Path) {
    let (praetorium, data, _) = place(folder, "data");
    let mut all: Vec<_> = (0..8)
        .map(|_| {
            let mut run = program(&praetorium, folder);
            run.env("PRAETORIUM_DATA", &data).env("PRAETORIUM_PORT", free_port().to_string());
            Server(run.stdin(Stdio::null()).stdout(Stdio::null()).spawn().unwrap())
        })
        .collect();
    wait("all but one return", || {
        let ended: Vec<_> = all.iter_mut().filter_map(|one| one.0.try_wait().unwrap()).collect();
        assert!(ended.iter().all(|status| status.success()));
        (ended.len() == all.len() - 1).then_some(())
    });
    std::net::TcpStream::connect((HERE, told_port(&data).unwrap() as u16)).unwrap();
}
