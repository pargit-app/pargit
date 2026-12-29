//! The history walk, checked against `git rev-list --date-order` on repositories built by the tests.

use std::ops::ControlFlow;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use pargit_git::{CommitId, ReaderLimit, Repository};
use tempfile::TempDir;

/// Commit times in the tests are seconds after this one.
const BASE_TIME: i64 = 1_700_000_000;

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
    command.env("GIT_CONFIG_NOSYSTEM", "1").env(
        "GIT_CONFIG_GLOBAL",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
    );
    command
}

/// Under the pre-push hook, `GIT_DIR` names Pargit's own repository.
#[test]
fn git_drops_the_repository_that_a_hook_names() {
    let dir = TempDir::new().unwrap();
    let command = git(dir.path());
    assert!(
        command
            .get_envs()
            .any(|(name, value)| name == "GIT_DIR" && value.is_none())
    );
}

/// A repository in a temporary directory, built with the git CLI.
struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let fixture = Self::empty_dir();
        fixture.git(&["init", "-q", "-b", "main"]);
        fixture
    }

    fn empty_dir() -> Self {
        Self {
            dir: TempDir::new().unwrap(),
        }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Runs git with a fixed identity, so that commits do not depend on the machine's configuration.
    fn git_at(&self, time: i64, args: &[&str]) -> String {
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
    let mut commits = Vec::new();
    Repository::open(path)
        .unwrap()
        .walk_history(&ReaderLimit::lifted(), |commit| {
            commits.push(commit);
            ControlFlow::Continue(())
        })
        .unwrap();
    commits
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

/// Git sets `GIT_DIR` and `GIT_INDEX_FILE` for the hooks it runs,
/// and `GIT_OBJECT_DIRECTORY` for those that check a push it receives.
/// The test runs again in a child process with them pointing at another repository,
/// since setting them in this process would reach the tests that run beside it.
#[test]
fn writes_the_commit_graph_into_its_own_repository_under_a_hook() {
    /// Names the repository that the child process opens.
    const CHILD_REPOSITORY: &str = "PARGIT_TEST_CHILD_REPOSITORY";

    if let Some(path) = std::env::var_os(CHILD_REPOSITORY) {
        assert!(
            Repository::open(path)
                .unwrap()
                .ensure_commit_graph()
                .unwrap()
        );
        return;
    }
    let repo = Fixture::new();
    repo.commit(100, "a", "root");
    let hook_repo = Fixture::new();
    hook_repo.commit(100, "a", "the hook's repository");
    let hook_git_dir = hook_repo.path().join(".git");

    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "writes_the_commit_graph_into_its_own_repository_under_a_hook",
            "--exact",
        ])
        .env(CHILD_REPOSITORY, repo.path())
        .env("GIT_DIR", &hook_git_dir)
        .env("GIT_INDEX_FILE", hook_git_dir.join("index"))
        .env("GIT_OBJECT_DIRECTORY", hook_git_dir.join("objects"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "the child process failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(Repository::open(repo.path()).unwrap().has_commit_graph());
    assert!(
        !Repository::open(hook_repo.path())
            .unwrap()
            .has_commit_graph()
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
    assert_eq!(merge.author_time, Some(BASE_TIME + 400));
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
fn discovers_the_repository_from_a_subdirectory() {
    let repo = Fixture::new();
    repo.git(&["commit", "-q", "--allow-empty", "-m", "first"]);
    let subdirectory = repo.path().join("src").join("deep");
    std::fs::create_dir_all(&subdirectory).unwrap();

    assert!(
        Repository::open(&subdirectory).is_err(),
        "open takes the repository's own directory"
    );
    let mut subjects = Vec::new();
    Repository::discover(&subdirectory)
        .unwrap()
        .walk_history(&ReaderLimit::lifted(), |commit| {
            subjects.push(commit.subject);
            ControlFlow::Continue(())
        })
        .unwrap();
    assert_eq!(subjects, ["first"]);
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

#[test]
fn stops_when_visit_breaks() {
    let (repo, _) = branchy_repo();
    let mut visited = 0;
    Repository::open(repo.path())
        .unwrap()
        .walk_history(&ReaderLimit::lifted(), |_| {
            visited += 1;
            if visited == 3 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .unwrap();
    assert_eq!(visited, 3);
}

#[test]
fn ends_a_shallow_clone_at_its_boundary() {
    let (origin, _) = branchy_repo();
    let clone = Fixture::empty_dir();
    let url = format!("file://{}", origin.path().display()).replace('\\', "/");
    clone.git(&[
        "clone",
        "-q",
        "--depth",
        "2",
        "--no-single-branch",
        &url,
        ".",
    ]);
    assert_eq!(ids(&walk(clone.path())), clone.git_date_order(&[]));

    let opened = Repository::open(clone.path()).unwrap();
    assert!(
        !opened.ensure_commit_graph().unwrap(),
        "git writes no commit-graph for a shallow clone"
    );
    assert!(!opened.has_commit_graph());
}

#[test]
fn includes_commits_reachable_only_from_another_worktree() {
    let (repo, first_stash) = branchy_repo();
    let worktree = Fixture::empty_dir();
    let worktree_path = worktree.path().join("wt");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "--detach",
        worktree_path.to_str().unwrap(),
    ]);
    std::fs::write(worktree_path.join("e"), "detached\n").unwrap();
    let in_worktree = |args: &[&str]| {
        let mut full = vec!["-C", worktree_path.to_str().unwrap()];
        full.extend_from_slice(args);
        repo.git_at(1200, &full);
    };
    in_worktree(&["add", "e"]);
    in_worktree(&["commit", "-q", "-m", "on no branch"]);

    let commits = walk(repo.path());
    assert!(
        commits
            .iter()
            .any(|commit| commit.subject == "on no branch")
    );
    assert_eq!(ids(&commits), repo.git_date_order(&[&first_stash]));
}

#[test]
fn skips_a_broken_ref() {
    let (repo, first_stash) = branchy_repo();
    let expected = repo.git_date_order(&[&first_stash]);
    // An empty ref file, as a crash can leave behind. `git rev-list --all` stops at it with "bad object".
    std::fs::write(repo.path().join(".git/refs/heads/broken"), "").unwrap();
    assert_eq!(ids(&walk(repo.path())), expected);
}

#[test]
fn falls_back_to_objects_when_the_commit_graph_is_damaged() {
    let (repo, first_stash) = branchy_repo();
    Repository::open(repo.path())
        .unwrap()
        .ensure_commit_graph()
        .unwrap();
    let graph = repo.path().join(".git/objects/info/commit-graph");
    let bytes = std::fs::read(&graph).unwrap();
    // git writes the file read-only.
    let mut permissions = std::fs::metadata(&graph).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    std::fs::set_permissions(&graph, permissions).unwrap();
    std::fs::write(&graph, &bytes[..bytes.len() / 2]).unwrap();
    assert_eq!(
        ids(&walk(repo.path())),
        repo.git_date_order(&[&first_stash])
    );
}
