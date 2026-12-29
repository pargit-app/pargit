//! The commit history walk behind the commit graph.

use std::fmt;
use std::num::NonZero;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;

use anyhow::{Context as _, Result, anyhow};
use gix::revision::walk::Sorting;

/// A commit's object id. Displays as full hexadecimal.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommitId(pub(crate) gix::ObjectId);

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

/// Commits in the first batch a reader reads.
/// Batches double from here, so that the first screen of rows waits for few reads.
const FIRST_BATCH_COMMITS: usize = 32;
const MAX_BATCH_COMMITS: usize = 256;
/// Reader threads at most.
/// On rust-lang/rust, reading the commits on one thread took 5.2 s, against 1.1 s for the walk alone.
/// With 8 readers the whole walk took 1.24 s, and 12 readers were no faster, since the walk itself is then the limit.
const MAX_READERS: usize = 8;

/// A batch of commits a reader has read, and the error that ended it early, if one did.
type ReadBatch = (Vec<Commit>, Option<anyhow::Error>);

/// Whether a history walk may read commits on all of its reader threads, or on one.
/// Busy readers slow the UI's first frames, likely because the CPU lowers every core's clock when many are busy:
/// on rust-lang/rust, 8 readers drew Pargit's first rows 315 ms after its window, and 1 reader 267 ms.
/// So a view keeps the walk to one reader until it has drawn its first screen, then lifts the limit.
/// Clones share the limit.
#[derive(Clone, Debug)]
pub struct ReaderLimit(Arc<AtomicBool>);

impl ReaderLimit {
    /// One reader, until [`Self::lift`] is called.
    pub fn one_reader() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    /// All readers from the start, for a walk that no view waits on.
    pub fn lifted() -> Self {
        Self(Arc::new(AtomicBool::new(true)))
    }

