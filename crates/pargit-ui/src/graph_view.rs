//! The commit graph view, the bare spike of ADR 0001, decision 6,
//! laid out as the user chose from `docs/proposals/graph-view-scroll-mockups.html`:
//! each subject starts right after its row's lanes, lanes and subjects scroll sideways together,
//! and Author, Commit and Date are fixed columns on the right.
//! A click selects a commit, colored as in `docs/proposals/diff-view-mockups.html`,
//! and the view sends [`CommitSelected`] for the diff pane to show it.

use std::ops::Range;
use std::path::PathBuf;
use std::time::Duration;

use futures::StreamExt as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::tz::TimeZone;
use pargit_core::format::{commit_date, grouped_count, short_hash};
use pargit_core::graph::{
    CommitGraph, CommitGraphWrite, HistoryMessage, LoadingHistory, Segment, load_history,
};
use pargit_git::{CommitId, ReaderLimit};

use crate::diff_view::TooltipText as _;

use crate::colors::{
    ACCENT, BACKGROUND, BORDER, MUTED_TEXT, SELECTED_BACKGROUND, STRONG_TEXT, TEXT,
};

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
const SCROLLBAR_TRACK: u32 = 0x2a2e36;
const SCROLLBAR_THUMB: u32 = 0x4b5260;
// From `docs/proposals/graph-states-mockups.html`, section 4.
const BUTTON_BORDER: u32 = 0x3a404b;
const BUTTON_BACKGROUND: u32 = 0x262a31;
const BANNER_BACKGROUND: u32 = 0x3a2124;
const BANNER_BORDER: u32 = 0x5a2e31;
const BANNER_TEXT: u32 = 0xf1c7c4;
const BANNER_LINK: u32 = 0xffd9d6;
// From `docs/proposals/graph-placeholder-mockups.html`, option A.
const PLACEHOLDER: u32 = 0x2a2e35;
const SHIMMER: u32 = 0x3a3f48;
const SPINNER_TRACK: u32 = 0x3a404b;
/// Nothing shows before the first rows for this long, so that a quick load does not flash.
const PLACEHOLDER_DELAY: Duration = Duration::from_millis(300);
/// How long the shimmer's band takes to cross the list.
const SHIMMER_PERIOD: Duration = Duration::from_millis(1600);
/// The band is brightest at its middle and fades out this far to each side of it.
const SHIMMER_HALF_WIDTH: Pixels = px(120.);
/// The band's middle starts this far left of the list and stops this far past its right edge.
const SHIMMER_LEAD: Pixels = px(600.);
const SPINNER_PERIOD: Duration = Duration::from_millis(900);
const SPINNER_SIZE: Pixels = px(10.);
const SPINNER_TRACK_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.5"><circle cx="5" cy="5" r="4.25"/></svg>"#;
/// The top quarter of the track, from 45 degrees left of the top to 45 degrees right of it.
const SPINNER_ARC_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M1.995 1.995A4.25 4.25 0 0 1 8.005 1.995"/></svg>"#;
/// The placeholder rows' subject bars, as shares of the subject column, and their dots' lanes;
/// they vary as subjects and lanes do, and repeat down the list.
const PLACEHOLDER_SUBJECTS: [f32; 8] = [0.64, 0.47, 0.72, 0.39, 0.56, 0.68, 0.44, 0.59];
const PLACEHOLDER_LANES: [u8; 8] = [0, 1, 0, 2, 1, 0, 2, 0];
const PLACEHOLDER_BAR_HEIGHT: Pixels = px(9.);
const PLACEHOLDER_DOT: Pixels = px(8.);
const PLACEHOLDER_GAP: Pixels = px(10.);
const CELL_PADDING: Pixels = px(8.);
/// How much of a subject too long for its column fades out at the column's edge.
const SUBJECT_FADE: Pixels = px(36.);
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

/// The user asked to read the history again after a failure.
pub struct TriedAgain;

