//! Check the program Cargo just built, including any paths from native libraries and the linker.
use aho_corasick::AhoCorasick;
use std::env;

#[cfg(windows)]
fn short_path(path: &std::path::Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;

    let long: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut short = vec![0; 32768];
    // SAFETY: long is terminated and short has room for the advertised number of WCHARs.
    let n = unsafe { GetShortPathNameW(long.as_ptr(), short.as_mut_ptr(), short.len() as u32) } as usize;
    (n != 0 && n < short.len()).then(|| String::from_utf16_lossy(&short[..n]))
}

#[cfg(windows)]
fn ansi(text: &str) -> Vec<u8> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Globalization::{CP_ACP, WideCharToMultiByte};

    let wide: Vec<_> = text.encode_utf16().collect();
    let mut bytes = vec![0; wide.len() * 4];
    // SAFETY: the two counts are the lengths of separate live input and output buffers.
    let n = unsafe {
        WideCharToMultiByte(
            CP_ACP,
            0,
            wide.as_ptr(),
            wide.len() as i32,
            bytes.as_mut_ptr(),
            bytes.len() as i32,
            null(),
            null_mut(),
        )
    };
    assert!(n > 0);
    bytes.truncate(n as usize);
    bytes
}

fn identities(homes: &[String], users: &[String], hosts: &[String]) -> AhoCorasick {
    let mut patterns = Vec::new();
    let mut add = |s: &str| {
        patterns.push(s.as_bytes().to_vec());
        patterns.push(s.encode_utf16().flat_map(u16::to_le_bytes).collect());
        #[cfg(windows)]
        patterns.push(ansi(s));
    };
    // The home may be /root, which is also the start of the /roots route.
    for home in homes {
        let home = home.trim_end_matches(['/', '\\']);
        if !home.is_empty() {
            add(&format!("{home}\0"));
            add(&format!("{home}\\"));
            add(&format!("{}/", home.replace('\\', "/")));
            add(&format!("{}\\\\", home.replace('\\', r"\\")));
        }
    }
    // Common words such as "root" and "build" are evidence only in an identity field or path.
    for name in users.iter().chain(hosts) {
        if name.len() >= 5
            && name.chars().any(char::is_alphabetic)
            && name.chars().any(|c| c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
        {
            add(name);
        }
    }
    for user in users {
        for prefix in ["USER=", "USERNAME=", "LOGNAME=", "built by "] {
            add(&format!("{prefix}{user}"));
        }
        add(&format!("/home/{user}/"));
        add(&format!("/Users/{user}/"));
        add(&format!(r"\Users\{user}\"));
        for host in hosts {
            add(&format!("{user}@{host}"));
        }
    }
    for host in hosts {
        for prefix in ["HOSTNAME=", "COMPUTERNAME=", "built on "] {
            add(&format!("{prefix}{host}"));
        }
        add(&format!(r"\\{host}\"));
        add(&format!("//{host}/"));
    }
    // The prefilter made scanning a Linux debug executable six times slower.
    AhoCorasick::builder().prefilter(false).ascii_case_insensitive(true).build(patterns).unwrap()
}

fn names(keys: &[&str]) -> Vec<String> {
    keys.iter().filter_map(|key| env::var(key).ok()).filter(|name| !name.is_empty()).collect()
}

/// Look in the executable for this profile, leaving the local debugger files alone.
#[test]
fn program_keeps_no_builder_identity() {
    let home = praetorium::settings::home().unwrap();
    let mut homes = vec![home.to_string_lossy().into_owned()];
    homes.extend(home.canonicalize().map(|path| path.to_string_lossy().into_owned()));
    #[cfg(windows)]
    homes.extend(short_path(&home));
    let mut users = names(&["USER", "USERNAME", "LOGNAME"]);
    users.extend(home.file_name().map(|s| s.to_string_lossy().into_owned()));
    let mut hosts = names(&["HOSTNAME", "COMPUTERNAME"]);
    hosts.extend(sysinfo::System::host_name());
    let program = std::fs::read(env!("CARGO_BIN_EXE_praetorium")).unwrap();
    if let Some(found) = identities(&homes, &users, &hosts).find(&program) {
        panic!("builder identity in praetorium at byte {}", found.start());
    }
}

/// A match must survive a different encoding, alignment or spelling of the same path.
#[test]
fn recognises_native_and_rust_paths_and_distinguishes_names_from_words() {
    let check = identities(
        &["/root".into(), r"C:\Users\Été ici".into(), r"C:\Users\ETEICI~1".into()],
        &["root".into(), "bay47".into()],
        &["build".into(), "jetty-pc".into()],
    );
    assert!(!check.is_match(b"root of the build tree, /api/roots"));
    for sample in [
        "/root/.cargo",
        "/root\0",
        r"C:\Users\Été ici\.cargo",
        "C:/Users/Été ici/.cargo",
        r"c:\USERS\ETEICI~1\src",
        "bay47",
        "JETTY-PC",
        "root@build",
        "USER=root",
        "COMPUTERNAME=build",
    ] {
        assert!(check.is_match(sample.as_bytes()));
        let mut wide = vec![1];
        wide.extend(sample.encode_utf16().flat_map(u16::to_le_bytes));
        assert!(check.is_match(&wide));
        #[cfg(windows)]
        assert!(check.is_match(&ansi(sample)));
    }
}
