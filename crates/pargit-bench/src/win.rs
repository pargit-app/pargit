//! The Windows calls the bench makes: finding windows, capturing them, scripted input, memory and the refresh rate.
//! Win32 calls are `unsafe`, so this module alone allows `unsafe` code, which the workspace denies,
//! and every block says why its call is sound.
#![allow(unsafe_code)]

use std::mem::{size_of, size_of_val, zeroed};
use std::ptr::{null, null_mut};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWM_TIMING_INFO, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetCompositionTimingInfo,
    DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DEVMODEW,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetDC,
    GetDIBits, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW,
    MonitorFromWindow, ReleaseDC, SelectObject,
};
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicAccountingInformation,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
};
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_sys::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
    QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GA_ROOT, GetAncestor, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, IsZoomed, MONITORINFOF_PRIMARY, SW_MAXIMIZE, SetCursorPos,
    SetForegroundWindow, ShowWindowAsync, WindowFromPoint,
};
use windows_sys::core::BOOL;

use crate::stats::{next_step, rates_match};

/// `PW_RENDERFULLCONTENT`: capture what DirectComposition draws, as GPUI and WPF windows do.
const RENDER_FULL_CONTENT: PRINT_WINDOW_FLAGS = 2;

/// Makes window sizes and positions real pixels.
/// Otherwise, on a display scaled above 100%, Windows reports them scaled down
/// while captures of the measured apps, which are DPI aware, come at full size.
pub fn become_dpi_aware() -> Result<()> {
    // SAFETY: a plain call with a predefined context.
    if unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) } == 0 {
        bail!("could not make the bench DPI aware");
    }
    Ok(())
}

/// The largest visible top-level window of process `pid`, once it has one.
pub fn wait_for_window(pid: u32, timeout: Duration) -> Result<Hwnd> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if let Some(window) = largest_window(pid) {
            return Ok(window);
        }
        thread::sleep(Duration::from_millis(5));
    }
    bail!("process {pid} showed no window within {timeout:?}")
}

/// A window handle, as a plain number so that it can cross threads.
#[derive(Clone, Copy, Debug)]
pub struct Hwnd(isize);

impl Hwnd {
    fn get(self) -> HWND {
        self.0 as HWND
    }
}

fn largest_window(pid: u32) -> Option<Hwnd> {
    struct Search {
        pid: u32,
        best: Option<(i64, isize)>,
    }
    unsafe extern "system" fn visit(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `search` is the `Search` that `largest_window` passed to `EnumWindows`, alive for the call.
        let search = unsafe { &mut *(search as *mut Search) };
        let mut owner = 0;
        // SAFETY: `window` comes from `EnumWindows`, and `owner` outlives the call.
        unsafe { GetWindowThreadProcessId(window, &mut owner) };
        // SAFETY: as above.
        if owner == search.pid && unsafe { IsWindowVisible(window) } != 0 {
            let rect = window_rect(Hwnd(window as isize));
            let area = i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top);
            if search.best.is_none_or(|(best, _)| area > best) {
                search.best = Some((area, window as isize));
            }
        }
        1
    }
    let mut search = Search { pid, best: None };
    // SAFETY: `visit` matches `WNDENUMPROC`, and `search` lives until `EnumWindows` returns.
    unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
    search
        .best
        .filter(|&(area, _)| area > 0)
        .map(|(_, window)| Hwnd(window))
}

fn window_rect(window: Hwnd) -> RECT {
    // SAFETY: RECT is plain data, and the call fills it.
    let mut rect: RECT = unsafe { zeroed() };
    // SAFETY: `rect` outlives the call; a stale handle only makes the call fail.
    unsafe { GetWindowRect(window.get(), &mut rect) };
    rect
}

/// A capture of a window: rows of `width` pixels, blue in the low byte.
#[derive(Clone)]
pub struct Capture {
    pub width: usize,
    pub pixels: Vec<u32>,
}

