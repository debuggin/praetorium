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

/// The page about writing plugins shows parts of their settings file, and not of praetorium's.
const PLUGINS: &str = "writing-plugins.md";

#[test]
fn every_part_of_a_plugin_is_one_that_praetorium_reads() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("documented-{}", std::process::id()));
    let example = std::fs::read_to_string(root.join("examples/plugin/plugin.toml")).unwrap().replace("\r\n", "\n");
    let text = &pages()[&root.join("docs").join(PLUGINS)];
    let all = blocks(text, "toml");
    let shown = all[0].lines().find(|line| !example.lines().any(|own| own == *line));
    assert_eq!(shown, None, "the first is taken from the example");
    let folder = |n: usize| data.join("plugins").join(n.to_string());
    for (n, block) in all.iter().enumerate() {
        std::fs::create_dir_all(folder(n)).unwrap();
        let head = if block.starts_with("interface") { "" } else { "interface = 1\nname = 'Part'\n" };
        std::fs::write(folder(n).join("plugin.toml"), format!("{head}{block}")).unwrap();
        std::fs::write(folder(n).join("plugin.js"), "").unwrap();
    }
    let told = praetorium::plugins::Plugins::open(&data, &BTreeMap::new()).told();
    let told = told["all"].as_array().unwrap();
    assert_eq!(told.len(), all.len());
    for one in told {
        assert!(one["wrong"].is_null(), "{}: {}", one["key"], one["wrong"]);
    }
    std::fs::remove_dir_all(data).unwrap();
}

#[test]
fn every_setting_is_one_that_praetorium_reads() {
    let mut read = 0;
    for (page, text) in pages() {
        if page.ends_with(PLUGINS) {
            continue;
        }
        for block in blocks(&text, "toml") {
            let settings: Result<Settings, _> = toml::from_str(block);
            assert!(settings.is_ok(), "{}: {}\n{block}", page.display(), settings.unwrap_err());
            for (name, own) in settings.unwrap().plugins {
                praetorium::plugins::Own::read(&name, &own).unwrap();
            }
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
    assert_eq!(commands, 12);
}
