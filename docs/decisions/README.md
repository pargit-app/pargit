# Architecture Decision Records

Each file here records one accepted decision: the context, the choice, what it costs, and the options that lost. Decisions start as proposals in `docs/proposals/`, where the user picks from options; the accepted choice then becomes an ADR.

## Rules

- Number files sequentially: `NNNN-short-title.md`. Copy `template.md`.
- Never rewrite an accepted ADR's decision. To change it, write a new ADR that supersedes it, and set the old one's status to `Superseded by NNNN`.
- Fixing typos, adding links, or recording a follow-up outcome (for example a spike result) is fine.
- Design and architecture decisions need the user's choice before they are accepted. See `AGENTS.md`.

## Index

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-ui-stack-gpui.md) | UI stack: Rust + GPUI, tracking GPUI `main`, with a GPUI Kit fork | Accepted, gated by the milestone 1 spike |
| [0002](0002-git-backend-hybrid.md) | Git backend: gix for reads, git CLI for writes and network | Accepted |
| [0003](0003-branching-and-merge.md) | Trunk-based, squash merge, merge queue | Accepted |
| [0004](0004-changelog-and-release.md) | Changelog and releases: release-plz + git-cliff | Accepted |
| [0005](0005-license.md) | License: MIT OR Apache-2.0 | Accepted |
| [0006](0006-hosting.md) | Hosting: public repo in the `pargit-app` GitHub organization | Accepted |
| [0007](0007-testing-and-iteration-speed.md) | Testing layers, time budgets, layered hooks with lefthook | Accepted, amended by 0008 |
| [0008](0008-macos-ci-nightly.md) | macOS CI runs nightly and on demand, outside the PR gate | Accepted |
| [0009](0009-diff-round-trip.md) | A diff must rebuild the commit, and speed comes before git's hunks | Accepted |
| [0010](0010-function-name-patterns.md) | Pargit's own function-name patterns, on the `regex` crate | Accepted |
| [0011](0011-gpui-kit-tests-on-gpui-main.md) | GPUI Kit's tests run on GPUI `main`, ported at sync time | Accepted |
