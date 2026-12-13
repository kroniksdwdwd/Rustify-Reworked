use std::fmt::Display;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static APP_START: OnceLock<Instant> = OnceLock::new();
static LOG: OnceLock<Mutex<fs::File>> = OnceLock::new();
const MAX_LOG_SIZE: u64 = 2 * 1024 * 1024;

/// Records the process start time used for relative log timestamps.
pub fn mark_start(start: Instant) {
    let _ = APP_START.set(start);
}

/// Opens the log file, rotating the previous one when it grows past 2 MB.
pub fn init(path: &Path) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(metadata) = fs::metadata(path) {
        if metadata.len() > MAX_LOG_SIZE {
            let old = path.with_extension("log.1");
            let _ = fs::remove_file(&old);
            let _ = fs::rename(path, old);
        }
    }
    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(file) => {
            let _ = LOG.set(Mutex::new(file));
        }
        Err(error) => {
            eprintln!("could not open log {}: {error}", path.display());
        }
    }
}

pub fn log(message: impl Display) {
    let elapsed = APP_START
        .get()
        .map(|start| start.elapsed().as_millis())
        .unwrap_or(0);
    let message = message.to_string();
    if let Some(sink) = LOG.get() {
        if let Ok(mut file) = sink.lock() {
            let _ = writeln!(file, "[{elapsed:>7} ms] {message}");
        }
    }
    #[cfg(debug_assertions)]
    eprintln!("[{elapsed:>7} ms] {message}");
}
