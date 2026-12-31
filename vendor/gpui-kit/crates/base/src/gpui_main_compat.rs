//! Pargit's shims for GPUI Kit's tests, which upstream writes against GPUI 0.3.0, while Pargit builds Kit on GPUI `main`.
//!
//! This file is Pargit's own and is absent upstream, so a sync keeps it.
//! `scripts/port-gpui-kit-tests.sh` rewrites the calls these shims cannot reach by name alone,
//! and imports this module into every file that uses a test context.

use std::{sync::Arc, time::Duration};

use gpui::{
    AnyWindowHandle, App, Bounds, ClipboardItem, Context, Decorations, Entity, Pixels,
    PlatformTextSystem, Point, Render, SharedString, Size, SystemNotification,
    SystemNotificationResponse, TestAppContext, VisualTestContext, Window, WindowHandle,
};

/// GPUI 0.3.0 handed out window contexts by reference, borrowed for the rest of the test;
/// `main` returns them by value.
/// Leaking each one restores the reference, and a test process ends soon after.
fn leak(cx: VisualTestContext) -> &'static mut VisualTestContext {
    Box::leak(Box::new(cx))
}

pub trait TestAppContextCompat {
    fn add_window_view_leaked<F, V>(
        &mut self,
        build_root_view: F,
    ) -> (Entity<V>, &'static mut VisualTestContext)
    where
        F: FnOnce(&mut Window, &mut Context<V>) -> V,
        V: 'static + Render;
    fn add_empty_window_leaked(&mut self) -> &'static mut VisualTestContext;
    /// GPUI 0.3.0 drew every dirty window as soon as an update ended, so its tests read layout right after running tasks;
    /// `main` draws only when a frame is delivered.
    fn run_until_parked_and_draw(&self);
    /// `main` draws only when a frame is delivered, so there is no eager drawing to skip.
    fn skip_drawing(&mut self);
    fn simulate_window_resize(&self, window: AnyWindowHandle, size: Size<Pixels>);
    fn simulate_window_decorations_change(&self, window: AnyWindowHandle, decorations: Decorations);
    fn simulate_window_scale_factor_change(&self, window: AnyWindowHandle, scale_factor: f32);
    fn simulate_window_visual_viewport_change(
        &self,
        window: AnyWindowHandle,
        bounds: Bounds<Pixels>,
    );
    fn read_from_clipboard(&self) -> Option<ClipboardItem>;
    fn write_to_clipboard(&self, item: ClipboardItem);
    fn opened_url(&self) -> Option<String>;
    fn shown_system_notifications(&self) -> Vec<SystemNotification>;
    fn dismissed_system_notifications(&self) -> Vec<SharedString>;
    fn simulate_system_notification_response(&self, response: SystemNotificationResponse);
    fn build_with_text_system(
        dispatcher: TestDispatcher,
        fn_name: Option<&'static str>,
        text_system: Arc<dyn PlatformTextSystem>,
    ) -> TestAppContext;
}

impl TestAppContextCompat for TestAppContext {
    fn add_window_view_leaked<F, V>(
        &mut self,
        build_root_view: F,
    ) -> (Entity<V>, &'static mut VisualTestContext)
    where
        F: FnOnce(&mut Window, &mut Context<V>) -> V,
        V: 'static + Render,
    {
        let (view, cx) = self.add_window_view(build_root_view);
        let cx = leak(cx);
        cx.run_until_parked_and_draw();
        (view, cx)
    }

    fn add_empty_window_leaked(&mut self) -> &'static mut VisualTestContext {
        let cx = leak(self.add_empty_window());
        cx.run_until_parked_and_draw();
        cx
    }

    fn run_until_parked_and_draw(&self) {
        self.run_until_parked();
        for _ in 0..8 {
            if !self.run_frame() {
                break;
            }
            self.run_until_parked();
        }
    }

    fn skip_drawing(&mut self) {}

    fn simulate_window_resize(&self, window: AnyWindowHandle, size: Size<Pixels>) {
        VisualTestContext::from_window(window, self).simulate_resize(size);
    }

    fn simulate_window_decorations_change(
        &self,
        window: AnyWindowHandle,
        decorations: Decorations,
    ) {
        VisualTestContext::from_window(window, self)
            .platform_window()
            .simulate_decorations_change(decorations);
    }

    fn simulate_window_scale_factor_change(&self, window: AnyWindowHandle, scale_factor: f32) {
        VisualTestContext::from_window(window, self).simulate_scale_factor_change(scale_factor);
    }

    fn simulate_window_visual_viewport_change(
        &self,
        window: AnyWindowHandle,
        bounds: Bounds<Pixels>,
    ) {
        VisualTestContext::from_window(window, self)
            .platform_window()
            .simulate_visual_viewport_change(bounds);
    }

