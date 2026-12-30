//! The commit graph: commits in date order, each with a row of lane segments to draw beside it.
//!
//! A lane is a column that waits for one commit, the parent of a commit already placed above it.
//! Commits arrive children first, so each commit finds the lanes waiting for it,
//! takes the leftmost one, and hands its own parents to lanes for the rows below.
//! A commit's first parent always continues in the commit's own lane,
//! even when another lane already waits for it, and the lanes meet at the parent's dot.
//! A first-parent chain thus stays in its lane until it meets a lane to its left,
//! and the chain of the newest tip, which takes lane 0, stays in lane 0.
//! That tip is the main line only when no other ref has a newer commit.
//! Letting the first parent join the waiting lane would save width
//! (284 lanes at the widest on rust-lang/rust instead of 371),
//! but it left rust-lang/rust's main line in lane 0 for only 13% of its commits.

use std::ops::{ControlFlow, Range};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use futures::channel::mpsc::{self, UnboundedReceiver};
use pargit_git::{Commit, CommitId, ReaderLimit, Repository};

/// One line drawn in a row, in the row's own coordinates:
/// the top edge, the commit's dot in the middle, and the bottom edge.
/// `color` identifies the lane's color, which the view maps to its palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Segment {
    /// A lane that passes the row without touching its commit, straight from top to bottom.
    Through { lane: u32, color: u32 },
    /// From the top of `lane` to the commit's dot: the line from a child above.
    Into { lane: u32, color: u32 },
    /// From the commit's dot to the bottom of `lane`: the line to a parent below.
    Out { lane: u32, color: u32 },
}

/// The drawing beside one commit.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    /// The lane of the commit's dot.
    pub lane: u32,
    pub color: u32,
    /// The color of each lane at the top of the row, `None` where no lane waits.
    lanes_above: &'a [Option<u32>],
    /// The row's `Into` segments, then its `Out` segments.
    dot_segments: &'a [Segment],
}

impl Row<'_> {
    /// The row's segments: `Into`, then `Through`, then `Out`.
    pub fn segments(&self) -> impl Iterator<Item = Segment> + '_ {
        let dot_segments = self.dot_segments;
        let ends_here = move |lane: u32| {
            dot_segments
                .iter()
                .any(|segment| matches!(*segment, Segment::Into { lane: into_lane, .. } if into_lane == lane))
        };
        let into = dot_segments
            .iter()
            .copied()
            .filter(|segment| matches!(segment, Segment::Into { .. }));
        let through = self
            .lanes_above
            .iter()
            .enumerate()
            .filter_map(move |(lane, color)| {
                let lane = lane as u32;
                color
                    .filter(|_| !ends_here(lane))
                    .map(|color| Segment::Through { lane, color })
            });
        let out = dot_segments
            .iter()
            .copied()
            .filter(|segment| matches!(segment, Segment::Out { .. }));
        into.chain(through).chain(out)
    }

    /// How many lanes from the left the row draws in, which is where its subject starts.
    pub fn lanes_used(&self) -> u32 {
        let waiting = self
            .lanes_above
            .iter()
            .rposition(Option::is_some)
            .map_or(0, |lane| lane as u32 + 1);
        let at_dot = self
            .dot_segments
            .iter()
            .map(|segment| match *segment {
                Segment::Through { lane, .. }
                | Segment::Into { lane, .. }
                | Segment::Out { lane, .. } => lane + 1,
            })
            .max()
            .unwrap_or(0);
        waiting.max(at_dot).max(self.lane + 1)
    }
}

#[derive(Clone, Copy, Debug)]
struct RowEntry {
    lane: u32,
    color: u32,
    /// Where this row's segments end in `CommitGraph::dot_segments`; they start where the previous row's end.
    dot_segments_end: u32,
}

/// The lane colors at the top of `row`,
/// kept so that drawing a row replays at most [`SNAPSHOT_INTERVAL`] rows instead of the whole history above it.
#[derive(Clone, Copy, Debug)]
struct LaneSnapshot {
    row: u32,
    /// Where this snapshot's lanes end in `CommitGraph::snapshot_lanes`; they start where the previous one's end.
    lanes_end: u32,
}

