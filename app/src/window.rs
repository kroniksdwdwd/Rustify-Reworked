use std::cell::Cell;
use std::path::Path;

use anyhow::{Context, Result};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event_loop::EventLoop;
use tao::platform::windows::WindowExtWindows;
use tao::window::{Window, WindowBuilder};
use wry::WebView;

use crate::app::UserEvent;
use crate::assets;
use crate::config::{WindowState, APP_NAME, MIN_HEIGHT, MIN_WIDTH};
use crate::logging;
use crate::platform;

thread_local! {
    /// Last logical webview size, in hundredths of a pixel. tao emits repeated
    /// `Resized` events while dragging or restoring, and a redundant
    /// `set_bounds` forces WebView2 to relayout Spotify's document.
    static LAST_BOUNDS: Cell<(i64, i64)> = const { Cell::new((0, 0)) };
}

pub fn create(event_loop: &EventLoop<UserEvent>, state: &WindowState) -> Result<Window> {
    let (x, y) = restored_position(event_loop, state.position, state.width, state.height);

    let mut builder = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_inner_size(LogicalSize::new(state.width, state.height))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT))
        .with_position(LogicalPosition::new(x, y))
        .with_decorations(true)
        .with_visible(false)
        .with_background_color((10, 10, 10, 255));

    if let Some(icon) = assets::window_icon() {
        builder = builder.with_window_icon(Some(icon));
    }

    let window = builder
        .build(event_loop)
        .context("could not create the main window")?;
    platform::apply_native_frame(windows::Win32::Foundation::HWND(window.hwnd() as _));
    Ok(window)
}

/// The Spotify WebView fills the entire client area. The system owns the caption,
/// resize borders, minimise/maximise/close buttons and window shadow.
pub fn layout(window: &Window, webview: &WebView) {
    // A minimised window has no meaningful client area; resizing the child
    // WebView to 0×0 only makes Spotify reflow for nothing.
    if window.is_minimized() {
        return;
    }

    let logical = window.inner_size().to_logical::<f64>(window.scale_factor());
    let width = logical.width.max(1.0);
    let height = logical.height.max(1.0);
    let key = (
        (width * 100.0).round() as i64,
        (height * 100.0).round() as i64,
    );
    let changed = LAST_BOUNDS.with(|last| last.replace(key) != key);
    if !changed {
        return;
    }
    let _ = webview.set_bounds(content_rect(width, height));
}

pub fn content_rect(width: f64, height: f64) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
        size: wry::dpi::LogicalSize::new(width, height).into(),
    }
}

pub fn initial_content_rect(window: &Window) -> wry::Rect {
    let logical = window.inner_size().to_logical::<f64>(window.scale_factor());
    content_rect(logical.width.max(1.0), logical.height.max(1.0))
}

pub fn hide(window: &Window) {
    window.set_visible(false);
}

pub fn show(window: &Window) {
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

pub fn save_state(window: &Window, data_dir: &Path) {
    if window.is_minimized() {
        return;
    }

    let previous = WindowState::load(data_dir);
    let maximized = window.is_maximized();
    let scale = window.scale_factor();
    let (width, height, position) = if maximized {
        (previous.width, previous.height, previous.position)
    } else {
        let logical = window.inner_size().to_logical::<f64>(scale);
        let position = window
            .outer_position()
            .ok()
            .map(|position| position.to_logical::<f64>(scale))
            .map(|position| (position.x, position.y));
        (logical.width, logical.height, position)
    };

    let state = WindowState {
        width: width.max(MIN_WIDTH),
        height: height.max(MIN_HEIGHT),
        maximized,
        position,
    };

    if let Err(error) = state.save(data_dir) {
        logging::log(format!("window_state_save_error={error}"));
    }
}

fn restored_position(
    event_loop: &EventLoop<UserEvent>,
    saved: Option<(f64, f64)>,
    width: f64,
    height: f64,
) -> (f64, f64) {
    if let Some((x, y)) = saved {
        let on_screen = event_loop.available_monitors().any(|monitor| {
            let scale = monitor.scale_factor();
            let origin = monitor.position().to_logical::<f64>(scale);
            let size = monitor.size().to_logical::<f64>(scale);
            x >= origin.x
                && y >= origin.y
                && x < origin.x + size.width
                && y < origin.y + size.height
        });
        if on_screen {
            return (x, y);
        }
    }
    centered_position(event_loop.primary_monitor(), width, height)
}

fn centered_position(
    monitor: Option<tao::monitor::MonitorHandle>,
    width: f64,
    height: f64,
) -> (f64, f64) {
    if let Some(monitor) = monitor {
        let scale = monitor.scale_factor();
        let logical = monitor.size().to_logical::<f64>(scale);
        let origin = monitor.position().to_logical::<f64>(scale);
        (
            origin.x + ((logical.width - width) / 2.0).max(0.0),
            origin.y + ((logical.height - height) / 2.0).max(0.0),
        )
    } else {
        (160.0, 100.0)
    }
}
