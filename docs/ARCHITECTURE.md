# Architecture — Rustify Reworked

This document describes the 0.4.3 rework. It is derived from the original
Rustify design; see `docs/ORIGINAL_README.md` for the original project.

## Goals

1. Keep the product small: a native Rust shell around the official Spotify Web
   Player, using the system WebView2 runtime.
2. Use a genuine Windows 11 frame. No HTML/CSS imitation of a title bar.
3. Separate concerns so the shell, window lifecycle, memory policy and platform
   code can be read and tested independently.
4. Keep page modification to the disclosed minimum. The shipping build injects
   one scoped stylesheet that hides the top-nav Premium upsell, the
   Install/Download app link and the Premium offer dialog. Playback, DRM and
   audio ads are not touched.

## Process model

```text
rustify-reworked.exe (Rust, tao/win32 event loop)
├── tray icon + muda menu
├── native top-level window (WS_OVERLAPPEDWINDOW, system caption)
│   └── WebView2 child (full client area)
│       └── open.spotify.com (Spotify's own player, Widevine/PlayReady)
└── WebView2 runtime processes (browser, renderer, GPU, utility)
```

There is exactly one WebView. The original app created a second child WebView
for a 40 px HTML title bar. That surface, its IPC channel and its duplicated
browser arguments are gone.

## Modules

| Module | Responsibility |
|---|---|
| `main.rs` | Process entry. Converts fatal errors into a native message box. |
| `app.rs` | Builds the event loop, owns `UserEvent`, wires tray/webview/window, handles close-to-tray and quit, drives the trim policy. |
| `config.rs` | App identity constants, option parsing (env + bench flags), navigation allowlist, `WindowState` load/save/parse, unit tests. |
| `logging.rs` | Append-only log with millisecond timestamps, 2 MB rotation, mutex-protected writer. |
| `memory.rs` | Pure `TrimPolicy` scheduler returning `Trim` / `RestoreLow` actions; testable with injected `Instant`s. |
| `webview.rs` | Creates the only WebView2, installs navigation/popup/download/permission policy, subscribes to `IsDocumentPlayingAudioChanged`. |
| `window.rs` | Creates the decorated tao window, applies DWM dark caption/corners, lays out the WebView to the client area, persists window state. |
| `tray.rs` | Tray icon and menu; maps menu ids to `UserEvent`s. |
| `platform.rs` | Named mutex single-instance guard, DWM calls, message boxes, `ShellExecuteW` external links, About text. |
| `assets.rs` | Decodes the embedded RGBA PNG once for the window and tray icons. |
| `extensions.rs` | Feature-gated loader: discovers unpacked MV3 extensions from `extensions\`, `--ext` and `RUSTIFY_EXTENSIONS`, registers each with the WebView2 profile, and resolves a `chrome-extension://` URL for its settings page. |

## Extension settings and manager

WebView2 has no toolbar or built-in extension manager, so extension UI is
reached through `chrome-extension://<id>/<page>` navigation. For each loaded
extension the app remembers its options page (`options_ui`, `options_page` or
the action popup) and can open it:

- from the tray menu (one entry per extension with a settings page);
- with `--extension-page <folder>` on the command line;
- by navigating directly to a `chrome-extension://` URL.

`extension-manager/` is a separate `eframe`/`egui` binary shipped next to the
main executable. It scans `extensions\`, reads each `manifest.json`, resolves
Chrome i18n placeholders (`__MSG_extName__`) from `_locales`, copies new
extension folders in, deletes them after confirmation, and starts the main app
with `--extension-page` for settings. It can also fetch a public extension from
the Chrome Web Store update endpoint: the response is a CRX2/CRX3 container, the
ZIP payload is extracted with path and size limits, and the result is installed
under `extensions\<display name>`. The main app keeps its own navigation policy;
the manager only edits folders on disk.

## Startup sequence

1. Record process start time and build `Options` from environment and (in
   `bench` builds) command-line flags.
2. Create the data directory and open the log.
3. Acquire `Local\RustifyReworked.SingleInstance`; if held, restore the existing
   window and exit.
4. Read `window.txt`, clamped to sane sizes; discard off-screen positions.
5. Create a hidden, decorated `tao` window. DWM is asked for dark caption and
   rounded corners; the caption itself is untouched.
6. Create the WebView2 with a persistent `WebContext` under `WebView2\`.
7. Attach the audio watcher and start the trim scheduler.
8. Restore maximised state, show and focus the window.
9. Create the tray icon.
10. Enter the event loop.

## Event flow

`tao` delivers window events (close, resize, DPI change) directly. WebView2
callbacks (navigation, page load, popup, download) and tray callbacks send
`UserEvent`s through `EventLoopProxy`, so all UI work stays on the main thread.

Close-to-tray: if a tray icon exists, the system Close button hides the window
and saves state; Quit in the tray menu exits the process. If tray creation
fails, Close exits normally.

## Native frame

- `WindowBuilder::with_decorations(true)`.
- No `WS_CAPTION` manipulation, no `SetWindowSubclass`, no frameless
  `WM_STYLECHANGING` hook.
- `DwmSetWindowAttribute` with `DWMWA_USE_IMMERSIVE_DARK_MODE` and
  `DWMWA_WINDOW_CORNER_PREFERENCE` only. These affect painting, not frame
  ownership.
- The WebView bounds are recomputed from `Window::inner_size()` on every
  `Resized` and `ScaleFactorChanged` event, using logical pixels.

## Security boundaries

- The Spotify WebView has no IPC bridge to the Rust process. Native events are
  one-way (`tao`/tray → app); page JavaScript cannot call native code.
- Top-level navigation: HTTPS + `open.spotify.com`, `accounts.spotify.com`,
  `www.spotify.com`, `spotify.com`, `challenges.cloudflare.com`.
- `chrome-extension://` navigation is accepted for loaded extension pages so
  the user can reach extension settings; the app does not inject a bridge.
- All other HTTP(S) URLs open in the system browser; non-HTTP schemes are
  dropped.
- New-window requests, downloads and permission prompts are denied.
- DevTools are compiled off in release unless the `bench` feature is enabled.
- Logs contain hosts and lifecycle events, not track metadata, cookies or URLs
  with query strings.

## Memory policy

`TrimPolicy` is a deterministic state machine. It tracks:

- `hydrate_due` — 30 s after `PageLoadEvent::Finished`;
- `pause_due` — 25 s after audio stops;
- `post_gap_due` — 15 s after a resume within the 20 s short-gap window;
- `periodic_due` — 120 s floor;
- `low_due` — 300 ms after a `Normal` request, when `Low` is restored.

`poll(now)` returns the action to apply; `next_deadline()` lets the event loop
sleep until the next useful instant (`ControlFlow::WaitUntil`). Unit tests cover
hydrate, debounce, quick resume and long pause cases.

## Persistence format

`window.txt` is five lines: width, height, maximized (`0`/`1`), x, y. It is
written atomically via a temporary file. While maximised, the previous
restored size and position are retained so un-maximising after restart behaves
predictably.

## Deliberate removals

- The 40 px HTML title bar, its SVG icons, IPC messages (`drag`, `minimize`,
  `toggle-max`, `close`) and the extra WebView.
- The `strip_caption` subclass and `AdjustWindowRectEx` size correction, both
  workarounds for the frameless hack.
- Everything else that used to modify the player. The only remaining page
  change is the scoped Premium/Download upsell filter described above, plus an
  optional uBlock Origin Lite payload when the `ublock` feature and extension
  folder are present.