/// Rows between lane snapshots.
/// rust-lang/rust averages over 125 waiting lanes per row,
/// so a `Through` segment per waiting lane per row came to more than 45 million segments, over 540 MB.
/// Its 1401 snapshots of at most 371 lanes take at most 4.2 MB,
/// and a screen of rows from the middle replays in about 30 µs.
const SNAPSHOT_INTERVAL: usize = 256;

/// Commits and their rows, in the order the history walk gave them.
/// Each row stores only the segments that touch its dot.
/// The `Through` segments follow from the lanes waiting at the top of the row,
/// which [`Self::rows`] rebuilds from the nearest snapshot above.
#[derive(Clone, Debug, Default)]
pub struct CommitGraph {
    commits: Vec<Commit>,
    rows: Vec<RowEntry>,
    /// The segments of all rows share one buffer, so that 358k rows do not mean 358k allocations.
    dot_segments: Vec<Segment>,
    snapshots: Vec<LaneSnapshot>,
    snapshot_lanes: Vec<Option<u32>>,
    lane_count: u32,
}

impl CommitGraph {
    pub fn len(&self) -> usize {
        self.commits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commits.is_empty()
    }

    pub fn commit(&self, index: usize) -> Option<&Commit> {
        self.commits.get(index)
    }

    /// The rows in `range`, clamped to the graph, for drawing the visible part of a list.
    pub fn rows(&self, range: Range<usize>) -> Rows<'_> {
        let end = range.end.min(self.len());
        let start = range.start.min(end);
        let mut rows = Rows {
            graph: self,
            next: start,
            end,
            lanes: Vec::new(),
            replay_pending: false,
        };
        if start == end {
            return rows;
        }
        // Every part a builder hands out opens with a snapshot, and `append` keeps the first, so row 0 has one.
        let snapshot = self
            .snapshots
            .partition_point(|snapshot| snapshot.row as usize <= start)
            - 1;
        let lanes_start = snapshot
            .checked_sub(1)
            .map_or(0, |previous| self.snapshots[previous].lanes_end);
        rows.lanes.extend_from_slice(
            &self.snapshot_lanes[lanes_start as usize..self.snapshots[snapshot].lanes_end as usize],
        );
        for row in self.snapshots[snapshot].row as usize..start {
            apply(&mut rows.lanes, self.dot_segments(row));
        }
        rows
    }

    /// The most lanes any row uses, which is how wide the graph column must be.
    pub fn lane_count(&self) -> u32 {
        self.lane_count
    }

    /// Appends `other`, which continues this graph: [`GraphBuilder::take`] hands out consecutive parts.
    pub fn append(&mut self, other: CommitGraph) {
        let row_offset = self.rows.len() as u32;
        let segment_offset = self.dot_segments.len() as u32;
        self.commits.extend(other.commits);
        self.rows
            .extend(other.rows.into_iter().map(|entry| RowEntry {
                dot_segments_end: entry.dot_segments_end + segment_offset,
                ..entry
            }));
        self.dot_segments.extend(other.dot_segments);
        // A part opens with a snapshot wherever it starts, so that it can be read alone.
        // Once appended, only the snapshots on the interval are kept,
        // or a view that appends every few rows would store a snapshot every few rows.
        let mut lanes_start = 0;
        for snapshot in other.snapshots {
            let row = snapshot.row + row_offset;
            let lanes = &other.snapshot_lanes[lanes_start as usize..snapshot.lanes_end as usize];
            lanes_start = snapshot.lanes_end;
            if (row as usize).is_multiple_of(SNAPSHOT_INTERVAL) {
                self.snapshot_lanes.extend_from_slice(lanes);
                self.snapshots.push(LaneSnapshot {
                    row,
                    lanes_end: self.snapshot_lanes.len() as u32,
                });
            }
        }
        self.lane_count = self.lane_count.max(other.lane_count);
    }

    fn dot_segments(&self, row: usize) -> &[Segment] {
        let start = row
            .checked_sub(1)
            .map_or(0, |previous| self.rows[previous].dot_segments_end);
        &self.dot_segments[start as usize..self.rows[row].dot_segments_end as usize]
    }

    fn push_snapshot(&mut self, lanes: impl IntoIterator<Item = Option<u32>>) {
        self.snapshot_lanes.extend(lanes);
        self.snapshots.push(LaneSnapshot {
            row: self.rows.len() as u32,
            lanes_end: self.snapshot_lanes.len() as u32,
        });
    }

    fn push(
        &mut self,
        commit: Commit,
        lane: u32,
        color: u32,
        dot_segments: impl IntoIterator<Item = Segment>,
    ) {
        self.dot_segments.extend(dot_segments);
        self.rows.push(RowEntry {
            lane,
            color,
            dot_segments_end: self.dot_segments.len() as u32,
        });
        self.commits.push(commit);
    }
}

