//! Git access for Pargit.
//!
//! Reads (history, refs, status, diff, blame) go through gix,
//! and writes and network operations go through the git CLI,
//! both behind one backend interface.
//! See `docs/decisions/0002-git-backend-hybrid.md`.
//!
//! This crate never depends on UI code.