    fn read_from_clipboard(&self) -> Option<ClipboardItem> {
        self.read(|cx| cx.read_from_clipboard())
    }

    fn write_to_clipboard(&self, item: ClipboardItem) {
        self.read(|cx| cx.write_to_clipboard(item))
    }

    fn opened_url(&self) -> Option<String> {
        self.platform().opened_url()
    }

    fn shown_system_notifications(&self) -> Vec<SystemNotification> {
        self.platform().shown_system_notifications()
    }

    fn dismissed_system_notifications(&self) -> Vec<SharedString> {
        self.platform().dismissed_system_notifications()
    }

    fn simulate_system_notification_response(&self, response: SystemNotificationResponse) {
        self.platform()
            .simulate_system_notification_response(response);
    }

    fn build_with_text_system(
        _dispatcher: TestDispatcher,
        _fn_name: Option<&'static str>,
        text_system: Arc<dyn PlatformTextSystem>,
    ) -> TestAppContext {
        TestAppContext::builder()
            .with_text_system(text_system)
            .build()
    }
}

pub trait VisualTestContextCompat {
    fn into_mut(self) -> &'static mut VisualTestContext;
    /// Draws the window if an update asked for a frame, as GPUI 0.3.0 did at the end of every update,
    /// and returns whether it drew.
    /// Unlike 0.3.0, the frame also runs the callbacks queued for the next frame.
    fn draw_scheduled_frame(&mut self) -> bool;
}

impl VisualTestContextCompat for VisualTestContext {
    fn into_mut(self) -> &'static mut VisualTestContext {
        leak(self)
    }

    fn draw_scheduled_frame(&mut self) -> bool {
        self.platform_window().simulate_scheduled_frame()
    }
}

/// `main` moved these 0.3.0 executor methods into traits.
pub use gpui::{TestBackgroundExecutorExt, TestForegroundExecutorExt as _};

pub trait BackgroundExecutorCompat {
    /// An executor reaches no window, so this only runs tasks.
    fn run_until_parked_and_draw(&self);
}

impl BackgroundExecutorCompat for gpui::BackgroundExecutor {
    fn run_until_parked_and_draw(&self) {
        TestBackgroundExecutorExt::run_until_parked(self);
    }
}

/// Stands in for GPUI 0.3.0's dispatcher argument; `main` seeds the test scheduler itself.
pub struct TestDispatcher;

impl TestDispatcher {
    pub fn new(_seed: u64) -> Self {
        Self
    }
}

/// GPUI 0.3.0's `TestApp`, as far as Kit's tests use it, built on a `main` test context.
pub struct TestApp {
    cx: TestAppContext,
}

impl TestApp {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            cx: TestAppContext::single(),
        }
    }

    pub fn with_text_system(text_system: Arc<dyn PlatformTextSystem>) -> Self {
        Self {
            cx: TestAppContext::builder()
                .with_text_system(text_system)
                .build(),
        }
    }

    pub fn update<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
        self.cx.update(f)
    }

    pub fn read<R>(&self, f: impl FnOnce(&App) -> R) -> R {
        self.cx.read(f)
    }

    pub fn open_window<V: Render + 'static>(
        &mut self,
        build_view: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> TestAppWindow<V> {
        let handle = self.cx.add_window(build_view);
        TestAppWindow {
            cx: VisualTestContext::from_window(handle.into(), &self.cx),
            handle,
        }
    }

    pub fn run_until_parked_and_draw(&self) {
        self.cx.run_until_parked_and_draw();
    }

    pub fn advance_clock(&self, duration: Duration) {
        self.cx.advance_clock(duration);
    }
}

pub struct TestAppWindow<V> {
    cx: VisualTestContext,
    handle: WindowHandle<V>,
}

impl<V: 'static + Render> TestAppWindow<V> {
    pub fn handle(&self) -> WindowHandle<V> {
        self.handle
    }

    pub fn root(&self) -> Entity<V> {
        self.handle
            .entity(&self.cx)
            .expect("the test window has no root view")
    }

    pub fn update<R>(&mut self, f: impl FnOnce(&mut V, &mut Window, &mut Context<V>) -> R) -> R {
        let root = self.root();
        let result = self
            .cx
            .update(|window, cx| root.update(cx, |view, cx| f(view, window, cx)));
        self.cx.run_until_parked_and_draw();
        result
    }

    pub fn read<R>(&self, f: impl FnOnce(&V, &App) -> R) -> R {
        let root = self.root();
        self.cx.read(|cx| f(root.read(cx), cx))
    }

    pub fn simulate_mouse_move(&mut self, position: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(position, None, Default::default());
    }

    pub fn simulate_scale_factor_change(&mut self, scale_factor: f32) {
        self.cx.simulate_scale_factor_change(scale_factor);
        self.cx.run_until_parked_and_draw();
    }

    pub fn draw(&mut self) {
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}
