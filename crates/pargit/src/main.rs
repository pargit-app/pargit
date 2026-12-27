//! Pargit application entry point.
//! All logic lives in the library crates, so recompiling this crate after a change there is cheap.

fn main() {
    pargit_ui::run();
}
