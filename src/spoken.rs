//! What a word in a text from a chat may stand for: a commit, an agent, a file or a function. The page finds the words by
//! their form; here they are looked for where such things really are.

use crate::index::Index;
use crate::office::Office;
use crate::scan;
use crate::tools::forma::{self, Part};
use crate::tools::{Refusal, Tool, Tools, pensum};
use rusqlite::Result as Read;
use serde::Serialize;
use serde_json::json;
use std::path::{Path, PathBuf};

/// So many places are told for one word, and that there are more.
const MOST: usize = 12;
/// Files above this size are data, whatever they are called.
const LARGEST: u64 = 8 << 20;

/// The items that name a commit: first those that were completed with it, by its whole hash.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Commit {
    pub id: String,
    /// The whole hash, when the item was completed with this commit; without it only a text of the item names it.
    pub hash: Option<String>,
}

pub fn commit(tools: &Tools, projects: &[String], hash: &str) -> Result<Vec<Commit>, Refusal> {
    if hash.len() < 7 || hash.len() > 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(Vec::new());
    }
    let ask = |project: &String| {
        tools
            .ask(Tool::Pensum, "find", json!({"questions": [hash], "project": project, "limit": 8}))
            .map(|text| named(&text, hash))
    };
    let answers: Vec<_> = std::thread::scope(|scope| {
        let asked: Vec<_> = projects.iter().map(|project| scope.spawn(move || ask(project))).collect();
        asked.into_iter().filter_map(|one| one.join().ok()).collect()
    });
    let mut found = Vec::new();
    for answer in answers {
        found.extend(answer?);
    }
    found.sort_by_key(|commit: &Commit| commit.hash.is_none());
    Ok(found)
}

/// Pensum finds by meaning too, so only the lines count in which the hash itself stands. The commits of an item come as
/// nothing but whole hashes, a mention as a piece of the text around it.
fn named(answer: &str, hash: &str) -> Vec<Commit> {
    let lines = answer.lines().filter_map(|line| Some((pensum::listed(line)?.id, line.rsplit_once(" | ")?.1)));
    lines
        .filter(|(_, text)| words(text).any(|word| word.starts_with(hash) || (word.len() >= 7 && hash.starts_with(word))))
        .map(|(id, text)| {
            let all = text.split_whitespace().all(|word| word.len() == 40 && word.bytes().all(|b| b.is_ascii_hexdigit()));
            Commit { id, hash: text.split_whitespace().find(|word| all && word.starts_with(hash)).map(str::to_string) }
        })
        .collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| !word.is_empty())
}

/// The agents of a session's whole id, its first eight signs, or a subagent's own id.
pub fn agents(index: &Index, word: &str) -> Read<Vec<String>> {
    if word.len() < 8 || !word.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'/' | b'_')) {
        return Ok(Vec::new());
    }
    // `_` and `%` mean something to LIKE, and nothing to GLOB.
    index.read(|c| {
        let mut all = c.prepare_cached(
            "SELECT id FROM agent WHERE id = ?1 OR (length(?1) = 8 AND id GLOB ?1 || '-*' AND instr(id, '/') = 0)
             OR (instr(?1, '/') = 0 AND length(?1) > 12 AND id GLOB '*/' || ?1) ORDER BY updated DESC LIMIT 12",
        )?;
        all.query_map([word], |r| r.get(0))?.collect()
    })
}

/// The names that agents have, the last used first. One that is a single plain word is left out: in a sentence it may
/// mean anything.
pub fn names(index: &Index) -> Read<Vec<(String, String)>> {
    index.read(|c| {
        let mut all = c.prepare_cached("SELECT name, id FROM agent WHERE name IS NOT NULL ORDER BY updated DESC")?;
        let named = all.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        named.filter(|one| one.as_ref().map_or(true, |(name, _)| tells(name))).collect()
    })
}

fn tells(name: &str) -> bool {
    let count = name.split_whitespace().count();
    let marked = name.contains('-') && name.bytes().any(|b| b.is_ascii_digit());
    marked || count > 2 || (count == 2 && name.chars().any(char::is_uppercase))
}

