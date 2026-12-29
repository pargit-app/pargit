//! The diff pane: a commit's changed files, the selected one, and how its diff is shown.
//!
//! The pane decides what to load and keeps what arrives;
//! a [`DiffLoader`] computes the diffs on a thread of its own.

use std::sync::{Arc, Condvar, Mutex, PoisonError};

use futures::channel::oneshot;
use pargit_git::{CommitId, DiffOptions, FileChange, FileDiff, Repository};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffLayout {
    /// One column, removed lines before added ones.
    #[default]
    Unified,
    SideBySide,
}

/// A diff for the pane to load: the commit and the options it is shown with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffRequest {
    pub commit: CommitId,
    pub options: DiffOptions,
}

/// What the pane holds for its commit.
#[derive(Debug)]
pub enum DiffContent {
    /// No commit is selected.
    Empty,
    Loading,
    Loaded(ChangedFiles),
    Failed(String),
}

/// A commit's changed files, in path order.
#[derive(Debug)]
pub struct ChangedFiles {
    files: Vec<FileDiff>,
    /// Bytes of the directory that every path starts with, which the file list leaves out.
    common_directory_len: usize,
}

impl ChangedFiles {
    fn new(files: Vec<FileDiff>) -> Self {
        let common_directory_len =
            common_directory_len(files.iter().map(|file| file.path.as_str()));
        Self {
            files,
            common_directory_len,
        }
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&FileDiff> {
        self.files.get(index)
    }

    pub fn iter(&self) -> impl Iterator<Item = &FileDiff> {
        self.files.iter()
    }

    /// The name the file list shows: the path without the directory all the files share.
    pub fn list_name(&self, index: usize) -> Option<&str> {
        Some(&self.files.get(index)?.path[self.common_directory_len..])
    }

    pub fn lines_added(&self) -> u32 {
        self.files.iter().map(|file| file.lines_added).sum()
    }

    pub fn lines_removed(&self) -> u32 {
        self.files.iter().map(|file| file.lines_removed).sum()
    }

    fn position(&self, path: &str, change: FileChange) -> Option<usize> {
        self.files
            .iter()
            .position(|file| file.path == path && file.change == change)
            .or_else(|| self.files.iter().position(|file| file.path == path))
    }
}

/// The length of the longest directory prefix, ending in `/`, that every path starts with.
fn common_directory_len<'a>(mut paths: impl Iterator<Item = &'a str>) -> usize {
    let Some(first) = paths.next() else {
        return 0;
    };
    let mut common = first.rfind('/').map_or(0, |slash| slash + 1);
    for path in paths {
        while !path.starts_with(&first[..common]) {
            common = first[..common - 1].rfind('/').map_or(0, |slash| slash + 1);
        }
    }
    common
}

/// The diff pane's state.
/// Each change that needs a new diff returns the [`DiffRequest`] to load,
/// and [`Self::finish`] keeps a result only if it answers the latest request.
#[derive(Debug)]
pub struct DiffPane {
    commit: Option<CommitId>,
    options: DiffOptions,
    layout: DiffLayout,
    content: DiffContent,
    selected: Option<usize>,
}

impl Default for DiffPane {
    fn default() -> Self {
        Self {
            commit: None,
            options: DiffOptions::default(),
            layout: DiffLayout::default(),
            content: DiffContent::Empty,
            selected: None,
        }
    }
}

impl DiffPane {
    pub fn commit(&self) -> Option<CommitId> {
        self.commit
    }

    pub fn options(&self) -> DiffOptions {
        self.options
    }

    pub fn layout(&self) -> DiffLayout {
        self.layout
    }

    pub fn content(&self) -> &DiffContent {
        &self.content
    }

    /// The selected file's index in [`ChangedFiles`].
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn selected_file(&self) -> Option<&FileDiff> {
        match &self.content {
            DiffContent::Loaded(files) => files.get(self.selected?),
            _ => None,
        }
    }

    /// Shows `commit`, starting with its first file once it loads.
    /// Showing the commit again after its load failed tries again.
    pub fn show_commit(&mut self, commit: CommitId) -> Option<DiffRequest> {
        if self.commit == Some(commit) && !matches!(self.content, DiffContent::Failed(_)) {
            return None;
        }
        self.commit = Some(commit);
        self.selected = None;
        self.content = DiffContent::Loading;
        self.request()
    }

