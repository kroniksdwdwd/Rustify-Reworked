# Rustify Reworked — Development Journal

Last updated: 2026-12-13 (0.4.3 — tray Close/exit fix)

This file is the authoritative running log for the Rustify Reworked refactor. It is
updated after every significant milestone. Status markers:

- `DONE` — implemented and verified.
- `INWORK` — started, not finished.
- `[!]` — known problem that must be fixed.
- `[?]` — open question / requires investigation.

---

## 1. Stage overview

| # | Stage | Status |
|---|---|---|
| 1 | Study original project, build baseline, record issues | INWORK |
| 2 | Refactor into modules, improve names/errors/style | INWORK |
| 3 | New identity (Rustify Reworked), README, credits, licence | INWORK |
| 4 | Replace custom title bar with real Windows 11 frame | INWORK |
| 5 | Optimise memory/CPU/startup/background work | INWORK |
| 6 | Release build, functional tests, logs, screenshots | INWORK |
| 7 | Four real screenshots + visual inspection | INWORK |
| 8 | Final report and deliverables | INWORK |

---

## 2. Detailed task list

### Stage 1 — Study

- [x] Inventory repository files and directories.
- [x] Read `app/Cargo.toml`, `app/Cargo.lock` (top-level), `app/build.rs`,
      `app/rustify.rc`, `app/rustify.exe.manifest`.
- [x] Read `app/src/main.rs` in full (1,236 lines) and map modules/responsibilities.
- [x] Read `README.md`, `LICENSE`, `CONTRIBUTING.md`, `docs/PHASE-0-2-REPORT.md`.
- [x] Identify custom title bar implementation (`BAR_HTML` + second child WebView).
- [x] Identify frameless implementation (`strip_caption`, `keep_frameless` subclass,
      `WS_CAPTION` stripping).
- [x] Record known defects/risks of the original code.
- [x] Install a working Rust toolchain (`rustc`/`cargo` 1.100.1, MSVC 14.44 + Windows SDK
      10.0.26100; built via `vcvars64.bat` because `link.exe` is not on the default PATH).
- [x] Build the unmodified original baseline successfully with `cargo build --release`
      (`app/target/release/rustify.exe`, 1m23s, no compiler errors).
- [x] Run the original built 0.3.0 app and record baseline behaviour and memory.
      Screenshot confirms the old custom black 40 px bar is present.
      Baseline process tree (paused/home): **125.2 MB working set total**,
      644.0 MB private commit total (includes shared/WebView2 reservations).

### Stage 2 — Refactor

- [x] Split monolithic `main.rs` into logical modules:
      `app`, `config`, `logging`, `memory`, `webview`, `window`, `tray`,
      `platform`, `assets`, optional `ublock`.
- [x] Replace ad-hoc error handling with `anyhow` contexts where useful.
- [x] Remove dead code created by the title-bar removal (bar HTML/webview/IPC gone).
- [x] Keep all product features (tray, single instance, window persistence,
      memory policy, URL allowlist, optional uBlock feature, bench flags).
      User request (2026-12-13): the scoped CSS filter that hides the Premium
      button and Install/Download app link is restored, and the packaged release
      is built with uBlock Origin Lite. Playback/DRM/audio ads are untouched.
- [x] Add unit tests for pure logic: window-state parsing (4), URL allowlist (2),
      memory policy timers (4+). `cargo test`: **9 passed, 0 failed**.
- [ ] `cargo fmt` and `cargo clippy` clean (no warnings that matter).
- [x] `cargo check` succeeds with no warnings after the final warning cleanup.

### Stage 3 — Identity

- [x] Rename package/binary to `rustify-reworked`, version 0.4.0.
- [x] Update `Cargo.toml`, `rustify.rc` (0.4.0), manifest, installer metadata.
- [x] New `README.md` with architecture, changes, credits, original project link.
- [x] Add `docs/ARCHITECTURE.md` and `docs/CHANGES.md`.
- [x] Preserve original MIT licence unchanged; add `NOTICE.md` with provenance.
- [x] Preserve original README/licence copies under `docs/`.

