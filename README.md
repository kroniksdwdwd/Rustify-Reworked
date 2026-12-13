<p align="center">
  <img src="app/assets/icon-256.png" width="100" alt="Rustify Reworked logo">
</p>

<h1 align="center">Rustify Reworked</h1>

<p align="center">
  <strong>Your music. Your desktop. A standard Windows window.</strong><br>
  A native Windows shell for the official Spotify Web Player, rebuilt from the
  open-source Rustify project on top of Rust and WebView2.
</p>

<p align="center">
  <a href="https://github.com/kroniksdwdwd/Rustify-Reworked/releases/latest"><img src="https://img.shields.io/github/v/release/kroniksdwdwd/Rustify-Reworked?style=flat-square&label=release&color=1ed760" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6?style=flat-square" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=flat-square" alt="Rust">
  <img src="https://img.shields.io/badge/telemetry-none-1ed760?style=flat-square" alt="No telemetry">
</p>

<p align="center">
  <a href="https://github.com/kroniksdwdwd/Rustify-Reworked/releases/latest"><img src="https://img.shields.io/badge/Download_Rustify_Reworked-v0.4.3-1ed760?style=for-the-badge&logo=windows&logoColor=white" alt="Download Rustify Reworked"></a>
  <a href="https://www.scanrepo.dev/scan/github/kroniksdwdwd/Rustify-Reworked"><img src="https://img.shields.io/badge/Scan_with-ScanRepo-181717?style=for-the-badge&logo=github&logoColor=white" alt="Scan Rustify Reworked with ScanRepo"></a>
</p>

<p align="center">
  <sub>Free to use · Open source · No telemetry · Windows 10/11 x64</sub>
</p>

