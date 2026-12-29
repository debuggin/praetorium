//! The position of an app window belongs to this machine alone.
use crate::boards::Boards;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Deserialize, Serialize)]
pub struct Screen {
    id: String,
    left: i32,
    top: i32,
    width: u32,
    height: u32,
}

fn file(data: &Path, id: &str) -> PathBuf {
    data.join(format!("screen-{id}.json"))
}

impl Screen {
    pub fn save(&self, data: &Path) -> Result<(), String> {
        if !Boards::read(data)?.boards.iter().any(|b| b.id == self.id) || self.width == 0 || self.height == 0 {
            return Err("Unknown board or window size.".into());
        }
        std::fs::write(file(data, &self.id), serde_json::to_vec(self).unwrap()).map_err(|e| e.to_string())
    }
}

fn arguments(url: &str, screen: Option<Screen>) -> Vec<String> {
    let mut args = vec![format!("--app={url}")];
    if let Some(s) = screen {
        args.push(format!("--window-position={},{}", s.left, s.top));
        args.push(format!("--window-size={},{}", s.width, s.height));
    }
    args
}

fn browsers() -> Vec<PathBuf> {
    if cfg!(windows) {
        let mut places = vec![];
        for name in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(root) = std::env::var_os(name) {
                for path in [
                    "Google/Chrome/Application/chrome.exe",
                    "Microsoft/Edge/Application/msedge.exe",
                    "Chromium/Application/chrome.exe",
                ] {
                    places.push(Path::new(&root).join(path));
                }
            }
        }
        places
    } else if cfg!(target_os = "macos") {
        ["Google Chrome", "Microsoft Edge", "Chromium"]
            .map(|n| PathBuf::from(format!("/Applications/{n}.app/Contents/MacOS/{n}")))
            .into()
    } else {
        ["google-chrome", "chromium", "chromium-browser", "microsoft-edge"].map(PathBuf::from).into()
    }
}

pub fn open(data: &Path, base: &str, id: &str) {
    #[cfg(windows)]
    match crate::webview::start(data, base, id) {
        Ok(()) => return,
        Err(why) => println!("The board opens in a browser instead of a window of its own: {why}."),
    }
    let screen = std::fs::read(file(data, id)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let args = arguments(&format!("{base}/?app=1#/board/{id}"), screen);
    for browser in browsers() {
        if Command::new(browser).args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok() {
            return;
        }
    }
    super::run::browse(&format!("{base}/#/board/{id}"));
}

/// What opens a board from anywhere on this machine, with {id} where the board's id belongs. It names the data folder,
/// since that leads to the server that runs on it, whatever its port. None when a path cannot be written as text.
pub fn command(data: &Path, url: &str, port: u16) -> Option<String> {
    if let Ok(system) = std::env::var("PRAETORIUM_CONTAINER") {
        return Some(from_outside(&system, url, port));
    }
    // Without a separator at the end, which would hide the quote behind it on Windows.
    let data: PathBuf = std::path::absolute(data).ok()?.components().collect();
    Some(line(std::env::current_exe().ok()?.to_str()?, data.to_str()?))
}

fn line(program: &str, data: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "_-.:".contains(c) || std::path::is_separator(c);
    if program.chars().chain(data.chars()).all(plain) {
        return format!("{program} --data {data} board {{id}}");
    }
    if cfg!(windows) {
        // PowerShell takes a quoted first word for a text, and cmd and the Run box need the quotes. All three start this.
        let quoted = |word: &str| {
            let word: String =
                word.chars().flat_map(|c| std::iter::repeat_n(c, if "'‘’‚‛".contains(c) { 2 } else { 1 })).collect();
            format!("'{word}'")
        };
        format!("powershell -NoProfile -c \"& {} --data {} board\" {{id}}", quoted(program), quoted(data))
    } else {
        let quoted = |word: &str| format!("'{}'", word.replace('\'', r"'\''"));
        format!("{} --data {} board {{id}}", quoted(program), quoted(data))
    }
}

/// A container doesn't know what is installed outside. On Windows the board gets its own window when Praetorium is installed
/// there too, and everywhere else one of the machine's browser.
fn from_outside(system: &str, url: &str, port: u16) -> String {
    let line = match system {
        // No $ in it: PowerShell, when it is given this line, would put something else there.
        "windows" => {
            r#"powershell -NoProfile -c "if (Test-Path ~\.praetorium\praetorium.exe) {~\.praetorium\praetorium --port PORT board {id}} else {start msedge '--app=URL/?app=1#/board/{id}'}""#
        }
        "macos" => {
            r#"sh -c 'for b in "Google Chrome" "Microsoft Edge" Chromium; do open -na "$b" --args --app="URL/?app=1#/board/$0" && exit; done; open "URL/#/board/$0"' {id}"#
        }
        _ => {
            r#"sh -c 'for b in google-chrome chromium chromium-browser microsoft-edge; do command -v $b >/dev/null && exec $b --app="URL/?app=1#/board/$0"; done; exec xdg-open "URL/#/board/$0"' {id}"#
        }
    };
    line.replace("URL", url).replace("PORT", &port.to_string())
}

#[test]
fn a_command_is_quoted_only_where_it_must_be() {
    let [plain, blank, data] = if cfg!(windows) {
        [r"C:\Tools\praetorium.exe", r"C:\It's a tool\praetorium.exe", r"D:\My data"]
    } else {
        ["/opt/praetorium", "/opt/it's a tool/praetorium", "/srv/my data"]
    };
    assert_eq!(line(plain, plain), format!("{plain} --data {plain} board {{id}}"));
    let quoted = if cfg!(windows) {
        r#"powershell -NoProfile -c "& 'C:\It''s a tool\praetorium.exe' --data 'D:\My data' board" {id}"#
    } else {
        r"'/opt/it'\''s a tool/praetorium' --data '/srv/my data' board {id}"
    };
    assert_eq!(line(blank, data), quoted);
    let outside = from_outside("windows", "http://127.0.0.1:8790", 8790);
    assert!(outside.contains(" --port 8790 board {id}} else {start msedge '--app=http://127.0.0.1:8790/?app=1#/board/{id}'}"));
    assert!(!outside.contains('$'), "{outside}");
}

#[test]
fn the_app_address_and_its_last_screen() {
    let url = "http://127.0.0.1:9012/?app=1#/board/ab";
    let screen = Screen { id: "ab".into(), left: -1080, top: 0, width: 1080, height: 1920 };
    assert_eq!(arguments(url, None), ["--app=http://127.0.0.1:9012/?app=1#/board/ab"]);
    let args = arguments(url, Some(screen));
    println!("{}", args.join(" "));
    assert_eq!(args, ["--app=http://127.0.0.1:9012/?app=1#/board/ab", "--window-position=-1080,0", "--window-size=1080,1920"]);
}
