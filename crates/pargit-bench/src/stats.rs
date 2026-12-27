//! Numbers from measured times, kept apart from Windows so that they are tested on every platform.

/// One frame from a PresentMon capture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// When the app started presenting the frame, in performance-counter ticks.
    pub qpc: u64,
    /// Whether the frame never reached the screen.
    pub dropped: bool,
    /// Time since the previous frame reached the screen, in milliseconds.
    pub ms_between_display_change: f64,
}

/// How smooth a scripted scroll was (ADR 0001, decision 6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollStats {
    /// Frames that reached the screen, not counting the first, whose interval reaches back before the scroll.
    pub displayed: usize,
    pub dropped: usize,
    /// Displayed frames that came more than one and a half refresh intervals after the one before.
    pub missed: usize,
    pub p50_ms: f64,
    pub p99_ms: f64,
}

impl ScrollStats {
    pub fn missed_share(&self) -> f64 {
        if self.displayed == 0 {
            return 0.;
        }
        self.missed as f64 / self.displayed as f64
    }

    /// Whether the p99 frame reached the screen without missing a refresh.
    pub fn p99_on_time(&self, refresh_ms: f64) -> bool {
        self.p99_ms <= missed_refresh_threshold(refresh_ms)
    }
}

pub fn missed_refresh_threshold(refresh_ms: f64) -> f64 {
    refresh_ms * 1.5
}

/// Scroll statistics over the frames presented between `start_qpc` and `end_qpc`.
pub fn scroll_stats(
    frames: &[Frame],
    start_qpc: u64,
    end_qpc: u64,
    refresh_ms: f64,
) -> ScrollStats {
    let in_scroll: Vec<&Frame> = frames
        .iter()
        .filter(|frame| (start_qpc..=end_qpc).contains(&frame.qpc))
        .collect();
    let dropped = in_scroll.iter().filter(|frame| frame.dropped).count();
    let mut intervals: Vec<f64> = in_scroll
        .iter()
        .filter(|frame| !frame.dropped && frame.ms_between_display_change > 0.)
        .skip(1)
        .map(|frame| frame.ms_between_display_change)
        .collect();
    intervals.sort_by(f64::total_cmp);
    let threshold = missed_refresh_threshold(refresh_ms);
    ScrollStats {
        displayed: intervals.len(),
        dropped,
        missed: intervals
            .iter()
            .filter(|&&interval| interval > threshold)
            .count(),
        p50_ms: percentile(&intervals, 50.),
        p99_ms: percentile(&intervals, 99.),
    }
}

/// The nearest-rank percentile of sorted values, or 0 for none.
pub fn percentile(sorted: &[f64], percent: f64) -> f64 {
    if sorted.is_empty() {
        return 0.;
    }
    let rank = (percent / 100. * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

pub fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    match sorted.len() {
        0 => 0.,
        len if len % 2 == 1 => sorted[len / 2],
        len => (sorted[len / 2 - 1] + sorted[len / 2]) / 2.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(qpc: u64, ms: f64) -> Frame {
        Frame {
            qpc,
            dropped: false,
            ms_between_display_change: ms,
        }
    }

    #[test]
    fn frames_late_by_more_than_half_a_refresh_are_missed() {
        let refresh = 7.;
        // The first frame's 900 ms reaches back to before the scroll and is not counted.
        let frames = [
            frame(10, 900.),
            frame(20, 7.),
            frame(30, 10.4),
            frame(40, 10.6),
            frame(50, 14.),
        ];
        let stats = scroll_stats(&frames, 0, 100, refresh);
        assert_eq!(stats.displayed, 4);
        assert_eq!(stats.missed, 2);
        assert_eq!(stats.missed_share(), 0.5);
        assert_eq!(stats.p99_ms, 14.);
        assert!(!stats.p99_on_time(refresh));
    }

    #[test]
    fn only_frames_inside_the_scroll_count_and_dropped_ones_are_counted_apart() {
        let mut dropped = frame(35, 0.);
        dropped.dropped = true;
        let frames = [
            frame(5, 50.),
            frame(20, 7.),
            frame(30, 7.),
            dropped,
            frame(40, 7.),
            frame(200, 80.),
        ];
        let stats = scroll_stats(&frames, 10, 100, 7.);
        assert_eq!((stats.displayed, stats.dropped, stats.missed), (2, 1, 0));
        assert!(stats.p99_on_time(7.));
    }

    #[test]
    fn percentiles_and_medians_use_the_nearest_rank() {
        let values: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(percentile(&values, 99.), 99.);
        assert_eq!(percentile(&values, 50.), 50.);
        assert_eq!(percentile(&[], 99.), 0.);
        assert_eq!(median(&[3., 1., 2.]), 2.);
        assert_eq!(median(&[4., 1., 2., 3.]), 2.5);
    }
}
