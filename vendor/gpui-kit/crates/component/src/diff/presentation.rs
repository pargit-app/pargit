//! Presentation prepared on a background thread: syntax captures, as
//! theme-independent highlight names or an application highlighter's styles,
//! and inline changes between paired lines.
use std::{collections::HashMap, ops::Range, sync::Arc};

use gpui::{HighlightStyle, SharedString};
use gpui_base::input::HighlightStyleResolver;
use similar::{ChangeTag, TextDiff};

use super::{
    DiffFile, DiffSide,
    document::{LinePair, SourceLine},
};
use crate::{Rope, highlighter::SyntaxHighlighter};

/// The unit inline changes are compared and emphasized in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DiffInlineUnit {
    /// Words and punctuation; changed words separated only by whitespace are
    /// emphasized as one run.
    #[default]
    Word,
    /// Grapheme clusters.
    Character,
}

/// Paired lines sharing less than this proportion of content are emphasized as
/// whole lines only; marking nearly every character adds noise, not signal.
const MIN_INLINE_SIMILARITY: f32 = 0.25;

/// Settings that determine prepared presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PresentationOptions {
    pub inline_unit: Option<DiffInlineUnit>,
    pub inline_max_line_length: usize,
    pub syntax_max_line_length: usize,
}

/// Highlighters by language, shared by the files of one preparation pass
/// because building one compiles its language's queries.
pub(crate) type SyntaxHighlighters = HashMap<SharedString, SyntaxHighlighter>;

/// The application's highlighter, set with
/// [`DiffState::with_syntax_highlighter`](super::DiffState::with_syntax_highlighter).
pub(crate) type DiffSyntaxHighlighter =
    Arc<dyn Fn(&str, &str) -> Vec<(Range<usize>, HighlightStyle)> + Send + Sync>;

/// What a syntax span is painted with.
#[derive(Clone, Copy)]
enum SyntaxPaint {
    /// A highlight name, resolved against the theme when the line paints.
    Name(u16),
    /// A style the application's highlighter returned.
    Style(HighlightStyle),
}

/// Prepared presentation for one file, filled in one syntax part or hunk's inline changes at a time,
/// so that what is on screen is painted before the rest of a large file is parsed.
#[derive(Clone)]
pub(crate) struct FilePresentation {
    hunks: Arc<[HunkLayout]>,
    /// Per side, the lines of each syntax part, in order across the file's hunks.
    part_lines: [Arc<[Range<usize>]>; 2],
    syntax: [Vec<Option<Arc<SyntaxPart>>>; 2],
    /// By hunk.
    inline: Vec<Option<Arc<[LineSpans<()>; 2]>>>,
}

/// One hunk's lines and pairs, and its syntax parts on each side.
/// A file without hunks is one hunk of all its lines.
struct HunkLayout {
    lines: [Range<usize>; 2],
    /// Indices into [`DiffFile::pairs`].
    pairs: Range<usize>,
    /// Per side, indices into [`FilePresentation::part_lines`].
    parts: [Range<usize>; 2],
}

/// The size at which one side of a hunk is split into syntax parts that are parsed on their own,
/// in source bytes.
/// On a hunk of rust-lang/rust's commit `3b93df83b2b` that holds 1.6 MB of source,
/// parts of 64 KB took at most 20 ms each to parse and query, against 559 ms for the whole hunk,
/// and gave 274,000 captures against 222,000:
/// the hunk starts inside an expression, and the error recovery that follows dropped captures until the hunk's end.
const MAX_PART_BYTES: usize = 64 * 1024;

/// Names a syntax part or a hunk's inline changes: the emphasis that is prepared and installed at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EmphasisId {
    /// The syntax part at this index on a side.
    Syntax(DiffSide, usize),
    /// The inline changes of the hunk at this index.
    Inline(usize),
}

/// The lines, and pairs for inline changes, that preparing one [`EmphasisId`] reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum EmphasisLines {
    Syntax {
        side: DiffSide,
        lines: Range<usize>,
    },
    Inline {
        lines: [Range<usize>; 2],
        pairs: Range<usize>,
    },
}

/// The prepared emphasis of one [`EmphasisId`].
pub(crate) enum PreparedEmphasis {
    Syntax(SyntaxPart),
    Inline([LineSpans<()>; 2]),
}

