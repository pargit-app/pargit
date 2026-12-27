# 0002: Git Backend Is gix for Reads, the git CLI for Writes and Network

- Status: Accepted
- Date: 2026-12-21
- Decided by: the user, in [proposal 0001](../proposals/0001-foundations.md), decision 2 and its follow-up

## Context

Pargit must behave exactly like terminal git for anything that changes a repository or talks to a remote: hooks, Git Credential Manager, `~/.ssh/config`, LFS, commit signing, worktrees, sparse checkout. It must also read large repositories fast.

The user asked whether a pure-Rust approach, contributing the missing pieces to gix ourselves, would beat the hybrid. Research on 2026-12-21 found the following ([gitoxide crate-status](https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md), [gix CHANGELOG](https://github.com/GitoxideLabs/gitoxide/blob/main/gix/CHANGELOG.md), gix 0.91.0):

- gix supports revwalk, refs, status, tree and blob diff, single-file blame, commit creation, commit signing (since 0.87, by calling the configured signing program), worktrees, fetch and clone, credential helpers, and SSH through the system `ssh` binary (so `~/.ssh/config` applies).
- gix lacks push, rebase, cherry-pick, revert, stash, reset and switch, hooks, native LFS, and sparse checkout. Merge is partial: there is no MERGE_HEAD state or continue/abort, and the crate notes a planned rewrite for provable correctness.
- gitoxide has two active maintainers. [CONTRIBUTING.md](https://github.com/GitoxideLabs/gitoxide/blob/main/CONTRIBUTING.md) requires a discussion before any feature over about 500 lines. In 2026 the maintainer declined outside implementations of push ([discussion #2776](https://github.com/GitoxideLabs/gitoxide/discussions/2776): "cannot take on new features… maintaining a patch queue shouldn't be a problem for you"), stash ([#3256](https://github.com/GitoxideLabs/gitoxide/discussions/3256), deferred to 2027), and reset ([PR #3329](https://github.com/GitoxideLabs/gitoxide/pull/3329)). Bug fixes are welcome and merge quickly.
- AI-assisted contributions are allowed, but agents must identify themselves and must not claim on a person's behalf that work was reviewed or tested.
- GitButler and Jujutsu, the largest gix users, both run the git CLI for push and fetch.

So contributing the missing features upstream is not available to us on any useful timeline.

## Decision

1. Reads go through gix: history and graph walking, refs, status, diffs, blame, config.
2. Writes and network go through the git CLI: commit (so hooks run), merge, rebase, cherry-pick, revert, stash, reset, checkout and switch, tag, fetch, pull, push, submodules, worktrees, LFS, signing.
3. Both sit behind one backend interface in `pargit-git`. UI and state tests run against a fake implementation. A shared integration suite runs every operation against generated fixture repositories through each real path that implements it, and checks that the paths agree.
4. An operation moves from the CLI to gix only when three things hold: gix implements it with git's semantics (hooks, config), the shared suite passes on both paths, and benchmarks show a gain worth the change.
5. We contribute bug fixes and performance work to gix, following its CONTRIBUTING.md (discussion first for features, AI identification rule).
6. Pargit needs a git installation. Whether Windows builds bundle MinGit, as Fork bundles git, is decided in the packaging ADR.

## Consequences

- Behavior matches terminal git for everything that mutates state or touches the network.
- Process spawns cost tens of milliseconds each on Windows, so write paths batch work and never sit inside per-row UI loops.
- Two code paths need testing, which the shared suite covers.

## Alternatives Considered

- **Our own rebase, cherry-pick, revert and stash on top of gix-merge**, as GitButler did with its own rebase engine. Faster and more controllable, but a correctness risk in code that rewrites user data, built on a merge crate flagged for a rewrite.
- **A gix fork with the missing features**, offered upstream through discussions. No git install needed, but a permanent cost of rebasing onto a fast-moving 0.x project.
- **git CLI only.** Full fidelity but slow graph and status on large repositories.
- **libgit2 (git2).** C dependency, no hooks, SSH ignores `~/.ssh/config`.
- **[grit](https://github.com/gitbutlerapp/grit), reviewed on 2026-12-27.**
  GitButler's Rust git library (`grit-lib`, MIT, 0.5.33 on crates.io).
  It implements much of what gix lacks: push, merge, cherry-pick, revert, stash, reset, hooks, sparse checkout and signing.
  The user chose to record it and watch it, for these reasons:
  - The project is young and still changing direction.
    It started in April 2026, and in October 2026 it deleted its git-compatible CLI, its port of git's test suite, and the library modules only that CLI used.
  - Windows gets little testing.
    Its CI only runs `cargo check` for the Windows target,
    and on Windows it always writes symlinks as plain files, even where git would create real ones.
  - Nearly all of its about 13,700 commits come from one maintainer and AI agents,
    and its own Rust tests, compared against system git, are now its only check of correctness.
  - GitButler's own app still uses gix and git2.

  We look at it again when it reaches 1.0 or runs its tests on Windows.
  It would then become a third implementation behind the backend interface, under decision point 4.

## Long-Term Goal: A Complete Git in Rust

The user wants, after the pressing work is done, a complete git reimplementation in Rust: 100% compatible, passing all of git's tests, a drop-in replacement, faster and lighter everywhere. This is recorded in `ROADMAP.md` as a long-term track and is not part of this decision.

Before work starts it needs its own proposal. Points for that proposal: building on a gix fork versus starting fresh; git's own test suite (`t/*.sh`) as the compatibility target; the scale (gitoxide has had a near-full-time maintainer since 2020 and does not yet push); and how the work would feed back into this backend interface.

grit (see Alternatives Considered) is a precedent for that proposal.
It set out to pass git's own test suite and, by its own account, largely got there in about six months.
In October 2026 it dropped that goal, because the result carried workarounds, slow paths and every legacy subcommand.
That code is still in its history.
