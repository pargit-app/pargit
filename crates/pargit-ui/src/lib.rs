//! GPUI views for Pargit.
//!
//! Views render state from `pargit-core` and forward input to it.
//! GPUI and GPUI Kit come from `vendor/gpui-kit` (see `docs/decisions/0001-ui-stack-gpui.md`).

use gpui_kit::base::TestSupportExt;
use gpui_kit::component::label::Label;
use gpui_kit::*;

struct MainWindow;

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("title")
                    .role(Role::Heading)
                    .test_support()
                    .child(Label::new("Pargit")),
            )
    }
}

/// Opens the main window and runs the event loop until the application quits.
pub fn run() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            let opening =
                gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| MainWindow));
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

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in `gpui_kit::*`,
    // whose `test` macro then captures the plain `#[test]` that `#[gpui::test]` expands to.
    use super::MainWindow;
    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, Role, TestAppContext, px};

    // `gpui::test`, not `gpui_kit::test`: see the `gpui` entry in the root Cargo.toml.
    #[gpui::test]
    fn main_window_shows_the_title_heading(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|_| MainWindow);
            Root::new(view, window, cx)
        });

        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            let title = window.find("title");
            assert_eq!(title.role(), Some(Role::Heading));
            assert!(title.visible());
            assert!(title.bounds().size.width > px(0.));
        })
        .unwrap();
    }
}
