//! A commit's changes as unified patches, in the text `git diff --full-index` writes.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::ops::Range;
use std::sync::Arc;

use anyhow::{Context as _, Result, anyhow};
use gix::attrs::StateRef;
use gix::bstr::{BStr, BString, ByteSlice as _};
use gix::diff::blob::platform::prepare_diff::Operation;
use gix::diff::blob::{Algorithm, Diff, InternedInput};
use gix::diff::tree_with_rewrites::Change;
use gix::object::tree::EntryKind;
use gix::worktree::stack::state::attributes::Source as AttributeSource;

use crate::CommitId;
use crate::function_name::{FunctionPatterns, FunctionRule};
use crate::quote::QuotePath;

/// What a diff shows around each change, and what it counts as a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffOptions {
    /// Unchanged lines shown before and after each change, as `git diff -U<n>` takes them.
    pub context_lines: u32,
    /// Shows every line of each file, whatever `context_lines` says.
    pub entire_file: bool,
    /// Compares lines without their whitespace, as `git diff -w` does.
    pub ignore_whitespace: bool,
}

impl Default for DiffOptions {
    /// Git's defaults.
    fn default() -> Self {
        Self {
            context_lines: 3,
            entire_file: false,
            ignore_whitespace: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileChange {
    Added,
    Deleted,
    Modified,
    Renamed,
    Copied,
}

/// One file's part of a commit's diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDiff {
    pub change: FileChange,
    /// The path after the commit, or before it for a deleted file.
    pub path: String,
    /// The path before the commit, for a renamed or copied file.
    pub previous_path: Option<String>,
    pub lines_added: u32,
    pub lines_removed: u32,
    /// Whether either side is binary, which leaves the patch without lines.
    pub binary: bool,
    /// The file's `diff --git` header and its hunks, ending in a newline.
    pub patch: String,
}

/// The changes of `id` against its first parent, or against an empty tree for a root commit, ordered by path.
pub(crate) fn commit_diff(
    repo: &gix::ThreadSafeRepository,
    id: CommitId,
    options: &DiffOptions,
) -> Result<Vec<FileDiff>> {
    let repo = repo.to_thread_local();
    let commit = repo
        .find_commit(id.0)
        .with_context(|| format!("reading commit {id}"))?;
    let tree = commit
        .tree()
        .with_context(|| format!("reading the tree of {id}"))?;
    let parent_tree = match commit.parent_ids().next() {
        Some(parent) => Some(
            repo.find_commit(parent)
                .and_then(|parent| parent.tree())
                .with_context(|| format!("reading the tree of {parent}"))?,
        ),
        None => None,
    };
    let changes = repo
        .diff_tree_to_tree(parent_tree.as_ref(), &tree, None)
        .with_context(|| format!("comparing {id} with its parent"))?;
    // Git reads the work tree's .gitattributes, then the index's;
    // a bare repository has only the index, which gix makes from HEAD.
    let index = repo
        .index_or_load_from_head_or_empty()
        .context("reading the index for .gitattributes")?;
    let source = if repo.is_bare() {
        AttributeSource::IdMapping
    } else {
        AttributeSource::WorktreeThenIdMapping
    };
    let attributes = repo
        .attributes_only(&index, source)
        .context("reading .gitattributes")?
        .detach();
    // Text conversion filters apply, as they do for `git diff`.
    let mut blobs = gix::diff::resource_cache(
        &repo,
        gix::diff::blob::pipeline::Mode::ToGitUnlessBinaryToTextIsPresent,
        attributes.clone(),
        Default::default(),
    )
    .context("preparing to compare files")?;
    let config = repo.config_snapshot();
    let mut drivers = DiffDrivers::new(
        gix::AttributeStack::new(attributes, &repo),
        config.plumbing(),
    );
    let quote = QuotePath::of(&repo)?;

    let mut files = Vec::new();
    for change in changes.into_iter().flat_map(split_type_change) {
        if change.entry_mode().is_tree() {
            continue;
        }
        files.extend(file_diff(
            &repo,
            &mut blobs,
            &mut drivers,
            &change,
            options,
            quote,
        )?);
        blobs.clear_resource_cache_keep_allocation();
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

/// The diff drivers that the `diff` attribute names, and the function-name patterns that git gives them.
struct DiffDrivers<'repo> {
    attributes: gix::AttributeStack<'repo>,
    matches: gix::attrs::search::Outcome,
    /// Each driver that config names in a `diff.<driver>.<key>` value,
    /// with the last `funcname` or `xfuncname` it sets and whether that is an extended pattern.
    configured: HashMap<BString, Option<(BString, bool)>>,
    /// The patterns found so far for each driver, `None` for one without patterns.
    patterns: HashMap<BString, Option<Arc<FunctionPatterns>>>,
}

impl<'repo> DiffDrivers<'repo> {
    fn new(attributes: gix::AttributeStack<'repo>, config: &gix::config::File) -> Self {
        let matches = attributes.selected_attribute_matches(["diff"]);
        let mut configured = HashMap::new();
        for section in config.sections_by_name("diff").into_iter().flatten() {
            let Some(driver) = section.header().subsection_name() else {
                continue;
            };
            let body = section.body();
            let mut values =
                [body.values("funcname"), body.values("xfuncname")].map(Vec::into_iter);
            let mut pattern = None;
            for key in body.value_names() {
                let extended = key.eq_ignore_ascii_case("xfuncname");
                // An empty value counts as unset: git refuses a key without one,
                // which gix reads as empty, and an empty pattern would give every hunk an empty name.
                if (extended || key.eq_ignore_ascii_case("funcname"))
                    && let Some(value) = values[usize::from(extended)].next()
                    && !value.is_empty()
                {
                    pattern = Some((value, extended));
                }
            }
            if body.num_values() > 0 {
                let entry: &mut Option<_> = configured.entry(driver.to_owned()).or_default();
                if pattern.is_some() {
                    *entry = pattern;
                }
            }
        }
        Self {
            attributes,
            matches,
            configured,
            patterns: HashMap::new(),
        }
    }

    /// The rule for the line after each hunk's `@@`, as git picks it:
    /// the patterns of the old side's driver, or else those of the new side's, or else the default rule.
    fn function_rule(&mut self, sides: &ChangeSides) -> Result<FunctionRule> {
        let sides = [
            (sides.old_path, sides.old_mode),
            (sides.new_path, sides.new_mode),
        ];
        for (path, mode) in sides {
            let driver = match (path, mode) {
                (Some(path), Some(mode)) if entry_type(mode) == EntryKind::Blob => {
                    self.driver_of(path)?
                }
                // Git looks up no attributes for a symlink, or for the missing side of an added or deleted file.
                _ => Some(BString::from("default")),
            };
            if let Some(driver) = driver
                && let Some(patterns) = self.patterns_of(driver)
            {
                return Ok(FunctionRule::Patterns(patterns));
            }
        }
        Ok(FunctionRule::Default)
    }

    /// The driver that `path`'s `diff` attribute names, `default` when it names none that git knows,
    /// or `None` when it is set or unset rather than given a name.
    fn driver_of(&mut self, path: &BStr) -> Result<Option<BString>> {
        let entry = self
            .attributes
            .at_entry(path, None)
            .with_context(|| format!("reading the attributes of {path}"))?;
        entry.matching_attributes(&mut self.matches);
        let state = self
            .matches
            .iter_selected()
            .next()
            .map(|found| found.assignment.state);
        Ok(match state {
            Some(StateRef::Set | StateRef::Unset) => None,
            Some(StateRef::Value(name)) => {
                let name = name.as_bstr();
                let known =
                    self.configured.contains_key(name) || FunctionPatterns::is_builtin(name);
                Some(if known {
                    name.to_owned()
                } else {
                    "default".into()
                })
            }
            Some(StateRef::Unspecified) | None => Some("default".into()),
        })
    }

    /// The patterns that config sets for `driver`, or else those git builds in for it.
    /// Config patterns that Pargit cannot read count as unset:
    /// git refuses to diff with some of them and reads others that Pargit cannot rewrite, such as back-references,
    /// but a hunk's name is not worth failing the diff for.
    fn patterns_of(&mut self, driver: BString) -> Option<Arc<FunctionPatterns>> {
        if let Some(found) = self.patterns.get(&driver) {
            return found.clone();
        }
        let configured = match self.configured.get(&driver) {
            Some(Some((value, extended))) => FunctionPatterns::from_config(value, *extended).ok(),
            _ => None,
        };
        let patterns = configured
            .map(Arc::new)
            .or_else(|| FunctionPatterns::builtin(driver.as_bstr()));
        self.patterns.insert(driver, patterns.clone());
        patterns
    }
}

/// A path that turns from a file into a symlink or a submodule, or back, as git shows it:
/// the old entry deleted, then the new one added.
fn split_type_change(change: Change) -> Vec<Change> {
    match change {
        Change::Modification {
            location,
            previous_entry_mode,
            previous_id,
            entry_mode,
            id,
        } if entry_type(previous_entry_mode) != entry_type(entry_mode) => vec![
            Change::Deletion {
                location: location.clone(),
                relation: None,
                entry_mode: previous_entry_mode,
                id: previous_id,
            },
            Change::Addition {
                location,
                relation: None,
                entry_mode,
                id,
            },
        ],
        change => vec![change],
    }
}

/// What an entry is, apart from its executable bit, which git shows as a mode change instead.
fn entry_type(mode: gix::object::tree::EntryMode) -> EntryKind {
    match mode.kind() {
        EntryKind::BlobExecutable => EntryKind::Blob,
        kind => kind,
    }
}

fn file_diff(
    repo: &gix::Repository,
    blobs: &mut gix::diff::blob::Platform,
    drivers: &mut DiffDrivers,
    change: &Change,
    options: &DiffOptions,
    quote: QuotePath,
) -> Result<Option<FileDiff>> {
    let sides = ChangeSides::of(change);
    let mut file = FileDiff {
        change: sides.change,
        path: sides.path(),
        previous_path: sides.previous_path(),
        lines_added: 0,
        lines_removed: 0,
        binary: false,
        patch: sides.header(quote),
    };
    // A rename or a mode change alone, which git shows without comparing the contents.
    if sides.old_id == sides.new_id {
        return Ok(Some(file));
    }

    let (old, new, algorithm) = if sides.is_submodule() {
        // Git shows a submodule as the commit it points at.
        let text = |id: Option<gix::ObjectId>| {
            id.map(|id| format!("Subproject commit {id}\n").into_bytes())
                .unwrap_or_default()
        };
        (text(sides.old_id), text(sides.new_id), Algorithm::Myers)
    } else {
        blobs
            .set_resource_by_change(change.to_ref(), &repo.objects)
            .map_err(|error| anyhow!("reading {}: {error}", file.path))?;
        let prepared = blobs
            .prepare_diff()
            .map_err(|error| anyhow!("preparing to compare {}: {error}", file.path))?;
        match prepared.operation {
            Operation::InternalDiff { algorithm, change } => {
                let (old, new) = change.patch_data();
                (old.to_vec(), new.to_vec(), algorithm)
            }
            // Pargit shows its own diff, as `git diff --no-ext-diff` does.
            Operation::ExternalCommand { change, .. } => {
                let (old, new) = change.patch_data();
                (old.to_vec(), new.to_vec(), Algorithm::Myers)
            }
            Operation::SourceOrDestinationIsBinary => {
                file.binary = true;
                let _ = writeln!(
                    file.patch,
                    "Binary files {} and {} differ",
                    sides.old_name(quote),
                    sides.new_name(quote)
                );
                return Ok(Some(file));
            }
            Operation::NeitherExists => return Ok(Some(file)),
        }
    };

    let old_lines = lines(&old);
    let new_lines = lines(&new);
    let hunks = changed_ranges(&old_lines, &new_lines, algorithm, options.ignore_whitespace);
    if hunks.is_empty() {
        // As with `git diff -w`, a file whose only changes were in whitespace is left out,
        // unless its path or mode changed too.
        let only_whitespace = options.ignore_whitespace
            && sides.change == FileChange::Modified
            && sides.old_mode == sides.new_mode;
        return Ok((!only_whitespace).then_some(file));
    }
    for hunk in &hunks {
        file.lines_removed += hunk.before.len() as u32;
        file.lines_added += hunk.after.len() as u32;
    }
    write_file_line(&mut file.patch, "---", &sides.old_name(quote));
    write_file_line(&mut file.patch, "+++", &sides.new_name(quote));
    let context = if options.entire_file {
        old_lines.len().max(new_lines.len()) as u32
    } else {
        options.context_lines
    };
    // A submodule's one line has nothing above it to name,
    // and its path may be one the attributes cannot be looked up for.
    let function_rule = if sides.is_submodule() {
        FunctionRule::Default
    } else {
        drivers.function_rule(&sides)?
    };
    write_hunks(
        &mut file.patch,
        &old_lines,
        &new_lines,
        &hunks,
        context,
        &function_rule,
    );
    Ok(Some(file))
}

/// The paths, ids and modes of a change's two sides.
struct ChangeSides<'a> {
    change: FileChange,
    old_path: Option<&'a BStr>,
    new_path: Option<&'a BStr>,
    old_id: Option<gix::ObjectId>,
    new_id: Option<gix::ObjectId>,
    old_mode: Option<gix::object::tree::EntryMode>,
    new_mode: Option<gix::object::tree::EntryMode>,
    /// Git's similarity score of a rename or copy, out of [`SIMILARITY_MAX_SCORE`].
    similarity_score: Option<u16>,
}

impl<'a> ChangeSides<'a> {
    fn of(change: &'a Change) -> Self {
        match change {
            Change::Addition {
                location,
                entry_mode,
                id,
                ..
            } => Self {
                change: FileChange::Added,
                old_path: None,
                new_path: Some(location.as_ref()),
                old_id: None,
                new_id: Some(*id),
                old_mode: None,
                new_mode: Some(*entry_mode),
                similarity_score: None,
            },
            Change::Deletion {
                location,
                entry_mode,
                id,
                ..
            } => Self {
                change: FileChange::Deleted,
                old_path: Some(location.as_ref()),
                new_path: None,
                old_id: Some(*id),
                new_id: None,
                old_mode: Some(*entry_mode),
                new_mode: None,
                similarity_score: None,
            },
            Change::Modification {
                location,
                previous_entry_mode,
                previous_id,
                entry_mode,
                id,
            } => Self {
                change: FileChange::Modified,
                old_path: Some(location.as_ref()),
                new_path: Some(location.as_ref()),
                old_id: Some(*previous_id),
                new_id: Some(*id),
                old_mode: Some(*previous_entry_mode),
                new_mode: Some(*entry_mode),
                similarity_score: None,
            },
            Change::Rewrite {
                source_location,
                source_entry_mode,
                source_id,
                similarity,
                entry_mode,
                id,
                location,
                copy,
                ..
            } => Self {
                change: if *copy {
                    FileChange::Copied
                } else {
                    FileChange::Renamed
                },
                old_path: Some(source_location.as_ref()),
                new_path: Some(location.as_ref()),
                old_id: Some(*source_id),
                new_id: Some(*id),
                old_mode: Some(*source_entry_mode),
                new_mode: Some(*entry_mode),
                // gix scores only the rewrites it compared by content; an unchanged file moved whole is 100% alike.
                similarity_score: Some(
                    similarity.map_or(SIMILARITY_MAX_SCORE, |similarity| similarity.score()),
                ),
            },
        }
    }

    fn path(&self) -> String {
        self.new_path
            .or(self.old_path)
            .unwrap_or_default()
            .to_string()
    }

    fn previous_path(&self) -> Option<String> {
        matches!(self.change, FileChange::Renamed | FileChange::Copied)
            .then(|| self.old_path.unwrap_or_default().to_string())
    }

    fn is_submodule(&self) -> bool {
        [self.old_mode, self.new_mode]
            .into_iter()
            .flatten()
            .any(|mode| mode.kind() == EntryKind::Commit)
    }

    /// The name `---` shows: `a/` and the old path, or `/dev/null` for an added file.
    fn old_name(&self, quote: QuotePath) -> String {
        self.old_path
            .map_or_else(|| "/dev/null".to_owned(), |path| quote.path("a/", path))
    }

    fn new_name(&self, quote: QuotePath) -> String {
        self.new_path
            .map_or_else(|| "/dev/null".to_owned(), |path| quote.path("b/", path))
    }

    /// The lines from `diff --git` up to, but not including, `---`.
    fn header(&self, quote: QuotePath) -> String {
        let old_path = self.old_path.or(self.new_path).unwrap_or_default();
        let new_path = self.new_path.or(self.old_path).unwrap_or_default();
        let mut header = format!(
            "diff --git {} {}\n",
            quote.path("a/", old_path),
            quote.path("b/", new_path)
        );
        match (self.old_mode, self.new_mode) {
            (None, Some(mode)) => {
                let _ = writeln!(header, "new file mode {}", mode_text(mode));
            }
            (Some(mode), None) => {
                let _ = writeln!(header, "deleted file mode {}", mode_text(mode));
            }
            (Some(old), Some(new)) if old != new => {
                let _ = writeln!(header, "old mode {}", mode_text(old));
                let _ = writeln!(header, "new mode {}", mode_text(new));
            }
            _ => {}
        }
        if let Some(score) = self.similarity_score {
            let verb = if self.change == FileChange::Copied {
                "copy"
            } else {
                "rename"
            };
            let percent = u32::from(score) * 100 / u32::from(SIMILARITY_MAX_SCORE);
            let _ = writeln!(header, "similarity index {percent}%");
            let _ = writeln!(header, "{verb} from {}", quote.path("", old_path));
            let _ = writeln!(header, "{verb} to {}", quote.path("", new_path));
        }
        if self.old_id != self.new_id {
            let null = gix::ObjectId::null(gix::hash::Kind::Sha1);
            let _ = write!(
                header,
                "index {}..{}",
                self.old_id.unwrap_or(null),
                self.new_id.unwrap_or(null)
            );
            match (self.old_mode, self.new_mode) {
                (Some(old), Some(new)) if old == new => {
                    let _ = writeln!(header, " {}", mode_text(new));
                }
                _ => header.push('\n'),
            }
        }
        header
    }
}

const SIMILARITY_MAX_SCORE: u16 = gix::diff::rewrites::Similarity::MAX_SCORE;

fn mode_text(mode: gix::object::tree::EntryMode) -> String {
    format!("{:06o}", mode.value())
}

/// The lines of `text`, each with its line ending.
fn lines(text: &[u8]) -> Vec<&[u8]> {
    text.split_inclusive(|byte| *byte == b'\n').collect()
}

/// The changed line ranges, as git's diff finds them: compared whole, or without their whitespace.
fn changed_ranges(
    old: &[&[u8]],
    new: &[&[u8]],
    algorithm: Algorithm,
    ignore_whitespace: bool,
) -> Vec<gix::diff::blob::Hunk> {
    let diff = if ignore_whitespace {
        // Git's whitespace: form feed and vertical tab are not part of it.
        let without_whitespace = |line: &&[u8]| -> Vec<u8> {
            line.iter()
                .copied()
                .filter(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
                .collect()
        };
        let mut input = InternedInput::default();
        input.update_before(old.iter().map(without_whitespace));
        input.update_after(new.iter().map(without_whitespace));
        let mut diff = Diff::compute(algorithm, &input);
        diff.postprocess_lines(&input);
        diff
    } else {
        let mut input = InternedInput::default();
        input.update_before(old.iter().copied());
        input.update_after(new.iter().copied());
        let mut diff = Diff::compute(algorithm, &input);
        diff.postprocess_lines(&input);
        diff
    };
    diff.hunks().collect()
}

/// Writes the hunks with `context` unchanged lines around each change,
/// joining changes that are at most twice that far apart, as git does.
fn write_hunks(
    patch: &mut String,
    old: &[&[u8]],
    new: &[&[u8]],
    changes: &[gix::diff::blob::Hunk],
    context: u32,
    function_rule: &FunctionRule,
) {
    // As git does, each hunk looks for its name only in the lines from the previous hunk's start,
    // and keeps the previous hunk's name when none of them starts an item.
    let mut function = None;
    let mut searched_from = 0;
    let mut start = 0;
    while start < changes.len() {
        let mut end = start + 1;
        while end < changes.len()
            && changes[end].before.start - changes[end - 1].before.end <= context.saturating_mul(2)
        {
            end += 1;
        }
        let group = &changes[start..end];
        let first = &group[0];
        let last = &group[group.len() - 1];
        let leading = first.before.start.min(context);
        let trailing = (old.len() as u32 - last.before.end).min(context);
        let old_range = first.before.start - leading..last.before.end + trailing;
        let new_range = first.after.start - leading..last.after.end + trailing;

        let _ = write!(
            patch,
            "@@ -{} +{} @@",
            range_text(&old_range),
            range_text(&new_range)
        );
        let above = &old[searched_from..old_range.start as usize];
        if let Some(found) = above.iter().rev().find_map(|line| function_rule.name(line)) {
            function = Some(found);
        }
        searched_from = old_range.start as usize;
        if let Some(function) = function.as_deref().filter(|name| !name.is_empty()) {
            let _ = write!(patch, " {function}");
        }
        patch.push('\n');

        // Unchanged lines come from the new file, as git writes them:
        // with whitespace ignored, they can differ from the old file's in their whitespace.
        let mut position = new_range.start;
        for change in group {
            for line in &new[position as usize..change.after.start as usize] {
                write_line(patch, ' ', line);
            }
            for line in &old[as_usize(&change.before)] {
                write_line(patch, '-', line);
            }
            for line in &new[as_usize(&change.after)] {
                write_line(patch, '+', line);
            }
            position = change.after.end;
        }
        for line in &new[position as usize..new_range.end as usize] {
            write_line(patch, ' ', line);
        }
        start = end;
    }
}

/// The `---` or `+++` line, which git ends with a tab when the name has a space,
/// so that GNU patch reads the whole name.
fn write_file_line(patch: &mut String, marker: &str, name: &str) {
    let tab = if name.contains(' ') { "\t" } else { "" };
    let _ = writeln!(patch, "{marker} {name}{tab}");
}

fn as_usize(range: &Range<u32>) -> Range<usize> {
    range.start as usize..range.end as usize
}

/// A hunk's start and length as `@@` shows them: one-based, without the length when it is 1,
/// and starting at the line before when the hunk has no lines on that side.
fn range_text(range: &Range<u32>) -> String {
    match range.len() {
        0 => format!("{},0", range.start),
        1 => format!("{}", range.start + 1),
        len => format!("{},{len}", range.start + 1),
    }
}

fn write_line(patch: &mut String, sign: char, line: &[u8]) {
    patch.push(sign);
    match line.strip_suffix(b"\n") {
        Some(text) => {
            patch.push_str(&text.to_str_lossy());
            patch.push('\n');
        }
        None => {
            patch.push_str(&line.to_str_lossy());
            patch.push_str("\n\\ No newline at end of file\n");
        }
    }
}