Rustify Reworked is a locally maintained modification of
[Rustify](https://github.com/new-Sinote/Rustify). It keeps the original idea — a
small native window around Spotify's own web player — while replacing the custom
HTML title bar with the real Windows 11 title bar and restructuring the
application into small, documented modules.

It is not an official Spotify client and is not affiliated with Spotify AB.

---

## What changed

| Area | Original Rustify | Rustify Reworked |
|---|---|---|
| Window chrome | 40 px HTML/CSS title bar in a second WebView2, caption stripped with `WM_STYLECHANGING` | Real Windows 11 caption, system Minimize/Maximize/Restore/Close, native resize border and shadow |
| WebViews | Two: Spotify player + custom chrome WebView | One: the Spotify player fills the whole client area |
| Code layout | Single ~1,236-line `main.rs` | Modules for app lifecycle, config, logging, memory policy, webview, window, tray, platform, assets |
| Startup | Two WebView2 child surfaces initialised | One WebView2 surface |
| Spotify UI | Injected CSS hid the nav upgrade button and Install App link | Narrow upsell filter (nav button, download link, Premium dialog) + uBlock Origin Lite; playback, DRM and audio ads untouched |
| Version | Rustify 0.3.0 | Rustify Reworked 0.4.3 |
| Identity | Original Rustify metadata | New name, executable, version resource, README, notices |
| Error handling | `Box<dyn Error>` + ad-hoc logging | `anyhow` contexts, graceful fallbacks, logged failures |
| Tests | None | Unit tests for window-state parsing, URL policy and memory-trim scheduling |

The original MIT licence and copyright notice are preserved. See
[Credits and licensing](#credits-and-licensing).

## Features

- Official `open.spotify.com` player in a native window.
- Standard Windows 11 title bar with system Minimize, Maximize/Restore, Close.
- Native resizing, snapping, DWM shadow, dark caption and rounded corners.
- System tray: show, hide, reload, open data folder, about, close (exit).
- The window Close button hides to the tray; the process exits only through
  **Close Rustify Reworked** in the tray menu.
- Single-instance guard; launching again focuses the existing window.
- Window size, position and maximised state persistence.
- Memory-conscious WebView2 lifecycle: trims after load, pause and idle periods.
- Strict navigation allowlist; external links open in the default browser.
- Permissions, popups and downloads denied by default.
- No telemetry, no proxying, no credential extraction.
- Narrow cosmetic rule that hides the top-nav **Premium** upsell, the
  **Install/Download app** link and the **Premium offer dialog**
  (“Бери музыку с собой” / 3 months for $0).
- Loads your own unpacked Chromium extensions from `extensions\` next to the
  executable, `--ext <folder>` or `RUSTIFY_EXTENSIONS` (release build). Built-in
  tray menu to open extension settings pages directly.
- Standalone **Extension Manager** (`rustify-extension-manager.exe`, shipped
  next to the app) to list, add, remove and open settings for extensions
  without editing folders by hand. It can also download a public extension
  straight from a Chrome Web Store link or ID and unpack it into `extensions\`.
- uBlock Origin Lite is bundled under `extensions\ublock`; the same loader also
  accepts your own MV3 extensions (see below).

## Architecture

```text
app/src/
├── main.rs        entry point, fatal-error dialog
├── app.rs         event loop, application wiring, close-to-tray decisions
├── config.rs      constants, CLI/env options, allowlist, window state persistence
├── logging.rs     rotating local log with relative timestamps
├── memory.rs      testable WebView2 trim scheduler
├── webview.rs     Spotify WebView2 creation, navigation policy, audio watcher
├── window.rs      native decorated window, DWM styling, layout, state save
├── tray.rs        tray icon and native menu
├── platform.rs    single-instance mutex, DWM, message boxes, ShellExecute
├── assets.rs      embedded PNG icon decoding
└── extensions.rs  unpacked-extension loader (feature-gated)
```

The Spotify WebView is the only web surface. It is created as a child of the
native window and resized to the full client area on every resize and DPI
change. The Windows caption is never modified, subclassed or hidden, so the
buttons, hit-testing, snapping and accessibility all come from the OS.

More detail: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). A change log is in
[docs/CHANGES.md](docs/CHANGES.md).

The optional `extension-manager/` crate is a small `egui` desktop tool shipped
next to the main executable. It scans `extensions\`, copies new extension
folders in, removes them after confirmation, resolves Chrome `__MSG_*__`
localisation strings, downloads public extensions from the Chrome Web Store and
launches `rustify-reworked.exe --extension-page <folder>` to open an
extension's settings page.

## Requirements

- Windows 10 or Windows 11 (64-bit).
- Microsoft Edge WebView2 Evergreen Runtime (usually already installed).
- A Spotify account (Free or Premium) to sign in.

## Building

Prerequisites:

- Rust stable with the MSVC target.
- Visual Studio 2022 Build Tools with the C++ workload and Windows SDK.
- NSIS 3+ only if you want to build the installer.

From a Developer Command Prompt (so `link.exe` is available):

```powershell
cd app
cargo build --release
```

The executable is written to `app\target\release\rustify-reworked.exe`.

Run the unit tests:

```powershell
cd app
cargo test
```

Build with extension support (the packaged release uses this):

```powershell
cargo build --release --features extensions
# `ublock` is kept as a backwards-compatible alias
```

The unpacked extension is loaded from `extensions\ublock` next to the
executable, from `--ext <folder>` or from `RUSTIFY_EXTENSIONS`; without any
extension folder the app still runs and the log records `extension_skipped`
or nothing at all.

Build the standalone extension manager:

```powershell
cd extension-manager
cargo build --release
```

The executable is written to
`extension-manager\target\release\rustify-extension-manager.exe`. Put it next
to `rustify-reworked.exe` so it can find `extensions\` and launch the app.

Build the benchmark/debug variant (CDP port, `--url`, `--profile`):

```powershell
cargo build --release --features bench
```

## Running and data location

By default the app stores its WebView2 profile and settings in:

```text
%LOCALAPPDATA%\Rustify Reworked\
├── WebView2\              persistent Spotify session
├── window.txt             window size/position
└── rustify-reworked.log   rotating diagnostics log
```

Two environment variables are available for testing and portable setups:

- `RUSTIFY_DATA_DIR` — override the data directory. Pointing this at an existing
  Rustify profile preserves the Spotify session.
- `RUSTIFY_START_URL` — open a specific HTTPS Spotify page at startup. Any
  non-Spotify or non-HTTPS value is ignored.

## Adding your own extensions

The packaged release is built with extension support. WebView2 is Chromium, so
unpacked **Manifest V3** extensions work. Put each extension in its own folder
next to `rustify-reworked.exe`:

```text
Rustify Reworked\
├── rustify-reworked.exe
└── extensions\
    ├── ublock\              bundled uBlock Origin Lite
    └── my-extension\
        └── manifest.json
```

Then restart the app. The log (`%LOCALAPPDATA%\Rustify Reworked\rustify-reworked.log`)
shows `extension_found`, `extension_install_requested` and
`extension_install_ok name=my-extension`.

### Installing from the Chrome Web Store

Open `rustify-extension-manager.exe`, choose **Install from Store**, paste a
Chrome Web Store link or the 32-character extension ID and press **Install**.
The manager requests the public CRX from Google's update service while
presenting a Chrome user agent, checks the CRX2/CRX3 container, unpacks the ZIP
payload into `extensions\<extension name>` and refreshes the list.

Only public, free extensions can be fetched this way. Paid, region-locked,
unpublished or Manifest V2-only extensions may return HTTP 204/404. The update
endpoint is not a documented public API and can change without notice, so the
bundled uBlock Origin Lite remains the tested path. Treat downloaded extensions
as code with access to the Spotify page, and only install ones you are entitled
to use.

Other ways to load a folder:

```powershell
# one or more explicit folders
rustify-reworked.exe --ext C:\extensions\my-extension

# semicolon-separated list, usable from a shortcut or script
$env:RUSTIFY_EXTENSIONS = "C:\ext1;D:\ext2"
```

Folders without `manifest.json` are skipped and logged. Extensions are
registered in the WebView2 profile, so removing the folder (or the `--ext`
flag) stops loading it on the next start. Manifest V2 extensions such as the
full uBlock Origin are not supported by current WebView2 runtimes — use MV3
builds (uBlock Origin Lite is bundled).

## Memory behaviour

The original policy is preserved and made testable:

- trim 30 seconds after a page finishes loading;
- trim 25 seconds after playback pauses;
- trim 15 seconds after a quick pause/resume (track change);
- trim every 120 seconds as a periodic floor;
- switch to `Low` 300 ms after each `Normal` request.

Removing the custom title bar WebView also removes a whole additional WebView2
surface from the process tree.

Measured on this machine (Windows 11, paused/home, full process tree):

| Build | Working set total | Private commit total |
|---|---:|---:|
| Original Rustify 0.3.0 build | 125.2 MB | 644.0 MB |
| Rustify Reworked 0.4.3 | see `PROGRESS.md` final results | see `PROGRESS.md` |

These are local observations, not a controlled benchmark. WebView2 shares memory
between processes, so private commit is not the same as physical RAM use.

## Privacy and security

- Spotify authentication and playback stay inside Spotify's official player.
- No Rustify Reworked telemetry, analytics or remote logging.
- No credential, cookie or token extraction.
- Top-level navigation is limited to HTTPS Spotify hosts and Cloudflare
  challenges; everything else is opened in the system browser.
- New windows, downloads and browser permissions are denied.
- Developer tools are disabled in release builds.

### Third-party scanners

Heuristic scanners such as ScanRepo may rate this fork "suspicious". Those are
pattern findings, not malware detections, and they are easy to verify:

- `extension-manager` calls `std::process::Command` to start
  `rustify-reworked.exe --extension-page <folder>`. That is how the manager
  opens an extension's settings page: one fixed executable next to it and one
  folder name, never a shell command string.
- `app/installer/*.ps1` and the inherited `bench/*.ps1` files are build and
  measurement scripts. They are not part of the installed program and never run
  from the app.
- There is no runtime downloader, no obfuscation and no telemetry; the shipped
  binary is built from this source with `cargo build --release`.

Release binaries are not code-signed, so Windows SmartScreen may warn on first
run as well. Compare the SHA-256 of a download against `SHA256SUMS.txt` from the
release, or build the executable yourself.

## Repository layout

```text
.
├── app/
│   ├── src/                  application modules
│   ├── assets/               icons
│   ├── installer/            NSIS installer and uBOL payload script
│   ├── Cargo.toml
│   └── rustify.rc, rustify.exe.manifest
├── extension-manager/        standalone egui extension manager
├── bench/                    original measurement harness (research, unchanged)
├── docs/
│   ├── ARCHITECTURE.md       rework architecture
│   ├── CHANGES.md            change log
│   ├── ORIGINAL_README.md    original project README, preserved
│   ├── ORIGINAL_LICENSE.txt  original MIT licence, preserved
│   └── ...                   original research documents
├── screenshots/              four real application screenshots
├── spike/                    original feasibility spike
├── LICENSE                   original MIT licence (unchanged)
├── NOTICE.md                 provenance and third-party notices
├── PROGRESS.md               development journal
└── README.md
```

## Contributors

- **[@kroniksdwdwd](https://github.com/kroniksdwdwd)** — Rustify Reworked:
  native-frame migration, modular rewrite, optimisation, packaging and release.
- **[@new-Sinote](https://github.com/new-Sinote)** — author of the original
  Rustify project this rework is derived from.

## Credits and licensing

Rustify Reworked is a derivative of **Rustify** by the Rustify contributors:

- Original project: <https://github.com/new-Sinote/Rustify>
- Original copyright: Copyright (c) 2026 Rustify contributors
- Original licence: MIT

The original application code and licence remain under the MIT licence. The
rework does not claim the original work as wholly independent. Modularisation,
the native-frame migration, diagnostics, tests and documentation are the
rework's changes.

See [LICENSE](LICENSE) and [NOTICE.md](NOTICE.md). The original README and
licence are preserved under `docs/ORIGINAL_README.md` and
`docs/ORIGINAL_LICENSE.txt`.

Spotify is a trademark of Spotify AB. Rustify Reworked is an unofficial project
and is not affiliated with, endorsed by, or supported by Spotify AB. Playback,
DRM and advertising are handled by Spotify's official web player.
