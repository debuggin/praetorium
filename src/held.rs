//! Which program holds a file open. It is asked of the system; the files themselves are not touched.

use std::path::PathBuf;

/// Pairs of a file and the number of a program that has it open. This program is left out.
#[cfg(windows)]
pub fn holders(files: &[PathBuf]) -> Vec<(PathBuf, u32)> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::RestartManager::*;
    let mut found = Vec::new();
    for file in files {
        let name: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        let (mut session, mut key) = (0u32, [0u16; CCH_RM_SESSION_KEY as usize + 1]);
        // SAFETY: every pointer is to a live local of the size that is given with it, and the session is ended below.
        unsafe {
            if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 {
                continue;
            }
            let names = [name.as_ptr()];
            if RmRegisterResources(session, 1, names.as_ptr(), 0, std::ptr::null(), 0, std::ptr::null()) == 0 {
                let mut programs: [RM_PROCESS_INFO; 8] = std::mem::zeroed();
                let (mut needed, mut count, mut reasons) = (0u32, programs.len() as u32, 0u32);
                if RmGetList(session, &mut needed, &mut count, programs.as_mut_ptr(), &mut reasons as *mut u32 as _) == 0 {
                    let pids = programs[..count as usize].iter().map(|p| p.Process.dwProcessId);
                    found.extend(pids.filter(|pid| *pid != std::process::id()).map(|pid| (file.clone(), pid)));
                }
            }
            RmEndSession(session);
        }
    }
    found
}

#[cfg(target_os = "linux")]
pub fn holders(files: &[PathBuf]) -> Vec<(PathBuf, u32)> {
    let real: std::collections::HashMap<PathBuf, &PathBuf> =
        files.iter().filter_map(|f| Some((f.canonicalize().ok()?, f))).collect();
    let mut found = Vec::new();
    if real.is_empty() {
        return found;
    }
    for program in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = program.file_name().to_str().and_then(|name| name.parse().ok()) else { continue };
        if pid == std::process::id() {
            continue;
        }
        for open in std::fs::read_dir(program.path().join("fd")).into_iter().flatten().flatten() {
            if let Some(file) = std::fs::read_link(open.path()).ok().and_then(|to| real.get(&to)) {
                found.push(((*file).clone(), pid));
            }
        }
    }
    found
}

/// macOS has no other public way than its own `lsof`. Nobody has tried this yet.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn holders(files: &[PathBuf]) -> Vec<(PathBuf, u32)> {
    if files.is_empty() {
        return Vec::new();
    }
    let Ok(said) = std::process::Command::new("lsof").args(["-F", "pn", "--"]).args(files).output() else { return Vec::new() };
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
