//! What forma's answers say: hits, each in its file and function, and below a function what forma knows of it.

use super::{Refusal, Tool, Tools};
use serde::Serialize;
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Found {
    /// How much was found, and what was not read.
    pub notes: Vec<String>,
    /// The folder that the paths below start from.
    pub base: String,
    pub files: Vec<File>,
    /// What had no room in the answer, in forma's words.
    pub rest: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct File {
    pub path: String,
    pub parts: Vec<Part>,
}

/// A function, a type, a heading: what a hit is in.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Part {
    pub name: Option<String>,
    pub from: usize,
    pub to: usize,
    pub lines: Vec<Line>,
    pub told: Vec<Told>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub number: usize,
    pub hit: bool,
    pub text: String,
}

/// One thing that forma says of a function, in its own words, such as `called by 2, 1 in tests`. Where it says nothing,
/// nothing is known.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Told {
    pub says: String,
    pub sites: Vec<Site>,
    /// What else stands below it.
    pub more: Vec<String>,
}

/// A function that is named there, with its place.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Site {
    /// From the folder of the project. Empty: the file of the function that is spoken of.
    pub path: String,
    pub from: usize,
    pub to: usize,
    pub name: String,
    /// The lines from which it calls, or a file and its lines.
    pub at: Option<String>,
    /// How it is meant, as in `(or what overrides it: ...)`.
    pub how: Option<String>,
}

/// Searches by the syntax of a language. Forma takes that as a command written for a shell, and runs none.
pub fn by_syntax(tools: &Tools, pattern: &str, lang: &str, globs: &[&str], path: &str) -> Result<String, Refusal> {
    let quoted = |word: &str| format!("'{}'", word.replace('\'', r"'\''"));
    let globs: String = globs.iter().map(|glob| format!(" --globs {}", quoted(glob))).collect();
    let command = format!("ast-grep -p {} -l {}{globs} {}", quoted(pattern), quoted(lang), quoted(path));
    let answer = tools.ask(Tool::Forma, "searches", json!({"commands": [command], "path": path})).map_err(needs_searches)?;
    match answer.lines().find_map(|line| line.strip_prefix("Not searched: ")) {
        Some(why) => Err(Refusal::Said(why.into())),
        None => Ok(answer),
    }
}

/// A forma from before it had this tool says so in words for an agent.
fn needs_searches(why: Refusal) -> Refusal {
    match why {
        Refusal::Said(why) if why.contains("no tool 'searches'") => Refusal::Said(
            "This forma is too old for a search by syntax: praetorium needs one from 28 December 2026 or later. A search for text works.".into(),
        ),
        why => why,
    }
}

pub fn found(answer: &str) -> Found {
    let mut found = Found::default();
    let lines: Vec<&str> = answer.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        // The command that was asked for stands above its answer.
        if line.trim().is_empty() || (at == 0 && line.starts_with("$ ")) {
            continue;
        }
        if !found.rest.is_empty() || line.starts_with("Not shown: ") {
            found.rest.push(line.trim().into());
            continue;
        }
        if let (true, Some((what, base))) = (found.base.is_empty(), line.split_once(", from ")) {
            found.base = base.trim().into();
            found.notes.push(what.into());
            continue;
        }
        if names_file(&lines, at) {
            found.files.push(File { path: line.to_string(), parts: Vec::new() });
            continue;
        }
        let Some(parts) = found.files.last_mut().map(|file| &mut file.parts) else {
            found.notes.push(line.trim().into());
            continue;
        };
        if let Some(part) = line.strip_prefix(" in ").and_then(part) {
            parts.push(part);
            continue;
        }
        if parts.is_empty() || *line == " outside" {
            parts.push(Part::default());
        }
        let part = parts.last_mut().unwrap();
        if let Some(code) = code(line) {
            part.lines.push(code);
        } else if !line.starts_with(' ') {
            part.told.extend(told(line));
        } else if let Some(told) = part.told.last_mut() {
            let (sites, more) = sites(&line[1..]);
            told.sites.extend(sites);
            told.more.extend(more);
        } else if *line != " outside" {
            part.told.push(Told { says: line.trim().into(), ..Told::default() });
        }
    }
    found
}

/// `12:text` for a hit, `12-text` for a line beside it.
fn code(line: &str) -> Option<Line> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let mark = *line.as_bytes().get(digits)?;
    let number = line[..digits].parse().ok()?;
    matches!(mark, b':' | b'-').then(|| Line { number, hit: mark == b':', text: line[digits + 1..].into() })
}

