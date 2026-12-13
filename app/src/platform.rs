use std::path::Path;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, MessageBoxW, SetForegroundWindow, ShowWindow, MB_ICONERROR, MB_ICONINFORMATION,
    MB_OK, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL,
};

use crate::config::{APP_NAME, APP_VERSION};
use crate::logging;

/// Keeps the standard Windows frame, but asks DWM for the native dark caption and
/// rounded Windows 11 corners. The caption buttons remain entirely system-owned.
pub fn apply_native_frame(hwnd: HWND) {
    let dark = 1i32;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as _,
            std::mem::size_of::<i32>() as u32,
        );
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const _ as _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Returns `false` when another instance already owns the mutex; that instance is
/// brought to the foreground instead of starting a second WebView2 environment.
pub fn acquire_single_instance() -> bool {
    unsafe {
        match CreateMutexW(None, true, w!("Local\\RustifyReworked.SingleInstance")) {
            Ok(handle) => {
                let already_running = GetLastError() == ERROR_ALREADY_EXISTS;
                // HANDLE is Copy and has no destructor, so the mutex stays open
                // for the lifetime of the process.
                let _ = handle;
                if already_running {
                    if let Ok(window) = FindWindowW(PCWSTR::null(), w!("Rustify Reworked")) {
                        let _ = ShowWindow(window, SW_SHOW);
                        let _ = ShowWindow(window, SW_RESTORE);
                        let _ = SetForegroundWindow(window);
                    }
                    false
                } else {
                    true
                }
            }
            Err(error) => {
                logging::log(format!("single_instance_error={error}"));
                true
            }
        }
    }
}

pub fn show_about() {
    let text = format!(
        "{APP_NAME} {APP_VERSION}\n\n\
         A native Windows shell for the official Spotify Web Player.\n\
         Audio, DRM and playback are handled by Spotify's own player.\n\n\
         Reworked from the original open-source Rustify project:\n\
         https://github.com/new-Sinote/Rustify\n\n\
         MIT licensed. Not affiliated with Spotify AB."
    );
    unsafe {
        let message = HSTRING::from(text);
        let caption = HSTRING::from(APP_NAME);
        MessageBoxW(None, &message, &caption, MB_OK | MB_ICONINFORMATION);
    }
}

pub fn show_error(message: &str) {
    unsafe {
        let text = HSTRING::from(message);
        let caption = HSTRING::from(APP_NAME);
        MessageBoxW(None, &text, &caption, MB_OK | MB_ICONERROR);
    }
}

pub fn open_external(target: &str) {
    unsafe {
        let target = HSTRING::from(target);
        let result = ShellExecuteW(
            None,
            w!("open"),
            &target,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if result.0 as isize <= 32 {
            logging::log(format!("shell_execute_failed result={}", result.0 as isize));
        }
    }
}

pub fn open_path(path: &Path) {
    open_external(&path.to_string_lossy());
}
