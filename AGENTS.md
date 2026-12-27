# Agent Instructions for Pargit

Pargit is a Windows-first, cross-platform git GUI written in Rust with GPUI.
Its goal is to replace Fork: full feature parity, lighter, faster.
The name plays on the Hebrew פרגית (pargit, a chicken), with "git" built in.

This file is for AI agents and human contributors alike.
Read it, then `ROADMAP.md` for current status, before starting work.

## Working With the User

These rules come from the user and apply to every session.

1. **Consult on design.** Anything design or architecture related (UI layout, visuals, interaction, crate structure, public interfaces, tooling choices) goes to the user before it is built.
   Offer options with a recommendation, pros and cons.
   The user's guideline is 2-4 options; it is a guideline, not a limit.
   Views are never designed by the agent alone, the bare spike views of milestone 1 included:
   render mockups of the options for the user to see and choose from before building one (the user, 2026-12-27).
   The mockups are HTML files, committed with their proposal in `docs/proposals/`.
2. **Push back.** Challenge the user's choices and explanations when they do not hold up, or when something better exists.
   Give the reason and the evidence.
3. **Ask with the question tool.** Put questions to the user through the agent's structured question tool (for example `AskUserQuestion` in Claude Code), not as plain text at the end of a reply.
   Make each question self-contained, since the user may see only the question dialog.
   If the tool caps the number of options, name any extra options in the question text so the user can pick them with "Other".
4. **No agent memory.** Do not store project facts, decisions, or status in an agent's private memory.
   Everything durable goes in markdown in this repository:
   - decisions: `docs/decisions/` (ADRs), from proposals in `docs/proposals/`
   - plans and status: `ROADMAP.md`
   - conventions and setup: `CONTRIBUTING.md` and this file
   - Fork feature tracking: `docs/parity/fork.md`
5. **Record as you go.** When the user decides something, write it down in the right file in the same session.

## Where Things Live

| Path | Contents |
|---|---|
| `crates/pargit-git` | Git access: gix for reads, git CLI for writes and network (ADR 0002). No UI code. |
| `crates/pargit-core` | UI-free app state and view models. Depends on `pargit-git`, never on GPUI. |
| `crates/pargit-ui` | GPUI views. Render `pargit-core` state, forward input to it. |
| `crates/pargit` | Thin binary entry point. |
| `crates/pargit-bench` | Windows-only benchmark driver: runs Pargit and Fork the same way and measures them (ADR 0001). |
| `docs/proposals/` | Open questions for the user, with options. |
| `docs/decisions/` | Accepted ADRs. Index in `docs/decisions/README.md`. |
| `docs/parity/fork.md` | Fork feature checklist with status. |
| `ROADMAP.md` | Milestones, current status, pending user actions. |
| `CONTRIBUTING.md` | Setup, branching, PR rules, time budgets. |

## Conventions

- **Branching:** trunk-based, short-lived branches `<type>/<short-description>`, squash merge, merge queue (ADR 0003).
- **PR titles:** Conventional Commits; they become the changelog (ADR 0004).
  Write them for users.
  Never edit `CHANGELOG.md` by hand.
- **Tests:** every change comes with tests at the right layer (ADR 0007).
  Put behavior in `pargit-core` where it is cheap to test.
- **Speed budgets:** pre-commit under 5 s, pre-push under 1 min, PR CI under 10 min (ADR 0007).
  Exceeding a budget is a bug.
- **Commits:** agents may commit and push to their own branches without asking (the user, 2026-12-27).
  `main` takes changes only through PRs and the merge queue.
  Never skip hooks.
- **Reviews:** every PR is reviewed before it merges, and the findings and what was done about each are posted on the PR.
  Keep PRs small enough to review in one sitting.
  Agents review with Claude Code's `/code-review` skill (the user, 2026-12-27).
- **Writing:** docs use title case headings, plain concrete wording, and no em dashes as sentence punctuation.

## Commands

```sh
cargo r                                                   # run the app
cargo nextest run --workspace --locked --no-tests=warn    # tests
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt                                                 # not --all, which reaches into vendor/
lefthook install                                          # once per clone
```

## Contributing to Upstream Projects

When contributing to gix or GPUI, follow their contribution rules.
gitoxide requires a discussion before features over about 500 lines, and AI agents must identify themselves and must not claim that a person reviewed or tested the work (see ADR 0002).
