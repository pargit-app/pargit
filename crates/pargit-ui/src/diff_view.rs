//! The diff pane under the graph, as the user chose in `docs/proposals/diff-view.md`:
//! the commit's files on the left, and the selected file's diff in GPUI Kit's component,
//! with the context, entire-file, whitespace and layout controls at the right end of its header.
//! Sizes and colors come from `docs/proposals/diff-view-mockups.html`,
//! and the icons from `docs/proposals/diff-view-switch-mockups.html`.

use std::ops::Range;

use gpui_kit::base::{ObservedElement, TestSupportExt as _};
use gpui_kit::component::Icon;
use gpui_kit::component::diff::{
    Diff, DiffChangeIndicator, DiffFile, DiffMode, DiffSide, DiffState,
};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pargit_core::diff::{DiffContent, DiffLayout, DiffLoader, DiffPane, DiffRequest};
use pargit_core::format::grouped_count;
use pargit_git::{CommitId, DiffOptions, FileDiff, Repository};

use crate::colors::{BACKGROUND, BORDER, MUTED_TEXT, SELECTED_BACKGROUND, STRONG_TEXT, TEXT};

const FILE_LIST_WIDTH: Pixels = px(250.);
const FILE_ROW_HEIGHT: Pixels = px(22.);
const HEADER_HEIGHT: Pixels = px(28.);
const CONTROL_WIDTH: Pixels = px(24.);
const CONTROL_HEIGHT: Pixels = px(22.);
const SWITCH_CELL_HEIGHT: Pixels = px(20.);

const ADDED: u32 = 0x57b26a;
const REMOVED: u32 = 0xe0605a;
const CONTROL_TEXT: u32 = 0xaab0bb;
const CONTROL_HOVER: u32 = 0x2f343d;
const CONTROL_ON: u32 = 0x3a4a66;
const CONTROL_BORDER: u32 = 0x3a404b;

const FEWER_LINES_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="14" viewBox="0 0 16 14" fill="none" stroke="currentColor" stroke-width="1.4"><path d="M1 7h5.5"/><path d="M8.5 3.5h6M8.5 7h6M8.5 10.5h6"/></svg>"#;
const MORE_LINES_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="14" viewBox="0 0 16 14" fill="none" stroke="currentColor" stroke-width="1.4"><path d="M1 7h5.5M3.75 4.25v5.5"/><path d="M8.5 3.5h6M8.5 7h6M8.5 10.5h6"/></svg>"#;
const ENTIRE_FILE_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.3"><path d="M3 1.5h5.5L11 4v8.5H3z"/><path d="M5 6.5h4M5 8.5h4M5 10.5h4"/></svg>"#;
const WHITESPACE_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.4"><path d="M2 8v2.5h10V8"/></svg>"#;
const UNIFIED_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.3"><rect x="2" y="2" width="10" height="10" rx="1"/><path d="M4.5 5.5h5M4.5 8.5h5"/></svg>"#;
const SIDE_BY_SIDE_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.3"><rect x="2" y="2" width="10" height="10" rx="1"/><path d="M7 2v10"/></svg>"#;

/// A file's patch as GPUI Kit parsed it, or why it could not.
type ParsedFile = Result<DiffFile, String>;

/// Where the pane loads diffs from, or why it cannot.
enum Loader {
    Running(DiffLoader),
    /// The repository could not be opened. The pane stays empty, since the graph above says why.
    NoRepository,
    /// The diff thread could not start, for the reason the pane shows.
    Failed(String),
    /// None, for tests that answer the requests themselves.
    #[cfg(test)]
    Answered,
}

impl Loader {
    fn start(repo: Result<Repository, String>) -> Self {
        match repo.map(DiffLoader::new) {
            Ok(Ok(loader)) => Self::Running(loader),
            Ok(Err(error)) => Self::Failed(format!("could not start the diff thread: {error}")),
            Err(_) => Self::NoRepository,
        }
    }
}

