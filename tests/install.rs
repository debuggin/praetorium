//! Installing over a program that runs, going back, and taking it out, all in a home of its own.

mod served;

use praetorium::boards::Boards;
use served::{HERE, ask};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

const ID: &str = "1234567890abcdef";

struct Trial {
    home: PathBuf,
    data: PathBuf,
}

/// Whatever becomes of a test, nothing goes on running from its home.
impl Drop for Trial {
    fn drop(&mut self) {
        let mut system = System::new().unwrap();
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, exe());
        for program in system.processes().values() {
            if program.thread_kind().is_none() && program.exe().is_some_and(|exe| exe.starts_with(&self.home)) {
                program.kill();
                program.wait();
            }
        }
        if !std::thread::panicking() {
            wait("the trial's folder goes", || std::fs::remove_dir_all(&self.home).ok());
        }
    }
}

fn exe() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing().with_exe(UpdateKind::Always).with_environ(UpdateKind::Always)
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

fn told(data: &Path) -> Option<serde_json::Value> {
    serde_json::from_slice(&std::fs::read(data.join("running.json")).ok()?).ok()
}

fn said(done: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr))
}

impl Trial {
    fn new(name: &str) -> Self {
        let home = std::env::temp_dir().join(format!("praetorium-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        // As the system names a program that runs from there.
        let home = home.canonicalize().unwrap();
        let home = home.to_str().unwrap().strip_prefix(r"\\?\").map_or(home.clone(), PathBuf::from);
        let data = home.join(if cfg!(target_os = "macos") { "Library/Application Support" } else { "data" }).join("praetorium");
        Self { home, data }
    }

    fn installed(&self, kind: &str) -> PathBuf {
        self.home.join(".praetorium").join(format!("praetorium{kind}{}", std::env::consts::EXE_SUFFIX))
    }

    fn names(&self) -> Vec<String> {
        let all = std::fs::read_dir(self.home.join(".praetorium")).unwrap();
        let mut names: Vec<_> = all.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    /// The program as it is built, in a checkout of its own. More bytes at its end make it another version that runs.
    fn build(&self, version: &str) -> PathBuf {
        let folder = self.home.join("checkout");
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join(format!("praetorium{}", std::env::consts::EXE_SUFFIX));
        let bytes = [&std::fs::read(env!("CARGO_BIN_EXE_praetorium")).unwrap(), version.as_bytes()].concat();
        // Not over the last one: on Linux nobody writes to a program that was started a moment ago.
        let _ = std::fs::remove_file(&program);
        std::fs::copy(env!("CARGO_BIN_EXE_praetorium"), &program).unwrap();
        std::fs::write(&program, bytes).unwrap();
        program
    }

    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        for name in ["PRAETORIUM_DATA", "PRAETORIUM_PORT", "PRAETORIUM_CONTAINER"] {
            command.env_remove(name);
        }
        command.env("HOME", &self.home).env("USERPROFILE", &self.home);
        command.env("LOCALAPPDATA", self.home.join("data")).env("XDG_DATA_HOME", self.home.join("data"));
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
        );
        command.stdin(Stdio::null());
        command
    }

    /// As an agent does it, in the checkout.
    fn run(&self, program: &Path, word: &str) -> Output {
        let mut command = self.command(program);
        command.current_dir(program.parent().unwrap()).env("CLAUDE_CODE_SESSION_ID", "of-the-agent").env("PRAETORIUM_PORT", "1");
        command.arg(word).output().unwrap()
    }

    fn install(&self, program: &Path) -> String {
        let length = std::fs::metadata(program).unwrap().len();
        let done = self.run(program, "install");
        assert!(done.status.success(), "{}", said(&done));
        assert_eq!(std::fs::metadata(self.installed("")).unwrap().len(), length, "{}", said(&done));
        said(&done)
    }

    fn start(&self, data: &Path, port: u16) -> Child {
        std::fs::create_dir_all(data).unwrap();
        std::fs::write(data.join("settings.toml"), "find = false\n").unwrap();
        let mut command = self.command(&self.installed(""));
        if data != self.data {
            command.env("PRAETORIUM_DATA", data);
        }
        command.current_dir(self.home.join("checkout")).env("PRAETORIUM_PORT", port.to_string()).env("ITS_OWN", "kept");
        let child = command.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        wait("it starts", || told(data));
        child
    }
}

#[test]
fn a_newer_one_takes_the_place_of_the_one_that_runs() {
    let trial = Trial::new("install");
    let first = trial.build("1");
    assert!(trial.install(&first).contains("It does not run yet."));
    assert_eq!(trial.names().len(), 1);
    assert!(!trial.data.exists(), "installing makes no data");

    let port = free_port();
    let mut server = trial.start(&trial.data, port);
    let change = serde_json::from_value(serde_json::json!({ "board": { "id": ID, "name": "North quay" } })).unwrap();
    Boards::change(&trial.data, change).unwrap();
    // A board's window is the same program too, and is neither told nor ended.
    let mut window = trial.start(&trial.home.join("window"), free_port());

    // Whoever moves the folder it was built and started in, it goes on.
    let moved = trial.home.join("moved");
    std::fs::rename(trial.home.join("checkout"), &moved).unwrap();
    let boards = || {
        let (status, answer) = ask(port, "GET /api/boards", &[("Host", &format!("{HERE}:{port}"))]);
        assert_eq!(status, 200, "{answer}");
        serde_json::from_str::<serde_json::Value>(answer.split_once("\r\n\r\n").unwrap().1).unwrap()
    };
    assert_eq!(boards()["boards"][0]["name"], "North quay");

    for version in ["22", "333"] {
        let was = told(&trial.data).unwrap();
        let newer = trial.build(version);
        assert!(trial.install(&newer).contains(&format!("at http://{HERE}:{port}")));
        let now = told(&trial.data).unwrap();
        assert_ne!(was["secret"], now["secret"]);
        assert_eq!(now["port"], port);
        assert_eq!(boards()["boards"][0]["name"], "North quay");
        let command = boards()["command"].as_str().unwrap().to_string();
        assert!(command.contains(trial.installed("").to_str().unwrap()), "{command}");

        let pid = Pid::from_u32(now["pid"].as_u64().unwrap() as u32);
        let mut system = System::new().unwrap();
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, exe());
        let program = system.process(pid).unwrap();
        assert_eq!(program.exe().unwrap(), trial.installed(""));
        let has = |start: &str| program.environ().iter().any(|pair| pair.to_string_lossy().starts_with(start));
        assert!(has("ITS_OWN=kept") && !has("CLAUDE_CODE_SESSION_ID=of-the-agent"), "it is not started as it was");
        assert!(window.try_wait().unwrap().is_none(), "the window has ended");
        // One process all the way where the system can do that, for whoever started it and waits for it.
        assert_eq!(server.try_wait().unwrap().is_none(), cfg!(unix));
    }
    // On Windows the window holds the program it was started from.
    assert_eq!(trial.names().len(), if cfg!(windows) { 3 } else { 2 }, "{:?}", trial.names());
    window.kill().unwrap();
    window.wait().unwrap();

    let length = |kind| std::fs::metadata(trial.installed(kind)).unwrap().len();
    let (now, before) = (length(""), length("-before"));
    assert_eq!(now, before + 1);
    // The same one again is no newer one, and leaves the way back.
    trial.install(&trial.home.join("checkout").join(trial.installed("").file_name().unwrap()));
    assert_eq!((length(""), length("-before")), (now, before));
    trial.install(&trial.installed("-before"));
    assert_eq!((length(""), length("-before")), (before, now));
    assert_eq!(boards()["boards"][0]["name"], "North quay");
    trial.install(&trial.build("4444"));
    assert_eq!(trial.names().len(), 2, "{:?}", trial.names());

    let itself = trial.run(&trial.installed(""), "install");
    assert!(!itself.status.success() && said(&itself).contains("the installed Praetorium itself"), "{}", said(&itself));
    std::fs::write(trial.data.join("settings.toml"), "no such = line\n").unwrap();
    let broken = trial.run(&trial.build("55555"), "install");
    assert!(!broken.status.success() && said(&broken).contains("does not start"), "{}", said(&broken));
    let _ = server.wait();
}

#[test]
fn taking_it_out_leaves_what_is_the_users() {
    let trial = Trial::new("uninstall");
    let nothing = trial.run(&trial.build("1"), "uninstall");
    assert!(nothing.status.success() && said(&nothing).contains("is not installed"), "{}", said(&nothing));
    for (version, by_itself) in [("22", true), ("333", false)] {
        let build = trial.build(version);
        trial.install(&build);
        let mut server = trial.start(&trial.data, free_port());
        let mut window = trial.start(&trial.home.join("window"), free_port());
        let own = trial.home.join(".praetorium/mine.txt");
        if !by_itself {
            std::fs::write(&own, "mine").unwrap();
        }
        let done = trial.run(&if by_itself { trial.installed("") } else { build }, "uninstall");
        assert!(done.status.success(), "{}", said(&done));
        assert!(said(&done).contains(&format!("still in {}", trial.data.display())), "{}", said(&done));
        server.wait().unwrap();
        window.wait().unwrap();
        assert!(!trial.data.join("running.json").exists() && trial.data.join("index.db").exists());
        if by_itself {
            wait("the folder goes", || (!trial.home.join(".praetorium").exists()).then_some(()));
        } else {
            assert_eq!(trial.names(), ["mine.txt"]);
        }
    }
}
