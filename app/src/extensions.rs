use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{ICoreWebView2Profile7, ICoreWebView2_13},
    ProfileAddBrowserExtensionCompletedHandler,
};
use windows::core::{Interface, HSTRING};
use wry::{WebView, WebViewExtWindows};

use crate::logging;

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

    roots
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
    logging::log(format!("extension_found path={}", path.display()));
    roots.push(path);
}

/// Registers every discovered folder with the WebView2 profile. Extensions are
/// unpacked only; they stay active for the profile until removed from disk.
pub fn install(webview: &WebView, roots: &[PathBuf]) -> Result<()> {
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
        let label = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "extension".to_string());
        let handler_label = label.clone();
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
            move |result, _extension| {
                match result {
                    Ok(()) => logging::log(format!("extension_install_ok name={handler_label}")),
                    Err(error) => logging::log(format!(
                        "extension_install_failed name={handler_label} code={:#x} message={}",
                        error.code().0,
                        error.message()
                    )),
                }
                Ok(())
            },
        ));
        unsafe { profile.AddBrowserExtension(&path, &handler) }
            .with_context(|| format!("could not add extension {}", root.display()))?;
        logging::log(format!("extension_install_requested name={label}"));
    }

    Ok(())
}