/// Moves lane colors from the top of a row to its bottom.
fn apply(lanes: &mut Vec<Option<u32>>, dot_segments: &[Segment]) {
    for segment in dot_segments {
        match *segment {
            Segment::Into { lane, .. } => lanes[lane as usize] = None,
            Segment::Out { lane, color } => {
                let lane = lane as usize;
                if lane >= lanes.len() {
                    lanes.resize(lane + 1, None);
                }
                lanes[lane] = Some(color);
            }
            Segment::Through { .. } => {}
        }
    }
}

/// The rows of a range, from [`CommitGraph::rows`].
/// Each row borrows the lane state of this cursor, so it is read with [`Self::next_row`] instead of an `Iterator`.
pub struct Rows<'a> {
    graph: &'a CommitGraph,
    next: usize,
    end: usize,
    /// The lane colors at the top of row `next`, once `replay_pending` is applied.
    lanes: Vec<Option<u32>>,
    /// Whether the row before `next` was handed out and its segments are not yet in `lanes`.
    replay_pending: bool,
}

impl Rows<'_> {
    pub fn next_row(&mut self) -> Option<Row<'_>> {
        if self.replay_pending {
            apply(&mut self.lanes, self.graph.dot_segments(self.next - 1));
        }
        if self.next >= self.end {
            self.replay_pending = false;
            return None;
        }
        let index = self.next;
        self.next += 1;
        self.replay_pending = true;
        let entry = self.graph.rows[index];
        Some(Row {
            lane: entry.lane,
            color: entry.color,
            lanes_above: &self.lanes,
            dot_segments: self.graph.dot_segments(index),
        })
    }
}

/// Rows after which [`lay_out_history`] delivers its first part early: more than a window shows.
pub const FIRST_PART_ROWS: usize = 100;
/// How long [`lay_out_history`] gathers rows before it delivers them: one frame at 60 Hz.
pub const PART_INTERVAL: Duration = Duration::from_millis(16);

/// Lays out the history of `repo` and delivers it to `deliver` in consecutive parts,
/// for a view to [`CommitGraph::append`] while the walk goes on.
/// A part goes out every [`PART_INTERVAL`], the first one sooner once it has [`FIRST_PART_ROWS`] rows,
/// and the last one at the end, even when the walk fails.
/// Rows wait for the next commit to arrive, so a walk that stalls on one commit holds them back.
///
/// It first writes a commit-graph file when the repository has none (ADR 0001, decision 6),
/// since the walk can only stream in date order with one,
/// and tells `commit_graph` when the write starts and ends, since it can take seconds.
/// When the write fails, as on a read-only share, the walk goes on without the file:
/// it still gives every commit, only after reading the whole history.
///
/// The walk reads commits on one thread until `reader_limit` is lifted.
pub fn lay_out_history(
    repo: &Repository,
    reader_limit: &ReaderLimit,
    mut commit_graph: impl FnMut(CommitGraphWrite),
    mut deliver: impl FnMut(CommitGraph) -> ControlFlow<()>,
) -> Result<()> {
    if repo.needs_commit_graph() {
        commit_graph(CommitGraphWrite::Started);
        let _ = repo.write_commit_graph();
        commit_graph(CommitGraphWrite::Ended);
    }
    let mut builder = GraphBuilder::new();
    let mut first_part_sent = false;
    let mut last_part = Instant::now();
    let mut stopped = false;
    let walked = repo.walk_history(reader_limit, |commit| {
        builder.push(commit);
        let due = last_part.elapsed() >= PART_INTERVAL
            || (!first_part_sent && builder.rows_pushed >= FIRST_PART_ROWS);
        if !due {
            return ControlFlow::Continue(());
        }
        first_part_sent = true;
        last_part = Instant::now();
        let flow = deliver(builder.take());
        stopped = flow.is_break();
        flow
    });
    let rest = builder.take();
    if !stopped && !rest.is_empty() {
        let _ = deliver(rest);
    }
    walked
}

