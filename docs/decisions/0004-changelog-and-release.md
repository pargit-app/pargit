# 0004: Changelog and Releases With release-plz and git-cliff

- Status: Accepted
- Date: 2026-12-21
- Decided by: the user, in [proposal 0001](../proposals/0001-foundations.md), decision 4

## Context

The changelog and release notes matter from day 0, and the process should be as automated as possible. Squash merges (ADR 0003) give one Conventional Commit per PR on `main`.

## Decision

1. Commit messages on `main` follow [Conventional Commits](https://www.conventionalcommits.org/), enforced through the PR title.
2. [release-plz](https://release-plz.dev/) runs on every push to `main` (`.github/workflows/release-plz.yml`). It keeps a release PR open with the next version and the updated `CHANGELOG.md`. Merging that PR tags `vX.Y.Z` and creates the GitHub release.
3. [git-cliff](https://git-cliff.org/) renders the changelog from `cliff.toml`. Only user-facing groups appear: Features (`feat`), Bug Fixes (`fix`), Performance (`perf`), Reverted, and breaking changes (`!` or `BREAKING CHANGE:`). `chore`, `ci`, `docs`, `test`, `refactor`, `style` and `build` are hidden. PR numbers become links.
4. The same section becomes the GitHub release notes.
   Before merging a release PR, a maintainer may add a short "Highlights" paragraph at the top of the new section.
   Otherwise `CHANGELOG.md` is never edited by hand.
   Unverified: release-plz may rewrite its release PR when another PR merges, dropping the paragraph.
   The first release PR settles this (see `ROADMAP.md`).
5. All crates share one version (`workspace.package.version`) and there is one tag per release. Nothing is published to crates.io (`publish = false`).
6. Before 1.0, breaking changes bump the minor version and features and fixes bump the patch version.
7. Building, packaging, signing and auto-update of binaries get their own ADR once a window runs. Candidates: cargo-dist, cargo-packager, WiX/MSIX.

## Consequences

- No per-PR changelog work. The cost moves to writing PR titles for users.
- The release PR must be opened with a GitHub App token or fine-grained token (`RELEASE_PLZ_TOKEN`), because PRs opened with the default `GITHUB_TOKEN` do not trigger CI and could never pass the merge queue.
- The release-plz configuration (`release-plz.toml`) is unverified until the first release run.
- If release notes later need more curation, change fragments (knope) can be added without replacing this setup.

## Alternatives Considered

- **release-please.** Mature, but its changelog format is barely customizable.
- **Change fragments only (knope, changie).** The best user-facing notes, but a manual step on every PR.
- **Commits plus optional fragments.** More moving parts on day 0.
