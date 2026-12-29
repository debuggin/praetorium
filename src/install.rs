//! Putting the program into a folder of its own in the user's home, and taking it out again. It runs from there, whatever
//! becomes of the folder it was built in.

use crate::run;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// The program, and the one before it as the way back. The others are there for a moment, or while they still run.
const NOW: &str = "";
const BEFORE: &str = "-before";
const NEW: &str = "-new";
const OLD: &str = "-old-";

fn folder(user: &Path) -> PathBuf {
    user.join(".praetorium")
}

fn file(folder: &Path, kind: &str) -> PathBuf {
    folder.join(format!("praetorium{kind}{}", std::env::consts::EXE_SUFFIX))
}

/// The installed program, whether it is there or not.
pub fn program(user: &Path) -> PathBuf {
    file(&folder(user), NOW)
}

fn is_ours(name: &OsStr) -> bool {
    let kind = name.to_str().and_then(|name| name.strip_prefix("praetorium")?.strip_suffix(std::env::consts::EXE_SUFFIX));
    kind.is_some_and(|kind| [NOW, BEFORE, NEW].contains(&kind) || kind.starts_with(OLD))
}

fn files(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let all = std::fs::read_dir(folder)?.collect::<std::io::Result<Vec<_>>>()?;
    Ok(all.into_iter().filter(|entry| is_ours(&entry.file_name())).map(|entry| entry.path()).collect())
}

fn is_same(one: &Path, other: &Path) -> bool {
    one.canonicalize().is_ok_and(|one| other.canonicalize().is_ok_and(|other| one == other))
}

pub fn install() -> Result<(), String> {
    let (user, data) = run::places()?;
    let folder = folder(&user);
    let own = std::env::current_exe().map_err(|e| format!("This program does not know where it lies. {e}"))?;
    if is_same(&own, &file(&folder, NOW)) {
        return Err("This is the installed Praetorium itself. Give the command to the one you have built.".into());
    }
    put(&own, &folder).map_err(|e| format!("Praetorium cannot be installed in {}. {e}", folder.display()))?;
    let program = file(&folder, NOW);
    println!("Praetorium is installed as {}", program.display());
    if !run::hand_over(&data)? {
        match crate::container::port(&user, &data)? {
            Some(port) => println!("The Praetorium in the container at http://127.0.0.1:{port} opens its boards with it."),
            None => println!("It does not run yet. The same path starts it."),
        }
    }
    Ok(())
}

/// Every step is a rename, which also works while the program runs.
fn put(own: &Path, folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let (now, before, new) = (file(folder, NOW), file(folder, BEFORE), file(folder, NEW));
    // The same one again would take the place of the way back.
    if now.exists() && std::fs::read(own)? == std::fs::read(&now)? {
        return Ok(());
    }
    if is_same(own, &before) {
        std::fs::rename(&before, &new)?;
    } else {
        std::fs::copy(own, &new)?;
    }
    if now.exists() {
        make_room(folder, &before)?;
        std::fs::rename(&now, &before)?;
    }
    std::fs::rename(&new, &now)
}

/// Windows doesn't delete a program that runs, such as that of an open board window. It gets another name then, and goes
/// when the next one is installed.
fn make_room(folder: &Path, before: &Path) -> std::io::Result<()> {
    let old = |n: u32| file(folder, &format!("{OLD}{n}"));
    for file in files(folder)? {
        if file.file_name().is_some_and(|name| name.to_string_lossy().contains(OLD)) {
            let _ = std::fs::remove_file(file);
        }
    }
    match std::fs::remove_file(before) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && cfg!(windows) => {
            std::fs::rename(before, (1..).map(old).find(|file| !file.exists()).unwrap())
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

pub fn uninstall() -> Result<(), String> {
    let (user, data) = run::places()?;
    let folder = folder(&user);
    let failed = |e: std::io::Error| format!("Praetorium cannot be taken out of {}. {e}", folder.display());
    if !folder.is_dir() || files(&folder).map_err(failed)?.is_empty() {
        println!("Praetorium is not installed in {}", folder.display());
        return Ok(());
    }
    end_all(&folder, &data)?;
    let own = std::env::current_exe().map_err(failed)?;
    let mut own_file = None;
    for file in files(&folder).map_err(failed)? {
        if cfg!(windows) && is_same(&own, &file) {
            own_file = Some(file);
        } else {
            std::fs::remove_file(file).map_err(failed)?;
        }
    }
    let left = std::fs::read_dir(&folder).map_err(failed)?.count() - own_file.iter().len();
    match own_file {
        Some(file) => delete_after_us(&file, &folder).map_err(failed)?,
        None if left == 0 => std::fs::remove_dir(&folder).map_err(failed)?,
        None => (),
    }
    if left == 0 {
        println!("Praetorium is taken out of {}", folder.display());
    } else {
        println!("Praetorium is taken out of {}. The folder stays, since something else is in it.", folder.display());
    }
    if data.is_dir() {
        println!("Your boards, settings and history are still in {}", data.display());
    }
    Ok(())
}

/// Ends what runs from the folder: the server as `praetorium stop` does, then board windows and servers on other data.
fn end_all(folder: &Path, data: &Path) -> Result<(), String> {
    let mut system = System::new().map_err(|e| format!("The programs that run cannot be listed. {e}"))?;
    let kind = ProcessRefreshKind::nothing().with_exe(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    let from_there = system.processes().values().filter(|program| {
        program.thread_kind().is_none()
            && program.pid().as_u32() != std::process::id()
            && program.exe().and_then(Path::parent).is_some_and(|parent| is_same(parent, folder))
    });
    let server = run::pid(data);
    let (server, others): (Vec<_>, Vec<_>) = from_there.partition(|program| Some(program.pid().as_u32()) == server);
    if !server.is_empty() {
        run::stop()?;
    }
    for other in &others {
        other.kill();
    }
    let ended: Vec<_> = server.iter().chain(&others).map(|program| program.pid()).collect();
    for pid in ended {
        while run::lives(&mut system, pid) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(())
}

/// The program that runs this can't delete its own file on Windows, so another one waits for its end.
#[cfg(windows)]
fn delete_after_us(file: &Path, folder: &Path) -> std::io::Result<()> {
    let quiet = std::process::Stdio::null;
    let mut after = std::process::Command::new("powershell");
    let script = "Wait-Process -Id $env:PRAETORIUM_ENDS -ErrorAction SilentlyContinue
        [IO.File]::Delete($env:PRAETORIUM_FILE)
        [IO.Directory]::Delete($env:PRAETORIUM_FOLDER)";
    after.args(["-NoProfile", "-NonInteractive", "-Command", script]).current_dir(std::env::temp_dir());
    after.env("PRAETORIUM_ENDS", std::process::id().to_string());
    after.env("PRAETORIUM_FILE", file).env("PRAETORIUM_FOLDER", folder);
    std::os::windows::process::CommandExt::creation_flags(&mut after, windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    after.stdin(quiet()).stdout(quiet()).stderr(quiet()).spawn().map(|_| ())
}

#[cfg(not(windows))]
fn delete_after_us(_: &Path, _: &Path) -> std::io::Result<()> {
    unreachable!("a program can delete its own file here")
}
