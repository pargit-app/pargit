//! Pargit application entry point.
//! All logic lives in the library crates, so recompiling this crate after a change there is cheap.

use std::path::PathBuf;

fn main() {
    // The spike opens the repository that the path on the command line is in, or the current directory.
    let path = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    pargit_ui::run(path);
}