/// A place in code or in any other file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    pub path: String,
    pub line: Option<usize>,
    /// The function there.
    pub name: Option<String>,
    /// Whether that is a type.
    pub is_type: bool,
}

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Whether a word may be looked for as a path at all. One that begins with two slashes names another machine, and only to
/// look whether it is there would ask that machine.
fn is_here(path: &str) -> bool {
    let plain = path.replace('\\', "/");
    !plain.starts_with("//")
        && !plain.split('/').any(|part| part == "..")
        && !plain.contains(['*', '?', '[', ']', '{', '}', '!', '\0'])
}

/// Where a text is to be read: the repositories and working copies it speaks of, and the folders it names.
struct About {
    /// Where forma may search recursively.
    roots: Vec<PathBuf>,
    /// Where to try a path as written.
    folders: Vec<PathBuf>,
}

/// Made from what a text names beside the word itself, one on each line: projects, items and paths of folders. Work on
/// an item is often done in a copy called like it, a project's repository has its name and lies where the others do.
/// Without any of these it is the repositories in which agents worked last.
fn about(user: &Path, known: Vec<PathBuf>, worked: &[PathBuf], named: &str) -> About {
    let named: Vec<&str> = named.lines().map(str::trim).filter(|word| !word.is_empty() && is_here(word)).collect();
    let (paths, names): (Vec<&str>, Vec<&str>) = named.into_iter().partition(|word| word.contains(['/', '\\']));
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut add = |root: PathBuf| {
        if root.is_dir() && !roots.iter().any(|other| slashed(other).eq_ignore_ascii_case(&slashed(&root))) {
            roots.push(root);
        }
    };
    let called = |path: &Path, name: &str| path.file_name().is_some_and(|own| own.to_string_lossy().eq_ignore_ascii_case(name));
    for name in &names {
        worked
            .iter()
            .filter_map(|folder| folder.ancestors().find(|path| called(path, name)))
            .take(1)
            .for_each(|copy| add(copy.into()));
        known.iter().filter(|root| called(root, name)).for_each(|root| add(root.clone()));
        let beside = known.iter().filter_map(|root| Some(root.parent()?.join(name)));
        beside.filter(|root| root.join(".git").exists()).take(1).for_each(&mut add);
    }
    paths.iter().map(Path::new).filter(|path| path.is_absolute()).filter_map(scan::root_of).for_each(&mut add);
    let near = if roots.is_empty() { &known[..known.len().min(3)] } else { &roots };
    let whole = |path: &&str| {
        if Path::new(path).is_absolute() { vec![PathBuf::from(path)] } else { near.iter().map(|root| root.join(path)).collect() }
    };
    let mut folders: Vec<_> = paths.iter().flat_map(whole).filter(|folder| folder.is_dir()).collect();
    folders.extend_from_slice(near);
    // A working folder may hold many projects. Only search through it if the text names it or it is a repository.
    let project = |root: &PathBuf| root.parent().is_some() && root != user;
    if roots.is_empty() {
        roots = known.into_iter().filter(project).filter(|root| root.join(".git").exists()).take(3).collect();
    } else {
        roots.retain(project);
    }
    About { roots, folders }
}

/// The files that a word names, and the function at the line. A path is taken as it stands from the folders in which
/// agents worked, and a name alone from the folders that the message names; else forma looks for the end of the path.
pub fn files(office: &Office, word: &str, line: Option<usize>, named: &str) -> Result<Vec<Place>, Refusal> {
    if !is_here(word) {
        return Ok(Vec::new());
    }
    let word = word.replace('\\', "/");
    let word = word.trim_start_matches("./");
    let direct = if let Some(below) = word.strip_prefix("~/") {
        Some(office.user.join(below))
    } else {
        Path::new(word).is_absolute().then(|| PathBuf::from(word))
    };
    let found: Vec<PathBuf> = match direct {
        Some(file) => Some(file).filter(|file| file.is_file()).into_iter().collect(),
        None => {
            let worked = folders(&office.index);
            let about = about(&office.user, office.roots(), &worked, named);
            // A name alone, such as readme.md, many folders have.
            let near = about.folders.into_iter().chain(if word.contains('/') { worked } else { Vec::new() });
            match near.map(|folder| folder.join(word)).find(|file| file.is_file()) {
                Some(file) => vec![file],
                None if word.rsplit('/').next().is_some_and(|name| name.contains('.')) => {
                    ending(&office.tools, &about.roots, word)?
                }
                None => Vec::new(),
            }
        }
    };
    let is_one = found.len() == 1;
    let place = |file: PathBuf| {
        let name = line.filter(|_| is_one).and_then(|line| function_at(&office.tools, &file, line));
        Place { path: slashed(&file), line, name, is_type: false }
    };
    Ok(found.into_iter().take(MOST + 1).map(place).collect())
}

