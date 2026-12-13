use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result};
use tao::event_loop::EventLoopProxy;
use webview2_com::{
    CoTaskMemPWSTR,
    Microsoft::Web::WebView2::Win32::{ICoreWebView2Profile7, ICoreWebView2_13},
    ProfileAddBrowserExtensionCompletedHandler,
};
use windows::core::{Interface, HSTRING, PWSTR};
use wry::{WebView, WebViewExtWindows};

use crate::app::UserEvent;
use crate::logging;

/// One extension that WebView2 accepted for the current profile.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// Folder name next to the executable, or the folder name of `--ext`.
    pub folder: String,
    /// Chromium extension id assigned by WebView2.
    pub id: String,
    /// Page that opens the extension's own UI (`options_ui`, `options_page` or
    /// the toolbar popup), relative to the extension root.
    pub page: Option<String>,
}

/// Folders found at start-up, in load order. Filled by [`discover`] so the tray
/// menu can list extensions before WebView2 has finished registering them.
static DISCOVERED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// Extensions that WebView2 registered successfully.
static LOADED: Mutex<Vec<Loaded>> = Mutex::new(Vec::new());

/// Collects unpacked Chromium extensions from, in order:
///
/// 1. `RUSTIFY_EXTENSIONS` — semicolon-separated list of folders;
/// 2. repeated `--ext <folder>` command-line arguments;
/// 3. every subfolder of `extensions\` next to the executable that contains a
///    `manifest.json`.
///
/// Folders without a manifest are ignored and logged. The list is
/// deduplicated, so a folder can be passed twice without loading it twice.
pub fn discover() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    if let Some(value) = std::env::var_os("RUSTIFY_EXTENSIONS") {
        for part in std::env::split_paths(&value) {
            push_valid(&mut roots, part);
        }
    }

    let args: Vec<String> = std::env::args().collect();
    for (index, arg) in args.iter().enumerate() {
        if arg == "--ext" {
            if let Some(value) = args.get(index + 1) {
                push_valid(&mut roots, PathBuf::from(value));
            }
        }
    }

    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        let bundled = dir.join("extensions");
        if let Ok(entries) = std::fs::read_dir(&bundled) {
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect();
            paths.sort();
            for path in paths {
                push_valid(&mut roots, path);
            }
        }
    }

    if let Ok(mut discovered) = DISCOVERED.lock() {
        *discovered = roots.clone();
    }
    roots
}

/// Folder names in load order, for the tray menu.
pub fn names() -> Vec<String> {
    DISCOVERED
        .lock()
        .map(|discovered| discovered.iter().map(|path| folder_name(path)).collect())
        .unwrap_or_default()
}

/// `chrome-extension://<id>/<page>` for a loaded extension, if it exposes UI.
pub fn settings_url(folder: &str) -> Option<String> {
    let loaded = LOADED.lock().ok()?;
    let entry = loaded.iter().find(|entry| {
        entry.folder.eq_ignore_ascii_case(folder) && !entry.id.is_empty() && entry.page.is_some()
    })?;
    let page = entry.page.as_deref()?.trim_start_matches('/');
    Some(format!("chrome-extension://{}/{}", entry.id, page))
}

fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn push_valid(roots: &mut Vec<PathBuf>, path: PathBuf) {
    let path = if path.is_absolute() {
        path
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(&path))
            .unwrap_or(path)
    };
    let path = path.canonicalize().unwrap_or(path);

    if !path.join("manifest.json").is_file() {
        logging::log(format!(
            "extension_skipped path={} reason=no-manifest",
            path.display()
        ));
        return;
    }
    if roots.iter().any(|existing| existing == &path) {
        return;
    }
    logging::log(format!(
        "extension_found name={} path={}",
        folder_name(&path),
        path.display()
    ));
    roots.push(path);
}