/// Maximizes `window`, so that every app draws the same area (ADR 0001, decision 6),
/// and returns the size it shows, without the invisible resize borders.
pub fn maximize(window: Hwnd, timeout: Duration) -> Result<(i32, i32)> {
    // The plain call waits for the app's UI thread, which may be busy or hung.
    // SAFETY: a plain call; a stale handle only makes it fail.
    unsafe { ShowWindowAsync(window.get(), SW_MAXIMIZE) };
    let start = Instant::now();
    // SAFETY: as above.
    while unsafe { IsZoomed(window.get()) } == 0 {
        if start.elapsed() > timeout {
            bail!("the window did not maximize within {timeout:?}");
        }
        thread::sleep(Duration::from_millis(5));
    }
    // SAFETY: RECT is plain data, and the call fills it.
    let mut rect: RECT = unsafe { zeroed() };
    // SAFETY: `rect` outlives the call, and the size given is its own.
    let read = unsafe {
        DwmGetWindowAttribute(
            window.get(),
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut rect as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
    };
    if read != 0 {
        bail!("could not read the window's visible size");
    }
    Ok((rect.right - rect.left, rect.bottom - rect.top))
}

pub fn capture(window: Hwnd) -> Option<Capture> {
    let rect = window_rect(window);
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    if width <= 0 || height <= 0 {
        return None;
    }
    // SAFETY: every handle is created and released here, in order, and the buffer is as large as the bitmap.
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let previous = SelectObject(memory, bitmap);
        let printed = PrintWindow(window.get(), memory, RENDER_FULL_CONTENT) != 0;
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..zeroed()
        };
        let mut pixels = vec![0u32; (width * height) as usize];
        SelectObject(memory, previous);
        let lines = GetDIBits(
            memory,
            bitmap,
            0,
            height as u32,
            pixels.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);
        (printed && lines == height).then_some(Capture {
            width: width as usize,
            pixels,
        })
    }
}

/// Brings `window` to the front and puts the pointer at a point given in fractions of its size.
/// Windows sends the wheel to the window under the pointer, so that window must be `window`.
/// It need not have the focus: Windows refuses to bring it to the front when the bench is not in front itself.
pub fn focus_and_point(window: Hwnd, x: f64, y: f64) -> Result<()> {
    let rect = window_rect(window);
    let pointer = POINT {
        x: rect.left + ((rect.right - rect.left) as f64 * x) as i32,
        y: rect.top + ((rect.bottom - rect.top) as f64 * y) as i32,
    };
    // SAFETY: plain calls; a stale handle only makes them fail.
    let under_pointer = unsafe {
        SetForegroundWindow(window.get());
        SetCursorPos(pointer.x, pointer.y);
        GetAncestor(WindowFromPoint(pointer), GA_ROOT)
    };
    if under_pointer.is_null() {
        bail!("no window is under the pointer where the scroll points");
    }
    if under_pointer != window.get() {
        let mut title = [0u16; 256];
        let mut owner = 0;
        // SAFETY: both buffers outlive the calls, and the length given is the title buffer's.
        let length = unsafe {
            GetWindowThreadProcessId(under_pointer, &mut owner);
            GetWindowTextW(under_pointer, title.as_mut_ptr(), title.len() as i32)
        };
        bail!(
            "a window of {} (process {owner}), titled {:?}, covers the app where the scroll points, so the wheel would go there",
            image_name(owner).unwrap_or_else(|| "an unknown program".to_owned()),
            String::from_utf16_lossy(&title[..length.max(0) as usize])
        );
    }
    Ok(())
}

