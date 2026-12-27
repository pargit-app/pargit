# 0001: UI Stack Is Rust + GPUI, Tracking GPUI `main`

- Status: Accepted, gated by the milestone 1 spike
- Date: 2026-12-21
- Decided by: the user, in [proposal 0001](../proposals/0001-foundations.md), decision 1 and its follow-up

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
4. A scheduled workflow bumps the GPUI rev weekly. It builds and tests on Windows, fixes or flags breakage, and opens a PR that includes GPUI's release-note fragments for the range.
5. The Rust toolchain follows GPUI's pin (currently 1.100.x, in `rust-toolchain.toml`).
6. Gate: milestone 1 is a Windows spike. It renders a 100k-commit graph and a large syntax-highlighted diff, then measures startup, idle memory, scroll smoothness, incremental build time after a UI edit, and headless UI test speed, against Fork on the same repository where it applies. If GPUI misses, we revisit Iced or Slint before writing features.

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

- Where the GPUI Kit fork lives: vendored in this repository or a separate `pargit-app/gpui-kit` repository. Decided with the user at the start of milestone 1.
- Whether the Windows build uses `fxc.exe` or prebuilt shaders. Decided during the spike.
