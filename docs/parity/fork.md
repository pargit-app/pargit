# Fork Feature Parity Checklist

This checklist lists the features of the Fork git client (https://git-fork.com, by Dan and Tanya Pristupov) that Pargit must match to replace it.
The research covered Fork for Windows 2.24 (released 6 Nov 2026, the version installed on the development machine, bundling git 2.50.1)
and Fork for Mac 2.73 (released 18 Dec 2026), and was done on 2026-12-21.
Every row in the main tables was confirmed in a linked primary source:
the Fork home page, the Windows and Mac release notes, the Fork blog, or the Fork issue trackers on GitHub.
The home page and the blog posts tagged for both platforms count as sources for both.
Fork has no separate documentation or knowledge base, so the release notes and tracker are the reference.
The Status column is updated as Pargit implements each feature.

## Legend

| Column | Values |
| --- | --- |
| Platforms | `both`: confirmed on Windows and Mac. `Win` or `Mac`: confirmed on that platform only, the other was not checked or not found. `Win only` or `Mac only`: a source shows the other platform lacks it. |
| Status | `todo`: not started. `in progress`: being built. `done`: shipped in Pargit. `wontfix (reason)`: Pargit will not match this feature, with the reason in the cell. `idea`: candidate beyond Fork (last section only). |
| Pargit milestone | `tbd` until the roadmap assigns a milestone. |
| Source | Link to where the feature was confirmed. Release note links name the Fork version that introduced the feature, where the research found one. |

## Repository Manager and Tabs

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Create (init), clone, and open existing repositories | both | todo | tbd | [Home](https://git-fork.com/) |
| Clone runs in background with progress | both | todo | tbd | [Win 1.22](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Prompt to init when opening a non-repository folder | Win | todo | tbd | [Win 1.50](https://git-fork.com/releasenoteswin) |
| Repository Manager with folders and subfolders | both | todo | tbd | [Win 1.18, 1.25](https://git-fork.com/releasenoteswin), [Mac 1.0.35](https://git-fork.com/releasenotes) |
| Rescan folders for repositories, keeping folder structure | both | todo | tbd | [Win 1.42](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Rename repositories in Repository Manager | both | todo | tbd | [Win 1.24](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Recent repositories section and Open Recent | both | todo | tbd | [Win 1.42](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Warning icon for invalid repositories, prompt to remove missing ones | both | todo | tbd | [Win 1.39, 1.62](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Automatic reveal of newly added repositories | both | todo | tbd | [Win 2.12](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Render README.md as Markdown in Repository Manager | Mac only | todo | tbd | [Mac 1.0.86](https://git-fork.com/releasenotes), [TrackerWin #65](https://github.com/fork-dev/TrackerWin/issues/65) |
| Workspaces to group repositories, nested workspaces | both | todo | tbd | [Win 1.56, 1.83](https://git-fork.com/releasenoteswin), [Mac 2.26](https://git-fork.com/releasenotes) |
| Move a repository to another workspace from the tab menu | Win | todo | tbd | [Win 1.57](https://git-fork.com/releasenoteswin) |
| Active workspace shown in the title bar (option) | Win | todo | tbd | [Win 1.70](https://git-fork.com/releasenoteswin) |
| Multi-tab interface, tabs restored after restart | both | todo | tbd | [Win 1.43](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Vertical tabs sidebar | both | todo | tbd | [Win 2.22](https://git-fork.com/releasenoteswin), [Mac 2.70](https://git-fork.com/releasenotes) |
| Color tags on tabs | both | todo | tbd | [Win 1.61](https://git-fork.com/releasenoteswin), [Mac 2.5](https://git-fork.com/releasenotes) |
| Rename tab, Close All, Close All But This, middle-click close | both | todo | tbd | [Win 1.27, 1.30, 1.32](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Restore last closed tab (Ctrl+Shift+T) | both | todo | tbd | [Win 2.20](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Uncommitted-changes indicator on tabs | both | todo | tbd | [Win 1.29](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Disambiguate same-named repositories in tab headers | both | todo | tbd | [Win 2.12](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Multiple windows | Mac | todo | tbd | [Mac 1.0.68](https://git-fork.com/releasenotes) |
| Window position remembered across monitors | Win | todo | tbd | [Win 1.22, 1.70](https://git-fork.com/releasenoteswin) |
| Repository Settings dialog | Win | todo | tbd | [Win 1.30](https://git-fork.com/releasenoteswin) |
| Copy repository path from sidebar menu | both | todo | tbd | [Win 2.19](https://git-fork.com/releasenoteswin), [Mac 2.66](https://git-fork.com/releasenotes) |
| Offer to delete index.lock when a repository is locked | both | todo | tbd | [Win 1.63](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## Commit Graph and History

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Commit list with branch graph and colored branch labels | both | todo | tbd | [Win 1.34](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Compact branch labels in graph | both | todo | tbd | [Win 1.55](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Collapse and expand merge commits (click, arrow keys, collapse all) | both | todo | tbd | [Blog: collapsible graph](https://fork.dev/blog/posts/collapsible-graph/), [Win 1.50, 1.51](https://git-fork.com/releasenoteswin) |
| Collapse state remembered per repository | both | todo | tbd | [Win 2.20](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Highlight commits to push and to pull | both | todo | tbd | [Win 1.30](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Author avatars (Gravatar) in commit list | both | todo | tbd | [Blog: Fork for Windows 1.38](https://fork.dev/blog/posts/forkwin-1.38/), [Mac release notes](https://git-fork.com/releasenotes) |
| Highlight commit message prefixes | both | todo | tbd | [Win 1.99](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Icon for commits that have a description | both | todo | tbd | [Win 2.11](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Highlight a chosen user's commits with color | Win | todo | tbd | [Win 1.63](https://git-fork.com/releasenoteswin) |
| Vertical (one-line) commit list layout for wide monitors | both | todo | tbd | [Win 1.28, 1.33](https://git-fork.com/releasenoteswin), [Mac 2.73](https://git-fork.com/releasenotes) |
| Topological order option | Mac | todo | tbd | [Mac 1.0.46, 1.0.47](https://git-fork.com/releasenotes) |
| First-parent view mode | Mac | todo | tbd | [Mac 1.0.89](https://git-fork.com/releasenotes) |
| Branch filter with multiple selection, on folders and remotes | both | todo | tbd | [Win 1.60](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Filter by active branch (Ctrl+Shift+A), auto-switch on checkout | both | todo | tbd | [Win 1.34, 1.37](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Hide branches, folders, remotes, tags, and stashes from the graph | both | todo | tbd | [Win 1.41, 1.51, 1.60](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Commit search by message, author, file path, and diff content | both | todo | tbd | [Win 1.47, 1.52, 1.53](https://git-fork.com/releasenoteswin), [Mac 1.0.92](https://git-fork.com/releasenotes) |
| Search scope: current branch or whole repository | Win | todo | tbd | [Win 1.54](https://git-fork.com/releasenoteswin) |
| Recent searches in commit search | both | todo | tbd | [Win 1.63](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Commit details: author, committer, parents, branches and tags containing it | both | todo | tbd | [Win 1.27, 1.43](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Collapsible commit details (Ctrl+Shift+D) and Spacebar details popup | both | todo | tbd | [Win 2.19, 2.20](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Commit details on hover over commit links | both | todo | tbd | [Win 1.83](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Compare two selected commits, or a commit with local changes | both | todo | tbd | [Win 1.20, 1.65](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Compare branches by selecting them in the sidebar | both | todo | tbd | [Win 1.27](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Open commit in web browser | both | todo | tbd | [Win 1.86](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Issue tracker links in messages (Jira, Redmine, regex rules) | both | todo | tbd | [Win 1.33, 1.68](https://git-fork.com/releasenoteswin), [Mac 2.71](https://git-fork.com/releasenotes) |
| GitHub issue references, including cross-repository | Mac | todo | tbd | [Mac 1.0.75, 2.73](https://git-fork.com/releasenotes) |
| .mailmap support | both | todo | tbd | [Win 1.61](https://git-fork.com/releasenoteswin), [Mac 2.3](https://git-fork.com/releasenotes) |
| Copy SHA (Ctrl+C) and commit info (Ctrl+Shift+C) | Win | todo | tbd | [Win 1.63](https://git-fork.com/releasenoteswin) |
| Reveal HEAD (Ctrl+0) | both | todo | tbd | [Win 1.45](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| File history (with renames) | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.17](https://git-fork.com/releasenoteswin) |
| Directory history | both | todo | tbd | [Win 1.52](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| History for a selected code range | both | todo | tbd | [Win 2.14](https://git-fork.com/releasenoteswin), [Mac 2.59](https://git-fork.com/releasenotes) |
| File history relative to a branch, with timeline | both | todo | tbd | [Win 1.62, 1.82](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Reset a file to its state at a revision | both | todo | tbd | [Win 1.20, 1.59](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Blame with timeline, back and forward navigation, go to line | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.64, 1.65, 1.80](https://git-fork.com/releasenoteswin), [Mac 1.0.61](https://git-fork.com/releasenotes) |
| Blame and History in a separate non-modal window | both | todo | tbd | [Win 1.32, 1.87](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## Working Copy and Commit

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Stage and unstage files, hunks, and single lines | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.76](https://git-fork.com/releasenoteswin) |
| Stage by drag and drop, Stage All button | both | todo | tbd | [Win 1.18, 1.40](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Discard files, hunks, and lines | both | todo | tbd | [Mac release notes](https://git-fork.com/releasenotes), [Keyboard shortcuts, TrackerWin #333](https://github.com/fork-dev/TrackerWin/issues/333) |
| Stage, unstage, and discard on a background thread | Win | todo | tbd | [Win 2.13](https://git-fork.com/releasenoteswin) |
| Changed-files filter, tree, list, and combined list modes | both | todo | tbd | [Win 1.22, 1.35](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Hide untracked files, show ignored files toggle | both | todo | tbd | [Win 2.0, 2.16](https://git-fork.com/releasenoteswin), [Mac 2.46, 2.61](https://git-fork.com/releasenotes) |
| Commit subject and description fields with length limit and ruler | both | todo | tbd | [Win 1.17, 1.43](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Wrap description at ruler, monospace description option | both | todo | tbd | [Win 1.18, 1.26](https://git-fork.com/releasenoteswin), [Mac 1.0.24, 1.0.50](https://git-fork.com/releasenotes) |
| Recent commit messages list | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.16](https://git-fork.com/releasenoteswin) |
| Amend last commit, warning when commit is already pushed | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.91](https://git-fork.com/releasenoteswin) |
| Commit templates (commit.template) | both | todo | tbd | [Win 1.26](https://git-fork.com/releasenoteswin), [Mac 1.0.64](https://git-fork.com/releasenotes) |
| Commit message draft from prepare-commit-msg hook | Win | todo | tbd | [Win 1.70](https://git-fork.com/releasenoteswin) |
| Spell checking of commit message, force-English option | both | todo | tbd | [Win 1.21, 1.51, 1.54](https://git-fork.com/releasenoteswin), [Mac 1.0.22](https://git-fork.com/releasenotes) |
| Co-authored-by autocomplete | Win | todo | tbd | [Win 1.72](https://git-fork.com/releasenoteswin) |
| Sign-off (--signoff) | Mac | todo | tbd | [Mac 1.0.61](https://git-fork.com/releasenotes) |
| Commit and push, auto-push after commit | both | todo | tbd | [Win 1.24, 1.43](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Warning when committing in detached HEAD | Win | todo | tbd | [Win 1.26](https://git-fork.com/releasenoteswin) |
| Add files, folders, or patterns to .gitignore | both | todo | tbd | [Win 1.18](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| .gitignore template picker | both | todo | tbd | [Win 2.18](https://git-fork.com/releasenoteswin), [Mac 2.65](https://git-fork.com/releasenotes) |
| Untrack files automatically when added to .gitignore | both | todo | tbd | [Win 1.51](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Warning for large files not tracked by LFS | both | todo | tbd | [Win 1.56](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Open file, show in Explorer, copy path and relative path | both | todo | tbd | [Win 1.17, 1.96](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Save a file from a revision to disk | both | todo | tbd | [Win 1.48](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## Diff Viewer

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Unified diff with line numbers | both | todo | tbd | [Home](https://git-fork.com/) |
| Side-by-side diff, large preview on Spacebar | both | todo | tbd | [Win 1.33, 1.36](https://git-fork.com/releasenoteswin), [Mac 1.0.50](https://git-fork.com/releasenotes) |
| Inline word and token change highlighting | both | todo | tbd | [Win 1.36, 2.20](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Syntax highlighting | both | todo | tbd | [Win 2.1](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Ignore whitespace, show whitespace characters | both | todo | tbd | [Win 1.28, 1.97](https://git-fork.com/releasenoteswin), [Mac 1.0.65](https://git-fork.com/releasenotes) |
| Context size dropdown, show entire file | both | todo | tbd | [Win 1.88, 2.4](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Word wrap (unified mode only) | both | todo | tbd | [TrackerWin #2019](https://github.com/fork-dev/TrackerWin/issues/2019), [Mac 1.0.48](https://git-fork.com/releasenotes) |
| Minimap on the scrollbar | both | todo | tbd | [Win 1.40](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Next and previous change navigation (Ctrl+Up/Down) | both | todo | tbd | [Win 1.89, 2.20](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Search inside a diff (Ctrl+F) | Win | todo | tbd | [Win 1.32](https://git-fork.com/releasenoteswin) |
| File mode changes and old and new names for renames | both | todo | tbd | [Win 1.62, 1.81](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| -/+ marks option for color-blind users | both | todo | tbd | [Win 1.64](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Image diff for common formats | both | todo | tbd | [Home](https://git-fork.com/) |
| Image diff modes: side-by-side, swipe, onion skin, exact pixel | both | todo | tbd | [Win 1.37, 1.97](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| WebP and TGA image support | both | todo | tbd | [Win 2.1, 2.5](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| PDF and HEIC preview | Mac | todo | tbd | [Mac 2.3, 2.17](https://git-fork.com/releasenotes) |
| Binary diff with byte-size tooltip | both | todo | tbd | [Win 1.96](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Submodule diff with commit list | both | todo | tbd | [Win 1.93](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Copy as patch and reveal line in editor from diff menu | both | todo | tbd | [Win 1.85, 2.5](https://git-fork.com/releasenoteswin), [Mac 2.2](https://git-fork.com/releasenotes) |

## Merge Conflicts and External Tools

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Merge-conflict helper and built-in conflict resolver with manual editing | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.15, 1.30](https://git-fork.com/releasenoteswin) |
| Resolve multiple conflicted files at once | both | todo | tbd | [Win 1.26](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Alternative 3-column conflict layout | both | todo | tbd | [Win 1.68](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Branch names instead of ours/theirs | both | todo | tbd | [Win 1.67](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Conflict markers on merger scrollbar | both | todo | tbd | [Win 2.9](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Merge images, LFS files, and submodules in the merger | both | todo | tbd | [Win 1.60](https://git-fork.com/releasenoteswin), [Mac 2.6](https://git-fork.com/releasenotes) |
| Revert an incorrect resolution per file | Win | todo | tbd | [Win 1.21](https://git-fork.com/releasenoteswin) |
| Diff for conflicts resolved in an external editor | both | todo | tbd | [Win 2.13](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Predict conflicts before merge, rebase, cherry-pick, revert, or patch apply | both | todo | tbd | [Win 2.11, 2.17, 2.19](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| External diff tool and merge tool configuration | both | todo | tbd | [Win 1.14, 1.20](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Multiple external tools, option to hide them | Win | todo | tbd | [Win 2.4, 2.5](https://git-fork.com/releasenoteswin) |
| Tool presets (Beyond Compare, P4Merge, KDiff3, Araxis, VS Code) | both | todo | tbd | [Win 1.22, 1.33, 1.34, 1.35](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| CodeBuddy as external file, diff, and merge tool | Win | todo | tbd | [Win 2.21](https://git-fork.com/releasenoteswin) |
| Open external diff from History for a commit pair | both | todo | tbd | [Win 1.90](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## Branches and Tags

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Create branch (toolbar button, folder autocomplete, remembered prefix) | both | todo | tbd | [Win 1.20, 1.62, 1.91](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Configurable character for spaces in branch names | both | todo | tbd | [Win 1.22](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Rename local branch (F2) | both | todo | tbd | [Win 1.47](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Delete one or many branches (Delete key) | both | todo | tbd | [Win 1.27, 1.38, 1.74](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Select stale local branches | both | todo | tbd | [Win 2.16](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Checkout by double-click on sidebar or graph label | both | todo | tbd | [Win 1.71](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Quick checkout (Ctrl+B) | both | todo | tbd | [Win 1.88](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Checkout options for uncommitted changes (stash and reapply, discard) | Win | todo | tbd | [Win 2.2](https://git-fork.com/releasenoteswin) |
| Checkout remote branch: track, or merge, rebase, or reset if not fast-forward | both | todo | tbd | [Win 1.74](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Change tracking reference | both | todo | tbd | [Win 1.21](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Upstream status icons, invalid upstream warning | both | todo | tbd | [Win 1.44, 2.21](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Ahead/behind badges on push and pull buttons | both | todo | tbd | [Win 2.16](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Pin (star) branches and tags | both | todo | tbd | [Win 1.14](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Sidebar filter and sortable references | both | todo | tbd | [Win 1.31, 1.35](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Move local branches into folders | both | todo | tbd | [Win 1.57](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Fast-forward without checkout, fast-forward multiple branches | both | todo | tbd | [Win 1.22, 1.74](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Filtered branch dropdowns in Push, Pull, and Track dialogs | both | todo | tbd | [Win 2.23](https://git-fork.com/releasenoteswin), [Mac 2.72](https://git-fork.com/releasenotes) |
| Lean branching workflow (start, sync, finish) | both | todo | tbd | [Win 1.70](https://git-fork.com/releasenoteswin), [TrackerWin #1432](https://github.com/fork-dev/TrackerWin/issues/1432), [Mac 2.16](https://git-fork.com/releasenotes) |
| Create tag (Ctrl+Shift+G), with push option | both | todo | tbd | [Win 1.75, 2.20](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Annotated tag details dialog | both | todo | tbd | [Win 1.87](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Delete one or many tags | both | todo | tbd | [Win 1.74](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Tag messages in sidebar tooltips | Win | todo | tbd | [Win 1.38](https://git-fork.com/releasenoteswin) |

## Remotes, Fetch, Pull, and Push

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Add, edit, and remove remotes | both | todo | tbd | [Home](https://git-fork.com/), [Mac release notes](https://git-fork.com/releasenotes) |
| Test connection in Clone and Edit Remote dialogs | both | todo | tbd | [Win 1.42](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Fetch, pull, and push with progress and cancel | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.16](https://git-fork.com/releasenoteswin) |
| Fetch all remotes, always fetch tags option | both | todo | tbd | [Win 1.55](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Prune on fetch | both | todo | tbd | [Win 1.26](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Pull with rebase instead of merge | both | todo | tbd | [TrackerWin #2658](https://github.com/fork-dev/TrackerWin/issues/2658), [Mac 1.0.34](https://git-fork.com/releasenotes) |
| Stash and reapply local changes on pull and rebase | both | todo | tbd | [Win 1.39](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Quick fetch, pull, and push without dialog (Ctrl+click) | both | todo | tbd | [TrackerWin #333](https://github.com/fork-dev/TrackerWin/issues/333), [Mac release notes](https://git-fork.com/releasenotes) |
| Push to a remote branch with a different name | both | todo | tbd | [Win 1.25, 1.58](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Push multiple branches at once (--atomic) | both | todo | tbd | [Win 1.41, 2.0](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Push a single tag or multiple tags | both | todo | tbd | [Win 1.25, 1.91](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Force push using --force-with-lease | both | todo | tbd | [TrackerWin #2865](https://github.com/fork-dev/TrackerWin/issues/2865), [Mac 1.0.58](https://git-fork.com/releasenotes) |
| Add a remote while pushing from a repository without one | Win | todo | tbd | [Win 1.94](https://git-fork.com/releasenoteswin) |
| Warn about unpushed submodules in Push window | both | todo | tbd | [Win 1.90](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## Merge, Rebase, Cherry-Pick, and Revert

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Merge with squash and --no-commit options | both | todo | tbd | [Win 1.41, 1.42](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Merge unrelated histories | Win | todo | tbd | [Win 1.80](https://git-fork.com/releasenoteswin) |
| Merge or rebase by drag and drop in the sidebar | both | todo | tbd | [Blog: Fork for Windows 1.48](https://fork.dev/blog/posts/forkwin-1.48/), [Mac 1.0.86](https://git-fork.com/releasenotes) |
| Rebase on a branch, remote branch, commit, or tag | both | todo | tbd | [Win 1.55](https://git-fork.com/releasenoteswin), [Mac 1.0.29, 1.0.65](https://git-fork.com/releasenotes) |
| Update dependent branches during rebase (--update-refs) | both | todo | tbd | [Win 2.15, 2.16](https://git-fork.com/releasenoteswin), [Mac 2.61, 2.63](https://git-fork.com/releasenotes) |
| Interactive rebase window: reorder, squash, edit | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.22](https://git-fork.com/releasenoteswin) |
| Interactive rebase: reword, drop, amend during rebase | both | todo | tbd | [Win 1.26, 1.48, 1.66](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Interactive rebase quick actions from the commit menu | both | todo | tbd | [Win 1.34](https://git-fork.com/releasenoteswin), [Mac 1.0.95](https://git-fork.com/releasenotes) |
| Multi-select in interactive rebase | both | todo | tbd | [Win 1.45](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Interactive rebase from the root commit | both | todo | tbd | [Win 1.54](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Backup branch before interactive rebase | Mac | todo | tbd | [Mac 1.0.79](https://git-fork.com/releasenotes) |
| Reorder and squash commits by drag and drop in the commit list | both | todo | tbd | [Win 2.11](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Squash, drop, or cherry-pick several selected commits | both | todo | tbd | [Win 1.49](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Cherry-pick, including merge commits and -x option | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.40, 1.59](https://git-fork.com/releasenoteswin) |
| Revert, including merge commits | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.40](https://git-fork.com/releasenoteswin) |
| Reset current branch to a commit | both | todo | tbd | [Win 1.69](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Revision links shown during rebase conflicts | Win | todo | tbd | [Win 1.72](https://git-fork.com/releasenoteswin) |

## Stashes

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Create, apply, and delete stashes | both | todo | tbd | [Home](https://git-fork.com/) |
| Stashes shown in the commit list, with option to hide | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.51](https://git-fork.com/releasenoteswin) |
| Recent stashes toolbar dropdown | Mac | todo | tbd | [Mac release notes](https://git-fork.com/releasenotes) |
| Stashes sidebar section | Win | todo | tbd | [Win 1.19, 1.77](https://git-fork.com/releasenoteswin) |
| Partial stash of selected files | both | todo | tbd | [Blog: Fork for Windows 1.48](https://fork.dev/blog/posts/forkwin-1.48/), [Mac release notes](https://git-fork.com/releasenotes) |
| Snapshot to stash (keep working copy) | both | todo | tbd | [Win 1.55](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Rename stashes | both | todo | tbd | [Win 1.59](https://git-fork.com/releasenoteswin), [Mac 2.3](https://git-fork.com/releasenotes) |
| Delete multiple stashes | both | todo | tbd | [Win 1.28, 1.47](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Restore staged state when applying a stash | Win | todo | tbd | [Win 2.10](https://git-fork.com/releasenoteswin) |
| Compare stash with local changes | Mac | todo | tbd | [Mac release notes](https://git-fork.com/releasenotes) |
| Save stash as patch | both | todo | tbd | [Win 1.49, 2.21](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## Submodules

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Add and remove submodules | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.28](https://git-fork.com/releasenoteswin) |
| Submodule status in sidebar | both | todo | tbd | [Win 1.43](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Open submodule in a tab, open parent from title | both | todo | tbd | [Win 1.18, 2.4](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Download an uncloned submodule on double-click | both | todo | tbd | [Win 1.40](https://git-fork.com/releasenoteswin), [Mac 2.9](https://git-fork.com/releasenotes) |
| Update submodules on checkout, cherry-pick, revert, and after conflicts | both | todo | tbd | [Win 1.75, 1.81, 1.84](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Skip updating modified submodules on checkout | both | todo | tbd | [Win 1.93](https://git-fork.com/releasenoteswin), [Mac 2.38](https://git-fork.com/releasenotes) |
| Move a submodule, sync URL change with parent | Win | todo | tbd | [Win 1.51, 1.80](https://git-fork.com/releasenoteswin) |
| Update several submodules at once | Mac | todo | tbd | [Mac 2.13](https://git-fork.com/releasenotes) |
| Submodule icon in file views | both | todo | tbd | [Win 2.21](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## Worktrees

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Show existing worktrees in sidebar, nested | both | todo | tbd | [Win 1.87, 1.88](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Create and delete worktrees (dialog and Quick Launch) | both | todo | tbd | [Win 1.96, 2.17](https://git-fork.com/releasenoteswin), [Mac 2.41](https://git-fork.com/releasenotes) |
| Check out a remote branch as a worktree | both | todo | tbd | [Win 2.21](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Checking out a branch held by a worktree opens that worktree | Win | todo | tbd | [Win 2.0](https://git-fork.com/releasenoteswin) |
| Worktree icon on branches checked out elsewhere | both | todo | tbd | [Win 2.17](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Remove matching worktree when deleting a branch | Mac | todo | tbd | [Mac 2.63](https://git-fork.com/releasenotes) |
| Repository settings shared between a repository and its worktrees | both | todo | tbd | [Win 2.23](https://git-fork.com/releasenoteswin), [Mac 2.71](https://git-fork.com/releasenotes) |
| Per-worktree view settings, inherited by new worktrees | Win | todo | tbd | [Win 2.23](https://git-fork.com/releasenoteswin) |

## Git-Flow

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Git-flow init (deinit confirmed on Win) | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.45](https://git-fork.com/releasenoteswin) |
| Start and finish feature, release, and hotfix branches | both | todo | tbd | [Win 1.17](https://git-fork.com/releasenoteswin), [Mac 1.0.21](https://git-fork.com/releasenotes) |
| No-fast-forward option when finishing a feature | both | todo | tbd | [Win 1.59](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Option to skip merging release into develop | Mac | todo | tbd | [Mac 1.0.68](https://git-fork.com/releasenotes) |

## Git LFS

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Git LFS support | both | todo | tbd | [Home](https://git-fork.com/) |
| Preview and download LFS files | both | todo | tbd | [Win 1.30](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Lock and unlock LFS files, Locks dialog with filter | both | todo | tbd | [Win 1.45, 1.67, 1.90](https://git-fork.com/releasenoteswin), [Mac 1.0.90](https://git-fork.com/releasenotes) |
| LFS prune | both | todo | tbd | [Win 1.39](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| LFS status dialog | both | todo | tbd | [Win 1.92](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| LFS progress on fetch, pull, and push | both | todo | tbd | [Win 1.31, 1.86, 1.90](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## Commit Signing

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| GPG commit signing settings in the app | Mac only | todo | tbd | [Mac 1.0.58](https://git-fork.com/releasenotes), [TrackerWin #1833](https://github.com/fork-dev/TrackerWin/issues/1833) |
| Sign tags with GPG | Mac | todo | tbd | [Mac 1.0.82](https://git-fork.com/releasenotes) |
| Homebrew GPG support | Mac only | todo | tbd | [Mac 1.0.85](https://git-fork.com/releasenotes) |
| Signing through git config (commit.gpgsign) honored by bundled git | Win | todo | tbd | [TrackerWin #1833](https://github.com/fork-dev/TrackerWin/issues/1833), [TrackerWin #7](https://github.com/fork-dev/TrackerWin/issues/7) |

## Hooks

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Skip commit hooks option | both | todo | tbd | [Win 1.34](https://git-fork.com/releasenoteswin), [Mac 1.0.57](https://git-fork.com/releasenotes) |
| Show commit hook output | both | todo | tbd | [Win 1.20, 1.22](https://git-fork.com/releasenoteswin), [Mac 1.0.69](https://git-fork.com/releasenotes) |

## Reflog and Bisect

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Show and restore lost commits (reflog view) | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.19](https://git-fork.com/releasenoteswin), [Mac 1.0.69](https://git-fork.com/releasenotes) |
| Toggle reflog view (Ctrl+Shift+.) | both | todo | tbd | [Win 2.16](https://git-fork.com/releasenoteswin), [Mac 2.61](https://git-fork.com/releasenotes) |
| Bisect mode with good, bad, and skip | both | todo | tbd | [Win 1.46, 2.4](https://git-fork.com/releasenoteswin), [Mac 1.0.90](https://git-fork.com/releasenotes) |
| Bisect: colored good and bad commits, clickable refs in status bar | both | todo | tbd | [Win 2.12, 2.17](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## Patches

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Save working directory changes as a patch | both | todo | tbd | [Win 1.21](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Save a commit or commit range as a patch, or as one patch | both | todo | tbd | [Win 1.33, 1.75](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Apply patch with confirmation dialog | both | todo | tbd | [Win 1.98](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Apply patch by drag and drop or from clipboard (Ctrl+V) | both | todo | tbd | [Win 1.55, 2.17](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Apply patch without creating commits | Mac | todo | tbd | [Mac release notes](https://git-fork.com/releasenotes) |

## Quick Launch and Search

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Quick Launch command palette (Ctrl+P) with fuzzy search | both | todo | tbd | [Blog: Quick Launch](https://fork.dev/blog/posts/quick-launch/), [Win 1.39, 1.40](https://git-fork.com/releasenoteswin) |
| Quick Launch: checkout branch | both | todo | tbd | [Blog: Quick Launch](https://fork.dev/blog/posts/quick-launch/) |
| Quick Launch: file history by file name or path | both | todo | tbd | [Blog: Quick Launch](https://fork.dev/blog/posts/quick-launch/), [Win 2.12](https://git-fork.com/releasenoteswin) |
| Quick Launch: switch workspace, create pull request, create worktree | both | todo | tbd | [Win 1.63, 1.97, 2.17](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Quick Launch: pinned branches | Mac | todo | tbd | [Mac 2.31](https://git-fork.com/releasenotes) |

## Custom Commands

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Custom commands on repository, branch, and submodule menus (file menu confirmed on Mac) | both | todo | tbd | [Win 1.26, 1.34, 1.68](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Custom commands in the History window | both | todo | tbd | [Win 2.0](https://git-fork.com/releasenoteswin), [Mac 2.46](https://git-fork.com/releasenotes) |
| Command types: shell (bash, .sh), URL | both | todo | tbd | [Win 1.39, 1.54, 1.62, 2.1](https://git-fork.com/releasenoteswin), [Mac 1.0.99](https://git-fork.com/releasenotes) |
| UI forms: text field, branch dropdown, file picker, checkbox | both | todo | tbd | [Win 1.85, 2.6](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Variable syntax in command arguments | both | todo | tbd | [Win 1.84](https://git-fork.com/releasenoteswin), [Mac 2.28](https://git-fork.com/releasenotes) |
| Share commands with a team (same JSON on Win and Mac), OS-specific entries | both | todo | tbd | [Win 1.54, 1.84](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Nested and reorderable commands | both | todo | tbd | [Win 1.79, 1.83](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## Hosting Accounts and Pull Requests

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| GitHub, GitLab, and Bitbucket accounts, including private servers | both | todo | tbd | [Win 1.56, 1.58](https://git-fork.com/releasenoteswin), [Mac 2.6](https://git-fork.com/releasenotes) |
| Gitea account integration | both | todo | tbd | [Win 1.70](https://git-fork.com/releasenoteswin), [Mac 2.15](https://git-fork.com/releasenotes) |
| OAuth sign-in for GitHub and Bitbucket | both | todo | tbd | [Win 1.59](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Update an account token | both | todo | tbd | [Win 1.99](https://git-fork.com/releasenoteswin), [Mac 2.44](https://git-fork.com/releasenotes) |
| GitHub sign-in with a personal access token | Mac | todo | tbd | [Mac 2.9](https://git-fork.com/releasenotes) |
| Multiple accounts on one service | Mac | todo | tbd | [Mac 2.5](https://git-fork.com/releasenotes) |
| Clone from an account's repository list | both | todo | tbd | [Win 1.58, 2.7](https://git-fork.com/releasenoteswin), [Mac 1.0.41](https://git-fork.com/releasenotes) |
| Create pull request from a branch (Win: GitHub, GitLab, Bitbucket, Azure DevOps) | both | todo | tbd | [Win 1.44, 1.45](https://git-fork.com/releasenoteswin), [Mac 1.0.40](https://git-fork.com/releasenotes) |
| Load pull request templates | Mac | todo | tbd | [Mac 1.0.41](https://git-fork.com/releasenotes) |
| Pull request and issue lists in sidebar, filter by author and assignee | Win | todo | tbd | [TrackerWin #984](https://github.com/fork-dev/TrackerWin/issues/984), [Win 1.62](https://git-fork.com/releasenoteswin) |
| Choose issue tracker and PR server for multi-remote repositories | Win | todo | tbd | [Win 1.68](https://git-fork.com/releasenoteswin) |
| GitHub notifications | both | todo | tbd | [Home](https://git-fork.com/), [Win 1.61](https://git-fork.com/releasenoteswin) |
| GitHub notifications in the macOS menu bar | Mac only | todo | tbd | [Mac 1.0.47](https://git-fork.com/releasenotes) |
| Open repository website | both | todo | tbd | [Win 1.35](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |

## SSH and Credentials

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| SSH key manager | both | todo | tbd | [Win 1.22](https://git-fork.com/releasenoteswin), [Mac 1.0.55](https://git-fork.com/releasenotes) |
| Generate Ed25519 SSH keys | both | todo | tbd | [TrackerWin #2614](https://github.com/fork-dev/TrackerWin/issues/2614), [Mac 2.30](https://git-fork.com/releasenotes) |
| Multiple SSH keys, key from a custom location | Win | todo | tbd | [Win 1.42, 1.57](https://git-fork.com/releasenoteswin) |
| SSH configuration dialog | Mac | todo | tbd | [Mac 2.4](https://git-fork.com/releasenotes) |
| Remember password for login-password SSH authentication | Win | todo | tbd | [Win 1.66](https://git-fork.com/releasenoteswin) |
| Git Credential Manager integration for HTTPS | Win | todo | tbd | [Win 2.0](https://git-fork.com/releasenoteswin) |
| HTTPS credentials in macOS Keychain | Mac only | todo | tbd | [Mac 1.0.59](https://git-fork.com/releasenotes) |
| Edit global git user name and email, welcome screen setup | both | todo | tbd | [Win 1.21, 1.71](https://git-fork.com/releasenoteswin), [Mac 1.0.7](https://git-fork.com/releasenotes) |

## Background Fetch and Activity

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Automatic background fetch, skipped when a fetch is running | both | todo | tbd | [Win 1.16, 1.81](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Activity Manager with git commands, output, and results | both | todo | tbd | [Win 1.16, 1.38, 1.75](https://git-fork.com/releasenoteswin), [Mac 1.0.67](https://git-fork.com/releasenotes) |
| Keep automatic fetch out of the Activity log | both | todo | tbd | [Win 2.3](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Verbose git output option | both | todo | tbd | [Win 2.16](https://git-fork.com/releasenoteswin), [Mac 2.62](https://git-fork.com/releasenotes) |

## Appearance, Fonts, and Shortcuts

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Light and dark themes | both | todo | tbd | [Win 1.25](https://git-fork.com/releasenoteswin), [Mac 1.0.30](https://git-fork.com/releasenotes) |
| Theme independent of system setting | Mac | todo | tbd | [Mac 2.15](https://git-fork.com/releasenotes) |
| System accent colors | Win | todo | tbd | [Win 1.49, 1.82](https://git-fork.com/releasenoteswin) |
| Checkerboard image background in dark mode | both | todo | tbd | [Win 2.7](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Code font size setting | Win | todo | tbd | [Win 1.24](https://git-fork.com/releasenoteswin) |
| Diff font family setting | Mac only | todo | tbd | [Mac 1.0.18](https://git-fork.com/releasenotes), [TrackerWin #480](https://github.com/fork-dev/TrackerWin/issues/480) |
| Tab character width option | both | todo | tbd | [Win 1.80](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| UI zoom (Ctrl+= and Ctrl+-) | Win only | todo | tbd | [Win 1.38](https://git-fork.com/releasenoteswin), [Tracker #1178](https://github.com/fork-dev/Tracker/issues/1178) |
| Documented keyboard shortcuts (fixed, not rebindable) | both | todo | tbd | [TrackerWin #333](https://github.com/fork-dev/TrackerWin/issues/333), [Tracker #309](https://github.com/fork-dev/Tracker/issues/309) |
| Tab and Shift+Tab focus between sidebar, commit list, and details | both | todo | tbd | [Win 2.20](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Commit (Ctrl+Enter) and commit and push shortcuts | Win | todo | tbd | [Win 1.36](https://git-fork.com/releasenoteswin), [TrackerWin #333](https://github.com/fork-dev/TrackerWin/issues/333) |

## Repository Statistics

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Repository statistics with time range | both | todo | tbd | [Win 1.53, 1.59](https://git-fork.com/releasenoteswin), [Mac 1.0.97](https://git-fork.com/releasenotes) |
| Commits by weekday and by hour | both | todo | tbd | [Win 1.54](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Repository Treemap of activity over time | both | todo | tbd | [Win 2.8](https://git-fork.com/releasenoteswin), [Mac 2.52](https://git-fork.com/releasenotes) |
| Repository Benchmark | both | todo | tbd | [Win 1.80](https://git-fork.com/releasenoteswin), [Mac 2.25](https://git-fork.com/releasenotes) |

## File Tree

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Browse the repository file tree at any commit | both | todo | tbd | [Home](https://git-fork.com/) |
| File tree text view with line numbers, image and LFS content | both | todo | tbd | [Win 1.21, 1.82](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Show in File Tree from the changes list | Win | todo | tbd | [Win 1.30](https://git-fork.com/releasenoteswin) |

## Open In Integrations and CLI

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Open in terminal with custom shell and parameters | both | todo | tbd | [Win 1.40, 1.47](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Windows Terminal support | Win only | todo | tbd | [Win 1.46](https://git-fork.com/releasenoteswin) |
| Open in Explorer or Finder (shortcut and tab menu) | both | todo | tbd | [Win 1.22, 2.21](https://git-fork.com/releasenoteswin), [Mac 2.68](https://git-fork.com/releasenotes) |
| Open in editor: VS Code, Sublime, Atom, Zed, Antigravity | both | todo | tbd | [Win 1.36, 2.13, 2.17](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Open in JetBrains IDEs (IntelliJ, Rider, PyCharm, WebStorm, others) | Win | todo | tbd | [Win 1.90, 1.91](https://git-fork.com/releasenoteswin) |
| Open in Visual Studio (.sln) | Win only | todo | tbd | [Win 1.50, 2.14](https://git-fork.com/releasenoteswin) |
| Open in Xcode and Swift Package | Mac only | todo | tbd | [Mac 1.0.94, 2.17](https://git-fork.com/releasenotes) |
| Fork command-line tool (Win: sends commands to the running instance) | both | todo | tbd | [Win 1.38](https://git-fork.com/releasenoteswin), [Mac 1.0.37](https://git-fork.com/releasenotes) |

## Git Instance and Platform

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| Bundled git, updated with releases | both | todo | tbd | [Win 1.99](https://git-fork.com/releasenoteswin), [Mac 2.72](https://git-fork.com/releasenotes) |
| Switch between bundled and system git | both | todo | tbd | [Win 1.40](https://git-fork.com/releasenoteswin), [Mac release notes](https://git-fork.com/releasenotes) |
| Choose git instance by environment variable (%forkgitinstance%) | Win only | todo | tbd | [Win 1.39](https://git-fork.com/releasenoteswin) |
| Repositories in unsafe locations (safe.directory) | Win | todo | tbd | [Win 1.74](https://git-fork.com/releasenoteswin) |
| Repositories on WSL file system, separate WSL build | Win only | todo | tbd | [TrackerWin #701](https://github.com/fork-dev/TrackerWin/issues/701) |
| SHA-256 repositories | Mac only | todo | tbd | [Mac 2.73](https://git-fork.com/releasenotes), [TrackerWin #2725](https://github.com/fork-dev/TrackerWin/issues/2725) |
| Automatic updates | both | todo | tbd | [TrackerWin #2868](https://github.com/fork-dev/TrackerWin/issues/2868), [Mac 1.0.93](https://git-fork.com/releasenotes) |
| Stable and develop update channels | Mac | todo | tbd | [Mac 1.0.93](https://git-fork.com/releasenotes) |

## AI Features

| Feature | Platforms | Status | Pargit milestone | Source |
| --- | --- | --- | --- | --- |
| AI commit messages with Claude Code | both | todo | tbd | [Win 2.14](https://git-fork.com/releasenoteswin), [Mac 2.59](https://git-fork.com/releasenotes) |
| AI branch code review with Claude Code | both | todo | tbd | [Win 2.14, 2.15](https://git-fork.com/releasenoteswin), [Mac 2.60](https://git-fork.com/releasenotes) |
| AI commit messages and review with Codex | Mac | todo | tbd | [Mac 2.64](https://git-fork.com/releasenotes) |
| AI commit messages with Cursor agent | Mac | todo | tbd | [Mac 2.70](https://git-fork.com/releasenotes) |
| AI commit messages through OpenAI API | Win | todo | tbd | [TrackerWin #2808](https://github.com/fork-dev/TrackerWin/issues/2808) |
| Edit default AI agent prompts in preferences | Mac | todo | tbd | [Mac 2.64](https://git-fork.com/releasenotes) |
| AI review of SHA ranges | Mac | todo | tbd | [Mac 2.61](https://git-fork.com/releasenotes) |

## Unconfirmed

These features are likely present but no source confirmed them, or a source confirmed only part.
Move a row into the main tables once confirmed.

| Feature | Platforms | What Was Checked |
| --- | --- | --- |
| Fixup action in interactive rebase | both | Home page and release notes name squash, reword, edit, drop, and amend, never fixup. |
| Drag and drop reordering inside the interactive rebase window | both | Home page says "reorder"; release notes confirm drag and drop only in the commit list (Win 2.11, Mac 2.55). |
| Dedicated word-diff display mode | both | Only inline word and token highlighting found (Win 1.36, 2.20). |
| `git rebase --onto` with a chosen upstream | both | Rebase on branch, commit, or tag confirmed; three-argument onto not found. |
| Hook management UI (list, enable, edit hooks) | both | Release notes cover skipping hooks and hook output only. |
| Topological order and first-parent view on Windows | Win | Present in Mac notes; not found in Windows notes or tracker search. |
| Sign-off on Windows | Win | Not found in Windows notes or tracker search. |
| Multiple windows on Windows | Win | Not found; requests for single-instance mode (TrackerWin #1092) suggest behavior differs. |
| Codex and Cursor agents on Windows | Win | Maintainer says Codex does not work yet on Windows (TrackerWin #2808). |
| Multiple accounts per service on Windows | Win | Not found in Windows notes. |
| Pull request and issue lists on Mac | Mac | Mac notes mention "Reworked Pull Requests" (1.0.90) without detail. |
| GPG signing UI on Windows | Win | Maintainer says no UI on Windows (TrackerWin #1833); listed as Mac only above. |
| Azure DevOps account sign-in | both | Only PR creation for Azure DevOps confirmed; account support is an open request (TrackerWin #1470, #2519). |
| Beta update channel on Windows | Win | Install folder holds a `.betaId` file, but no public source describes a channel choice. |

## Ideas Beyond Fork

Frequent open requests on the Fork trackers that Fork has not shipped.
The one count given is GitHub reactions on 2026-12-21.

| Idea | Request | Status | Pargit milestone |
| --- | --- | --- | --- |
| Linux build | [Tracker #153](https://github.com/fork-dev/Tracker/issues/153) (594 reactions) | idea | tbd |
| Rebindable keyboard shortcuts | [TrackerWin #900](https://github.com/fork-dev/TrackerWin/issues/900), [Tracker #62](https://github.com/fork-dev/Tracker/issues/62) | idea | tbd |
| Choose the UI font family, the code font family on Windows (Mac has it, see above), and ligatures | [TrackerWin #480](https://github.com/fork-dev/TrackerWin/issues/480), [Tracker #1955](https://github.com/fork-dev/Tracker/issues/1955) | idea | tbd |
| Show signature verification status for signed commits and tags | [TrackerWin #1577](https://github.com/fork-dev/TrackerWin/issues/1577), [Tracker #18](https://github.com/fork-dev/Tracker/issues/18) | idea | tbd |
| SSH key commit signing and signing setup UI on all platforms | [Tracker #1512](https://github.com/fork-dev/Tracker/issues/1512), [TrackerWin #7](https://github.com/fork-dev/TrackerWin/issues/7) | idea | tbd |
| Undo discard (move discarded files to the recycle bin) | [TrackerWin #657](https://github.com/fork-dev/TrackerWin/issues/657) | idea | tbd |
| Separate git identity per workspace | [TrackerWin #1073](https://github.com/fork-dev/TrackerWin/issues/1073), [Tracker #1903](https://github.com/fork-dev/Tracker/issues/1903) | idea | tbd |
| Conventional commits helper in the commit form | [TrackerWin #1150](https://github.com/fork-dev/TrackerWin/issues/1150), [Tracker #714](https://github.com/fork-dev/Tracker/issues/714) | idea | tbd |
| Custom or local LLM providers (Ollama, OpenAI-compatible URL) for commit messages | [Tracker #2430](https://github.com/fork-dev/Tracker/issues/2430), [TrackerWin #2808](https://github.com/fork-dev/TrackerWin/issues/2808) | idea | tbd |
| Windows Explorer shell integration | [TrackerWin #89](https://github.com/fork-dev/TrackerWin/issues/89) | idea | tbd |

## Sources

- https://git-fork.com/
- https://git-fork.com/releasenoteswin
- https://git-fork.com/releasenotes
- https://fork.dev/blog
- https://fork.dev/blog/posts/collapsible-graph/
- https://fork.dev/blog/posts/forkwin-1.48/
- https://fork.dev/blog/posts/quick-launch/
- https://fork.dev/blog/posts/forkwin-1.38/
- https://github.com/fork-dev/TrackerWin
- https://github.com/fork-dev/Tracker
- https://github.com/fork-dev/TrackerWin/issues/7
- https://github.com/fork-dev/TrackerWin/issues/65
- https://github.com/fork-dev/TrackerWin/issues/89
- https://github.com/fork-dev/TrackerWin/issues/333
- https://github.com/fork-dev/TrackerWin/issues/480
- https://github.com/fork-dev/TrackerWin/issues/657
- https://github.com/fork-dev/TrackerWin/issues/701
- https://github.com/fork-dev/TrackerWin/issues/900
- https://github.com/fork-dev/TrackerWin/issues/984
- https://github.com/fork-dev/TrackerWin/issues/1073
- https://github.com/fork-dev/TrackerWin/issues/1092
- https://github.com/fork-dev/TrackerWin/issues/1150
- https://github.com/fork-dev/TrackerWin/issues/1432
- https://github.com/fork-dev/TrackerWin/issues/1470
- https://github.com/fork-dev/TrackerWin/issues/1577
- https://github.com/fork-dev/TrackerWin/issues/1833
- https://github.com/fork-dev/TrackerWin/issues/2019
- https://github.com/fork-dev/TrackerWin/issues/2519
- https://github.com/fork-dev/TrackerWin/issues/2614
- https://github.com/fork-dev/TrackerWin/issues/2658
- https://github.com/fork-dev/TrackerWin/issues/2725
- https://github.com/fork-dev/TrackerWin/issues/2808
- https://github.com/fork-dev/TrackerWin/issues/2865
- https://github.com/fork-dev/TrackerWin/issues/2868
- https://github.com/fork-dev/Tracker/issues/18
- https://github.com/fork-dev/Tracker/issues/62
- https://github.com/fork-dev/Tracker/issues/153
- https://github.com/fork-dev/Tracker/issues/309
- https://github.com/fork-dev/Tracker/issues/714
- https://github.com/fork-dev/Tracker/issues/1178
- https://github.com/fork-dev/Tracker/issues/1512
- https://github.com/fork-dev/Tracker/issues/1903
- https://github.com/fork-dev/Tracker/issues/1955
- https://github.com/fork-dev/Tracker/issues/2430