    /// Keeps `result` if it answers the latest request,
    /// and keeps the selected file selected if the new diff still has it.
    pub fn finish(&mut self, request: DiffRequest, result: Result<Vec<FileDiff>, String>) {
        if self.request() != Some(request) {
            return;
        }
        let previous = self
            .selected_file()
            .map(|file| (file.path.clone(), file.change));
        self.content = match result {
            Ok(files) => {
                let files = ChangedFiles::new(files);
                self.selected = previous
                    .and_then(|(path, change)| files.position(&path, change))
                    .or((!files.is_empty()).then_some(0));
                DiffContent::Loaded(files)
            }
            Err(error) => {
                self.selected = None;
                DiffContent::Failed(error)
            }
        };
    }

    /// Shows no commit, as when none is selected.
    pub fn clear(&mut self) {
        self.commit = None;
        self.selected = None;
        self.content = DiffContent::Empty;
    }

    pub fn select_file(&mut self, index: usize) {
        if let DiffContent::Loaded(files) = &self.content
            && index < files.len()
        {
            self.selected = Some(index);
        }
    }

    /// One line less around each change, down to none.
    /// While the entire file shows, the context size changes nothing.
    pub fn fewer_lines(&mut self) -> Option<DiffRequest> {
        if self.options.entire_file {
            return None;
        }
        let context_lines = self.options.context_lines.checked_sub(1)?;
        self.set_options(DiffOptions {
            context_lines,
            ..self.options
        })
    }

    /// One line more around each change.
    pub fn more_lines(&mut self) -> Option<DiffRequest> {
        if self.options.entire_file {
            return None;
        }
        self.set_options(DiffOptions {
            context_lines: self.options.context_lines.saturating_add(1),
            ..self.options
        })
    }

    pub fn toggle_entire_file(&mut self) -> Option<DiffRequest> {
        self.set_options(DiffOptions {
            entire_file: !self.options.entire_file,
            ..self.options
        })
    }

    pub fn toggle_ignore_whitespace(&mut self) -> Option<DiffRequest> {
        self.set_options(DiffOptions {
            ignore_whitespace: !self.options.ignore_whitespace,
            ..self.options
        })
    }

    /// Switches between one column and side by side, which needs no new diff.
    pub fn set_layout(&mut self, layout: DiffLayout) {
        self.layout = layout;
    }

    /// The diff the pane waits for or shows.
    fn request(&self) -> Option<DiffRequest> {
        Some(DiffRequest {
            commit: self.commit?,
            options: self.options,
        })
    }

    /// Changes the options and asks for the diff they need.
    /// The files on screen stay until it arrives.
    fn set_options(&mut self, options: DiffOptions) -> Option<DiffRequest> {
        if options == self.options {
            return None;
        }
        self.options = options;
        self.request()
    }
}

type DiffResult = Result<Vec<FileDiff>, String>;

/// Computes diffs on one thread, the latest request first.
/// A request that waits when a newer one comes is dropped unanswered:
/// its receiver yields [`oneshot::Canceled`].
/// So clicking through commits runs at most one diff besides the one the pane waits for.
pub struct DiffLoader {
    queue: Arc<Queue>,
}

#[derive(Default)]
struct Queue {
    state: Mutex<QueueState>,
    changed: Condvar,
}

#[derive(Default)]
struct QueueState {
    waiting: Option<(DiffRequest, oneshot::Sender<DiffResult>)>,
    closed: bool,
}

impl DiffLoader {
    /// Starts the thread, which ends when the loader is dropped.
    pub fn new(repo: Repository) -> std::io::Result<Self> {
        let queue = Arc::new(Queue::default());
        let worker_queue = Arc::clone(&queue);
        std::thread::Builder::new()
            .name("diff".into())
            .spawn(move || {
                while let Some((request, sender)) = worker_queue.next() {
                    // The pane no longer waits for it.
                    if sender.is_canceled() {
                        continue;
                    }
                    let result = repo
                        .commit_diff(request.commit, &request.options)
                        .map_err(|error| format!("{error:#}"));
                    let _ = sender.send(result);
                }
            })?;
        Ok(Self { queue })
    }

