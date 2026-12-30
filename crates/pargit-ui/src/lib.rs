//! GPUI views for Pargit.
//!
//! Views render state from `pargit-core` and forward input to it.
//! GPUI and GPUI Kit come from `vendor/gpui-kit` (see `docs/decisions/0001-ui-stack-gpui.md`).

mod colors;
pub mod diff_view;
#[cfg(any(feature = "frame-timing", test))]
pub mod frame_timing;
pub mod graph_view;

use std::path::PathBuf;

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::*;
use pargit_git::Repository;

use crate::diff_view::DiffView;
use crate::graph_view::{CommitSelected, GraphView, TriedAgain};

/// The share of the window's height that the graph takes above the diff pane, as in the mockups.
const GRAPH_SHARE: f32 = 0.4;

/// The commit graph, and under it the diff of the selected commit.
pub struct RepositoryView {
    graph: Entity<GraphView>,
    diff: Entity<DiffView>,
    _selection: Subscription,
    _retry: Subscription,
}

impl RepositoryView {
    /// Opens the repository that `path` is in, and shows the diff of `commit` if it is given,
    /// in any form that `git rev-parse` accepts.
    pub fn open(path: PathBuf, commit: Option<String>, cx: &mut Context<Self>) -> Self {
        let repo = Repository::discover(&path);
        // Without a repository, the diff pane already says why, and no commit can be found.
        let commit = commit.zip(repo.as_ref().ok()).map(|(revision, repo)| {
            repo.find_commit(&revision)
                .map_err(|error| format!("{error:#}"))
        });
        let graph = cx.new(|cx| GraphView::open(path.clone(), cx));
        let diff = cx.new(|cx| DiffView::new(repo.map_err(|error| format!("{error:#}")), cx));
        let selection = cx.subscribe(&graph, |view, _, selected: &CommitSelected, cx| {
            view.diff.update(cx, |diff, cx| {
                diff.show_commit(selected.id, selected.subject.clone(), cx)
            });
        });
        // A repository that could not be opened may be there now, for the diff pane as for the graph.
        let retry = cx.subscribe(&graph, move |view, _, _: &TriedAgain, cx| {
            view.diff.update(cx, |diff, cx| {
                if !diff.has_repository() {
                    let repo = Repository::discover(&path).map_err(|error| format!("{error:#}"));
                    diff.reopen(repo, cx);
                }
            });
        });
        match commit {
            Some(Ok(commit)) => {
                graph.update(cx, |graph, cx| graph.select(commit.id, cx));
                diff.update(cx, |diff, cx| {
                    diff.show_commit(commit.id, commit.subject, cx)
                });
            }
            Some(Err(error)) => diff.update(cx, |diff, cx| diff.show_notice(error, cx)),
            None => {}
        }
        Self {
            graph,
            diff,
            _selection: selection,
            _retry: retry,
        }
    }

    pub fn graph(&self) -> &Entity<GraphView> {
        &self.graph
    }

    pub fn diff(&self) -> &Entity<DiffView> {
        &self.diff
    }
}

impl Render for RepositoryView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(relative(GRAPH_SHARE))
                    .flex_none()
                    .min_h_0()
                    .child(self.graph.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .border_t_1()
                    .border_color(rgb(colors::BORDER))
                    .child(self.diff.clone()),
            )
    }
}

/// Opens a window on the repository at `path`, with the diff of `commit` open if it is given,
/// and runs the event loop until the application quits.
pub fn run(path: PathBuf, commit: Option<String>) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            // The diff takes its colors from the Kit's theme, and the graph's are dark.
            Theme::change(ThemeMode::Dark, None, cx);
            #[cfg(feature = "frame-timing")]
            frame_timing::start(cx);
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Pargit".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let opening = gpui_kit::open_window(options, cx, move |_, cx| {
                cx.new(|cx| RepositoryView::open(path, commit, cx))
            });
            cx.spawn(async move |cx| {
                if let Err(error) = opening.await {
                    // Without a window, nothing would ever quit the app on Windows and Linux.
                    eprintln!("Pargit could not open its window: {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in `gpui_kit::*`,
    // whose `test` macro then captures the plain `#[test]` that `#[gpui::test]` expands to.
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::RepositoryView;
    use gpui::test::TestBackgroundExecutorExt as _;
    use gpui_kit::base::Root;
    use gpui_kit::{AppContext, TestAppContext};
    use pargit_core::diff::DiffContent;

    /// Git in `dir`, without the variables that point it at another repository,
    /// such as the `GIT_DIR` that git sets for the hooks that run these tests.
    pub(crate) fn git(dir: &Path, args: &[&str]) {
        let mut command = Command::new("git");
        command.current_dir(dir).args(args);
        for variable in [
            "GIT_DIR",
            "GIT_INDEX_FILE",
            "GIT_WORK_TREE",
            "GIT_OBJECT_DIRECTORY",
        ] {
            command.env_remove(variable);
        }
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
            )
            .env("GIT_AUTHOR_NAME", "Ada")
            .env("GIT_AUTHOR_EMAIL", "ada@example.com")
            .env("GIT_COMMITTER_NAME", "Ada")
            .env("GIT_COMMITTER_EMAIL", "ada@example.com");
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[gpui::test]
    fn the_command_line_commit_opens_with_its_diff(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(dir.path().join("a.rs"), "fn main() {}\n").unwrap();
        git(dir.path(), &["add", "a.rs"]);
        git(dir.path(), &["commit", "-q", "-m", "add a.rs"]);

        cx.update(gpui_kit::init);
        // The diff is computed on a thread of its own, which wakes the test's executor from outside.
        cx.executor().allow_parking();
        let path = dir.path().to_owned();
        let mut entity = None;
        cx.add_window(|window, cx| {
            let view = cx.new(|cx| RepositoryView::open(path, Some("HEAD".into()), cx));
            entity = Some(view.clone());
            Root::new(view, window, cx)
        });
        let diff = entity.unwrap().read_with(cx, |view, _| view.diff().clone());
        let start = Instant::now();
        while diff.read_with(cx, |diff, _| {
            matches!(diff.pane().content(), DiffContent::Loading)
        }) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "the diff never loaded"
            );
            std::thread::sleep(Duration::from_millis(5));
            cx.run_until_parked();
        }
        diff.read_with(cx, |diff, _| {
            let file = diff.pane().selected_file().expect("a file is selected");
            assert_eq!(file.path, "a.rs");
            assert_eq!(file.lines_added, 1);
        });
    }

    #[gpui::test]
    fn try_again_opens_the_repository_for_the_diff_pane_too(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        // Not there yet, so that no repository above the temporary folder is found.
        let path = dir.path().join("repository");
        cx.update(gpui_kit::init);
        cx.executor().allow_parking();
        let mut entity = None;
        cx.add_window(|window, cx| {
            let view = cx.new(|cx| RepositoryView::open(path.clone(), None, cx));
            entity = Some(view.clone());
            Root::new(view, window, cx)
        });
        let view = entity.unwrap();
        let (graph, diff) =
            view.read_with(cx, |view, _| (view.graph().clone(), view.diff().clone()));
        assert!(!diff.read_with(cx, |diff, _| diff.has_repository()));

        git(dir.path(), &["init", "-q", "-b", "main", "repository"]);
        graph.update(cx, |graph, cx| graph.try_again(cx));
        assert!(diff.read_with(cx, |diff, _| diff.has_repository()));
    }
}
