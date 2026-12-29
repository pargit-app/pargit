//! Times a commit's diff and prints its patch, to compare with `git diff --full-index`:
//! `cargo run --release -p pargit-git --example diff -- <path> <commit> [<context lines>] [-w]`.

use std::time::Instant;

use anyhow::{Context as _, Result};
use pargit_git::{CommitId, DiffOptions, Repository};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: diff <path> <commit> [<context lines>] [-w]";
    let path = args.next().context(usage)?;
    let commit = CommitId::from_hex(&args.next().context(usage)?)?;
    let context_lines = match args.next() {
        Some(count) => count.parse().context(usage)?,
        None => DiffOptions::default().context_lines,
    };
    let options = DiffOptions {
        context_lines,
        ignore_whitespace: args.next().as_deref() == Some("-w"),
        ..DiffOptions::default()
    };

    let repo = Repository::open(&path)?;
    let start = Instant::now();
    let files = repo.commit_diff(commit, &options)?;
    eprintln!("{} files after {:.2?}", files.len(), start.elapsed());
    for file in files {
        print!("{}", file.patch);
    }
    Ok(())
}
