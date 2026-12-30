//! Praetorium in a container on Windows or on a Mac, or in WSL, does not see the programs of the PC. A script of the system
//! that the PC runs tells them: it prints one JSON and ends. Every script says the same, so nothing here depends on which
//! one it was. In WSL a program of Windows can be started from here. On a Mac nothing can be started from a container; there
//! launchd starts the script, which looks whether it was asked.

use crate::counters::{gpu, physical};
use crate::load::{Program, Programs, Whole};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const WINDOWS: &str = include_str!("programs/windows.ps1");
/// The folder on a Mac in which the script answers, as deploy/run.sh mounts it.
const FOLDER: &str = "/programs";

/// Where WSL keeps the sockets over which it starts a program of Windows.
const SOCKETS: &str = "/run/WSL";

/// While somebody looks, it is asked again after so long: the curve of the last hour has one point for that time. That an
/// agent has begun shows in the records, and then it is asked at once.
const EVERY: Duration = Duration::from_secs(15);
/// An answer that takes longer does not come any more.
const LONGEST: Duration = Duration::from_secs(60);

/// One request at a time. A failure leaves the folders unknown, so pace the next attempt like a look at programs.
#[derive(Default)]
pub(crate) struct Repositories {
    failed: Arc<Mutex<Option<(Instant, String)>>>,
}

impl Repositories {
    pub fn ready(&self, watched: bool, now: Instant) -> bool {
        Arc::strong_count(&self.failed) == 1
            && self.failed.lock().unwrap().as_ref().is_none_or(|(at, _)| watched && now.duration_since(*at) >= EVERY)
    }

    pub fn ask(&self, lookup: impl FnOnce() -> Result<(), String> + Send + 'static) -> std::thread::JoinHandle<()> {
        let failed = self.failed.clone();
        std::thread::spawn(move || {
            let at = Instant::now();
            let error = lookup().err();
            let mut last = failed.lock().unwrap();
            if let Some(why) = &error
                && last.as_ref().is_none_or(|(_, old)| old != why)
            {
                println!("The repositories are not known: {why}");
            }
            *last = error.map(|why| (at, why));
        })
    }
}

#[derive(Debug, Clone)]
pub struct Seen {
    pub looked: Instant,
    /// When it was asked, by the clock of the system that answered.
    pub at: i64,
    pub whole: Whole,
    pub programs: Programs,
    /// The names of the conversations' files that are open, and who has them.
    pub open: Vec<(String, u32)>,
    /// What the environments of programs say about who started them.
    pub marks: HashMap<u32, HashMap<String, String>>,
}

pub struct Beyond {
    way: Way,
    asked: Option<(Instant, i64)>,
    /// Last agent row already indexed when the successful question was sent.
    pub through: i64,
    has_answered: bool,
    /// The last answer, or why there is none.
    pub seen: Result<Arc<Seen>, String>,
    coming: Arc<Mutex<Option<Answer>>>,
}

type Answer = Result<Seen, String>;

#[derive(Clone)]
enum Way {
    Windows,
    Folder(PathBuf),
}

/// Whether this is the Linux of WSL.
fn in_wsl() -> bool {
    cfg!(target_os = "linux")
        && std::fs::read_to_string("/proc/sys/kernel/osrelease").is_ok_and(|name| name.to_lowercase().contains("microsoft"))
}

/// Windows' own PowerShell, wherever the disk of Windows or its folder System32 is mounted.
fn shell() -> Option<PathBuf> {
    let mounts = std::fs::read_to_string("/proc/mounts").ok()?;
    let places = mounts.lines().filter_map(|line| line.split(' ').nth(1)).map(Path::new);
    let ways = ["Windows/System32", ""];
    places
        .flat_map(|place| ways.map(|way| place.join(way).join("WindowsPowerShell/v1.0/powershell.exe")))
        .find(|file| file.is_file())
}

impl Beyond {
    /// None where the programs of the PC are seen without help.
    pub fn open() -> Option<Self> {
        let way = match std::env::var("PRAETORIUM_CONTAINER").as_deref() {
            Ok("macos") => Way::Folder(FOLDER.into()),
            _ if in_wsl() => Way::Windows,
            _ => return None,
        };
        Some(Self::by(way))
    }

