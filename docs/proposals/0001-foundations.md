# Proposal 0001: Foundational Decisions

- Status: accepted on 2026-12-21
- Date: 2026-12-21
- Outcome: each accepted choice is recorded as an ADR in `docs/decisions/`

## Outcome

| Decision | Choice | ADR |
|---|---|---|
| 1. UI stack | A, GPUI. Amended: track GPUI `main` at a pinned rev and maintain a GPUI Kit fork, instead of crates.io releases | [0001](../decisions/0001-ui-stack-gpui.md) |
| 2. Git backend | D, hybrid. The user asked to weigh contributing to gix for a pure-Rust backend; research showed upstream is not accepting outside features, so hybrid stands. A complete git in Rust is a long-term track | [0002](../decisions/0002-git-backend-hybrid.md) |
| 3. Branching | A, trunk-based, squash merge, merge queue | [0003](../decisions/0003-branching-and-merge.md) |
| 4. Changelog | B, release-plz + git-cliff | [0004](../decisions/0004-changelog-and-release.md) |
| 5. License | A, MIT OR Apache-2.0 (no monetization planned) | [0005](../decisions/0005-license.md) |
| 6. Hosting | A, free public GitHub organization `pargit-app` | [0006](../decisions/0006-hosting.md) |
| 7. Testing | A, layered hooks with lefthook | [0007](../decisions/0007-testing-and-iteration-speed.md) |

The rest of this document is kept as written when the choices were presented.

Pargit is a Windows-first, cross-platform git GUI meant to replace Fork: full feature parity, lighter, faster. The name plays on the Hebrew פרגית (pargit, a chicken), with "git" built in. This proposal covers the seven decisions that must be settled before any code exists. Each section lists options, a recommendation, and the reasoning.

Answer format: `1A 2D 3A 4B 5A 6A 7A` plus any objections.

## Cross-Cutting Requirement: Testability and Speed

Added by the user on 2026-12-21. Everything must be testable, UI behavior included, without slowing iteration: pre-commit checks stay quick, development builds stay quick, and the release pipeline stays reasonably short. This requirement feeds into decision 1 (how testable and fast each stack is) and is the subject of decision 7.

## 1. UI Stack

What a Fork replacement demands from the UI layer: a virtualized commit graph that scrolls smoothly over 100k+ commits, diff and blame views with syntax highlighting over large files, fast cold start and low idle memory, and correct Windows behavior (DirectWrite text, IME, per-monitor DPI, snap layouts).

| | Option | Pros | Cons |
|---|---|---|---|
| A | **Rust + GPUI** (+ gpui-component) | Built for Zed, which has the same hard parts (huge lists, diffs, tree-sitter highlighting). GPU rendering with DirectX 11 + DirectWrite on Windows, and Zed ships there. On 2026-12-09 GPUI moved to its own repo (Apache-2.0) with a fresh crates.io release, which removes the old need to pin git revisions. gpui-component adds tables, trees, virtual lists, docks. | Pre-1.0, expect API churn. Thin docs; you learn by reading Zed's source. Screen-reader accessibility lags. Roadmap follows Zed's needs. |
| B | Rust + Iced | Elm architecture keeps state management clean. wgpu renderer, active project, COSMIC desktop uses it. | Rich text, large text views, and IME are weaker. Graph and diff views need custom widgets. Less proven for dense pro-tool UIs. |
| C | Rust + Slint | Stable 1.x API, declarative DSL with live preview, good accessibility, Fluent style, small footprint. | Custom high-performance views (graph canvas, diff) fight the DSL. Licensing is GPLv3, royalty-free with attribution, or paid. |
| D | Tauri 2 (Rust core + web UI) | Fastest path to a polished UI, huge ecosystem (CodeMirror/Monaco for diffs), easy theming. GitButler uses it. | WebView2 adds roughly 100 MB+ and extra processes, which works against "lighter than Fork". IPC cost on large logs. Two languages. |
| E | Rust + egui | Simplest to start, immediate mode. | Looks like a dev tool, layout limits for complex UIs. Not a fit for a polished Fork replacement. |
| F | C# + Avalonia | Mature, great tooling. Fork on Windows is WPF, so the feel is proven. | .NET runtime memory and startup. SourceGit already occupies this exact niche (open-source Avalonia git client). Not Rust. |

**Testability and iteration speed per stack.** GPUI ships a headless test harness (`#[gpui::test]`, test and visual test contexts that simulate keystrokes and clicks on a deterministic executor, with optional randomized iterations); Zed tests most of its UI this way, without opening windows. Slint has a testing backend, Iced has a younger headless test crate, and egui has egui_kittest. Tauri and Avalonia iterate fastest on UI (web hot module reload, XAML hot reload) and have mature UI test tools (Playwright/WebDriver, Avalonia.Headless). The cost of every Rust option is compile time: no hot reload, and GPUI is a large dependency, so clean builds take minutes. Incremental builds stay short only if the workspace is split well (see decision 7).

