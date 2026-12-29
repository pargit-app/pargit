//! `DiffLoader` on a small repository made with git.

use std::fs;

use futures::executor::block_on;
use pargit_core::diff::{DiffLoader, DiffRequest};
use pargit_git::{CommitId, DiffOptions, FileChange, Repository};

mod common;
use common::git;

fn run(dir: &std::path::Path, args: &[&str]) -> String {
    let output = git(dir).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// A repository with one commit that adds `a.txt`, and that commit.
fn repository() -> (tempfile::TempDir, CommitId) {
    let dir = tempfile::tempdir().unwrap();
    run(dir.path(), &["init", "-q", "-b", "main"]);
    fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
    run(dir.path(), &["add", "a.txt"]);
    run(
        dir.path(),
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-q",
            "-m",
            "add a.txt",
        ],
    );
    let head = run(dir.path(), &["rev-parse", "HEAD"]);
    (dir, CommitId::from_hex(head.trim()).unwrap())
}

fn request(commit: CommitId) -> DiffRequest {
    DiffRequest {
        commit,
        options: DiffOptions::default(),
    }
}

#[test]
fn loads_the_diff_of_a_commit() {
    let (dir, commit) = repository();
    let loader = DiffLoader::new(Repository::open(dir.path()).unwrap()).unwrap();
    let files = block_on(loader.load(request(commit))).unwrap().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "a.txt");
    assert_eq!(files[0].change, FileChange::Added);
    assert_eq!(files[0].lines_added, 2);
}

#[test]
fn reports_a_commit_that_is_not_in_the_repository() {
    let (dir, _) = repository();
    let loader = DiffLoader::new(Repository::open(dir.path()).unwrap()).unwrap();
    let missing = CommitId::from_hex(&"1".repeat(40)).unwrap();
    let error = block_on(loader.load(request(missing)))
        .unwrap()
        .unwrap_err();
    assert!(error.contains("1111111"), "{error}");
}

/// The first request is computed or dropped, depending on whether the thread took it before the second came;
/// either way its receiver ends, and the second is answered.
#[test]
fn answers_the_latest_of_requests_that_come_together() {
    let (dir, commit) = repository();
    let loader = DiffLoader::new(Repository::open(dir.path()).unwrap()).unwrap();
    let first = loader.load(request(commit));
    let latest = loader.load(DiffRequest {
        commit,
        options: DiffOptions {
            context_lines: 1,
            ..DiffOptions::default()
        },
    });
    if let Ok(result) = block_on(first) {
        assert!(result.is_ok());
    }
    assert_eq!(block_on(latest).unwrap().unwrap().len(), 1);
}