/// The syntax of one part of one side of a hunk.
/// Its spans are indexed by line from the part's first line.
#[derive(Default)]
pub(crate) struct SyntaxPart {
    names: Vec<SharedString>,
    spans: LineSpans<SyntaxPaint>,
}

/// Where preparation starts in a file: a hunk, and the line at the top of the viewport on each side it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PresentationStart {
    pub hunk: usize,
    pub lines: [Option<usize>; 2],
}

/// Byte ranges relative to each line's source start, with a payload.
pub(crate) struct LineSpans<T> {
    /// `starts[ix]..starts[ix + 1]` index the spans of line `ix`.
    starts: Vec<u32>,
    spans: Vec<(Range<u32>, T)>,
}

impl<T> Default for LineSpans<T> {
    fn default() -> Self {
        Self {
            starts: Vec::new(),
            spans: Vec::new(),
        }
    }
}

impl<T> LineSpans<T> {
    fn from_lines(per_line: Vec<Vec<(Range<u32>, T)>>) -> Self {
        let mut spans = Self::default();
        spans.starts.reserve(per_line.len() + 1);
        spans.starts.push(0);
        for line in per_line {
            spans.spans.extend(line);
            spans.starts.push(spans.spans.len() as u32);
        }
        spans
    }

    fn line(&self, ix: usize) -> &[(Range<u32>, T)] {
        match (self.starts.get(ix), self.starts.get(ix + 1)) {
            (Some(start), Some(end)) => &self.spans[*start as usize..*end as usize],
            _ => &[],
        }
    }
}

/// Splits `lines` of `side` into parts of about [`MAX_PART_BYTES`], each starting at a line that [`starts_part`].
fn split_lines(
    file: &DiffFile,
    side: DiffSide,
    lines: Range<usize>,
    parts: &mut Vec<Range<usize>>,
) {
    if lines.is_empty() {
        return;
    }
    let source = file.lines(side);
    let mut start = lines.start;
    let mut bytes = 0;
    for ix in lines.clone() {
        if bytes >= MAX_PART_BYTES && starts_part(source[ix - 1].text(), source[ix].text()) {
            parts.push(start..ix);
            start = ix;
            bytes = 0;
        }
        bytes += source[ix].source().len();
    }
    parts.push(start..lines.end);
}

/// Whether a part may start at `line`, which follows `previous`:
/// `line` is unindented text after a blank line or after an unindented closing bracket.
/// That is usually a top-level item, outside any comment or string the part before it opened.
/// When it is not, as in a block comment or a multi-line string that holds such a line,
/// the colors are wrong from that line to the end of the part (the user accepted this, 2026-12-31).
/// The closing bracket covers files without blank lines between items,
/// such as rust-lang/rust's generated `neon/generated.rs` before commit `3b93df83b2b`.
fn starts_part(previous: &str, line: &str) -> bool {
    let closes = |text: &str| text.starts_with(['}', ')', ']']);
    line.starts_with(|first: char| !first.is_whitespace())
        && !closes(line)
        && (previous.trim().is_empty() || closes(previous))
}

impl FilePresentation {
    /// A presentation with nothing prepared yet.
    pub(crate) fn new(file: &DiffFile) -> Self {
        let sides = [DiffSide::Original, DiffSide::Modified];
        let hunk_lines: Vec<([Range<usize>; 2], Range<usize>)> = if file.hunks().is_empty() {
            vec![(
                sides.map(|side| 0..file.lines_count(side)),
                0..file.pairs().len(),
            )]
        } else {
            file.hunks()
                .iter()
                .map(|hunk| (sides.map(|side| hunk.lines(side)), hunk.pairs()))
                .collect()
        };
        let mut part_lines = [Vec::new(), Vec::new()];
        let hunks: Arc<[HunkLayout]> = hunk_lines
            .into_iter()
            .map(|(lines, pairs)| {
                let parts = sides.map(|side| {
                    let side_parts = &mut part_lines[side as usize];
                    let start = side_parts.len();
                    split_lines(file, side, lines[side as usize].clone(), side_parts);
                    start..side_parts.len()
                });
                HunkLayout {
                    lines,
                    pairs,
                    parts,
                }
            })
            .collect();
        Self {
            syntax: [
                vec![None; part_lines[0].len()],
                vec![None; part_lines[1].len()],
            ],
            inline: vec![None; hunks.len()],
            part_lines: part_lines.map(Arc::from),
            hunks,
        }
    }