/// Where [`lay_out_history`] is in writing a commit-graph file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitGraphWrite {
    Started,
    /// The write is over, whether or not git wrote a file.
    Ended,
}

/// What [`load_history`] sends while it lays out a history on its own thread.
#[derive(Debug)]
pub enum HistoryMessage {
    /// Pargit writes a commit-graph file before it reads the history, when the repository has none the walk can use.
    /// Later loads find the file, unless git could not write it, as on a read-only share.
    CommitGraph(CommitGraphWrite),
    /// Rows that continue the ones sent before, for [`CommitGraph::append`].
    Part(CommitGraph),
    /// The last message: whether the whole history was read, or why not.
    Finished(Result<(), String>),
}

/// A history that [`load_history`] lays out on its own thread.
pub struct LoadingHistory {
    /// The parts, and then the outcome.
    /// Dropping it stops the thread at its next part.
    pub messages: UnboundedReceiver<HistoryMessage>,
    /// Lift it once the first rows are drawn, so that the rest loads on all reader threads.
    /// The load lifts it itself [`LIFT_DEADLINE`] after its first part, in case no frame is drawn,
    /// as when the window is minimized.
    pub reader_limit: ReaderLimit,
}

/// How long after its first part [`load_history`] lifts its reader limit if the view has not.
/// The first rows are drawn about 300 ms after the first part on rust-lang/rust.
pub const LIFT_DEADLINE: Duration = Duration::from_secs(1);

/// Lifts a reader limit once `after` has passed since the first part.
struct LiftDeadline {
    reader_limit: ReaderLimit,
    after: Duration,
    first_part_at: Option<Instant>,
}

impl LiftDeadline {
    fn part_delivered(&mut self) {
        let first_part_at = *self.first_part_at.get_or_insert_with(Instant::now);
        if first_part_at.elapsed() >= self.after {
            self.reader_limit.lift();
        }
    }
}

/// Lays out the history of the repository that `path` is in on a thread of its own, with [`lay_out_history`].
pub fn load_history(path: PathBuf) -> std::io::Result<LoadingHistory> {
    let (sender, messages) = mpsc::unbounded();
    let reader_limit = ReaderLimit::one_reader();
    let walk_reader_limit = reader_limit.clone();
    let mut deadline = LiftDeadline {
        reader_limit: reader_limit.clone(),
        after: LIFT_DEADLINE,
        first_part_at: None,
    };
    std::thread::Builder::new()
        .name("history".into())
        .spawn(move || {
            let result = Repository::discover(&path).and_then(|repo| {
                let commit_graph = |write| {
                    let _ = sender.unbounded_send(HistoryMessage::CommitGraph(write));
                };
                lay_out_history(&repo, &walk_reader_limit, commit_graph, |part| {
                    deadline.part_delivered();
                    match sender.unbounded_send(HistoryMessage::Part(part)) {
                        Ok(()) => ControlFlow::Continue(()),
                        Err(_) => ControlFlow::Break(()),
                    }
                })
            });
            let _ = sender.unbounded_send(HistoryMessage::Finished(
                result.map_err(|error| format!("{error:#}")),
            ));
        })?;
    Ok(LoadingHistory {
        messages,
        reader_limit,
    })
}

#[derive(Clone, Copy, Debug)]
struct Lane {
    waiting_for: CommitId,
    color: u32,
}

/// Lays out commits as they arrive from the history walk, which must give children before parents.
/// [`Self::take`] hands out the rows laid out so far, so that a view can show them while the walk goes on.
#[derive(Debug, Default)]
pub struct GraphBuilder {
    lanes: Vec<Option<Lane>>,
    next_color: u32,
    rows_pushed: usize,
    laid_out: CommitGraph,
}

