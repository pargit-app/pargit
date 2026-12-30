# Proposal: The Graph's Loading, Empty and Error States, and Long Subjects

- Status: accepted on 2026-12-30; see Outcome.
- Mockups: [graph-states-mockups.html](graph-states-mockups.html), drawn from the top of rust-lang/rust's history.
- The placeholder rows' animation: [graph-placeholder-mockups.html](graph-placeholder-mockups.html).

The review of #26 left the graph view's states to design:
what it shows before its first rows, while the rest of the history loads, for a repository with no commits, and when reading fails,
and how a subject too long for its column ends.
Now the view is blank until the rows come, shows nothing while the walk goes on,
shows an empty list for a repository with no commits,
shows an error's text alone when reading fails before any row, and only writes it to the terminal after some rows.
A long subject is cut at the Author column, mid-letter.

## Outcome

The user chose on 2026-12-30:

1. **Before the first rows:** placeholder rows, animated, over the recommended spinner.
   From the animation mockups the user chose A, a shimmer: one light band sweeps across every bar from left to right, every 1.6 s.
   While Pargit writes a commit-graph file, the header's loading slot says "Writing a commit-graph file, once for this repository".
   As in every option, nothing shows for the first 300 ms.
   With Windows' animations turned off, the rows stay still.
2. **While the rest loads:** B, a spinner and the count of commits read, after the Subject header.
3. **No commits:** A, "No commits yet".
4. **A failure:** A, a centered message with Try Again before any row, and a banner above the rows after some.
5. **A long subject:** C, a fade over its last 36 px, with the full subject in a tooltip; a subject that fits does not fade.

The rest of this document is kept as written when the choices were presented.

## 1. Before the First Rows

On rust-lang/rust the first rows come after about 300 ms.
The first open of a repository with no commit-graph file takes several seconds longer, while Pargit writes one (ADR 0001, decision 6).
In every option nothing shows for the first 300 ms, so that a quick load does not flash.

- **A. Blank, as now.**
- **B. A spinner, and what Pargit is doing:** reading the history, or writing the commit-graph file, which only the first open needs.
- **C. Placeholder rows:** gray bars where rows will be. They say nothing about the commit-graph file.

Recommendation: B, since the commit-graph file is the case that takes seconds, and it is worth saying why.

## 2. While the Rest of the History Loads

The first rows are on screen and the walk goes on: about one more second on rust-lang/rust.
Pargit cannot know the total in advance, so no option shows a percentage.

- **A. Nothing, as now:** the rows grow, and the scrollbar's thumb shrinks.
- **B. A count in the header:** a small spinner and the number of commits read, after the Subject header, gone when the walk ends.
- **C. A thin moving bar** along the top of the list, with no text.

Recommendation: B; the count also tells how big the history is.

## 3. A Repository With No Commits

- **A. A short message:** "No commits yet".
- **B. The message and the branch** the first commit will start, as `git status` says it.

Recommendation: A; the branch belongs to the branch list, which comes later.

## 4. When Reading the History Fails

- **A. Centered before rows, a banner after:**
  before any row, what failed, git's message and a Try Again button;
  after some rows, a red banner above them with Try Again, and the rows read so far stay.
- **B. A status line under the list** for both cases, which also carries the count while loading (and then replaces 2B).

Recommendation: A; a failure is rare and should not go unnoticed, and a banner is hard to miss.

## 5. How a Long Subject Ends

- **A. Cut at the edge, as now.**
- **B. An ellipsis**, with the full subject in a tooltip.
- **C. A fade** over the last 36 px, with the full subject in a tooltip.

Recommendation: B, which Fork and most lists use; the tooltip needs no click.
