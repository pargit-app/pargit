//! Runs one app the way ADR 0001, decision 6 describes: warm launches, memory, and a scripted scroll under PresentMon.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};

use crate::presentmon::parse_frames;
use crate::rows::{COLORED_SHARE, ROWS_SHOWN_SHARE, Region, bmp, colored_share, drawn_share};
use crate::stats::{ScrollStats, median, scroll_stats, settled_at};
use crate::win;

/// An app to measure, and where its window shows commit rows.
pub struct App {
    pub name: &'static str,
    pub exe: PathBuf,
    pub args: Vec<OsString>,
    /// Where the commit rows appear, or the diff's code, for telling when they are shown.
    pub rows: Region,
    /// Whether to wait, after the rows are shown, for syntax colors in the same region.
    pub colored: bool,
    /// Where the pointer rests during the scroll, over the commit rows, in fractions of the window.
    pub pointer: (f64, f64),
}

pub struct Options {
    /// Launches whose startup is measured; one more comes first and is discarded.
    pub launches: usize,
    /// How long the app rests after its whole history has loaded before its memory is read.
    pub settle: Duration,
    pub scroll: Duration,
    /// The wheel step sent on every refresh; 120 is one notch.
    pub wheel_delta: i32,
    pub presentmon: PathBuf,
    pub out: PathBuf,
}

pub struct Report {
    /// The refresh interval of the display that showed the app.
    pub refresh_ms: f64,
    /// The maximized window's width and height, in which memory and the scroll were measured.
    pub size: (i32, i32),
    pub window_ms: f64,
    pub rows_ms: f64,
    /// When syntax colors showed, if the app was asked to wait for them.
    pub colored_ms: Option<f64>,
    /// When the app's CPU use settled after the first rows, taken as the whole history loaded.
    pub history_ms: f64,
    pub private_bytes: u64,
    pub working_set: u64,
    /// One for each swap chain, the one that displayed the most frames first.
    pub scroll: Vec<ScrollStats>,
}

const WINDOW_TIMEOUT: Duration = Duration::from_secs(30);
const ROWS_TIMEOUT: Duration = Duration::from_secs(120);
const MAXIMIZE_TIMEOUT: Duration = Duration::from_secs(5);
const CAPTURE_INTERVAL: Duration = Duration::from_millis(10);
const HISTORY_TIMEOUT: Duration = Duration::from_secs(300);
const CPU_SAMPLE_INTERVAL: Duration = Duration::from_millis(50);
/// The app counts as done loading once it uses at most `QUIET_SHARE` of one core for `QUIET_WINDOW` (ADR 0001, decision 6).
/// Windows charges CPU time at clock interrupts, every 15.6 ms unless a program raises the timer rate,
/// so a window's reading can be a tick off.
pub const QUIET_WINDOW: Duration = Duration::from_secs(1);
pub const QUIET_SHARE: f64 = 0.02;
/// How long PresentMon gets to start its trace session before the scroll starts.
const PRESENTMON_START: Duration = Duration::from_secs(2);

pub fn measure(app: &App, options: &Options) -> Result<Report> {
    // A second launch of Fork hands its arguments to the instance already running and exits.
    if is_running(&app.exe)? {
        bail!("{} is already running; close it first", app.exe.display());
    }
    let mut window_times = Vec::new();
    let mut rows_times = Vec::new();
    let mut colored_times = Vec::new();
    let mut history_times = Vec::new();
    let mut kept = None;
    for launch in 0..=options.launches {
        let Launch {
            child,
            job,
            window,
            start,
            window_time,
            rows_time,
            colored_time,
            shown,
        } = launch_until_rows(app, &options.out)?;
        let history_time = match wait_until_settled(&job, start) {
            Ok(time) => time,
            Err(error) => {
                stop(child);
                return Err(error.context(format!("{} launch {launch} never settled", app.name)));
            }
        };
        eprintln!(
            "{}: launch {launch}: window after {window_time:.0} ms, rows after {rows_time:.0} ms, \
             {}whole history after {history_time:.0} ms{}",
            app.name,
            colored_time.map_or(String::new(), |time| format!("colors after {time:.0} ms, ")),
            if launch == 0 { " (discarded)" } else { "" }
        );
        if launch > 0 {
            window_times.push(window_time);
            rows_times.push(rows_time);
            colored_times.extend(colored_time);
            history_times.push(history_time);
        }
        if launch == options.launches {
            kept = Some((child, job, window, shown));
        } else {
            stop(child);
        }
    }
    let (child, _job, window, shown) = kept.context("no launch")?;
    // The capture that counted as rows shown, to check by eye that it shows rows.
    // Startup is measured at each app's own window size, and the rest maximized.
    let report = save_capture(&shown, &options.out, app, "rows")
        .and_then(|()| win::maximize(window, MAXIMIZE_TIMEOUT))
        .and_then(|size| Ok((size, win::refresh_interval_ms(window)?)))
        .and_then(|(size, refresh_ms)| {
            let (private_bytes, working_set, scroll) =
                measure_running(app, options, refresh_ms, &child, window)?;
            Ok((size, refresh_ms, private_bytes, working_set, scroll))
        });
    stop(child);
    let (size, refresh_ms, private_bytes, working_set, scroll) = report?;
    Ok(Report {
        refresh_ms,
        size,
        window_ms: median(&window_times),
        rows_ms: median(&rows_times),
        colored_ms: app.colored.then(|| median(&colored_times)),
        history_ms: median(&history_times),
        private_bytes,
        working_set,
        scroll,
    })
}

