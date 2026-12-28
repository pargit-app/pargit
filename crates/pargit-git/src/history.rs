//! The commit history walk behind the commit graph.

use std::fmt;
use std::num::NonZero;
use std::ops::ControlFlow;
use std::sync::mpsc;
use std::thread;

use anyhow::{Context as _, Result};
use gix::revision::walk::Sorting;

/// A commit's object id. Displays as full hexadecimal.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommitId(gix::ObjectId);

impl CommitId {
    /// Parses a full hexadecimal commit id.
    pub fn from_hex(hex: &str) -> Result<Self> {
        Ok(Self(
            gix::ObjectId::from_hex(hex.as_bytes())
                .with_context(|| format!("parsing commit id {hex}"))?,
        ))
    }

    /// The first `len` hexadecimal digits, as shown next to a commit.
    pub fn short(&self, len: usize) -> String {
        self.0.to_hex_with_len(len).to_string()
    }
}

impl fmt::Display for CommitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl fmt::Debug for CommitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CommitId({})", self.short(12))
    }
}

/// A commit as the commit graph shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub id: CommitId,
    /// First parent first, as git stores them.
    /// Empty for a root commit, and for the oldest commits of a shallow clone.
    pub parents: Vec<CommitId>,
    /// The first paragraph of the message joined into one line, as `git log --format=%s` shows it.
    pub subject: String,
    pub author_name: String,
    /// Seconds since the Unix epoch, or `None` when the author line has no valid date.
    pub author_time: Option<i64>,
}

/// Commits that a reader thread reads at a time.
const BATCH: usize = 256;
/// Reader threads at most.
/// On rust-lang/rust, reading the commits on one thread took 5.2 s, against 1.1 s for the walk alone.
/// With 8 readers the whole walk took 1.24 s, and 12 readers were no faster, since the walk itself is then the limit.
const MAX_READERS: usize = 8;

/// Calls `visit` with each commit reachable from any `HEAD`, ref or stash, in date order,
/// until the history ends or `visit` breaks.
pub(crate) fn walk(
    repo: &gix::ThreadSafeRepository,
    visit: impl FnMut(Commit) -> ControlFlow<()>,
) -> Result<()> {
    let readers = thread::available_parallelism().map_or(1, NonZero::get);
    walk_in_batches(repo, readers.min(MAX_READERS), BATCH, visit)
}

/// One thread walks the commit ids in date order, which the commit-graph file answers without reading commits,
/// and hands them out in batches of `batch` to `readers` threads, which read the commits.
/// Batch `n` goes to reader `n % readers`, so this thread takes the results back in order from each reader in turn.
fn walk_in_batches(
    repo: &gix::ThreadSafeRepository,
    readers: usize,
    batch: usize,
    mut visit: impl FnMut(Commit) -> ControlFlow<()>,
) -> Result<()> {
    let walker_repo = repo.to_thread_local();
    let tips = tips(&walker_repo)?;
    thread::scope(|scope| {
        let mut jobs = Vec::with_capacity(readers);
        let mut results = Vec::with_capacity(readers);
        for _ in 0..readers {
            let (job_sender, job_receiver) = mpsc::channel::<Vec<(gix::ObjectId, Vec<CommitId>)>>();
            // A reader waits once it is two batches ahead, so that a slow `visit` does not hold the history twice.
            let (result_sender, result_receiver) = mpsc::sync_channel::<Result<Vec<Commit>>>(2);
            jobs.push(job_sender);
            results.push(result_receiver);
            scope.spawn(move || {
                let repo = repo.to_thread_local();
                for ids in job_receiver {
                    let commits = ids
                        .into_iter()
                        .map(|(id, parents)| read(&repo, id, parents))
                        .collect();
                    // The receiver is gone once `visit` breaks or a read fails.
                    if result_sender.send(commits).is_err() {
                        break;
                    }
                }
            });
        }
        let walker = scope.spawn(move || -> Result<()> {
            // No object cache, although gix suggests one for looking up each commit after yielding it:
            // a 4 MiB cache made the walk of rust-lang/rust 55% slower (3.82 s against 2.46 s).
            let walk = walker_repo
                .rev_walk(tips)
                .sorting(Sorting::DateOrder)
                .all()
                .context("starting the history walk")?;
            let mut pending = Vec::with_capacity(batch);
            let mut sent = 0;
            for info in walk {
                let info = info.context("walking the history")?;
                let parents = info.parent_ids().map(|id| CommitId(id.detach())).collect();
                pending.push((info.id, parents));
                if pending.len() == batch {
                    let ids = std::mem::replace(&mut pending, Vec::with_capacity(batch));
                    // The reader is gone once `visit` breaks or a read fails.
                    if jobs[sent % readers].send(ids).is_err() {
                        return Ok(());
                    }
                    sent += 1;
                }
            }
            if !pending.is_empty() {
                let _ = jobs[sent % readers].send(pending);
            }
            Ok(())
        });
        let visited = (|| {
            for reader in (0..readers).cycle() {
                // A reader's results end once the walk has ended and it has read its last batch.
                let Ok(commits) = results[reader].recv() else {
                    return Ok(());
                };
                for commit in commits? {
                    if visit(commit).is_break() {
                        return Ok(());
                    }
                }
            }
            Ok(())
        })();
        // The readers stop at their next batch, and then the walker at its next one.
        drop(results);
        let walked = walker
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        visited.and(walked)
    })
}