    fn by(way: Way) -> Self {
        Self {
            way,
            asked: None,
            through: 0,
            has_answered: false,
            seen: Err("The computer is being asked which programs run.".into()),
            coming: Arc::default(),
        }
    }

    /// How the apps name the system it tells of.
    pub fn domain(&self) -> &'static str {
        if matches!(self.way, Way::Windows) { "win32" } else { "darwin" }
    }

    /// Whether not one answer has come yet.
    pub fn waits(&self) -> bool {
        !self.has_answered
    }

    /// Takes in an answer that has come, and says whether one has. Asks for the next one when somebody looks and it is time,
    /// or when the records name somebody who began after the last one.
    pub fn look(&mut self, watched: bool, is_new: bool, last: i64) -> bool {
        // Check this before taking the answer. A reply arriving between the two must still belong to the old question.
        let rests = Arc::strong_count(&self.coming) == 1;
        let came = self.coming.lock().unwrap().take();
        let is_here = came.is_some();
        self.has_answered |= is_here;
        if let Some(answer) = came {
            if answer.is_ok() {
                self.through = self.asked.unwrap().1;
            }
            // The page has the first line; what stands below it is for the log.
            let short = answer.as_ref().err().and_then(|why| why.lines().next()).map(str::to_string);
            if let Err(why) = &answer
                && self.seen.as_ref().err() != short.as_ref()
            {
                println!("{why}");
            }
            self.seen = answer.map(Arc::new).map_err(|_| short.unwrap_or_default());
        }
        let due = self.asked.is_none_or(|(at, row)| watched && (last > row || (is_new && !is_here) || at.elapsed() >= EVERY));
        if rests && due {
            self.asked = Some((Instant::now(), last));
            let (way, coming) = (self.way.clone(), self.coming.clone());
            std::thread::spawn(move || {
                let answer = way.ask();
                *coming.lock().unwrap() = Some(answer);
            });
        }
        is_here
    }
}

impl Way {
    fn ask(&self) -> Answer {
        let looked = Instant::now();
        let said = match self {
            Way::Windows => {
                let shell = shell().ok_or(
                    "Which programs run on Windows is not known: its folder System32 is not here. Start the container again with deploy/run.sh.",
                )?;
                run(&shell, WINDOWS, Vec::new()).map_err(|why| {
                    let (short, whole) = across(&why, Path::new(SOCKETS).read_dir().is_ok_and(|mut all| all.next().is_some()));
                    format!("Which programs run on Windows is not known: {short}. It is tried again by itself; if this stays, start the container again with deploy/run.sh.{whole}")
                })?
            }
            Way::Folder(folder) => answered(folder, "asked", &[], "programs.json").map_err(|why| {
                format!("Which programs run on the Mac is not known: {why}. Run deploy/run.sh again, which sets up who answers.")
            })?,
        };
        let seen =
            read(&said, looked).map_err(|e| format!("Which programs run is not known: the answer cannot be read, {e}."))?;
        // At least the one that answers runs.
        if seen.programs.is_empty() { Err("Which programs run is not known: the answer names none.".into()) } else { Ok(seen) }
    }
}

/// Why Windows was not reached, for the page, and what WSL itself says of it, for the log alone.
fn across(why: &str, has_socket: bool) -> (&str, String) {
    // As in "<3>WSL (10 - ) ERROR: UtilBindVsockAnyPort:307: socket failed 1".
    match why.contains("WSL (") {
        true if has_socket => ("WSL did not start its PowerShell", format!("\n{why}")),
        true => ("WSL's connection to it, /run/WSL, is not here", format!("\n{why}")),
        false => (why, String::new()),
    }
}