**Recommendation: A (GPUI)**, with a gate. Milestone 1 is a spike on Windows: render a 100k-commit graph and a large syntax-highlighted diff, then measure startup, memory, scroll smoothness, incremental build time after a UI edit, and the speed of a headless UI test, all against Fork on the same repo where it applies. If GPUI misses, we revisit B or C before writing real features. Your instinct is sound on performance; the real risks are API churn, accessibility, and compile time, and the spike exposes all three cheaply.

## 2. Git Backend

| | Option | Pros | Cons |
|---|---|---|---|
| A | Shell out to the git CLI | Full fidelity: hooks, Git Credential Manager, `~/.ssh/config`, LFS, commit signing, worktrees, sparse checkout all behave exactly as in the terminal. Fork mostly works this way. | Process spawn on Windows costs tens of ms per call. Parsing porcelain output. Naive graph/status in big repos is slow. |
| B | git2 (libgit2) | Mature, broad API, in-process. | C dependency. Lags git: no hooks, SSH via libssh2 ignores `~/.ssh/config`, credential helpers need manual wiring, no partial clone. |
| C | gix (gitoxide) | Pure Rust, fast and parallel reads (revwalk, status, diff, blame), no C toolchain. | Write side incomplete, push support unclear from current docs, 0.x API churn. |
| D | **Hybrid** | gix for reads (history graph, refs, status, diffs, blame) plus a file watcher. git CLI for writes and network (commit, merge, rebase, cherry-pick, stash, fetch, pull, push, LFS), so hooks, credentials, and signing match the terminal. | Two code paths to test. Needs a git install (use the system git; optionally bundle MinGit on Windows like Fork bundles git). |

**Recommendation: D**, behind an internal `GitBackend` trait so any single operation can move between gix and the CLI based on benchmarks. The trait also helps testing: UI and state tests run against a fake backend, and a shared integration suite runs every operation against real fixture repos through both paths to prove they agree.

## 3. Branching and Merge Strategy

| | Option | Pros | Cons |
|---|---|---|---|
| A | **Trunk-based + short-lived branches + PRs + squash merge + merge queue** | `main` stays green and linear. The merge queue tests each PR against the latest `main` and merges them one by one, which is exactly the "many contributors, merged one at a time" case. One squash commit per PR means one changelog entry per PR. Contributors can commit freely on their branch. | Commits inside a PR are collapsed (fine when PRs are small). Stacked PRs need extra tooling. |
| B | Trunk-based + rebase merge | Keeps every commit; finer `git bisect`. | Every commit must be conventional and buildable; more contributor friction; noisier changelog. |
| C | GitFlow (`develop`, `release/*`, `hotfix/*`) | Familiar; supports parallel release lines. | Built for scheduled multi-version releases. Long-lived branches multiply conflicts with many contributors. I would push back on this one. |
| D | GitHub flow with merge commits | Preserves branch topology (fitting for a graph-drawing app). | Noisier history; changelog from merge commits is less clean. |

**Recommendation: A.** CI lints the PR title as a Conventional Commit, the squash commit uses that title, branch protection requires green CI, and the merge queue serializes merges. Releases are tags on `main`; a `release/x.y` branch is cut only if a hotfix ever needs to skip unreleased work.

Caveat that drives decision 6: GitHub's merge queue is available only on organization-owned repos (public, or private with Enterprise Cloud), not on personal accounts. Without it, the fallback is "require branches to be up to date" plus auto-merge, which serializes merges but forces each PR to re-sync before merging.

## 4. Changelog and Release Automation

All options build on Conventional Commits, enforced through the PR title under squash merge.

| | Option | Pros | Cons |
|---|---|---|---|
| A | release-please | Mature, language-agnostic. A bot keeps a release PR open with the accumulated `CHANGELOG.md` and version bump; merging it tags and creates the GitHub Release. Handles Cargo workspaces. | Changelog format is barely customizable. |
| B | **release-plz + git-cliff** | Same release-PR model, Rust-native. git-cliff templates control the changelog fully: grouping, hidden types (chore/ci), PR links, contributor credits. One workspace-wide version via a version group. | Built around crates.io publishing (we turn publishing off). |
| C | Change fragments (knope or changie) | Each PR adds a small file describing the user-facing change; best user-facing notes, no `CHANGELOG.md` conflicts. | A manual step on every PR (CI can enforce it). |
| D | Commits + optional fragments (knope supports both) | Automatic developer changelog plus hand-written highlights. | More moving parts on day 0. |

**Recommendation: B.** The changelog is generated from commits with zero per-PR effort, and the git-cliff template doubles as the release-notes template (user-facing sections only: Features, Fixes, Performance). Before merging a release PR, a maintainer can add a short "Highlights" paragraph. If release notes later need more curation, we add fragments (option D) without changing anything else.

Packaging (installer, code signing, auto-update) gets its own ADR once a window runs. Candidates: cargo-dist, cargo-packager, WiX/MSIX. Windows signing matters for SmartScreen and has a recurring cost.

## 5. License

