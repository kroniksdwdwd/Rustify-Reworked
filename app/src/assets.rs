use std::io::Cursor;

use anyhow::{Context, Result};
use png::{BitDepth, ColorType};
use tao::window::Icon as WindowIcon;
use tray_icon::Icon as TrayIcon;

/// 64×64 RGBA source used for both the window icon and the tray icon.
fn icon_rgba() -> (Vec<u8>, u32, u32) {
    let bytes = include_bytes!("../assets/icon-64.png");
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder
        .read_info()
        .expect("embedded icon must be a valid PNG");
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buffer)
        .expect("embedded icon must decode");
    assert_eq!(info.color_type, ColorType::Rgba);
    assert_eq!(info.bit_depth, BitDepth::Eight);
    buffer.truncate(info.buffer_size());
    (buffer, info.width, info.height)
}

pub fn window_icon() -> Option<WindowIcon> {
    let (rgba, width, height) = icon_rgba();
    WindowIcon::from_rgba(rgba, width, height).ok()
}

pub fn tray_icon() -> Result<TrayIcon> {
    let (rgba, width, height) = icon_rgba();
    TrayIcon::from_rgba(rgba, width, height).context("tray icon must be valid RGBA")
}