/// Sends a wheel step of `delta` (120 is one notch; negative scrolls down) halfway between the display's refreshes
/// for `duration`, and returns the performance counter at the first and the last step.
/// Wherever a step lands next to a refresh, one frame gets no step and the next gets two,
/// and the app has nothing new to show for the first.
/// Steps timed by the display settings drift against the refreshes, since they give the rate only in whole hertz,
/// and steps timed by `DwmFlush` slip whenever a frame of the measured app does,
/// so the steps follow the compositor's own clock: its last vertical blank and its exact refresh period.
pub fn scroll(delta: i32, duration: Duration) -> Result<(u64, u64)> {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                // The field is unsigned, but the wheel reads it as a signed amount.
                mouseData: delta as u32,
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let end = performance_counter()
        + (duration.as_secs_f64() * performance_counter_frequency() as f64) as u64;
    // SAFETY: raises the timer resolution for the scroll and restores it below.
    unsafe { timeBeginPeriod(1) };
    let mut steps = None;
    let result = loop {
        // Read the clock before every step, so that the steps follow it however long the scroll.
        let timing = match compositor_timing() {
            Ok(timing) => timing,
            Err(error) => break Err(error),
        };
        let step = next_step(
            timing.qpcVBlank,
            timing.qpcRefreshPeriod,
            performance_counter(),
        );
        if step >= end {
            break Ok(());
        }
        wait_until(step);
        // SAFETY: `input` is a valid mouse input that outlives the call.
        unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
        let sent = performance_counter();
        steps = Some((steps.map_or(sent, |(first, _)| first), sent));
    };
    // SAFETY: pairs with `timeBeginPeriod` above.
    unsafe { timeEndPeriod(1) };
    result?;
    steps.context("the scroll was too short for a single step")
}

/// Sleeps until about two milliseconds before the performance counter reaches `deadline`, then spins,
/// since a sleep can overshoot by a millisecond.
fn wait_until(deadline: u64) {
    let margin = 2 * performance_counter_frequency() / 1000;
    let now = performance_counter();
    if deadline > now + margin {
        let ticks = deadline - now - margin;
        thread::sleep(Duration::from_secs_f64(
            ticks as f64 / performance_counter_frequency() as f64,
        ));
    }
    while performance_counter() < deadline {
        std::hint::spin_loop();
    }
}

pub fn performance_counter() -> u64 {
    let mut count = 0;
    // SAFETY: `count` outlives the call, which cannot fail on Windows XP and later.
    unsafe { QueryPerformanceCounter(&mut count) };
    count as u64
}

pub fn performance_counter_frequency() -> u64 {
    let mut frequency = 0;
    // SAFETY: as for `performance_counter`.
    unsafe { QueryPerformanceFrequency(&mut frequency) };
    frequency as u64
}

