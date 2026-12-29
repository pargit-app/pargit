//! The commit graph view, the bare spike of ADR 0001, decision 6,
//! laid out as the user chose from `docs/proposals/graph-view-scroll-mockups.html`:
//! each subject starts right after its row's lanes, lanes and subjects scroll sideways together,
//! and Author, Commit and Date are fixed columns on the right.
//! A click selects a commit, colored as in `docs/proposals/diff-view-mockups.html`,
//! and the view sends [`CommitSelected`] for the diff pane to show it.

use std::ops::Range;
use std::path::PathBuf;

use futures::StreamExt as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::tz::TimeZone;
use pargit_core::format::{commit_date, short_hash};
use pargit_core::graph::{CommitGraph, HistoryMessage, LoadingHistory, Segment, load_history};
use pargit_git::{CommitId, ReaderLimit};

const ROW_HEIGHT: Pixels = px(24.);
const LANE_WIDTH: Pixels = px(12.);
const LINE_WIDTH: Pixels = px(1.75);
const DOT_RADIUS: Pixels = px(3.5);
const SUBJECT_GAP: Pixels = px(6.);
const AUTHOR_WIDTH: Pixels = px(140.);
const COMMIT_WIDTH: Pixels = px(80.);
const DATE_WIDTH: Pixels = px(140.);
const SCROLLBAR_HEIGHT: Pixels = px(6.);
const MONOSPACE_FONT: &str = if cfg!(windows) {
    "Consolas"
} else if cfg!(target_os = "macos") {
    "Menlo"
} else {
    "DejaVu Sans Mono"
};

// The mockup's colors; theming comes later through a proposal.
const BACKGROUND: u32 = 0x1c1e23;
const TEXT: u32 = 0xd5d8de;
const SELECTED_BACKGROUND: u32 = 0x2b3a55;
const SELECTED_TEXT: u32 = 0xe6e9ef;
const MUTED_TEXT: u32 = 0x8b919c;
const BORDER: u32 = 0x2c3038;
const SCROLLBAR_TRACK: u32 = 0x2a2e36;
const SCROLLBAR_THUMB: u32 = 0x4b5260;
const LANE_COLORS: [u32; 8] = [
    0x5aa9e6, 0xe6a23c, 0x67c23a, 0xe05d8a, 0xa58bf2, 0x3cc8c0, 0xd9d46a, 0xf07c5a,
];

fn lane_color(color: u32) -> Rgba {
    rgb(LANE_COLORS[color as usize % LANE_COLORS.len()])
}

fn lanes_width(lanes: u32) -> Pixels {
    LANE_WIDTH * lanes as f32
}

/// The user clicked a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitSelected {
    pub id: CommitId,
    pub subject: String,
}

enum Status {
    Loading,
    Loaded,
    Failed(String),
}

pub struct GraphView {
    graph: CommitGraph,
    status: Status,
    /// How far lanes and subjects are scrolled to the left.
    scroll_x: Pixels,
    list: UniformListScrollHandle,
    /// Looked up once: the system time zone for commit dates.
    time_zone: TimeZone,
    /// Lifted once the first rows are drawn, so that the history loads on all reader threads only then.
    reader_limit: Option<ReaderLimit>,
    selected: Option<CommitId>,
}

impl EventEmitter<CommitSelected> for GraphView {}

impl GraphView {
    /// A view of a graph laid out already, as in tests.
    pub fn new(graph: CommitGraph) -> Self {
        Self {
            graph,
            status: Status::Loaded,
            scroll_x: Pixels::ZERO,
            list: UniformListScrollHandle::new(),
            time_zone: TimeZone::system(),
            reader_limit: None,
            selected: None,
        }
    }

