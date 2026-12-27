# Proposal: Commit Graph View

- Status: Accepted on 2026-12-27; the decisions are recorded in ADR 0001, decision 6.
- Mockups: [graph-view-mockups.html](graph-view-mockups.html) and [graph-view-scroll-mockups.html](graph-view-scroll-mockups.html), drawn from a synthetic history shaped like rust-lang/rust and laid out with the same rules as `pargit-core`.

The bare graph view of milestone 1 (ADR 0001, decision 6) draws lanes, subjects, authors and dates,
and was first planned with a graph column that scrolls sideways on its own.

## 1. Where the Main Line Goes

The layout merged in #22 lets a first parent join a lane that already waits for it.
In date order, a pull request branch often reaches its base commit before the main line does,
so the main line moves into that branch's lane and drifts right.
Measured on rust-lang/rust from HEAD's first-parent chain (45,716 commits):

| Rule | Main line in lane 0 | Mean lane of the main line | Widest row |
|---|---|---|---|
| Join (as merged) | 5,746 commits (13%) | 38.6 | 284 lanes |
| Converge | 45,716 commits (all) | 0 | 371 lanes |

With **Converge**, a first parent always stays in its commit's lane, and the lanes waiting for the same commit meet at its dot.
The main line stays in lane 0 and on screen, at the cost of a wider graph.
With a column that scrolls sideways, a main line at lane 39 is off screen most of the time,
so Converge is the recommendation.

## 2. How the View Looks

- **A. Graph in its own column:** a graph column with a scrollbar under it, then Subject, Author and Date columns with headers; curved lines, hollow dots for merges.
- **B. Graph leading the subject:** the graph and the subject share the first column, and a header chip counts the lanes out of view; straight lines, filled dots.
- **C. Compact rails:** denser rows, thin lines that turn once at the dot, the date first, no headers, and a scrollbar shown only while the pointer is over the graph.

Details can be mixed across options, for example A's layout with C's rails.

## Outcome

The user chose Converge, and B with changes:
the whole row scrolls sideways, each subject starts right after its row's lanes,
and Author, Commit and Date are fixed columns pinned to the right.
The second mockup page drew that layout with constant 12 px lanes and with lanes narrowed to 5 px on wide histories.
The user chose constant 12 px lanes.
