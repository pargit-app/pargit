# 0006: Hosting in the `pargit-app` GitHub Organization

- Status: Accepted
- Date: 2026-12-21
- Decided by: the user, in [proposal 0001](../proposals/0001-foundations.md), decision 6 and the org-name question

## Context

The merge queue (ADR 0003) is available only on organization-owned repositories (public, or private with Enterprise Cloud). The release pipeline needs Windows, macOS and Linux runners. The user's self-hosted Forgejo was a candidate.

## Decision

1. The repository is public at `github.com/pargit-app/pargit`, in a free GitHub organization named `pargit-app`.
2. GitHub-hosted runners run CI and releases; they are free for public repositories.
3. Related repositories (website, winget manifests, possibly the GPUI Kit fork) go in the same organization.

## Consequences

- Merge queue and free cross-platform runners are available.
- Outside contributors use accounts they already have.
- The user creates the organization; availability of the name was not checked when it was chosen.

## Alternatives Considered

- **Personal GitHub account.** No merge queue.
- **Forgejo as primary, mirrored to GitHub.** No merge queue; Windows and macOS runners would be self-hosted; contributors would need accounts on a private server.
- **Private repository for now.** The merge queue needs Enterprise Cloud for private org repositories, and Actions minutes are limited.