pub struct DiffView {
    pane: DiffPane,
    loader: Loader,
    /// Set while the graph above shows that the repository has no commits; the pane is then empty.
    history_empty: bool,
    /// Why the commit named on the command line could not be found, until another commit is shown.
    notice: Option<String>,
    subject: Option<String>,
    /// Each file's parsed patch once it has been selected, in the order of the pane's files.
    /// Only the files the user looks at are parsed, so the first file shows without waiting for the others.
    parsed: Vec<Option<ParsedFile>>,
    state: Entity<DiffState>,
    /// The commit whose file the Kit's state holds, to keep the scroll position only within one commit.
    shown_commit: Option<CommitId>,
    files: UniformListScrollHandle,
    /// Dropping it drops the receiver, so the loader skips a request that is still waiting.
    loading: Task<()>,
    parsing: Task<()>,
}

impl DiffView {
    /// A pane that loads diffs from `repo`, or shows why it cannot.
    pub fn new(repo: Result<Repository, String>, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| DiffState::new([], cx).with_context_lines(None));
        Self {
            pane: DiffPane::default(),
            loader: Loader::start(repo),
            history_empty: false,
            notice: None,
            subject: None,
            parsed: Vec::new(),
            state,
            shown_commit: None,
            files: UniformListScrollHandle::new(),
            loading: Task::ready(()),
            parsing: Task::ready(()),
        }
    }

    /// Loads diffs from `repo` from now on, once a repository that could not be opened before is there.
    pub fn reopen(&mut self, repo: Result<Repository, String>, cx: &mut Context<Self>) {
        self.loader = Loader::start(repo);
        cx.notify();
    }

    pub fn has_repository(&self) -> bool {
        !matches!(self.loader, Loader::NoRepository)
    }

    /// Follows the graph: a repository without commits leaves the pane empty,
    /// with no report that the commit named on the command line, such as HEAD, could not be found.
    pub fn set_history_empty(&mut self, history_empty: bool, cx: &mut Context<Self>) {
        if self.history_empty != history_empty {
            self.history_empty = history_empty;
            cx.notify();
        }
    }

    pub fn pane(&self) -> &DiffPane {
        &self.pane
    }

    pub fn show_commit(&mut self, commit: CommitId, subject: String, cx: &mut Context<Self>) {
        self.notice = None;
        self.subject = Some(subject);
        let request = self.pane.show_commit(commit);
        if request.is_some() {
            self.files.scroll_to_item(0, ScrollStrategy::Top);
        }
        self.load(request, cx);
    }

    /// Shows why the commit to open could not be found.
    pub fn show_notice(&mut self, notice: String, cx: &mut Context<Self>) {
        self.notice = Some(notice);
        cx.notify();
    }

    pub fn select_file(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.pane.selected() == Some(index) {
            return;
        }
        self.pane.select_file(index);
        self.show_selected_file(cx);
    }

    pub fn fewer_lines(&mut self, cx: &mut Context<Self>) {
        let request = self.pane.fewer_lines();
        self.load(request, cx);
    }

    pub fn more_lines(&mut self, cx: &mut Context<Self>) {
        let request = self.pane.more_lines();
        self.load(request, cx);
    }

    pub fn toggle_entire_file(&mut self, cx: &mut Context<Self>) {
        let request = self.pane.toggle_entire_file();
        self.load(request, cx);
    }

    pub fn toggle_ignore_whitespace(&mut self, cx: &mut Context<Self>) {
        let request = self.pane.toggle_ignore_whitespace();
        self.load(request, cx);
    }

    pub fn set_layout(&mut self, layout: DiffLayout, cx: &mut Context<Self>) {
        self.pane.set_layout(layout);
        let mode = match layout {
            DiffLayout::Unified => DiffMode::Unified,
            DiffLayout::SideBySide => DiffMode::Split,
        };
        self.state.update(cx, |state, cx| state.set_mode(mode, cx));
        cx.notify();
    }

    /// Computes the diff on the loader's thread, so that it never blocks a frame.
    fn load(&mut self, request: Option<DiffRequest>, cx: &mut Context<Self>) {
        cx.notify();
        let (Some(request), Loader::Running(loader)) = (request, &self.loader) else {
            return;
        };
        let receiver = loader.load(request);
        self.loading = cx.spawn(async move |view, cx| {
            // A newer request took this one's place.
            let Ok(result) = receiver.await else {
                return;
            };
            let _ = view.update(cx, |view, cx| view.finish(request, result, cx));
        });
    }

    fn is_current(&self, request: DiffRequest) -> bool {
        self.pane.commit() == Some(request.commit) && self.pane.options() == request.options
    }

    fn finish(
        &mut self,
        request: DiffRequest,
        result: Result<Vec<FileDiff>, String>,
        cx: &mut Context<Self>,
    ) {
        if !self.is_current(request) {
            return;
        }
        self.pane.finish(request, result);
        let files = match self.pane.content() {
            DiffContent::Loaded(files) => files.len(),
            _ => 0,
        };
        self.parsed = vec![None; files];
        self.show_selected_file(cx);
    }

    /// Hands the selected file to the Kit, parsing its patch on the background executor first if it has not been.
    /// Until then the Kit keeps the file it shows.
    fn show_selected_file(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(index) = self.pane.selected() else {
            self.show_parsed(None, cx);
            return;
        };
        match self.parsed.get(index) {
            Some(Some(parsed)) => {
                let file = parsed.as_ref().ok().cloned();
                self.show_parsed(file, cx);
            }
            Some(None) => {
                let (Some(file), Some(commit)) = (self.pane.selected_file(), self.pane.commit())
                else {
                    return;
                };
                let patch = file.patch.clone();
                let request = DiffRequest {
                    commit,
                    options: self.pane.options(),
                };
                self.parsing = cx.spawn(async move |view, cx| {
                    let parsed = cx.background_spawn(async move { parse(&patch) }).await;
                    let _ = view.update(cx, |view, cx| {
                        if !view.is_current(request) {
                            return;
                        }
                        if let Some(slot) = view.parsed.get_mut(index) {
                            *slot = Some(parsed);
                        }
                        if view.pane.selected() == Some(index) {
                            view.show_selected_file(cx);
                        }
                    });
                });
            }
            None => {}
        }
    }

    /// Replaces the Kit's file.
    /// The new diff of the file on screen, as after a change of the options, opens where the old one was scrolled to,
    /// less the height of the pinned file header:
    /// `scroll_to_line` scrolls up by that height so the line is not hidden under it,
    /// and the Kit keeps its exact restore, `rebuild_at_anchor`, to itself.
    fn show_parsed(&mut self, file: Option<DiffFile>, cx: &mut Context<Self>) {
        let commit = self.pane.commit();
        let same_commit = self.shown_commit == commit;
        self.shown_commit = commit;
        self.state.update(cx, |state, cx| {
            let same_file = same_commit
                && matches!((&file, state.files().first()), (Some(new), Some(old)) if new.path() == old.path());
            let top = same_file
                .then(|| {
                    state
                        .top_visible_line(DiffSide::Modified)
                        .or_else(|| state.top_visible_line(DiffSide::Original))
                })
                .flatten();
            state.set_files(file, cx);
            if let Some(top) = top
                && state.has_line(&top)
            {
                state.scroll_to_line(top, cx);
            }
        });
    }

    fn render_file_rows(&self, range: Range<usize>, view: &Entity<Self>) -> Vec<AnyElement> {
        let DiffContent::Loaded(files) = self.pane.content() else {
            return Vec::new();
        };
        range
            .filter_map(|index| {
                let file = files.get(index)?;
                let name = files.list_name(index)?;
                let view = view.clone();
                Some(
                    div()
                        .id(("file", index))
                        .test_support()
                        .h(FILE_ROW_HEIGHT)
                        .w_full()
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .whitespace_nowrap()
                        .when(self.pane.selected() == Some(index), |row| {
                            row.bg(rgb(SELECTED_BACKGROUND))
                        })
                        .on_click(move |_, _, cx| {
                            view.update(cx, |view, cx| view.select_file(index, cx))
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(SharedString::from(name.to_owned())),
                        )
                        .children(line_counts(file.lines_added, file.lines_removed))
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// The column stays while a commit loads, so that the diff beside it does not move.
    fn render_file_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let files = match self.pane.content() {
            DiffContent::Loaded(files) => Some(files),
            _ => None,
        };
        let view = cx.entity();
        div()
            .id("file-list")
            .test_support()
            .w(FILE_LIST_WIDTH)
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(rgb(BORDER))
            .when(self.pane.commit().is_some(), |column| {
                column.child(
                    div()
                        .px(px(10.))
                        .py(px(8.))
                        .border_b_1()
                        .border_color(rgb(BORDER))
                        .when_some(self.subject.clone(), |meta, subject| {
                            meta.child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(STRONG_TEXT))
                                    .mb(px(2.))
                                    .child(SharedString::from(subject)),
                            )
                        })
                        .when_some(files, |meta, files| {
                            meta.child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(div().text_color(rgb(ADDED)).child(format!(
                                        "+{}",
                                        grouped_count(files.lines_added().into())
                                    )))
                                    .child(div().text_color(rgb(REMOVED)).child(format!(
                                        "−{}",
                                        grouped_count(files.lines_removed().into())
                                    )))
                                    .child(format!(
                                        " in {} {}",
                                        files.len(),
                                        if files.len() == 1 { "file" } else { "files" }
                                    )),
                            )
                        }),
                )
            })
            .when_some(files, |column, files| {
                column.child(
                    uniform_list("files", files.len(), move |range, _, cx| {
                        view.read(cx).render_file_rows(range, &view)
                    })
                    .track_scroll(&self.files)
                    .flex_1(),
                )
            })
    }

    fn render_diff(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Loader::Failed(error) = &self.loader {
            return failure(error.clone()).into_any_element();
        }
        if let Some(notice) = &self.notice {
            return failure(notice.clone()).into_any_element();
        }
        let message = match self.pane.content() {
            DiffContent::Empty => Some("Select a commit to see its changes."),
            DiffContent::Loading => Some("Loading the changes…"),
            DiffContent::Failed(error) => return failure(error.clone()).into_any_element(),
            DiffContent::Loaded(files) if files.is_empty() => Some("This commit changes no files."),
            DiffContent::Loaded(_) => None,
        };
        if let Some(message) = message {
            return centered(message.to_owned()).into_any_element();
        }
        let Some(file) = self.pane.selected_file() else {
            return div().into_any_element();
        };
        match self
            .pane
            .selected()
            .and_then(|index| self.parsed.get(index))
        {
            Some(Some(Err(error))) => {
                return failure(format!(
                    "The patch of {} could not be read: {error}",
                    file.path
                ))
                .into_any_element();
            }
            // Parsing; the Kit's file stays on screen if it is this one, as after a change of the options.
            Some(None) if !self.kit_shows(file, cx) => {
                return centered("Loading the changes…".to_owned()).into_any_element();
            }
            _ => {}
        }
        let header = Header {
            name: match &file.previous_path {
                Some(previous) => format!("{previous} → {}", file.path),
                None => file.path.clone(),
            }
            .into(),
            lines_added: file.lines_added,
            lines_removed: file.lines_removed,
            options: self.pane.options(),
            layout: self.pane.layout(),
            view: cx.entity().downgrade(),
        };
        let indicator = match self.pane.layout() {
            DiffLayout::Unified => DiffChangeIndicator::Signs,
            DiffLayout::SideBySide => DiffChangeIndicator::Bars,
        };
        Diff::new(&self.state)
            .change_indicator(indicator)
            .render_header(move |_, _, _| header.render())
            .flex_1()
            .min_w_0()
            .into_any_element()
    }
}

