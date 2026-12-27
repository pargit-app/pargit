//! The commit history walk behind the commit graph.

use std::fmt;
use std::ops::ControlFlow;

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

/// Calls `visit` with each commit reachable from any `HEAD`, ref or stash, in date order,
/// until the history ends or `visit` breaks.
pub(crate) fn walk(
    repo: &gix::Repository,
    mut visit: impl FnMut(Commit) -> ControlFlow<()>,
) -> Result<()> {
    // No object cache, although gix suggests one for looking up each commit after yielding it:
    // a 4 MiB cache made the walk of rust-lang/rust 55% slower (3.82 s against 2.46 s).
    let walk = repo
        .rev_walk(tips(repo)?)
        .sorting(Sorting::DateOrder)
        .all()
        .context("starting the history walk")?;
    for info in walk {
        let info = info.context("walking the history")?;
        let parents = info.parent_ids().map(|id| CommitId(id.detach())).collect();
        let commit = info
            .object()
            .with_context(|| format!("reading commit {}", info.id))?;
        let author = commit
            .author()
            .with_context(|| format!("reading the author of {}", info.id))?;
        let message = commit
            .message()
            .with_context(|| format!("reading the message of {}", info.id))?;
        let commit = Commit {
            id: CommitId(info.id),
            parents,
            subject: message.summary().to_string(),
            author_name: author.name.to_string(),
            author_time: author.time().ok().map(|time| time.seconds),
        };
        if visit(commit).is_break() {
            break;
        }
    }
    Ok(())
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