    /// Asks for the diff of `request`, in place of any request still waiting.
    pub fn load(&self, request: DiffRequest) -> oneshot::Receiver<DiffResult> {
        let (sender, receiver) = oneshot::channel();
        self.queue.lock().waiting = Some((request, sender));
        self.queue.changed.notify_one();
        receiver
    }
}

impl Drop for DiffLoader {
    fn drop(&mut self) {
        let mut state = self.queue.lock();
        state.closed = true;
        state.waiting = None;
        drop(state);
        self.queue.changed.notify_one();
    }
}

impl Queue {
    fn lock(&self) -> std::sync::MutexGuard<'_, QueueState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next request to compute, or `None` once the loader is dropped.
    fn next(&self) -> Option<(DiffRequest, oneshot::Sender<DiffResult>)> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(waiting) = state.waiting.take() {
                return Some(waiting);
            }
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(hex_digit: char) -> CommitId {
        CommitId::from_hex(&hex_digit.to_string().repeat(40)).unwrap()
    }

    fn file(path: &str, change: FileChange, added: u32, removed: u32) -> FileDiff {
        FileDiff {
            change,
            path: path.to_owned(),
            previous_path: None,
            lines_added: added,
            lines_removed: removed,
            binary: false,
            patch: String::new(),
        }
    }

    fn loaded(pane: &DiffPane) -> &ChangedFiles {
        match pane.content() {
            DiffContent::Loaded(files) => files,
            other => panic!("expected files, found {other:?}"),
        }
    }

    #[test]
    fn selects_the_first_file_once_a_commit_loads() {
        let mut pane = DiffPane::default();
        let request = pane.show_commit(commit('a')).unwrap();
        assert!(matches!(pane.content(), DiffContent::Loading));
        pane.finish(
            request,
            Ok(vec![
                file("src/a.rs", FileChange::Modified, 2, 1),
                file("src/b.rs", FileChange::Added, 5, 0),
            ]),
        );
        assert_eq!(pane.selected(), Some(0));
        assert_eq!(loaded(&pane).lines_added(), 7);
        assert_eq!(loaded(&pane).lines_removed(), 1);
    }

    #[test]
    fn drops_a_result_that_answers_an_older_request() {
        let mut pane = DiffPane::default();
        let first = pane.show_commit(commit('a')).unwrap();
        let second = pane.show_commit(commit('b')).unwrap();
        pane.finish(first, Ok(vec![file("old.rs", FileChange::Added, 1, 0)]));
        assert!(matches!(pane.content(), DiffContent::Loading));
        pane.finish(second, Ok(vec![file("new.rs", FileChange::Added, 1, 0)]));
        assert_eq!(pane.selected_file().unwrap().path, "new.rs");
    }

    #[test]
    fn steps_the_context_one_line_at_a_time_down_to_none() {
        let mut pane = DiffPane::default();
        pane.show_commit(commit('a'));
        assert_eq!(pane.options().context_lines, 3);
        assert_eq!(pane.more_lines().unwrap().options.context_lines, 4);
        for expected in [3, 2, 1, 0] {
            assert_eq!(pane.fewer_lines().unwrap().options.context_lines, expected);
        }
        assert_eq!(pane.fewer_lines(), None, "no fewer than none");
    }

    #[test]
    fn keeps_the_selected_file_when_the_options_change() {
        let mut pane = DiffPane::default();
        let request = pane.show_commit(commit('a')).unwrap();
        let files = || {
            vec![
                file("a.rs", FileChange::Modified, 1, 1),
                file("b.rs", FileChange::Modified, 1, 1),
            ]
        };
        pane.finish(request, Ok(files()));
        pane.select_file(1);
        let request = pane.toggle_ignore_whitespace().unwrap();
        assert!(request.options.ignore_whitespace);
        assert_eq!(
            pane.selected_file().unwrap().path,
            "b.rs",
            "the files on screen stay while the new diff loads"
        );
        pane.finish(request, Ok(files()));
        assert_eq!(pane.selected(), Some(1));
    }