impl DiffView {
    /// Whether the Kit holds a diff of `file` from the commit on screen.
    fn kit_shows(&self, file: &FileDiff, cx: &App) -> bool {
        self.shown_commit == self.pane.commit()
            && self
                .state
                .read(cx)
                .files()
                .first()
                .is_some_and(|shown| shown.path().as_ref() == file.path)
    }
}

impl Render for DiffView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pane = div()
            .id("diff-pane")
            .test_support()
            .size_full()
            .flex()
            .bg(rgb(BACKGROUND));
        if matches!(self.loader, Loader::NoRepository) || self.history_empty {
            return pane;
        }
        pane.text_color(rgb(TEXT))
            .text_size(px(12.5))
            .child(self.render_file_list(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(self.render_diff(cx)),
            )
    }
}

/// What the selected file's header shows.
/// The Kit renders it for the header's row and again for its copy pinned to the top.
#[derive(Clone)]
struct Header {
    name: SharedString,
    lines_added: u32,
    lines_removed: u32,
    options: DiffOptions,
    layout: DiffLayout,
    view: WeakEntity<DiffView>,
}

impl Header {
    /// The selected file's path and line counts, then the controls.
    fn render(&self) -> AnyElement {
        let Self {
            name,
            lines_added,
            lines_removed,
            options,
            layout,
            view,
        } = self.clone();
        let context = options.context_lines;
        let context_changes = !options.entire_file;
        let context_tooltip = |more_or_fewer: &str| {
            if context_changes {
                format!("Show {more_or_fewer} lines around each change (now {context})")
            } else {
                "The entire file shows, so the lines around each change do not apply".to_owned()
            }
        };
        let action = |handler: fn(&mut DiffView, &mut Context<DiffView>)| {
            let view = view.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let _ = view.update(cx, handler);
            }
        };
        let layout_action = |layout: DiffLayout| {
            let view = view.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| view.set_layout(layout, cx));
            }
        };
        div()
            .w_full()
            .h(HEADER_HEIGHT)
            .flex()
            .items_center()
            .gap(px(4.))
            .whitespace_nowrap()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(STRONG_TEXT))
                            .child(name),
                    )
                    .children(line_counts(lines_added, lines_removed)),
            )
            .child(
                control(
                    "fewer-lines",
                    FEWER_LINES_ICON,
                    px(16.),
                    Toggle::Off,
                    context_changes && context > 0,
                )
                .tooltip_text(context_tooltip("fewer"))
                .on_click(action(DiffView::fewer_lines)),
            )
            .child(
                control(
                    "more-lines",
                    MORE_LINES_ICON,
                    px(16.),
                    Toggle::Off,
                    context_changes,
                )
                .tooltip_text(context_tooltip("more"))
                .on_click(action(DiffView::more_lines)),
            )
            .child(separator())
            .child(
                control(
                    "entire-file",
                    ENTIRE_FILE_ICON,
                    px(14.),
                    Toggle::from(options.entire_file),
                    true,
                )
                .tooltip_text("Show the entire file")
                .on_click(action(DiffView::toggle_entire_file)),
            )
            .child(
                control(
                    "ignore-whitespace",
                    WHITESPACE_ICON,
                    px(14.),
                    Toggle::from(options.ignore_whitespace),
                    true,
                )
                .tooltip_text("Hide changes in whitespace")
                .on_click(action(DiffView::toggle_ignore_whitespace)),
            )
            .child(separator())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .border_1()
                    .border_color(rgb(CONTROL_BORDER))
                    .rounded(px(5.))
                    .overflow_hidden()
                    .child(
                        switch_cell("unified", UNIFIED_ICON, layout == DiffLayout::Unified)
                            .tooltip_text("One column")
                            .on_click(layout_action(DiffLayout::Unified)),
                    )
                    .child(
                        switch_cell(
                            "side-by-side",
                            SIDE_BY_SIDE_ICON,
                            layout == DiffLayout::SideBySide,
                        )
                        .border_l_1()
                        .border_color(rgb(CONTROL_BORDER))
                        .tooltip_text("Side by side")
                        .on_click(layout_action(DiffLayout::SideBySide)),
                    ),
            )
            .into_any_element()
    }
}