impl GraphBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, commit: Commit) {
        if self.laid_out.is_empty() || self.rows_pushed.is_multiple_of(SNAPSHOT_INTERVAL) {
            self.laid_out.push_snapshot(
                self.lanes
                    .iter()
                    .map(|slot| slot.map(|waiting| waiting.color)),
            );
        }
        self.rows_pushed += 1;

        let mut dot_segments = Vec::new();

        let mut lane = None;
        for (index, slot) in self.lanes.iter_mut().enumerate() {
            if let Some(waiting) = slot.filter(|waiting| waiting.waiting_for == commit.id) {
                lane.get_or_insert((index, waiting.color));
                dot_segments.push(Segment::Into {
                    lane: index as u32,
                    color: waiting.color,
                });
                *slot = None;
            }
        }
        // No lane waits for a commit that no child above leads to, such as a branch tip.
        let (lane, color) = lane.unwrap_or_else(|| (self.free_lane(), self.new_color()));

        for (position, parent) in commit.parents.iter().enumerate() {
            if commit.parents[..position].contains(parent) {
                continue;
            }
            let waiting = if position == 0 {
                None
            } else {
                self.lanes
                    .iter()
                    .position(|slot| slot.is_some_and(|waiting| waiting.waiting_for == *parent))
            };
            let (parent_lane, parent_color) = match waiting {
                // A merged branch whose parent another child already leads to joins that lane.
                Some(index) => (
                    index,
                    self.lanes[index].map_or(color, |waiting| waiting.color),
                ),
                None => {
                    let (index, color) = if position == 0 {
                        (lane, color)
                    } else {
                        (self.free_lane(), self.new_color())
                    };
                    self.set_lane(
                        index,
                        Lane {
                            waiting_for: *parent,
                            color,
                        },
                    );
                    (index, color)
                }
            };
            dot_segments.push(Segment::Out {
                lane: parent_lane as u32,
                color: parent_color,
            });
        }

