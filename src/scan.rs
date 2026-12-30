//! Brings the index up to what the apps' files hold: all of them the first time, then only what was added.

use crate::homes::{App, Home};
use crate::index::{self, Batch, Index, Mark, Stand};
use crate::readers::{antigravity, claude, codex};
use crate::when;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

/// How far the pass that runs is. `total` is 0 when none has anything to do.
#[derive(Default)]
pub struct Progress {
    pub first: AtomicBool,
    pub total: AtomicUsize,
    pub done: AtomicUsize,
}

struct Job<'a> {
    home: &'a Home,
    path: PathBuf,
    from: Stand,
    stamp: String,
    changed: i64,
}

/// Which files a pass looks at.
#[derive(Clone, Copy)]
pub enum Which<'a> {
    All,
    /// All but the many that did not change for a day: whether one of them did after all, the next look at all sees.
    Recent,
    /// Those that the system said have changed, and what lies beside them.
    These(&'a [PathBuf]),
}

/// What a pass found.
#[derive(Debug, Default)]
pub struct Found {
    pub files: usize,
    /// Files that could not be read, and why.
    pub wrong: Vec<String>,
    /// Whether there are new calls or answers.
    pub calls: bool,
    /// The tools in which an answered call changed something.
    pub wrote: Vec<&'static str>,
}

/// Whether a call of that name only reads; what is not known may have changed something.
fn reads(tool: &str, name: &str) -> bool {
    matches!((tool, name), ("pensum", "read" | "find" | "next") | ("tabula", "recall" | "read" | "list") | ("forma", _))
}

// The Windows share can return ENOMEM for one read under load. Retry from the same committed offset
// before reporting the error. No part of a failed batch has reached the index.
fn transcript<T>(share: bool, mut read: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    match read() {
        Err(e) if share && e.kind() == std::io::ErrorKind::OutOfMemory => {
            std::thread::sleep(std::time::Duration::from_millis(100));
            read()
        }
        result => result,
    }
}

#[test]
fn a_share_gets_one_retry_on_memory_pressure() {
    use std::io::ErrorKind::OutOfMemory;
    for (share, attempts) in [(true, 2), (false, 1)] {
        let mut count = 0;
        let failure = transcript(share, || {
            count += 1;
            Err::<(), _>(OutOfMemory.into())
        });
        assert_eq!(failure.unwrap_err().kind(), OutOfMemory);
        assert_eq!(count, attempts);
    }
}