    /// Lays out the history of the repository that `path` is in on its own thread,
    /// and shows each part as it arrives.
    pub fn open(path: PathBuf, cx: &mut Context<Self>) -> Self {
        let mut view = Self::new(CommitGraph::default());
        match load_history(path) {
            Ok(LoadingHistory {
                mut messages,
                reader_limit,
            }) => {
                view.status = Status::Loading;
                view.reader_limit = Some(reader_limit);
                cx.spawn(async move |this, cx| {
                    while let Some(message) = messages.next().await {
                        if this
                            .update(cx, |view, cx| view.receive(message, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
            }
            Err(error) => {
                view.status =
                    Status::Failed(format!("could not start reading the history: {error}"))
            }
        }
        view
    }

    pub fn receive(&mut self, message: HistoryMessage, cx: &mut Context<Self>) {
        match message {
            HistoryMessage::Part(part) => self.graph.append(part),
            HistoryMessage::Finished(Ok(())) => self.status = Status::Loaded,
            HistoryMessage::Finished(Err(error)) => {
                if !self.graph.is_empty() {
                    // The rows read before the failure stay in view, and the view has no place for the error yet.
                    eprintln!("Pargit stopped reading the history: {error}");
                }
                self.status = Status::Failed(error);
            }
        }
        cx.notify();
    }

    pub fn len(&self) -> usize {
        self.graph.len()
    }

    pub fn is_empty(&self) -> bool {
        self.graph.is_empty()
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.status, Status::Loading)
    }

    pub fn selected(&self) -> Option<CommitId> {
        self.selected
    }

    /// Selects `id` without sending [`CommitSelected`], as when the command line names the commit.
    pub fn select(&mut self, id: CommitId, cx: &mut Context<Self>) {
        if self.selected != Some(id) {
            self.selected = Some(id);
            cx.notify();
        }
    }

    fn click_row(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(commit) = self.graph.commit(index) else {
            return;
        };
        let selected = CommitSelected {
            id: commit.id,
            subject: commit.subject.clone(),
        };
        self.select(selected.id, cx);
        cx.emit(selected);
    }

    /// How far lanes and subjects can scroll: until the widest graph has scrolled out of view.
    fn max_scroll_x(&self) -> Pixels {
        lanes_width(self.graph.lane_count())
    }

    fn scroll_sideways(&mut self, delta: Pixels, cx: &mut Context<Self>) {
        let scroll_x = (self.scroll_x - delta).clamp(Pixels::ZERO, self.max_scroll_x());
        if scroll_x != self.scroll_x {
            self.scroll_x = scroll_x;
            cx.notify();
        }
    }

    fn render_rows(&self, range: Range<usize>, view: &Entity<Self>) -> Vec<AnyElement> {
        let mut rows = self.graph.rows(range.clone());
        let mut elements = Vec::with_capacity(range.len());
        let mut index = range.start;
        while let Some(row) = rows.next_row() {
            let Some(commit) = self.graph.commit(index) else {
                break;
            };
            let drawing = RowDrawing {
                dot_lane: row.lane,
                dot_color: row.color,
                segments: row.segments().collect(),
            };
            let lanes_and_subject = div()
                .absolute()
                .top_0()
                .left(-self.scroll_x)
                .h_full()
                .flex()
                .items_center()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| drawing.paint(bounds, window),
                    )
                    .w(lanes_width(row.lanes_used()))
                    .h_full(),
                )
                .child(
                    div()
                        .id(("subject", index))
                        .test_support()
                        .pl(SUBJECT_GAP)
                        .whitespace_nowrap()
                        .child(SharedString::from(commit.subject.clone())),
                );
            let view = view.clone();
            elements.push(
                div()
                    .id(("commit", index))
                    .test_support()
                    .h(ROW_HEIGHT)
                    .w_full()
                    .flex()
                    .when(self.selected == Some(commit.id), |row| {
                        row.bg(rgb(SELECTED_BACKGROUND))
                            .text_color(rgb(SELECTED_TEXT))
                    })
                    .on_click(move |_, _, cx| view.update(cx, |view, cx| view.click_row(index, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .relative()
                            .overflow_hidden()
                            .child(lanes_and_subject),
                    )
                    .child(
                        fixed_cell(AUTHOR_WIDTH, commit.author_name.clone())
                            .id(("author", index))
                            .test_support(),
                    )
                    .child(
                        fixed_cell(COMMIT_WIDTH, short_hash(commit.id)).font_family(MONOSPACE_FONT),
                    )
                    .child(fixed_cell(
                        DATE_WIDTH,
                        commit_date(commit.author_time, &self.time_zone),
                    ))
                    .into_any_element(),
            );
            index += 1;
        }
        elements
    }

    fn render_scrollbar(&self) -> impl IntoElement {
        let scroll_x = self.scroll_x;
        let max_scroll_x = self.max_scroll_x();
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                if max_scroll_x <= Pixels::ZERO {
                    return;
                }
                window.paint_quad(
                    fill(bounds, rgb(SCROLLBAR_TRACK)).corner_radii(SCROLLBAR_HEIGHT / 2.),
                );
                let track = bounds.size.width;
                let thumb = track * (track / (track + max_scroll_x));
                let left = (track - thumb) * (scroll_x / max_scroll_x);
                let thumb_bounds = Bounds::new(
                    point(bounds.origin.x + left, bounds.origin.y),
                    size(thumb, bounds.size.height),
                );
                window.paint_quad(
                    fill(thumb_bounds, rgb(SCROLLBAR_THUMB)).corner_radii(SCROLLBAR_HEIGHT / 2.),
                );
            },
        )
        .w_full()
        .h(SCROLLBAR_HEIGHT)
    }
}

fn fixed_cell(width: Pixels, text: String) -> Div {
    div()
        .w(width)
        .flex_none()
        .px_2()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_color(rgb(MUTED_TEXT))
        .child(SharedString::from(text))
}

impl Render for GraphView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.graph.is_empty()
            && let Some(reader_limit) = self.reader_limit.take()
        {
            // Runs once the frame being rendered now, the first with rows, has been drawn.
            window.on_next_frame(move |_, _| reader_limit.lift());
        }
        let view = cx.entity();
        let header = div()
            .h(ROW_HEIGHT)
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(BORDER))
            .text_color(rgb(MUTED_TEXT))
            .child(div().flex_1().px_2().child("Subject"))
            .child(fixed_cell(AUTHOR_WIDTH, "Author".into()))
            .child(fixed_cell(COMMIT_WIDTH, "Commit".into()))
            .child(fixed_cell(DATE_WIDTH, "Date".into()));
        let body = match &self.status {
            Status::Failed(error) if self.graph.is_empty() => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id("error")
                        .test_support()
                        .child(SharedString::from(error.clone())),
                )
                .into_any_element(),
            Status::Loading | Status::Loaded | Status::Failed(_) => {
                let mut list = uniform_list("commits", self.graph.len(), move |range, _, cx| {
                    view.read(cx).render_rows(range, &view)
                })
                .track_scroll(&self.list)
                .flex_1();
                // Otherwise the list turns a sideways scroll into a vertical one.
                list.style().restrict_scroll_to_axis = Some(true);
                list.into_any_element()
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BACKGROUND))
            .text_color(rgb(TEXT))
            .text_size(px(12.5))
            .on_scroll(cx.listener(|view, event: &ScrollEvent, window, cx| {
                let delta = event
                    .delta
                    .pixel_delta(window.line_height(), window.viewport_size());
                if !delta.x.is_zero() {
                    view.scroll_sideways(delta.x, cx);
                }
            }))
            .child(header)
            .child(body)
            .child(
                div()
                    .flex()
                    .py_1()
                    .child(div().flex_1().child(self.render_scrollbar()))
                    .child(
                        div()
                            .w(AUTHOR_WIDTH + COMMIT_WIDTH + DATE_WIDTH)
                            .flex_none(),
                    ),
            )
    }
}

