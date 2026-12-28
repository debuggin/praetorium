//! What forma's answers say: hits, each in its file and function, with who calls that and what it calls.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Found {
    /// How much was found, and what went wrong or was left out.
    pub notes: Vec<String>,
    /// The folder that the paths below start from.
    pub base: String,
    pub files: Vec<File>,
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
    pub called_by: Vec<Site>,
    pub calls: Vec<Site>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub number: usize,
    pub hit: bool,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Site {
    pub path: String,
    pub line: usize,
    pub name: String,
}

pub fn found(answer: &str) -> Found {
    let mut found = Found::default();
    let mut list = "";
    let lines: Vec<&str> = answer.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        if let Some((_, base)) = line.split_once(", from ").filter(|_| at == 0) {
            found.base = base.trim().into();
            found.notes.push(line.split(", from ").next().unwrap_or(line).into());
            continue;
        }
        let file = found.files.last_mut();
        if let Some(code) = code(line)
            && let Some(file) = file
        {
            list = "";
            if file.parts.is_empty() {
                file.parts.push(Part::default());
            }
            file.parts.last_mut().unwrap().lines.push(code);
        } else if let (Some(part), Some(file)) = (line.strip_prefix(" in ").and_then(part), found.files.last_mut()) {
            list = "";
            file.parts.push(part);
        } else if let (Some(site), false, Some(part)) = (line.strip_prefix(' '), list.is_empty(), last(&mut found)) {
            match (list, by_line(site), by_name(site)) {
                ("called", Some(site), _) => part.called_by.push(site),
                ("calls", _, Some(site)) => part.calls.push(site),
                _ => part.notes.push(line.trim().into()),
            }
        } else if line.starts_with("called by ") {
            list = "called";
        } else if line.starts_with("calls ") {
            list = "calls";
        } else if names_file(&lines, at) {
            list = "";
            found.files.push(File { path: line.to_string(), parts: Vec::new() });
        } else if !line.trim().is_empty() {
            list = "";
            match last(&mut found) {
                Some(part) => part.notes.push(line.trim().into()),
                None => found.notes.push(line.trim().into()),
            }
        }
    }
    found
}

fn last(found: &mut Found) -> Option<&mut Part> {
    found.files.last_mut()?.parts.last_mut()
}

/// `12:text` for a hit, `12-text` for a line beside it.
fn code(line: &str) -> Option<Line> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let mark = *line.as_bytes().get(digits)?;
    let number = line[..digits].parse().ok()?;
    matches!(mark, b':' | b'-').then(|| Line { number, hit: mark == b':', text: line[digits + 1..].into() })
}

/// `name 12-30`, or `name 12-30, called by 2: line 40 sell, src/a.rs:7 back`
fn part(rest: &str) -> Option<Part> {
    let (rest, callers) = rest.split_once(", called by ").map_or((rest, None), |(rest, who)| (rest, Some(who)));
    let (name, range) = rest.rsplit_once(' ')?;
    let (from, to) = range.split_once('-')?;
    let notes = callers.map(|who| format!("called by {who}")).into_iter().collect();
    Some(Part { name: Some(name.into()), from: from.parse().ok()?, to: to.parse().ok()?, notes, ..Default::default() })
}

/// A line without a blank before it names a file when a function or a line of code comes next.
fn names_file(lines: &[&str], at: usize) -> bool {
    let next = lines.get(at + 1).copied().unwrap_or_default();
    !lines[at].is_empty() && !lines[at].starts_with(' ') && (next.starts_with(" in ") || code(next).is_some())
}

/// `src/a.rs:12,20 name`
fn by_line(site: &str) -> Option<Site> {
    let (place, name) = site.split_once(' ')?;
    let (path, line) = place.rsplit_once(':')?;
    Some(Site { path: path.into(), line: line.split(',').next()?.parse().ok()?, name: name.into() })
}

/// `name src/a.rs:12`
fn by_name(site: &str) -> Option<Site> {
    let (name, place) = site.rsplit_once(' ')?;
    let (path, line) = place.rsplit_once(':')?;
    Some(Site { path: path.into(), line: line.split(',').next()?.parse().ok()?, name: name.into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_and_callers_are_taken_apart() {
        let text = "2 hits in 2 files, from C:/harbour/src\ntickets.rs\n in price 2-4\n1-/// Cents.\n2:pub fn price() -> u32 {\n3-    900\n4-}\n\
            called by 2:\n src/refunds.rs:5 refunds::give_back\n src/tickets.rs:7,9 tickets::sell\ncalls 1:\n fares::adult src/fares.rs:3\n\
            a change reaches 3 functions: src 3\nREADME.md\n in Fares 1-9\n4:The price";
        let found = found(text);
        assert_eq!((found.base.as_str(), found.files.len()), ("C:/harbour/src", 2));
        let price = &found.files[0].parts[0];
        assert_eq!((price.name.as_deref(), price.from, price.lines.len()), (Some("price"), 2, 4));
        assert_eq!(price.called_by[1], Site { path: "src/tickets.rs".into(), line: 7, name: "tickets::sell".into() });
        assert_eq!(price.calls[0].name, "fares::adult");
        assert_eq!(price.notes, ["a change reaches 3 functions: src 3"]);
        assert!(found.files[1].parts[0].lines[0].hit);
    }

    #[test]
    fn a_function_has_its_name_also_when_its_callers_stand_beside_it() {
        let text = "1 hit in 1 file, from C:/harbour\nsrc/tickets.rs\n in Fare::price 2-4, called by 3: line 9 sell, src/a.rs:5 back and 1 more\n2:fn price() {";
        let part = &found(text).files[0].parts[0];
        assert_eq!((part.name.as_deref(), part.from, part.to, part.lines.len()), (Some("Fare::price"), 2, 4, 1));
        assert_eq!(part.notes, ["called by 3: line 9 sell, src/a.rs:5 back and 1 more"]);
    }

    #[test]
    fn no_hit_is_a_note() {
        assert_eq!(super::found("No hits in 35 files").notes, ["No hits in 35 files"]);
    }
}