### Stage 4 — Native Windows frame

- [x] Delete custom `BAR_HTML`, bar WebView, drag/minimize/maximize IPC.
- [x] Do not strip `WS_CAPTION`; `keep_frameless` subclass removed.
- [x] Keep `with_decorations(true)` and standard Windows caption.
- [x] Standard Minimize / Maximize / Restore / Close supplied by the OS.
- [x] WebView2 fills the full client area and resizes on `Resized`/DPI changes.
- [x] Keep DWM dark title bar and native rounded corners.
- [x] Preserve resize borders, maximised state restore, window persistence.
- [x] Keep close-to-tray (original feature) and tray Quit.

### Stage 3 — Identity

- [ ] Rename package/app to `Rustify Reworked` / `rustify-reworked`.
- [ ] Update `Cargo.toml`, `.rc` version info, manifest, installer metadata.
- [ ] New `README.md` with architecture, changes, credits, original project link.
- [ ] Add `docs/ARCHITECTURE.md` and `docs/CHANGES.md`.
- [ ] Preserve original MIT licence and copyright notice; add own notice.

### Stage 4 — Native Windows frame

- [x] Delete custom `BAR_HTML`, bar WebView, drag/minimize/maximize IPC.
- [x] Do not strip `WS_CAPTION`; `keep_frameless`/`SetWindowSubclass` removed.
- [x] Keep `with_decorations(true)` and standard Windows caption.
- [x] Use standard Minimize / Maximize / Restore / Close buttons.
- [x] Keep WebView2 in the full client area and resize it on `Resized`/DPI changes.
- [x] Keep DWM dark title bar and native rounded corners.
- [x] Preserve resize borders, maximised state restore, window persistence.
- [x] Keep close-to-tray (original feature) and tray Quit.

### Stage 5 — Optimisation

- [x] Remove the second WebView process (title bar) — startup + RAM.
      Process tree now has one WebView2 surface instead of two.
- [x] Review timer policy for unnecessary wakeups: the event loop uses
      `ControlFlow::WaitUntil(next_deadline())`, so it sleeps whenever no trim
      is scheduled instead of polling.
- [x] Avoid unnecessary script evaluation/log work: no per-tick logging, no
      polling of the DOM. The only page script is the one-shot stylesheet and
      its `MutationObserver` on `<head>`.
- [x] Hidden window parking: hiding to the tray while nothing plays sends
      WebView2 to `MemoryUsageLevel::Low` immediately; showing it again or
      starting playback returns `Normal`. Logged as `memory=park` / `memory=wake`.
- [x] Skip redundant `set_bounds` calls: the layout function ignores repeated
      `Resized` events with an unchanged logical size and does nothing while
      the window is minimised, so Spotify is not asked to reflow for nothing.
- [x] Release profile optimised: `opt-level = "s"`, full LTO,
      `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`.
      EXE 1,201,152 → **1,013,248 bytes (−15.6 %)**.
- [x] Startup measured: `window_ready_ms` 697/567 → **542 ms** (warm WebView2).
- [x] Process-tree memory re-measured; see section 5.
- [x] `cargo fmt` and `cargo clippy --all-targets -- -D warnings` clean.
- [x] `cargo test`: **9 passed, 0 failed** (window state, URL policy, timers).

### Stage 6 — Build and functional test

- [x] `cargo build --release --features ublock` succeeds (MSVC, 1 m 36 s
      after the profile change).
- [x] Launch `target\release\rustify-reworked.exe` and the packaged copy.
- [x] Verify standard Windows frame: title text, system Minimize/Maximize/
      Restore/Close, native rounded corners and shadow (screenshots 01–04).
- [x] Verify resize and maximise via the real system button
      (`IsZoomed=true` after clicking the caption button).
