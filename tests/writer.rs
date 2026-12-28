//! A conversation of Antigravity that is written without a pause while it is read.

mod harbour;

use harbour::*;
use praetorium::homes;
use praetorium::index::Index;
use praetorium::scan::{self, Progress, Which};
use praetorium::settings::Settings;
use rusqlite::Connection;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::{Duration, Instant};

/// Writes one call after the other, reads meanwhile as often as it can, and gives how many calls were known after each
/// reading.
fn read_while_written(journal: &str) -> Vec<i64> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("writer-{journal}-{}", std::process::id()));
    let harbour = Harbour::make(&folder, praetorium::when::now(), &[Part::Antigravity]);
    let data = folder.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let index = Index::open(&data).unwrap();
    let homes = homes::find(&harbour.user, &[], &Settings::default());
    let read = || {
        let found = scan::pass(&index, &homes, &data.join("copies"), &Progress::default(), Which::All).unwrap();
        let count = |c: &Connection| c.query_row("SELECT count(*) FROM call WHERE agent = ?1", [TERN], |r| r.get::<_, i64>(0));
        (index.read(count).unwrap(), found.wrong)
    };
    let (before, _) = read();
    let file = harbour.user.join(format!(".gemini/antigravity-cli/conversations/{TERN}.db"));
    let (over, written) = (AtomicBool::new(false), AtomicI64::new(0));
    let known = std::thread::scope(|scope| {
        scope.spawn(|| {
            let c = Connection::open(&file).unwrap();
            c.pragma_update(None, "journal_mode", journal).unwrap();
            c.pragma_update(None, "synchronous", "OFF").unwrap();
            while !over.load(Ordering::Relaxed) {
                c.execute(
                    "INSERT INTO steps SELECT (SELECT max(idx) + 1 FROM steps), step_type, status, metadata, error_details, step_payload
                     FROM steps WHERE idx = 1",
                    [],
                )
                .unwrap();
                written.fetch_add(1, Ordering::Relaxed);
                // Shorter than any reading.
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        let until = Instant::now() + Duration::from_secs(3);
        let mut known = Vec::new();
        while Instant::now() < until {
            known.push(read());
        }
        over.store(true, Ordering::Relaxed);
        known
    });
    let last = read();
    let _ = std::fs::remove_dir_all(&folder);
    let wrong: Vec<&String> = known.iter().flat_map(|(_, wrong)| wrong).collect();
    assert!(wrong.is_empty(), "{} of {} readings: {}", wrong.len(), known.len(), wrong[0]);
    assert_eq!(last, (before + written.load(Ordering::Relaxed), Vec::new()), "the last state, once it rests");
    let known: Vec<i64> = known.into_iter().map(|(count, _)| count).collect();
    assert!(known.is_sorted());
    known
}

#[test]
fn with_a_log_the_newest_state_arrives_while_the_writer_never_rests() {
    let known = read_while_written("WAL");
    let steps = known.windows(2).filter(|two| two[0] < two[1]).count();
    assert!(steps > 5, "{known:?}");
}

#[test]
fn without_a_log_a_reading_that_finds_no_rest_says_nothing_and_keeps_what_was_known() {
    read_while_written("DELETE");
}
