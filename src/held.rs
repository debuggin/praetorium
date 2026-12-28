//! Which program holds a file open. It is asked of the system; the files themselves are not touched.

use std::path::PathBuf;
use sysinfo::Pid;

/// Pairs of a file and the number of a program that has it open. This program is left out.
#[cfg(windows)]
pub fn holders(files: &[PathBuf], only: Option<&[Pid]>) -> Vec<(PathBuf, u32)> {
    // Windows says who holds any of several files, but not which one, and each question takes it long. Mostly nobody
    // holds any, which one question tells; else the files are halved until it is known.
    let mut programs = any_holder(files);
    if let Some(only) = only {
        programs.retain(|pid| only.contains(&Pid::from_u32(*pid)));
    }
    match files {
        _ if programs.is_empty() => Vec::new(),
        [file] => programs.into_iter().map(|pid| (file.clone(), pid)).collect(),
        _ => {
            let (one, other) = files.split_at(files.len() / 2);
            [holders(one, only), holders(other, only)].concat()
        }
    }
}

#[cfg(windows)]
fn any_holder(files: &[PathBuf]) -> Vec<u32> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::RestartManager::*;
    if files.is_empty() {
        return Vec::new();
    }
    let names: Vec<Vec<u16>> = files.iter().map(|file| file.as_os_str().encode_wide().chain([0]).collect()).collect();
    let names: Vec<*const u16> = names.iter().map(|name| name.as_ptr()).collect();
    let (mut session, mut key) = (0u32, [0u16; CCH_RM_SESSION_KEY as usize + 1]);
    let mut found = Vec::new();
    // SAFETY: every pointer is to a live local of the size that is given with it, and the session is ended below.
    unsafe {
        if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 {
            return found;
        }
        if RmRegisterResources(session, names.len() as u32, names.as_ptr(), 0, std::ptr::null(), 0, std::ptr::null()) == 0 {
            // When there are more than were counted on, it says how many, and is asked again.
            let (mut needed, mut reasons) = (16u32, 0u32);
            for _ in 0..4 {
                let mut programs: Vec<RM_PROCESS_INFO> = vec![std::mem::zeroed(); needed as usize];
                let mut count = needed;
                let answer = RmGetList(session, &mut needed, &mut count, programs.as_mut_ptr(), &mut reasons as *mut u32 as _);
                if answer == 0 {
                    found.extend(programs[..count as usize].iter().map(|p| p.Process.dwProcessId));
                }
                if answer != windows_sys::Win32::Foundation::ERROR_MORE_DATA {
                    break;
                }
            }
        }
        RmEndSession(session);
    }
    found.retain(|pid| *pid != std::process::id());
    found
}

#[cfg(target_os = "linux")]
pub fn holders(files: &[PathBuf], only: Option<&[Pid]>) -> Vec<(PathBuf, u32)> {
    let real: std::collections::HashMap<PathBuf, &PathBuf> =
        files.iter().filter_map(|f| Some((f.canonicalize().ok()?, f))).collect();
    let mut found = Vec::new();
    if real.is_empty() {
        return found;
    }
    let mut look = |pid| {
        if pid == std::process::id() {
            return;
        }
        for open in std::fs::read_dir(format!("/proc/{pid}/fd")).into_iter().flatten().flatten() {
            if let Some(file) = std::fs::read_link(open.path()).ok().and_then(|to| real.get(&to)) {
                found.push(((*file).clone(), pid));
            }
        }
    };
    if let Some(only) = only {
        only.iter().copied().map(Pid::as_u32).for_each(look);
    } else {
        for program in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            if let Some(pid) = program.file_name().to_str().and_then(|name| name.parse().ok()) {
                look(pid);
            }
        }
    }
    found
}

/// macOS has no other public way than its own `lsof`. Nobody has tried this yet.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn holders(files: &[PathBuf], only: Option<&[Pid]>) -> Vec<(PathBuf, u32)> {
    if files.is_empty() {
        return Vec::new();
    }
    let mut command = std::process::Command::new("lsof");
    if let Some(only) = only {
        let pids = only.iter().map(ToString::to_string).collect::<Vec<_>>().join(",");
        command.args(["-a", "-p", &pids]);
    }
    let Ok(said) = command.args(["-F", "pn", "--"]).args(files).output() else { return Vec::new() };
    let (mut pid, mut found) = (0, Vec::new());
    for line in String::from_utf8_lossy(&said.stdout).lines() {
        match line.split_at_checked(1) {
            Some(("p", number)) => pid = number.parse().unwrap_or(0),
            Some(("n", name)) if pid != std::process::id() => found.push((PathBuf::from(name), pid)),
            _ => {}
        }
    }
    found
}
