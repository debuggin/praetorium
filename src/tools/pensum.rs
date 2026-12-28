//! What pensum's answers say. They are texts for agents; here they become items and links.

use crate::when;
use serde::{Deserialize, Serialize};

/// An item as a list shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub state: String,
    pub priority: Option<u8>,
    pub title: String,
    /// Who has claimed it, and since when.
    pub holder: Option<String>,
    /// Unfinished items it waits for, also through what holds it.
    pub waits: Vec<String>,
}

impl Item {
    /// The id of the agent that holds it: the author's name is app/model/session, and for a subagent its own id follows.
    pub fn holder_id(&self) -> Option<String> {
        let author = self.holder.as_deref()?.split(" since ").next()?;
        author.splitn(3, '/').nth(2).map(str::to_string)
    }
}

/// What only the answer about a single item has: its links, and when it was made and changed its state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Links {
    pub place: Option<String>,
    pub needs: Vec<String>,
    pub memories: Vec<String>,
    pub created: Option<i64>,
    /// Each state it came into, with the time.
    pub states: Vec<(i64, String)>,
}

/// `p-2z25b task, open, P1: Title | claimed by somebody since then | waits for p-1, p-2`
pub fn listed(line: &str) -> Option<Item> {
    let (id, rest) = line.split_once(' ')?;
    if !id.contains('-') {
        return None;
    }
    let (about, rest) = rest.split_once(": ")?;
    let mut about = about.split(", ");
    let (kind, state) = (about.next()?.to_string(), about.next()?.to_string());
    let priority = about.next().and_then(|p| p.strip_prefix('P')?.parse().ok());
    let mut title = rest;
    let mut waits = Vec::new();
    if let Some((before, ids)) = title.rsplit_once(" | waits for ")
        && ids.split(", ").all(|id| !id.contains(' '))
    {
        (title, waits) = (before, ids.split(", ").map(str::to_string).collect());
    }
    let mut holder = None;
    if let Some((before, by)) = title.rsplit_once(&format!(" | {state} by ")) {
        (title, holder) = (before, Some(by.to_string()));
    }
    Some(Item { id: id.into(), kind, state, priority, title: title.into(), holder, waits })
}

/// The names of all projects, from the answer to a question about one that does not exist.
pub fn projects(answer: &str) -> Vec<String> {
    let names = answer.split_once("There are: ").map(|(_, names)| names.trim());
    names.into_iter().flat_map(|names| names.split(", ")).map(str::to_string).collect()
}