    /// Prepares all emphasis at once. Blocking; run it on a background thread.
    #[cfg(test)]
    pub(crate) fn prepare(
        file: &DiffFile,
        options: PresentationOptions,
        highlighters: &mut SyntaxHighlighters,
        custom: Option<&DiffSyntaxHighlighter>,
    ) -> Self {
        let mut presentation = Self::new(file);
        let ids = presentation
            .pending_emphasis(PresentationStart::default())
            .collect::<Vec<_>>();
        for id in ids {
            let lines = presentation.emphasis_lines(id);
            let prepared = PreparedEmphasis::prepare(file, &lines, options, highlighters, custom);
            presentation.set_emphasis(id, prepared);
        }
        presentation
    }

    /// The emphasis not prepared yet, from `start`:
    /// the syntax parts that hold its lines and those after them, interleaving the two sides,
    /// then the hunks after it, then the hunk's earlier parts, closest first, and the hunks before it.
    /// A hunk's inline changes come after its first two parts.
    pub(crate) fn pending_emphasis(
        &self,
        start: PresentationStart,
    ) -> impl Iterator<Item = EmphasisId> + '_ {
        let hunk = start.hunk.min(self.hunks.len().saturating_sub(1));
        let first_parts = [DiffSide::Original, DiffSide::Modified].map(|side| {
            let parts = self
                .hunks
                .get(hunk)
                .map_or(0..0, |layout| layout.parts[side as usize].clone());
            start.lines[side as usize]
                .map_or(parts.start, |line| self.part_at_line(side, line))
                .clamp(parts.start, parts.end)
        });
        let from_start = self
            .hunk_emphasis(hunk, first_parts)
            .chain((hunk + 1..self.hunks.len()).flat_map(|hunk| self.hunk_emphasis(hunk, [0; 2])));
        let earlier_parts = self.hunks.get(hunk).into_iter().flat_map(move |layout| {
            let parts = layout.parts.clone();
            let earlier = interleave(
                parts[0].start..first_parts[0],
                parts[1].start..first_parts[1],
            );
            earlier.collect::<Vec<_>>().into_iter().rev()
        });
        let before_start =
            earlier_parts.chain((0..hunk).flat_map(|hunk| self.hunk_emphasis(hunk, [0; 2])));
        from_start
            .chain(before_start)
            .filter(|id| self.is_pending(*id))
    }

    /// The emphasis of the hunk at `hunk`: its parts on each side from `first_parts` on, interleaved,
    /// with its inline changes after the first two.
    fn hunk_emphasis(
        &self,
        hunk: usize,
        first_parts: [usize; 2],
    ) -> impl Iterator<Item = EmphasisId> {
        let [original, modified] = [0, 1].map(|side| {
            let parts = self.hunks[hunk].parts[side].clone();
            first_parts[side].clamp(parts.start, parts.end)..parts.end
        });
        let count = original.len() + modified.len();
        let syntax = interleave(original, modified);
        let inline_after = count.min(2);
        (count == 0)
            .then_some(EmphasisId::Inline(hunk))
            .into_iter()
            .chain(syntax.enumerate().flat_map(move |(ix, id)| {
                [
                    Some(id),
                    (ix + 1 == inline_after).then_some(EmphasisId::Inline(hunk)),
                ]
                .into_iter()
                .flatten()
            }))
    }

    fn is_pending(&self, id: EmphasisId) -> bool {
        match id {
            EmphasisId::Syntax(side, part) => self.syntax[side as usize][part].is_none(),
            EmphasisId::Inline(hunk) => self.inline[hunk].is_none(),
        }
    }

    /// The lines that preparing `id` reads.
    pub(crate) fn emphasis_lines(&self, id: EmphasisId) -> EmphasisLines {
        match id {
            EmphasisId::Syntax(side, part) => EmphasisLines::Syntax {
                side,
                lines: self.part_lines[side as usize][part].clone(),
            },
            EmphasisId::Inline(hunk) => EmphasisLines::Inline {
                lines: self.hunks[hunk].lines.clone(),
                pairs: self.hunks[hunk].pairs.clone(),
            },
        }
    }

    /// Installs prepared emphasis, ignoring an id this presentation does not have.
    pub(crate) fn set_emphasis(&mut self, id: EmphasisId, prepared: PreparedEmphasis) {
        match (id, prepared) {
            (EmphasisId::Syntax(side, part), PreparedEmphasis::Syntax(syntax)) => {
                if let Some(slot) = self.syntax[side as usize].get_mut(part) {
                    *slot = Some(Arc::new(syntax));
                }
            }
            (EmphasisId::Inline(hunk), PreparedEmphasis::Inline(inline)) => {
                if let Some(slot) = self.inline.get_mut(hunk) {
                    *slot = Some(Arc::new(inline));
                }
            }
            _ => debug_assert!(false, "emphasis prepared as another kind"),
        }
    }

    /// The index of the hunk that holds line `ix` of `side`, or of the first hunk after it.
    pub(crate) fn hunk_at_line(&self, side: DiffSide, ix: usize) -> usize {
        self.hunks
            .partition_point(|hunk| hunk.lines[side as usize].end <= ix)
    }

    /// The index of the syntax part that holds line `ix` of `side`, or of the first part after it.
    fn part_at_line(&self, side: DiffSide, ix: usize) -> usize {
        self.part_lines[side as usize].partition_point(|lines| lines.end <= ix)
    }

    /// Theme styles for one line's syntax, as display ranges.
    pub(crate) fn syntax_highlights(
        &self,
        line: &SourceLine,
        side: DiffSide,
        ix: usize,
        theme: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let part_ix = self.part_at_line(side, ix);
        let (Some(lines), Some(Some(part))) = (
            self.part_lines[side as usize].get(part_ix),
            self.syntax[side as usize].get(part_ix),
        ) else {
            return Vec::new();
        };
        if !lines.contains(&ix) {
            return Vec::new();
        }
        part.spans
            .line(ix - lines.start)
            .iter()
            .filter_map(|(range, paint)| {
                let style = match paint {
                    SyntaxPaint::Name(name) => theme.style(&part.names[*name as usize])?,
                    SyntaxPaint::Style(style) => *style,
                };
                Some((
                    line.display_range(range.start as usize..range.end as usize),
                    style,
                ))
            })
            .collect()
    }

    /// Changed runs within one line, as display ranges.
    pub(crate) fn inline_changes<'a>(
        &'a self,
        line: &'a SourceLine,
        side: DiffSide,
        ix: usize,
    ) -> impl Iterator<Item = Range<usize>> + 'a {
        let hunk = self.hunk_at_line(side, ix);
        let spans = self.hunks.get(hunk).and_then(|layout| {
            let lines = &layout.lines[side as usize];
            let inline = self.inline[hunk].as_deref()?;
            lines
                .contains(&ix)
                .then(|| inline[side as usize].line(ix - lines.start))
        });
        spans
            .into_iter()
            .flatten()
            .map(|(range, _)| line.display_range(range.start as usize..range.end as usize))
    }
}

