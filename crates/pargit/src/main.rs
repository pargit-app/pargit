//! Pargit application entry point. Kept thin so that edits elsewhere do not
//! relink more than necessary; all logic lives in the library crates.

fn main() {
    println!("Pargit {}", env!("CARGO_PKG_VERSION"));
}
