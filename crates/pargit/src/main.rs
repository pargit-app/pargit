//! Pargit application entry point.
//! All logic lives in the library crates, so recompiling this crate after a change there is cheap.

fn main() {
    println!("Pargit {}", env!("CARGO_PKG_VERSION"));
}
