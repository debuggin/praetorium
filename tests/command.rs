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
    #[cfg(windows)]
    if !unseen::is_here() {
        return unseen::go_there();
    }
    #[cfg(windows)]
    let job = unseen::job();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("command-{}", std::process::id()));
    if cfg!(target_os = "macos") {
        println!(
            "Skipped a_board_opens, boards_of_a_container and one_server_while_it_starts on macOS. \
                  The board opens a browser by its full path in /Applications, so the test browser on PATH cannot answer."
        );
    } else {
        for (program, data) in [("plain", "data"), ("it's a place", "my data")] {
            a_board_opens(&folder.join(program), data, None);
        }
        if cfg!(target_os = "linux") {
            a_board_opens(&folder.join("container"), "data", Some("linux"));
        }
        boards_of_a_container(&folder.join("beside"));
        #[cfg(windows)]
        a_window_of_its_own_for_a_container(&folder.join("window"));
        one_server_while_it_starts(&folder.join("starting"));
        println!("The copied command opens its board.");
    }
    one_server_of_many(&folder.join("many"));
    #[cfg(windows)]
    unseen::finish(job, &folder);
    #[cfg(not(windows))]
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(!folder.try_exists().unwrap(), "{} remains", folder.display());
    println!("There is one server however many start.");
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
    // Out of these two PowerShell makes its ~.
    #[cfg(windows)]
    program.env("HOMEDRIVE", &folder.to_str().unwrap()[..2]).env("HOMEPATH", &folder.to_str().unwrap()[2..]);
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
        told["command"].as_str().unwrap().replace("{id}", ID)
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

/// The program that is installed on the machine, and a server that says it is in a container on the same one.
struct Beside {
    folder: PathBuf,
    installed: PathBuf,
    /// The container's data, and that of the program outside.
    data: PathBuf,
    own: PathBuf,
}

impl Beside {
    fn new(folder: &Path) -> Self {
        let (program, data, _) = place(folder, "container");
        let installed = folder.join(".praetorium").join(program.file_name().unwrap());
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::rename(program, &installed).unwrap();
        let own = folder.join(if cfg!(target_os = "macos") { "Library/Application Support/praetorium" } else { "praetorium" });
        Self { folder: folder.into(), installed, data, own }
    }

    fn container(&self, port: u16) -> Server {
        let mut server = program(&self.installed, &self.folder);
        server.env("PRAETORIUM_DATA", &self.data).env("PRAETORIUM_PORT", port.to_string());
        server.env("PRAETORIUM_CONTAINER", if cfg!(windows) { "windows" } else { "linux" });
        let server = Server(server.stdout(Stdio::null()).spawn().unwrap());
        wait("the container answers", || std::net::TcpStream::connect((HERE, port)).ok());
        server
    }

    /// The program outside, whose own port is this one.
    fn outside(&self, port: u16, words: &[&str]) -> Command {
        let mut run = program(&self.installed, &self.folder);
        run.env("PRAETORIUM_PORT", port.to_string()).env(SAYS, self.folder.join("opened.txt"));
        #[cfg(not(windows))]
        run.env("PATH", format!("{}:/usr/bin:/bin", self.folder.join("bin").display()));
        run.args(words).stdin(Stdio::null());
        run
    }

    fn opened(&self) -> String {
        let file = self.folder.join("opened.txt");
        let opened = wait("the board opens", || std::fs::read_to_string(&file).ok());
        std::fs::remove_file(file).unwrap();
        opened
    }
}

fn address(port: u16) -> String {
    format!("--app=http://{HERE}:{port}/?app=1#/board/{ID}")
}