/// The syntax parts of the original side in `original` and of the modified side in `modified`, alternating.
fn interleave(original: Range<usize>, modified: Range<usize>) -> impl Iterator<Item = EmphasisId> {
    let count = original.len().max(modified.len());
    (0..count).flat_map(move |ix| {
        let original = (original.start + ix < original.end)
            .then(|| EmphasisId::Syntax(DiffSide::Original, original.start + ix));
        let modified = (modified.start + ix < modified.end)
            .then(|| EmphasisId::Syntax(DiffSide::Modified, modified.start + ix));
        original.into_iter().chain(modified)
    })
}

impl PreparedEmphasis {
    /// Prepares the emphasis of `lines` of `file`.
    /// Blocking; run it on a background thread.
    /// `custom` replaces the built-in highlighters when the application set one.
    pub(crate) fn prepare(
        file: &DiffFile,
        lines: &EmphasisLines,
        options: PresentationOptions,
        highlighters: &mut SyntaxHighlighters,
        custom: Option<&DiffSyntaxHighlighter>,
    ) -> Self {
        match lines {
            EmphasisLines::Syntax { side, lines } => Self::Syntax(SyntaxPart::prepare(
                file,
                *side,
                lines.clone(),
                options,
                highlighters,
                custom,
            )),
            EmphasisLines::Inline { lines, pairs } => Self::Inline(match options.inline_unit {
                Some(unit) => inline_changes(
                    file,
                    &file.pairs()[pairs.clone()],
                    lines,
                    unit,
                    options.inline_max_line_length,
                ),
                None => Default::default(),
            }),
        }
    }
}

