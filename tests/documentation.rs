//! What the readme and the pages in docs say can be done is held against the program: commands, settings, variables, links.
use praetorium::settings::Settings;
use regex::Regex;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn pages() -> BTreeMap<PathBuf, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let docs = std::fs::read_dir(root.join("docs")).unwrap().map(|entry| entry.unwrap().path());
    let all = docs.filter(|path| path.extension().is_some_and(|end| end == "md")).chain([root.join("README.md")]);
    all.map(|path| (path.clone(), std::fs::read_to_string(path).unwrap().replace("\r\n", "\n"))).collect()
}

/// The blocks of code in one language.
fn blocks<'a>(text: &'a str, language: &str) -> Vec<&'a str> {
    text.split(&format!("```{language}\n")).skip(1).map(|rest| rest.split("```").next().unwrap()).collect()
}

/// A heading as GitHub names it in an address.
fn anchor(heading: &str) -> String {
    let kept = heading.trim_start_matches('#').trim().to_lowercase();
    kept.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).map(|c| if c == ' ' { '-' } else { c }).collect()
}

#[test]
fn every_link_leads_somewhere() {
    let pages = pages();
    let link = Regex::new(r#"\]\(([^)\s]+)\)|(?:href|src|srcset)="([^"]+)""#).unwrap();
    let mut wrong = Vec::new();
    for (page, text) in &pages {
        for found in link.captures_iter(text) {
            let to = found.get(1).or(found.get(2)).unwrap().as_str();
            if to.starts_with("http") {
                continue;
            }
            let (file, part) = to.split_once('#').unwrap_or((to, ""));
            let file = if file.is_empty() { page.clone() } else { page.parent().unwrap().join(file) };
            let Ok(file) = file.canonicalize() else {
                wrong.push(format!("{}: {to}", page.display()));
                continue;
            };
            if !part.is_empty() {
                let text = std::fs::read_to_string(&file).unwrap();
                if !text.lines().any(|line| line.starts_with('#') && anchor(line) == part) {
                    wrong.push(format!("{}: {to}", page.display()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn every_setting_is_one_that_praetorium_reads() {
    let mut read = 0;
    for (page, text) in pages() {
        for block in blocks(&text, "toml") {
            let settings: Result<Settings, _> = toml::from_str(block);
            assert!(settings.is_ok(), "{}: {}\n{block}", page.display(), settings.unwrap_err());
            read += 1;
        }
    }
    assert!(read > 4);
}

#[test]
fn every_command_and_variable_is_there() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let usage = std::fs::read_to_string(root.join("src/main.rs")).unwrap();
    let sources = ["deploy/run.sh", "deploy/build.sh", "src/run.rs", "src/settings.rs"];
    let sources = sources.map(|file| std::fs::read_to_string(root.join(file)).unwrap()).concat();
    let variable = Regex::new(r"PRAETORIUM_[A-Z]+").unwrap();
    let command = Regex::new(r"^(?:~/\.praetorium/|target/release/)?praetorium(?:-before)?( .*)?$").unwrap();
    let mut commands = 0;
    for (page, text) in pages() {
        for line in blocks(&text, "sh").iter().flat_map(|block| block.lines()) {
            let line = line.split('#').next().unwrap().trim();
            let Some(words) = command.captures(line).map(|found| found.get(1).map_or("", |words| words.as_str())) else {
                continue;
            };
            assert!(usage.contains(&format!("praetorium{words}")), "{}: {line}", page.display());
            commands += 1;
        }
        for name in variable.find_iter(&text) {
            assert!(sources.contains(name.as_str()), "{}: {}", page.display(), name.as_str());
        }
    }
    assert_eq!(commands, 9);
}
