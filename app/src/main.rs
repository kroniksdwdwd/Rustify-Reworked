#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod config;
#[cfg(feature = "extensions")]
mod extensions;
mod logging;
mod memory;
mod platform;
mod tray;
mod webview;
mod window;

fn main() {
    if let Err(error) = app::run() {
        logging::log(format!("fatal={error:#}"));
        platform::show_error(&format!(
            "{name} could not start.\n\n{error:#}\n\n\
             {name} needs the Microsoft Edge WebView2 Runtime.\n\
             Install it from https://developer.microsoft.com/microsoft-edge/webview2/ \
             and try again.",
            name = config::APP_NAME
        ));
        std::process::exit(1);
    }
}