- [x] Verify Spotify Web Player loads (`page_load=finished host=open.spotify.com`).
- [x] Existing session/login reused (`RUSTIFY_DATA_DIR=%LOCALAPPDATA%\Rustify`);
      library, playlists and avatar render.
- [x] Playback verified: `audio_playing=true`, progress bar and 0:05/1:41 shown.
- [x] uBlock Origin Lite installed: `ublock_install_ok` in the log.
- [x] Check log for critical errors: none; only expected lifecycle lines.
- [x] Capture four genuine screenshots.

### Stage 7 — Screenshots

- [x] `screenshots/01-main-window.png` (1200×660 windowed)
- [x] `screenshots/02-maximized.png` (1920×1080, system maximise)
- [x] `screenshots/03-spotify-interface.png` (1200×660, playlist page, no upsell dialog)
- [x] `screenshots/04-playlist-test.png` (1200×790, playing “Mirror Talk”, 0:44/2:02)
- [x] Open and visually inspect each PNG (not just existence/size).
- [x] Re-run build/test/screenshots after visual/DPI defects were found.

### Stage 8 — Final report

- [x] Full change list (`docs/CHANGES.md`, README table).
- [x] New project structure (README + `docs/ARCHITECTURE.md`).
- [x] Files changed.
- [x] Bugs fixed.
- [x] Release build result.
- [x] Functional test result.
- [x] Resource measurements.
- [x] EXE path and screenshots path.

### Stage 9 — Custom extensions

- [x] Replaced the single-purpose `ublock.rs` with `extensions.rs`.
- [x] Discovery order: `RUSTIFY_EXTENSIONS` (semicolon list), repeated
      `--ext <folder>`, then every `extensions\*` folder next to the executable.
- [x] Each folder with `manifest.json` is registered through
      `ICoreWebView2Profile7::AddBrowserExtension`; failures are logged per name.
- [x] New `extensions` feature; the old `ublock` name is kept as an alias.
- [x] Verified on the packaged build: `extension_found` →
      `browser_extensions_enabled count=1` → `extension_install_ok name=ublock`.
- [x] README section “Adding your own extensions”; architecture/change log updated.
- [x] Installer still bundles uBOL under `extensions\ublock`; users can drop
      their own MV3 folders next to it.

### Stage 10 — Publication

- [x] Fork contents replaced and pushed to
      <https://github.com/kroniksdwdwd/Rustify-Reworked> (`main`); original
      files replaced by the rework, MIT licence and the preserved original docs
      kept. Commits are authored with the account's canonical GitHub noreply
      identity so GitHub lists the fork owner under Contributors.
- [x] Release published: <https://github.com/kroniksdwdwd/Rustify-Reworked/releases/tag/v0.4.0>
      with `Rustify-Reworked-0.4.0-x64-setup.exe`,
      `Rustify-Reworked-0.4.0-win64.zip` and `SHA256SUMS.txt`.
- [x] Screenshots intentionally not committed (they show the signed-in account
      and playlists); the local copies remain in `screenshots\`.
- [x] Extension settings support added: tray menu, `--extension-page`, direct
      chrome-extension:// navigation.

### Stage 11 — Extension settings and manager (0.4.1)

- [x] Tray menu lists loaded extensions with a settings page and opens their
      `chrome-extension://` URL.
- [x] `--extension-page <folder>` opens an extension page on startup; both
      `--flag value` and `--flag=value` are accepted and unit tested.
- [x] Direct `chrome-extension://` navigation is allowed in the page navigation
      handler, so the tray menu and manager can reach extension UI.
- [x] New standalone `extension-manager/` crate (`eframe`/`egui`, 0.27) with
      list, add, remove (confirmation), refresh, settings launch, error banner.
- [x] Manifest name/description localization for Chrome `__MSG_*__`
      placeholders via `_locales/<default_locale>/messages.json`.
- [x] Fixed the borrow-checker failure (E0502) and verified the manager launches
      and lists uBlock Origin Lite 2026.1124.1811 by its localized name.
