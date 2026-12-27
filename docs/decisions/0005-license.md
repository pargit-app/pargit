# 0005: License Is MIT OR Apache-2.0

- Status: Accepted
- Date: 2026-12-21
- Decided by: the user, in [proposal 0001](../proposals/0001-foundations.md), decision 5

## Context

The license had to be fixed before the first outside contribution, because relicensing later needs every contributor's consent. The deciding question was monetization, and the user does not plan to monetize Pargit.

## Decision

1. Pargit is dual-licensed under MIT or Apache-2.0, at the licensee's option (`LICENSE-MIT`, `LICENSE-APACHE`).
   This is the Rust ecosystem norm.
2. Contributions are accepted under the same terms:
   by contributing, a contributor agrees that the contribution is licensed under MIT or Apache-2.0, as `CONTRIBUTING.md` says.
   There is no CLA.
3. Dependencies must use licenses compatible with distributing Pargit under these terms. A `cargo-deny` license check is planned in CI (see `ROADMAP.md`).

## Consequences

- Lowest friction for contributors and companies; crates such as the git layer can be reused elsewhere.
- Anyone may ship a closed fork or sell Pargit.

## Alternatives Considered

- **GPL-3.0-or-later.** Forks stay open, but some companies avoid contributing.
- **MPL-2.0.** File-level copyleft; less familiar.
- **Source-available (FSL) or proprietary.** Keeps a path to selling, which the user does not want.