/// The folders in which agents worked, the last used first.
fn folders(index: &Index) -> Vec<PathBuf> {
    let read = index.read(|c| {
        let mut all =
            c.prepare_cached("SELECT cwd FROM agent WHERE cwd IS NOT NULL GROUP BY cwd ORDER BY max(updated) DESC LIMIT 200")?;
        all.query_map([], |r| r.get::<_, String>(0))?.collect::<Read<Vec<_>>>()
    });
    read.unwrap_or_default().into_iter().filter(|folder| is_here(folder)).map(PathBuf::from).collect()
}

fn texts(roots: &[PathBuf]) -> Vec<String> {
    roots.iter().map(|root| slashed(root)).collect()
}

/// The files whose path ends so.
fn ending(tools: &Tools, roots: &[PathBuf], word: &str) -> Result<Vec<PathBuf>, Refusal> {
    if roots.is_empty() {
        return Ok(Vec::new());
    }
    let arguments =
        json!({"pattern": "^", "path": texts(roots), "glob": [format!("**/{word}")], "output_mode": "files_with_matches"});
    let answer = tools.ask(Tool::Forma, "grep", arguments)?;
    // A repository that lies within one is another one, and in a working copy a file is the same as in the repository.
    let root = |file: &Path| roots.iter().filter(|root| file.starts_with(root)).max_by_key(|root| root.components().count());
    let mut found: Vec<PathBuf> = Vec::new();
    for file in listed(&answer, word).into_iter().take(MOST * 4) {
        let own = root(&file);
        if own.is_some_and(|root| scan::root_of(&file) != scan::root_of(root)) {
            continue;
        }
        let below = own.and_then(|root| file.strip_prefix(root).ok());
        if below.is_none() || !found.iter().any(|other| root(other).and_then(|root| other.strip_prefix(root).ok()) == below) {
            found.push(file);
        }
    }
    Ok(found)
}

/// `226 hits in 2 files, from C:/harbour`, then `src/a.rs:79` for each.
fn listed(answer: &str, word: &str) -> Vec<PathBuf> {
    let mut lines = answer.lines();
    let Some((_, base)) = lines.next().and_then(|line| line.split_once(", from ")) else { return Vec::new() };
    let base = Path::new(base.trim());
    let paths = lines.filter_map(|line| line.rsplit_once(':')).filter(|(_, n)| n.trim().parse::<usize>().is_ok());
    // When there is one file alone, the folder may be told as the file itself.
    paths
        .map(|(path, _)| if base.is_file() { base.to_path_buf() } else { base.join(path) })
        .filter(|path| slashed(path).ends_with(word))
        .collect()
}

fn text(file: &Path) -> Option<String> {
    let about = std::fs::metadata(file).ok()?;
    if about.len() > LARGEST {
        return None;
    }
    let bytes = std::fs::read(file).ok()?;
    (!bytes[..bytes.len().min(4096)].contains(&0)).then(|| String::from_utf8_lossy(&bytes).into_owned())
}

/// Forma tells the function of each hit, so the line itself is what is searched for.
fn function_at(tools: &Tools, file: &Path, line: usize) -> Option<String> {
    let text = text(file)?;
    let own = text.lines().nth(line.checked_sub(1)?)?.trim();
    if own.is_empty() {
        return None;
    }
    let signs = r"\.+*?()|[]{}^$";
    let pattern: String = own.chars().flat_map(|c| signs.contains(c).then_some('\\').into_iter().chain([c])).collect();
    let answer = tools.ask(Tool::Forma, "grep", json!({"pattern": pattern, "path": [slashed(file)], "head_limit": 2000})).ok()?;
    let parts = forma::found(&answer).files.into_iter().flat_map(|file| file.parts);
    parts.filter(|part| (part.from..=part.to).contains(&line)).filter_map(|part| part.name).next()
}

/// The full name of a function, with one sign between its parts whatever the language takes. A constructor is its type.
fn full(name: &str) -> String {
    let name = name.replace("::", ".");
    match name.rsplit_once('.') {
        Some((of, last)) if of.rsplit('.').next() == Some(last) => of.to_string(),
        _ => name,
    }
}

