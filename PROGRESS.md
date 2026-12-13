# Rustify Reworked — Development Journal

Last updated: 2026-12-12 (initial pass)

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

---

## 5. Build / test results

- Baseline original build: **succeeded** (MSVC, `app/target/release/rustify.exe`).
- Rework release build: **succeeded** with `--features ublock` (1 m 36 s
  including full LTO).
- `cargo check`: clean. `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo test`: **9 passed, 0 failed**.
- Binary size: **1,013,248 bytes** (original baseline build 1,201,152 bytes).
- Startup `window_ready_ms`: **542** (was 567–697 before optimisation).
- Functional: native frame/buttons, maximise, resize, Spotify load, signed-in
  library, playback (`audio_playing=true`), uBlock install — all verified.
- Memory policy observed in log: `memory=normal` → `memory=low` after the
  30 s hydrate delay; `memory=park` on tray hide; `memory=wake` on restore.

Packaged output:

- `dist\Rustify Reworked\rustify-reworked.exe` (hash matches
  `app\target\release\rustify-reworked.exe`)
- `dist\Rustify Reworked\extensions\ublock\` (31.7 MB uBOL payload)
- `dist\Rustify Reworked\LICENSE.txt`, `NOTICE.txt`, `README.txt`,
  `UBOL_LICENSE.txt`, `UBOL_SOURCE.txt`
- `dist\Rustify-Reworked-0.4.0-win64.zip` (single-file portable bundle, 14.7 MB)
- `dist\Rustify-Reworked-0.4.0-x64-setup.exe` (NSIS per-user installer, 6.6 MB)
- `dist\SHA256SUMS.txt`

Published:

- Repository: <https://github.com/kroniksdwdwd/Rustify-Reworked>
- Release: <https://github.com/kroniksdwdwd/Rustify-Reworked/releases/tag/v0.4.0>

---

## 6. Files created/modified

- `PROGRESS.md` — development journal (this file).
- `app/src/main.rs` — rewritten entry point.
- `app/src/app.rs`, `config.rs`, `logging.rs`, `memory.rs`, `webview.rs`,
  `window.rs`, `tray.rs`, `platform.rs`, `assets.rs`, `ublock.rs` — new modules.
- `app/Cargo.toml` — new name/version, `anyhow`, optimised release profile.
- `app/rustify.rc`, `app/rustify.exe.manifest` — 0.4.0 identity.
- `app/installer/rustify.nsi`, `app/installer/build.ps1` — new installer metadata.
- `README.md` — new project README; table of changes, requirements, privacy.
- `docs/ARCHITECTURE.md`, `docs/CHANGES.md` — design and change log.
- `NOTICE.md` — provenance/credits; `LICENSE` left unchanged.
- `docs/ORIGINAL_README.md`, `docs/ORIGINAL_LICENSE.txt` — preserved originals.
- `screenshots/01-main-window.png` … `04-playlist-test.png` — four real captures.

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

---

## 8. Next actions (current task)

- [x] Project saved locally; no push/upload.
- [x] Ready build produced in `dist\` and zipped.
- [ ] Optional polish: retake 01/03 with a shorter window if the bottom
      edge overlaps another topmost window on this desktop.