fn parse(patch: &str) -> ParsedFile {
    let mut files = DiffFile::parse(patch).map_err(|error| error.to_string())?;
    if files.is_empty() {
        return Err("it holds no file".to_owned());
    }
    Ok(files.swap_remove(0))
}

fn line_counts(added: u32, removed: u32) -> [Div; 2] {
    let count = |sign: char, count: u32, color: u32| {
        div()
            .flex_none()
            .ml(px(6.))
            .text_size(px(11.))
            .text_color(rgb(color))
            .child(format!("{sign}{}", grouped_count(count.into())))
    };
    [count('+', added, ADDED), count('−', removed, REMOVED)]
}

/// `message` in the middle of the pane, wrapped to its width.
fn centered(message: String) -> Div {
    centered_under(None, message)
}

/// What failed, in strong text, over git's message `detail`, as the graph shows its own failure.
fn failure(detail: String) -> Div {
    centered_under(Some("Pargit could not show this commit's changes"), detail)
}

fn centered_under(title: Option<&'static str>, message: String) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .px_6()
        .text_center()
        .text_color(rgb(MUTED_TEXT))
        .when_some(title, |column, title| {
            column.child(
                div()
                    .id("diff-failure")
                    .test_support()
                    .text_color(rgb(STRONG_TEXT))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
        })
        .child(
            div()
                .id("diff-message")
                .test_support()
                .child(SharedString::from(message)),
        )
}

fn icon(svg: &'static [u8], width: Pixels) -> Icon {
    Icon::default().data(svg).w(width).h(px(14.))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Toggle {
    On,
    Off,
}

impl From<bool> for Toggle {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

/// A header control: an icon in a square that is filled while its toggle is on.
/// A disabled control is faded, and its clicks do nothing; its tooltip says why.
fn control(
    id: &'static str,
    svg: &'static [u8],
    width: Pixels,
    toggle: Toggle,
    enabled: bool,
) -> ObservedElement<Stateful<Div>> {
    div()
        .id(id)
        .test_support()
        .w(CONTROL_WIDTH)
        .h(CONTROL_HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .text_color(rgb(CONTROL_TEXT))
        .map(|control| match (toggle, enabled) {
            (_, false) => control.opacity(0.4),
            (Toggle::On, true) => control.bg(rgb(CONTROL_ON)).text_color(rgb(0xffffff)),
            (Toggle::Off, true) => control.hover(|style| style.bg(rgb(CONTROL_HOVER))),
        })
        .child(icon(svg, width))
}

/// One cell of the layout switch.
fn switch_cell(id: &'static str, svg: &'static [u8], on: bool) -> ObservedElement<Stateful<Div>> {
    div()
        .id(id)
        .test_support()
        .w(CONTROL_WIDTH)
        .h(SWITCH_CELL_HEIGHT)
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(MUTED_TEXT))
        .when(on, |cell| {
            cell.bg(rgb(CONTROL_ON)).text_color(rgb(0xffffff))
        })
        .child(icon(svg, px(14.)))
}

fn separator() -> Div {
    div()
        .w(px(1.))
        .h(px(16.))
        .mx(px(3.))
        .flex_none()
        .bg(rgb(CONTROL_BORDER))
}

pub(crate) trait TooltipText {
    fn tooltip_text(self, text: impl Into<SharedString>) -> Self;
}

impl<E: StatefulInteractiveElement> TooltipText for E {
    fn tooltip_text(self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
    }
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in `gpui_kit::*`,
    // whose `test` macro then captures the plain `#[test]` that `#[gpui::test]` expands to.
    use super::{DiffView, FILE_LIST_WIDTH, Loader};
    use gpui_kit::base::Root;
    use gpui_kit::component::diff::{DiffLinePosition, DiffMode, DiffSide};
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle, px};
    use pargit_core::diff::{DiffContent, DiffLayout, DiffRequest};
    use pargit_git::{CommitId, FileChange, FileDiff};

    fn file(path: &str) -> FileDiff {
        FileDiff {
            change: FileChange::Modified,
            path: path.to_owned(),
            previous_path: None,
            lines_added: 1,
            lines_removed: 1,
            binary: false,
            patch: format!(
                "diff --git a/{path} b/{path}\nindex 1111111..2222222 100644\n--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-fn old() {{}}\n+fn new() {{}}\n"
            ),
        }
    }

    fn open(
        cx: &mut TestAppContext,
        notice: Option<&str>,
    ) -> (WindowHandle<Root>, Entity<DiffView>) {
        cx.update(gpui_kit::init);
        let mut entity = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| DiffView::new(Err(notice.unwrap_or_default().to_owned()), cx));
            entity = Some(view.clone());
            Root::new(view, window, cx)
        });
        let view = entity.unwrap();
        if notice.is_none() {
            view.update(cx, |view, _| view.loader = Loader::Answered);
        }
        (window, view)
    }

    /// A pane that shows a commit of two files, as if the loader had answered.
    fn loaded(cx: &mut TestAppContext) -> (WindowHandle<Root>, Entity<DiffView>) {
        let (window, view) = open(cx, None);
        view.update(cx, |view, cx| {
            let commit = CommitId::from_hex(&"a".repeat(40)).unwrap();
            view.show_commit(commit, "change two files".to_owned(), cx);
            let request = DiffRequest {
                commit,
                options: view.pane.options(),
            };
            view.finish(request, Ok(vec![file("src/a.rs"), file("src/b.rs")]), cx);
        });
        cx.run_until_parked();
        (window, view)
    }

    fn shown_path(view: &Entity<DiffView>, cx: &mut TestAppContext) -> String {
        view.read_with(cx, |view, cx| {
            view.state.read(cx).files()[0].path().to_string()
        })
    }

    #[test]
    fn reads_the_paths_git_quotes() {
        let path = |quoted: &str| {
            let patch = format!(
                "diff --git \"a/{quoted}\" \"b/{quoted}\"\nindex 1111111..2222222 100644\n--- \"a/{quoted}\"\n+++ \"b/{quoted}\"\n@@ -1 +1 @@\n-old\n+new\n"
            );
            super::parse(&patch).unwrap().path().to_string()
        };
        assert_eq!(path(r"tab\there.txt"), "tab\there.txt");
        assert_eq!(path(r"\303\251t\303\251.txt"), "été.txt");
        assert_eq!(
            path(r"\351t\351.txt"),
            "\u{fffd}t\u{fffd}.txt",
            "a path that is not UTF-8"
        );
    }

    #[gpui::test]
    fn lists_the_files_and_shows_the_selected_ones_diff(cx: &mut TestAppContext) {
        let (window, view) = loaded(cx);
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            let row = window.find(("file", 1usize));
            assert!(row.visible());
            assert_eq!(
                row.bounds().size.width,
                FILE_LIST_WIDTH - px(1.),
                "a row spans the list, but for its border"
            );
            assert!(window.find("fewer-lines").visible());
        })
        .unwrap();
        assert_eq!(shown_path(&view, cx), "src/a.rs");

        cx.update_window(window.into(), |_, window, cx| {
            window.click(("file", 1usize), cx)
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(shown_path(&view, cx), "src/b.rs");
    }

    #[gpui::test]
    fn new_options_keep_the_file_scrolled_where_it_was(cx: &mut TestAppContext) {
        let (window, view) = open(cx, None);
        let commit = CommitId::from_hex(&"a".repeat(40)).unwrap();
        let long_file = || {
            let mut patch = "diff --git a/long.rs b/long.rs\n--- a/long.rs\n+++ b/long.rs\n@@ -1,200 +1,200 @@\n".to_owned();
            for line in 1..=200 {
                patch.push_str(&format!(
                    "-let old_{line} = {line};\n+let new_{line} = {line};\n"
                ));
            }
            FileDiff {
                lines_added: 200,
                lines_removed: 200,
                patch,
                ..file("long.rs")
            }
        };
        let render = |cx: &mut TestAppContext| {
            cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
                .unwrap();
        };
        let top = |cx: &mut TestAppContext| {
            view.read_with(cx, |view, cx| {
                view.state
                    .read(cx)
                    .top_visible_line(DiffSide::Modified)
                    .map(|line| line.line())
            })
        };
        view.update(cx, |view, cx| {
            view.show_commit(commit, "a long change".to_owned(), cx);
            let request = DiffRequest {
                commit,
                options: view.pane.options(),
            };
            view.finish(request, Ok(vec![long_file()]), cx);
        });
        cx.run_until_parked();
        render(cx);
        view.update(cx, |view, cx| {
            view.state.update(cx, |state, cx| {
                state.scroll_to_line(
                    DiffLinePosition::new("long.rs", DiffSide::Modified, 150),
                    cx,
                )
            })
        });
        render(cx);
        let before = top(cx).expect("the diff is laid out");
        assert!(before > 100, "scrolled to line {before}");

        view.update(cx, |view, cx| {
            view.toggle_ignore_whitespace(cx);
            let request = DiffRequest {
                commit,
                options: view.pane.options(),
            };
            view.finish(request, Ok(vec![long_file()]), cx);
        });
        cx.run_until_parked();
        render(cx);
        let after = top(cx).expect("the diff is laid out");
        assert!(
            (before - 2..=before).contains(&after),
            "line {before} was on top, and line {after} is after the reload"
        );
    }

    #[gpui::test]
    fn parses_only_the_files_the_user_looks_at(cx: &mut TestAppContext) {
        let (_, view) = loaded(cx);
        let parsed = |cx: &mut TestAppContext| {
            view.read_with(cx, |view, _| {
                view.parsed.iter().map(Option::is_some).collect::<Vec<_>>()
            })
        };
        assert_eq!(parsed(cx), [true, false]);
        view.update(cx, |view, cx| view.select_file(1, cx));
        cx.run_until_parked();
        assert_eq!(parsed(cx), [true, true]);
    }

    #[gpui::test]
    fn the_file_list_stays_while_the_next_commit_loads(cx: &mut TestAppContext) {
        let (window, view) = loaded(cx);
        view.update(cx, |view, cx| {
            let next = CommitId::from_hex(&"b".repeat(40)).unwrap();
            view.show_commit(next, "the next commit".to_owned(), cx);
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("file-list").bounds().size.width,
                FILE_LIST_WIDTH
            );
            assert!(window.find("diff-message").visible());
        })
        .unwrap();
    }

    #[gpui::test]
    fn another_commit_replaces_the_notice_about_the_command_line_one(cx: &mut TestAppContext) {
        let (_, view) = open(cx, None);
        view.update(cx, |view, cx| {
            view.show_notice("finding the commit no-such-branch".to_owned(), cx);
            let commit = CommitId::from_hex(&"a".repeat(40)).unwrap();
            view.show_commit(commit, "a commit".to_owned(), cx);
            assert_eq!(view.notice, None);
        });
    }

    #[gpui::test]
    fn the_header_controls_change_the_options(cx: &mut TestAppContext) {
        let (window, view) = loaded(cx);
        let options = |cx: &mut TestAppContext| view.read_with(cx, |view, _| view.pane.options());
        let click = |id: &'static str, cx: &mut TestAppContext| {
            cx.update_window(window.into(), |_, window, cx| {
                window.render_frame(cx);
                window.click(id, cx);
            })
            .unwrap();
        };
        click("more-lines", cx);
        assert_eq!(options(cx).context_lines, 4);
        click("fewer-lines", cx);
        assert_eq!(options(cx).context_lines, 3);
        click("ignore-whitespace", cx);
        assert!(options(cx).ignore_whitespace);
        click("entire-file", cx);
        assert!(options(cx).entire_file);
        click("more-lines", cx);
        assert_eq!(
            options(cx).context_lines,
            3,
            "the context size waits while the entire file shows"
        );
    }

    #[gpui::test]
    fn the_layout_switch_shows_the_sides_apart_and_back(cx: &mut TestAppContext) {
        let (window, view) = loaded(cx);
        let mode = |cx: &mut TestAppContext| {
            view.read_with(cx, |view, cx| {
                (view.pane.layout(), view.state.read(cx).mode())
            })
        };
        for (id, expected) in [
            ("side-by-side", (DiffLayout::SideBySide, DiffMode::Split)),
            ("unified", (DiffLayout::Unified, DiffMode::Unified)),
        ] {
            cx.update_window(window.into(), |_, window, cx| {
                window.render_frame(cx);
                window.click(id, cx);
            })
            .unwrap();
            assert_eq!(mode(cx), expected);
        }
    }

    #[gpui::test]
    fn leaves_the_pane_empty_without_a_repository(cx: &mut TestAppContext) {
        let (window, view) = open(cx, Some("not a git repository"));
        view.read_with(cx, |view, _| {
            assert!(matches!(view.pane.content(), DiffContent::Empty))
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("diff-pane").visible());
            assert!(
                window.try_find("diff-message").is_none(),
                "the graph above says why"
            );
            assert!(window.try_find("file-list").is_none());
        })
        .unwrap();
    }

    #[gpui::test]
    fn a_failed_diff_says_what_failed_over_gits_message(cx: &mut TestAppContext) {
        let (window, view) = open(cx, None);
        view.update(cx, |view, cx| {
            let commit = CommitId::from_hex(&"a".repeat(40)).unwrap();
            view.show_commit(commit, "a commit".to_owned(), cx);
            let request = DiffRequest {
                commit,
                options: view.pane.options(),
            };
            view.finish(
                request,
                Err("object 4f1c2a9e could not be found".into()),
                cx,
            );
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            let title = window.find("diff-failure").bounds();
            let message = window.find("diff-message").bounds();
            assert!(title.bottom() <= message.top(), "the title comes first");
        })
        .unwrap();
    }
}
