use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use url::Url;

pub const APP_NAME: &str = "Rustify Reworked";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const START_URL: &str = "https://open.spotify.com/";
pub const WINDOW_STATE_FILE: &str = "window.txt";
pub const LOG_FILE: &str = "rustify-reworked.log";

pub const DEFAULT_WIDTH: f64 = 1280.0;
pub const DEFAULT_HEIGHT: f64 = 800.0;
pub const MIN_WIDTH: f64 = 720.0;
pub const MIN_HEIGHT: f64 = 480.0;
const MAX_WIDTH: f64 = 3840.0;
const MAX_HEIGHT: f64 = 2160.0;

/// Delay after a page finishes loading before the first memory trim.
pub const HYDRATE_DELAY: Duration = Duration::from_secs(30);
/// Delay after playback pauses before trimming.
pub const PAUSE_DEBOUNCE: Duration = Duration::from_secs(25);
/// Periodic trim interval while the app is open.
pub const TRIM_INTERVAL: Duration = Duration::from_secs(120);
/// Trim after a short pause/resume gap (prevents trimming between tracks).
pub const POST_GAP_DELAY: Duration = Duration::from_secs(15);
/// A resume inside this window is treated as a track change, not a new session.
pub const SHORT_GAP: Duration = Duration::from_secs(20);
/// Time spent in `Normal` before dropping back to `Low`.
pub const TRIM_RESTORE_DELAY: Duration = Duration::from_millis(300);

#[derive(Debug, Clone)]
pub struct Options {
    pub data_dir: PathBuf,
    pub log_path: PathBuf,
    pub start_url: String,
    pub cdp_port: Option<String>,
    pub no_trim: bool,
    pub trim_interval: Duration,
    pub pause_debounce: Duration,
    pub post_gap_delay: Duration,
    /// Extension folder whose settings page should be opened on start-up
    /// (`--extension-page <folder>`).
    pub extension_page: Option<String>,
}

impl Options {
    pub fn from_env() -> Self {
        let args: Vec<String> = env::args().collect();

        let data_dir = env::var_os("RUSTIFY_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| bench_arg(&args, "--profile").map(PathBuf::from))
            .unwrap_or_else(default_data_dir);

        let log_path = bench_arg(&args, "--log")
            .map(PathBuf::from)
            .unwrap_or_else(|| data_dir.join(LOG_FILE));

        let mut start_url = START_URL.to_string();
        let requested_url = env::var("RUSTIFY_START_URL")
            .ok()
            .or_else(|| bench_arg(&args, "--url"));
        if let Some(candidate) = requested_url {
            if is_safe_start_url(&candidate) {
                start_url = candidate;
            }
        }

        Self {
            data_dir,
            log_path,
            start_url,
            cdp_port: bench_arg(&args, "--cdp"),
            no_trim: cfg!(feature = "bench") && args.iter().any(|arg| arg == "--no-trim"),
            trim_interval: seconds_arg(&args, "--trim-sec", TRIM_INTERVAL),
            pause_debounce: seconds_arg(&args, "--pause-sec", PAUSE_DEBOUNCE),
            post_gap_delay: seconds_arg(&args, "--gap-sec", POST_GAP_DELAY),
            extension_page: value_arg(&args, "--extension-page"),
        }
    }
}

/// Reads `--flag value` or `--flag=value` from the real command line. Unlike
/// [`bench_arg`] this works in shipping builds.
fn value_arg(args: &[String], name: &str) -> Option<String> {
    let inline = args
        .iter()
        .find_map(|arg| {
            arg.strip_prefix(name)
                .and_then(|rest| rest.strip_prefix('='))
        })
        .map(str::to_owned);
    if inline.is_some() {
        return inline;
    }
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .cloned()
        .filter(|value| !value.is_empty())
}

fn bench_arg(args: &[String], name: &str) -> Option<String> {
    if !cfg!(feature = "bench") {
        return None;
    }
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn seconds_arg(args: &[String], name: &str, default: Duration) -> Duration {
    bench_arg(args, name)
        .and_then(|value| value.parse::<u64>().ok())
        .map(Duration::from_secs)
        .unwrap_or(default)
}

pub fn default_data_dir() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_NAME)
}

pub fn is_allowed_host(host: Option<&str>) -> bool {
    matches!(
        host,
        Some("open.spotify.com")
            | Some("accounts.spotify.com")
            | Some("www.spotify.com")
            | Some("spotify.com")
            | Some("challenges.cloudflare.com")
    )
}