/// The server is in a container, and the program outside only opens its boards.
fn boards_of_a_container(folder: &Path) {
    let all = Beside::new(folder);
    let port = free_port();
    let starts = |words: &[&str]| Server(all.outside(port, words).stdout(Stdio::null()).spawn().unwrap());
    let ends = |mut one: Server| {
        let ended = wait("the command returns", || one.0.try_wait().unwrap());
        assert!(ended.success() && told_port(&all.own).is_none(), "it has started a server of its own");
    };
    let container = all.container(port);
    ends(starts(&["board", "north QUAY"]));
    assert_eq!(all.opened(), address(port));
    let said = all.outside(port, &["board", "East quay"]).output().unwrap();
    let why = String::from_utf8(said.stderr).unwrap();
    assert!(!said.status.success() && why.contains(&format!("No board named East quay at http://{HERE}:{port}.")), "{why}");

    // As after a restart of the computer, when the container comes later.
    drop(container);
    for name in [ID, "North quay"] {
        let mut early = starts(&["board", name]);
        std::thread::sleep(Duration::from_secs(3));
        assert!(early.0.try_wait().unwrap().is_none() && told_port(&all.own).is_none() && !folder.join("opened.txt").exists());
        let _container = all.container(port);
        ends(early);
        assert_eq!(all.opened(), address(port));
    }

    // At a port that nobody could guess, by what its page copies.
    let other = free_port();
    let container = all.container(other);
    let (_, answer) = ask(other, "GET /api/boards", &[("Host", &format!("{HERE}:{other}"))]);
    let answer: serde_json::Value = serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap();
    opens(&answer["command"].as_str().unwrap().replace("{id}", ID), folder, other);
    #[cfg(windows)]
    {
        ends(starts(&["board", ID]));
        assert_eq!(all.opened(), address(other), "it has forgotten where the container is");
    }

    // The way back: whoever starts the program itself has its boards from then on.
    let back = free_port();
    std::fs::write(all.own.join("settings.toml"), "find = false\n").unwrap();
    change(&all.own, serde_json::json!({ "board": { "id": ID, "name": "North quay" } }));
    let server = Server(all.outside(back, &[]).stdout(Stdio::null()).spawn().unwrap());
    wait("the program's own server starts", || told_port(&all.own));
    assert!(starts(&["board", "North quay"]).0.wait().unwrap().success());
    assert_eq!(all.opened(), address(back));
    drop((server, container));
}

/// The board's own window on the pages of the container. What it remembers stays outside.
#[cfg(windows)]
fn a_window_of_its_own_for_a_container(folder: &Path) {
    use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    let all = Beside::new(folder);
    let port = free_port();
    let container = all.container(port);
    let class = windows::core::HSTRING::from(format!("Praetorium.Board.{ID}"));
    let find = || unsafe { FindWindowW(&class, None) }.ok();
    let open = || {
        let mut run = all.outside(port, &["board", "North quay"]);
        let done = run.env_remove("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER").output().unwrap();
        assert!(done.status.success() && done.stdout.is_empty(), "{done:?}");
        find().expect("the board has a window")
    };
    let stands = |window| {
        let mut at = RECT::default();
        unsafe { GetWindowRect(window, &mut at).unwrap() };
        (at.left, at.top, at.right, at.bottom)
    };
    let close = |window| {
        unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap() };
        wait("the window closes", || find().is_none().then_some(()));
    };
    // As Windows tells it when somebody drags the window there. Any other move is undone.
    let drag = |window, height| unsafe {
        SendMessageW(window, WM_ENTERSIZEMOVE, None, None);
        MoveWindow(window, 60, 50, 700, height, true).unwrap();
        SendMessageW(window, WM_EXITSIZEMOVE, None, None);
    };
    let size = |place: PathBuf| {
        let place: serde_json::Value = serde_json::from_slice(&std::fs::read(place).ok()?).ok()?;
        Some((place["width"].as_i64()?, place["height"].as_i64()?))
    };
    let window = open();
    // The page itself tells its server when its size changes: so it is the container's page that stands in the window.
    let mut tall = 400;
    wait("the container's page is there", || {
        tall = 801 - tall;
        drag(window, tall);
        std::thread::sleep(Duration::from_secs(1));
        (size(all.data.join(format!("screen-{ID}.json"))) == Some((700, tall.into()))).then_some(())
    });
    drag(window, 400);
    assert_eq!(size(all.own.join(format!("window-{ID}.json"))), Some((700, 400)));
    assert!(!all.data.join(format!("window-{ID}.json")).exists() && told_port(&all.own).is_none());
    assert_eq!(open(), window, "there are two windows of one board");
    close(window);
    let window = open();
    assert_eq!(stands(window), (60, 50, 760, 450));
    close(window);
    drop(container);
}