    /// Lets the walk read on all of its readers from its next batch on.
    pub fn lift(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_lifted(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Calls `visit` with each commit reachable from any `HEAD`, ref or stash, in date order,
/// until the history ends or `visit` breaks.
pub(crate) fn walk(
    repo: &gix::ThreadSafeRepository,
    reader_limit: &ReaderLimit,
    visit: impl FnMut(Commit) -> ControlFlow<()>,
) -> Result<()> {
    // The walker and the thread that calls `visit` are busy too, and the UI needs a core.
    let readers = thread::available_parallelism()
        .map_or(1, NonZero::get)
        .saturating_sub(2);
    walk_in_batches(
        repo,
        readers.clamp(1, MAX_READERS),
        FIRST_BATCH_COMMITS,
        MAX_BATCH_COMMITS,
        reader_limit,
        visit,
    )
}

/// One thread walks the commit ids in date order, which a commit-graph file answers without reading commits,
/// and hands them out in batches to `readers` threads, which read the commits:
/// to the first reader alone until `reader_limit` is lifted, and then to each reader in turn.
/// It tells this thread which reader got each batch, so that this thread takes the results back in order.
/// The first batch has `first_batch_commits`, and each one after has twice as many, up to `max_batch_commits`.
fn walk_in_batches(
    repo: &gix::ThreadSafeRepository,
    readers: usize,
    first_batch_commits: usize,
    max_batch_commits: usize,
    reader_limit: &ReaderLimit,
    mut visit: impl FnMut(Commit) -> ControlFlow<()>,
) -> Result<()> {
    let walker_repo = repo.to_thread_local();
    let tips = tips(&walker_repo)?;
    thread::scope(|scope| {
        // The reader of each batch, in walk order.
        let (order_sender, order_receiver) = mpsc::channel::<usize>();
        let mut jobs = Vec::with_capacity(readers);
        let mut results = Vec::with_capacity(readers);
        for _ in 0..readers {
            // A reader holds at most two batches in each direction,
            // so that neither a fast walk nor a slow `visit` piles up the history in a queue.
            // The reader that this thread waits on always has room for its result, so the queues cannot deadlock.
            let (job_sender, job_receiver) =
                mpsc::sync_channel::<Vec<(gix::ObjectId, Vec<CommitId>)>>(2);
            let (result_sender, result_receiver) = mpsc::sync_channel::<ReadBatch>(2);
            jobs.push(job_sender);
            results.push(result_receiver);
            scope.spawn(move || {
                // No object cache, although gix suggests one for looking up each commit after the walk yields it:
                // a 4 MiB cache made the walk of rust-lang/rust 55% slower (3.82 s against 2.46 s),
                // measured when one thread both walked and read.
                let repo = repo.to_thread_local();
                for ids in job_receiver {
                    let mut commits = Vec::with_capacity(ids.len());
                    let mut error = None;
                    for (id, parents) in ids {
                        match read(&repo, id, parents) {
                            Ok(commit) => commits.push(commit),
                            Err(read_error) => {
                                error = Some(read_error);
                                break;
                            }
                        }
                    }
                    let failed = error.is_some();
                    // The receiver is gone once `visit` breaks or a read fails.
                    if result_sender.send((commits, error)).is_err() || failed {
                        break;
                    }
                }
            });
        }
        let walker = scope.spawn(move || -> Result<()> {
            let walk = walker_repo
                .rev_walk(tips)
                .sorting(Sorting::DateOrder)
                .all()
                .context("starting the history walk")?;
            let mut commits_per_batch = first_batch_commits;
            let mut pending = Vec::with_capacity(commits_per_batch);
            let mut next_reader = 0;
            // Returns false once the reader is gone, which it is once `visit` breaks or a read fails.
            let mut send = |ids| {
                let reader = if reader_limit.is_lifted() {
                    next_reader = (next_reader + 1) % readers;
                    next_reader
                } else {
                    0
                };
                jobs[reader].send(ids).is_ok() && order_sender.send(reader).is_ok()
            };
            for info in walk {
                let info = match info.context("walking the history") {
                    Ok(info) => info,
                    Err(error) => {
                        // The commits found before the failure are still read and visited.
                        if !pending.is_empty() {
                            send(pending);
                        }
                        return Err(error);
                    }
                };
                let parents = info.parent_ids().map(|id| CommitId(id.detach())).collect();
                pending.push((info.id, parents));
                if pending.len() == commits_per_batch {
                    commits_per_batch = (commits_per_batch * 2).min(max_batch_commits);
                    let ids =
                        std::mem::replace(&mut pending, Vec::with_capacity(commits_per_batch));
                    if !send(ids) {
                        return Ok(());
                    }
                }
            }
            if !pending.is_empty() {
                send(pending);
            }
            Ok(())
        });
        let visited = (|| {
            // The order ends once the walk has ended.
            for reader in order_receiver {
                #[cfg(test)]
                tests::BATCH_READERS.with_borrow_mut(|readers| readers.push(reader));
                // A reader's results end early only if it panicked, which the scope then raises.
                let Ok((commits, error)) = results[reader].recv() else {
                    return Ok(ControlFlow::Continue(()));
                };
                for commit in commits {
                    if visit(commit).is_break() {
                        return Ok(ControlFlow::Break(()));
                    }
                }
                if let Some(error) = error {
                    return Err(error);
                }
            }
            Ok(ControlFlow::Continue(()))
        })();
        // The readers stop at their next batch, and then the walker at its next one.
        drop(results);
        let walked = walker
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        match visited? {
            // An error the walker met after `visit` stopped it is not the caller's.
            ControlFlow::Break(()) => Ok(()),
            ControlFlow::Continue(()) => walked,
        }
    })
}

pub(crate) fn find(repo: &gix::ThreadSafeRepository, revision: &str) -> Result<Commit> {
    let repo = repo.to_thread_local();
    let commit = repo
        .rev_parse_single(revision)
        .map_err(|error| anyhow!("{error}"))
        .and_then(|id| {
            id.object()
                .map_err(|error| anyhow!("{error}"))?
                .peel_to_commit()
                .map_err(|error| anyhow!("{error}"))
        })
        .with_context(|| format!("finding the commit {revision}"))?;
    let parents = commit
        .parent_ids()
        .map(|id| CommitId(id.detach()))
        .collect();
    read(&repo, commit.id, parents)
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
    use std::cell::RefCell;
    use std::fmt::Write as _;
    use std::fs;
    use std::io::Write as _;
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::sync::OnceLock;

    use super::*;

    thread_local! {
        /// The reader of each batch, in walk order, as the thread that runs `visit` takes them back.
        pub(super) static BATCH_READERS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    }

    /// 60 commits on three branches that merge back into `main` now and then, with dates out of step with the order they were made in,
    /// imported with `git fast-import` in one process.
    fn repository() -> tempfile::TempDir {
        let dir = tempfile::TempDir::new().unwrap();
        let run = |args: &[&str]| git(dir.path()).args(args).output().unwrap();
        run(&["init", "-q", "-b", "main"]);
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
        // Every object in its own file, as fast-import leaves imports under this many objects anyway,
        // so that a test can delete one.
        let mut import = git(dir.path())
            .args([
                "-c",
                "fastimport.unpackLimit=1000",
                "fast-import",
                "--quiet",
            ])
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
            run(&["commit-graph", "write", "--reachable"])
                .status
                .success()
        );
        dir
    }

    /// Git in `dir`, without the variables that point git at a repository (`git rev-parse --local-env-vars`).
    /// Git sets `GIT_DIR` for the hooks it runs,
    /// so under the pre-push hook these commands would otherwise run on Pargit's own repository.
    /// It reads no system or global configuration either.
    fn git(dir: &Path) -> Command {
        static REPOSITORY_VARIABLES: OnceLock<Vec<String>> = OnceLock::new();
        let variables = REPOSITORY_VARIABLES.get_or_init(|| {
            let output = Command::new("git")
                .args(["rev-parse", "--local-env-vars"])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "git rev-parse --local-env-vars failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8(output.stdout)
                .unwrap()
                .lines()
                .map(str::to_owned)
                .collect()
        });
        let mut command = Command::new("git");
        command.current_dir(dir);
        for variable in variables {
            command.env_remove(variable);
        }
        command.env("GIT_CONFIG_NOSYSTEM", "1");
        command.env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        );
        command
    }

    /// Under the pre-push hook, `GIT_DIR` names Pargit's own repository.
    #[test]
    fn git_drops_the_repository_that_a_hook_names() {
        let dir = tempfile::TempDir::new().unwrap();
        let command = git(dir.path());
        assert!(
            command
                .get_envs()
                .any(|(name, value)| name == "GIT_DIR" && value.is_none())
        );
    }

    /// The order `git rev-list --date-order --all` gives.
    fn git_date_order(dir: &Path) -> Vec<String> {
        let output = git(dir)
            .args(["rev-list", "--date-order", "--all"])
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// Deletes a file that git made read-only, which Windows refuses to delete as it is.
    fn remove(path: &Path) {
        let mut permissions = fs::metadata(path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(path, permissions).unwrap();
        fs::remove_file(path).unwrap();
    }

    fn remove_object(dir: &Path, id: &str) {
        remove(&dir.join(".git/objects").join(&id[..2]).join(&id[2..]));
    }

    /// The ids that the walk gives `visit`, and the error it ends with, if any.
    fn walk_ids(
        repo: &gix::ThreadSafeRepository,
        readers: usize,
        first_batch_commits: usize,
        max_batch_commits: usize,
    ) -> (Vec<String>, Result<()>) {
        let mut ids = Vec::new();
        let walked = walk_in_batches(
            repo,
            readers,
            first_batch_commits,
            max_batch_commits,
            &ReaderLimit::lifted(),
            |commit| {
                ids.push(commit.id.to_string());
                ControlFlow::Continue(())
            },
        );
        (ids, walked)
    }

    #[test]
    fn batches_come_back_in_walk_order() {
        let dir = repository();
        let repo = gix::open(dir.path()).unwrap().into_sync();
        let git_order = git_date_order(dir.path());
        assert_eq!(git_order.len(), 60);
        // One batch; batches of 1, 2, 4 and then 7, which leave a short last batch over 4 readers; and batches of 1.
        for (readers, first, max) in [(1, 64, 64), (4, 1, 7), (8, 1, 1)] {
            let (ids, walked) = walk_ids(&repo, readers, first, max);
            walked.unwrap();
            assert_eq!(
                ids, git_order,
                "{readers} readers, batches of {first} to {max}"
            );
        }
    }

    #[test]
    fn a_walk_kept_to_one_reader_keeps_its_order_when_the_limit_is_lifted() {
        let dir = repository();
        let repo = gix::open(dir.path()).unwrap().into_sync();
        let git_order = git_date_order(dir.path());
        for lift_after in [None, Some(0), Some(10)] {
            let reader_limit = ReaderLimit::one_reader();
            let mut ids = Vec::new();
            BATCH_READERS.with_borrow_mut(Vec::clear);
            walk_in_batches(&repo, 4, 1, 7, &reader_limit, |commit| {
                if Some(ids.len()) == lift_after {
                    reader_limit.lift();
                }
                ids.push(commit.id.to_string());
                ControlFlow::Continue(())
            })
            .unwrap();
            assert_eq!(ids, git_order, "lifted after {lift_after:?} commits");
            // Batches of 1, 2 and 4 hold the first 7 commits, and every batch after holds 7.
            let readers = BATCH_READERS.take();
            assert_eq!(readers.len(), 3 + 53_usize.div_ceil(7));
            match lift_after {
                None => assert!(readers.iter().all(|&reader| reader == 0), "{readers:?}"),
                // The walker runs ahead of `visit`, so batches it handed out before the lift went to the first reader.
                Some(_) => {
                    assert_eq!(readers[0], 0);
                    assert!(readers.iter().any(|&reader| reader != 0), "{readers:?}");
                }
            }
        }
    }

    #[test]
    fn a_break_in_the_middle_of_a_batch_stops_the_walk() {
        let dir = repository();
        let repo = gix::open(dir.path()).unwrap().into_sync();
        let mut visited = 0;
        walk_in_batches(&repo, 3, 4, 4, &ReaderLimit::lifted(), |_| {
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

    #[test]
    fn a_commit_a_reader_cannot_read_ends_the_walk_after_the_commits_before_it() {
        let dir = repository();
        let git_order = git_date_order(dir.path());
        remove_object(dir.path(), &git_order[30]);
        let repo = gix::open(dir.path()).unwrap().into_sync();
        for (readers, first, max) in [(1, 64, 64), (4, 1, 7)] {
            let (ids, walked) = walk_ids(&repo, readers, first, max);
            let error = format!("{:#}", walked.unwrap_err());
            assert!(error.contains(&git_order[30]), "{error}");
            assert_eq!(ids, git_order[..30]);
        }
    }
}