impl SyntaxPart {
    fn prepare(
        file: &DiffFile,
        side: DiffSide,
        lines: Range<usize>,
        options: PresentationOptions,
        highlighters: &mut SyntaxHighlighters,
        custom: Option<&DiffSyntaxHighlighter>,
    ) -> Self {
        let mut part = Self::default();
        let mut name_ixs = HashMap::<SharedString, u16>::new();
        let per_line = syntax_spans(
            file,
            side,
            lines,
            options.syntax_max_line_length,
            &mut |language, text| match custom {
                // A range that splits a character, such as one counted in characters rather than bytes,
                // cannot be painted.
                Some(highlight) => highlight(language, text)
                    .into_iter()
                    .filter(|(range, _)| {
                        text.is_char_boundary(range.start) && text.is_char_boundary(range.end)
                    })
                    .map(|(range, style)| (range, SyntaxPaint::Style(style)))
                    .collect(),
                None => highlighters
                    .entry(language.clone())
                    .or_insert_with(|| SyntaxHighlighter::new(language))
                    .capture_names(&Rope::from_str(text))
                    .into_iter()
                    .map(|(range, name)| {
                        let next = name_ixs.len().min(u16::MAX as usize) as u16;
                        let ix = *name_ixs.entry(name.clone()).or_insert_with(|| {
                            part.names.push(name.clone());
                            next
                        });
                        (range, SyntaxPaint::Name(ix))
                    })
                    .collect(),
            },
        );
        part.spans = LineSpans::from_lines(per_line);
        part
    }
}

/// Parses one part of one side of a hunk on its own,
/// so that an unterminated comment or string in one hunk cannot affect the next.
/// Spans are indexed by line from the start of `range`.
fn syntax_spans(
    file: &DiffFile,
    side: DiffSide,
    range: Range<usize>,
    max_line_length: usize,
    highlight: &mut dyn FnMut(&SharedString, &str) -> Vec<(Range<usize>, SyntaxPaint)>,
) -> Vec<Vec<(Range<u32>, SyntaxPaint)>> {
    let mut per_line: Vec<Vec<(Range<u32>, SyntaxPaint)>> =
        (0..range.len()).map(|_| Vec::new()).collect();
    let language = match (file.language_override(), file.side_path(side)) {
        (Some(language), _) => language.clone(),
        (None, Some(path)) => detected_language(path),
        (None, None) => return per_line,
    };
    if language.as_str() == "text" || range.is_empty() {
        return per_line;
    }
    let hunk_lines = &file.lines(side)[range];
    let base = hunk_lines[0].source().start;
    let text = &file.source(side)[base..hunk_lines[hunk_lines.len() - 1].source().end];
    for (capture, paint) in highlight(&language, text) {
        let capture = capture.start + base..capture.end + base;
        let first = hunk_lines.partition_point(|line| line.source().end <= capture.start);
        for (offset, line) in hunk_lines[first..].iter().enumerate() {
            let line_start = line.source().start;
            if line_start >= capture.end {
                break;
            }
            if line.content_end() - line_start > max_line_length {
                continue;
            }
            let start = capture.start.max(line_start);
            let end = capture.end.min(line.content_end());
            if start < end {
                per_line[first + offset].push((
                    (start - line_start) as u32..(end - line_start) as u32,
                    paint,
                ));
            }
        }
    }
    per_line
}

/// Compares each deleted line of `pairs` with the added line paired with it.
/// Spans are indexed by line from the start of `lines` on each side.
fn inline_changes(
    file: &DiffFile,
    pairs: &[LinePair],
    lines: &[Range<usize>; 2],
    unit: DiffInlineUnit,
    max_line_length: usize,
) -> [LineSpans<()>; 2] {
    let [original_lines, modified_lines] = lines;
    let mut sides: [Vec<Vec<(Range<u32>, ())>>; 2] = [
        (0..original_lines.len()).map(|_| Vec::new()).collect(),
        (0..modified_lines.len()).map(|_| Vec::new()).collect(),
    ];
    for pair in pairs {
        let (true, Some(old_ix), Some(new_ix)) =
            (pair.is_changed(), pair.original(), pair.modified())
        else {
            continue;
        };
        let old = file.lines(DiffSide::Original)[old_ix].text();
        let new = file.lines(DiffSide::Modified)[new_ix].text();
        if old.len() > max_line_length || new.len() > max_line_length || old == new {
            continue;
        }
        let (old_runs, new_runs) = changed_runs(old, new, unit);
        sides[0][old_ix - original_lines.start] =
            old_runs.into_iter().map(|range| (range, ())).collect();
        sides[1][new_ix - modified_lines.start] =
            new_runs.into_iter().map(|range| (range, ())).collect();
    }
    let [original, modified] = sides;
    [
        LineSpans::from_lines(original),
        LineSpans::from_lines(modified),
    ]
}