        let lanes_in_row = self.lanes.len().max(lane + 1) as u32;
        while self.lanes.last().is_some_and(Option::is_none) {
            self.lanes.pop();
        }
        self.laid_out.lane_count = self.laid_out.lane_count.max(lanes_in_row);
        self.laid_out.push(commit, lane as u32, color, dot_segments);
    }

    /// The rows laid out since the last call, for appending to a [`CommitGraph`] with [`CommitGraph::append`].
    pub fn take(&mut self) -> CommitGraph {
        std::mem::take(&mut self.laid_out)
    }

    /// The leftmost lane nobody waits in.
    fn free_lane(&self) -> usize {
        self.lanes
            .iter()
            .position(Option::is_none)
            .unwrap_or(self.lanes.len())
    }

    fn set_lane(&mut self, index: usize, lane: Lane) {
        if index >= self.lanes.len() {
            self.lanes.resize(index + 1, None);
        }
        self.lanes[index] = Some(lane);
    }

    fn new_color(&mut self) -> u32 {
        let color = self.next_color;
        self.next_color += 1;
        color
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_lifts_its_reader_limit_once_the_deadline_has_passed_since_its_first_part() {
        let reader_limit = ReaderLimit::one_reader();
        let mut deadline = LiftDeadline {
            reader_limit: reader_limit.clone(),
            after: Duration::from_secs(3600),
            first_part_at: None,
        };
        deadline.part_delivered();
        deadline.part_delivered();
        assert!(!reader_limit.is_lifted());

        deadline.after = Duration::ZERO;
        deadline.part_delivered();
        assert!(reader_limit.is_lifted());
    }

    fn id(name: u32) -> CommitId {
        CommitId::from_hex(&format!("{name:040x}")).unwrap()
    }

    fn commit(name: u32, parents: &[u32]) -> Commit {
        Commit {
            id: id(name),
            parents: parents.iter().map(|&parent| id(parent)).collect(),
            subject: format!("commit {name}"),
            author_name: "Ada".into(),
            author_time: Some(0),
        }
    }

    fn build(commits: &[Commit]) -> CommitGraph {
        let mut builder = GraphBuilder::new();
        for commit in commits {
            builder.push(commit.clone());
        }
        builder.take()
    }

    /// Each row as `lane/color: segments`.
    /// A segment is written `|n` through lane n, `>n` into the dot from lane n, or `<n` out of the dot to lane n,
    /// followed by its color after a slash.
    fn describe(graph: &CommitGraph) -> Vec<String> {
        describe_rows(graph, 0..graph.len())
    }

    fn describe_rows(graph: &CommitGraph, range: Range<usize>) -> Vec<String> {
        let mut rows = graph.rows(range);
        let mut described = Vec::new();
        while let Some(row) = rows.next_row() {
            let segments: Vec<String> = row
                .segments()
                .map(|segment| match segment {
                    Segment::Through { lane, color } => format!("|{lane}/{color}"),
                    Segment::Into { lane, color } => format!(">{lane}/{color}"),
                    Segment::Out { lane, color } => format!("<{lane}/{color}"),
                })
                .collect();
            described.push(format!(
                "{}/{}: {}",
                row.lane,
                row.color,
                segments.join(" ")
            ));
        }
        described
    }

    /// 1000 commits, newest first, with merges and branch tips,
    /// so that lanes open and close across several snapshot intervals.
    fn long_history() -> Vec<Commit> {
        (1..=1000u32)
            .rev()
            .map(|name| {
                let first = if name % 13 == 0 {
                    name.saturating_sub(2)
                } else {
                    name - 1
                };
                let mut parents: Vec<u32> =
                    [first].into_iter().filter(|&parent| parent > 0).collect();
                if name % 5 == 0 && name > 7 {
                    parents.push(name - 7);
                }
                commit(name, &parents)
            })
            .collect()
    }

    #[test]
    fn a_straight_history_stays_in_one_lane() {
        let graph = build(&[commit(3, &[2]), commit(2, &[1]), commit(1, &[])]);
        assert_eq!(
            describe(&graph),
            ["0/0: <0/0", "0/0: >0/0 <0/0", "0/0: >0/0"]
        );
        assert_eq!(graph.lane_count(), 1);
    }

    #[test]
    fn a_merge_opens_a_lane_for_its_second_parent_and_the_fork_closes_it() {
        // 4 merges 3 into 2; both come from 1.
        let graph = build(&[
            commit(4, &[2, 3]),
            commit(2, &[1]),
            commit(3, &[1]),
            commit(1, &[]),
        ]);
        assert_eq!(
            describe(&graph),
            [
                "0/0: <0/0 <1/1",
                "0/0: >0/0 |1/1 <0/0",
                "1/1: >1/1 |0/0 <1/1",
                "0/0: >0/0 >1/1",
            ]
        );
        assert_eq!(graph.lane_count(), 2);
    }

    #[test]
    fn a_tip_takes_the_leftmost_free_lane() {
        let graph = build(&[
            commit(10, &[1]),
            commit(20, &[2]),
            commit(1, &[]),
            commit(2, &[]),
            commit(30, &[]),
        ]);
        assert_eq!(
            describe(&graph),
            [
                "0/0: <0/0",
                "1/1: |0/0 <1/1",
                "0/0: >0/0 |1/1",
                "1/1: >1/1",
                "0/2: "
            ]
        );
    }

    #[test]
    fn children_keep_their_lanes_until_they_meet_at_the_parent() {
        let graph = build(&[commit(10, &[1]), commit(20, &[1]), commit(1, &[])]);
        assert_eq!(
            describe(&graph),
            ["0/0: <0/0", "1/1: |0/0 <1/1", "0/0: >0/0 >1/1"]
        );
    }

    #[test]
    fn the_main_line_stays_in_its_lane_when_a_branch_reaches_the_base_first() {
        // 30 merges branch 25 into 20; 25 is dated after 20, so it reaches their base 10 first.
        let graph = build(&[
            commit(30, &[20, 25]),
            commit(25, &[10]),
            commit(20, &[10]),
            commit(10, &[]),
        ]);
        assert_eq!(
            describe(&graph),
            [
                "0/0: <0/0 <1/1",
                "1/1: >1/1 |0/0 <1/1",
                "0/0: >0/0 |1/1 <0/0",
                "0/0: >0/0 >1/1",
            ]
        );
    }

    #[test]
    fn a_merged_branch_joins_the_lane_already_waiting_for_it() {
        // 20 merges 1, which 10 already leads to in lane 0.
        let graph = build(&[
            commit(10, &[1]),
            commit(20, &[2, 1]),
            commit(2, &[]),
            commit(1, &[]),
        ]);
        assert_eq!(describe(&graph)[1], "1/1: |0/0 <1/1 <0/0");
    }

    #[test]
    fn an_octopus_merge_opens_a_lane_per_parent() {
        let graph = build(&[
            commit(9, &[1, 2, 3]),
            commit(1, &[]),
            commit(2, &[]),
            commit(3, &[]),
        ]);
        assert_eq!(describe(&graph)[0], "0/0: <0/0 <1/1 <2/2");
        assert_eq!(graph.lane_count(), 3);
    }

    #[test]
    fn a_parent_listed_twice_gets_one_line() {
        let graph = build(&[commit(9, &[1, 1]), commit(1, &[])]);
        assert_eq!(describe(&graph), ["0/0: <0/0", "0/0: >0/0"]);
    }

    #[test]
    fn parts_taken_while_streaming_append_to_the_whole() {
        let commits = [
            commit(4, &[2, 3]),
            commit(2, &[1]),
            commit(3, &[1]),
            commit(1, &[]),
        ];
        let mut builder = GraphBuilder::new();
        let mut streamed = CommitGraph::default();
        for commit in &commits {
            builder.push(commit.clone());
            streamed.append(builder.take());
        }
        assert_eq!(describe(&streamed), describe(&build(&commits)));
        assert_eq!(streamed.lane_count(), 2);
        assert_eq!(streamed.commit(2).unwrap().subject, "commit 3");
    }

    #[test]
    fn rows_from_any_start_match_the_whole_graph() {
        let commits = long_history();
        let whole = build(&commits);
        let mut builder = GraphBuilder::new();
        let mut streamed = CommitGraph::default();
        for (index, commit) in commits.iter().enumerate() {
            builder.push(commit.clone());
            if index % 97 == 0 {
                streamed.append(builder.take());
            }
        }
        streamed.append(builder.take());

        let expected = describe(&whole);
        assert!(
            expected.iter().any(|row| row.contains('|')),
            "the history should have lanes passing rows"
        );
        assert_eq!(describe(&streamed), expected);
        assert_eq!(
            streamed.snapshots.len(),
            4,
            "one snapshot per 256 rows, however the rows were taken"
        );
        for start in [1, 97, 98, 255, 256, 257, 300, 511, 512, 700, 999] {
            assert_eq!(
                describe_rows(&whole, start..start + 20),
                expected[start..(start + 20).min(1000)]
            );
            assert_eq!(describe_rows(&streamed, start..1000), expected[start..]);
        }
    }

    #[test]
    fn lanes_used_reach_the_rightmost_line_of_the_row() {
        // Counting from 0, row 1 has lane 1 passing, row 3 merges lane 1 in, and row 4 is a lone tip.
        let graph = build(&[
            commit(4, &[2, 3]),
            commit(2, &[1]),
            commit(3, &[1]),
            commit(1, &[]),
            commit(9, &[]),
        ]);
        let mut rows = graph.rows(0..graph.len());
        let mut used = Vec::new();
        while let Some(row) = rows.next_row() {
            used.push(row.lanes_used());
        }
        assert_eq!(used, [2, 2, 2, 2, 1]);
    }

    #[test]
    fn rows_outside_the_graph_are_empty() {
        let graph = build(&[commit(2, &[1]), commit(1, &[])]);
        assert!(describe_rows(&graph, 2..10).is_empty());
        assert!(describe_rows(&graph, Range { start: 5, end: 1 }).is_empty());
        assert!(describe_rows(&CommitGraph::default(), 0..10).is_empty());
        assert_eq!(describe_rows(&graph, 1..10), ["0/0: >0/0"]);
    }
}
