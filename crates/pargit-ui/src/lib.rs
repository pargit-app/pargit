//! GPUI views for Pargit.
//!
//! Views render state from `pargit-core` and forward input to it.
//! GPUI and GPUI Kit come from `vendor/gpui-kit` (see `docs/decisions/0001-ui-stack-gpui.md`).

#[cfg(any(feature = "frame-timing", test))]
pub mod frame_timing;
pub mod graph_view;

use std::path::PathBuf;

use gpui_kit::*;

use crate::graph_view::GraphView;

/// Opens a window on the commit graph of the repository at `path`,
/// and runs the event loop until the application quits.
pub fn run(path: PathBuf) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            #[cfg(feature = "frame-timing")]
            frame_timing::start(cx);
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Pargit".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let opening = gpui_kit::open_window(options, cx, move |_, cx| {
                cx.new(|cx| GraphView::open(path, cx))
            });
            cx.spawn(async move |cx| {
                if let Err(error) = opening.await {
                    // Without a window, nothing would ever quit the app on Windows and Linux.
                    eprintln!("Pargit could not open its window: {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}
