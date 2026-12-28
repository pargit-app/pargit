//! Pargit's own frame times, from GPUI's profiler (ADR 0001, decision 6).
//! Built only with the `frame-timing` feature, and recorded only when `PARGIT_FRAME_TIMES` names a CSV file.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::time::{Duration, Instant};

use gpui::{FrameEvent, FrameTiming, FrameTimingCollector, PresentTiming, WindowId};
use gpui_kit::App;

/// The variable that names the CSV file to record frame times in.
pub const VARIABLE: &str = "PARGIT_FRAME_TIMES";

/// How often recorded frames are written out; the profiler keeps them in memory until then.
const WRITE_INTERVAL: Duration = Duration::from_millis(250);

pub const HEADER: &str = "window,signal_ms,dirty_ms,draw_start_ms,request_layout_ms,prepaint_ms,paint_ms,draw_end_ms,\
                          present_start_ms,present_end_ms,refresh_interval_ms,work_ms,missed_refreshes";

/// Starts recording frame times if `PARGIT_FRAME_TIMES` is set.
pub fn start(cx: &mut App) {
    let Some(path) = std::env::var_os(VARIABLE) else {
        return;
    };
    let mut file = match File::create(&path) {
        Ok(file) => BufWriter::new(file),
        Err(error) => {
            eprintln!(
                "Pargit could not create {}: {error}",
                path.to_string_lossy()
            );
            return;
        }
    };
    let _ = writeln!(file, "{HEADER}");
    let mut collector = FrameTimingCollector::new();
    gpui::set_trace_enabled(true);
    let mut joiner = FrameJoiner::new(Instant::now());
    let executor = cx.background_executor().clone();
    // Off the UI thread, so that writing the file never delays a frame.
    cx.background_executor()
        .spawn(async move {
            loop {
                executor.timer(WRITE_INTERVAL).await;
                for event in collector.collect_unseen() {
                    if let Some(row) = joiner.push(event) {
                        let _ = writeln!(file, "{row}");
                    }
                }
                if let Err(error) = file.flush() {
                    eprintln!("Pargit stopped recording frame times: {error}");
                    gpui::set_trace_enabled(false);
                    return;
                }
            }
        })
        .detach();
}

/// Pairs each drawn frame with its present, which the profiler records as two events,
/// and turns them into CSV rows of milliseconds since `anchor`.
pub struct FrameJoiner {
    anchor: Instant,
    drawn: HashMap<WindowId, FrameTiming>,
}

impl FrameJoiner {
    pub fn new(anchor: Instant) -> Self {
        Self {
            anchor,
            drawn: HashMap::new(),
        }
    }

    /// Takes the next event, and returns the row of a frame it completes.
    /// A frame drawn but never presented, because nothing on screen changed, is written when its window draws again.
    pub fn push(&mut self, event: FrameEvent) -> Option<String> {
        match event {
            FrameEvent::Draw(frame) => self
                .drawn
                .insert(frame.window_id, frame)
                .map(|unpresented| self.row(&unpresented, None)),
            FrameEvent::Present(present) => self
                .drawn
                .remove(&present.window_id)
                .map(|frame| self.row(&frame, Some(&present))),
        }
    }

    fn row(&self, frame: &FrameTiming, present: Option<&PresentTiming>) -> String {
        let since = |at: Instant| at.saturating_duration_since(self.anchor);
        let mut row = format!("{}", frame.window_id.as_u64());
        let mut cell = |value: Option<Duration>| {
            row.push(',');
            if let Some(value) = value {
                let _ = write!(row, "{:.3}", value.as_secs_f64() * 1000.);
            }
        };
        cell(frame.signal_at.map(since));
        cell(frame.dirty_at.map(since));
        cell(Some(since(frame.draw_start)));
        cell(Some(frame.phases.request_layout));
        cell(Some(frame.phases.prepaint));
        cell(Some(frame.phases.paint));
        cell(Some(since(frame.draw_end)));
        cell(present.map(|present| since(present.present_start)));
        cell(present.map(|present| since(present.present_end)));
        cell(frame.refresh_interval);
        cell(present.and_then(|present| frame.work(present.present_start)));
        let missed = present.and_then(|present| frame.missed_refreshes(present.present_start));
        row.push(',');
        if let Some(missed) = missed {
            let _ = write!(row, "{missed}");
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use gpui::DrawPhases;

    use super::{FrameJoiner, HEADER};
    use gpui::{FrameEvent, FrameTiming, PresentTiming, WindowId};
    use std::time::{Duration, Instant};

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn drawn(anchor: Instant, window: u64, signal: u64) -> FrameEvent {
        FrameEvent::Draw(FrameTiming {
            window_id: WindowId::from(window),
            dirty_at: Some(anchor + ms(signal)),
            invalidations: 1,
            draw_start: anchor + ms(signal + 1),
            draw_end: anchor + ms(signal + 4),
            refresh_interval: Some(ms(7)),
            signal_at: Some(anchor + ms(signal)),
            phases: DrawPhases {
                request_layout: ms(1),
                prepaint: ms(1),
                paint: ms(1),
            },
        })
    }

    fn presented(anchor: Instant, window: u64, start: u64) -> FrameEvent {
        FrameEvent::Present(PresentTiming {
            window_id: WindowId::from(window),
            present_start: anchor + ms(start),
            present_end: anchor + ms(start + 1),
            animation_interval: None,
        })
    }

    #[test]
    fn a_drawn_frame_is_written_once_presented() {
        let anchor = Instant::now();
        let mut joiner = FrameJoiner::new(anchor);
        assert_eq!(joiner.push(drawn(anchor, 1, 10)), None);
        let row = joiner.push(presented(anchor, 1, 20)).unwrap();
        assert_eq!(row.split(',').count(), HEADER.split(',').count());
        // Its work runs from the signal at 10 ms to the present at 20 ms, which misses one 7 ms refresh.
        assert!(
            row.ends_with(",14.000,20.000,21.000,7.000,10.000,1"),
            "{row}"
        );
    }

    #[test]
    fn a_frame_never_presented_is_written_when_its_window_draws_again() {
        let anchor = Instant::now();
        let mut joiner = FrameJoiner::new(anchor);
        assert_eq!(joiner.push(drawn(anchor, 1, 10)), None);
        assert_eq!(joiner.push(drawn(anchor, 2, 11)), None);
        let row = joiner.push(drawn(anchor, 1, 17)).unwrap();
        assert!(row.ends_with(",14.000,,,7.000,,"), "{row}");
        assert_eq!(joiner.push(presented(anchor, 3, 20)), None);
    }
}
