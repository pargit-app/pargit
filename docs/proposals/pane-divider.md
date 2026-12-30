# Proposal: The Divider Between the Graph and the Diff

- Status: accepted on 2026-12-30; see Outcome.
- Mockups: [pane-divider-mockups.html](pane-divider-mockups.html), each at rest and with the pointer over the divider.

The graph and the diff pane split the window 40 to 60, with a 1 px border between them (#45).
Fork lets the user drag that border, and Pargit needs the same.
This proposal asks how the divider looks; the behavior below is the same in every option.

## Outcome

The user chose A on 2026-12-30: the 1 px line, blue and 2 px thick under the pointer, with the behavior below.

The rest of this document is kept as written when the choices were presented.

## Options

- **A. A line, as now.**
  The border stays 1 px.
  Within 3 px of it the pointer becomes the up-down resize cursor, and the line turns blue and 2 px thick while hovered or dragged.
  Nothing shows that it can be dragged until the pointer finds it; this is how VS Code and Fork mark their splits.
- **B. A bar with a grip.**
  A 7 px bar with a small grip in its middle, blue under the pointer.
  It shows at a glance that it can be dragged, and costs 6 px of height.
- **C. The commit's bar is the divider.**
  The selected commit's subject and line counts leave the top of the file list for a full-width bar between the panes, which is what the user drags.
  Two buttons at its right end give the whole window to the graph or to the diff, and a second click restores the split.
  The bar is 26 px tall, but the file list gets back the two or three rows the subject took.

## Behavior in Every Option

- Dragging moves the divider with the pointer, and the split is a share of the window, so it holds when the window resizes.
- Neither pane gets smaller than about four rows: the graph's header and three commits, or the file header and three lines.
- A double-click on the divider restores 40 to 60.
- Pargit keeps the split while it runs.
  It has no settings file yet, so the split resets on the next launch;
  keeping it across launches waits for settings, which need their own decision.

## Recommendation

A: it is what Fork and most editors do, and it adds no height.
C is a bigger change, worth it if you want the full-window buttons; it moves the commit's subject, which you chose to show above the file list.