/// A desktop of its own, which nobody sees. All that the test starts opens there, and not on the screen of whoever tests.
#[cfg(windows)]
mod unseen {
    use std::path::Path;
    use windows::Win32::Foundation::{CloseHandle, GENERIC_ALL, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::JobObjects::*;
    use windows::Win32::System::StationsAndDesktops::{CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS};
    use windows::Win32::System::Threading::*;
    use windows::core::{HSTRING, PWSTR};

    const HERE: &str = "PRAETORIUM_TEST_UNSEEN";

    pub fn is_here() -> bool {
        std::env::var_os(HERE).is_some()
    }

    // Closing a board destroys its window before WebView's processes let go of their files.
    pub fn job() -> HANDLE {
        unsafe {
            let job = CreateJobObjectW(None, None).unwrap();
            AssignProcessToJobObject(job, GetCurrentProcess()).unwrap();
            job
        }
    }

    pub fn finish(job: HANDLE, folder: &Path) {
        unsafe {
            super::wait("only the test is left in its job", || {
                let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
                let size = size_of_val(&info) as u32;
                QueryInformationJobObject(Some(job), JobObjectBasicAccountingInformation, (&raw mut info).cast(), size, None)
                    .unwrap();
                (info.ActiveProcesses == 1).then_some(())
            });
            CloseHandle(job).unwrap();
        }
        remove(folder);
    }

    // Windows can put junctions in the browser's home (INetCache/Content.IE5) that allow deletion but deny listing.
    // remove_dir_all opens even these for listing. Only descend into real directories.
    fn remove(path: &Path) {
        use std::os::windows::fs::FileTypeExt;
        let kind = path.symlink_metadata().unwrap().file_type();
        if kind.is_dir() {
            for entry in std::fs::read_dir(path).unwrap() {
                remove(&entry.unwrap().path());
            }
        }
        let result = if kind.is_dir() || kind.is_symlink_dir() { std::fs::remove_dir(path) } else { std::fs::remove_file(path) };
        result.unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }

    pub fn go_there() {
        let name = HSTRING::from(format!("praetorium-command-{}", std::process::id()));
        let mut line: Vec<u16> = format!("\"{}\"\0", std::env::current_exe().unwrap().display()).encode_utf16().collect();
        let mut code = 1;
        unsafe {
            std::env::set_var(HERE, "1");
            let desktop = CreateDesktopW(&name, None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).unwrap();
            let start = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                lpDesktop: PWSTR(name.as_ptr().cast_mut()),
                ..Default::default()
            };
            let (mut child, line) = (PROCESS_INFORMATION::default(), Some(PWSTR(line.as_mut_ptr())));
            CreateProcessW(None, line, None, None, true, PROCESS_CREATION_FLAGS(0), None, None, &start, &mut child).unwrap();
            assert_eq!(WaitForSingleObject(child.hProcess, INFINITE), WAIT_OBJECT_0);
            GetExitCodeProcess(child.hProcess, &mut code).unwrap();
            CloseHandle(child.hThread).unwrap();
            CloseHandle(child.hProcess).unwrap();
            CloseDesktop(desktop).unwrap();
        }
        assert_eq!(code, 0, "see above");
    }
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
        assert_eq!(opened, address(port), "{shell}: {text}");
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
