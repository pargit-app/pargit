# Proposal: The Diff Pane's Empty and Error States

- Status: accepted on 2026-12-30; see Outcome.
- Mockups: [diff-pane-states-mockups.html](diff-pane-states-mockups.html).

The graph's states are designed (`graph-states.md`), but the diff pane under it shows each failure as git's raw message on one line,
cut at the window's edge.
It also repeats the graph's failure when there is no repository,
and reports a missing HEAD in a repository without commits, where no HEAD is expected.
The pane's other messages stay as they are:
"Select a commit to see its changes." with nothing selected, "Loading the changes…", and "This commit changes no files."

## Outcome

The user chose the recommendations on 2026-12-30:

1. **The repository cannot be read:** A, an empty pane.
2. **A repository without commits:** A, an empty pane, and no report of a missing HEAD.
3. **A commit's changes cannot be shown:** A, a title and git's message under it, wrapped.

The rest of this document is kept as written when the choices were presented.

## 1. The Repository Cannot Be Read

- **A. An empty pane.** The graph above says what failed, with Try Again.
- **B. The same failure, wrapped,** without a second Try Again.

Recommendation: A; one failure should be told once.

## 2. A Repository Without Commits

- **A. An empty pane,** and no report of a missing HEAD when the repository has no commits.
- **B. "Select a commit to see its changes."**, as with nothing selected.

Recommendation: A; with no commits there is nothing to select, and the graph already says why.

## 3. A Commit's Changes Cannot Be Shown

A diff that fails to load, a commit named on the command line that does not exist, or a patch that cannot be parsed.

- **A. A title and git's message under it,** wrapped, as the graph shows its own failure before any row.
- **B. Git's message alone, wrapped.**
- **C. A red banner** across the top of the pane, cut to one line, as the graph shows a failure after some rows.

Recommendation: A; it matches the graph, and the title says in plain words what git's message says in its terms.