/// The memories that hold for all of a project, from the answer about the project itself.
pub fn held_by_all(answer: &str) -> Vec<String> {
    let ids = answer.lines().find_map(|line| line.strip_prefix("memories that hold for all in it: "));
    ids.into_iter().flat_map(|ids| ids.split(", ")).map(str::to_string).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Brief {
    pub item: Item,
    /// Lines on its priority, who has it and why it was closed.
    pub notes: Vec<String>,
    /// What it stands in, the nearest first; the last is the project.
    pub places: Vec<Named>,
    pub needs: Vec<Item>,
    pub makes_possible: Vec<Item>,
    /// Its own ones alone. Those it has from what it stands in are taken from there.
    pub memories: Vec<String>,
    pub texts: Vec<Text>,
    pub holds: Vec<Item>,
    pub comments: Vec<Entry>,
    pub history: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Named {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Text {
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub at: String,
    pub who: String,
    pub text: String,
}

/// The fields an item can have by pensum's own settings. A field that somebody added is shown at the end of the one before.
const FIELDS: [&str; 13] = [
    "purpose",
    "description",
    "acceptance",
    "implementation",
    "commits",
    "symptom",
    "defect",
    "failing_before",
    "passing_after",
    "question",
    "answer",
    "evidence",
    "design",
];

pub fn brief(answer: &str) -> Option<Brief> {
    // The history comes last and the comments just before it, so both are looked for from the end.
    let (answer, history) = answer.rsplit_once("\nhistory:\n").unwrap_or((answer, ""));
    let (answer, comments) = answer.rsplit_once("\ncomments:\n").filter(|(_, c)| is_entry(c)).unwrap_or((answer, ""));
    let mut brief = Brief { comments: entries(comments), history: entries(history), ..Default::default() };
    let mut lines = answer.lines();
    brief.item = head(lines.next()?)?;
    let mut list = "";
    let mut in_texts = false;
    let mut after_blank = false;
    for line in lines {
        let name = line.strip_suffix(':').filter(|name| after_blank && (FIELDS.contains(name) || *name == "holds"));
        after_blank = line.is_empty();
        if let Some(name) = name {
            in_texts = name != "holds";
            list = if in_texts { "" } else { "holds" };
            if in_texts {
                brief.texts.push(Text { name: name.into(), text: String::new() });
            }
        } else if in_texts {
            let text = &mut brief.texts.last_mut()?.text;
            text.push_str(line);
            text.push('\n');
        } else if let Some(entry) = line.strip_prefix("- ") {
            match list {
                "depends_on" => brief.needs.extend(neighbour(entry)),
                "makes_possible" => brief.makes_possible.extend(neighbour(entry)),
                "holds" => brief.holds.extend(neighbour(entry)),
                "memories" if !entry.contains(" (from ") => brief.memories.push(entry.into()),
                _ => {}
            }
        } else if let Some(places) = line.strip_prefix("belongs_to: ") {
            brief.places = places
                .split(" < ")
                .map(|place| {
                    let (id, title) = place.split_once(' ').filter(|(id, _)| id.contains('-')).unwrap_or((place, place));
                    Named { id: id.into(), title: title.into() }
                })
                .collect();
        } else if line == "depends_on:" || line == "makes_possible:" {
            list = if line.starts_with('d') { "depends_on" } else { "makes_possible" };
        } else if line.starts_with("memories, ") {
            list = "memories";
        } else if line.starts_with("memories: ") || line.starts_with("inherited: ") {
            list = "";
        } else if !line.is_empty() && list != "holds" {
            brief.notes.push(line.into());
        }
    }
    for text in &mut brief.texts {
        text.text.truncate(text.text.trim_end().len());
    }
    Some(brief)
}

impl Brief {
    pub fn links(&self) -> Links {
        let place = self.places.len().checked_sub(2).map(|_| self.places[0].id.clone());
        let needs = self.needs.iter().map(|item| item.id.clone()).collect();
        let mut links = Links { place, needs, memories: self.memories.clone(), ..Default::default() };
        for entry in &self.history {
            let Some(at) = when::parse(&entry.at) else { continue };
            if entry.text.starts_with("created") {
                links.created = Some(at);
            } else if let Some(state) = entry.text.strip_prefix("state ").and_then(|to| to.split("->").nth(1)) {
                links.states.push((at, state.split_whitespace().next().unwrap_or_default().into()));
            }
        }
        links
    }
}

/// `p-2z25b task P1: Title, open`
fn head(line: &str) -> Option<Item> {
    let (id, rest) = line.split_once(' ')?;
    let (about, rest) = rest.split_once(": ")?;
    let (kind, priority) = about.split_once(" P").map_or((about, None), |(kind, p)| (kind, p.parse().ok()));
    let (title, state) = rest.rsplit_once(", ")?;
    Some(Item { id: id.into(), kind: kind.into(), state: state.into(), priority, title: title.into(), ..Default::default() })
}

/// `p-2z25b task, open: Title`
fn neighbour(line: &str) -> Option<Item> {
    listed(line)
}

fn is_entry(line: &str) -> bool {
    let b = line.as_bytes();
    line.starts_with("- ") && b.get(6) == Some(&b'-') && b.get(9) == Some(&b'-') && b.get(18) == Some(&b'Z')
}

/// `- 2026-01-31 12:30Z somebody: text`, where the text may go on over more lines.
fn entries(text: &str) -> Vec<Entry> {
    let mut found: Vec<Entry> = Vec::new();
    for line in text.lines() {
        if is_entry(line) {
            let (who, text) = line[19..].trim_start().split_once(": ").unwrap_or(("", &line[19..]));
            found.push(Entry { at: line[2..19].into(), who: who.into(), text: text.into() });
        } else if let Some(last) = found.last_mut() {
            last.text.push('\n');
            last.text.push_str(line);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_a_list_is_taken_apart() {
        let item = listed("p-aaaaa task, claimed, P1: Paint: the boat | red | claimed by codex/m/1 since 2026-01-01 10:00Z | waits for p-bbbbb, p-ccccc").unwrap();
        assert_eq!((item.title.as_str(), item.priority), ("Paint: the boat | red", Some(1)));
        assert_eq!(item.holder.as_deref(), Some("codex/m/1 since 2026-01-01 10:00Z"));
        assert_eq!(item.holder_id().as_deref(), Some("1"));
        assert_eq!(item.waits, ["p-bbbbb", "p-ccccc"]);
        assert_eq!(listed("p-ddddd epic, open: Harbour").unwrap().priority, None);
        assert_eq!(listed("and 3 more"), None);
    }

    #[test]
    fn a_brief_is_taken_apart() {
        let text = "p-aaaaa task P1: Paint, twice, open\npriority: 2 by itself, 1 because p-zzzzz waits for it\n\
            belongs_to: p-eeeee Harbour < harbour\ndepends_on:\n- p-bbbbb task, completed: Buy paint\n\
            memories, to be read before anything is decided:\n- t-11111\n- docs/rules.md (from p-eeeee)\n\n\
            description:\nTwo coats.\n\nhistory of it:\nnone\n\nacceptance:\nIt shines.\n\ncomments:\n\
            - 2026-01-02 10:00Z codex/m/1: First coat\nis dry\n\nhistory:\n- 2026-01-01 10:00Z claude-code/m/2: created ->task\n- 2026-01-03 10:00Z codex/m/1: state open ->claimed (mine)";
        let brief = brief(text).unwrap();
        assert_eq!((brief.item.title.as_str(), brief.item.state.as_str()), ("Paint, twice", "open"));
        assert_eq!(brief.texts.len(), 2);
        assert_eq!(brief.texts[0].text, "Two coats.\n\nhistory of it:\nnone");
        assert_eq!(brief.comments[0].text, "First coat\nis dry");
        assert_eq!(brief.history[0].who, "claude-code/m/2");
        let links = Links {
            place: Some("p-eeeee".into()),
            needs: vec!["p-bbbbb".into()],
            memories: vec!["t-11111".into()],
            ..Default::default()
        };
        let found = brief.links();
        assert_eq!(
            (found.created, &found.states[..]),
            (when::parse("2026-01-01T10:00"), &[(when::parse("2026-01-03T10:00").unwrap(), "claimed".into())][..])
        );
        assert_eq!(Links { created: None, states: vec![], ..found }, links);
    }

    #[test]
    fn only_its_own_memories_are_an_items_own_in_either_wording() {
        let item = |memories: &str| {
            format!("p-aaaaa task P1: Paint, open\nbelongs_to: p-eeeee Harbour < harbour\n{memories}\n\ndescription:\nTwo coats.")
        };
        let old = brief(&item("memories, to be read before anything is decided:\n- t-11111\n- t-22222 (from p-eeeee)")).unwrap();
        let own =
            "memories, to be read before anything is decided:\n- t-11111\ninherited: 1 from p-eeeee; read of each shows them";
        assert_eq!(brief(&item(own)).unwrap(), old);
        assert_eq!((&old.memories[..], old.notes.len()), (&["t-11111".to_string()][..], 0));
        let none = brief(&item("memories: none of its own\ninherited: 1 from p-eeeee; read of each shows them")).unwrap();
        assert!(none.memories.is_empty() && none.notes.is_empty());
        let project = "harbour, a project; not finished in it: 3\nmemories that hold for all in it: t-33333, docs/rules.md\n- p-eeeee epic: Harbour";
        assert_eq!(held_by_all(project), ["t-33333", "docs/rules.md"]);
        assert!(held_by_all("harbour, a project; not finished in it: 0").is_empty());
    }

    #[test]
    fn projects_are_named_by_the_refusal() {
        assert_eq!(projects("There is no project '?'. There are: boats, harbour"), ["boats", "harbour"]);
        assert!(projects("There is no project yet.").is_empty());
    }
}
