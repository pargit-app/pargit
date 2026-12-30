//! Settings Pargit reads from the operating system.
//! Win32 calls are `unsafe`, so this module alone allows `unsafe` code, which the workspace denies,
//! and every block says why its call is sound.
#![allow(unsafe_code)]

/// Whether the user turned animations off: on Windows, the Animation effects setting
/// (Settings > Accessibility > Visual effects).
/// GPUI does not read it, so Pargit hands it to `App::set_reduce_motion`, which GPUI's animations honor.
#[cfg(windows)]
pub fn animations_off() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL through the third argument,
    // which points at `enabled`, a live BOOL.
    let read = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
    };
    read != 0 && enabled == 0
}

#[cfg(not(windows))]
pub fn animations_off() -> bool {
    false
}