/// Waits until the CPU use of the app and the processes it started settles,
/// and returns when it did, in milliseconds since `start`.
fn wait_until_settled(job: &win::Job, start: Instant) -> Result<f64> {
    let mut samples: Vec<(f64, f64)> = Vec::new();
    while start.elapsed() < HISTORY_TIMEOUT {
        samples.push((ms(start.elapsed()), ms(job.cpu_time()?)));
        if let Some(settled) = settled_at(&samples, ms(QUIET_WINDOW), QUIET_SHARE) {
            return Ok(settled);
        }
        // `settled_at` has tested every window that has run its full length, so their starts can go.
        let newest = samples.last().map_or(0., |&(wall, _)| wall);
        let tested = samples
            .iter()
            .take_while(|&&(wall, _)| newest - wall >= ms(QUIET_WINDOW))
            .count();
        samples.drain(..tested);
        thread::sleep(CPU_SAMPLE_INTERVAL);
    }
    bail!("its CPU use did not settle within {HISTORY_TIMEOUT:?}")
}

struct Launch {
    child: Child,
    /// Holds the app and the processes it starts, and ends them all when dropped.
    job: win::Job,
    window: win::Hwnd,
    start: Instant,
    window_time: f64,
    rows_time: f64,
    colored_time: Option<f64>,
    /// The capture that counted as rows shown.
    shown: win::Capture,
}

fn launch_until_rows(app: &App, out: &Path) -> Result<Launch> {
    let start = Instant::now();
    let child = Command::new(&app.exe)
        .args(&app.args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("starting {}", app.exe.display()))?;
    let job = match win::Job::holding(child.id()) {
        Ok(job) => job,
        Err(error) => {
            stop(child);
            return Err(error);
        }
    };
    let window = match win::wait_for_window(child.id(), WINDOW_TIMEOUT) {
        Ok(window) => window,
        Err(error) => {
            stop(child);
            return Err(error);
        }
    };
    let window_time = start.elapsed();
    let shown = match wait_for_capture(window, start, |capture| {
        drawn_share(&capture.pixels, capture.width, app.rows) >= ROWS_SHOWN_SHARE
    }) {
        Ok(shown) => shown,
        Err(last) => {
            stop(child);
            return Err(no_capture(app, "rows", last, out));
        }
    };
    if app.colored {
        // Shows whether the colors came after the text, or with it.
        eprintln!(
            "{}: {:.2}% of the code was colored text when it was first drawn",
            app.name,
            colored_share(&shown.1.pixels, shown.1.width, app.rows) * 100.
        );
    }
    let colored = if app.colored {
        match wait_for_capture(window, start, |capture| {
            colored_share(&capture.pixels, capture.width, app.rows) >= COLORED_SHARE
        }) {
            Ok(colored) => Some(colored),
            Err(last) => {
                stop(child);
                return Err(no_capture(app, "syntax colors", last, out));
            }
        }
    } else {
        None
    };
    if let Some((_, capture)) = &colored {
        save_capture(capture, out, app, "colored")?;
    }
    Ok(Launch {
        child,
        job,
        window,
        start,
        window_time: ms(window_time),
        rows_time: ms(shown.0),
        colored_time: colored.map(|(time, _)| ms(time)),
        shown: shown.1,
    })
}