/// Reads the extension's own UI page out of `manifest.json`.
///
/// Chromium exposes an extension's settings through `options_ui.page`,
/// `options_page` or the toolbar `action.default_popup`. WebView2 has no
/// toolbar, so the app opens that page directly inside the player window.
fn settings_page(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("manifest.json")).ok()?;

    if let Some(block) = text.find("\"options_ui\"").map(|at| &text[at..]) {
        if let Some(page) = string_after(block, "\"page\"") {
            return Some(page);
        }
    }
    if let Some(page) = string_after(&text, "\"options_page\"") {
        return Some(page);
    }
    string_after(&text, "\"default_popup\"")
}

/// Returns the string value that follows `key` in a JSON-ish manifest slice.
fn string_after(slice: &str, key: &str) -> Option<String> {
    let after_key = &slice[slice.find(key)? + key.len()..];
    let after_colon = &after_key[after_key.find(':')? + 1..];
    let after_quote = &after_colon[after_colon.find('"')? + 1..];
    let value = &after_quote[..after_quote.find('"')?];
    let value = value.trim();
    if value.is_empty() || value.contains('\\') {
        return None;
    }
    Some(value.to_string())
}

/// Registers every discovered folder with the WebView2 profile. Extensions are
/// unpacked only; they stay active for the profile until removed from disk.
pub fn install(
    webview: &WebView,
    roots: &[PathBuf],
    proxy: EventLoopProxy<UserEvent>,
) -> Result<()> {
    if roots.is_empty() {
        return Ok(());
    }

    let profile = unsafe {
        webview
            .webview()
            .cast::<ICoreWebView2_13>()?
            .Profile()?
            .cast::<ICoreWebView2Profile7>()?
    };

    for root in roots {
        let path = HSTRING::from(root.as_path());
        let folder = folder_name(root);
        let page = settings_page(root);
        logging::log(format!(
            "extension_ui_page name={folder} page={}",
            page.as_deref().unwrap_or("none")
        ));

        let handler_folder = folder.clone();
        let handler_proxy = proxy.clone();
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
            move |result, extension| {
                match result {
                    Ok(()) => {
                        let id = extension
                            .as_ref()
                            .and_then(extension_id)
                            .unwrap_or_default();
                        logging::log(format!(
                            "extension_install_ok name={handler_folder} id={id}"
                        ));
                        if let Ok(mut loaded) = LOADED.lock() {
                            loaded.retain(|entry| entry.folder != handler_folder);
                            loaded.push(Loaded {
                                folder: handler_folder.clone(),
                                id,
                                page: page.clone(),
                            });
                        }
                        let _ = handler_proxy.send_event(UserEvent::ExtensionReady(handler_folder));
                    }
                    Err(error) => logging::log(format!(
                        "extension_install_failed name={handler_folder} code={:#x} message={}",
                        error.code().0,
                        error.message()
                    )),
                }
                Ok(())
            },
        ));
        unsafe { profile.AddBrowserExtension(&path, &handler) }
            .with_context(|| format!("could not add extension {}", root.display()))?;
        logging::log(format!("extension_install_requested name={folder}"));
    }

    Ok(())
}

fn extension_id(
    extension: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2BrowserExtension,
) -> Option<String> {
    let mut value = PWSTR::null();
    unsafe { extension.Id(&mut value) }.ok()?;
    let id = CoTaskMemPWSTR::from(value).to_string();
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_options_pages_in_manifest() {
        let text = r#"{ "manifest_version": 3, "options_ui": { "page": "settings.html" } }"#;
        assert_eq!(
            string_after(text, "\"page\"").as_deref(),
            Some("settings.html")
        );

        let text = r#"{ "options_page": "dashboard.html" }"#;
        assert_eq!(
            string_after(text, "\"options_page\"").as_deref(),
            Some("dashboard.html")
        );
    }

    #[test]
    fn ignores_missing_or_escaped_values() {
        assert_eq!(string_after(r#"{ "a": 1 }"#, "\"page\""), None);
        assert_eq!(string_after(r#"{ "page": "" }"#, "\"page\""), None);
    }
}