| | Option | Pros | Cons |
|---|---|---|---|
| A | **MIT OR Apache-2.0** | Rust ecosystem norm, lowest friction for contributors, reusable crates (for example the git layer). | Anyone may ship a closed fork or sell it. |
| B | GPL-3.0-or-later | Forks must stay open. Compatible with GPUI (Apache-2.0) and gix/git2. | Some companies avoid contributing; crates unusable in proprietary tools. |
| C | MPL-2.0 | File-level copyleft, middle ground. | Less familiar; partial protection only. |
| D | Source-available (for example FSL, as GitButler uses) or proprietary | Keeps a path to selling it (Fork is paid). | Fewer outside contributors. |

**Recommendation: A** if Pargit is a community open-source project; **D** if you might sell it. Decide now: relicensing later needs every contributor's consent. Question for you: do you intend to monetize Pargit?

## 6. Hosting

Your other project (rex) lives on your self-hosted Forgejo, so that is a real candidate here.

| | Option | Pros | Cons |
|---|---|---|---|
| A | **Free GitHub organization, public repo** | Merge queue available. Free GitHub-hosted Windows, macOS, and Linux runners for public repos, which the release pipeline needs. Outside contributors already have accounts. Room for more repos (website, winget manifests). | One more account object to manage. Org name needs checking. |
| B | Personal GitHub account | Simplest. | No merge queue; falls back as described in section 3. |
| C | Your Forgejo as primary, push-mirrored to GitHub | Full control; matches your existing setup. Forgejo Actions reads GitHub-style workflows. | No merge queue. Windows and macOS builds need runners you host. Outside contributors need accounts on your server. Release tooling targets GitHub first, so Forgejo support needs checking. |
| D | Private repo for now | Work in private until a first release. | Merge queue requires Enterprise Cloud for private org repos; Actions minutes are limited. |

**Recommendation: A.** Tell me the org name you want, or I can suggest some.

## 7. Testing and Iteration Speed

Proposed time budgets, which you can adjust:

| Stage | Budget | What runs |
|---|---|---|
| Pre-commit hook | under 5 s | Format check and typo check on staged files only. No compilation. |
| Pre-push hook | under 1 min with a warm cache | Clippy and tests for the crates that changed. |
| Incremental dev build | a few seconds after a UI edit | Measured in the GPUI spike. |
| PR CI | under 10 min with a warm cache | fmt, clippy, full test suite on Windows, macOS, Linux. |
| Release pipeline | under 30 min | Platforms build in parallel. |
| Nightly | no budget | Benchmarks, long randomized UI tests, visual snapshots. |

Test layers, which apply under every option below:

1. **Git layer**: integration tests against fixture repos generated by scripts at test time (fixed authors and dates, so results are deterministic), with snapshot assertions via `insta`. Every operation runs through both backend paths.
2. **App state**: all behavior (selection, staging, commands, undo) lives in a UI-free crate of view models, tested as plain Rust in milliseconds.
3. **UI behavior**: headless framework tests that simulate input against real views (the GPUI test harness under option 1A).
4. **Visual regression**: a few screenshot snapshots of key screens, added later, nightly on Windows.
5. **Performance**: benchmarks for graph layout, diff, and status on large fixture repos, so regressions show up as numbers.

Build-speed measures I would apply without needing a decision: a workspace split so a UI edit does not recompile the git layer; a thin binary crate; a dev profile that optimizes dependencies (compiled once, so the debug app runs smoothly) but not our own crates; `rust-lld` instead of MSVC `link.exe`; `cargo-nextest`; CI caching; thin LTO for releases. `CONTRIBUTING.md` will also suggest a Windows Dev Drive or Defender exclusions for `target/`, because real-time scanning slows Rust builds on Windows.

The decision is where checks run:

| | Option | Pros | Cons |
|---|---|---|---|
| A | **Layered**: fast pre-commit, fuller pre-push, everything in CI, slow suites nightly | Each stage fits its budget. Most failures surface locally before CI. | Hooks need installing (one command, documented). |
| B | CI only, no local hooks | Zero local friction. | Failures arrive minutes later, more red PRs, more merge queue churn. |
| C | Heavy pre-commit (clippy and tests on every commit) | Catches the most locally. | Slow commits push people to `--no-verify`, which defeats it. |

Hook manager: **lefthook** (one binary, runs checks in parallel, filters by staged files, works on Windows). The alternatives are pre-commit (needs Python) and cargo-husky (Rust-only, fewer features).

**Recommendation: A with lefthook.**

## What Happens After You Choose

1. `git init` with `main`, Cargo workspace scaffold (`pargit-git`, `pargit-core`, `pargit-ui`, `pargit` app binary), rustfmt/clippy config, pinned toolchain, lefthook config.
2. ADRs 0001-0007 recording each choice, plus `AGENTS.md` and `CLAUDE.md` pointing to them.
3. `CONTRIBUTING.md` (branching, commit and PR rules, local setup, time budgets), `ROADMAP.md`, and `docs/parity/fork.md`, a researched Fork feature checklist.
4. CI on Windows, macOS, Linux; PR-title lint; release pipeline; seeded `CHANGELOG.md`.
5. The GPUI spike. UI design decisions (layout, theme, navigation) come to you as separate proposals with mockups.