/// A name and the places that have it.
pub type Named = (String, Vec<Place>);

/// Where the functions and types of these names stand, for each name that is found.
pub fn functions(office: &Office, names: &[&str], named: &str) -> Result<Vec<Named>, Refusal> {
    let roots = texts(&about(&office.user, office.roots(), &folders(&office.index), named).roots);
    let is_name = |name: &&str| {
        let last = last(name);
        !last.is_empty() && name.len() < 120 && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '.'))
    };
    let names: Vec<&str> = names.iter().copied().filter(is_name).take(MOST).collect();
    if roots.is_empty() || names.is_empty() {
        return Ok(Vec::new());
    }
    let (mut found, is_whole) = defined(&office.tools, &roots, &names)?;
    // Forma cuts a long answer short. Then each name is asked for alone, so that a common one does not hide the others.
    if !is_whole && names.len() > 1 {
        found.clear();
        for name in &names {
            found.extend(defined(&office.tools, &roots, &[name])?.0);
        }
    }
    found.retain(|(_, places)| !places.is_empty());
    Ok(found)
}

fn last(name: &str) -> &str {
    name.rsplit([':', '.']).next().unwrap_or_default()
}

/// The places of each name, and whether forma told all it had.
fn defined(tools: &Tools, roots: &[String], names: &[&str]) -> Result<(Vec<Named>, bool), Refusal> {
    let any = names.iter().map(|name| last(name)).collect::<Vec<_>>().join("|");
    // What a definition looks like in most languages. Some calls look so too; forma says of each hit what it stands in.
    let pattern = format!(
        r"\b(?:{any})\s*(?:<[^<>()]*>)?\s*\([^;]*$|\b(?:class|struct|enum|union|trait|interface|record|type|concept|def|fn|func|function)\s+(?:\w+\s+)?(?:{any})\b|\b(?:{any})\s*[:=]\s*(?:async\s*)?(?:function\b|\()"
    );
    let answer = tools.ask(Tool::Forma, "grep", json!({"pattern": pattern, "path": roots, "head_limit": 4000}))?;
    let counts = |line: &str| line.ends_with(" files") || line.ends_with(" file");
    let is_whole = !answer.lines().skip(1).any(|line| counts(line) && line.contains(" hit"));
    let found = forma::found(&answer);
    let base = Path::new(&found.base);
    let whole = |path: &str| slashed(&if base.is_file() { base.to_path_buf() } else { base.join(path) });
    let parts: Vec<(String, &Part)> =
        found.files.iter().flat_map(|file| file.parts.iter().map(|part| (whole(&file.path), part))).collect();
    Ok((names.iter().map(|name| (name.to_string(), those(&parts, name))).collect(), is_whole))
}

