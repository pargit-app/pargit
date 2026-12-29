# Proposal: Syntax-Highlighted Diff View

- Status: accepted on 2026-12-29; see Outcome.
- Mockups, drawn from the first hunks of `avx512f.rs` in rust-lang/rust commit `f53c07b3ffd`:
  [diff-view-mockups.html](diff-view-mockups.html) (layouts),
  [diff-view-controls-mockups.html](diff-view-controls-mockups.html) (where the controls go),
  and [diff-view-switch-mockups.html](diff-view-switch-mockups.html) (the header's icons and layout switch).

Milestone 1 ends with a large syntax-highlighted diff (ADR 0001, decision 6):
the spike must show that GPUI renders one quickly and scrolls it smoothly, measured against Fork where it applies.
This proposal asks four things: which diff to render, which view renders it, which highlighter colors it, and how the view looks.

## Outcome

The user chose on 2026-12-29:

1. **Diff:** the two commits below, as proposed; the user raised no objection.
2. **View:** A, GPUI Kit's diff component.
3. **Highlighter:** A, tree-sitter.
4. **Layout:** the file list of A and B, with a switch between one column (A) and side by side (B).
   The view also gets Fork's controls:
   two buttons that show more and fewer lines of context around each change,
   a toggle that shows the entire file,
   and a toggle that hides changes in whitespace.
5. **Controls:** B of the controls mockups, icons with tooltips at the right end of the selected file's header, in this order:
   fewer lines, more lines, entire file, hide whitespace, and the layout switch.
   The user asked for context icons with a minus and a plus, as Fork's have;
   they pair a minus or a plus with a stack of lines, and their tooltips give the number of context lines.
   Each click changes the context by one line, down to none (the user, 2026-12-29, over steps that grow and over doubling).
   The layout switch is B of the switch mockups:
   the one-column and side-by-side icons joined in one bordered box, with the chosen one filled.

Showing the entire file means asking gix for a patch whose context covers the whole file,
so the Kit's component then colors every line from the whole text.
gix's diff has no option to ignore whitespace;
`pargit-git` can diff lines by their text without whitespace and still show the original lines.

The rest of this document is kept as written when the choices were presented.

## 1. Which Diff

Two commits of rust-lang/rust, both in the benchmark clone:

| Commit | What changed | Lines added | Lines removed |
|---|---|---|---|
| `f53c07b3ffd` "mark AVX512 & AVXNECONVERT intrinsics as safe" | 16 hand-written files; `x86/avx512f.rs` alone is 3.0 MB | 21,802 | 18,456 |
| `3b93df83b2b` | one generated file, `arm_shared/neon/generated.rs` (2.9 MB) | 97,065 | 24,524 |

The first is the main target: a large commit of the kind people review.
The second is the stress case: the largest change to either large file in their last 300 commits, in 1,151 hunks.

## 2. Which View

The vendored GPUI Kit has a read-only, virtualized diff component, `gpui_component::diff`
(about 11,500 lines with its tests).
It parses a unified patch and shows it in one column or side by side.
It emphasizes changed words within changed lines, folds unchanged lines, and keeps file headers on screen.
It also offers selection, line clicks, gutter markers and annotations.
It highlights syntax on a background thread, with syntect or tree-sitter.
gix can write the patch text it parses: `gix-diff` has a `UnifiedDiff` built on imara-diff.

- **A. GPUI Kit's diff component (recommended).**
  `pargit-git` diffs the two trees with gix and writes the patch; the view hands it to the component.
  - Pro: the spike measures GPUI on a finished, tested view, and Pargit maintains the Kit fork anyway.
  - Con: the component keeps only the lines in the patch,
    so code that a hunk cuts out of a longer comment or string can be colored wrongly.
    Staging lines and hunks, in the working-copy milestone, would need changes to it, which our fork can carry.
- **B. Pargit's own diff view.**
  `pargit-core` holds the hunks from gix and both whole files, and a new view in `pargit-ui` draws them.
  - Pro: whole files can be highlighted, so every line is colored right,
    and the data model is ours for staging later.
  - Con: a whole view to write before the spike can measure anything, and a second diff view to maintain beside the Kit's.

## 3. Which Highlighter

Measured on 2026-12-29 on the benchmark laptop, with the crate versions and features GPUI Kit uses,
driving each highlighter the way the Kit does (release builds, median of 5 runs):

| | tree-sitter | syntect |
|---|---|---|
| Whole `avx512f.rs` (3.0 MB) | 0.51 s | 5.5 s |
| Whole `neon/generated.rs` (2.9 MB) | 0.70 s | 4.8 s |
| New side of `3b93df83b2b`'s hunks (4.4 MB) | 1.1 s | 8.3 s |
| First 200 lines | 1.5 ms | 12 to 18 ms, and 42 to 52 ms on the first call |
| Peak memory of the test process | 116 to 295 MiB | 38 to 55 MiB |
| Clean release build of the highlighter alone | 6.5 to 8.0 s | 11.5 to 13.9 s |

Macro bodies in Rust need a second tree-sitter pass, which added 0.2 to 0.6 s in a simple version of the Kit's.

- **A. tree-sitter (recommended).** 7 to 11 times faster, so the 4.4 MB stress case is colored in about a second instead of eight.
  - Pro: also what Zed uses, and its syntax trees can later drive folding and structure-aware features.
  - Con: one C grammar crate per language, and several times syntect's memory while a large file is open.
    The spike needs only Rust; which languages Pargit ships is a later decision.
- **B. syntect.** About 200 languages from one dependency, through `two-face`.
  - Pro: a fraction of tree-sitter's memory.
  - Con: at about 0.55 MB/s, a 3 MB file takes 5 s or more to color.

## 4. How the View Looks

The spike shows the selected commit's diff in a pane under the commit graph.
The mockups draw three layouts:

- **A. Unified, beside a file list:** the commit's files with their line counts on the left, and the selected file in one column.
  Two line-number columns, `+` and `−` signs, `@@` headers with the enclosing function.
- **B. Side by side, beside a file list:** the old file left, the new one right.
  Colored bars instead of signs, one line number per side, and a thin divider between hunks.
- **C. One scroll through every file:** no file list; the files follow each other, and the current file's header stays on top.
  Colored bars, one line-number column, and a fold that counts the unchanged lines between hunks.

All three emphasize the changed words in changed lines.
The Kit's component can draw every detail shown, so details mix across options,
and one column against side by side can become a setting later.

## How It Is Measured

`pargit-bench` gains a diff run on `f53c07b3ffd` and `3b93df83b2b`.
It times the open from launch to the first screen of colored diff, scrolls the diff as it scrolls the graph,
and reads memory with the diff open.
Pargit opens a commit from a command-line flag.
For Fork, I will look for a way to open the same commit from the bench;
if there is none, the Fork side of the comparison is limited to what can be measured with the commit opened by hand, and I will say so in ADR 0001.
