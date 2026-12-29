//! The diff pane under the graph, as the user chose in `docs/proposals/diff-view.md`:
//! the commit's files on the left, and the selected file's diff in GPUI Kit's component,
//! with the context, entire-file, whitespace and layout controls at the right end of its header.
//! Sizes and colors come from `docs/proposals/diff-view-mockups.html`,
//! and the icons from `docs/proposals/diff-view-switch-mockups.html`.

use std::ops::Range;

use gpui_kit::base::{ObservedElement, TestSupportExt as _};
use gpui_kit::component::Icon;
use gpui_kit::component::diff::{Diff, DiffChangeIndicator, DiffFile, DiffMode, DiffState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pargit_core::diff::{DiffContent, DiffLayout, DiffLoader, DiffPane, DiffRequest};
use pargit_core::format::line_count;
use pargit_git::{CommitId, DiffOptions, FileDiff, Repository};

const FILE_LIST_WIDTH: Pixels = px(250.);
const FILE_ROW_HEIGHT: Pixels = px(22.);
const HEADER_HEIGHT: Pixels = px(28.);
const CONTROL_WIDTH: Pixels = px(24.);
const CONTROL_HEIGHT: Pixels = px(22.);
const SWITCH_CELL_HEIGHT: Pixels = px(20.);

const BACKGROUND: u32 = 0x1c1e23;
const TEXT: u32 = 0xd5d8de;
const STRONG_TEXT: u32 = 0xe6e9ef;
const MUTED_TEXT: u32 = 0x8b919c;
const BORDER: u32 = 0x2c3038;
const SELECTED_BACKGROUND: u32 = 0x2b3a55;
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

pub struct DiffView {
    pane: DiffPane,
    /// `None` when the repository could not be opened; `notice` then says why.
    loader: Option<DiffLoader>,
    notice: Option<String>,
    subject: Option<String>,
    /// The patches of the files in `pane`, in the same order.
    parsed: Vec<ParsedFile>,
    state: Entity<DiffState>,
    files: UniformListScrollHandle,
    /// Dropping it drops the receiver, so the loader skips a request that is still waiting.
    loading: Task<()>,
}

impl DiffView {
    /// A pane that loads diffs from `repo`, or shows why it cannot.
    pub fn new(repo: Result<Repository, String>, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| DiffState::new([], cx).with_context_lines(None));
        let loader = repo.and_then(|repo| {
            DiffLoader::new(repo)
                .map_err(|error| format!("could not start the diff thread: {error}"))
        });
        let (loader, notice) = match loader {
            Ok(loader) => (Some(loader), None),
            Err(error) => (None, Some(error)),
        };
        Self {
            pane: DiffPane::default(),
            loader,
            notice,
            subject: None,
            parsed: Vec::new(),
            state,
            files: UniformListScrollHandle::new(),
            loading: Task::ready(()),
        }
    }

    pub fn pane(&self) -> &DiffPane {
        &self.pane
    }

    pub fn show_commit(&mut self, commit: CommitId, subject: String, cx: &mut Context<Self>) {
        self.subject = Some(subject);
        let request = self.pane.show_commit(commit);
        self.load(request, cx);
    }

    /// Shows why the commit to open could not be found.
    pub fn show_notice(&mut self, notice: String, cx: &mut Context<Self>) {
        self.notice = Some(notice);
        cx.notify();
    }

    pub fn select_file(&mut self, index: usize, cx: &mut Context<Self>) {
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

    /// Computes the diff on the loader's thread, then parses each file's patch on the background executor,
    /// so that neither blocks a frame.
    fn load(&mut self, request: Option<DiffRequest>, cx: &mut Context<Self>) {
        cx.notify();
        let (Some(request), Some(loader)) = (request, &self.loader) else {
            return;
        };
        let receiver = loader.load(request);
        self.loading = cx.spawn(async move |view, cx| {
            // A newer request took this one's place.
            let Ok(result) = receiver.await else {
                return;
            };
            let (result, parsed) = cx
                .background_spawn(async move {
                    let parsed = match &result {
                        Ok(files) => files.iter().map(parse).collect(),
                        Err(_) => Vec::new(),
                    };
                    (result, parsed)
                })
                .await;
            let _ = view.update(cx, |view, cx| view.finish(request, result, parsed, cx));
        });
    }

    fn finish(
        &mut self,
        request: DiffRequest,
        result: Result<Vec<FileDiff>, String>,
        parsed: Vec<ParsedFile>,
        cx: &mut Context<Self>,
    ) {
        if self.pane.commit() != Some(request.commit) || self.pane.options() != request.options {
            return;
        }
        self.pane.finish(request, result);
        self.parsed = parsed;
        self.show_selected_file(cx);
    }

    fn show_selected_file(&mut self, cx: &mut Context<Self>) {
        let file = self
            .pane
            .selected()
            .and_then(|index| self.parsed.get(index))
            .and_then(|parsed| parsed.as_ref().ok())
            .cloned();
        self.state.update(cx, |state, cx| state.set_files(file, cx));
        cx.notify();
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

    fn render_file_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let DiffContent::Loaded(files) = self.pane.content() else {
            return div().into_any_element();
        };
        let summary = format!(
            " in {} {}",
            files.len(),
            if files.len() == 1 { "file" } else { "files" }
        );
        let view = cx.entity();
        div()
            .w(FILE_LIST_WIDTH)
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(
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
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_color(rgb(ADDED))
                                    .child(format!("+{}", line_count(files.lines_added()))),
                            )
                            .child(
                                div()
                                    .text_color(rgb(REMOVED))
                                    .child(format!("−{}", line_count(files.lines_removed()))),
                            )
                            .child(summary),
                    ),
            )
            .child(
                uniform_list("files", files.len(), move |range, _, cx| {
                    view.read(cx).render_file_rows(range, &view)
                })
                .track_scroll(&self.files)
                .flex_1(),
            )
            .into_any_element()
    }

    fn render_diff(&self, cx: &mut Context<Self>) -> AnyElement {
        let message = match (&self.notice, self.pane.content()) {
            (Some(notice), _) => Some(notice.clone()),
            (None, DiffContent::Empty) => Some("Select a commit to see its changes.".to_owned()),
            (None, DiffContent::Loading) => Some("Loading the changes…".to_owned()),
            (None, DiffContent::Failed(error)) => Some(error.clone()),
            (None, DiffContent::Loaded(files)) if files.is_empty() => {
                Some("This commit changes no files.".to_owned())
            }
            (None, DiffContent::Loaded(_)) => None,
        };
        if let Some(message) = message {
            return centered(message).into_any_element();
        }
        let Some(file) = self.pane.selected_file() else {
            return div().into_any_element();
        };
        let parsed = self
            .pane
            .selected()
            .and_then(|index| self.parsed.get(index));
        if let Some(Err(error)) = parsed {
            return centered(format!(
                "The patch of {} could not be read: {error}",
                file.path
            ))
            .into_any_element();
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

impl Render for DiffView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("diff-pane")
            .test_support()
            .size_full()
            .flex()
            .bg(rgb(BACKGROUND))
            .text_color(rgb(TEXT))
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
                control("fewer-lines", FEWER_LINES_ICON, px(16.), false)
                    .tooltip_text(format!(
                        "Show fewer lines around each change (now {context})"
                    ))
                    .when(context_changes && context > 0, |control| {
                        control.on_click(action(DiffView::fewer_lines))
                    })
                    .when(!context_changes || context == 0, |control| {
                        control.opacity(0.4)
                    }),
            )
            .child(
                control("more-lines", MORE_LINES_ICON, px(16.), false)
                    .tooltip_text(format!(
                        "Show more lines around each change (now {context})"
                    ))
                    .when(context_changes, |control| {
                        control.on_click(action(DiffView::more_lines))
                    })
                    .when(!context_changes, |control| control.opacity(0.4)),
            )
            .child(separator())
            .child(
                control(
                    "entire-file",
                    ENTIRE_FILE_ICON,
                    px(14.),
                    options.entire_file,
                )
                .tooltip_text("Show the entire file")
                .on_click(action(DiffView::toggle_entire_file)),
            )
            .child(
                control(
                    "ignore-whitespace",
                    WHITESPACE_ICON,
                    px(14.),
                    options.ignore_whitespace,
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

fn parse(file: &FileDiff) -> ParsedFile {
    let mut files = DiffFile::parse(&file.patch).map_err(|error| error.to_string())?;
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
            .child(format!("{sign}{}", line_count(count)))
    };
    [count('+', added, ADDED), count('−', removed, REMOVED)]
}

fn centered(message: String) -> Div {
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(MUTED_TEXT))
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

/// A header control: an icon in a square that is filled while its toggle is on.
fn control(
    id: &'static str,
    svg: &'static [u8],
    width: Pixels,
    on: bool,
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
        .map(|control| {
            if on {
                control.bg(rgb(CONTROL_ON)).text_color(rgb(0xffffff))
            } else {
                control.hover(|style| style.bg(rgb(CONTROL_HOVER)))
            }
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

trait TooltipText {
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
    use super::{DiffView, FILE_LIST_WIDTH, parse};
    use gpui_kit::base::Root;
    use gpui_kit::component::diff::DiffMode;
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
            view.update(cx, |view, _| view.notice = None);
        }
        (window, view)
    }

    /// A pane that shows a commit of two files, as if the loader had answered.
    fn loaded(cx: &mut TestAppContext) -> (WindowHandle<Root>, Entity<DiffView>) {
        let (window, view) = open(cx, None);
        view.update(cx, |view, cx| {
            let commit = CommitId::from_hex(&"a".repeat(40)).unwrap();
            view.show_commit(commit, "change two files".to_owned(), cx);
            let files = vec![file("src/a.rs"), file("src/b.rs")];
            let parsed = files.iter().map(parse).collect();
            let request = DiffRequest {
                commit,
                options: view.pane.options(),
            };
            view.finish(request, Ok(files), parsed, cx);
        });
        (window, view)
    }

    fn shown_path(view: &Entity<DiffView>, cx: &mut TestAppContext) -> String {
        view.read_with(cx, |view, cx| {
            view.state.read(cx).files()[0].path().to_string()
        })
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
        assert_eq!(shown_path(&view, cx), "src/b.rs");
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
    fn shows_why_the_repository_could_not_be_opened(cx: &mut TestAppContext) {
        let (window, view) = open(cx, Some("not a git repository"));
        view.read_with(cx, |view, _| {
            assert!(matches!(view.pane.content(), DiffContent::Empty))
        });
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("diff-message").visible());
        })
        .unwrap();
    }
}
