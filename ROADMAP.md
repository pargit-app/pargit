# Pargit Roadmap

This file holds plans and current status.
Update it whenever work starts, finishes, or a plan changes.
Milestones after 1 are a draft; their order and scope will be confirmed with the user.

## Current Status

As of 2026-12-27: foundational decisions are accepted (ADRs 0001-0008).
The repository is public at https://github.com/pargit-app/pargit,
with squash-only merges and CI passing on Windows and Linux,
and a ruleset on `main` that routes every change through a PR and the merge queue.
Milestone 1, the GPUI spike, has started: its two open questions are decided (ADR 0001).
grit, a Rust git library from GitButler, was reviewed and is being watched (ADR 0002).
Nothing on `main` had been reviewed, so on 2026-12-27 `main` was reset to an empty root commit
and its history replayed as reviewed PRs, #7 to #18.
The old history is kept on the `backup/main-before-replay` branch.

Findings from the first CI runs, 2026-12-21:

- GitHub now restricts `pull_request_target` on public repositories by default, so the PR title check runs on `pull_request` (PR #2).
- macOS arm64 runners are capacity-constrained; one job queued 15 minutes and was cancelled by GitHub.
  macOS moved out of the PR gate (ADR 0008).
- release-plz runs green but has opened no release PR yet, because `main` has only `chore` and `ci` commits.
  Its configuration gets its real test with the first `feat` or `fix`.

## Pending User Actions

- [x] Create the `pargit-app` GitHub organization (ADR 0006) and the public `pargit` repository.
- [x] Repository merge settings (ADR 0003): squash merge only, PR title and description as the default commit message, auto-delete head branches.
- [x] Ruleset on `main` (ADR 0003): require a PR (squash only, zero approvals while there is one maintainer), the `CI OK` and `Conventional PR title` checks, and the merge queue; block force pushes and deletion.
- [ ] Raise the ruleset's approval count when a second maintainer joins.
- [ ] Create a GitHub App or fine-grained token for release-plz and store it as the `RELEASE_PLZ_TOKEN` secret (ADR 0004).
  Until then the workflow falls back to `GITHUB_TOKEN`, and the release PR will not trigger CI.
  Opening that PR with `GITHUB_TOKEN` also needs "Allow GitHub Actions to create and approve pull requests" turned on in the repository's Actions settings (off as of 2026-12-27).
- [x] Install dev tools locally: lefthook, typos, cargo-nextest, git-cliff, actionlint (`CONTRIBUTING.md`).
- [x] Add the benchmark account to the Windows "Performance Log Users" group, so that PresentMon can run without elevation (ADR 0001, decision 6).
  Run `whoami` in a normal PowerShell to get the account's name.
  Then, in an administrator PowerShell, run `Add-LocalGroupMember -SID S-1-5-32-559 -Member "<that name>"`, and sign out and back in.
  The SID names the group on any Windows language, and an elevated shell may run as a different account than the benchmark one.
- [x] Review the diff of zed-industries/gpui#1212, the fix for the missed refreshes, and tick its self-review box, which the agent left for you.
  Then answer the GPUI maintainers on it (done 2026-12-29).
  GPUI's [contributing guide](https://github.com/zed-industries/gpui/blob/main/CONTRIBUTING.md) lets an agent write the code, open the PR and push fixes until CI passes, but not hold the conversation with reviewers.

- [ ] Run the diff bench at the desk, with the screen on and unlocked, so that its scroll can send wheel input:
  `target\release\pargit-bench --repo <rust-lang/rust clone> --pargit target\release\pargit.exe --presentmon <PresentMon-2.6.1-x64.exe> --only pargit --diff f53c07b3ffd`,
  then again with `--diff 3b93df83b2b` and a different `--out`.
  While the user was away, an Explorer window covered the screen and stopped the scroll (ADR 0001, Results So Far).

## Milestone 0: Foundations

- [x] Foundational decisions recorded as ADRs 0001-0007
- [x] Cargo workspace: `pargit-git`, `pargit-core`, `pargit-ui`, `pargit`
- [x] Pinned toolchain, rustfmt, clippy lints, rust-lld, dev profile
- [x] lefthook hooks, typos config
- [x] CI workflow (Windows, macOS, Linux), PR-title lint, release-plz workflow, git-cliff config, seeded `CHANGELOG.md`
- [x] `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, this roadmap
- [x] Fork parity checklist (`docs/parity/fork.md`)
- [x] First commit and push to GitHub, then verify CI and the PR-title check run
- [x] macOS CI nightly and on demand, with a `nightly-failure` issue on failure (ADR 0008)
- [x] Verify the first nightly macOS run and the `ci:macos` label trigger
  (label on PR #3; nightly runs from 2026-12-22, one runner-capacity failure on 2026-12-23 that opened issue #5).
  The workflow does not close the `nightly-failure` issue after a passing run, so #5 stays open until someone closes it.
- [ ] Verify the release-plz configuration on the first release PR.
  Before it, dry-run release-plz and check two cases the configuration may miss:
  a user-facing change that touches only the root `Cargo.toml`, `Cargo.lock` or `vendor/`, which belong to no package,
  and the untagged, unpublished library crates, whose previous version release-plz may not find.
- [ ] `cargo-deny` license and advisory check in CI (ADR 0005)

## Milestone 1: GPUI Spike (Gate for ADR 0001)

Decided on 2026-12-27 (ADR 0001):
five crates of GPUI Kit are vendored under `vendor/gpui-kit` and synced by `scripts/sync-gpui-kit.sh`,
and scroll smoothness is measured by Pargit's own frame timing and by PresentMon against Fork, during the same scripted scroll.
The commit graph comes next, on rust-lang/rust (358k commits): all refs and stashes, date order,
rows streamed as gix walks the history, with a commit-graph file written first when the repository has none.
The walk and the lane layout are production code; the view is a bare spike (ADR 0001, decision 6).

- [x] Add GPUI `main` at a pinned rev with one `[patch.crates-io]` block; vendor GPUI Kit and build it against that rev
- [x] Duplicate-crate check (`cargo tree -d`) in CI, limited to GPUI crates
- [x] Run GPUI Kit's tests on GPUI `main`, ported at sync time, with `scripts/test-gpui-kit.sh` and the `GPUI Kit` workflow (ADR 0011).
  4,479 tests run; they found that Kit gave AccessKit every item's position in its set one place early, now fixed
- [x] Fix the 56 Kit tests that `scripts/test-gpui-kit.sh` skipped (counted as 57 before).
  All failed for differences in how GPUI 0.3.0 and `main` test and draw, none for a bug in Kit (ADR 0011); 4,535 tests run
- [ ] Weekly GPUI rev bump workflow (build and test on Windows, PR with release-note fragments)
- [ ] Render the commit graph of rust-lang/rust (358k commits; 100k is the floor) through gix, in these PRs:
  - [x] `pargit-git`: write a commit-graph file if missing, then stream commits from all refs and stashes in date order (#21)
  - [x] `pargit-git`: clear the repository variables a git hook sets (`git rev-parse --local-env-vars`) before `ensure_commit_graph` starts git,
    since its `--git-dir` replaces only `GIT_DIR` (from the review of #37; #40)
  - [x] `pargit-core`: lay out graph lanes as commits arrive (#22)
  - [x] `pargit-core`: keep each first parent in its commit's lane, so the main line stays in lane 0 (#25)
  - [x] `pargit-core`: hand the layout to the view in parts from a background thread, and format dates and hashes (#27)
  - [x] `pargit-ui`: show the graph in a virtualized list (#26)
  - [x] `pargit-ui`: loading, empty and error states, and how long subjects end (from the review of #26); designs chosen in `docs/proposals/graph-states.md` (#47)
    - [x] "No commits yet" for a repository without commits, and a failure: before any row, centered with Try Again; after some rows, in a banner above them
    - [x] Placeholder rows with a shimmer while the first rows load, a note while git writes a commit-graph file, and the count while the rest loads;
      the rows stay still with the system's animations off, which GPUI Kit reads into GPUI's reduced-motion flag
    - [x] A fade over the end of a subject too long for its column, with the whole subject in a tooltip
- [ ] Render a large syntax-highlighted diff: rust-lang/rust commit `f53c07b3ffd`, with `3b93df83b2b` as the stress case,
  in GPUI Kit's diff component with tree-sitter (ADR 0001, decision 6; `docs/proposals/diff-view.md`), in these PRs:
  - [x] Proposal and mockups, with the user's choices
  - [x] `pargit-git`: a commit's diff against its first parent as unified patches, with a context size, the entire file, and whitespace ignored (#43)
  - [x] `pargit-git`: name the enclosing Rust item after `@@` for files that `.gitattributes` gives `diff=rust`, as rust-lang/rust's `*.rs` does.
    Git's built-in patterns are GPL-2.0 (`userdiff.c`), so Pargit writes its own rules,
    and tests compare its headers with those git writes for the same files (the user, 2026-12-30).
    The patch of rust-lang/rust's f53c07b3ffd is now the same as git's
  - [x] `pargit-git`: the other built-in diff drivers of git 2.98.0, and patterns that config sets with `diff.<driver>.xfuncname` or `funcname`.
    Pargit's own patterns, written in a clean room from `function_name/drivers.md`, run on the `regex` crate (ADR 0010).
    Git 2.98.0's patterns are the same as 2.56.1's, which the tests and random lines were checked against;
    the random lines also gave git 2.43's names on Linux for the drivers it has in their current form
  - [x] `pargit-git`: a diff's patch rebuilds the commit when applied with `git apply`, and its hunks may differ from git's for speed (ADR 0009).
    They differ only on huge, repetitive files, such as the generated file of rust-lang/rust's 3b93df83b2b
  - [x] `pargit-git`: quote unusual paths in patch headers as git does, and leave the bytes from 0x80 up as they are when `core.quotePath` is false.
    A path that is not UTF-8 keeps its octal escapes even then, since a patch is a `String`
  - [x] `pargit-git`: end a `---` or `+++` path that has a space with a tab, as git does
  - [x] `pargit-core`: the diff view's model: the files with their line counts, the selected file, the options, prepared on a background thread (#44)
  - [x] `pargit-ui`: the diff pane under the graph: the file list, GPUI Kit's diff with tree-sitter, and the header's icons,
    with a click on a commit or `--commit <revision>` to open one (#45)
  - [x] `pargit-ui`: the diff's colors, the layout mockups' palette on Pargit's background, with the lighter comment gray `#9399a5` (`docs/proposals/diff-colors.md`, #47; #48);
    the bench counts the diff as colored by these token colors, so a new palette changes them in `pargit-bench/src/rows.rs` too
  - [x] `pargit-ui`: a divider to resize the graph and the diff pane, which split the window 40 to 60 at first: a 1 px line (`docs/proposals/pane-divider.md`, #47; #49)
  - [ ] GPUI Kit's diff: some lines draw function definitions and types as plain text.
    On `f53c07b3ffd`'s `avx512bf16.rs`, line 40 colors its keywords but not `_mm_cvtne2ps_pbh` or `__m128`, while the next line colors its calls.
    The Kit's `SyntaxHighlighter::styles` gives the same hunk text `function` and `type` captures, so the loss is in how the diff splits or paints them
  - [ ] `pargit-ui`: grammars for languages other than Rust, the only one the spike builds in, with their effect on build time and binary size
  - [ ] `pargit-bench`: time to the first screen of the diff, its scroll smoothness, and memory with it open, against Fork where it applies
    - [x] `--diff <revision>`: time to the first screen of the diff and to its syntax colors (#46; ADR 0001, Results So Far)
    - [ ] Memory with the diff open and the scroll through it, from a run at the desk (Pending User Actions)
    - [ ] Fork's side, timed with the commit opened by hand, since Fork's command line cannot open a commit
  - [x] GPUI Kit's diff: show each hunk's syntax colors as soon as they are ready, starting from the top of the viewport.
    On `3b93df83b2b` the colors come 25 to 36 ms after the text in each launch, instead of 1.3 s (ADR 0001, Results So Far)
  - [x] GPUI Kit's diff: split a side of a hunk over 64 KB into parts that are highlighted on their own (the user, 2026-12-31).
    A hunk of `3b93df83b2b` holds 1.6 MB of source and took 720 ms to highlight when scrolled to;
    its parts now take at most 31 ms each.
    Reading the text from a string instead of the Kit's rope saved nothing: tree-sitter took 365 ms either way,
    slowed by the error recovery after the hunk's first line, which starts inside an expression
  - [x] `pargit-ui`: the diff pane's empty and error states; designs chosen in `docs/proposals/diff-pane-states.md`
- [ ] Measure against Fork on the same repository (ADR 0001, decision 6), with `crates/pargit-bench`:
  warm startup, time to the first screen of graph rows and to the whole history, idle memory,
  and scroll smoothness at the display's native rate (bar: missed refreshes and p99 frame time no worse than Fork, and the p99 frame misses no refresh)
  - [x] First full run: Pargit ahead of Fork on startup, memory and scroll, but its p99 frame misses a refresh (ADR 0001, Results So Far)
  - [x] Time to the whole history: Pargit 1.2 s ahead of Fork, though it walks for 3 s after its first rows (ADR 0001, Results So Far)
  - [x] Read commits on several threads: the whole history at 1.46 s instead of 3.65 s (#35)
  - [x] Win back the 40 ms that #35 added to the first rows: about 25 ms of it back, with one reader until the first rows are drawn (#36)
  - Deferred, and not blocking this milestone: speed up the start of the date-order walk in gix,
    which counts children down to the oldest starting ref before it gives the first commit
    (about 200 ms of the time to the first rows on rust-lang/rust, ADR 0001, Results So Far).
    The user judged the margin too small to fix now (2026-12-29), and the complete git in Rust (Long-Term Tracks) will have its own walk.
  - [x] Pargit's own frame timing, behind the opt-in `frame-timing` feature
  - [ ] Find and fix the frames that miss a refresh during the scroll:
    GPUI's swap chains make DWM blend opaque windows into the desktop on every frame, and GPUI's frames likely wait behind that work on the GPU (ADR 0001, Results So Far).
    The fix is open upstream as zed-industries/gpui#1212, posted with the user's approval of its text (2026-12-28).
    In builds alternated in one session on the benchmark laptop, it cut the refreshes Pargit's scroll missed about fivefold;
    the gain needs a hardware overlay plane, which depends on the GPU and driver.
    Take it with the first GPUI rev bump after it merges.
- [ ] Measure incremental build time after a UI edit, and the speed of a headless GPUI test
- [ ] Write the results into ADR 0001 and present a go or no-go to the user

## Later Milestones (Draft)

These need user confirmation of order and scope.
UI design work (layout, theme, navigation) comes to the user as proposals with mockups.

- **Read-only repository browser:** open repositories, tabs, commit graph, commit details, diffs, blame, file history.
- **Working copy:** status, staging hunks and lines, commit, amend, discard, stash.
- **Branches and remotes:** checkout, create, merge, fetch, pull, push, tags.
- **History rewriting:** interactive rebase, cherry-pick, revert, conflict resolution.
- **Packaging and distribution:** its own ADR (installer, code signing, auto-update, bundled git).
  Release pipeline builds binaries for all platforms.
- **Full Fork parity:** work through `docs/parity/fork.md`.

Ideas the user noted for later, not scheduled:

- **Typed context size:** holding the diff's fewer- or more-lines button for about a second opens a tooltip
  that shows the number of context lines and lets the user type a new one (the user, 2026-12-29).

## Long-Term Tracks

- **A complete git in Rust.** The user's goal, after the pressing work: a git reimplementation that is 100% compatible, passes git's own test suite, works as a drop-in replacement, and improves performance and memory everywhere.
  Needs its own proposal first (see ADR 0002, "Long-Term Goal").
  Not scheduled.
