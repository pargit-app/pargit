# 0011: GPUI Kit's Tests Run on GPUI `main`, Ported at Sync Time

- Status: Accepted
- Date: 2026-12-31
- Decided by: the user, 2026-12-31 (port all of Kit's tests, from four options; their own CI workflow outside the PR gate, from three)

## Context

Pargit vendors five crates of GPUI Kit and builds them on GPUI `main` (ADR 0001), and it edits Kit, as in the diff work of #60 and #61.
Upstream writes Kit's tests against GPUI 0.3.0's test harness, and `main` changed that harness:
`add_window_view` returns its window context by value instead of by reference,
`background_executor` became a method,
`TestApp` and `TestDispatcher` are gone,
and a window draws only when the test delivers a frame, where 0.3.0 drew each window as soon as an update made it dirty.
Kit's tests did not compile on `main`, with about 2,480 errors, so Pargit's edits to Kit were checked only by the bench and by hand.

## Decision

1. `scripts/port-gpui-kit-tests.sh` rewrites Kit's tests to build on `main`.
   The sync script runs it on every filtered tree, so a sync merges ported upstream tests with Pargit's ported tree and they do not conflict.
   It renames the calls whose names `main` still has with another meaning,
   points `TestApp` and `TestDispatcher` at shims,
   swaps Kit's `#[gpui_kit::test]`, whose expansion calls the 0.3.0 harness, for `#[gpui::test]`,
   and imports the shims into every module of a file that uses a test context, behind `cfg(test)` or the `test-support` feature.
2. The shims are in `vendor/gpui-kit/crates/base/src/gpui_main_compat.rs`, a file of Pargit's own that upstream does not have.
   A window context is leaked to give back 0.3.0's reference, and `run_until_parked` also delivers frames, up to 8, until no window asks for one.
3. The sync copies the three files outside the kept crates that Kit's tests read with `include_str!`,
   and drops the `runtime_shaders` feature that Kit's tests ask of GPUI's Apple crate, which `main` does not have.
4. `scripts/test-gpui-kit.sh` runs the tests in `target/kit`,
   with the `[patch.crates-io]` section of Pargit's `Cargo.toml` and with Pargit's `Cargo.lock` as the starting lockfile.
5. The `GPUI Kit` workflow runs that script on Windows: on a PR that changes vendored Kit, its scripts or GPUI's rev, nightly on main, and on demand.
   It is not a required check, and a nightly failure opens or updates a `nightly-failure` issue, as the macOS workflow does (ADR 0008).
6. A test that needs a difference between the harnesses that neither the shims nor the rewrites can bridge is edited in the vendored tree,
   with a `// Pargit:` comment that names the difference.
   The sync's three-way merge keeps the edit, as it keeps Pargit's other edits to Kit.

## Consequences

- All of Kit's tests that build on Windows run there, against none before.
- They found a bug in Pargit's Kit:
  `main`'s `aria_position_in_set` takes a position that counts from 1, where 0.3.0's counted from 0,
  so AccessKit reported every item of a list, tab bar, radio group, menu, carousel or stepper one place early, and the first item with no position.
  Seven call sites now pass positions from 1, which fixed 11 tests.
- A clean build of Kit's crates and the run took 4 min 20 s on a 20-thread desktop; a GitHub runner has 4 cores.
  An incremental run takes about a minute.
- 56 tests first failed on `main`, and were skipped until each was fixed.
  Every failure came from how GPUI `main` tests and draws, none from a bug in Kit:
  - `main` draws a window as it opens, which `skip_drawing` prevented in 0.3.0, so 11 table tests drew without a theme.
    The port script now loads the theme after `skip_drawing`.
  - Most of the others read what a frame drew right after an update, and 0.3.0 drew at the end of every update.
    They now draw first, with `draw_scheduled_frame`, `run_frame` or a draw of their own.
  - Tests that count the frames a window asks for cannot use the shim's `run_until_parked`, which delivers those frames.
  - `main` refreshes the whole window when the input changes from keyboard to mouse and when the pointer leaves the window,
    so the first mouse event and a window exit render cached views again, in the app as in tests.
  - `main` hovers what lies under the pointer before the test moves it, at (0, 0).
  - `main` keys an SVG painted from a file apart from the same SVG painted from bytes, so the gutter icon tests give their app an asset source.
  - `main`'s test window counts window moves, where 0.3.0's panicked, and `main`'s list gives a spliced row the list's uniform height, as GPUI Fast does.
  - Kit's motion reads time from the test clock, which does not move between frames, so a fade that starts at a draw lasts until the test moves the clock.
- A sync that brings tests using other 0.3.0 harness calls fails to build them until the shims or the rewrites cover those calls.
- Frames that `run_until_parked` delivers approximate 0.3.0's drawing,
  so a new upstream test that counts frames or reads what one frame draws may fail on `main` until it gets an edit as in decision 6.
- A run adds Kit's own dependencies to the copied lockfile, so it cannot use `--locked`,
  and a CI run, which starts without the copy, resolves them to their latest releases.
- `#[gpui_kit::test]` itself still expands to the 0.3.0 harness, so Pargit's own tests use `#[gpui::test]`,
  and Kit's test of that attribute tests `#[gpui::test]` once ported.

## Alternatives Considered

- Run only the tests of the Kit modules Pargit edits, starting with the diff's 38 errors, and turn the rest off.
  Lost to porting all, which the user chose; the set-position bug was outside every module Pargit had edited.
- Test Kit's diff through a test-only hook in Kit and tests in `pargit-ui`. Lost: it checks only what Pargit thinks to test, and Kit's own tests already exist.
- Keep checking with the bench and temporary logging. Lost: it catches slowdowns and misses wrong behavior.
- Run the Kit tests as a required CI job. Lost: their cold build exceeds the 10-minute PR budget of ADR 0007.
- Run them only by hand on syncs and GPUI bumps. Lost: easy to forget.

## Open Questions

None.
