# Proposal: The Diff's Colors

- Status: accepted on 2026-12-30; see Outcome.
- Mockups: [diff-colors-mockups.html](diff-colors-mockups.html), drawn from the first hunks of `avx512f.rs` in rust-lang/rust commit `f53c07b3ffd`.

The diff pane draws with GPUI Kit's default dark theme (#45).
Its syntax colors are hard to tell apart:
keywords, functions and attributes are three close blues, and strings are a pale green near plain text.
Its background is near black, beside Pargit's gray file list and graph.
This proposal asks which palette the diff uses: its background, the tint of added and removed lines, and a color for each kind of token.

## Outcome

The user chose B on 2026-12-30, the layout mockups' colors, with the lighter comment gray `#9399a5`.
That gray is close to the attributes' `#8f98a8` (ΔE 2.5 instead of 8), so comments and attributes differ only by the comments' italics
and by where they stand: an attribute is a whole line that starts with `#[`.

The rest of this document is kept as written when the choices were presented.

## What Can Change

The Kit's diff takes its colors from the Kit's theme, which Pargit sets at startup:
the background, the colors that tint added and removed lines,
and the syntax colors, one for each capture of the tree-sitter grammar (`keyword`, `function`, `type`, `string` and so on).
The Kit draws an added or removed line with its color at 12% opacity, and the words changed within it at 30%.
Those two shares are fixed in the Kit, so every option keeps them.
The options set the background to Pargit's own `#1c1e23`, except A, which shows the current state.

## Options

The mockups draw each option on the same view, the file list and two hunks, with a legend of the token colors under the code.

| Option | Palette | Closest pair of token colors (CIE76 ΔE) | Lowest contrast of a token on a changed word (WCAG) |
|---|---|---|---|
| A | GPUI Kit's default dark (now) | keyword and attribute, 4 | comment, 2.9 |
| B | The layout mockups' colors: One Dark's hues | attribute and comment, 8 (both gray on purpose) | comment, 2.5 |
| C | GitHub's dark colors (Primer) | constant and string, 15 | attribute and comment, 3.0 |
| D | Few colors | attribute and comment, 5 (both gray on purpose) | comment, 2.5 |

A ΔE under about 10 reads as the same color in running text.
Pairs given one color on purpose are left out: macros take the function color in A and C, and attributes the comment color in C.
On a line's own tint every token of every option has a contrast of at least 3.9, and on the plain background at least 4.4.
The lowest values above fall on changed words, which are drawn on the strongest tint.

**A. GPUI Kit's default dark, as now.**
Kept only for comparison.
Its tokens have the most contrast with the background, because the background is near black,
but keyword and attribute are nearly the same blue, and the near-black diff stands apart from the rest of the window.

**B. The layout mockups' colors.**
The palette you saw when you chose the layout: One Dark's hues (purple keywords, blue functions, yellow types, orange constants, green strings, cyan macros),
italic gray comments, and gray attributes, so that the three attribute lines above each function recede.
Its comments share the least contrast of the four on a changed word with D's, which use the same gray;
a lighter gray (`#9399a5`) would bring that to 3.3.

**C. GitHub's dark colors.**
Primer's syntax and diff colors, which many reviewers read diffs in every day:
red keywords, violet functions, orange types, and light blue constants and strings.
It has the most contrast after A.
Constants and strings are both light blue, which the hunks here hardly show, since they have few constants.

**D. Few colors.**
Only keywords, strings, constants and comments are colored; functions, types and macros stay plain text, and attributes are dimmed.
The red and green of the changes stay the strongest colors on the screen, at the cost of less help in reading the code.

## Recommendation

B: it is the look you already chose the layout from, its hues are distinct, and it matches the graph's calm gray panels.
I would take it with the lighter comment gray above.
C is the choice if familiarity with GitHub matters more than continuity with the mockups.

## What Follows the Choice

- `pargit-ui` sets the chosen palette in the Kit's theme at startup, in place of `Theme::change(ThemeMode::Dark)` alone.
- The bench's rule for colored text leaves out yellow, orange and cyan pixels, the hues of ClearType's fringes (`crates/pargit-bench/src/rows.rs`).
  B's types, constants and macros and C's types, constants and strings fall in those hues,
  so the rule's threshold is checked again on captures of the chosen palette, and changed if they need it.
