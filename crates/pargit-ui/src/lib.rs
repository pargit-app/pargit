//! GPUI views for Pargit.
//!
//! Views render state from `pargit-core` and forward input to it.
//! GPUI and GPUI Kit come from `vendor/gpui-kit` (see `docs/decisions/0001-ui-stack-gpui.md`).

mod colors;
pub mod diff_view;
#[cfg(any(feature = "frame-timing", test))]
pub mod frame_timing;
pub mod graph_view;
mod theme;

use std::path::PathBuf;

use gpui_kit::*;
use pargit_git::Repository;

use crate::diff_view::DiffView;
use crate::graph_view::{CommitSelected, GraphView, TriedAgain};

/// The share of the window's height that the graph takes above the diff pane at first, as in the mockups.
const GRAPH_SHARE: f32 = 0.4;
/// The least height either pane keeps when the divider is dragged: a header and three rows.
const MIN_PANE_HEIGHT: Pixels = px(96.);
/// The divider's line is 1 px, but the pointer can grab it 3 px above or below.
const DIVIDER_GRAB: Pixels = px(3.);

/// What the divider between the graph and the diff hands GPUI while it is dragged.
struct DraggedDivider;

impl Render for DraggedDivider {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// The share of `height` above `pointer`, kept so that both panes keep `MIN_PANE_HEIGHT`.
/// A view too short for both splits evenly.
fn graph_share(pointer: Pixels, top: Pixels, height: Pixels) -> f32 {
    if height <= MIN_PANE_HEIGHT * 2. {
        return 0.5;
    }
    let above = (pointer - top).clamp(MIN_PANE_HEIGHT, height - MIN_PANE_HEIGHT);
    above / height
}

/// The commit graph, and under it the diff of the selected commit.
pub struct RepositoryView {
    graph: Entity<GraphView>,
    diff: Entity<DiffView>,
    /// The share of the height the graph takes, which the divider moves.
    graph_share: f32,
    dragging_divider: bool,
    /// Where the pointer pressed the divider, and the share then, so that a drag moves the line as far as the pointer.
    divider_pressed: Option<(Pixels, f32)>,
    _selection: Subscription,
    _retry: Subscription,
    _history: Subscription,
}

impl RepositoryView {
    /// Opens the repository that `path` is in, and shows the diff of `commit` if it is given,
    /// in any form that `git rev-parse` accepts.
    pub fn open(path: PathBuf, commit: Option<String>, cx: &mut Context<Self>) -> Self {
        let repo = Repository::discover(&path);
        // Without a repository, no commit can be found, and the graph says why.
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
        let history = cx.observe(&graph, |view, graph, cx| {
            let history_empty = graph.read(cx).has_no_commits();
            view.diff
                .update(cx, |diff, cx| diff.set_history_empty(history_empty, cx));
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
            graph_share: GRAPH_SHARE,
            dragging_divider: false,
            divider_pressed: None,
            _selection: selection,
            _retry: retry,
            _history: history,
        }
    }

    pub fn graph(&self) -> &Entity<GraphView> {
        &self.graph
    }

    pub fn diff(&self) -> &Entity<DiffView> {
        &self.diff
    }

    pub fn graph_share(&self) -> f32 {
        self.graph_share
    }

    fn render_divider(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // Hover styles cannot change a height, so the line is two 1 px rows, the lower one shown only while highlighted.
        let row = |color: Option<u32>| {
            let row = div().w_full().h(px(1.));
            let row = match color {
                Some(color) => row.bg(rgb(color)),
                None => row,
            };
            if self.dragging_divider {
                row.bg(rgb(colors::ACCENT))
            } else {
                row.group_hover("divider", |style| style.bg(rgb(colors::ACCENT)))
            }
        };
        div()
            .id("divider")
            .group("divider")
            .absolute()
            .left_0()
            .right_0()
            .top(-DIVIDER_GRAB)
            .h(DIVIDER_GRAB * 2. + px(1.))
            .pt(DIVIDER_GRAB)
            // Keeps a press on the divider from also reaching the graph row or the diff header under it.
            .occlude()
            .cursor(CursorStyle::ResizeUpDown)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event: &MouseDownEvent, _, _| {
                    view.divider_pressed = Some((event.position.y, view.graph_share));
                }),
            )
            .on_drag(DraggedDivider, |_, _, _, cx| cx.new(|_| DraggedDivider))
            .on_click(cx.listener(|view, event: &ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    view.graph_share = GRAPH_SHARE;
                    cx.notify();
                }
            }))
            .child(row(Some(colors::BORDER)))
            .child(row(None))
    }
}

