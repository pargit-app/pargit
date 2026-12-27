# Pargit Roadmap

This file holds plans and current status. Update it whenever work starts, finishes, or a plan changes. Milestones after 1 are a draft; their order and scope will be confirmed with the user.

## Current Status

As of 2026-12-21: foundational decisions are accepted (ADRs 0001-0007). The repository is scaffolded locally but has no commits yet and no GitHub remote. Next is milestone 1, the GPUI spike.

## Pending User Actions

- [ ] Create the `pargit-app` GitHub organization (ADR 0006) and the public `pargit` repository.
- [ ] Repository settings (ADR 0003): squash merge only with "Pull request title and description" as default message, auto-delete head branches, and a ruleset on `main` requiring a PR, the `CI OK` and `Conventional PR title` checks, and the merge queue.
- [ ] Create a GitHub App or fine-grained token for release-plz and store it as the `RELEASE_PLZ_TOKEN` secret (ADR 0004).
  Until then, release-plz opens its release PR with `GITHUB_TOKEN`,
  which needs "Allow GitHub Actions to create and approve pull requests" turned on in the repository's Actions settings (off as of 2026-12-27).
- [ ] Install dev tools locally: lefthook, typos, cargo-nextest, optionally git-cliff (`CONTRIBUTING.md`).

## Milestone 0: Foundations

- [x] Foundational decisions recorded as ADRs 0001-0007
- [x] Cargo workspace: `pargit-git`, `pargit-core`, `pargit-ui`, `pargit`
- [x] Pinned toolchain, rustfmt, clippy lints, rust-lld, dev profile
- [x] lefthook hooks, typos config
- [x] CI workflow (Windows, macOS, Linux), PR-title lint, release-plz workflow, git-cliff config, seeded `CHANGELOG.md`
- [x] `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, this roadmap
- [x] Fork parity checklist (`docs/parity/fork.md`)
- [ ] First commit and push to GitHub, then verify CI and the PR-title check run
- [ ] Verify the release-plz configuration on the first release PR.
  Before it, dry-run release-plz and check two cases the configuration may miss:
  a user-facing change that touches only the root `Cargo.toml`, `Cargo.lock` or `vendor/`, which belong to no package,
  and the untagged, unpublished library crates, whose previous version release-plz may not find.
- [ ] `cargo-deny` license and advisory check in CI (ADR 0005)

## Milestone 1: GPUI Spike (Gate for ADR 0001)

Ask the user first: where the GPUI Kit fork lives (vendored or `pargit-app/gpui-kit`), and how the spike measures scroll smoothness.

- [ ] Add GPUI `main` at a pinned rev with one `[patch.crates-io]` block; fork GPUI Kit and build it against that rev
- [ ] Duplicate-crate check (`cargo tree -d`) in CI
- [ ] Weekly GPUI rev bump workflow (build and test on Windows, PR with release-note fragments)
- [ ] Render a 100k-commit graph (virtualized list with graph lanes) from a real repository through gix
- [ ] Render a large syntax-highlighted diff
- [ ] Measure against Fork on the same repository: cold startup, idle memory, scroll smoothness
- [ ] Measure incremental build time after a UI edit, and the speed of a headless GPUI test
- [ ] Write the results into ADR 0001 and present a go or no-go to the user

## Later Milestones (Draft)

These need user confirmation of order and scope. UI design work (layout, theme, navigation) comes to the user as proposals with mockups.

- **Read-only repository browser:** open repositories, tabs, commit graph, commit details, diffs, blame, file history.
- **Working copy:** status, staging hunks and lines, commit, amend, discard, stash.
- **Branches and remotes:** checkout, create, merge, fetch, pull, push, tags.
- **History rewriting:** interactive rebase, cherry-pick, revert, conflict resolution.
- **Packaging and distribution:** its own ADR (installer, code signing, auto-update, bundled git). Release pipeline builds binaries for all platforms.
- **Full Fork parity:** work through `docs/parity/fork.md`.

## Long-Term Tracks

- **A complete git in Rust.** The user's goal, after the pressing work: a git reimplementation that is 100% compatible, passes git's own test suite, works as a drop-in replacement, and improves performance and memory everywhere. Needs its own proposal first (see ADR 0002, "Long-Term Goal"). Not scheduled.
