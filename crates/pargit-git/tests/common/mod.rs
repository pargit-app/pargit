//! The helpers the test files share.
// Each test file uses a different part of them.
#![allow(dead_code)]

use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use tempfile::TempDir;

/// Commit times in the tests are seconds after this one.
pub const BASE_TIME: i64 = 1_700_000_000;

/// Git in `dir`, without the variables that point git at a repository (`git rev-parse --local-env-vars`).
/// Git sets `GIT_DIR` for the hooks it runs,
/// so under the pre-push hook these commands would otherwise run on Pargit's own repository.
/// It reads no system or global configuration either.
pub fn git(dir: &Path) -> Command {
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
    command.env("GIT_CONFIG_NOSYSTEM", "1").env(
        "GIT_CONFIG_GLOBAL",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
    );
    command
}

/// A repository in a temporary directory, built with the git CLI.
pub struct Fixture {
    dir: TempDir,
}

impl Fixture {
    pub fn new() -> Self {
        let fixture = Self::empty_dir();
        fixture.git(&["init", "-q", "-b", "main"]);
        fixture
    }

    pub fn empty_dir() -> Self {
        Self {
            dir: TempDir::new().unwrap(),
        }
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Runs git with a fixed identity, so that commits do not depend on the machine's configuration.
    pub fn git_at(&self, time: i64, args: &[&str]) -> String {
        let date = format!("@{} +0000", BASE_TIME + time);
        let output = git(self.path())
            .args(args)
            .env("GIT_AUTHOR_NAME", "Ada")
            .env("GIT_AUTHOR_EMAIL", "ada@example.com")
            .env("GIT_COMMITTER_NAME", "Ada")
            .env("GIT_COMMITTER_EMAIL", "ada@example.com")
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    pub fn git(&self, args: &[&str]) -> String {
        self.git_at(0, args)
    }

    /// Git's output as it wrote it, for comparing whole patches.
    pub fn git_output(&self, args: &[&str]) -> String {
        let output = git(self.path()).args(args).output().unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    /// Commits a change to `file` at `time` and returns the new commit's id.
    pub fn commit(&self, time: i64, file: &str, message: &str) -> String {
        std::fs::write(self.path().join(file), format!("{message}\n")).unwrap();
        self.git_at(time, &["add", file]);
        self.git_at(time, &["commit", "-q", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// The order `git rev-list --date-order` gives from all refs and the extra `tips`.
    pub fn git_date_order(&self, tips: &[&str]) -> Vec<String> {
        let mut args = vec!["rev-list", "--date-order", "--all"];
        args.extend_from_slice(tips);
        self.git(&args).lines().map(str::to_owned).collect()
    }
}
