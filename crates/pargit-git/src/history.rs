//! The commit history walk behind the commit graph.

use std::fmt;

use anyhow::{Context as _, Result};
use gix::traverse::commit::topo::{Builder, Sorting};
use gix::traverse::commit::{Parents, Topo};

/// The id of a commit.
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
    pub parents: Vec<CommitId>,
    /// The first line of the message.
    pub subject: String,
    pub author_name: String,
    /// Seconds since the Unix epoch.
    pub author_time: i64,
}

type Walk = Topo<gix::OdbHandle, fn(&gix::oid) -> bool>;

/// Commits in date order, read one at a time.
/// Created by [`crate::Repository::history`].
pub struct History {
    repo: gix::Repository,
    walk: Walk,
}

impl History {
    pub(crate) fn new(repo: gix::Repository) -> Result<Self> {
        let tips = tips(&repo)?;
        let walk = Builder::new(repo.objects.clone())
            .with_tips(tips)
            .sorting(Sorting::DateOrder)
            .parents(Parents::All)
            .with_commit_graph(
                repo.commit_graph_if_enabled()
                    .context("reading the commit-graph")?,
            )
            .build()
            .context("starting the history walk")?;
        Ok(Self { repo, walk })
    }

    fn read(
        &self,
        id: gix::ObjectId,
        parents: impl IntoIterator<Item = gix::ObjectId>,
    ) -> Result<Commit> {
        let commit = self
            .repo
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
            parents: parents.into_iter().map(CommitId).collect(),
            subject: message.summary().to_string(),
            author_name: author.name.to_string(),
            author_time: author.time().map(|time| time.seconds).unwrap_or_default(),
        })
    }
}

impl Iterator for History {
    type Item = Result<Commit>;

    fn next(&mut self) -> Option<Self::Item> {
        let info = match self.walk.next()? {
            Ok(info) => info,
            Err(error) => {
                return Some(Err(
                    anyhow::Error::from(error).context("walking the history")
                ));
            }
        };
        Some(self.read(info.id, info.parent_ids))
    }
}

/// The commits that `git log --all` starts from, plus every stash, not only the latest.
fn tips(repo: &gix::Repository) -> Result<Vec<gix::ObjectId>> {
    let mut tips = Vec::new();
    if let Ok(head) = repo.head_id() {
        tips.push(head.detach());
    }
    let references = repo.references().context("listing references")?;
    for reference in references.all().context("listing references")? {
        let mut reference =
            reference.map_err(|error| anyhow::anyhow!("reading a reference: {error}"))?;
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
    if let Some(stash) = repo
        .try_find_reference("refs/stash")
        .context("reading refs/stash")?
    {
        let mut log = stash.log_iter();
        if let Some(entries) = log.all().context("reading the stash reflog")? {
            for entry in entries {
                tips.push(entry.context("reading the stash reflog")?.new_oid());
            }
        }
    }
    Ok(tips)
}