- [x] Version bumped to 0.4.1 in `Cargo.toml`, `rustify.rc`, manifest, installer
      and documentation.
- [x] `build.ps1` builds both binaries, the portable folder, the installer, the
      portable zip and `SHA256SUMS.txt`; installer bundles the manager and adds
      a Start Menu shortcut.
- [x] `cargo test --release`: **10 passed, 0 failed**.
- [x] Packaged build verified: `extension_page_requested name=ublock` →
      `navigate=extension` → `extension_page_open
      url=chrome-extension://<id>/dashboard.html`.
- [x] Publish the updated repository and the v0.4.1 release assets:
      <https://github.com/kroniksdwdwd/Rustify-Reworked/releases/tag/v0.4.1>.

### Stage 12 — Chrome Web Store downloads (0.4.2)

- [x] Extension Manager: “Install from Store” dialog accepting a store URL or
      32-character extension ID.
- [x] Chrome-user-agent request to Google's CRX update endpoint; clear errors for
      HTTP 204/404/other and a size cap.
- [x] CRX2/CRX3 container parsing and safe ZIP extraction with path-traversal
      and unpacked-size limits.
- [x] Background worker plus progress/error reporting; duplicate-name guard;
      cleanup of half-extracted folders.
- [x] Install under `extensions\<localized display name>` and refresh the list.
- [x] Unit tests for ID parsing, folder-name sanitizing and an opt-in live
      download test.
- [x] Rebuild 0.4.2, repackage installer/portable, publish repository and
      release: <https://github.com/kroniksdwdwd/Rustify-Reworked/releases/tag/v0.4.2>.

### Stage 13 — Close/exit fix (0.4.3)

- [x] Reproduced the report: after the tray Quit event set
      `ControlFlow::Exit`, the memory-policy block replaced it with
      `WaitUntil`, so the process never terminated.
- [x] Track exit separately and check it before applying the policy deadline.
- [x] Window Close hides to tray; full exit only via the tray item, renamed
      **Close Rustify Reworked**.
- [x] Verified `WM_CLOSE`: window becomes invisible, process stays alive in the
      tray, log shows `close_requested_hidden_to_tray` and `memory=park`.
- [x] Package 0.4.3 and publish:
      <https://github.com/kroniksdwdwd/Rustify-Reworked/releases/tag/v0.4.3>.


---

## 3. Original architecture (as found)

`app/src/main.rs` is a single binary crate using `tao` + `wry` + `webview2-com`:

- **Window:** `tao` decorated window, then `strip_caption()` removes `WS_CAPTION`
  and a `SetWindowSubclass` hook keeps it removed. `DwmSetWindowAttribute` enables
  dark mode and rounded corners. `correct_client_size()` compensates frame size.
- **Custom bar:** a second child WebView2 (`BAR_HTML`) 40 px high, drawn above the
  Spotify WebView. HTML/CSS/SVG implement minimize/maximize/restore/close and drag;
  IPC messages are forwarded into the `tao` event loop.
- **Spotify WebView:** `wry` child webview, navigation allowlist, page-load handler,
  permission deny, popup deny, download deny, scoped CSS hiding upsell buttons.
- **Memory policy (`Policy`):** schedules WebView2 `MemoryUsageLevel::Low` after
  page load hydration (30 s), after pause debounce (25 s), after short resume gaps,
  and periodically (120 s), restoring `Normal` for 300 ms before trimming.
- **Audio watcher:** `ICoreWebView2_8::add_IsDocumentPlayingAudioChanged` drives the
  pause/resume logic.
- **Tray:** `tray-icon` + `muda` menu (show/hide/reload/open data/about/quit);
  close button hides to tray.
- **Single instance:** named mutex `Local\Rustify.SingleInstance` + `FindWindowW`.
- **Persistence:** `%LOCALAPPDATA%\Rustify\window.txt` (width, height, maximized, x, y)
  and `rustify.log` (rotated at 2 MB).
- **Optional features:** `bench` (CDP/URL/timing flags), `ublock` (unpacked uBOL).

