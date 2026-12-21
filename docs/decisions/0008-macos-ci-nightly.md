# 0008: macOS CI Runs Nightly and on Demand, Outside the PR Gate

- Status: Accepted. Amends ADR 0007 (which macOS jobs run in PR CI).
- Date: 2026-12-21
- Decided by: the user, after the first CI runs on 2026-12-21

## Context

ADR 0007 ran the full test suite on Windows, macOS and Linux for every PR. On the first push to `main`, the macOS job queued for 15 minutes, and then GitHub cancelled it with "The job was not acquired by Runner of type hosted even after multiple attempts". The run's annotations said: "Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times." Later macOS jobs finished in about 30 seconds once a runner picked them up. Linux and Windows jobs started right away every time.

With a merge queue (ADR 0003), a required macOS job that cannot get a runner blocks every merge and breaks the 10-minute PR CI budget. Pargit is Windows-first.

The user also considered making CI on PRs manual, then settled on common open-source practice: CI runs automatically on every PR push and must pass before merging. macOS is the only exception.

## Decision

1. PR CI (`.github/workflows/ci.yml`) runs automatically on every PR push, in the merge queue, and on `main`. It covers Lint plus tests on Windows and Linux. `CI OK` stays the required check.
2. macOS (`.github/workflows/macos.yml`) is not a required check. It runs:
   - nightly on `main`, where a failure opens an issue labelled `nightly-failure`, or comments on the open one
   - on a PR when a maintainer adds the `ci:macos` label, and on every later push while the label stays
   - manually from the Actions tab on any branch, which also works in forks
3. A PR that fixes a macOS break uses the label or a manual run to test before merging.

## Consequences

- PR CI is not exposed to macOS runner shortages, and the merge queue does not stall on them.
- A macOS-only break can land on `main` and surface up to a day later, in the nightly issue.
- When the `macos.yml` job hits a capacity cancellation, the nightly report opens an issue that is not a code problem; the issue states the job's conclusion so it can be told apart.

## Alternatives Considered

- **macOS required, with a job timeout.** Stuck runners fail fast, but still block merges when GitHub is short on Macs.
- **macOS on every PR but not required.** Signal on each PR, but it spends macOS minutes on every push and queues anyway.
- **An Intel macOS image.** Unverified that it queues faster, and GitHub is phasing out Intel images.
- **Manually triggered CI on PRs.** The user considered it, then chose common practice.
