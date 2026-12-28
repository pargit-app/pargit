//! Numbers from measured times, kept apart from Windows so that they are tested on every platform.

/// One frame from a PresentMon capture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The swap chain the frame was presented to; an app may present to several.
    pub swap_chain: u64,
    /// When the app started presenting the frame, in performance-counter ticks.
    pub presented_at: u64,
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

/// Whether the compositor's exact rate is the display's, which the display settings give in whole hertz:
/// rounded down by up to one, and measured by the compositor a hair either side of a whole rate.
pub fn rates_match(compositor_hertz: f64, display_hertz: f64) -> bool {
    (-0.05..1.).contains(&(compositor_hertz - display_hertz))
}

/// The first point after `now` that lies half a refresh `period` past a vertical blank at `vertical_blank`,
/// all in performance-counter ticks.
pub fn next_step(vertical_blank: u64, period: u64, now: u64) -> u64 {
    let first = vertical_blank + period / 2;
    if now < first {
        return first;
    }
    first + ((now - first) / period + 1) * period
}

/// When an app counts as done loading: the start of the first window of `window_ms`
/// in which it used at most `share` of one core (ADR 0001, decision 6).
/// `samples` are pairs of wall time and the app's CPU time, both in milliseconds, in order.
pub fn settled_at(samples: &[(f64, f64)], window_ms: f64, share: f64) -> Option<f64> {
    samples
        .iter()
        .enumerate()
        .find_map(|(index, &(start, cpu_at_start))| {
            let &(end, cpu_at_end) = samples[index..]
                .iter()
                .find(|&&(wall, _)| wall - start >= window_ms)?;
            (cpu_at_end - cpu_at_start <= share * (end - start)).then_some(start)
        })
}

pub fn missed_refresh_threshold(refresh_ms: f64) -> f64 {
    refresh_ms * 1.5
}

/// Scroll statistics over the frames presented between `start` and `end`, one for each swap chain,
/// since each has its own display intervals; the one that displayed the most frames comes first (ADR 0001, decision 6).
pub fn scroll_stats(frames: &[Frame], start: u64, end: u64, refresh_ms: f64) -> Vec<ScrollStats> {
    let mut swap_chains: Vec<u64> = frames
        .iter()
        .filter(|frame| (start..=end).contains(&frame.presented_at))
        .map(|frame| frame.swap_chain)
        .collect();
    swap_chains.sort_unstable();
    swap_chains.dedup();
    let mut stats: Vec<ScrollStats> = swap_chains
        .into_iter()
        .map(|swap_chain| swap_chain_stats(frames, swap_chain, start, end, refresh_ms))
        .collect();
    stats.sort_by_key(|stats| std::cmp::Reverse(stats.displayed));
    stats
}

fn swap_chain_stats(
    frames: &[Frame],
    swap_chain: u64,
    start: u64,
    end: u64,
    refresh_ms: f64,
) -> ScrollStats {
    let in_scroll: Vec<&Frame> = frames
        .iter()
        .filter(|frame| {
            frame.swap_chain == swap_chain && (start..=end).contains(&frame.presented_at)
        })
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

    fn frame(presented_at: u64, ms: f64) -> Frame {
        Frame {
            swap_chain: 1,
            presented_at,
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
        let stats = scroll_stats(&frames, 0, 100, refresh)[0];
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
        let stats = scroll_stats(&frames, 10, 100, 7.)[0];
        assert_eq!((stats.displayed, stats.dropped, stats.missed), (2, 1, 0));
        assert!(stats.p99_on_time(7.));
    }

    #[test]
    fn swap_chains_are_counted_apart_and_the_one_that_displayed_the_most_comes_first() {
        let on = |swap_chain, presented_at, ms| Frame {
            swap_chain,
            ..frame(presented_at, ms)
        };
        // Merged, the two chains would read as five displayed frames, two of them on time.
        let frames = [
            on(1, 10, 14.),
            on(2, 11, 7.),
            on(1, 20, 14.),
            on(2, 21, 7.),
            on(1, 30, 14.),
            on(1, 40, 14.),
        ];
        let stats = scroll_stats(&frames, 0, 100, 7.);
        let counts: Vec<_> = stats
            .iter()
            .map(|chain| (chain.displayed, chain.missed))
            .collect();
        assert_eq!(counts, [(3, 3), (1, 0)]);
        assert!(scroll_stats(&frames, 50, 100, 7.).is_empty());
    }

    #[test]
    fn a_rate_rounded_down_to_whole_hertz_matches_and_another_display_does_not() {
        assert!(rates_match(143.98, 143.));
        assert!(rates_match(59.94, 59.));
        assert!(rates_match(59.9999, 60.));
        assert!(rates_match(60.0001, 60.));
        assert!(!rates_match(144., 60.));
        assert!(!rates_match(59.94, 60.));
    }

    #[test]
    fn steps_fall_half_a_period_past_a_vertical_blank_and_always_after_now() {
        assert_eq!(next_step(1000, 100, 900), 1050);
        assert_eq!(next_step(1000, 100, 1050), 1150);
        assert_eq!(next_step(1000, 100, 1149), 1150);
        // A late wake skips the steps it missed instead of sending them at once.
        assert_eq!(next_step(1000, 100, 1420), 1450);
    }

    #[test]
    fn an_app_settles_at_the_start_of_its_first_quiet_window() {
        // Busy for 300 ms at a full core, then quiet, sampled every 100 ms.
        let samples: Vec<(f64, f64)> = (0..=20)
            .map(|step| {
                let wall = f64::from(step) * 100.;
                (wall, wall.min(300.))
            })
            .collect();
        assert_eq!(settled_at(&samples, 1000., 0.02), Some(300.));
        // A window that has not run its full length yet does not count.
        assert_eq!(settled_at(&samples[..12], 1000., 0.02), None);
    }

    #[test]
    fn a_trickle_above_the_share_keeps_an_app_loading() {
        let samples: Vec<(f64, f64)> = (0..=30)
            .map(|step| (f64::from(step) * 100., f64::from(step) * 5.))
            .collect();
        assert_eq!(settled_at(&samples, 1000., 0.02), None);
        assert_eq!(settled_at(&samples, 1000., 0.06), Some(0.));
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