### Known defects / risks found while reading

- `[!]` **Frameless hack is fragile.** `strip_caption` removes `WS_CAPTION` while
  keeping `WS_THICKFRAME`; tao re-applies caption on flag changes. It also conflicts
  with the task requirement for a genuine Windows frame.
- `[!]` **Two WebView2 environments.** The bar WebView is a whole extra browser
  process/renderer for 40 px of HTML, increasing startup time, RAM and complexity.
- `[!]` **Version drift.** `Cargo.toml` says 0.3.0, `app/rustify.rc` says 0.2.0,
  installer says 0.3.0.
- `[!]` **`correct_client_size` uses the current style** after caption stripping and
  is a workaround for the frameless hack.
- `[!]` **`save_window_state` uses inner size for width/height** and restores it as
  builder inner size, while frameless correction changes outer size; this can drift.
- `[!]` `Layout` only updates on resize; initial bar/main rect math is duplicated.
- `[?]` No automated tests at all; no `rustfmt.toml` / clippy configuration.
- `[?]` `main.rs` has a mixture of concerns; diagnostics hard-coded in Russian
  Windows boxes is fine, but messages mention only "Rustify".
- `[!]` Original repo build status: toolchain missing on this machine (see below).

---

## 4. Problems and fixes

| Date | Problem | Resolution | Status |
|---|---|---|---|
| 2026-12-12 | `rustc`/`cargo`/`rustup` not on PATH and not installed | Installed rustup + MSVC Build Tools; builds run through `vcvars64.bat` | DONE |
| 2026-12-12 | No MSVC linker (`link.exe`, `kernel32.lib` not found) | Added the vcvars64 environment to every build command | DONE |
| 2026-12-12 | Custom 40 px HTML title bar required by original design | Removed; real Windows caption restored | DONE |
| 2026-12-13 | User asked for the Premium button and Install/Download link to be hidden again | Scoped stylesheet re-added (`UPSELL_FILTER_JS`); audio ads and playback untouched | DONE |
| 2026-12-13 | User asked to hide the “Бери музыку с собой / 3 месяца Premium” offer dialog as well | `UPSELL_FILTER_JS` now also hides offer dialogs by text/`:has()` selector, with a body `MutationObserver`; verified the playlist page opens without it | DONE |
| 2026-12-13 | User asked for uBlock Origin Lite in the shipped build | Bundled uBOL 2026.1124.1811 under `extensions\ublock`, built with `--features ublock`; verified `ublock_install_ok` | DONE |
| 2026-12-13 | Screenshots were DPI-virtualised (125 % scaling) and cropped/offset | Capture helper calls `SetProcessDPIAware` and uses physical window rect | DONE |
| 2026-12-13 | A topmost terminal window overlapped the bottom of windowed shots | Captures taken with the terminal minimised; maximised shot taken full-screen | DONE |
| 2026-12-13 | Two WebView2 surfaces and polling wakeups cost startup/RAM | Single surface, `WaitUntil` deadlines, hidden parking, redundant-resize skip | DONE |
| 2026-12-13 | Extension manager did not compile: E0502 (immutable borrow of `self.extensions` held across a closure that called `&mut self` methods) | Actions are collected into a local enum and applied after the list loop; settings receive a cloned entry | DONE |
| 2026-12-13 | Extension manager showed `__MSG_extName__` instead of the extension name | Resolve Chrome i18n placeholders from `_locales/<default_locale>/messages.json`, fall back to the folder name | DONE |
| 2026-12-13 | Installer and portable artifacts were still 0.4.0 and `build.ps1` only produced the setup EXE | Bumped resources/installer to 0.4.1; `build.ps1` now builds both apps, the portable folder, installer, zip and SHA-256 sums | DONE |
| 2026-12-13 | App never exited: `ControlFlow::Exit` from tray Quit was overwritten by the memory-policy `WaitUntil` | Explicit `should_exit` flag checked before the policy block; tray item renamed **Close Rustify Reworked** | DONE |