/// Captures the window until `done` holds for a capture, and returns when that capture began, since `start`, with the capture.
/// On a timeout it returns the last capture, if any.
fn wait_for_capture(
    window: win::Hwnd,
    start: Instant,
    done: impl Fn(&win::Capture) -> bool,
) -> Result<(Duration, win::Capture), Option<win::Capture>> {
    let mut last = None;
    while start.elapsed() < ROWS_TIMEOUT {
        // Read before the capture, since capturing and counting a large window take milliseconds.
        let captured_at = start.elapsed();
        if let Some(capture) = win::capture(window) {
            if done(&capture) {
                return Ok((captured_at, capture));
            }
            last = Some(capture);
        }
        thread::sleep(CAPTURE_INTERVAL);
    }
    Err(last)
}

fn no_capture(app: &App, what: &str, last: Option<win::Capture>, out: &Path) -> anyhow::Error {
    if let Some(capture) = last
        && let Err(error) = save_capture(&capture, out, app, "rows")
    {
        return error;
    }
    anyhow::anyhow!(
        "{} showed no {what} within {ROWS_TIMEOUT:?}; its last capture is in {}",
        app.name,
        out.display()
    )
}

fn measure_running(
    app: &App,
    options: &Options,
    refresh_ms: f64,
    child: &Child,
    window: win::Hwnd,
) -> Result<(u64, u64, Vec<ScrollStats>)> {
    thread::sleep(options.settle);
    let (private_bytes, working_set) = win::memory(child.id())?;

    win::focus_and_point(window, app.pointer.0, app.pointer.1)?;
    let csv = options.out.join(format!("{}-presentmon.csv", app.name));
    // PresentMon writes no file when it sees no frames, and an old one would then be read.
    if csv.exists() {
        std::fs::remove_file(&csv).with_context(|| format!("removing {}", csv.display()))?;
    }
    let capture_seconds = (PRESENTMON_START + options.scroll + Duration::from_secs(1))
        .as_secs()
        .to_string();
    let mut presentmon = Command::new(&options.presentmon)
        .args([
            "--process_id",
            &child.id().to_string(),
            "--v1_metrics",
            "--qpc_time",
        ])
        .args([
            "--no_console_stats",
            "--stop_existing_session",
            "--session_name",
            "pargit-bench",
        ])
        .args([
            "--timed",
            &capture_seconds,
            "--terminate_after_timed",
            "--output_file",
        ])
        .arg(&csv)
        .stdout(Stdio::null())
        .spawn()
        .with_context(|| format!("starting {}", options.presentmon.display()))?;
    thread::sleep(PRESENTMON_START);
    // A negative step scrolls down, through the history.
    let (first, last) = win::scroll(-options.wheel_delta.abs(), options.scroll)?;
    let status = presentmon.wait()?;
    if !status.success() {
        bail!(
            "PresentMon failed ({status}); it needs the Performance Log Users group or administrator rights (ROADMAP.md)"
        );
    }
    let frames = parse_frames(&read(&csv)?)?;
    // Frames presented up to two refreshes after the last step still answer it.
    let end = last + (2. * refresh_ms / 1000. * win::performance_counter_frequency() as f64) as u64;
    let scroll = scroll_stats(&frames, first, end, refresh_ms);
    if scroll.first().is_none_or(|chain| chain.displayed == 0) {
        bail!("{} showed no frames during the scroll", app.name);
    }
    Ok((private_bytes, working_set, scroll))
}

/// Saves `capture` as `<app>-<what>.bmp`, to check by eye what was counted.
fn save_capture(capture: &win::Capture, out: &Path, app: &App, what: &str) -> Result<()> {
    let path = out.join(format!("{}-{what}.bmp", app.name));
    std::fs::write(&path, bmp(&capture.pixels, capture.width))
        .with_context(|| format!("writing {}", path.display()))
}

fn is_running(exe: &Path) -> Result<bool> {
    let name = exe
        .file_name()
        .context("the app's path has no file name")?
        .to_string_lossy()
        .to_ascii_lowercase();
    let output = Command::new("tasklist")
        .args(["/NH", "/FI"])
        .arg(format!("IMAGENAME eq {name}"))
        .output()
        .context("running tasklist")?;
    // Each listed process starts with its image name; with none, tasklist prints a note instead.
    let listed = format!("{name} ");
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line.to_ascii_lowercase().starts_with(&listed)))
}

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
}

fn stop(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.
}
