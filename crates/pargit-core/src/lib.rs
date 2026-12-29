//! Application state and view models for Pargit.
//!
//! All behavior that does not need pixels (selection, staging, commands, undo) lives here,
//! so it can be tested as plain Rust in milliseconds.
//! The crate depends on `pargit-git` and never on GPUI.
//! See `docs/decisions/0007-testing-and-iteration-speed.md`.

pub mod diff;
pub mod format;
pub mod graph;
