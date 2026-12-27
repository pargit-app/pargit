//! Times the history walk on a repository:
//! `cargo run --release -p pargit-git --example history -- <path> [--write-commit-graph]`.

use std::time::Instant;

use anyhow::{Context as _, Result};
use pargit_git::Repository;

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .context("usage: history <path> [--write-commit-graph]")?;
    let write_commit_graph = args.next().as_deref() == Some("--write-commit-graph");

    let start = Instant::now();
    let repo = Repository::open(&path)?;
    if write_commit_graph && repo.ensure_commit_graph()? {
        println!("wrote a commit-graph in {:.2?}", start.elapsed());
    }
    println!("commit-graph present: {}", repo.has_commit_graph());

    let walk_start = Instant::now();
    let mut count = 0usize;
    for commit in repo.history()? {
        commit?;
        count += 1;
        if count == 100 {
            println!("first 100 commits after {:.2?}", walk_start.elapsed());
        }
    }
    println!("{count} commits after {:.2?}", walk_start.elapsed());
    Ok(())
}