/// One row's lanes, owned so that the canvas can paint them after layout.
struct RowDrawing {
    dot_lane: u32,
    dot_color: u32,
    segments: Vec<Segment>,
}

impl RowDrawing {
    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let lane_x = |lane: u32| bounds.origin.x + LANE_WIDTH * (lane as f32 + 0.5);
        let top = bounds.origin.y;
        let bottom = top + bounds.size.height;
        let middle = top + bounds.size.height / 2.;
        let dot = point(lane_x(self.dot_lane), middle);
        // The row can be thousands of pixels wide; skip what the window clips away.
        let visible = window.content_mask().bounds;
        let (left, right) = (visible.left() - LANE_WIDTH, visible.right() + LANE_WIDTH);
        for segment in &self.segments {
            let (from, to, color) = match *segment {
                Segment::Through { lane, color } => {
                    (point(lane_x(lane), top), point(lane_x(lane), bottom), color)
                }
                Segment::Into { lane, color } => (point(lane_x(lane), top), dot, color),
                Segment::Out { lane, color } => (dot, point(lane_x(lane), bottom), color),
            };
            if from.x.max(to.x) < left || from.x.min(to.x) > right {
                continue;
            }
            paint_line(from, to, lane_color(color), window);
        }
        let dot_bounds = Bounds::new(
            point(dot.x - DOT_RADIUS, dot.y - DOT_RADIUS),
            size(DOT_RADIUS * 2., DOT_RADIUS * 2.),
        );
        window.paint_quad(fill(dot_bounds, lane_color(self.dot_color)).corner_radii(DOT_RADIUS));
    }
}