pub fn is_safe_start_url(candidate: &str) -> bool {
    Url::parse(candidate)
        .map(|url| url.scheme() == "https" && is_allowed_host(url.host_str()))
        .unwrap_or(false)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowState {
    pub width: f64,
    pub height: f64,
    pub maximized: bool,
    pub position: Option<(f64, f64)>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            maximized: false,
            position: None,
        }
    }
}

impl WindowState {
    pub fn load(data_dir: &Path) -> Self {
        fs::read_to_string(data_dir.join(WINDOW_STATE_FILE))
            .ok()
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) -> io::Result<()> {
        fs::create_dir_all(data_dir)?;
        let target = data_dir.join(WINDOW_STATE_FILE);
        let temporary = data_dir.join(format!("{WINDOW_STATE_FILE}.tmp"));
        fs::write(&temporary, self.serialize())?;
        fs::rename(temporary, target)
    }

    pub fn parse(text: &str) -> Self {
        let defaults = Self::default();
        let mut lines = text.lines();
        let width = lines
            .next()
            .and_then(|value| value.trim().parse::<f64>().ok())
            .unwrap_or(defaults.width)
            .clamp(MIN_WIDTH, MAX_WIDTH);
        let height = lines
            .next()
            .and_then(|value| value.trim().parse::<f64>().ok())
            .unwrap_or(defaults.height)
            .clamp(MIN_HEIGHT, MAX_HEIGHT);
        let maximized = lines
            .next()
            .map(|value| value.trim() == "1")
            .unwrap_or(false);
        let x = lines
            .next()
            .and_then(|value| value.trim().parse::<f64>().ok());
        let y = lines
            .next()
            .and_then(|value| value.trim().parse::<f64>().ok());
        let position = x.zip(y);

        Self {
            width,
            height,
            maximized,
            position,
        }
    }

    pub fn serialize(&self) -> String {
        let (x, y) = self
            .position
            .map(|(x, y)| (format!("{x:.0}"), format!("{y:.0}")))
            .unwrap_or_default();
        format!(
            "{:.0}\n{:.0}\n{}\n{}\n{}",
            self.width.max(MIN_WIDTH),
            self.height.max(MIN_HEIGHT),
            u8::from(self.maximized),
            x,
            y
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_state_round_trips() {
        let state = WindowState {
            width: 1440.0,
            height: 900.0,
            maximized: true,
            position: Some((120.0, 64.0)),
        };
        assert_eq!(WindowState::parse(&state.serialize()), state);
    }

    #[test]
    fn window_state_clamps_invalid_dimensions() {
        let state = WindowState::parse("10\n99999\n0\n10\n20");
        assert_eq!(state.width, MIN_WIDTH);
        assert_eq!(state.height, MAX_HEIGHT);
        assert_eq!(state.position, Some((10.0, 20.0)));
    }

    #[test]
    fn window_state_defaults_on_garbage() {
        let state = WindowState::parse("nonsense");
        assert_eq!(state, WindowState::default());
    }

    #[test]
    fn only_spotify_hosts_are_allowed() {
        assert!(is_allowed_host(Some("open.spotify.com")));
        assert!(is_allowed_host(Some("accounts.spotify.com")));
        assert!(!is_allowed_host(Some("evil-spotify.com")));
        assert!(!is_allowed_host(None));
    }

    #[test]
    fn extension_page_flag_accepts_both_forms() {
        let split = vec![
            "rustify-reworked.exe".to_string(),
            "--extension-page".to_string(),
            "ublock".to_string(),
        ];
        assert_eq!(
            value_arg(&split, "--extension-page").as_deref(),
            Some("ublock")
        );

        let inline = vec![
            "rustify-reworked.exe".to_string(),
            "--extension-page=uBlock".to_string(),
        ];
        assert_eq!(
            value_arg(&inline, "--extension-page").as_deref(),
            Some("uBlock")
        );
        assert_eq!(value_arg(&inline[..1], "--extension-page"), None);
    }

    #[test]
    fn start_url_must_be_https_spotify() {
        assert!(is_safe_start_url(
            "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M"
        ));
        assert!(!is_safe_start_url("http://open.spotify.com/"));
        assert!(!is_safe_start_url("https://example.com/"));
        assert!(!is_safe_start_url("javascript:alert(1)"));
    }
}