/// Of all parts those that have the name. A declaration and what it declares are one thing: the longer one counts.
fn those(parts: &[(String, &Part)], name: &str) -> Vec<Place> {
    let wanted = full(name);
    let (of, last) = wanted.rsplit_once('.').unwrap_or(("", &wanted));
    // Forma tells the type that a function belongs to and leaves out the namespace, which is written small. The files of
    // one mostly have its name.
    let space = of.rsplit('.').next().filter(|of| name.contains("::") && !of.is_empty() && !of.contains(char::is_uppercase));
    let mut found: Vec<(String, &str, &Part)> = Vec::new();
    for (path, part) in parts {
        let Some(own) = part.name.as_deref().map(full) else { continue };
        if own != wanted
            && !own.ends_with(&format!(".{wanted}"))
            && !(own == last && space.is_some_and(|space| path.contains(space)))
        {
            continue;
        }
        match found.iter_mut().find(|(other, ..)| *other == own) {
            Some(same) if part.to - part.from > same.2.to - same.2.from => *same = (own, path, part),
            Some(_) => {}
            None => found.push((own, path, part)),
        }
    }
    const TYPES: [&str; 9] = ["class", "struct", "enum", "union", "trait", "interface", "record", "type", "concept"];
    let place = |(_, path, part): &(String, &str, &Part)| {
        let first = part.lines.iter().find(|line| line.number == part.from).map_or("", |line| &line.text);
        let is_type = first.split(|c: char| !c.is_alphanumeric()).any(|word| TYPES.contains(&word)) && !first.contains('(');
        Place { path: path.to_string(), line: Some(part.from), name: part.name.clone(), is_type }
    };
    found.iter().take(MOST + 1).map(place).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0a1b2c3d4e5f60718293a4b5c6d7e8f901234567";

    #[test]
    fn a_commit_belongs_to_the_item_that_was_completed_with_it() {
        let answer = format!(
            "## 1. 0a1b2c3\np-aaaaa task, completed, P1: Paint the pier | {HASH} 1111111111111111111111111111111111111111\n\
             p-bbbbb task, open, P1: Sell | claimed by codex/m/1 since 2026-01-01 10:00Z | ...it goes wrong since 0a1b2c3d, on Sundays...\n\
             p-ccccc task, open, P2: Something that sounds alike | waits for p-aaaaa"
        );
        let own = Commit { id: "p-aaaaa".into(), hash: Some(HASH.into()) };
        assert_eq!(named(&answer, "0a1b2c3"), [own, Commit { id: "p-bbbbb".into(), hash: None }]);
        assert_eq!(named(&answer, "1111112"), []);
    }

    #[test]
    fn a_recent_folder_is_not_a_repository_to_search_through() {
        let user = std::env::temp_dir().join(format!("spoken-{}", std::process::id()));
        let plain = user.join("plain");
        let project = user.join("pier");
        std::fs::create_dir_all(&plain).unwrap();
        std::fs::create_dir_all(user.join(".git")).unwrap();
        std::fs::create_dir_all(project.join(".git")).unwrap();
        let drive = user.ancestors().last().unwrap().to_path_buf();
        let known = vec![plain.clone(), user.clone(), drive, project.clone()];
        let recent = about(&user, known.clone(), &[], "");
        let named = about(&user, known, &[], "plain");
        std::fs::remove_dir(project.join(".git")).unwrap();
        std::fs::remove_dir(&project).unwrap();
        std::fs::remove_dir(&plain).unwrap();
        std::fs::remove_dir(user.join(".git")).unwrap();
        std::fs::remove_dir(user).unwrap();
        assert_eq!(recent.roots.len(), 1);
        assert_eq!(recent.roots, [project]);
        assert!(recent.folders.contains(&plain));
        assert_eq!(named.roots, [plain]);
    }

    #[test]
    fn no_path_leads_to_another_machine_or_out_of_a_folder() {
        for path in ["//pier/share/x.rs", "\\\\pier\\share\\x.rs", "\\/pier/x.rs", "../x.rs", "src/../../x.rs", "src/*.rs"] {
            assert!(!is_here(path), "{path}");
        }
        assert!(is_here("src/tickets.rs") && is_here("C:\\harbour\\src\\tickets.rs") && is_here("a..b.rs"));
    }

    #[test]
    fn a_name_that_may_mean_anything_is_none() {
        assert!(tells("Rule reader") && tells("p-5tb8e-2f") && tells("look at the pier"));
        assert!(!tells("Turner") && !tells("the pier") && !tells("well-known"));
    }

    #[test]
    fn a_declaration_and_its_function_are_one() {
        let part = |name: &str, from, to| Part { name: Some(name.into()), from, to, ..Default::default() };
        let all = [part("Ticket::price", 4, 4), part("Ticket::price", 20, 31), part("Fare::price", 7, 9), part("sell", 1, 90)];
        let parts: Vec<(String, &Part)> = all.iter().map(|part| (format!("src/{}.rs", part.from), part)).collect();
        let found = |name: &str| those(&parts, name).into_iter().map(|place| place.path).collect::<Vec<_>>();
        assert_eq!(found("price"), ["src/20.rs", "src/7.rs"]);
        assert_eq!(found("Ticket.price"), ["src/20.rs"]);
        let own = [part("Boat", 3, 40), part("Boat::Boat", 5, 6), part("Boat::~Boat", 8, 9)];
        let parts: Vec<(String, &Part)> = own.iter().map(|part| (String::new(), part)).collect();
        assert_eq!(those(&parts, "Boat").iter().map(|place| place.line).collect::<Vec<_>>(), [Some(3)]);
        assert_eq!(found("src::sell"), ["src/1.rs"], "a namespace");
        assert!(found("pier::sell").is_empty() && found("src.sell").is_empty(), "another one, and what may be a file");
        assert!(found("Boat::price").is_empty() && found("rice").is_empty());
    }
}