/// `name 12-30`
fn part(rest: &str) -> Option<Part> {
    let (name, range) = rest.rsplit_once(' ')?;
    let (from, to) = span(range)?;
    Some(Part { name: Some(name.into()), from, to, ..Default::default() })
}

fn span(range: &str) -> Option<(usize, usize)> {
    let (from, to) = range.split_once('-')?;
    Some((from.parse().ok()?, to.parse().ok()?))
}

/// How a line begins that says something of a function and is no file.
const SAYS: [&str; 10] = [
    "called by ",
    "calls ",
    "referenced by ",
    "references ",
    "built ",
    "named in ",
    "named nowhere",
    "a change reaches ",
    "by name",
    "uses by name",
];

/// A line without a blank before it names a file when a function or a line of code comes next.
fn names_file(lines: &[&str], at: usize) -> bool {
    let (line, next) = (lines[at], lines.get(at + 1).copied().unwrap_or_default());
    let says =
        line.starts_with(' ') || line.contains(": ") || line.ends_with(':') || SAYS.iter().any(|one| line.starts_with(one));
    !line.is_empty()
        && !says
        && code(line).is_none()
        && (next.starts_with(" in ") || next == " no text, but it has a hit" || code(next).is_some())
}

/// `called by 2, 1 in tests:` with the functions below it, or all in one line, as
/// `called by 3: line 9-12 sell @11; src/a.rs:5-7 back @6; referenced by 1: src/b.rs:2-4 open @3`.
fn told(line: &str) -> Vec<Told> {
    let short = |line: &str| {
        let (says, rest) = line.split_once(": ")?;
        let counts = says.strip_prefix("called by ").or(says.strip_prefix("referenced by "))?;
        counts.starts_with(|c: char| c.is_ascii_digit()).then(|| (says.to_string(), rest.to_string()))
    };
    if short(line).is_none() {
        return vec![Told { says: line.trim().trim_end_matches(':').into(), ..Told::default() }];
    }
    let mut all: Vec<Told> = Vec::new();
    for one in line.split("; ") {
        let begins = short(one);
        let rest = begins.as_ref().map_or(one, |(_, rest)| rest);
        let (found, more) = sites(rest);
        if let Some((says, _)) = begins {
            all.push(Told { says, ..Told::default() });
        }
        let last = all.last_mut().unwrap();
        last.sites.extend(found);
        last.more.extend(more);
    }
    all
}

