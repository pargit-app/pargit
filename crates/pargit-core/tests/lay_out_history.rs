//! `lay_out_history` on a repository written with `git fast-import`,
//! which makes hundreds of commits in one process, where `git commit` would take seconds.

use std::fmt::Write as _;
use std::io::Write as _;
use std::ops::ControlFlow;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use pargit_core::graph::{
    CommitGraph, FIRST_PART_ROWS, GraphBuilder, HistoryMessage, lay_out_history, load_history,
};
use pargit_git::{ReaderLimit, Repository};

const COMMITS: usize = 250;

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

/// A main line of `COMMITS` commits, one a second, with a side branch merged in near the top.
fn repository() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    assert!(
        git(dir.path())
            .args(["init", "-q", "-b", "main"])
            .status()
            .unwrap()
            .success()
    );
    // The repository's own setting wins over a developer's global `core.commitGraph = false`,
    // which gix and the git that `ensure_commit_graph` runs would otherwise read.
    assert!(
        git(dir.path())
            .args(["config", "core.commitGraph", "true"])
            .status()
            .unwrap()
            .success()
    );
    let mut stream = String::new();
    let commit = |stream: &mut String, mark: usize, branch: &str, parents: &[usize]| {
        let message = format!("commit {mark}");
        let time = 1_700_000_000 + mark;
        writeln!(stream, "commit refs/heads/{branch}\nmark :{mark}").unwrap();
        writeln!(stream, "committer Ada <ada@example.com> {time} +0000").unwrap();
        writeln!(stream, "data {}\n{message}", message.len()).unwrap();
        for (position, parent) in parents.iter().enumerate() {
            writeln!(
                stream,
                "{} :{parent}",
                if position == 0 { "from" } else { "merge" }
            )
            .unwrap();
        }
        writeln!(stream).unwrap();
    };
    for mark in 1..=COMMITS {
        let parents: Vec<usize> = (mark > 1).then_some(mark - 1).into_iter().collect();
        commit(&mut stream, mark, "main", &parents);
    }
    commit(&mut stream, COMMITS + 1, "side", &[COMMITS - 20]);
    commit(&mut stream, COMMITS + 2, "main", &[COMMITS, COMMITS + 1]);
    let mut import = git(dir.path())
        .args(["fast-import", "--quiet"])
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
    dir
}

fn describe(graph: &CommitGraph) -> Vec<String> {
    let mut rows = graph.rows(0..graph.len());
    let mut described = Vec::new();
    while let Some(row) = rows.next_row() {
        described.push(format!(
            "{} {:?}",
            row.lane,
            row.segments().collect::<Vec<_>>()
        ));
    }
    described
}

#[test]
fn parts_add_up_to_the_whole_history_and_the_first_is_at_most_a_screen() {
    let dir = repository();
    let repo = Repository::open(dir.path()).unwrap();
    assert!(!repo.has_commit_graph());

    let mut parts = Vec::new();
    lay_out_history(&repo, &ReaderLimit::lifted(), |part| {
        parts.push(part);
        ControlFlow::Continue(())
    })
    .unwrap();

    assert!(
        repo.has_commit_graph(),
        "the commit-graph file is written first"
    );
    assert!((1..=FIRST_PART_ROWS).contains(&parts[0].len()));
    assert!(parts.iter().all(|part| !part.is_empty()));
    let mut streamed = CommitGraph::default();
    for part in parts {
        streamed.append(part);
    }
    assert_eq!(streamed.len(), COMMITS + 2);

    let mut builder = GraphBuilder::new();
    repo.walk_history(&ReaderLimit::lifted(), |commit| {
        builder.push(commit);
        ControlFlow::Continue(())
    })
    .unwrap();
    assert_eq!(describe(&streamed), describe(&builder.take()));
}

#[test]
fn nothing_more_arrives_once_the_receiver_stops() {
    let dir = repository();
    let repo = Repository::open(dir.path()).unwrap();
    let mut parts = 0;
    lay_out_history(&repo, &ReaderLimit::lifted(), |_| {
        parts += 1;
        ControlFlow::Break(())
    })
    .unwrap();
    assert_eq!(parts, 1);
}

#[test]
fn a_background_load_sends_the_parts_and_then_the_outcome() {
    let dir = repository();
    let subdirectory = dir.path().join("src");
    std::fs::create_dir(&subdirectory).unwrap();
    let messages: Vec<HistoryMessage> =
        futures::executor::block_on_stream(load_history(subdirectory).unwrap().messages).collect();

    let (last, parts) = messages.split_last().unwrap();
    assert!(matches!(last, HistoryMessage::Finished(Ok(()))));
    let rows: usize = parts
        .iter()
        .map(|message| match message {
            HistoryMessage::Part(part) => part.len(),
            HistoryMessage::Finished(_) => panic!("a second outcome"),
        })
        .sum();
    assert_eq!(rows, COMMITS + 2);
}

#[test]
fn a_background_load_outside_a_repository_reports_why() {
    let dir = tempfile::tempdir().unwrap();
    let messages: Vec<HistoryMessage> =
        futures::executor::block_on_stream(load_history(dir.path().to_owned()).unwrap().messages)
            .collect();
    match messages.as_slice() {
        [HistoryMessage::Finished(Err(error))] => {
            assert!(error.contains("finding a repository"), "{error}")
        }
        other => panic!("expected one failure, got {other:?}"),
    }
}