/// A batch of paths in each direction, separated by NUL. An empty answer for one path means no repository.
pub(crate) fn repositories(folders: &[String], windows: bool) -> Result<Vec<String>, String> {
    let mut input = folders.join("\0").into_bytes();
    input.push(0);
    let answer = if windows {
        let shell = shell().ok_or("Windows PowerShell is not here")?;
        run(&shell, WINDOWS, input)?
    } else {
        answered(Path::new(FOLDER), "folders", &input, "roots")?
    };
    let roots = std::str::from_utf8(&answer).map_err(|e| e.to_string())?;
    let roots: Vec<_> = roots.split_terminator('\0').map(str::to_string).collect();
    if roots.len() != folders.len() || answer.last() != Some(&0) {
        return Err("incomplete list of repositories".into());
    }
    Ok(roots)
}

/// The script is fixed. Folder names go over stdin alone.
fn run(shell: &Path, script: &str, input: Vec<u8>) -> Result<Vec<u8>, String> {
    let mut command = Command::new(shell);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    // It has to begin in a folder that Windows knows.
    if let Some(folder) = shell.parent().filter(|folder| folder.is_absolute()) {
        command.current_dir(folder);
    }
    command.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script]);
    let started = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let mut child = started.map_err(|e| format!("its PowerShell does not start, {e}"))?;
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let (tell, heard) = std::sync::mpsc::channel();
    let mut stdin = child.stdin.take().unwrap();
    std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
        drop(stdin);
        let mut said = Vec::new();
        let done = out.read_to_end(&mut said).map(|_| said);
        let mut wrong = String::new();
        let _ = err.read_to_string(&mut wrong);
        let _ = tell.send((done, wrong));
    });
    let answer = heard.recv_timeout(LONGEST);
    if answer.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let (said, wrong) = answer.map_err(|_| format!("it has not answered in {} seconds", LONGEST.as_secs()))?;
    let said = said.map_err(|e| e.to_string())?;
    if said.is_empty() {
        let why = wrong.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("it ended without a word");
        return Err(why.trim_end_matches('.').into());
    }
    Ok(said)
}

