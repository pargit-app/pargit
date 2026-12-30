//! Git access for Pargit.
//!
//! Reads (history, refs, status, diff, blame) go through gix,
//! and writes and network operations go through the git CLI,
//! both behind one backend interface.
//! See `docs/decisions/0002-git-backend-hybrid.md`.
//!
//! This crate never depends on UI code.

mod diff;
mod history;

use std::ops::ControlFlow;
use std::path::Path;
use std::process::Command;

use anyhow::{Context as _, Result, bail};

pub use diff::{DiffOptions, FileChange, FileDiff};
pub use history::{Commit, CommitId, ReaderLimit};

/// A repository opened for reading.
/// Cloning it is cheap, and it can be sent to the thread that walks its history.
#[derive(Clone)]
pub struct Repository {
    inner: gix::ThreadSafeRepository,
}

impl Repository {
    /// Opens the repository at `path`, which is its working tree or its `.git` directory.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let repo = gix::open(path)
            .with_context(|| format!("opening the repository at {}", path.display()))?;
        Ok(Self {
            inner: repo.into_sync(),
        })
    }

    /// Opens the repository that `path` is in, searching its parent directories as git does.
    pub fn discover(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let repo = gix::discover(path)
            .with_context(|| format!("finding a repository at or above {}", path.display()))?;
        Ok(Self {
            inner: repo.into_sync(),
        })
    }

    /// Whether the history walk can use a commit-graph file.
    /// It cannot when there is none, when `core.commitGraph` is false,
    /// or when the history is shallow or has replaced objects, which git's commit-graph does not support.
    pub fn has_commit_graph(&self) -> bool {
        matches!(
            self.inner.to_thread_local().commit_graph_if_enabled(),
            Ok(Some(_))
        )
    }

    /// Whether the repository has a ref; one without commits has none.
    /// When the refs cannot be read, it says yes, so that callers go on to report why.
    pub fn has_refs(&self) -> bool {
        let repo = self.inner.to_thread_local();
        repo.references()
            .ok()
            .and_then(|references| references.all().ok().map(|mut all| all.next().is_some()))
            .unwrap_or(true)
    }

    /// Whether a commit-graph file written now would let the history walk stream:
    /// the walk has none to use, and the repository has a ref,
    /// is not shallow, has no replaced objects, and does not set `core.commitGraph` to false.
    /// gix uses no commit-graph file in a shallow repository or one with replaced objects, as git does.
    pub fn needs_commit_graph(&self) -> bool {
        if self.has_commit_graph() {
            return false;
        }
        let repo = self.inner.to_thread_local();
        let disabled = repo.config_snapshot().boolean("core.commitGraph") == Some(false);
        let replaced = !repo.objects.ignore_replacements
            && repo.objects.store_ref().replacements().next().is_some();
        // `--reachable` writes nothing without a ref to start from.
        self.has_refs() && !disabled && !replaced && !repo.is_shallow().unwrap_or(false)
    }

    /// Writes a commit-graph file with `git commit-graph write --reachable` when [`Self::needs_commit_graph`],
    /// and returns whether it wrote one that the walk can use.
    ///
    /// The walk streams commits only with this file's generation numbers;
    /// without it, it reads the whole history before reporting the first commit.
    pub fn ensure_commit_graph(&self) -> Result<bool> {
        if !self.needs_commit_graph() {
            return Ok(false);
        }
        self.write_commit_graph()
    }

    /// Writes a commit-graph file with `git commit-graph write --reachable`, without checking [`Self::needs_commit_graph`] first,
    /// and returns whether the walk can use one now.
    pub fn write_commit_graph(&self) -> Result<bool> {
        let repo = self.inner.to_thread_local();
        let output = git(repo.git_dir())
            .args(["commit-graph", "write", "--reachable"])
            .output()
            .context("running git commit-graph write")?;
        if !output.status.success() {
            bail!(
                "git commit-graph write failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        // git exits successfully without writing when the history does not support a commit-graph.
        Ok(self.has_commit_graph())
    }

    /// Calls `visit` with each commit reachable from the `HEAD` of any worktree, any ref, or any stash,
    /// in date order: newest first, but never a parent before all of its children (`git log --date-order`).
    /// The walk stops early when `visit` returns [`ControlFlow::Break`].
    ///
    /// With a commit-graph (see [`Self::ensure_commit_graph`]), commits arrive while the walk goes on,
    /// in batches of up to 256 as reader threads read them, so run this on a background thread and pass them on from `visit`.
    /// The walk and the reads take up to 9 threads of their own, for as long as this call runs,
    /// and read on one thread until `reader_limit` is lifted;
    /// `visit` runs on the calling thread.
    /// When the walk fails, `visit` still gets every commit found before the failure.
    pub fn walk_history(
        &self,
        reader_limit: &ReaderLimit,
        visit: impl FnMut(Commit) -> ControlFlow<()>,
    ) -> Result<()> {
        history::walk(&self.inner, reader_limit, visit)
    }

    /// The changes `commit` made to its first parent, or to an empty tree for a root commit, one entry per file in path order.
    /// Each patch is the file's part of `git diff --full-index <first parent> <commit>`,
    /// with renames found as the repository's configuration asks.
    /// In long, repetitive files the diff can pair lines differently from git's own:
    /// on the 2.9 MB generated file of rust-lang/rust commit `3b93df83b2b`, it marked 1,371 fewer lines on each side.
    pub fn commit_diff(&self, commit: CommitId, options: &DiffOptions) -> Result<Vec<FileDiff>> {
        diff::commit_diff(&self.inner, commit, options)
    }

    /// The commit that `revision` names, as `git rev-parse <revision>^{commit}` finds it:
    /// a full or abbreviated id, a branch or tag, or an expression such as `HEAD~2`.
    pub fn find_commit(&self, revision: &str) -> Result<Commit> {
        history::find(&self.inner, revision)
    }
}

/// The variables that move a repository's parts: its git directory, objects, index or working tree.
/// Git sets `GIT_DIR` and `GIT_INDEX_FILE` for the hooks it runs,
/// and `GIT_OBJECT_DIRECTORY` for those that check a push it receives.
/// The others that `git rev-parse --local-env-vars` lists, such as `GIT_NO_REPLACE_OBJECTS` or `GIT_CONFIG_COUNT`,
/// stay, since gix honors them in this process too, and git keeps the config ones when it starts git for another repository.
const REPOSITORY_LOCATION_VARIABLES: [&str; 8] = [
    "GIT_DIR",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_INDEX_FILE",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_PREFIX",
];

/// Git for the repository at `git_dir`, without [`REPOSITORY_LOCATION_VARIABLES`]:
/// `--git-dir` replaces only `GIT_DIR`,
/// so a `GIT_OBJECT_DIRECTORY` left in place would send the command to another repository's objects.
/// A command that needs a working tree must pass `--work-tree` as well.
fn git(git_dir: &Path) -> Command {
    let mut command = Command::new("git");
    command.arg("--git-dir").arg(git_dir);
    for variable in REPOSITORY_LOCATION_VARIABLES {
        command.env_remove(variable);
    }
    command
}