/// The refresh interval in milliseconds of the display that shows most of `window`, as the desktop compositor counts it.
/// The display settings give the rate in whole hertz, so 143.98 Hz reads as 143,
/// and only the compositor gives the exact interval.
pub fn refresh_interval_ms(window: Hwnd) -> Result<f64> {
    // SAFETY: MONITORINFOEXW is plain data; `cbSize` tells the call which version it is.
    let mut monitor: MONITORINFOEXW = unsafe { zeroed() };
    monitor.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: DEVMODEW is plain data; `dmSize` tells the call which version it is.
    let mut mode: DEVMODEW = unsafe { zeroed() };
    mode.dmSize = size_of::<DEVMODEW>() as u16;
    // SAFETY: `monitor` and `mode` outlive the calls, and the device name the first fills ends in a null.
    let read = unsafe {
        let handle = MonitorFromWindow(window.get(), MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(
            handle,
            &mut monitor as *mut MONITORINFOEXW as *mut MONITORINFO,
        ) != 0
            && EnumDisplaySettingsW(monitor.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode)
                != 0
    };
    if !read || mode.dmDisplayFrequency <= 1 {
        bail!("could not read the display's refresh rate");
    }
    // The scroll's steps follow the compositor's vertical blanks, which are the primary display's.
    if monitor.monitorInfo.dwFlags & MONITORINFOF_PRIMARY == 0 {
        bail!(
            "the app's window is not on the primary display; move it there and run the bench again"
        );
    }
    let compositor = compositor_refresh_interval_ms()?;
    let display_hertz = f64::from(mode.dmDisplayFrequency);
    if !rates_match(1000. / compositor, display_hertz) {
        bail!(
            "the primary display runs at {display_hertz} Hz, but the compositor at {:.2} Hz",
            1000. / compositor
        );
    }
    Ok(compositor)
}

fn compositor_refresh_interval_ms() -> Result<f64> {
    let timing = compositor_timing()?;
    Ok(timing.qpcRefreshPeriod as f64 * 1000. / performance_counter_frequency() as f64)
}

/// The compositor's clock, which runs at the primary display's refresh rate.
fn compositor_timing() -> Result<DWM_TIMING_INFO> {
    // SAFETY: DWM_TIMING_INFO is plain data; `cbSize` tells the call which version it is.
    let mut timing: DWM_TIMING_INFO = unsafe { zeroed() };
    timing.cbSize = size_of::<DWM_TIMING_INFO>() as u32;
    // SAFETY: `timing` outlives the call; since Windows 8.1 the window must be null.
    if unsafe { DwmGetCompositionTimingInfo(std::ptr::null_mut(), &mut timing) } != 0
        || timing.qpcRefreshPeriod == 0
    {
        bail!("could not read the compositor's refresh timing");
    }
    Ok(timing)
}

/// A job that holds the app and every process it starts, such as git, to add up their CPU time.
/// Dropping it ends them all.
pub struct Job(HANDLE);

impl Job {
    /// Puts process `pid` in a new job.
    /// Processes it started before this call stay out of the job.
    pub fn holding(pid: u32) -> Result<Job> {
        // SAFETY: both arguments may be null; the handle is checked below.
        let job = Job(unsafe { CreateJobObjectW(null(), null()) });
        if job.0.is_null() {
            bail!("could not create a job object");
        }
        // An app that starts a process outside its job, as an updater may, would fail to without the first flag.
        // The second ends the git processes a stopped app leaves running, which would load the next launch.
        // SAFETY: the struct is plain data, and all zeros sets no other limit.
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_BREAKAWAY_OK | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: `limits` outlives the call, and the size is its own.
        let limited = unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )
        };
        if limited == 0 {
            bail!("could not set the job's limits");
        }
        // SAFETY: the handle is checked and closed below.
        let process = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
        if process.is_null() {
            bail!("could not open process {pid}");
        }
        // SAFETY: both handles were opened above.
        let assigned = unsafe { AssignProcessToJobObject(job.0, process) };
        // SAFETY: `process` is a handle opened above.
        unsafe { CloseHandle(process) };
        if assigned == 0 {
            bail!("could not put process {pid} in a job");
        }
        Ok(job)
    }

    /// The CPU time the job's processes have used so far, in user and kernel mode,
    /// including processes that have exited.
    pub fn cpu_time(&self) -> Result<Duration> {
        // SAFETY: the struct is plain data.
        let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { zeroed() };
        // SAFETY: `info` outlives the call, and the size is its own.
        let read = unsafe {
            QueryInformationJobObject(
                self.0,
                JobObjectBasicAccountingInformation,
                (&raw mut info).cast(),
                size_of_val(&info) as u32,
                null_mut(),
            )
        };
        if read == 0 {
            bail!("could not read the job's CPU time");
        }
        // The times count 100 ns ticks.
        let ticks = u64::try_from(info.TotalUserTime + info.TotalKernelTime)?;
        Ok(Duration::from_nanos(ticks * 100))
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle was opened in `holding`.
        unsafe { CloseHandle(self.0) };
    }
}

/// The path of the program that process `pid` runs.
fn image_name(pid: u32) -> Option<String> {
    // SAFETY: the handle is checked and closed below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: `path` and `length` outlive the call, and `length` gives the buffer's size.
    let read = unsafe { QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length) };
    // SAFETY: `process` is a handle opened above.
    unsafe { CloseHandle(process) };
    (read != 0).then(|| String::from_utf16_lossy(&path[..length as usize]))
}

/// Memory of process `pid`: private bytes, and the working set.
pub fn memory(pid: u32) -> Result<(u64, u64)> {
    // SAFETY: the handle is checked and closed below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        bail!("could not open process {pid}");
    }
    // SAFETY: PROCESS_MEMORY_COUNTERS_EX is plain data, and `cb` gives its size.
    let mut counters: PROCESS_MEMORY_COUNTERS_EX = unsafe { zeroed() };
    counters.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: the EX struct starts with the base struct, which is what the call takes.
    let ok = unsafe {
        GetProcessMemoryInfo(
            process,
            &mut counters as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
            counters.cb,
        )
    };
    // SAFETY: `process` is a handle opened above.
    unsafe { CloseHandle(process) };
    if ok == 0 {
        bail!("could not read the memory of process {pid}");
    }
    Ok((counters.PrivateUsage as u64, counters.WorkingSetSize as u64))
}
