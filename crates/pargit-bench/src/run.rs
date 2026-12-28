//! Runs one app the way ADR 0001, decision 6 describes: warm launches, memory, and a scripted scroll under PresentMon.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};

use crate::presentmon::parse_frames;
use crate::rows::{ROWS_SHOWN_SHARE, Region, bmp, drawn_share};
use crate::stats::{ScrollStats, median, scroll_stats};
use crate::win;

/// An app to measure, and where its window shows commit rows.
pub struct App {
    pub name: &'static str,
    pub exe: PathBuf,
    pub args: Vec<OsString>,
    /// Where the commit rows appear, for telling when they are shown.
    pub rows: Region,
    /// Where the pointer rests during the scroll, over the commit rows, in fractions of the window.
    pub pointer: (f64, f64),
}

pub struct Options {
    /// Launches whose startup is measured; one more comes first and is discarded.
    pub launches: usize,
    /// How long the app rests after its rows show before its memory is read.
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
    pub private_bytes: u64,
    pub working_set: u64,
    /// One for each swap chain, the one that displayed the most frames first.
    pub scroll: Vec<ScrollStats>,
}

const WINDOW_TIMEOUT: Duration = Duration::from_secs(30);
const ROWS_TIMEOUT: Duration = Duration::from_secs(120);
const MAXIMIZE_TIMEOUT: Duration = Duration::from_secs(5);
const CAPTURE_INTERVAL: Duration = Duration::from_millis(10);
/// How long PresentMon gets to start its trace session before the scroll starts.
const PRESENTMON_START: Duration = Duration::from_secs(2);

pub fn measure(app: &App, options: &Options) -> Result<Report> {
    // A second launch of Fork hands its arguments to the instance already running and exits.
    if is_running(&app.exe)? {
        bail!("{} is already running; close it first", app.exe.display());
    }
    let mut window_times = Vec::new();
    let mut rows_times = Vec::new();
    let mut kept = None;
    for launch in 0..=options.launches {
        let (child, window, window_time, rows_time, shown) = launch_until_rows(app, &options.out)?;
        eprintln!(
            "{}: launch {launch}: window after {window_time:.0} ms, rows after {rows_time:.0} ms{}",
            app.name,
            if launch == 0 { " (discarded)" } else { "" }
        );
        if launch > 0 {
            window_times.push(window_time);
            rows_times.push(rows_time);
        }
        if launch == options.launches {
            kept = Some((child, window, shown));
        } else {
            stop(child);
        }
    }
    let (child, window, shown) = kept.context("no launch")?;
    // The capture that counted as rows shown, to check by eye that it shows rows.
    // Startup is measured at each app's own window size, and the rest maximized.
    let report = save_capture(&shown, &options.out, app)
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
        private_bytes,
        working_set,
        scroll,
    })
}

fn launch_until_rows(app: &App, out: &Path) -> Result<(Child, win::Hwnd, f64, f64, win::Capture)> {
    let start = Instant::now();
    let child = Command::new(&app.exe)
        .args(&app.args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("starting {}", app.exe.display()))?;
    let window = match win::wait_for_window(child.id(), WINDOW_TIMEOUT) {
        Ok(window) => window,
        Err(error) => {
            stop(child);
            return Err(error);
        }
    };
    let window_time = start.elapsed();
    let mut last = None;
    while start.elapsed() < ROWS_TIMEOUT {
        // Read before the capture, since capturing and counting a large window take milliseconds.
        let captured_at = start.elapsed();
        if let Some(capture) = win::capture(window) {
            if drawn_share(&capture.pixels, capture.width, app.rows) >= ROWS_SHOWN_SHARE {
                return Ok((child, window, ms(window_time), ms(captured_at), capture));
            }
            last = Some(capture);
        }
        thread::sleep(CAPTURE_INTERVAL);
    }
    stop(child);
    if let Some(capture) = last {
        save_capture(&capture, out, app)?;
    }
    bail!(
        "{} showed no rows within {ROWS_TIMEOUT:?}; its last capture is in {}",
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
    let refresh = Duration::from_secs_f64(refresh_ms / 1000.);
    // A negative step scrolls down, through the history.
    let (first, last) = win::scroll(-options.wheel_delta.abs(), refresh, options.scroll);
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

fn save_capture(capture: &win::Capture, out: &Path, app: &App) -> Result<()> {
    let path = out.join(format!("{}-rows.bmp", app.name));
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