enum Status {
    /// Git writes a commit-graph file before the history is read, which takes seconds on a large repository.
    WritingCommitGraph,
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
    /// The repository to read again when the user asks to try again; none for a graph laid out already.
    path: Option<PathBuf>,
    /// Receives the history's parts; replacing it stops the load before.
    loading: Option<Task<()>>,
    /// Set `PLACEHOLDER_DELAY` after a load starts: from then on, placeholder rows stand in for rows not read yet.
    placeholders_due: bool,
    placeholder_delay: Option<Task<()>>,
    /// The list's width at its last layout, from which each row tells whether its subject fits; zero before the first.
    list_width: Pixels,
}

impl EventEmitter<CommitSelected> for GraphView {}
impl EventEmitter<TriedAgain> for GraphView {}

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
            path: None,
            loading: None,
            placeholders_due: false,
            placeholder_delay: None,
            list_width: Pixels::ZERO,
        }
    }

    /// Lays out the history of the repository that `path` is in on its own thread,
    /// and shows each part as it arrives.
    pub fn open(path: PathBuf, cx: &mut Context<Self>) -> Self {
        let mut view = Self::new(CommitGraph::default());
        view.path = Some(path);
        view.load(cx);
        view
    }

    /// Reads the history again from the start, after a failure.
    pub fn try_again(&mut self, cx: &mut Context<Self>) {
        self.load(cx);
        cx.emit(TriedAgain);
        cx.notify();
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.path.clone() else {
            return;
        };
        self.graph = CommitGraph::default();
        self.scroll_x = Pixels::ZERO;
        self.list.scroll_to_item(0, ScrollStrategy::Top);
        self.loading = None;
        self.reader_limit = None;
        self.placeholders_due = false;
        self.placeholder_delay = None;
        match load_history(path) {
            Ok(LoadingHistory {
                mut messages,
                reader_limit,
            }) => {
                self.start_loading(cx);
                self.reader_limit = Some(reader_limit);
                self.loading = Some(cx.spawn(async move |this, cx| {
                    while let Some(message) = messages.next().await {
                        if this
                            .update(cx, |view, cx| view.receive(message, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                }));
            }
            Err(error) => {
                self.status =
                    Status::Failed(format!("could not start reading the history: {error}"))
            }
        }
    }

    fn start_loading(&mut self, cx: &mut Context<Self>) {
        self.status = Status::Loading;
        self.placeholders_due = false;
        self.placeholder_delay = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PLACEHOLDER_DELAY).await;
            let _ = this.update(cx, |view, cx| {
                view.placeholders_due = true;
                cx.notify();
            });
        }));
    }

    /// What the header says after "Subject" while the history loads.
    fn loading_note(&self) -> Option<String> {
        match self.status {
            Status::WritingCommitGraph if self.placeholders_due => {
                Some("Writing a commit-graph file, once for this repository".into())
            }
            Status::Loading if !self.graph.is_empty() => {
                let count = self.graph.len();
                let noun = if count == 1 { "commit" } else { "commits" };
                Some(format!("Loading · {} {noun}", grouped_count(count as u64)))
            }
            _ => None,
        }
    }

    pub fn receive(&mut self, message: HistoryMessage, cx: &mut Context<Self>) {
        match message {
            HistoryMessage::CommitGraph(CommitGraphWrite::Started) => {
                self.status = Status::WritingCommitGraph
            }
            HistoryMessage::CommitGraph(CommitGraphWrite::Ended) => self.status = Status::Loading,
            HistoryMessage::Part(part) => self.graph.append(part),
            HistoryMessage::Finished(result) => {
                self.placeholder_delay = None;
                self.status = match result {
                    Ok(()) => Status::Loaded,
                    Err(error) => Status::Failed(error),
                };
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
        matches!(self.status, Status::WritingCommitGraph | Status::Loading)
    }

    /// Whether the whole history was read and holds no commit.
    pub fn has_no_commits(&self) -> bool {
        matches!(self.status, Status::Loaded) && self.graph.is_empty()
    }

    pub fn is_writing_commit_graph(&self) -> bool {
        matches!(self.status, Status::WritingCommitGraph)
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

    fn render_rows(
        &self,
        range: Range<usize>,
        view: &Entity<Self>,
        window: &mut Window,
    ) -> Vec<AnyElement> {
        let subject_column =
            (self.list_width - AUTHOR_WIDTH - COMMIT_WIDTH - DATE_WIDTH).max(Pixels::ZERO);
        let text_style = window.text_style();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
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
            let subject = SharedString::from(commit.subject.clone());
            let subject_width = window
                .text_system()
                .shape_line(
                    subject.clone(),
                    font_size,
                    &[text_style.to_run(subject.len())],
                    None,
                )
                .width;
            let lanes = lanes_width(row.lanes_used());
            let subject_start = lanes + SUBJECT_GAP - self.scroll_x;
            let subject_end = subject_start + subject_width;
            // From the list's width at the last frame, while the fade below is painted from this frame's.
            let cut_off = !self.list_width.is_zero()
                && (subject_start < Pixels::ZERO || subject_end > subject_column);
            let selected = self.selected == Some(commit.id);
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
                    .w(lanes)
                    .h_full(),
                )
                .child(
                    div()
                        .id(("subject", index))
                        .when(cut_off, |cell| cell.tooltip_text(subject.clone()))
                        .test_support()
                        .pl(SUBJECT_GAP)
                        .whitespace_nowrap()
                        .child(subject),
                );
            let view = view.clone();
            elements.push(
                div()
                    .id(("commit", index))
                    .test_support()
                    .h(ROW_HEIGHT)
                    .w_full()
                    .flex()
                    .when(selected, |row| {
                        row.bg(rgb(SELECTED_BACKGROUND))
                            .text_color(rgb(STRONG_TEXT))
                    })
                    .on_click(move |_, _, cx| view.update(cx, |view, cx| view.click_row(index, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .relative()
                            .overflow_hidden()
                            .child(lanes_and_subject)
                            .child(subject_fade(subject_end, selected)),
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

    /// Above the rows read before a failure: where reading stopped and why, with a way to try again.
    fn render_banner(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let Status::Failed(error) = &self.status else {
            return None;
        };
        if self.graph.is_empty() {
            return None;
        }
        let count = self.graph.len();
        let commits = format!(
            "{} {}",
            grouped_count(count as u64),
            if count == 1 { "commit" } else { "commits" }
        );
        let message = SharedString::from(format!("Stopped after {commits}: {error}"));
        Some(
            div()
                .id("history-stopped")
                .test_support()
                .h(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(10.))
                .bg(rgb(BANNER_BACKGROUND))
                .border_b_1()
                .border_color(rgb(BANNER_BORDER))
                .text_color(rgb(BANNER_TEXT))
                .child("⚠")
                .child(
                    // The whole message in a tooltip, as for a subject too long for its column,
                    // since the cause comes last and a narrow window cuts it off.
                    div()
                        .id("history-stopped-message")
                        .flex_1()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .tooltip_text(message.clone())
                        .child(message),
                )
                .when(self.path.is_some(), |banner| {
                    banner.child(
                        div()
                            .id("banner-try-again")
                            .test_support()
                            .text_color(rgb(BANNER_LINK))
                            .underline()
                            .cursor_pointer()
                            .on_click(cx.listener(|view, _, _, cx| view.try_again(cx)))
                            .child("Try again"),
                    )
                }),
        )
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

/// A message in the middle of the list's place: what happened, in strong text, and why under it.
fn centered(id: &'static str, title: &'static str, detail: String) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .px_6()
        .child(
            div()
                .text_color(rgb(STRONG_TEXT))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .text_color(rgb(MUTED_TEXT))
                .text_center()
                .child(SharedString::from(detail)),
        )
}

/// Over the subject column's right end, a gradient into the row's background
/// when the subject, which ends at `subject_end`, runs past it.
/// It is painted from the column's width in the frame being drawn, so it follows a resize at once.
fn subject_fade(subject_end: Pixels, selected: bool) -> impl IntoElement {
    let background = rgb(if selected {
        SELECTED_BACKGROUND
    } else {
        BACKGROUND
    });
    canvas(
        |_, _, _| {},
        move |column, _, window, _| {
            if subject_end > column.size.width {
                let fade = Bounds::from_corners(
                    point(column.right() - SUBJECT_FADE, column.top()),
                    column.bottom_right(),
                );
                window.paint_quad(fill(fade, subject_fade_gradient(background)));
            }
        },
    )
    .absolute()
    .size_full()
}

fn subject_fade_gradient(background: Rgba) -> Background {
    let transparent = Rgba {
        a: 0.,
        ..background
    };
    linear_gradient(
        90.,
        linear_color_stop(transparent, 0.),
        linear_color_stop(background, 1.),
    )
}

/// A spinner and `text`, in small muted type.
fn loading_note(text: String) -> impl IntoElement {
    div()
        .id("loading-note")
        .test_support()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(11.5))
        .text_color(rgb(MUTED_TEXT))
        .child(
            div()
                .relative()
                .flex_none()
                .size(SPINNER_SIZE)
                .child(
                    Icon::default()
                        .data(SPINNER_TRACK_ICON)
                        .absolute()
                        .size(SPINNER_SIZE)
                        .text_color(rgb(SPINNER_TRACK)),
                )
                .child(
                    Icon::default()
                        .data(SPINNER_ARC_ICON)
                        .absolute()
                        .size(SPINNER_SIZE)
                        .text_color(rgb(ACCENT))
                        .with_animation(
                            "spinner",
                            Animation::new(SPINNER_PERIOD).repeat(),
                            |arc, delta| arc.transform(Transformation::rotate(turns(delta))),
                        ),
                ),
        )
        .child(SharedString::from(text))
}

/// Gray bars where rows will be, which a light band sweeps across from left to right.
/// With the system's animations off, GPUI draws the band's first position, left of the list, so the bars stay still.
fn placeholder_rows() -> impl IntoElement {
    div()
        .id("placeholder-rows")
        .test_support()
        .flex_1()
        .overflow_hidden()
        .child(div().size_full().with_animation(
            "shimmer",
            Animation::new(SHIMMER_PERIOD).repeat(),
            |rows, delta| {
                rows.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let peak = shimmer_peak(bounds.left(), bounds.size.width, delta);
                            paint_placeholder_rows(bounds, peak, window);
                        },
                    )
                    .size_full(),
                )
            },
        ))
}

/// Where the band's brightest point is, `delta` of the way through its sweep across a list at `left`, `width` wide.
fn shimmer_peak(left: Pixels, width: Pixels, delta: f32) -> Pixels {
    left - SHIMMER_LEAD + (width + SHIMMER_LEAD * 2.) * delta
}

/// Paints placeholder rows down `bounds`, laid out as the mockup's, with the band's brightest point at `peak`.
fn paint_placeholder_rows(bounds: Bounds<Pixels>, peak: Pixels, window: &mut Window) {
    // As in the header, the subject column shrinks to nothing before the fixed columns do.
    let subject_width =
        (bounds.size.width - AUTHOR_WIDTH - COMMIT_WIDTH - DATE_WIDTH).max(Pixels::ZERO);
    let rows = (bounds.size.height / ROW_HEIGHT).ceil() as usize;
    for row in 0..rows {
        let middle = bounds.top() + ROW_HEIGHT * (row as f32 + 0.5);
        let pattern = row % PLACEHOLDER_SUBJECTS.len();
        let dot_left = CELL_PADDING + LANE_WIDTH * f32::from(PLACEHOLDER_LANES[pattern]);
        let subject_left = dot_left + PLACEHOLDER_DOT + PLACEHOLDER_GAP;
        let subject = ((subject_width - CELL_PADDING) * PLACEHOLDER_SUBJECTS[pattern])
            .min(subject_width - subject_left - CELL_PADDING);
        let mut bars = vec![
            (dot_left, PLACEHOLDER_DOT, PLACEHOLDER_DOT),
            (subject_left, subject, PLACEHOLDER_BAR_HEIGHT),
        ];
        let author_share = 0.55 + ((row * 17) % 35) as f32 / 100.;
        let mut column_left = subject_width;
        for (column, share) in [
            (AUTHOR_WIDTH, author_share),
            (COMMIT_WIDTH, 0.82),
            (DATE_WIDTH, 0.88),
        ] {
            let width = (column - CELL_PADDING * 2.) * share;
            bars.push((column_left + CELL_PADDING, width, PLACEHOLDER_BAR_HEIGHT));
            column_left += column;
        }
        for (left, width, height) in bars {
            if width > Pixels::ZERO {
                let origin = point(bounds.left() + left, middle - height / 2.);
                paint_placeholder_bar(Bounds::new(origin, size(width, height)), peak, window);
            }
        }
    }
}

/// Paints a bar with round ends, lit by the band where the band crosses it.
fn paint_placeholder_bar(bar: Bounds<Pixels>, peak: Pixels, window: &mut Window) {
    let diameter = bar.size.height;
    let radius = diameter / 2.;
    window.paint_quad(fill(bar, rgb(PLACEHOLDER)).corner_radii(radius));
    // Each round end is lit as at its center.
    // Across a 4.5 px end, the band's light changes by under 4 % of the way from the bar's color to the band's,
    // which is less than one level of each color channel.
    for end_left in [bar.left(), bar.right() - diameter] {
        let lit = shimmer_lit(end_left + radius, peak);
        if lit > 0. {
            let end = Bounds::new(point(end_left, bar.top()), size(diameter, diameter));
            window.paint_quad(fill(end, shimmer_color(lit)).corner_radii(radius));
        }
    }
    // Between the ends, each half of the band is a gradient from its edge to its middle.
    for (from, to) in [
        (peak - SHIMMER_HALF_WIDTH, peak),
        (peak, peak + SHIMMER_HALF_WIDTH),
    ] {
        let left = from.max(bar.left() + radius);
        let right = to.min(bar.right() - radius);
        if right <= left {
            continue;
        }
        let segment = Bounds::from_corners(point(left, bar.top()), point(right, bar.bottom()));
        let gradient = linear_gradient(
            90.,
            linear_color_stop(shimmer_color(shimmer_lit(left, peak)), 0.),
            linear_color_stop(shimmer_color(shimmer_lit(right, peak)), 1.),
        );
        window.paint_quad(fill(segment, gradient));
    }
}

/// How lit the band leaves `x`: 1 at its middle, `peak`, falling to 0 at `SHIMMER_HALF_WIDTH` to either side.
fn shimmer_lit(x: Pixels, peak: Pixels) -> f32 {
    (1. - (x - peak).abs() / SHIMMER_HALF_WIDTH).max(0.)
}

/// The placeholder's color, lit by `lit` from 0 (not at all) to 1 (the band's middle).
fn shimmer_color(lit: f32) -> Rgba {
    let (base, light) = (rgb(PLACEHOLDER), rgb(SHIMMER));
    Rgba {
        r: base.r + (light.r - base.r) * lit,
        g: base.g + (light.g - base.g) * lit,
        b: base.b + (light.b - base.b) * lit,
        a: 1.,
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
            .child(
                div()
                    .flex_1()
                    .px_2()
                    .flex()
                    .items_center()
                    .gap(PLACEHOLDER_GAP)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child("Subject")
                    .when_some(self.loading_note(), |subject, note| {
                        subject.child(loading_note(note))
                    }),
            )
            .child(fixed_cell(AUTHOR_WIDTH, "Author".into()))
            .child(fixed_cell(COMMIT_WIDTH, "Commit".into()))
            .child(fixed_cell(DATE_WIDTH, "Date".into()));
        let body = match &self.status {
            Status::Failed(error) if self.graph.is_empty() => centered(
                "history-failed",
                "Pargit could not read this repository's history",
                error.clone(),
            )
            .test_support()
            .when(self.path.is_some(), |message| {
                message.child(
                    div()
                        .id("try-again")
                        .test_support()
                        .mt_1()
                        .px_3()
                        .py(px(3.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(rgb(BUTTON_BORDER))
                        .bg(rgb(BUTTON_BACKGROUND))
                        .text_color(rgb(STRONG_TEXT))
                        .cursor_pointer()
                        .on_click(cx.listener(|view, _, _, cx| view.try_again(cx)))
                        .child("Try Again"),
                )
            })
            .into_any_element(),
            Status::Loaded if self.graph.is_empty() => centered(
                "no-commits",
                "No commits yet",
                "Commits show here once the first one is made.".into(),
            )
            .test_support()
            .into_any_element(),
            Status::WritingCommitGraph | Status::Loading if self.graph.is_empty() => {
                if self.placeholders_due {
                    placeholder_rows().into_any_element()
                } else {
                    div().flex_1().into_any_element()
                }
            }
            Status::WritingCommitGraph | Status::Loading | Status::Loaded | Status::Failed(_) => {
                // Rows tell from the list's width whether their subjects are cut off, for their tooltips,
                // and it is known only once the list is laid out.
                cx.on_next_frame(window, |view, _, cx| {
                    let width = view.list.0.borrow().base_handle.bounds().size.width;
                    if width != view.list_width {
                        view.list_width = width;
                        cx.notify();
                    }
                });
                let mut list =
                    uniform_list("commits", self.graph.len(), move |range, window, cx| {
                        view.read(cx).render_rows(range, &view, window)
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
            .when_some(self.render_banner(cx), |view, banner| view.child(banner))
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
    use std::path::Path;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use super::{
        CommitSelected, GraphView, LANE_WIDTH, PLACEHOLDER_DELAY, SHIMMER_HALF_WIDTH, shimmer_lit,
        shimmer_peak, subject_fade_gradient,
    };
    use crate::colors::BACKGROUND;
    use crate::tests::git;
    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{
        AppContext, Entity, ScrollDelta, TestAppContext, TestBackgroundExecutorExt as _,
        WindowHandle, point, px, rgb,
    };
    use pargit_core::graph::{CommitGraph, CommitGraphWrite, GraphBuilder, HistoryMessage};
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
            view.receive(HistoryMessage::CommitGraph(CommitGraphWrite::Started), cx);
            assert!(view.is_writing_commit_graph());
            assert!(view.is_loading());
            view.receive(HistoryMessage::CommitGraph(CommitGraphWrite::Ended), cx);
            assert!(!view.is_writing_commit_graph());
            assert!(view.is_loading());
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
    fn placeholder_rows_show_after_a_moment_and_give_way_to_rows(cx: &mut TestAppContext) {
        let (window, view) = open(cx, GraphView::new(CommitGraph::default()));
        view.update(cx, |view, cx| view.start_loading(cx));
        cx.advance_clock(PLACEHOLDER_DELAY - Duration::from_millis(1));
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(
                window.try_find("placeholder-rows").is_none(),
                "a quick load does not flash"
            );
        })
        .unwrap();

        cx.advance_clock(Duration::from_millis(1));
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("placeholder-rows").visible());
            assert!(
                window.try_find("loading-note").is_none(),
                "reading the history alone shows no text"
            );
        })
        .unwrap();

        view.update(cx, |view, cx| {
            view.receive(HistoryMessage::Part(merge_graph()), cx)
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("placeholder-rows").is_none());
            assert!(window.find(("subject", 0usize)).visible());
            assert!(window.find("loading-note").visible());
        })
        .unwrap();

        view.update(cx, |view, cx| {
            view.receive(HistoryMessage::Finished(Ok(())), cx)
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("loading-note").is_none());
        })
        .unwrap();
    }

    #[gpui::test]
    fn the_header_says_why_a_first_load_waits_and_counts_the_commits_read(cx: &mut TestAppContext) {
        let (_, view) = open(cx, GraphView::new(CommitGraph::default()));
        let note = |cx: &mut TestAppContext| view.read_with(cx, |view, _| view.loading_note());
        view.update(cx, |view, cx| {
            view.start_loading(cx);
            view.receive(HistoryMessage::CommitGraph(CommitGraphWrite::Started), cx);
        });
        assert_eq!(note(cx), None, "nothing shows for the first moment");
        cx.advance_clock(PLACEHOLDER_DELAY);
        assert_eq!(
            note(cx).as_deref(),
            Some("Writing a commit-graph file, once for this repository")
        );
        view.update(cx, |view, cx| {
            view.receive(HistoryMessage::CommitGraph(CommitGraphWrite::Ended), cx)
        });
        assert_eq!(note(cx), None);

        let mut builder = GraphBuilder::new();
        builder.push(commit(2, &[1]));
        let first = builder.take();
        builder.push(commit(1, &[]));
        let second = builder.take();
        view.update(cx, |view, cx| view.receive(HistoryMessage::Part(first), cx));
        assert_eq!(note(cx).as_deref(), Some("Loading · 1 commit"));
        view.update(cx, |view, cx| {
            view.receive(HistoryMessage::Part(second), cx)
        });
        assert_eq!(note(cx).as_deref(), Some("Loading · 2 commits"));
    }

    #[test]
    fn the_band_starts_left_of_the_list_where_still_rows_keep_it() {
        // With animations off, GPUI draws an endless animation at its start only.
        let peak = shimmer_peak(px(0.), px(900.), 0.);
        assert!(peak + SHIMMER_HALF_WIDTH < px(0.));
        let peak = shimmer_peak(px(0.), px(900.), 1.);
        assert!(peak - SHIMMER_HALF_WIDTH > px(900.));

        assert_eq!(shimmer_lit(px(300.), px(300.)), 1.);
        assert_eq!(
            shimmer_lit(px(300.) - SHIMMER_HALF_WIDTH / 2., px(300.)),
            0.5
        );
        assert_eq!(shimmer_lit(px(300.) + SHIMMER_HALF_WIDTH, px(300.)), 0.);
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

    /// Opens the repository that `path` is in, and waits until its history has loaded or failed.
    fn open_path(cx: &mut TestAppContext, path: &Path) -> (WindowHandle<Root>, Entity<GraphView>) {
        cx.update(gpui_kit::init);
        // The history is read on a thread of its own, which wakes the test's executor from outside.
        cx.executor().allow_parking();
        let path = path.to_owned();
        let mut entity = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| GraphView::open(path, cx));
            entity = Some(view.clone());
            Root::new(view, window, cx)
        });
        let view = entity.unwrap();
        wait_while_loading(cx, &view);
        (window, view)
    }

    fn wait_while_loading(cx: &mut TestAppContext, view: &Entity<GraphView>) {
        let start = Instant::now();
        while view.read_with(cx, |view, _| view.is_loading()) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "the history never loaded"
            );
            std::thread::sleep(Duration::from_millis(5));
            cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn a_repository_without_commits_says_so(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "-b", "main"]);
        let (window, _) = open_path(cx, dir.path());
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("no-commits").visible());
            assert!(window.try_find("history-failed").is_none());
        })
        .unwrap();
    }

    #[gpui::test]
    fn try_again_reads_the_history_after_a_failure(cx: &mut TestAppContext) {
        // A folder that is not there yet, so that no repository above the temporary folder is found.
        let dir = tempfile::tempdir().unwrap();
        let dir = &dir.path().join("repository");
        let (window, view) = open_path(cx, dir);
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("history-failed").visible());
        })
        .unwrap();

        git(
            dir.parent().unwrap(),
            &["init", "-q", "-b", "main", "repository"],
        );
        git(dir, &["commit", "-q", "--allow-empty", "-m", "first"]);
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("try-again", cx);
        })
        .unwrap();
        wait_while_loading(cx, &view);
        view.read_with(cx, |view, _| assert_eq!(view.len(), 1));
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("history-failed").is_none());
            assert!(window.find(("subject", 0usize)).visible());
        })
        .unwrap();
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
            assert!(window.find("history-failed").visible());
            assert!(
                window.try_find("try-again").is_none(),
                "a graph laid out already has no repository to read again"
            );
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
            assert!(window.try_find("history-failed").is_none());
            assert!(window.find("history-stopped").visible());
        })
        .unwrap();
    }

    #[gpui::test]
    fn only_a_subject_too_long_for_its_column_fades(cx: &mut TestAppContext) {
        let mut builder = GraphBuilder::new();
        let mut long = commit(2, &[1]);
        long.subject = "a subject much too long for any window ".repeat(40);
        builder.push(long);
        builder.push(commit(1, &[]));
        let (window, _) = open(cx, GraphView::new(builder.take()));
        // The first frame lays the list out, and the rows learn its width at the next.
        cx.run_until_parked_with_frame();
        cx.run_until_parked_with_frame();
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            let gradient = subject_fade_gradient(rgb(BACKGROUND));
            let fades: Vec<_> = window
                .painted_quads()
                .iter()
                .filter(|quad| quad.background == gradient)
                .map(|quad| quad.bounds)
                .collect();
            let author = window
                .find(("author", 0usize))
                .bounds()
                .scale(window.scale_factor());
            assert_eq!(fades.len(), 1, "only the long subject fades");
            assert_eq!(
                fades[0].right(),
                author.left(),
                "the fade ends at the column's edge"
            );
            assert_eq!(fades[0].top(), author.top());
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