fn read(repo: &gix::Repository, id: gix::ObjectId, parents: Vec<CommitId>) -> Result<Commit> {
    let commit = repo
        .find_commit(id)
        .with_context(|| format!("reading commit {id}"))?;
    let author = commit
        .author()
        .with_context(|| format!("reading the author of {id}"))?;
    let message = commit
        .message()
        .with_context(|| format!("reading the message of {id}"))?;
    Ok(Commit {
        id: CommitId(id),
        parents,
        subject: message.summary().to_string(),
        author_name: author.name.to_string(),
        author_time: author.time().ok().map(|time| time.seconds),
    })
}

/// The commits that `git log --all` starts from, plus every stash, not only the latest.
/// References that cannot be read are skipped, as git skips them with "ignoring broken ref".
fn tips(repo: &gix::Repository) -> Result<Vec<gix::ObjectId>> {
    let mut tips = Vec::new();

    // The HEAD of every worktree, which is how `git log --all` reaches commits on no branch.
    let main = repo.main_repo().context("opening the main worktree")?;
    tips.extend(main.head_id().ok().map(|id| id.detach()));
    for worktree in main.worktrees().context("listing worktrees")? {
        if let Ok(worktree) = worktree.into_repo_with_possibly_inaccessible_worktree() {
            tips.extend(worktree.head_id().ok().map(|id| id.detach()));
        }
    }

    let references = repo.references().context("listing references")?;
    for reference in references.all().context("listing references")? {
        let Ok(mut reference) = reference else {
            continue;
        };
        let Ok(id) = reference.peel_to_id() else {
            continue;
        };
        // A tag can point at a tree or a blob, which have no place in the graph.
        let is_commit = repo
            .find_header(id)
            .is_ok_and(|header| header.kind() == gix::object::Kind::Commit);
        if is_commit {
            tips.push(id.detach());
        }
    }

    if let Ok(Some(stash)) = repo.try_find_reference("refs/stash") {
        let mut log = stash.log_iter();
        if let Ok(Some(entries)) = log.all() {
            tips.extend(entries.filter_map(Result::ok).map(|entry| entry.new_oid()));
        }
    }
    Ok(tips)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::io::Write as _;
    use std::process::{Command, Stdio};

    use super::*;

    /// 60 commits on three branches that merge back into `main` now and then, with dates out of step with the order they were made in,
    /// imported with `git fast-import` in one process.
    fn repository() -> tempfile::TempDir {
        let dir = tempfile::TempDir::new().unwrap();
        let git = |args: &[&str]| {
            Command::new("git")
                .args(args)
                .current_dir(dir.path())
                .output()
                .unwrap()
        };
        git(&["init", "-q", "-b", "main"]);
        let mut stream = String::new();
        let mut tip_of = [None::<usize>; 3];
        for mark in 1..=60_usize {
            let branch = mark % 3;
            let name = ["main", "one", "two"][branch];
            // Dates go back and forth, so that date order differs from the order of the marks.
            let time = 1_700_000_000 + (mark * 37 % 61) * 100;
            let _ = writeln!(stream, "commit refs/heads/{name}\nmark :{mark}");
            let _ = writeln!(stream, "author Ada <ada@example.com> {time} +0000");
            let _ = writeln!(stream, "committer Ada <ada@example.com> {time} +0000");
            let message = format!("commit {mark}");
            let _ = writeln!(stream, "data {}\n{message}", message.len());
            match tip_of[branch] {
                Some(parent) => {
                    let _ = writeln!(stream, "from :{parent}");
                }
                None if mark > 1 => {
                    let _ = writeln!(stream, "from :1");
                }
                None => {}
            }
            if branch == 0 && mark % 9 == 0 {
                for other in tip_of[1..].iter().flatten() {
                    let _ = writeln!(stream, "merge :{other}");
                }
            }
            tip_of[branch] = Some(mark);
            stream.push('\n');
        }
        let mut import = Command::new("git")
            .args(["fast-import", "--quiet"])
            .current_dir(dir.path())
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        import
            .stdin
            .take()
            .unwrap()
            .write_all(stream.as_bytes())
            .unwrap();
        assert!(import.wait().unwrap().success());
        assert!(
            git(&["commit-graph", "write", "--reachable"])
                .status
                .success()
        );
        dir
    }

    fn walk_ids(repo: &gix::ThreadSafeRepository, readers: usize, batch: usize) -> Vec<String> {
        let mut ids = Vec::new();
        walk_in_batches(repo, readers, batch, |commit| {
            ids.push(commit.id.to_string());
            ControlFlow::Continue(())
        })
        .unwrap();
        ids
    }

    #[test]
    fn batches_come_back_in_walk_order() {
        let dir = repository();
        let repo = gix::open(dir.path()).unwrap().into_sync();
        let output = Command::new("git")
            .args(["rev-list", "--date-order", "--all"])
            .current_dir(dir.path())
            .output()
            .unwrap();
        let git_order: Vec<String> = String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(git_order.len(), 60);
        assert_eq!(walk_ids(&repo, 1, BATCH), git_order);
        // 60 commits in batches of 7 leave a short last batch, and 4 readers each get several.
        assert_eq!(walk_ids(&repo, 4, 7), git_order);
        assert_eq!(walk_ids(&repo, 8, 1), git_order);
    }

    #[test]
    fn a_break_in_the_middle_of_a_batch_stops_the_walk() {
        let dir = repository();
        let repo = gix::open(dir.path()).unwrap().into_sync();
        let mut visited = 0;
        walk_in_batches(&repo, 3, 4, |_| {
            visited += 1;
            if visited == 10 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .unwrap();
        assert_eq!(visited, 10);
    }
}
