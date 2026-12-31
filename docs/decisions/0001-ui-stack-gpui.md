# 0001: UI Stack Is Rust + GPUI, Tracking GPUI `main`

- Status: Accepted, gated by the milestone 1 spike
- Date: 2026-12-21
- Decided by: the user, in [proposal 0001](../proposals/0001-foundations.md), decision 1 and its follow-up;
  the graph view in decision 6 from [the graph view proposal](../proposals/graph-view.md) (2026-12-27),
  and the diff view in decision 6 from [the diff view proposal](../proposals/diff-view.md) (2026-12-29)

## Context

A Fork replacement needs a virtualized commit graph that scrolls smoothly over 100k+ commits, diff and blame views with syntax highlighting over large files, fast cold start, low idle memory, and correct Windows behavior (DirectWrite text, IME, per-monitor DPI, snap layouts). UI behavior must be testable without slowing iteration.

Facts as of 2026-12-21:

- GPUI moved out of the Zed monorepo into [zed-industries/gpui](https://github.com/zed-industries/gpui) under Apache-2.0 on 2026-12-09 ([Zed blog](https://zed.dev/blog/gpui-own-repository)), and `gpui` 0.3.0 was released on crates.io the same day.
- GPUI has no nightly or preview channel. Zed itself depends on GPUI `main` through a pinned git rev.
- GPUI is pre-1.0 and its `main` already contains unreleased breaking changes (`WindowBounds`, `BackgroundExecutor::timer`, crate renames). It receives several to dozens of commits a day.
- gpui-component was renamed GPUI Kit ([longbridge/gpui-kit](https://github.com/longbridge/gpui-kit)). It pins `gpui = "=0.3.0"` exactly and states that GPUI "is pinned exactly and upgraded only in minor releases" ([v1.0.0 notes](https://github.com/longbridge/gpui-component/releases/tag/v1.0.0)). It does not follow GPUI `main`.
- GPUI builds on stable Rust and pins `1.100.0`. Building from git on Windows compiles D3D11 shaders with `fxc.exe` from the Windows SDK, or uses prebuilt shaders through `GPUI_SHADERS_DIR`.
- GPUI ships a headless test harness (`#[gpui::test]`, simulated input on a deterministic executor), which Zed uses for most of its UI tests.

## Decision

1. Build the UI with Rust and GPUI.
2. Depend on GPUI `main`, pinned to one git rev, not on crates.io releases. The user prefers staying current over waiting for releases. All GPUI crates (`gpui`, `gpui_platform`, platform crates, `gpui_sum_tree`, and any other split crates) point at the same rev through a single `[patch.crates-io]` block, together with the patches GPUI's own README lists, so that only one copy of each GPUI type exists. CI fails when `cargo tree -d` lists a duplicated GPUI crate.
3. Use GPUI Kit through a fork that Pargit maintains, kept compiling against our GPUI rev.
   The fork is vendored in this repository under `vendor/gpui-kit` and left out of our formatting, typos and lints (decided by the user on 2026-12-27).
   A GPUI bump, the Kit fixes it needs and the app changes then land in one PR,
   so the weekly bump workflow stays inside one repository and one merge queue.
   The costs are a larger repository, upstream syncs through our own script,
   and extracting a patch before offering a fix upstream.
   A separate `pargit-app/gpui-kit` repository would need two PRs for every Kit breakage.
   Only the five crates Pargit builds are vendored (`kit`, `base`, `component`, `component-macros`, `assets`; about 20 MB of upstream's 35 MB), decided by the user on 2026-12-27.
   `scripts/sync-gpui-kit.sh` filters upstream to those crates and removes the `gpui-fast` dependencies that collide with GPUI `main`.
   It then three-way merges the result into `vendor/gpui-kit`, so our edits there survive a sync,
   with the filtered tree of the revision in `vendor/gpui-kit.upstream-rev` as the base.
   The user first chose `git subtree` for this merge.
   It was replaced the same day, because `git subtree` finds the base through its own commits, which our squash merges (ADR 0003) drop.
4. A scheduled workflow bumps the GPUI rev weekly. It builds and tests on Windows, fixes or flags breakage, and opens a PR that includes GPUI's release-note fragments for the range.
5. The Rust toolchain follows GPUI's pin (currently 1.100.x, in `rust-toolchain.toml`).
6. Gate: milestone 1 is a Windows spike. It renders a 100k-commit graph and a large syntax-highlighted diff, then measures startup, idle memory, scroll smoothness, incremental build time after a UI edit, and headless UI test speed, against Fork on the same repository where it applies. If GPUI misses, we revisit Iced or Slint before writing features.
   Scroll smoothness is measured two ways during the same scripted scroll of the commit graph (decided by the user on 2026-12-27).
   Pargit records its own frame times, which gives a repeatable number for tracking regressions.
   They come from GPUI's `profiler` feature, behind Pargit's opt-in `frame-timing` feature (decided by the user on 2026-12-28):
   the profiler adds work to every frame even while it records nothing, so shipped builds leave it out,
   and the comparison with Fork measures a build without it.
   PresentMon records when each frame reaches the screen for both Pargit and Fork, which gives the comparison with Fork.
   The user set how the comparison runs on 2026-12-27.
   Measurements run on the display's native refresh rate, 143 Hz on the benchmark laptop, about 7 ms per frame,
   with both apps on the same GPU, set in Windows' graphics settings.
   The scripted scroll sends a small mouse-wheel step on every refresh for several seconds,
   so that each app has a frame to show on every refresh,
   and only frames from the first input to shortly after the last count.
   Each step comes halfway between two refreshes, timed by the compositor's own clock: its last vertical blank and its exact refresh period.
   Steps timed by the display settings drifted against the refreshes, since those give the rate in whole hertz (143 for 143.98 Hz),
   and steps timed by `DwmFlush` slipped whenever the measured app's frame did;
   either way some refreshes got no step, and the app had nothing new to show for them.
   Both apps get identical input, though each scrolls its own distance per step.
   A frame misses a refresh when it reaches the screen more than one and a half refresh intervals after the frame before it.
   The pass bar is twofold.
   The share of frames that miss a refresh must be no worse than Fork's,
   and the p99 frame must not miss a refresh, with a p99 frame time no worse than Fork's.
   A 60 Hz bar (16.7 ms), the first proposal, would hide stutter that shows at 143 Hz,
   and a p99 strictly under one interval would fail every app, since frames shown on time vary around the interval.
   Startup is measured warm: each app is launched several times, the first launch is discarded, and the median is reported.
   A cold start needs a reboot or an elevated flush of the file cache, so the gate does not check the fast cold start that the context asks for.
   A Windows-only workspace binary, `crates/pargit-bench`, drives both apps the same way:
   it launches each on the benchmark repository, waits for its window, sends the scripted input,
   runs PresentMon, and writes a summary.
   It tells when the first rows show by the window's pixels, the same way for both apps (decided by the user on 2026-12-27):
   it captures the window every 10 ms, and the rows count as shown once 3% of the commit list's area differs from its background color.
   Fork offers no hook for its own rows, and a pixel rule needs no change to either app.
   It tells when the whole history has loaded by the app's CPU time, again the same way for both apps (decided by the user on 2026-12-28):
   after the first rows, it reads every 50 ms the CPU time of the app and of the processes it started, such as git,
   and the history counts as loaded at the start of the first second in which they used at most 2% of one core.
   Neither app says when its walk ends, and an app that has loaded everything sits idle until it gets input.
   Memory is read 10 s after that point, so that both apps hold the whole history.
   Startup is measured at each app's own window size.
   The bench then maximizes the window, and measures memory and the scroll maximized, so that both apps draw the same area (decided by the user on 2026-12-28).
   Fork's WPF window presents to two D3D9 swap chains at once, each with its own display intervals,
   so the bench scores each swap chain apart and reports the one that displayed the most frames.
   PresentMon does not say which window a swap chain draws, so the summary also lists every swap chain, and a wrong pick shows there.
   In the runs so far, Fork's other swap chain did worse on every number.
   On other platforms it builds to a stub, so that the workspace still builds and tests there.
   PresentMon reads ETW events, which needs administrator rights or the Performance Log Users group;
   the benchmark account joins the group, so that runs need no UAC prompt.
   The graph and the comparison use rust-lang/rust (decided by the user on 2026-12-27):
   358,438 commits and 181 refs as cloned that day, with a dense merge history.
   100k commits is the floor; the gate is judged on the whole history.
   The graph shows every local branch, remote branch, tag and stash, as Fork does,
   in date order: newest first, but never a parent above its children (`git log --date-order`).
   Fork offers topological order only as an option (`docs/parity/fork.md`).
   Rows stream in while gix walks the history, so the first screen does not wait for the whole walk.
   One thread walks the commit ids in date order, and up to 8 threads read the commits it finds, in batches of 256.
   On rust-lang/rust, reading the commits on the walk's own thread took 5.2 s, and the walk alone 1.1 s.
   Streaming in date order needs the generation numbers in git's commit-graph file,
   so when a repository has none, Pargit first writes one with `git commit-graph write --reachable` (ADR 0002 routes writes through the git CLI).
   It is the file `git gc` writes, and git and Fork read it too, so the benchmark clone gets it before either app is measured.
   The history walk (`pargit-git`) and the lane layout (`pargit-core`) are built as production code with tests.
   The view in `pargit-ui` is a bare spike: it draws lanes, commit subjects, authors, short commit hashes and dates,
   and leaves out ref labels, avatars, selection, a details pane and theming, which come later through a proposal.
   The user chose its design from mockups on 2026-12-27 (`docs/proposals/graph-view.md`):
   - A commit's first parent always stays in the commit's lane, and lanes waiting for the same commit meet at its dot.
     The main line of rust-lang/rust then stays in lane 0, where letting the first parent join a waiting lane left it in lane 0 for 13% of its commits.
     The cost is width: 371 lanes at the widest instead of 284, and 147 to 184 across a typical screen.
     No layout that draws every line can be much narrower, since each lane holds a parent that a commit above still waits for.
   - Each row's subject starts right after that row's own lanes, and the graph and subjects scroll sideways together.
     Author, commit hash and date are fixed columns on the right that do not scroll.
   - Lanes are 12 px wide in every repository, so on rust-lang/rust the subjects are reached by scrolling sideways.
     Narrowing lanes down to 5 px on wide histories was mocked up and turned down for consistency.
   - Lines are straight, and every commit dot is filled.
   Capping and clipping the graph column, scrolling the graph column on its own, and shortening long lines to stubs as gitk does were the other options.
   The large diff is rust-lang/rust commit `f53c07b3ffd` (16 files, 21,802 lines added and 18,456 removed),
   with `3b93df83b2b` (121,589 changed lines in one generated file) as the stress case.
   The user chose its design from mockups on 2026-12-29 (`docs/proposals/diff-view.md`):
   - It is GPUI Kit's read-only diff component, fed a unified patch that `pargit-git` writes with gix.
     Writing Pargit's own view was the other option; it could color whole files instead of only the lines in the patch.
   - tree-sitter colors the code: it highlighted a 3 MB Rust file in 0.5 s, where syntect took 5.5 s, at three to five times syntect's peak memory.
   - The diff sits beside a list of the commit's files, and switches between one column and side by side.
   - Icons at the right end of the file's header show fewer or more lines around each change, show the entire file, and hide whitespace changes.
     Each click on the context icons changes the context by one line.
     The layout switch joins its two icons in one bordered box, with the chosen one filled.

## Results So Far

The first full runs against Fork, on 2026-12-28, used rust-lang/rust, Fork 2.25.0, and the 143 Hz display of the benchmark laptop.
For memory and the scroll, the maximized windows showed 1920×1032 (Pargit) and 1920×1040 (Fork).
The latest run:

| App | Window | First rows | Private bytes | Working set | Missed refreshes | p50 frame | p99 frame |
|---|---|---|---|---|---|---|---|
| Pargit | 235 ms | 582 ms | 229 MB | 169 MB | 3.3% | 6.94 ms | 13.91 ms |
| Fork | 1686 ms | 2094 ms | 266 MB | 217 MB | 69.0% | 13.89 ms | 27.76 ms |

Pargit is ahead of Fork on every number, and it meets the bar's two comparisons with Fork.
It misses the third: its p99 frame comes one refresh late, and Fork's comes three late.
Fork shows a new frame on about every second refresh while it scrolls.
The two runs scored the same way differ by about a point for Pargit (2.4% and 3.3% missed) and seven for Fork (62% and 69%).
A later run that day, with the bench timing the whole history, has this:

| App | Window | First rows | Whole history |
|---|---|---|---|
| Pargit | 565 ms | 850 ms | 3710 ms |
| Fork | 3971 ms | 4280 ms | 4926 ms |

Pargit loads the whole history about 1.2 s before Fork, a far smaller lead than on the first rows.
Fork shows its first rows only once it has nearly finished: it settles 0.1 s to 1 s after them.
Pargit streams its rows and keeps walking for about 3 s after the first screen.
Both apps opened more than twice as slowly in this run as in the run above, on the same repository.
Fork's build did not change, so the cause is likely the machine's state at the time:
another agent session was building and measuring GPUI on the same machine that day.
The run above stays the reference for the window and the first rows.
This run's scroll matched the run above: 2.3% of refreshes missed for Pargit and 64% for Fork.

Reading the commits on several threads (#35) brought Pargit's whole history from 3.65 s to 1.46 s,
in builds before and after that alternated on an otherwise idle machine, 10 warm launches each.
The first rows came about 40 ms later, 315 ms after the window against 273 ms, in every launch;
the walk gives its first commits at the same time in both builds,
so the reader threads likely slow the UI's first frames.
The user chose to merge it and look into the 40 ms next (2026-12-28).
With one reader the first rows came at 267 ms, so the readers slow the first frames, likely because the CPU lowers every core's clock when many are busy.
The view now keeps the walk to one reader until it has drawn its first rows (#36, as the user chose),
which brought the first rows to about 290 ms over three alternating runs, with the whole history still at about 1.45 s.
Waiting three frames or 100 ms longer before using all readers made no difference that stood out from the noise between launches,
and cost 40 to 70 ms of the whole history.
If the view draws no frame, as when the window is minimized, the load uses all readers 1 s after its first part.
The rest of the whole history is the date-order walk in gix, about 1.1 s on its own, and the lane layout, about 0.3 s.

gix's date-order walk counts the children of every commit from its starting refs down to the oldest of them before it gives the first commit, as `git rev-list --date-order` does.
On rust-lang/rust the oldest are the release tags `0.1` to `0.3` from 2012.
On 2026-12-29, with a warm cache, the first commit came after 190 ms of a walk of the commit ids that took 425 ms in all (215 ms for `git rev-list --date-order --all -n 1`).
Both are less than the earlier 500 ms and 1.1 s; the cause of the difference was not looked into.
A throwaway build that started from only the newest refs, and so walked in the wrong order, drew the first rows 37 to 78 ms after its window,
against 243 to 314 ms for `main`, over 10 launches each, and the whole history about 90 ms sooner.
A fix would hold old starting refs back until the walk reaches their date, inside gix's walker.
The user judged the margin too small to fix now, and the complete git in Rust that ROADMAP.md plans will have its own walk.

Pargit's missed refreshes do not come from its CPU work (measured on 2026-12-28, on the 143.98 Hz display, whose refresh is 6.94 ms).
Its own frame timing puts the work from the vsync signal to the start of the present call at 1.5 ms (median) and 2.1 ms (p99),
and the present call itself at 0.1 ms (median) and 0.4 ms (p99).
PresentMon shows where the misses come from instead: dropped presents, frames that never reached the screen because the next present replaced them.
Presents land 4 to 6 ms before the next vertical blank, when the compositor takes the latest finished frame.
The shown frames finished rendering 1.6 ms (median) after their present, and the dropped ones 5.3 ms, past that vertical blank;
each dropped present leaves one refresh with nothing new.
Through the scroll, `nvidia-smi` logged the RTX 4070 between 240 and 810 MHz, never at full clock,
and the GPU time of a frame grows as the clock falls; the driver probably judges the load light.
A bare GPUI list of 358,438 plain text rows, with no Pargit code, scrolled maximized by the same bench,
missed 1.6% to 2.9% of refreshes over three runs, in the range of Pargit's runs.
This points to GPUI on Windows together with the driver's clock policy; a run with the clock held high has not been tried yet.

A separate agent session then found a likelier cause in GPUI than the clock policy, and opened a fix upstream, zed-industries/gpui#1212 (2026-12-28).
GPUI gives every window's swap chain premultiplied alpha,
so the compositor (DWM) blends even an opaque window into the desktop on every frame.
DWM's GPU work took 2.5 ms per frame (median) and 6.3 ms (p99).
An instrumented build of the bare list, in that later session, timed GPUI's own frames on the GPU:
they took 0.5 ms (median) when shown and 1.1 ms when dropped,
and started 2.3 ms after their present when shown and 5.6 ms after it when dropped.
These figures do not line up with the 1.6 ms and 5.3 ms above, which PresentMon measured for Pargit in an earlier session,
but both show GPUI's own GPU work as a small part of the time from its present to the end of its frame.
The frames likely wait behind DWM's work, and the clock matters less than this section first said.
The fix presents opaque windows without alpha.
Where the GPU and driver offer a hardware overlay plane, DWM then shows the window on it instead of blending it;
without one, DWM composes the window as before.
Even with the fix, DWM composed the first 99 to 100 presents of each run before it moved the window onto the overlay plane,
and every dropped present fell in that stretch.
Builds before and after the fix, alternated in one session, missed these shares of refreshes:

- the bare list: 4.3% to 6.8% before and 0.9% to 2.3% after, in five runs each;
- Pargit on rust-lang/rust: 4.1% to 5.2% before and 0.9% to 1.1% after, in three runs each.

The runs before the fix missed more than the runs above, so the size of the gain varies between sessions.
Pargit gets the fix with the first GPUI rev bump after it merges.

The diff spike opens a commit's diff from `pargit <repository> --commit <revision>`,
and `pargit-bench --diff <revision>` times it (2026-12-30).
The bench counts the diff as shown once 3% of its code area differs from the background, as for the graph's rows.
It counts the code as colored once 0.2% of that area is light, saturated text,
leaving out the yellow and cyan fringes that ClearType's antialiasing puts on plain text.
Ranges over three warm launches each on rust-lang/rust, at Pargit's own window size:

| Commit | Window | First screen of diff | Syntax colors |
|---|---|---|---|
| `f53c07b3ffd` | 205-228 ms | 319-348 ms | 344-372 ms |
| `3b93df83b2b` (stress case) | about 215 ms | 427-433 ms | 1,723-1,776 ms |

On the stress case the colors come 1.3 s after the text,
because GPUI Kit's diff prepares the highlighting of every hunk of a file before it shows any of it.
Memory with the diff open and the scroll through the diff are not measured yet:
in these runs an Explorer window covered the screen, as it does while the user is away,
so the bench stopped before the scroll, which sends real wheel input.
Fork is not measured on the diff.
Its command line takes a repository's path, it registers no URL scheme,
and its binaries name no argument that opens a commit,
so its side has to be timed with the commit opened by hand.

These runs drew the diff in GPUI Kit's default colors.
With the palette chosen in `docs/proposals/diff-colors.md` (#48), the rule above missed the colors:
the function blue shares the fringes' hue, and the string green falls under its saturation,
so the bench now counts the pixels within 6 of a token color in each channel, and the code as colored once they cover 0.05% of the area.
They cover none of either commit's first-drawn screen, and 0.17% and 0.12% of the colored ones.
Three launches each with the new palette gave first screens at 280-331 ms and 424-451 ms, and colors at 304-333 ms and 1,678-1,722 ms.
On `f53c07b3ffd` that is 30 to 40 ms earlier than the table, which these runs cannot tell apart from run-to-run variation;
the gap between the text and its colors stayed under 50 ms on one commit and about 1.3 s on the other.

Since 2026-12-31 the Kit prepares a diff's colors one hunk at a time, starting from the hunk at the top of the viewport,
and paints the hunks it has prepared every 8 ms.
The stress case's file has 24 hunks: those on its first screen take under 1 ms each, and the largest takes 720 ms.
Three launches each, alternated with `main` in one session, gave these colors:

| Commit | First screen of diff | Colors before | Colors after |
|---|---|---|---|
| `f53c07b3ffd` | 314-323 ms | 315-347 ms | 314-323 ms |
| `3b93df83b2b` (stress case) | 416-486 ms | 1,670-1,689 ms | 441-522 ms |

The Kit also splits a side of a hunk over 64 KB into parts of about 64 KB, each starting at an unindented line after a blank line or a closing bracket,
and highlights each part on its own (2026-12-31).
The stress case's largest hunk then takes at most 31 ms per part to color when scrolled to, instead of 720 ms for the whole hunk,
and the file takes 0.98 s of highlighting in all instead of 1.27 s.
Parsed whole, the hunk lost colors after its first line, which starts inside an expression:
parts of 64 KB gave tree-sitter 274,000 captures against 222,000.

## Consequences

- We get GPUI fixes and features as they land, and we see breaking changes in small weekly steps.
- We carry two ongoing costs: a GPUI Kit fork to keep in sync with both GPUI `main` and upstream Kit, and weekly rev bumps that sometimes need code changes.
- Windows contributors need the Windows SDK (it comes with Visual Studio Build Tools, already needed for MSVC).
- Screen-reader accessibility in GPUI lags; we track it as a known gap.

## Alternatives Considered

- **crates.io releases plus a non-blocking CI job against GPUI `main`.** This was the recommendation: no Kit fork and early warning of breakage. The user chose to track `main` to stay current.
- **GPUI `main` without GPUI Kit.** No fork to sync, but we would build tables, trees, docks and inputs ourselves.
- **Iced.** Weaker rich text, large text views and IME.
- **Slint.** Custom graph and diff views fight its DSL; GPLv3 or paid license.
- **Tauri 2.** WebView2 adds roughly 100 MB and extra processes, against "lighter than Fork".
- **egui.** Looks like a developer tool.
- **C# + Avalonia.** .NET memory and startup; SourceGit already fills this niche.

## Open Questions

- Whether the Windows build uses `fxc.exe` or prebuilt shaders. Decided during the spike.
