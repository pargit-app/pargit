# 0009: A Diff Must Rebuild the Commit, and Speed Comes Before Git's Hunks

- Status: Accepted
- Date: 2026-12-30
- Decided by: the user, after the hunk comparison on 2026-12-30

## Context

Pargit writes a commit's diff itself, with gix and imara-diff (ADR 0002), in the text `git diff --full-index` writes.
Over 801 rust-lang/rust commits sampled across its history, Pargit's patch was the same as git's on 800.
The one mismatch was a tab that git writes after a `---` or `+++` path with a space in it.

The hunks differ only on huge, repetitive files.
On commit `3b93df83b2b`, the 55,000-line generated file `library/stdarch/crates/core_arch/src/arm_shared/neon/generated.rs` repeats most of its lines thousands of times.
Git and imara-diff both cut their search short there, each in its own way.
In that file alone,
git marks 24,524 lines removed in 1,151 hunks,
Pargit marks 23,153 in 1,247,
and `git diff --minimal` marks 688.
Pargit's diff of that commit takes 161 ms, and `git diff` takes 309 ms.

Matching git on such files means repeating how git's xdiff cuts its search short.
xdiff is LGPL-2.1, and Pargit is MIT OR Apache-2.0 (ADR 0005).

What the user cares about is the round trip.
Applied with `git apply` to the first parent, Pargit's patch gave the commit's exact tree for `3b93df83b2b` and for 200 other sampled commits.

## Decision

1. A diff that Pargit shows must rebuild the commit:
   applying its patch to the first parent with `git apply` gives the commit's tree.
   Tests check this round trip.
2. Beyond that, speed comes first.
   Pargit's hunks need not match git's, and Pargit does not slow its diff down to match them.
3. The file names and modes in the headers follow git's format, since `git apply` reads them.

## Consequences

- On huge, repetitive files, Pargit's hunks can differ from Fork's, which shows git's.
- The diff stays in-process, with no git process per file.
- Choices between diff algorithms, such as imara-diff's histogram over Myers, can be made for speed or readability, as long as the round trip holds.
- Binary files, diffs that ignore whitespace, and files converted by a `textconv` filter do not rebuild the commit, as git's own diffs of them do not.
  The round trip covers text diffs of the files' own text, with the whitespace kept.
- Paths that git quotes or ends with a tab in the headers must be written as git writes them, or `git apply` can misread them.

## Alternatives Considered

- **Send huge files to the git CLI.** Exact on those files, but it costs a git process per file and needs a size cutoff, which is a guess.
- **A diff that cuts its search short as xdiff does.** Exact everywhere, but copying xdiff's behavior likely makes the code a derivative of LGPL code, and it is a large job for a rare case.