---

## 5. Build / test results

- Baseline original build: **succeeded** (MSVC, `app/target/release/rustify.exe`).
- Rework release build: **succeeded** with `--features ublock` (incremental 0.4.1
  build 20.7 s with the cached dependency graph).
- `cargo check`: clean. `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo test --release`: **10 passed, 0 failed** (window state, URL policy,
  timers, `--extension-page` parsing).
- Extension Manager `cargo test --release`: **2 passed** plus an opt-in live
  Chrome Web Store test (`--ignored`): **1 passed** (download, CRX3 parse, ZIP
  extraction, manifest read).
- `cargo clippy --release --all-targets -- -D warnings`: clean for both crates.
- Binary size: **1,042,944 bytes** (original baseline build 1,201,152 bytes).
  Extension manager: **3,914,752 bytes**.
- Startup `window_ready_ms`: **893** in the packaged 0.4.1 run (varies with the
  WebView2 runtime cache).
- Functional: native frame/buttons, maximise, resize, Spotify load, signed-in
  library, playback (`audio_playing=true`), uBlock install — all verified.
- Extension settings verified from the packaged build:
  `extension_page_requested name=ublock` → `navigate=extension` →
  `extension_page_open url=chrome-extension://<id>/dashboard.html`.
- Extension manager verified visually (screenshot 06): lists uBlock Origin
  Lite 2026.1124.1811, resolves the localized `__MSG_extName__` and can launch
  `rustify-reworked.exe --extension-page <folder>`.
- Memory policy observed in log: `memory=normal` → `memory=low` after the
  30 s hydrate delay; `memory=park` on tray hide; `memory=wake` on restore.

Packaged output (0.4.1):