/// The functions of one file: `src/a.rs:12-30 sell @20,24, 40-44 back @src/b.rs:7`, or `line 12-30 sell @20` in the same
/// file. What names no function, as `src/a.rs:7 outside any function`, comes back as it is written.
fn sites(line: &str) -> (Vec<Site>, Vec<String>) {
    let mut ones: Vec<String> = Vec::new();
    for one in line.split(", ") {
        // A name can have a comma of its own, and so has what is said in brackets.
        let is_open = ones.last().is_some_and(|before| before.matches('(').count() > before.matches(')').count());
        let place = one.split_once(' ').map_or(one, |(place, _)| place);
        let begins = ones.is_empty() || (!is_open && place.starts_with(|c: char| c.is_ascii_digit()) && place.len() < one.len());
        match ones.last_mut() {
            Some(before) if !begins => *before += &format!(", {one}"),
            _ => ones.push(one.into()),
        }
    }
    let own = ones[0].strip_prefix("line ").map(str::to_string);
    let mut path = None;
    if let Some(own) = own {
        ones[0] = own;
        path = Some(String::new());
    } else if let Some((file, rest)) = ones[0]
        .split_once(' ')
        .and_then(|(place, _)| place.rsplit_once(':'))
        .map(|(file, _)| (file.to_string(), ones[0][file.len() + 1..].to_string()))
    {
        ones[0] = rest;
        path = Some(file);
    }
    let Some(path) = path else { return (Vec::new(), vec![line.into()]) };
    let (mut found, mut more) = (Vec::new(), Vec::new());
    for one in ones {
        let Some((Some((from, to)), name)) = one.split_once(' ').map(|(place, name)| (span(place), name)) else {
            // "not settled: ..." has a colon as well.
            more.push(if one.starts_with(|c: char| c.is_ascii_digit()) && !path.is_empty() {
                format!("{path}:{one}")
            } else {
                one
            });
            continue;
        };
        let (name, how) = match name.find(" (") {
            Some(at) => (&name[..at], Some(name[at + 1..].to_string())),
            None => (name, None),
        };
        let (name, at) = name.split_once(" @").map_or((name, None), |(name, at)| (name, Some(at.to_string())));
        found.push(Site { path: path.clone(), from, to, name: name.into(), at, how });
    }
    if found.is_empty() { (found, vec![line.into()]) } else { (found, more) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of<'a>(found: &'a Found, name: &str) -> &'a Part {
        found.files.iter().flat_map(|file| &file.parts).find(|part| part.name.as_deref() == Some(name)).unwrap()
    }
    /// All that is told of a function: each line of forma's, and each function in it with its place.
    fn read(part: &Part) -> Vec<String> {
        let site = |site: &Site| {
            let at = site.at.as_ref().map(|at| format!(" at {at}")).unwrap_or_default();
            let how = site.how.as_ref().map(|how| format!(" {how}")).unwrap_or_default();
            format!("  {} | {}-{} | {}{at}{how}", site.path, site.from, site.to, site.name)
        };
        let all = part.told.iter();
        all.flat_map(|told| [vec![told.says.clone()], told.sites.iter().map(site).collect(), told.more.clone()].concat())
            .collect()
    }

    // The answers are forma's own, of 28 December 2026, with the names of the harbour in them.
    #[test]
    fn a_whole_function_has_its_callers_and_its_calls() {
        let found = found(
            "2 hits in 2 files, from C:/harbour\n\
             src/tickets.rs\n in Fare::price 4-7\n3-/// Cents.\n4:pub fn price() -> u32 {\n5-    900\n6-\n7-}\n\
             called by 5, 2 in tests:\n src/refunds.rs:3-6 refunds::give_back @5\n \
             src/tickets.rs:20-22 tickets::sell @21,22, 30-31 Pier<Boat, Car>::made @src/made.rs:7, 40 outside any function\n \
             tests/fares.rs:9-12 fares::adults @10 (as it last compiled)\ncalls 2:\n \
             src/fares.rs:3-4 Fares::adult (or what overrides it: src/a.rs:1-2 Boat::adult, src/b.rs:5-6 Car::adult), 8-9 Fares::child\n \
             not settled: line 5 calls through Clone::clone; it can hold src/a.rs:27-27 Pier::clone, src/b.rs:4-5 Boat::clone\n \
             and 3 destructors, members the compiler makes or parts of coroutines\n\
             a change reaches 9 functions: src 4, src/pier 3, tests 2\n\
             not seen: price also stands in lines this build leaves out: src/old.rs:4,9\n \
             in cents 9-9\n9-fn cents() {}\ncalled by nothing the compiler sees\nREADME.md\n in Fares 1-9\n4:The price\n",
        );
        assert_eq!((found.base.as_str(), &found.notes[..]), ("C:/harbour", &["2 hits in 2 files".to_string()][..]));
        assert_eq!(found.files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["src/tickets.rs", "README.md"]);
        let price = of(&found, "Fare::price");
        assert_eq!((price.from, price.to, price.lines.len(), price.lines[1].hit), (4, 7, 5, true));
        assert_eq!(
            read(price),
            [
                "called by 5, 2 in tests",
                "  src/refunds.rs | 3-6 | refunds::give_back at 5",
                "  src/tickets.rs | 20-22 | tickets::sell at 21,22",
                "  src/tickets.rs | 30-31 | Pier<Boat, Car>::made at src/made.rs:7",
                "  tests/fares.rs | 9-12 | fares::adults at 10 (as it last compiled)",
                "src/tickets.rs:40 outside any function",
                "calls 2",
                "  src/fares.rs | 3-4 | Fares::adult (or what overrides it: src/a.rs:1-2 Boat::adult, src/b.rs:5-6 Car::adult)",
                "  src/fares.rs | 8-9 | Fares::child",
                "not settled: line 5 calls through Clone::clone; it can hold src/a.rs:27-27 Pier::clone, src/b.rs:4-5 Boat::clone",
                "and 3 destructors, members the compiler makes or parts of coroutines",
                "a change reaches 9 functions: src 4, src/pier 3, tests 2",
                "not seen: price also stands in lines this build leaves out: src/old.rs:4,9",
            ]
        );
        assert_eq!(read(of(&found, "cents")), ["called by nothing the compiler sees"]);
        assert!(of(&found, "Fares").told.is_empty(), "nothing is known of it, and that is no zero");
    }

    #[test]
    fn a_broad_search_has_its_callers_in_one_line_and_says_what_it_leaves_out() {
        let found = found(
            "246 hits in 4 files, from C:/harbour/src\nids.rs\n1://! The ids of tickets.\n in new_ids 31-41\n\
             called by 3: line 91-97 tests::both @94, 100-111 tests::again @102; store.rs:458-474 Store::sell @464; \
             referenced by 1: pier.rs:2-4 open @3\n searches: sed -n '31,41p' -- 'C:/harbour/src/ids.rs'\n33:    let new = 1;\n \
             outside\n50:// The end.\npier.bin\n no text, but it has a hit\nNot shown: 200 hits in 2 files\nstore.rs:150\ntools.rs:50\n",
        );
        assert_eq!(
            read(of(&found, "new_ids")),
            [
                "called by 3",
                "   | 91-97 | tests::both at 94",
                "   | 100-111 | tests::again at 102",
                "  store.rs | 458-474 | Store::sell at 464",
                "referenced by 1",
                "  pier.rs | 2-4 | open at 3",
                "searches: sed -n '31,41p' -- 'C:/harbour/src/ids.rs'",
            ]
        );
        let parts = &found.files[0].parts;
        assert_eq!(parts.iter().map(|part| part.lines.len()).collect::<Vec<_>>(), [1, 1, 1]);
        assert_eq!(read(&found.files[1].parts[0]), ["no text, but it has a hit"]);
        assert_eq!(found.rest, ["Not shown: 200 hits in 2 files", "store.rs:150", "tools.rs:50"]);
    }

    #[test]
    fn a_type_says_who_builds_it_and_where_its_fields_are_used() {
        let found = found(
            "1 hit in 1 file, from C:/harbour\nsrc/store.rs\n in Ticket 26-28\n26:pub struct Ticket {\n27-    id: u32,\n28-}\n\
             built nowhere the compiler sees\nnamed in 2 functions:\n src/store.rs:39 outside any function, 52-54 Pier<'a>::of @52\n \
             id: written nowhere; read at src/store.rs:242,274, src/tools.rs:283\nuses by name:\n table tickets (id), at src/store.rs:9\n",
        );
        assert_eq!(
            read(of(&found, "Ticket")),
            [
                "built nowhere the compiler sees",
                "named in 2 functions",
                "  src/store.rs | 52-54 | Pier<'a>::of at 52",
                "src/store.rs:39 outside any function",
                "id: written nowhere; read at src/store.rs:242,274, src/tools.rs:283",
                "uses by name",
                "table tickets (id), at src/store.rs:9",
            ]
        );
    }

    #[test]
    fn what_is_not_read_yet_is_said_before_what_is_known() {
        let found = found(
            "1 hit in 1 file, from C:/harbour\nnot read yet: 1 source; what stands here can change with src/pier.rs\nsrc/pier.rs\n in open 4-5\n4:fn open() {\n5-}\n\
             not read yet: 1 source; what stands here can change with src/pier.rs\nwithout that, called by 1:\n src/pier.rs:9-12 pier::sell @10\n",
        );
        let behind = "not read yet: 1 source; what stands here can change with src/pier.rs";
        assert_eq!(found.notes, ["1 hit in 1 file", behind]);
        assert_eq!(read(of(&found, "open")), [behind, "without that, called by 1", "  src/pier.rs | 9-12 | pier::sell at 10"]);
    }

    #[test]
    fn a_search_by_syntax_has_its_command_above_it() {
        let found = found(
            "$ ast-grep -p 'price($A)' -l rust 'C:/harbour'\n1 hit in 1 file, from C:/harbour\na.rs\n in sell 1-3\n2:price(1)\n",
        );
        assert_eq!((found.base.as_str(), &found.notes[..]), ("C:/harbour", &["1 hit in 1 file".to_string()][..]));
        assert_eq!(of(&found, "sell").lines.len(), 1);
    }

    #[test]
    fn a_forma_that_is_too_old_for_syntax_is_said_to_be() {
        let old = Refusal::Said("There is no tool 'searches'. There are grep, ast_grep, check_change".into());
        assert!(needs_searches(old).to_string().starts_with("This forma is too old for a search by syntax"));
        let other = Refusal::Said("There is no folder C:/harbour".into());
        assert_eq!(needs_searches(other.clone()), other);
    }

    #[test]
    fn no_hit_is_a_note() {
        assert_eq!(super::found("No hits in 35 files").notes, ["No hits in 35 files"]);
        assert_eq!(super::found("$ ast-grep -p 'x' -l rust\nNo hits in 35 files\n").notes, ["No hits in 35 files"]);
    }
}