    #[test]
    fn selects_the_first_file_when_the_selected_one_drops_out() {
        let mut pane = DiffPane::default();
        let request = pane.show_commit(commit('a')).unwrap();
        pane.finish(
            request,
            Ok(vec![
                file("a.rs", FileChange::Modified, 1, 1),
                file("spaces.rs", FileChange::Modified, 1, 1),
            ]),
        );
        pane.select_file(1);
        let request = pane.toggle_ignore_whitespace().unwrap();
        pane.finish(request, Ok(vec![file("a.rs", FileChange::Modified, 1, 1)]));
        assert_eq!(pane.selected(), Some(0));
    }

    #[test]
    fn switches_the_layout_without_a_new_diff() {
        let mut pane = DiffPane::default();
        pane.show_commit(commit('a'));
        pane.set_layout(DiffLayout::SideBySide);
        assert_eq!(pane.layout(), DiffLayout::SideBySide);
    }

    #[test]
    fn showing_the_same_commit_again_loads_nothing() {
        let mut pane = DiffPane::default();
        assert!(pane.show_commit(commit('a')).is_some());
        assert_eq!(pane.show_commit(commit('a')), None);
    }

    #[test]
    fn showing_a_commit_whose_load_failed_tries_again() {
        let mut pane = DiffPane::default();
        let request = pane.show_commit(commit('a')).unwrap();
        pane.finish(request, Err("out of memory".to_owned()));
        assert_eq!(pane.show_commit(commit('a')), Some(request));
        assert!(matches!(pane.content(), DiffContent::Loading));
    }

    #[test]
    fn the_context_size_waits_while_the_entire_file_shows() {
        let mut pane = DiffPane::default();
        pane.show_commit(commit('a'));
        assert!(pane.toggle_entire_file().unwrap().options.entire_file);
        assert_eq!(pane.more_lines(), None);
        assert_eq!(pane.fewer_lines(), None);
        assert_eq!(pane.options().context_lines, 3);
    }

    #[test]
    fn clearing_shows_no_commit_and_keeps_the_options() {
        let mut pane = DiffPane::default();
        let request = pane.show_commit(commit('a')).unwrap();
        pane.finish(request, Ok(vec![file("a.rs", FileChange::Added, 1, 0)]));
        pane.toggle_ignore_whitespace();
        pane.clear();
        assert!(matches!(pane.content(), DiffContent::Empty));
        assert_eq!(pane.commit(), None);
        assert_eq!(pane.selected_file(), None);
        assert!(pane.options().ignore_whitespace);
        assert!(
            pane.show_commit(commit('a')).is_some(),
            "the cleared commit loads again"
        );
    }

    #[test]
    fn keeps_the_error_of_a_failed_load() {
        let mut pane = DiffPane::default();
        let request = pane.show_commit(commit('a')).unwrap();
        pane.finish(request, Err("reading commit aaaa: not found".to_owned()));
        assert!(
            matches!(pane.content(), DiffContent::Failed(error) if error.contains("not found"))
        );
        assert_eq!(pane.selected(), None);
    }

    #[test]
    fn lists_files_without_the_directory_they_share() {
        let files = ChangedFiles::new(vec![
            file(
                "library/core_arch/src/x86/avx512f.rs",
                FileChange::Modified,
                1,
                1,
            ),
            file(
                "library/core_arch/src/x86_64/avx512f.rs",
                FileChange::Modified,
                1,
                1,
            ),
        ]);
        assert_eq!(files.list_name(0), Some("x86/avx512f.rs"));
        assert_eq!(files.list_name(1), Some("x86_64/avx512f.rs"));
        assert_eq!(files.list_name(2), None);
    }

    #[test]
    fn shares_only_whole_directory_names() {
        assert_eq!(
            common_directory_len(["src/ab.rs", "src/ac.rs"].into_iter()),
            4
        );
        assert_eq!(
            common_directory_len(["srcA/a.rs", "srcB/a.rs"].into_iter()),
            0
        );
        assert_eq!(
            common_directory_len(["a/b/c.rs", "a/b/d/e.rs"].into_iter()),
            4
        );
        assert_eq!(common_directory_len(["top.rs", "a/b.rs"].into_iter()), 0);
        assert_eq!(
            common_directory_len(["only/one/file.rs"].into_iter()),
            9,
            "a single file is listed by its name"
        );
        assert_eq!(common_directory_len(std::iter::empty()), 0);
    }
}
