//! What tabula's answers say.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Memory {
    pub id: String,
    /// The project it holds in, or `global`.
    pub place: String,
    pub text: String,
    /// How near it is to the question, of 1.
    pub near: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Whole {
    pub memory: Memory,
    pub created: String,
    pub source: Option<String>,
    pub links: Vec<Memory>,
    pub history: Vec<Event>,
    /// Why it holds no more, when it was replaced or forgotten, and by which it was replaced.
    pub gone: Option<String>,
    pub newer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Event {
    pub at: String,
    pub what: String,
    pub old_text: Option<String>,
}

/// The stored text without the marks and the notice around it.
fn bare(answer: &str) -> &str {
    let inner =
        answer.strip_prefix("<tabula-stored-data>\n").and_then(|rest| rest.split_once('\n')).map_or(answer, |(_, rest)| rest);
    inner.strip_suffix("\n</tabula-stored-data>").unwrap_or(inner)
}

fn is_id(word: &str) -> bool {
    word.strip_prefix("t-").is_some_and(|rest| rest.len() >= 4 && rest.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// `t-zk654 0.76 harbour | Text`, where the number may be missing.
fn head(line: &str) -> Option<Memory> {
    let (about, text) = line.split_once(" | ")?;
    let (id, mut place) = about.split_once(' ')?;
    if !is_id(id) {
        return None;
    }
    let mut near = None;
    if let Some((number, rest)) = place.split_once(' ')
        && let Ok(number) = number.parse()
    {
        (near, place) = (Some(number), rest);
    }
    Some(Memory { id: id.into(), place: place.into(), text: text.into(), near })
}

/// How many memories there are in all, and those of this page.
pub fn page(answer: &str) -> (usize, Vec<Memory>) {
    let mut total = 0;
    let mut found: Vec<Memory> = Vec::new();
    for line in bare(answer).lines() {
        if let Some(memory) = head(line) {
            found.push(memory);
        } else if found.is_empty() {
            total = line.split_once(" memor").and_then(|(n, _)| n.rsplit(' ').next()?.parse().ok()).unwrap_or(total);
        } else if !is_more(line) {
            let text = &mut found.last_mut().unwrap().text;
            text.push('\n');
            text.push_str(line);
        }
    }
    (total.max(found.len()), found)
}

/// `1552 more: offset 70`, or what recall says about answers it left out.
fn is_more(line: &str) -> bool {
    line.split_once(" more")
        .is_some_and(|(n, rest)| n.parse::<usize>().is_ok() && (rest.starts_with(':') || rest.starts_with(" left out")))
}

/// The answers to one question.
pub fn recalled(answer: &str) -> Vec<Memory> {
    let mut found: Vec<Memory> = Vec::new();
    for line in
        bare(answer).lines().filter(|line| !line.starts_with("## ") && !line.starts_with("  linked to it in ") && !is_more(line))
    {
        if let Some(memory) = head(line) {
            found.push(memory);
        } else if let Some(last) = found.last_mut() {
            last.text.push('\n');
            last.text.push_str(line);
        }
    }
    found
}

pub fn whole(answer: &str) -> Option<Whole> {
    let text = bare(answer);
    let (id, rest) = text.split_once(' ')?;
    if !is_id(id) {
        return None;
    }
    let (place, rest) = rest.split_once('\n')?;
    // `harbour gone since then`
    let (place, is_gone) = place.split_once(" gone since ").map_or((place, false), |(place, _)| (place, true));
    let (created, mut rest) = rest.split_once('\n').unwrap_or((rest, ""));
    let mut source = None;
    if let Some(after) = rest.strip_prefix("source: ") {
        let (line, behind) = after.split_once('\n').unwrap_or((after, ""));
        (source, rest) = (Some(line.to_string()), behind);
    }
    let (rest, history) = rest.rsplit_once("\n\nHistory:\n").unwrap_or((rest, ""));
    let (text, links) = rest.rsplit_once("\n\nLinks:\n").unwrap_or((rest, ""));
    let mut events: Vec<Event> = Vec::new();
    for line in history.lines() {
        let old = line.strip_prefix("old text:");
        match (events.last_mut(), old) {
            (_, None) if line.as_bytes().get(10) == Some(&b'T') && line.as_bytes().first().is_some_and(u8::is_ascii_digit) => {
                let (at, what) = line.split_once(' ').unwrap_or((line, ""));
                events.push(Event { at: at.into(), what: what.into(), old_text: None });
            }
            (Some(event), Some(old)) => event.old_text = Some(old.trim_start().into()),
            (Some(Event { old_text: Some(text), .. }), None) => {
                text.push('\n');
                text.push_str(line);
            }
            (Some(event), None) => {
                event.what.push('\n');
                event.what.push_str(line);
            }
            (None, _) => {}
        }
    }
    let gone = events.iter().rev().filter(|_| is_gone).map(|event| event.what.as_str());
    let gone = gone.clone().find(|what| what.starts_with("replaced by ") || what.starts_with("forgotten"));
    let newer = gone.and_then(|what| what.strip_prefix("replaced by ")?.split_whitespace().next()).map(str::to_string);
    Some(Whole {
        gone: gone.map(str::to_string),
        newer,
        memory: Memory { id: id.into(), place: place.into(), text: text.into(), near: None },
        created: created.trim_start_matches("created ").into(),
        source,
        links: links.lines().filter_map(head).collect(),
        history: events,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FENCED: &str = "<tabula-stored-data>\nA notice.\n";

    #[test]
    fn pages_and_answers_are_taken_apart() {
        let (total, all) = page(&format!(
            "{FENCED}12 memories, here 2 from offset 0\nt-aaaaa global | Paint it.\n\nTwice.\nt-bbbbb harbour | No.\n10 more: offset 2\n</tabula-stored-data>"
        ));
        assert_eq!((total, all.len()), (12, 2));
        assert_eq!(all[0].text, "Paint it.\n\nTwice.");
        let found = recalled(&format!(
            "{FENCED}## 1. paint?\nt-aaaaa 0.76 global | Paint it.\n  linked to it in harbour: t-bbbbb | No.\n</tabula-stored-data>"
        ));
        assert_eq!((found[0].near, found[0].text.as_str(), found.len()), (Some(0.76), "Paint it.", 1));
    }

    #[test]
    fn a_whole_memory_is_taken_apart() {
        let text = format!(
            "{FENCED}t-aaaaa harbour\ncreated 2026-01-01T10:00:00+00:00\nsource: a talk\nPaint it.\nTwice.\n\nLinks:\nt-bbbbb global | No.\n\nHistory:\n2026-01-02T10:00:00+00:00 changed | he said so\nold text: Paint\nit once.\n</tabula-stored-data>"
        );
        let whole = whole(&text).unwrap();
        assert_eq!((whole.memory.text.as_str(), whole.source.as_deref()), ("Paint it.\nTwice.", Some("a talk")));
        assert_eq!(whole.links[0].id, "t-bbbbb");
        assert_eq!(whole.history[0].old_text.as_deref(), Some("Paint\nit once."));
        assert_eq!((whole.gone, whole.newer), (None, None));
    }

    #[test]
    fn a_memory_that_holds_no_more_says_which_one_does() {
        let gone = |what: &str| {
            let text = format!(
                "{FENCED}t-aaaaa harbour gone since 2026-01-03T10:00:00+00:00\ncreated 2026-01-01T10:00:00+00:00\nPaint it.\n\nHistory:\n2026-01-03T10:00:00+00:00 {what}\n</tabula-stored-data>"
            );
            whole(&text).unwrap()
        };
        let replaced = gone("replaced by t-bbbbb | he said so");
        assert_eq!((replaced.memory.place.as_str(), replaced.newer.as_deref()), ("harbour", Some("t-bbbbb")));
        let forgotten = gone("forgotten | no pier any more");
        assert_eq!((forgotten.gone.as_deref(), forgotten.newer), (Some("forgotten | no pier any more"), None));
    }
}
