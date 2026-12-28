//! Times the walk plus the lane layout on a repository:
//! `cargo run --release -p pargit-core --example graph -- <path>`.

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use pargit_core::graph::{CommitGraph, GraphBuilder};
use pargit_git::{ReaderLimit, Repository};

fn main() -> Result<()> {
    let path = std::env::args().nth(1).context("usage: graph <path>")?;
    let repo = Repository::open(&path)?;
    println!("commit-graph present: {}", repo.has_commit_graph());

    let start = Instant::now();
    let mut builder = GraphBuilder::new();
    let mut graph = CommitGraph::default();
    let mut layout_time = Duration::ZERO;
    let mut pushed = 0usize;
    repo.walk_history(&ReaderLimit::lifted(), |commit| {
        let layout_start = Instant::now();
        builder.push(commit);
        pushed += 1;
        // Rows go to the graph in parts, as a view would receive them: the first 100, then every 1000.
        if pushed == 100 || pushed.is_multiple_of(1000) {
            graph.append(builder.take());
        }
        layout_time += layout_start.elapsed();
        if pushed == 100 {
            println!("first 100 rows after {:.2?}", start.elapsed());
        }
        ControlFlow::Continue(())
    })?;
    graph.append(builder.take());
    println!(
        "{} rows after {:.2?}, of which layout {:.2?}",
        graph.len(),
        start.elapsed(),
        layout_time
    );
    println!("widest row: {} lanes", graph.lane_count());

    // Drawing a screen of rows from the middle, as a view scrolled there would.
    let middle = graph.len() / 2;
    let draw_start = Instant::now();
    let mut rows = graph.rows(middle..middle + 60);
    let mut segments = 0usize;
    while let Some(row) = rows.next_row() {
        segments += row.segments().count();
    }
    println!(
        "60 rows from the middle: {segments} segments in {:.2?}",
        draw_start.elapsed()
    );
    Ok(())
}
