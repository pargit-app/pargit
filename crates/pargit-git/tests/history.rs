//! The history walk, checked against `git rev-list --date-order` on repositories built by the tests.

use std::path::Path;
use std::process::Command;

use pargit_git::{CommitId, Repository};
use tempfile::TempDir;

/// Commit times in the tests are seconds after this one.
const BASE_TIME: i64 = 1_700_000_000;

/// A repository in a temporary directory, built with the git CLI.
struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let fixture = Self {
            dir: TempDir::new().unwrap(),
        };
        fixture.git(&["init", "-q", "-b", "main"]);
        fixture
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Runs git with a fixed identity, so that commits do not depend on the machine's configuration.
    fn git_at(&self, time: i64, args: &[&str]) -> String {
        let date = format!("@{} +0000", BASE_TIME + time);
        let output = Command::new("git")
            .args(args)
            .current_dir(self.path())
            .env("GIT_AUTHOR_NAME", "Ada")
            .env("GIT_AUTHOR_EMAIL", "ada@example.com")
            .env("GIT_COMMITTER_NAME", "Ada")
            .env("GIT_COMMITTER_EMAIL", "ada@example.com")
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
            )
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn git(&self, args: &[&str]) -> String {
        self.git_at(0, args)
    }

    /// Commits a change to `file` at `time` and returns the new commit's id.
    fn commit(&self, time: i64, file: &str, message: &str) -> String {
        std::fs::write(self.path().join(file), format!("{message}\n")).unwrap();
        self.git_at(time, &["add", file]);
        self.git_at(time, &["commit", "-q", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// The order `git rev-list --date-order` gives from all refs and the extra `tips`.
    fn git_date_order(&self, tips: &[&str]) -> Vec<String> {
        let mut args = vec!["rev-list", "--date-order", "--all"];
        args.extend_from_slice(tips);
        self.git(&args).lines().map(str::to_owned).collect()
    }
}

fn walk(path: &Path) -> Vec<pargit_git::Commit> {
    Repository::open(path)
        .unwrap()
        .history()
        .unwrap()
        .collect::<anyhow::Result<_>>()
        .unwrap()
}

fn ids(commits: &[pargit_git::Commit]) -> Vec<String> {
    commits.iter().map(|commit| commit.id.to_string()).collect()
}

/// Two branches merged, a branch whose tip's parent has a later date than the tip,
/// an annotated tag, a tag pointing at a tree, and two stashes.
fn branchy_repo() -> (Fixture, String) {
    let repo = Fixture::new();
    repo.commit(100, "a", "root");
    repo.commit(200, "a", "main two");
    repo.git(&["switch", "-q", "-c", "feature"]);
    repo.commit(150, "b", "feature one");
    repo.commit(400, "b", "feature two");
    repo.git(&["switch", "-q", "main"]);
    repo.commit(300, "a", "main three");
    repo.git_at(
        500,
        &["merge", "-q", "--no-ff", "-m", "merge feature", "feature"],
    );
    repo.git_at(500, &["tag", "-a", "-m", "release", "v1"]);
    let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
    repo.git(&["tag", "tree-tag", &tree]);

    // The parent is dated after its child, as after a rebase with a skewed clock.
    repo.git(&["switch", "-q", "-c", "skewed", "main"]);
    repo.commit(900, "c", "skewed parent");
    repo.commit(600, "c", "skewed child");
    repo.git(&["switch", "-q", "main"]);

    std::fs::write(repo.path().join("a"), "first stash\n").unwrap();
    repo.git_at(700, &["stash", "push", "-q", "-m", "first"]);
    let first_stash = repo.git(&["rev-parse", "stash@{0}"]);
    std::fs::write(repo.path().join("a"), "second stash\n").unwrap();
    repo.git_at(800, &["stash", "push", "-q", "-m", "second"]);
    (repo, first_stash)
}

#[test]
fn walks_all_refs_and_stashes_in_git_date_order() {
    let (repo, first_stash) = branchy_repo();
    assert_eq!(
        ids(&walk(repo.path())),
        repo.git_date_order(&[&first_stash])
    );
}

#[test]
fn walks_the_same_order_with_a_commit_graph() {
    let (repo, first_stash) = branchy_repo();
    let opened = Repository::open(repo.path()).unwrap();
    assert!(!opened.has_commit_graph());
    assert!(opened.ensure_commit_graph().unwrap());
    assert!(opened.has_commit_graph());
    assert!(
        !opened.ensure_commit_graph().unwrap(),
        "a second call writes nothing"
    );
    assert_eq!(
        ids(&walk(repo.path())),
        repo.git_date_order(&[&first_stash])
    );
}

#[test]
fn never_shows_a_parent_before_its_child() {
    let (repo, _) = branchy_repo();
    let commits = walk(repo.path());
    let position = |id: &CommitId| commits.iter().position(|commit| &commit.id == id);
    for (index, commit) in commits.iter().enumerate() {
        for parent in &commit.parents {
            assert!(
                position(parent).unwrap() > index,
                "{parent} shown before its child {}",
                commit.id
            );
        }
    }
}

#[test]
fn reads_subject_author_time_and_parents() {
    let repo = Fixture::new();
    let root = repo.commit(100, "a", "root");
    repo.git(&["switch", "-q", "-c", "feature"]);
    let feature = repo.commit(200, "b", "feature");
    repo.git(&["switch", "-q", "main"]);
    let main = repo.commit(300, "a", "main");
    repo.git_at(
        400,
        &[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "merge feature\n\nbody text",
            "feature",
        ],
    );

    let commits = walk(repo.path());
    let merge = &commits[0];
    assert_eq!(merge.subject, "merge feature");
    assert_eq!(merge.author_name, "Ada");
    assert_eq!(merge.author_time, BASE_TIME + 400);
    let parents: Vec<String> = merge.parents.iter().map(ToString::to_string).collect();
    assert_eq!(parents, [main, feature]);
    assert_eq!(
        commits.last().unwrap().id,
        CommitId::from_hex(&root).unwrap()
    );
    assert!(commits.last().unwrap().parents.is_empty());
}

#[test]
fn walks_nothing_in_an_empty_repository() {
    let repo = Fixture::new();
    assert!(walk(repo.path()).is_empty());
}

#[test]
fn walks_commits_made_after_the_commit_graph_was_written() {
    let (repo, first_stash) = branchy_repo();
    Repository::open(repo.path())
        .unwrap()
        .ensure_commit_graph()
        .unwrap();
    repo.commit(1000, "d", "after the graph");
    repo.git(&["switch", "-q", "feature"]);
    repo.commit(1100, "b", "feature after the graph");
    assert_eq!(
        ids(&walk(repo.path())),
        repo.git_date_order(&[&first_stash])
    );
}