fn paint_line(from: Point<Pixels>, to: Point<Pixels>, color: Rgba, window: &mut Window) {
    if from.x == to.x {
        // Most lines are vertical, and a quad is much cheaper to draw than a path.
        let bounds = Bounds::new(
            point(from.x - LINE_WIDTH / 2., from.y),
            size(LINE_WIDTH, to.y - from.y),
        );
        window.paint_quad(fill(bounds, color));
        return;
    }
    let mut path = PathBuilder::stroke(LINE_WIDTH);
    path.move_to(from);
    path.line_to(to);
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in `gpui_kit::*`,
    // whose `test` macro then captures the plain `#[test]` that `#[gpui::test]` expands to.
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{CommitSelected, GraphView, LANE_WIDTH};
    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, Entity, ScrollDelta, TestAppContext, WindowHandle, point, px};
    use pargit_core::graph::{CommitGraph, GraphBuilder, HistoryMessage};
    use pargit_git::{Commit, CommitId, ReaderLimit};

    fn commit(name: u32, parents: &[u32]) -> Commit {
        let id = |name: u32| CommitId::from_hex(&format!("{name:040x}")).unwrap();
        Commit {
            id: id(name),
            parents: parents.iter().map(|&parent| id(parent)).collect(),
            subject: format!("commit {name}"),
            author_name: "Ada".into(),
            author_time: Some(1_700_000_000),
        }
    }

    /// 4 merges 3 into 2, and both come from 1, so every row draws in two lanes.
    fn merge_graph() -> CommitGraph {
        let mut builder = GraphBuilder::new();
        for commit in [
            commit(4, &[2, 3]),
            commit(2, &[1]),
            commit(3, &[1]),
            commit(1, &[]),
        ] {
            builder.push(commit);
        }
        builder.take()
    }

    fn open(cx: &mut TestAppContext, view: GraphView) -> (WindowHandle<Root>, Entity<GraphView>) {
        cx.update(gpui_kit::init);
        let mut entity = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|_| view);
            entity = Some(view.clone());
            Root::new(view, window, cx)
        });
        (window, entity.unwrap())
    }

    #[gpui::test]
    fn subjects_start_after_their_lanes_and_scroll_sideways_with_them(cx: &mut TestAppContext) {
        let (window, _) = open(cx, GraphView::new(merge_graph()));
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            let subject = window.find(("subject", 0usize)).bounds();
            let author = window.find(("author", 0usize)).bounds();
            assert_eq!(subject.origin.x, LANE_WIDTH * 2.);
            assert!(window.find(("subject", 3usize)).visible());

            window.scroll(
                ("commit", 0usize),
                ScrollDelta::Pixels(point(px(-10.), px(0.))),
                cx,
            );
            window.render_frame(cx);
            let scrolled = window.find(("subject", 0usize)).bounds();
            assert_eq!(scrolled.origin.x, subject.origin.x - px(10.));
            assert_eq!(
                scrolled.origin.y, subject.origin.y,
                "a sideways scroll leaves the rows in place"
            );
            assert_eq!(
                window.find(("author", 0usize)).bounds(),
                author,
                "the fixed columns do not scroll"
            );

            // The view stops once the widest graph has scrolled out of view.
            window.scroll(
                ("commit", 0usize),
                ScrollDelta::Pixels(point(px(-500.), px(0.))),
                cx,
            );
            window.render_frame(cx);
            assert_eq!(window.find(("subject", 0usize)).bounds().origin.x, px(0.));
        })
        .unwrap();
    }

    #[gpui::test]
    fn parts_from_the_history_thread_append_rows(cx: &mut TestAppContext) {
        let (window, view) = open(cx, GraphView::new(CommitGraph::default()));
        let mut builder = GraphBuilder::new();
        builder.push(commit(2, &[1]));
        let first = builder.take();
        builder.push(commit(1, &[]));
        let second = builder.take();
        view.update(cx, |view, cx| {
            view.receive(HistoryMessage::Part(first), cx);
            view.receive(HistoryMessage::Part(second), cx);
            view.receive(HistoryMessage::Finished(Ok(())), cx);
        });
        view.read_with(cx, |view, _| {
            assert_eq!(view.len(), 2);
            assert!(!view.is_loading());
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find(("subject", 1usize)).visible());
        })
        .unwrap();
    }

    #[gpui::test]
    fn the_history_loads_on_all_readers_once_the_first_rows_are_drawn(cx: &mut TestAppContext) {
        let reader_limit = ReaderLimit::one_reader();
        let mut view = GraphView::new(CommitGraph::default());
        view.reader_limit = Some(reader_limit.clone());
        let (_, view) = open(cx, view);
        cx.run_until_parked_with_frame();
        assert!(!reader_limit.is_lifted(), "no rows are drawn yet");

        view.update(cx, |view, cx| {
            view.receive(HistoryMessage::Part(merge_graph()), cx)
        });
        cx.run_until_parked_with_frame();
        cx.run_until_parked_with_frame();
        assert!(reader_limit.is_lifted());
    }

    #[gpui::test]
    fn a_history_that_fails_before_any_row_shows_the_error(cx: &mut TestAppContext) {
        let (window, view) = open(cx, GraphView::new(CommitGraph::default()));
        view.update(cx, |view, cx| {
            view.receive(
                HistoryMessage::Finished(Err("not a git repository".into())),
                cx,
            )
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("error").visible());
        })
        .unwrap();
    }

    #[gpui::test]
    fn rows_read_before_a_failure_stay_in_view(cx: &mut TestAppContext) {
        let (window, view) = open(cx, GraphView::new(merge_graph()));
        view.update(cx, |view, cx| {
            view.receive(HistoryMessage::Finished(Err("reading commit 1".into())), cx)
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find(("subject", 3usize)).visible());
            assert!(window.try_find("error").is_none());
        })
        .unwrap();
    }

    #[gpui::test]
    fn a_click_selects_the_commit_and_reports_it(cx: &mut TestAppContext) {
        let (window, view) = open(cx, GraphView::new(merge_graph()));
        let selected = Rc::new(RefCell::new(Vec::new()));
        cx.update(|cx| {
            let selected = selected.clone();
            cx.subscribe(&view, move |_, event: &CommitSelected, _| {
                selected.borrow_mut().push(event.clone())
            })
            .detach();
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click(("commit", 1usize), cx);
        })
        .unwrap();
        let id = CommitId::from_hex(&format!("{:040x}", 2)).unwrap();
        assert_eq!(
            *selected.borrow(),
            [CommitSelected {
                id,
                subject: "commit 2".into()
            }]
        );
        view.read_with(cx, |view, _| assert_eq!(view.selected(), Some(id)));
    }
}