impl Render for RepositoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !cx.has_active_drag() {
            self.dragging_divider = false;
        }
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .on_drag_move(
                cx.listener(|view, event: &DragMoveEvent<DraggedDivider>, _, cx| {
                    let (top, height) = (event.bounds.top(), event.bounds.size.height);
                    let pointer = event.event.position.y;
                    let line = match view.divider_pressed {
                        Some((pressed, share)) => {
                            // From where the layout drew the line, which keeps both panes' least height.
                            let start =
                                top + graph_share(top + height * share, top, height) * height;
                            start + (pointer - pressed)
                        }
                        None => pointer,
                    };
                    view.dragging_divider = true;
                    view.graph_share = graph_share(line, top, height);
                    cx.notify();
                }),
            )
            // Both panes shrink from their shares, but not below their least height, when the window gets shorter.
            .child(
                div()
                    .flex_basis(relative(self.graph_share))
                    .flex_shrink_1()
                    .min_h(MIN_PANE_HEIGHT)
                    .overflow_hidden()
                    .child(self.graph.clone()),
            )
            .child(
                div()
                    .debug_selector(|| "diff-pane".into())
                    .flex_basis(relative(1. - self.graph_share))
                    .flex_shrink_1()
                    .min_h(MIN_PANE_HEIGHT)
                    .relative()
                    .child(self.diff.clone())
                    // Last, so that it lies over the diff, and over the graph's last pixels above it.
                    .child(self.render_divider(cx)),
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
            theme::apply(cx);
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

    use super::{GRAPH_SHARE, MIN_PANE_HEIGHT, RepositoryView, graph_share};
    use gpui::test::TestBackgroundExecutorExt as _;
    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{
        AppContext, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, TestAppContext,
        point, px, size,
    };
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

    /// Presses at `from` and moves through `to`, with the pointer 400 px from the left.
    fn drag(cx: &mut gpui::VisualTestContext, from: Pixels, to: &[Pixels]) {
        let at = |y| point(px(400.), y);
        cx.simulate_mouse_down(at(from), MouseButton::Left, Modifiers::none());
        for &y in to {
            cx.simulate_mouse_move(at(y), MouseButton::Left, Modifiers::none());
        }
        let last = to.last().copied().unwrap_or(from);
        cx.simulate_mouse_up(at(last), MouseButton::Left, Modifiers::none());
    }

    #[test]
    fn the_divider_leaves_both_panes_a_header_and_three_rows() {
        let height = px(1000.);
        assert_eq!(graph_share(px(600.), px(0.), height), 0.6);
        assert_eq!(graph_share(px(650.), px(50.), height), 0.6);
        assert_eq!(
            graph_share(px(10.), px(0.), height),
            MIN_PANE_HEIGHT / height
        );
        assert_eq!(
            graph_share(px(999.), px(0.), height),
            1. - MIN_PANE_HEIGHT / height
        );
        assert_eq!(graph_share(px(100.), px(0.), MIN_PANE_HEIGHT * 2.), 0.5);
    }

    #[gpui::test]
    fn dragging_the_divider_resizes_the_panes_and_a_double_click_restores_them(
        cx: &mut TestAppContext,
    ) {
        let dir = tempfile::tempdir().unwrap();
        cx.update(gpui_kit::init);
        // The graph's history thread reports that the directory is no repository, from outside the test's executor.
        cx.executor().allow_parking();
        let path = dir.path().to_owned();
        let mut entity = None;
        let (_, mut window) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| RepositoryView::open(path, None, cx));
            entity = Some(view.clone());
            Root::new(view, window, cx)
        });
        let view = entity.unwrap();
        let cx = &mut window;
        cx.simulate_resize(size(px(800.), px(1000.)));
        cx.run_until_parked();
        let share =
            |cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.graph_share());

        // The pointer grabs the line from 3 px above it, and the line keeps that distance.
        drag(cx, px(397.), &[px(497.), px(597.)]);
        assert!((share(cx) - 0.6).abs() < 0.001, "{}", share(cx));

        // GPUI's test clicks always count one, so the second click is built by hand.
        let position = point(px(400.), px(600.));
        cx.simulate_click(position, Modifiers::none());
        assert!(
            (share(cx) - 0.6).abs() < 0.001,
            "one click moved the divider"
        );
        cx.simulate_event(MouseDownEvent {
            position,
            button: MouseButton::Left,
            modifiers: Modifiers::none(),
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position,
            button: MouseButton::Left,
            modifiers: Modifiers::none(),
            click_count: 2,
        });
        assert_eq!(share(cx), GRAPH_SHARE);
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

    #[gpui::test]
    fn a_shorter_window_keeps_both_panes_their_least_height(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        cx.update(gpui_kit::init);
        cx.executor().allow_parking();
        let path = dir.path().to_owned();
        let (_, mut window) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| RepositoryView::open(path, None, cx));
            Root::new(view, window, cx)
        });
        let cx = &mut window;
        cx.simulate_resize(size(px(800.), px(1000.)));
        cx.run_until_parked();
        // The divider dragged as low as it goes: the diff pane keeps its least height.
        drag(cx, px(400.), &[px(700.), px(999.)]);
        let diff = cx.debug_bounds("diff-pane").unwrap();
        assert_eq!(diff.size.height, MIN_PANE_HEIGHT);

        cx.simulate_resize(size(px(800.), px(400.)));
        // An input event draws the next frame, at the new size.
        cx.simulate_mouse_move(point(px(10.), px(10.)), None, Modifiers::none());
        let diff = cx.debug_bounds("diff-pane").unwrap();
        assert_eq!(diff.size.height, MIN_PANE_HEIGHT);
        assert_eq!(diff.bottom(), px(400.));
    }

    #[gpui::test]
    fn a_repository_without_commits_leaves_the_diff_pane_empty(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "-b", "main"]);
        cx.update(gpui_kit::init);
        cx.executor().allow_parking();
        let path = dir.path().to_owned();
        let mut entity = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| RepositoryView::open(path, Some("HEAD".into()), cx));
            entity = Some(view.clone());
            Root::new(view, window, cx)
        });
        let graph = entity
            .unwrap()
            .read_with(cx, |view, _| view.graph().clone());
        let start = Instant::now();
        while graph.read_with(cx, |graph, _| graph.is_loading()) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "the history never loaded"
            );
            std::thread::sleep(Duration::from_millis(5));
            cx.run_until_parked();
        }
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("no-commits").visible());
            assert!(
                window.try_find("diff-failure").is_none(),
                "no HEAD is expected before the first commit"
            );
            assert!(window.try_find("file-list").is_none());
        })
        .unwrap();
    }
}
