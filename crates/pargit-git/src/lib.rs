//! Git access for Pargit.
//!
//! Reads (history, refs, status, diff, blame) go through gix,
//! and writes and network operations go through the git CLI,
//! both behind one backend interface.
//! See `docs/decisions/0002-git-backend-hybrid.md`.
//!
//! This crate never depends on UI code.

mod history;

use std::path::Path;
use std::process::Command;

use anyhow::{Context as _, Result, bail};

pub use history::{Commit, CommitId, History};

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

    /// Whether the repository has a commit-graph file that gix can read.
    pub fn has_commit_graph(&self) -> bool {
        self.inner.to_thread_local().commit_graph().is_ok()
    }

    /// Writes a commit-graph file with `git commit-graph write --reachable` if the repository has none,
    /// and returns whether it wrote one.
    ///
    /// [`History`] streams commits only when it can read generation numbers from this file;
    /// without it, the walk reads the whole history before yielding the first commit.
    pub fn ensure_commit_graph(&self) -> Result<bool> {
        if self.has_commit_graph() {
            return Ok(false);
        }
        let git_dir = self.inner.to_thread_local().git_dir().to_owned();
        let output = Command::new("git")
            .arg("--git-dir")
            .arg(&git_dir)
            .args(["commit-graph", "write", "--reachable"])
            .output()
            .context("running git commit-graph write")?;
        if !output.status.success() {
            bail!(
                "git commit-graph write failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(true)
    }

    /// Starts a walk over every commit reachable from `HEAD`, any ref, or any stash,
    /// in date order: newest first, but never a parent before all of its children (`git log --date-order`).
    ///
    /// The walk holds a thread-local repository handle, so call this on the thread that consumes it.
    pub fn history(&self) -> Result<History> {
        History::new(self.inner.to_thread_local())
    }
}