/// Byte ranges that differ between two lines, on each side.
pub(crate) fn changed_runs(
    old: &str,
    new: &str,
    unit: DiffInlineUnit,
) -> (Vec<Range<u32>>, Vec<Range<u32>>) {
    let diff = match unit {
        DiffInlineUnit::Word => TextDiff::from_unicode_words(old, new),
        DiffInlineUnit::Character => TextDiff::from_graphemes(old, new),
    };
    if diff.ratio() < MIN_INLINE_SIMILARITY {
        return (Vec::new(), Vec::new());
    }
    let (mut old_runs, mut new_runs) = (Vec::new(), Vec::new());
    let (mut old_offset, mut new_offset) = (0usize, 0usize);
    for change in diff.iter_all_changes() {
        let len = change.value().len();
        match change.tag() {
            ChangeTag::Equal => {
                old_offset += len;
                new_offset += len;
            }
            ChangeTag::Delete => {
                push_run(&mut old_runs, old_offset..old_offset + len, old, unit);
                old_offset += len;
            }
            ChangeTag::Insert => {
                push_run(&mut new_runs, new_offset..new_offset + len, new, unit);
                new_offset += len;
            }
        }
    }
    (old_runs, new_runs)
}

/// Extends the previous run when only whitespace separates it from `range`.
fn push_run(runs: &mut Vec<Range<u32>>, range: Range<usize>, text: &str, unit: DiffInlineUnit) {
    if let Some(last) = runs.last_mut() {
        let gap = &text[last.end as usize..range.start];
        if gap.is_empty() || unit == DiffInlineUnit::Word && gap.trim().is_empty() {
            last.end = range.end as u32;
            return;
        }
    }
    runs.push(range.start as u32..range.end as u32);
}