/// Asks by a file, and waits for the answer beside it.
fn answered(folder: &Path, question: &str, input: &[u8], answer: &str) -> Result<Vec<u8>, String> {
    let file = folder.join(answer);
    let written = || std::fs::metadata(&file).and_then(|about| about.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    let before = written();
    let new = folder.join(format!("new.{question}"));
    std::fs::write(&new, input)
        .and_then(|_| std::fs::rename(new, folder.join(question)))
        .map_err(|e| format!("it cannot be asked, {e}"))?;
    let begin = Instant::now();
    while written() == before {
        if begin.elapsed() >= LONGEST {
            return Err(format!("it has not answered in {} seconds", LONGEST.as_secs()));
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    let said = std::fs::read(&file).map_err(|e| e.to_string())?;
    if !input.is_empty() {
        let _ = std::fs::remove_file(file);
    }
    Ok(said)
}

fn read(said: &[u8], looked: Instant) -> Result<Seen, serde_json::Error> {
    #[derive(Deserialize)]
    struct Said {
        at: i64,
        programs: Vec<One>,
        open: Vec<Open>,
        machine: Machine,
    }
    #[derive(Deserialize)]
    struct One {
        id: u32,
        parent: Option<u32>,
        started: u64,
        command: String,
        cpu: u64,
        memory: u64,
        #[serde(default)]
        marks: HashMap<String, String>,
    }
    #[derive(Deserialize)]
    struct Open {
        file: String,
        id: u32,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Machine {
        threads: Option<usize>,
        busy: Option<f64>,
        memory: Option<(u64, u64)>,
        disks: Vec<Disk>,
        cards: Vec<u64>,
        engines: Vec<Engine>,
    }
    #[derive(Deserialize)]
    struct Disk {
        name: String,
        idle: f64,
        read: f64,
        written: f64,
    }
    #[derive(Deserialize)]
    struct Engine {
        name: String,
        busy: f64,
    }
    let Said { at, programs, open, machine } = serde_json::from_slice(said)?;
    let engines: Vec<_> = machine.engines.into_iter().map(|one| (one.name, one.busy)).collect();
    let marks = programs.iter().filter(|one| !one.marks.is_empty()).map(|one| (one.id, one.marks.clone())).collect();
    Ok(Seen {
        marks,
        looked,
        at,
        whole: Whole {
            threads: machine.threads.unwrap_or(1).max(1),
            cpu: machine.busy,
            memory: machine.memory,
            disks: physical(machine.disks.into_iter().map(|one| (one.name, one.idle, one.read, one.written))),
            gpu: (!machine.cards.is_empty()).then(|| gpu(engines, Some(machine.cards.iter().sum()))),
        },
        programs: programs
            .into_iter()
            .map(|one| {
                let One { id, parent, started, command, cpu, memory, .. } = one;
                (id, Program { parent, started, cpu, memory, name: command })
            })
            .collect(),
        open: open.into_iter().map(|one| (one.file, one.id)).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_repository_queries_wait_for_a_viewer_and_the_next_look() {
        let queries = Repositories::default();
        let fail = || {
            #[cfg(windows)]
            let why = run(Path::new("powershell.exe"), "[Console]::Error.WriteLine('always fails'); exit 1", vec![]).unwrap_err();
            #[cfg(unix)]
            let why = "always fails".to_string();
            Err(why)
        };
        assert!(queries.ready(false, Instant::now()));
        for _ in 0..2 {
            queries.ask(fail).join().unwrap();
            // Measured from the start of the query, however long its answer took.
            let (at, why) = queries.failed.lock().unwrap().clone().unwrap();
            assert_eq!(why, "always fails");
            let next = at + EVERY;
            assert!(!queries.ready(true, next - Duration::from_nanos(1)));
            assert!(!queries.ready(false, next));
            assert!(queries.ready(true, next));
            assert!(queries.ready(true, next + EVERY));
        }
        queries.ask(|| Ok(())).join().unwrap();
        assert!(queries.ready(false, Instant::now()), "a new folder can be asked for at once after success");
    }

    #[test]
    fn the_host_names_the_repository_of_each_working_folder() {
        let home = std::env::temp_dir().join(format!("praetorium-roots-{}", std::process::id()));
        let repo = home.join("Quai d'été [1] $(exit)");
        let tree = home.join("copy");
        let sub = tree.join("sub");
        std::fs::create_dir_all(repo.join(".git/worktrees/copy")).unwrap();
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(tree.join(".git"), format!("gitdir: {}/.git/worktrees/copy\n", repo.display())).unwrap();
        // A link that read_to_string cannot read leaves the parent repository in charge.
        let broken = repo.join("broken");
        std::fs::create_dir(&broken).unwrap();
        std::fs::write(broken.join(".git"), b"gitdir: ../caf\xe9/.git/worktrees/copy\n").unwrap();
        let folders = [sub, broken, repo.join("gone"), PathBuf::from("plain")];
        let mut input = Vec::new();
        for folder in &folders {
            input.extend_from_slice(folder.to_str().unwrap().as_bytes());
            input.push(0);
        }
        #[cfg(windows)]
        let answer = run(Path::new("powershell.exe"), WINDOWS, input).unwrap();
        #[cfg(unix)]
        let answer = {
            std::fs::write(home.join("folders"), input).unwrap();
            assert!(Command::new("bash").arg("src/programs/macos.sh").arg(&home).status().unwrap().success());
            std::fs::read(home.join("roots")).unwrap()
        };
        let expected = folders.map(|folder| crate::scan::root_of(&folder).unwrap_or_default());
        let projects = crate::scan::Projects::default();
        for folder in [&repo, &tree] {
            assert_eq!(projects.of(folder.to_str().unwrap()), "Quai d'été [1] $(exit)");
        }
        std::fs::remove_dir_all(home).unwrap();
        let roots = std::str::from_utf8(&answer).unwrap().split_terminator('\0').map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(roots.len(), expected.len());
        assert_eq!(roots, expected);
    }

    /// The script itself is run, with invented answers of the system.
    #[test]
    #[cfg(windows)]
    fn windows_answers_what_it_is_asked() {
        let fixture = r#"
function Get-CimInstance($Query) {
  switch -Wildcard ($Query) {
    '*FROM Win32_Process' {
      [pscustomobject]@{ ProcessId=$PID; ParentProcessId=7; Name='asks.exe'; WorkingSetSize=0; KernelModeTime=0; UserModeTime=0 }
      [pscustomobject]@{ ProcessId=7; ParentProcessId=4; Name='ferry "2".exe'; CreationDate=[datetime]'2026-01-01Z'; WorkingSetSize=4096; KernelModeTime=10000; UserModeTime=20000 }
      [pscustomobject]@{ ProcessId=4; ParentProcessId=0; Name='pier.exe'; WorkingSetSize=0; KernelModeTime=0; UserModeTime=0 }
    }
    '*FROM Win32_ComputerSystem' { [pscustomobject]@{ NumberOfLogicalProcessors=4 } }
    '*FROM Win32_OperatingSystem' { [pscustomobject]@{ TotalVisibleMemorySize=1000; FreePhysicalMemory=400 } }
    '*PerfOS_Processor*' { [pscustomobject]@{ PercentIdleTime=63 } }
    '*PerfDisk_PhysicalDisk' {
      [pscustomobject]@{ Name='0 C:'; PercentIdleTime=90; DiskReadBytesPersec=1024; DiskWriteBytesPersec=2048 }
      [pscustomobject]@{ Name='_Total'; PercentIdleTime=90; DiskReadBytesPersec=1024; DiskWriteBytesPersec=2048 }
    }
    '*GPUAdapterMemory' { [pscustomobject]@{ DedicatedUsage=5000 } }
    '*GPUEngine*' { [pscustomobject]@{ Name='pid_7_luid_0x00000000_0x00000001_phys_0_eng_0_engtype_3D'; UtilizationPercentage=30 } }
  }
}
"#;
        // Two conversations in an invented home, one of them open here.
        let home = std::env::temp_dir().join(format!("praetorium-beyond-{}", std::process::id()));
        let folder = home.join(".codex/sessions/2026/01");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("over.jsonl"), "").unwrap();
        let open = std::fs::File::create(folder.join("open.jsonl")).unwrap();
        let script = format!("$env:CODEX_THREAD_ID = 'pier'\n$env:USERPROFILE = '{}'\n{fixture}{WINDOWS}", home.display());
        let said = run(Path::new("powershell.exe"), &script, Vec::new()).unwrap();
        drop(open);
        std::fs::remove_dir_all(&home).unwrap();
        let seen = read(&said, Instant::now()).unwrap();
        assert_eq!(seen.programs.len(), 3);
        let asks = seen.programs.iter().find(|(_, program)| program.name == "asks.exe").unwrap().0;
        assert_eq!(seen.marks[asks]["CODEX_THREAD_ID"], "pier");
        let ferry = Program { parent: Some(4), started: 1_767_225_600, cpu: 3, memory: 4096, name: "ferry \"2\".exe".into() };
        assert_eq!((&seen.programs[&7], seen.programs[&4].started), (&ferry, 0));
        assert_eq!(seen.open, [("open.jsonl".to_string(), std::process::id())]);
        assert_eq!((seen.whole.threads, seen.whole.cpu, seen.whole.memory), (4, Some(37.0), Some((600 * 1024, 1000 * 1024))));
        let disks: Vec<_> = seen.whole.disks.iter().map(|disk| (disk.name.as_str(), disk.busy, disk.written)).collect();
        assert_eq!(disks, [("C:", 10.0, 2048.0)]);
        let gpu = seen.whole.gpu.unwrap();
        assert_eq!((gpu.busy, gpu.memory, gpu.by[&7]), (30.0, Some(5000), 30.0));
        assert!((crate::when::now() - seen.at).abs() < 60_000);

        let why =
            run(Path::new("powershell.exe"), "[Console]::Error.WriteLine('no way across.'); exit 1", Vec::new()).unwrap_err();
        assert_eq!(why, "no way across");
    }

    /// The script for a Mac, between a ps and an lsof that answer as Apple describes them, starts when it is asked, and only
    /// then.
    #[test]
    #[cfg(unix)]
    fn a_mac_answers_when_it_is_asked() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("praetorium-beyond-{}", std::process::id()));
        let (bin, folder, sessions) = (root.join("bin"), root.join("Application Support"), root.join(".codex/sessions"));
        [&bin, &folder, &sessions].map(|folder| std::fs::create_dir_all(folder).unwrap());
        std::fs::write(sessions.join("open.jsonl"), "").unwrap();
        let program = |name: &Path, text: &str| {
            std::fs::write(name, text).unwrap();
            std::fs::set_permissions(name, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        program(
            &bin.join("ps"),
            "#!/bin/sh\necho '    1     0 Thu Feb 29 23:59:58 2024     1:02.50   4 /sbin/launchd'\necho '  700     1 Thu Jan  1 00:00:00 2026     1-02:03:04 2048 /Applications/Old \"Pier\".app/Contents/Mac OS/ferry'\n",
        );
        program(
            &bin.join("lsof"),
            "#!/bin/sh\nfor f; do :; done\nprintf 'p700\\nn%s\\nn/a/b.db-wal\\nn/a/b.db\\n' \"$f\"\nexit 1\n",
        );
        let script = folder.join("programs.sh");
        program(&script, include_str!("programs/macos.sh"));
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
        let start = || {
            assert!(Command::new(&script).arg(&folder).env("PATH", &path).env("HOME", &root).status().unwrap().success());
            folder.join("programs.json").exists()
        };
        assert!(!start(), "nobody has asked");
        let asks = {
            let folder = folder.clone();
            std::thread::spawn(move || Way::Folder(folder).ask())
        };
        while !folder.join("asked").exists() {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(start());
        let seen = asks.join().unwrap().unwrap();
        let first = std::fs::metadata(folder.join("programs.json")).unwrap().modified().unwrap();
        start();
        assert_eq!(std::fs::metadata(folder.join("programs.json")).unwrap().modified().unwrap(), first, "nobody has asked again");
        std::fs::remove_dir_all(&root).unwrap();
        let (one, ferry) = (&seen.programs[&1], &seen.programs[&700]);
        assert_eq!((one.name.as_str(), one.started, one.cpu, one.memory), ("launchd", 1_709_251_198, 62_500, 4096));
        assert_eq!((ferry.name.as_str(), ferry.parent, ferry.started, ferry.cpu), ("ferry", Some(1), 1_767_225_600, 93_784_000));
        assert_eq!(seen.open, [("open.jsonl".to_string(), 700), ("b.db".to_string(), 700)]);
        assert!(seen.whole.threads > 0 && seen.whole.cpu.is_none());
    }

    #[test]
    fn what_wsl_says_stands_in_the_log_alone() {
        let said = "<3>WSL (10 - ) ERROR: UtilBindVsockAnyPort:307: socket failed 1";
        assert_eq!(across(said, true), ("WSL did not start its PowerShell", format!("\n{said}")));
        assert_eq!(across(said, false).0, "WSL's connection to it, /run/WSL, is not here");
        assert_eq!(across("no list", true), ("no list", String::new()));
    }

    #[test]
    fn an_answer_covers_only_the_rows_already_there_when_asked() {
        let mut beyond = Beyond::by(Way::Folder(PathBuf::new()));
        let now = Instant::now();
        beyond.asked = Some((now, 7));
        let answer = read(br#"{"at":1,"programs":[],"open":[],"machine":{}}"#, now).unwrap();
        *beyond.coming.lock().unwrap() = Some(Ok(answer));
        assert!(beyond.look(false, false, 8));
        assert_eq!(beyond.through, 7);
    }

    #[test]
    fn a_look_is_asked_for_only_while_somebody_looks() {
        let folder = std::env::temp_dir().join(format!("praetorium-asked-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut beyond = Beyond::by(Way::Folder(folder.join("gone")));
        assert!(!beyond.look(false, false, 1), "the first is asked for at once");
        let begin = Instant::now();
        while !beyond.look(false, true, 1) {
            assert!(begin.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(beyond.seen.as_ref().unwrap_err().contains("deploy/run.sh"));
        assert_eq!(beyond.through, 0, "a failed check cannot establish an absence");
        let asked = beyond.asked;
        beyond.look(false, true, 2);
        assert_eq!(beyond.asked, asked, "nobody looks");
        beyond.look(true, false, 1);
        assert_eq!(beyond.asked, asked, "it was a moment ago");
        beyond.look(true, false, 2);
        assert_ne!(beyond.asked, asked, "somebody new is in the records");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
