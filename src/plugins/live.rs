//! The queries that open pages show now. Each is asked again and again by one task, once for all pages that show the same with
//! the same values, and only when its answer is another one the pages are told. A page is known by its news: when that ends, all
//! it showed ends, and with the last page the task does.

use super::{Given, No, Plugin, Query};
use crate::office::Office;
use crate::when;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;

/// The word before an answer's number in the news.
pub const ANSWER: &str = "answer ";

/// So long a page is kept waiting for the first answer. A browser has only six lines to praetorium, and a slow source must not
/// hold them all: what takes longer is told by the news.
const PATIENCE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Live {
    now: Mutex<Now>,
}
#[derive(Default)]
struct Now {
    last: u64,
    /// The numbers that each page shows. A browser may open its news anew before the old one has ended.
    pages: HashMap<String, Page>,
    asked: HashMap<u64, Held>,
    known: HashMap<Key, u64>,
}
#[derive(Default)]
struct Page {
    news: usize,
    shows: HashSet<u64>,
}
/// The plugin, the query, the values and how often.
type Key = (String, String, String, Duration);
type Answer = (i64, Result<Value, No>);
struct Held {
    key: Key,
    answer: watch::Receiver<Option<Arc<Answer>>>,
    /// Somebody went without the first answer, and has to be told of it.
    waits: Arc<AtomicBool>,
    task: tokio::task::AbortHandle,
}

impl Now {
    fn drop_unseen(&mut self, numbers: impl IntoIterator<Item = u64>) {
        for n in numbers {
            if !self.pages.values().any(|page| page.shows.contains(&n))
                && let Some(held) = self.asked.remove(&n)
            {
                self.known.remove(&held.key);
                held.task.abort();
            }
        }
    }
}

impl Live {
    pub fn comes(&self, page: &str) {
        self.now.lock().unwrap().pages.entry(page.into()).or_default().news += 1;
    }

    pub fn gone(&self, page: &str) {
        let mut now = self.now.lock().unwrap();
        let Some(one) = now.pages.get_mut(page) else { return };
        one.news -= 1;
        if one.news == 0 {
            let shown = now.pages.remove(page).unwrap_or_default().shows;
            now.drop_unseen(shown);
        }
    }

    pub fn leaves(&self, page: &str, n: u64) {
        let mut now = self.now.lock().unwrap();
        if now.pages.get_mut(page).is_some_and(|one| one.shows.remove(&n)) {
            now.drop_unseen([n]);
        }
    }

    pub fn shows(&self, page: &str, n: u64) -> bool {
        self.now.lock().unwrap().pages.get(page).is_some_and(|one| one.shows.contains(&n))
    }

    /// How many queries are asked again and again.
    pub fn count(&self) -> usize {
        self.now.lock().unwrap().asked.len()
    }
}

/// The answer as it is now, or none yet, with the number under which the news tells of the next one. That a source does not answer is an
/// answer here: it goes on to be asked, and the page hears when it is back.
pub async fn watch(
    office: &Arc<Office>,
    page: &str,
    plugin: Arc<Plugin>,
    name: &str,
    query: Arc<Query>,
    given: Given,
    every: Option<u32>,
) -> Result<Value, No> {
    // Never more often than the plugin's settings file says, and at least once a day.
    let every = query.every.max(Duration::from_secs(every.unwrap_or(0).min(86_400).into()));
    let (n, mut answer, waits) = {
        let mut now = office.plugins.live.now.lock().unwrap();
        if !now.pages.contains_key(page) {
            return Err(No::Asked("A page that does not listen to the news cannot be told of new answers.".into()));
        }
        let key = (plugin.name.clone(), name.to_string(), json!(given).to_string(), every);
        let n = match now.known.get(&key) {
            Some(n) => *n,
            None => {
                now.last += 1;
                let n = now.last;
                let (tell, answer) = watch::channel(None);
                let waits = Arc::new(AtomicBool::new(false));
                let task =
                    tokio::spawn(again(office.clone(), n, (plugin, query, given), every, tell, waits.clone())).abort_handle();
                now.known.insert(key.clone(), n);
                now.asked.insert(n, Held { key, answer, waits, task });
                n
            }
        };
        now.pages.get_mut(page).map(|page| page.shows.insert(n));
        (n, now.asked[&n].answer.clone(), now.asked[&n].waits.clone())
    };
    // Its task ends only when no page shows it any more, and then nobody waits for this.
    let _ = tokio::time::timeout(PATIENCE, answer.wait_for(Option::is_some)).await;
    waits.store(true, Ordering::SeqCst);
    let is = answer.borrow().clone();
    let Some(is) = is else { return Ok(json!({"n": n})) };
    let (at, is) = &*is;
    Ok(match is {
        Ok(answer) => {
            let mut answer = answer.clone();
            answer["at"] = (*at).into();
            json!({"n": n, "answer": answer})
        }
        Err(No::Source(why) | No::Asked(why) | No::Unknown(why)) => json!({"n": n, "wrong": why, "at": at}),
    })
}

/// Asks, rests for as long as the plugin says, and asks again.
async fn again(
    office: Arc<Office>,
    n: u64,
    (plugin, query, given): (Arc<Plugin>, Arc<Query>, Given),
    every: Duration,
    tell: watch::Sender<Option<Arc<Answer>>>,
    waits: Arc<AtomicBool>,
) {
    loop {
        let is = office.plugins.ask(&plugin, query.clone(), given.clone()).await;
        let was = tell.borrow().clone();
        if was.as_ref().is_none_or(|was| was.1 != is) {
            tell.send_replace(Some(Arc::new((when::now(), is))));
            // Who still waits for the first gets it without the news.
            if was.is_some() || waits.load(Ordering::SeqCst) {
                office.tell(format!("{ANSWER}{n}"));
            }
        }
        tokio::time::sleep(every).await;
    }
}
