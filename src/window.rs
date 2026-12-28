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
    let screen = std::fs::read(file(data, id)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let args = arguments(&format!("{base}/?app=1#/board/{id}"), screen);
    for browser in browsers() {
        if Command::new(browser).args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok() {
            return;
        }
    }
    super::run::browse(&format!("{base}/#/board/{id}"));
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