- `dist\Rustify Reworked\rustify-reworked.exe` (version resource 0.4.1)
- `dist\Rustify Reworked\rustify-extension-manager.exe`
- `dist\Rustify Reworked\extensions\ublock\` (31.7 MB uBOL payload)
- `dist\Rustify Reworked\LICENSE.txt`, `NOTICE.txt`, `README.txt`,
  `UBOL_LICENSE.txt`, `UBOL_SOURCE.txt`
- `dist\Rustify-Reworked-0.4.1-win64.zip` (portable bundle, 11.7 MB,
  SHA-256 `fd3645…ede1`)
- `dist\Rustify-Reworked-0.4.1-x64-setup.exe` (NSIS per-user installer, 8.1 MB,
  SHA-256 `4bd136…b4ef`)
- `dist\SHA256SUMS.txt`

Packaged output (0.4.2):

- `dist\Rustify Reworked\rustify-reworked.exe` (version resource 0.4.2,
  1,042,944 bytes)
- `dist\Rustify Reworked\rustify-extension-manager.exe` (0.2.0, 5,060,096 bytes)
- `dist\Rustify-Reworked-0.4.2-win64.zip` (portable bundle, 12,328,109 bytes,
  SHA-256 `347e94…b71145b`)
- `dist\Rustify-Reworked-0.4.2-x64-setup.exe` (NSIS per-user installer,
  8,638,648 bytes, SHA-256 `c3328d…cdfa4`)
- Startup smoke test: `window_ready_ms=646`, uBlock installed, login page
  loaded (`page_load=finished host=open.spotify.com`).

Packaged output (0.4.3):

- `dist\Rustify Reworked\rustify-reworked.exe` (version resource 0.4.3,
  1,042,944 bytes)
- `dist\Rustify Reworked\rustify-extension-manager.exe` (0.2.0, 5,060,096 bytes)
- `dist\Rustify-Reworked-0.4.3-win64.zip` (portable bundle, 12,328,174 bytes,
  SHA-256 `c676de…3ab6`)
- `dist\Rustify-Reworked-0.4.3-x64-setup.exe` (NSIS per-user installer,
  8,638,688 bytes, SHA-256 `05dba2…b13a`)
- Close/exit smoke test: `WM_CLOSE` hides the window (`visible=False`), the
  process stays in the tray and logs `close_requested_hidden_to_tray` +
  `memory=park`.

Published:

- Repository: <https://github.com/kroniksdwdwd/Rustify-Reworked>
- Latest release: <https://github.com/kroniksdwdwd/Rustify-Reworked/releases/tag/v0.4.3>
- Previous releases:
  <https://github.com/kroniksdwdwd/Rustify-Reworked/releases/tag/v0.4.2>,
  <https://github.com/kroniksdwdwd/Rustify-Reworked/releases/tag/v0.4.1>

---

## 6. Files created/modified

- `PROGRESS.md` — development journal (this file).
- `app/src/main.rs` — rewritten entry point.
- `app/src/app.rs`, `config.rs`, `logging.rs`, `memory.rs`, `webview.rs`,
  `window.rs`, `tray.rs`, `platform.rs`, `assets.rs`, `extensions.rs` — modules.
- `app/Cargo.toml` — name/version, `anyhow`, optimised release profile.
- `app/rustify.rc`, `app/rustify.exe.manifest` — 0.4.3 identity.
- `app/installer/rustify.nsi`, `app/installer/build.ps1` — 0.4.3 metadata,
  extension-manager bundling, portable folder/zip and SHA-256 output.
- `extension-manager/` — standalone egui crate:
  `Cargo.toml`, `src/main.rs`, `src/app.rs`, `src/extension.rs`, `src/store.rs`,
  `src/utils.rs` (Chrome Web Store download, CRX parsing, safe extraction).
- `README.md` — project README; table of changes, requirements, privacy,
  extension manager and Chrome Web Store notes.
- `docs/ARCHITECTURE.md`, `docs/CHANGES.md` — design and change log (0.4.3).
- `NOTICE.md` — provenance/credits; `LICENSE` left unchanged.
- `docs/ORIGINAL_README.md`, `docs/ORIGINAL_LICENSE.txt` — preserved originals.
- `screenshots/01-main-window.png` … `04-playlist-test.png`,
  `05-extension-settings.png`, `06-extension-manager.png`,
  `07-store-main.png`, `08-store-dialog.png` — local captures
  (screenshots are intentionally not committed).

---

## 7. Screenshot visual review log

- `01-main-window.png` — 1200×660 windowed. Native dark caption with
  “Rustify Reworked”, system caption buttons, rounded corners, Spotify home
  with the signed-in library. No Premium/Install-Download controls in the nav.
- `02-maximized.png` — 1920×1080 full screen after pressing the real system
  Maximize button; caption and taskbar behave like any Win32 window.
- `03-spotify-interface.png` — the “core” playlist page (98 tracks) at
  1200×660. Confirms the page is untouched except the requested upsell
  elements, and the “Бери музыку с собой” Premium dialog no longer appears.
- `04-playlist-test.png` — playback running from that playlist:
  “Mirror Talk (Mookie)”, 0:44/2:02, pause icon active, working
  previous/next, shuffle, repeat and volume controls.
- `05-extension-settings.png` — uBlock Origin Lite dashboard opened through
  `--extension-page ublock` (chrome-extension:// URL, dark dashboard).
- `06-extension-manager.png` — standalone manager at
  `dist\Rustify Reworked\`: location resolved, “Installed extensions: 1”,
  “uBlock Origin Lite v2026.1124.1811” (localized name resolved).
- `07-store-main.png` — 0.4.2 manager with the new **Install from Store**
  button next to Add Extension and Refresh.
- `08-store-dialog.png` — “Install from Chrome Web Store” dialog: URL/ID field,
  Install/Cancel buttons and the CRX/user-agent caveat.

---

## 8. Next actions (current task)

- [x] Project saved locally and pushed to GitHub.
- [x] Ready 0.4.3 build produced in `dist\` and zipped.
- [ ] Optional polish: retake 01/03 with a shorter window if the bottom
      edge overlaps another topmost window on this desktop.