/// File paths may come from another platform. Only the final component
/// determines the language; dots in a directory are not extensions.
pub(crate) fn detected_language(path: &str) -> SharedString {
    let name = path.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
    let language = match name.as_str() {
        "makefile" | "gnumakefile" => "make",
        "cmakelists.txt" => "cmake",
        _ => match name.rsplit_once('.').map(|(_, extension)| extension) {
            Some("jsx" | "mjs" | "cjs") => "javascript",
            Some("mts" | "cts") => "typescript",
            Some("cc" | "cxx" | "hpp" | "hxx") => "cpp",
            Some("h") => "c",
            Some("htm") => "html",
            Some("gql") => "graphql",
            Some("exs") => "elixir",
            Some(
                extension @ ("astro" | "sh" | "bash" | "c" | "cmake" | "cs" | "cpp" | "css"
                | "scss" | "diff" | "ejs" | "ex" | "erb" | "go" | "graphql" | "html"
                | "java" | "js" | "json" | "jsonc" | "kt" | "kts" | "lua" | "md"
                | "mdx" | "php" | "php3" | "php4" | "php5" | "phtml" | "proto" | "py"
                | "pyi" | "rb" | "rs" | "scala" | "sql" | "svelte" | "swift" | "toml"
                | "tsx" | "ts" | "yaml" | "yml" | "zig"),
            ) => extension,
            _ => "text",
        },
    };
    crate::highlighter::language_name(language)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPTIONS: PresentationOptions = PresentationOptions {
        inline_unit: Some(DiffInlineUnit::Word),
        inline_max_line_length: 1000,
        syntax_max_line_length: 1000,
    };

    #[test]
    fn language_detection_uses_filename() {
        for (name, language) in [
            ("src/main.RS", "rust"),
            ("src/components/App.jsx", "javascript"),
            ("C:\\src\\lib.hpp", "cpp"),
            ("build/CMakeLists.txt", "cmake"),
            ("build/Makefile", "make"),
            ("directory.rs/README", "text"),
            ("ts", "text"),
            ("notes.unknown", "text"),
        ] {
            assert_eq!(detected_language(name).as_str(), language);
        }
        let file = DiffFile::parse("--- a/notes\n+++ b/notes\n@@ -1 +1 @@\n-a\n+b\n")
            .unwrap()
            .remove(0);
        assert_eq!(file.language().as_str(), "text");
        assert_eq!(file.with_language("rust").language().as_str(), "rust");
    }

    #[test]
    fn inline_changes_merge_words_across_whitespace_and_skip_unrelated_lines() {
        let (old, new) = changed_runs(
            "let total = price * count;",
            "let total = cost * quantity;",
            DiffInlineUnit::Word,
        );
        assert_eq!(old, [12..17, 20..25]);
        assert_eq!(new, [12..16, 19..27]);
        let (old, new) = changed_runs("old value here", "new value here", DiffInlineUnit::Word);
        assert_eq!((old, new), (vec![0..3], vec![0..3]));
        let (old, new) = changed_runs("a b c", "a x y c", DiffInlineUnit::Word);
        assert_eq!(new, [2..5]);
        assert!(old.is_empty() || old == [2..3]);
        let (old, new) = changed_runs("colour", "color", DiffInlineUnit::Character);
        assert_eq!((old, new), (vec![4..5], vec![]));
        let (old, new) = changed_runs("alpha", "zzzzzzzzz", DiffInlineUnit::Word);
        assert!(old.is_empty() && new.is_empty());
    }

    #[test]
    fn inline_changes_cover_paired_lines_only() {
        let file = DiffFile::parse(
            "--- a/a.txt\n+++ b/a.txt\n@@ -1,2 +1,3 @@\n-let total = price * count;\n same\n+let total = cost * count;\n+added\n",
        )
        .unwrap()
        .remove(0);
        let presentation =
            FilePresentation::prepare(&file, OPTIONS, &mut SyntaxHighlighters::default(), None);
        let ranges = |side, ix| {
            let line = &file.lines(side)[ix];
            presentation
                .inline_changes(line, side, ix)
                .collect::<Vec<_>>()
        };
        // The deletion and the first addition are in different change runs,
        // so they are not paired.
        assert!(ranges(DiffSide::Original, 0).is_empty());
        let file = DiffFile::parse(
            "--- a/a.txt\n+++ b/a.txt\n@@ -1 +1,2 @@\n-let total = price * count;\n+let total = cost * count;\n+added\n",
        )
        .unwrap()
        .remove(0);
        let presentation =
            FilePresentation::prepare(&file, OPTIONS, &mut SyntaxHighlighters::default(), None);
        let ranges = |side, ix| {
            let line = &file.lines(side)[ix];
            presentation
                .inline_changes(line, side, ix)
                .collect::<Vec<_>>()
        };
        assert_eq!(ranges(DiffSide::Original, 0), [12..17]);
        assert_eq!(ranges(DiffSide::Modified, 0), [12..16]);
        assert!(ranges(DiffSide::Modified, 1).is_empty());
        let off = PresentationOptions {
            inline_unit: None,
            ..OPTIONS
        };
        let presentation =
            FilePresentation::prepare(&file, off, &mut SyntaxHighlighters::default(), None);
        assert_eq!(
            presentation
                .inline_changes(&file.lines(DiffSide::Original)[0], DiffSide::Original, 0)
                .count(),
            0
        );
    }

    #[test]
    fn an_application_highlighter_styles_each_hunk_side_on_its_own() {
        use std::sync::Mutex;

        struct NoTheme;
        impl HighlightStyleResolver for NoTheme {
            fn style(&self, _: &str) -> Option<HighlightStyle> {
                None
            }
        }

        let file = DiffFile::parse(
            "--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n-let a = 1;\n+let a = 2;\n /* open\n@@ -10,2 +10,2 @@\n close */\n-let old = 0;\n+let new = 0;\n",
        )
        .unwrap()
        .remove(0);
        let bold = HighlightStyle {
            font_weight: Some(gpui::FontWeight::BOLD),
            ..Default::default()
        };
        let calls = Arc::new(Mutex::new(Vec::new()));
        let highlighter: DiffSyntaxHighlighter = Arc::new({
            let calls = calls.clone();
            move |language, text| {
                calls
                    .lock()
                    .unwrap()
                    .push((language.to_owned(), text.to_owned()));
                text.match_indices("let")
                    .map(|(ix, keyword)| (ix..ix + keyword.len(), bold))
                    .collect()
            }
        });
        let presentation = FilePresentation::prepare(
            &file,
            OPTIONS,
            &mut SyntaxHighlighters::default(),
            Some(&highlighter),
        );

        // Each side of each hunk alone, named by the file's language.
        let calls = std::mem::take(&mut *calls.lock().unwrap());
        assert_eq!(calls.len(), 4);
        assert!(calls.iter().all(|(language, _)| language == "rust"));
        assert!(
            calls
                .iter()
                .all(|(_, text)| !(text.contains("open") && text.contains("close")))
        );
        let styles = |presentation: &FilePresentation, side, ix| {
            presentation.syntax_highlights(&file.lines(side)[ix], side, ix, &NoTheme)
        };
        assert_eq!(styles(&presentation, DiffSide::Modified, 0), [(0..3, bold)]);
        assert_eq!(styles(&presentation, DiffSide::Original, 3), [(0..3, bold)]);
        assert!(styles(&presentation, DiffSide::Modified, 1).is_empty());

        let short = PresentationOptions {
            syntax_max_line_length: 5,
            ..OPTIONS
        };
        let presentation = FilePresentation::prepare(
            &file,
            short,
            &mut SyntaxHighlighters::default(),
            Some(&highlighter),
        );
        assert!(styles(&presentation, DiffSide::Modified, 0).is_empty());

        // `é` is two bytes, so 5..6 splits it: counted in characters, not bytes.
        let file =
            DiffFile::parse("--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-let é = 1;\n+let é = 2;\n")
                .unwrap()
                .remove(0);
        let split: DiffSyntaxHighlighter =
            Arc::new(move |_, _| vec![(0..3, bold), (5..6, bold), (4..6, bold)]);
        let presentation = FilePresentation::prepare(
            &file,
            OPTIONS,
            &mut SyntaxHighlighters::default(),
            Some(&split),
        );
        assert_eq!(
            presentation.syntax_highlights(
                &file.lines(DiffSide::Modified)[0],
                DiffSide::Modified,
                0,
                &NoTheme
            ),
            [(0..3, bold), (4..6, bold)]
        );
    }

    #[cfg(feature = "tree-sitter-rust")]
    #[test]
    fn syntax_is_parsed_per_hunk_and_respects_language_and_line_limit() {
        // Hunks are separated by unavailable source. Parsing their fragments
        // together would join `/* open` and `close */` into one comment.
        let file = DiffFile::parse(
            "--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n-let a = 1;\n+let a = 2;\n /* open\n@@ -10,2 +10,2 @@\n close */\n-fn old() {}\n+fn new() {}\n",
        )
        .unwrap()
        .remove(0);
        let presentation =
            FilePresentation::prepare(&file, OPTIONS, &mut SyntaxHighlighters::default(), None);
        let names = |presentation: &FilePresentation, ix: usize| {
            let side = DiffSide::Modified as usize;
            let part_ix = presentation.part_at_line(DiffSide::Modified, ix);
            let (Some(lines), Some(Some(part))) = (
                presentation.part_lines[side].get(part_ix),
                presentation.syntax[side].get(part_ix),
            ) else {
                return Vec::new();
            };
            if !lines.contains(&ix) {
                return Vec::new();
            }
            part.spans
                .line(ix - lines.start)
                .iter()
                .filter_map(|(_, paint)| match paint {
                    SyntaxPaint::Name(name) => Some(part.names[*name as usize].to_string()),
                    SyntaxPaint::Style(_) => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(names(&presentation, 0).iter().any(|name| name == "keyword"));
        assert!(
            !names(&presentation, 2)
                .iter()
                .any(|name| name.starts_with("comment"))
        );
        assert!(
            names(&presentation, 3)
                .iter()
                .any(|name| name == "function")
        );

        let short = PresentationOptions {
            syntax_max_line_length: 5,
            ..OPTIONS
        };
        let presentation =
            FilePresentation::prepare(&file, short, &mut SyntaxHighlighters::default(), None);
        assert!(names(&presentation, 0).is_empty());

        let as_text = file.with_language("text");
        let presentation =
            FilePresentation::prepare(&as_text, OPTIONS, &mut SyntaxHighlighters::default(), None);
        assert!(names(&presentation, 0).is_empty());
    }
}
