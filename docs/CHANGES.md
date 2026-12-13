# Change log — Rustify Reworked

## 0.4.0 — 2026-12-13

Rework of Rustify 0.3.0. Local modification; not published to GitHub.

### Window and platform

- Replaced the custom 40 px HTML title bar with the genuine Windows 11 caption.
- Removed `strip_caption()` and the `keep_frameless` `WM_STYLECHANGING`
  subclass; the window now has real system Minimize, Maximize/Restore, Close,
  resize borders, snap layouts and DWM shadow.
- Removed the `AdjustWindowRectEx` client-size workaround that existed only to
  compensate for the frameless style.
- Kept native dark caption and rounded corners via DWM attributes.
- Native close-to-tray behaviour preserved; tray Quit exits.

### Architecture

- Split `main.rs` into `app`, `config`, `logging`, `memory`, `webview`,
  `window`, `tray`, `platform`, `assets` and optional `ublock` modules.
- Added `anyhow` contexts around startup, WebView creation, audio subscription
  and extension installation.
- Window-state parsing and saving moved to `config.rs`, with atomic writes and
  unit tests.
- URL allowlist, start-URL validation and memory scheduler are unit tested.
- Removed dead code tied to the old chrome bar.

### Product behaviour

- Restored a single scoped cosmetic script: it hides Spotify's top-nav
  Premium upsell button, the Install/Download app link and the Premium offer
  dialog. No other page UI, playback, DRM or audio-ad path is modified.
- uBlock Origin Lite 2026.1124.1811 is bundled in the packaged release and
  loaded from `extensions\ublock`; the `extensions` feature (and the older
  `ublock` alias) enables loading any unpacked MV3 extension from
  `extensions\`, `--ext` or `RUSTIFY_EXTENSIONS`.
- One WebView2 surface instead of two, reducing startup work and process count.
- Log file renamed to `rustify-reworked.log`; data directory renamed to
  `Rustify Reworked`. `RUSTIFY_DATA_DIR` and `RUSTIFY_START_URL` allow reusing
  an existing profile or opening a specific Spotify page.
- Tray menu and dialogs use the new product name.
- Existing memory trim timings preserved (30 s hydrate, 25 s pause, 15 s
  post-gap, 120 s periodic, 300 ms restore).

### Identity and documentation

- Package, binary, version resource, manifest, installer metadata, README and
  notices renamed to Rustify Reworked 0.4.0.
- Original MIT licence preserved unchanged; original README and licence copied
  to `docs/` and credits added in `README.md` and `NOTICE.md`.
- Added `docs/ARCHITECTURE.md`, `PROGRESS.md` and four application screenshots.
