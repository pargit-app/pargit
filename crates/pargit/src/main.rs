//! Pargit application entry point.
//! All logic lives in the library crates, so recompiling this crate after a change there is cheap.

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: pargit [<path>] [--commit <revision>]";

fn main() -> ExitCode {
    // The spike opens the repository that the path on the command line is in, or the current directory,
    // and `--commit` opens the diff of a commit, which the benchmark measures.
    let mut path = None;
    let mut commit = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--commit" {
            match args.next().map(|revision| revision.into_string()) {
                Some(Ok(revision)) => commit = Some(revision),
                _ => {
                    eprintln!("--commit needs a revision\n{USAGE}");
                    return ExitCode::FAILURE;
                }
            }
        } else if path.is_none() {
            path = Some(PathBuf::from(arg));
        } else {
            eprintln!("unexpected argument {}\n{USAGE}", arg.to_string_lossy());
            return ExitCode::FAILURE;
        }
    }
    pargit_ui::run(path.unwrap_or_else(|| PathBuf::from(".")), commit);
    ExitCode::SUCCESS
}
