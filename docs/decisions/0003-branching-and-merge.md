# 0003: Trunk-Based Development With Squash Merges and a Merge Queue

- Status: Accepted
- Date: 2026-12-21
- Decided by: the user, in [proposal 0001](../proposals/0001-foundations.md), decision 3

## Context

Many contributors commit and branch concurrently, and their work is merged one PR at a time. `main` must stay green, and the changelog is generated from history (ADR 0004).

## Decision

1. `main` is the only long-lived branch. It is protected: no direct pushes, CI must pass, and merges go through the merge queue.
2. Work happens on short-lived branches named `<type>/<short-description>`, for example `feat/commit-graph` or `fix/stash-crash`. Commits inside a branch are free-form.
3. Every change lands through a PR, merged with **squash merge only**. The PR title is a Conventional Commit and becomes the squash commit subject on `main`; CI lints it (`.github/workflows/pr-title.yml`).
4. GitHub's merge queue tests each PR against the latest `main` plus the PRs ahead of it, then merges them in order.
   CI listens to `merge_group` events.
   The required checks are `CI OK` and `Conventional PR title`.
5. Releases are tags `vX.Y.Z` on `main` (ADR 0004).
   A `release/X.Y` branch is cut only if a hotfix must ship without unreleased work from `main`.
   How such a branch is protected and released is still open, to be settled before the first hotfix needs one.

Repository settings that implement this (set once the repository exists, see `ROADMAP.md`):

- Allow squash merging only, with the default commit message set to "Pull request title and description".
- Automatically delete head branches.
- A ruleset on `main`: require a PR, require the status checks above, require the merge queue, block force pushes.

## Consequences

- `main` is linear and every commit on it passed CI as merged.
- One commit per PR gives one changelog entry per PR, so PRs should be small and single-purpose.
- Commits within a PR are collapsed; stacked PRs need extra tooling if we ever want them.
- The merge queue requires an organization-owned repository (ADR 0006).

## Alternatives Considered

- **Rebase merge.** Keeps every commit, but every commit must then be conventional and buildable.
- **GitHub flow with merge commits.** Preserves topology, but history and changelog get noisier.
- **GitFlow.** Long-lived `develop` and release branches multiply conflicts with many contributors.