/// Reads what changed since the last pass.
pub fn pass(index: &Index, homes: &[Home], copies: &Path, progress: &Progress, which: Which) -> Result<Found, String> {
    let told = |e: rusqlite::Error| format!("praetorium's own index: {e}");
    let marks = match which {
        Which::These(files) => index.marks_of(files),
        _ => index.marks(),
    };
    let mut marks = marks.map_err(told)?;
    let projects = Projects::default();
    let mut found = Found::default();
    let mut jobs = Vec::new();
    for home in homes {
        let looked = match which {
            Which::These(files) => files.iter().any(|file| file.parent() == Some(&home.path)),
            _ => true,
        };
        if home.app == App::Antigravity && looked {
            match summaries(index, home, copies, &marks, &projects) {
                Ok(new) => found.files += usize::from(new),
                Err(e) => found.wrong.push(e),
            }
        }
        let files: Vec<PathBuf> = match which {
            Which::These(files) => {
                let of = match home.app {
                    App::Claude => claude::file_of,
                    App::Codex => codex::file_of,
                    App::Antigravity => antigravity::file_of,
                };
                let mut files: Vec<PathBuf> = files.iter().filter_map(|file| of(&home.path, file)).collect();
                files.sort();
                files.dedup();
                files
            }
            _ => match home.app {
                App::Claude => claude::files(&home.path),
                App::Codex => codex::files(&home.path),
                App::Antigravity => antigravity::files(&home.path),
            },
        };
        for path in files {
            let name = path.to_string_lossy();
            if matches!(which, Which::Recent)
                && marks.get(name.as_ref()).is_some_and(|mark| changed_at(&mark.stamp) < when::now() - 86_400_000)
            {
                marks.remove(name.as_ref());
                continue;
            }
            let Ok(about) = std::fs::metadata(&path) else { continue };
            let known = marks.remove(name.as_ref());
            let time = about.modified().map_or(0, when::of);
            let stamp = match home.app {
                App::Antigravity => antigravity::stamp(&path),
                _ => format!("{}@{time}", about.len()),
            };
            if known.as_ref().is_some_and(|mark| mark.stamp == stamp) {
                continue;
            }
            let mut from = known.map(|mark| mark.stand).unwrap_or_default();
            if home.app != App::Antigravity && from.at > about.len() as i64 {
                from = Stand::default();
            }
            jobs.push(Job { home, path, from, stamp, changed: time });
        }
    }
    let total = jobs.len();
    let first = progress.first.load(Ordering::Relaxed);
    if first {
        println!("Read 0 of {total} records.");
    }
    if jobs.is_empty() {
        progress.done.store(0, Ordering::Relaxed);
        found.files += removed(index, homes, &marks).map_err(told)?;
        return Ok(found);
    }
    let waiting = index.waiting().map_err(told)?;
    let share = std::env::var("PRAETORIUM_CONTAINER").as_deref() == Ok("windows");
    // The newest first, so that what is looked at most is there first.
    jobs.sort_by_key(|job| -job.changed);
    progress.done.store(0, Ordering::Relaxed);
    progress.total.store(jobs.len(), Ordering::Relaxed);
    let next = AtomicUsize::new(0);
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6).min(jobs.len());
    let (send, receive) = std::sync::mpsc::sync_channel(32);
    let failed = std::thread::scope(|scope| {
        for _ in 0..hands {
            let (send, jobs, next, waiting) = (send.clone(), &jobs, &next, &waiting);
            scope.spawn(move || {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let open = waiting.get(job.path.to_string_lossy().as_ref()).map_or(&[][..], Vec::as_slice);
                    let read = match job.home.app {
                        App::Claude | App::Codex => {
                            let read = if job.home.app == App::Claude { claude::read } else { codex::read };
                            transcript(share, || read(&job.path, &job.from, open))
                                .map(Some)
                                .map_err(|e| format!("{}: {e}", job.path.display()))
                        }
                        App::Antigravity => antigravity::read(&job.path, &job.from, copies),
                    };
                    if send.send((job, read)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(send);
        let mut last = Instant::now();
        for (job, read) in receive {
            match read {
                Ok(Some((batch, stand))) => {
                    let mark = Mark { stamp: job.stamp.clone(), stand };
                    let file = job.path.to_string_lossy();
                    let project = batch.agent.cwd.as_deref().map(|cwd| projects.of(cwd));
                    // A conversation that says nothing yet is no agent; Antigravity's are known from the summaries.
                    let empty = Batch::default();
                    let batch = if batch.agent.updated.is_none() && job.home.app != App::Antigravity { &empty } else { &batch };
                    for call in batch.calls.iter().filter(|call| call.answer.is_some() && !reads(call.tool, &call.name)) {
                        found.wrote.push(call.tool);
                    }
                    let answered: Vec<&String> = batch.answers.iter().map(|(id, _)| id).collect();
                    if !answered.is_empty() {
                        let calls = index.named(&answered).map_err(told)?;
                        found.wrote.extend(
                            calls
                                .iter()
                                .filter(|(tool, name)| !reads(tool, name))
                                .filter_map(|(tool, _)| crate::readers::tool_of(tool)),
                        );
                    }
                    found.calls |= !batch.calls.is_empty() || !batch.answers.is_empty();
                    index.put(job.home.app, &job.home.account, &file, project.as_deref(), batch, &mark).map_err(told)?;
                }
                // It is written without a pause. What was read of it stays, and its mark is that of then.
                Ok(None) => {}
                Err(e) => found.wrong.push(e),
            }
            let done = progress.done.fetch_add(1, Ordering::Relaxed) + 1;
            if first && done < total && last.elapsed().as_secs() >= 15 {
                println!("Read {done} of {total} records.");
                last = Instant::now();
            }
        }
        Ok::<_, String>(())
    });
    progress.total.store(0, Ordering::Relaxed);
    failed?;
    found.files += jobs.len() + removed(index, homes, &marks).map_err(told)?;
    Ok(found)
}

/// Check only unmatched transcripts. A missed directory or a read error does not prove a deletion.
fn removed(index: &Index, homes: &[Home], unmatched: &HashMap<String, Mark>) -> rusqlite::Result<usize> {
    let transcript = |name: &str| {
        let path = Path::new(name);
        let home = homes.iter().find(|home| path.starts_with(&home.path))?;
        match home.app {
            App::Claude => claude::id_of(path).map(|(id, _)| id),
            App::Codex => codex::id_of(path),
            App::Antigravity => None, // An agent can also be known from a summary.
        }
    };
    let gone: Vec<_> = unmatched
        .keys()
        .filter(|name| name.ends_with(".jsonl"))
        .filter_map(|name| Some((name, transcript(name)?)))
        .filter(|(name, _)| matches!(Path::new(name).try_exists(), Ok(false)))
        .collect();
    if gone.is_empty() {
        return Ok(0);
    }
    index.remove_agents(|c| {
        for (path, _) in &gone {
            c.prepare_cached("DELETE FROM file WHERE path=?1")?.execute([path])?;
        }
        // Another copy or a move may still supply the same agent.
        let mut files = c.prepare("SELECT path FROM file WHERE updated IS NOT NULL")?;
        let mut kept = HashMap::new();
        for path in files.query_map([], |row| row.get::<_, String>(0))? {
            let path = path?;
            if let Some(id) = transcript(&path) {
                kept.insert(id, path);
            }
        }
        for (path, id) in &gone {
            if let Some(other) = kept.get(id) {
                c.prepare_cached("UPDATE agent SET file=?2 WHERE file=?1")?.execute([path, other])?;
            } else {
                c.prepare_cached("DELETE FROM agent WHERE file=?1")?.execute([path])?;
            }
        }
        Ok(gone.len())
    })
}

/// The later of the times in a stamp, that of the file and that of the log beside it.
pub(crate) fn changed_at(stamp: &str) -> i64 {
    stamp.split(' ').filter_map(|part| part.split_once('@')?.1.parse().ok()).max().unwrap_or(i64::MAX)
}

fn summaries(
    index: &Index,
    home: &Home,
    copies: &Path,
    marks: &HashMap<String, Mark>,
    projects: &Projects,
) -> Result<bool, String> {
    let file = home.path.join("conversation_summaries.db");
    if !file.exists() {
        return Ok(false);
    }
    // Revisit summaries indexed before a conversation's newest row won across homes.
    let (name, stamp) = (file.to_string_lossy().to_string(), format!("summary {}", antigravity::stamp(&file)));
    if marks.get(&name).is_some_and(|mark| mark.stamp == stamp) {
        return Ok(false);
    }
    let Some(agents) = antigravity::summaries(&home.path, copies)? else { return Ok(false) };
    // An undated summary can precede our first reading of its conversation.
    let conversations = home.path.join("conversations");
    let undated: HashMap<_, _> = agents
        .iter()
        .filter(|a| a.updated.is_none())
        .filter_map(|a| {
            let path = conversations.join(format!("{}.db", a.id));
            (path.parent() == Some(&conversations) && path.is_file()).then_some((&a.id, path))
        })
        .collect();
    let put = index.write(|c| {
        for agent in &agents {
            let project = agent.cwd.as_deref().map(|cwd| projects.of(cwd));
            index::put_summary(c, &home.account, project.as_deref(), agent, undated.get(&agent.id).map(PathBuf::as_path))?;
        }
        c.execute("DELETE FROM apps.antigravity WHERE (SELECT turn FROM agent WHERE agent.id=antigravity.id) <> 'open'", [])?;
        index::put_mark(c, &name, &Mark { stamp, ..Default::default() })
    });
    put.map_err(|e| e.to_string())?;
    // A newer summary can replace a parent without changing the number of agents.
    index.forget_parents();
    Ok(true)
}

/// Names the project of a working folder: the folder of its git repository, for a worktree that of the main one, or
/// else its own.
#[derive(Default)]
pub struct Projects(Mutex<HashMap<String, String>>);

impl Projects {
    pub fn of(&self, cwd: &str) -> String {
        if let Some(known) = self.0.lock().unwrap().get(cwd) {
            return known.clone();
        }
        let project = project(cwd, root_of(Path::new(cwd)).as_deref());
        self.0.lock().unwrap().insert(cwd.to_string(), project.clone());
        project
    }
}

fn project(cwd: &str, root: Option<&Path>) -> String {
    root.and_then(last).or_else(|| last(Path::new(cwd))).unwrap_or_else(|| cwd.to_string())
}

/// Includes folders seen only in a running session, and those in an index from before the host was asked.
pub(crate) fn unknown(index: &Index) -> rusqlite::Result<Vec<String>> {
    index.read(|c| {
        let mut folders = c.prepare("SELECT cwd FROM agent WHERE cwd > '' EXCEPT SELECT cwd FROM repository")?;
        let mut all = folders.query_map([], |row| row.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        all.retain(|cwd| !cwd.contains('\0'));
        Ok(all)
    })
}

/// Keep even a negative answer. New agents inherit it in put_agent.
pub(crate) fn repositories(index: &Index, folders: &[String], roots: &[String]) -> rusqlite::Result<()> {
    index.write(|c| {
        let mut save = c.prepare("INSERT INTO repository VALUES (?1, ?2, ?3)")?;
        let mut name = c.prepare("UPDATE agent SET project=?2 WHERE cwd=?1 AND project IS NOT ?2")?;
        for (cwd, root) in folders.iter().zip(roots) {
            let root = (!root.is_empty()).then_some(root);
            let project = project(cwd, root.map(Path::new));
            save.execute((cwd, root, &project))?;
            name.execute((cwd, &project))?;
        }
        Ok(())
    })
}

#[test]
fn an_answer_names_old_and_new_agents_even_after_reopening_the_index() {
    use crate::office::Office;
    let home = std::env::temp_dir().join(format!("praetorium-projects-{}", std::process::id()));
    let repo = home.join("Harbour");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    let open = || Office::open(home.clone(), home.join("data")).unwrap();
    let put = |office: &Office, id: &str, cwd: &str| {
        let agent = index::Agent { id: id.into(), cwd: Some(cwd.into()), ..Default::default() };
        office.index.write(|c| index::put_agent(c, App::Claude, "one", None, Some(cwd), &agent)).unwrap();
    };
    let office = open();
    put(&office, "one", "copy");
    put(&office, "two", "copy");
    put(&office, "three", "gone");
    let folders = unknown(&office.index).unwrap();
    assert_eq!(folders, ["copy", "gone"]);
    repositories(&office.index, &folders, &[repo.to_str().unwrap().into(), String::new()]).unwrap();
    drop(office);

    let office = open();
    put(&office, "four", "copy");
    assert!(unknown(&office.index).unwrap().is_empty());
    // The temporary folder can have a short name on Windows; the answer has the long one.
    assert_eq!(office.roots(), [repository_path(&repo)]);
    let sql = "SELECT count(*) FROM agent WHERE project='Harbour'";
    assert_eq!(office.index.read(|c| c.query_row(sql, [], |r| r.get::<_, i64>(0))).unwrap(), 3);
    drop(office);
    std::fs::remove_dir_all(home).unwrap();
}

fn last(path: &Path) -> Option<String> {
    // A path of another system has its own separators.
    let text = path.to_string_lossy();
    text.rsplit(['/', '\\']).find(|part| !part.is_empty()).map(str::to_string)
}

pub fn root_of(folder: &Path) -> Option<PathBuf> {
    for above in folder.ancestors().filter(|p| p.is_absolute()) {
        let git = above.join(".git");
        if git.is_dir() {
            return Some(repository_path(above));
        }
        if let Ok(link) = std::fs::read_to_string(&git) {
            let main = link.trim().strip_prefix("gitdir:").map(|to| above.join(to.trim()));
            // <main>/.git/worktrees/<name>
            let main = main.as_deref().and_then(|to| to.ancestors().find(|p| p.file_name().is_some_and(|n| n == ".git")));
            return Some(repository_path(main.and_then(Path::parent).unwrap_or(above)));
        }
    }
    None
}

/// A Windows working folder or gitdir can use short names. Give the project its full name, as the host script does.
fn repository_path(root: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        use windows_sys::Win32::Storage::FileSystem::GetLongPathNameW;
        let path: Vec<_> = root.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: path ends in NUL. The first call asks for the buffer size, including the terminator.
        unsafe {
            let size = GetLongPathNameW(path.as_ptr(), std::ptr::null_mut(), 0);
            if size != 0 {
                let mut long = vec![0; size as usize];
                let n = GetLongPathNameW(path.as_ptr(), long.as_mut_ptr(), size);
                if n > 0 && n < size {
                    return std::ffi::OsString::from_wide(&long[..n as usize]).into();
                }
            }
        }
    }
    root.to_path_buf()
}
