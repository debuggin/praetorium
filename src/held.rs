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
    // In a container Docker's profile for AppArmor hides what others have open, but not who holds a lock on it.
    let locks = std::fs::read_to_string("/proc/locks").unwrap_or_default();
    for (file, pid) in locked(files, &locks) {
        let is_asked = only.is_none_or(|only| only.contains(&Pid::from_u32(pid)));
        if is_asked && pid != std::process::id() && !found.contains(&(file.clone(), pid)) {
            found.push((file, pid));
        }
    }
    found
}

/// Who holds a lock on these files, by the kernel's list: "1: FLOCK  ADVISORY  WRITE 700 103:02:262243 0 EOF". It names a
/// file by its device and its number there. Some file systems, such as btrfs, give a device without a number of its own;
/// it is another one in that list, so there the file's number has to do.
#[cfg(target_os = "linux")]
fn locked(files: &[PathBuf], locks: &str) -> Vec<(PathBuf, u32)> {
    use std::os::unix::fs::MetadataExt;
    let numbers: Vec<_> = files
        .iter()
        .filter_map(|file| {
            let about = file.metadata().ok()?;
            let device = about.dev();
            // As the C library takes it apart.
            let major = (device >> 8 & 0xfff) | (device >> 32 & !0xfff);
            let minor = (device & 0xff) | (device >> 12 & !0xff);
            Some((file, (major, minor as u32 as u64), about.ino()))
        })
        .collect();
    let mut found = Vec::new();
    for line in locks.lines() {
        // Who waits for a lock has an arrow before its kind.
        let mut parts = line.split_whitespace().skip(4);
        let (Some(pid), Some(place), false) = (parts.next(), parts.next(), line.contains("->")) else { continue };
        let mut place = place.split(':');
        let mut hex = || u64::from_str_radix(place.next()?, 16).ok();
        let (Some(major), Some(minor)) = (hex(), hex()) else { continue };
        let (Ok(pid), Some(Ok(number))) = (pid.parse(), place.next().map(str::parse::<u64>)) else { continue };
        let is_it = |device: (u64, u64), own: u64| own == number && (device == (major, minor) || device.0 == 0 && major == 0);
        found.extend(numbers.iter().filter(|(_, device, own)| is_it(*device, *own)).map(|(file, ..)| ((*file).clone(), pid)));
    }
    found
}

/// Whether this container may not see what the machine's programs have open: Docker's profile for AppArmor and a Docker
/// without root rights refuse it, though the programs themselves are seen.
#[cfg(target_os = "linux")]
pub fn barred() -> bool {
    // Containers under the same profile see each other, which says nothing of the others.
    let label = |program: &str| std::fs::read_to_string(format!("/proc/{program}/attr/current")).unwrap_or_default();
    let own = label("self");
    let is_confined = !own.is_empty() && !own.starts_with("unconfined");
    let mut is_refused = false;
    for program in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let name = program.file_name();
        let Some(pid) = name.to_str().filter(|name| name.parse::<u32>().is_ok_and(|pid| pid != std::process::id())) else {
            continue;
        };
        if is_confined && label(pid) == own {
            continue;
        }
        match std::fs::read_dir(program.path().join("fd")) {
            Ok(mut open) => match open.next().map(|one| one.and_then(|one| std::fs::read_link(one.path()))) {
                Some(Ok(_)) => return false,
                Some(Err(e)) => is_refused |= e.kind() == std::io::ErrorKind::PermissionDenied,
                None => {}
            },
            Err(e) => is_refused |= e.kind() == std::io::ErrorKind::PermissionDenied,
        }
    }
    is_refused
}

#[cfg(not(target_os = "linux"))]
pub fn barred() -> bool {
    false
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

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn the_kernels_list_of_locks_is_read() {
        let name = std::env::temp_dir().join(format!("praetorium-locked-{}", std::process::id()));
        let file = std::fs::File::create(&name).unwrap();
        let now = || locked(std::slice::from_ref(&name), &std::fs::read_to_string("/proc/locks").unwrap());
        assert!(now().is_empty());
        file.lock().unwrap();
        assert_eq!(now(), [(name.clone(), std::process::id())]);
        // Closing it is not enough: a program that another test is just starting has the file as well, until it runs.
        file.unlock().unwrap();
        assert!(now().is_empty());
        std::fs::remove_file(&name).unwrap();
    }
}
