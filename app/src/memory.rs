use std::time::{Duration, Instant};

use wry::{MemoryUsageLevel, WebView, WebViewExtWindows};

use crate::config::{HYDRATE_DELAY, SHORT_GAP, TRIM_RESTORE_DELAY};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryAction {
    None,
    /// Ask WebView2 for a trim, then restore `Low` shortly afterwards.
    Trim,
    /// Return to `Low` once the trim has settled.
    RestoreLow,
}

pub struct TrimPolicy {
    hydrate_due: Option<Instant>,
    pause_due: Option<Instant>,
    post_gap_due: Option<Instant>,
    low_due: Option<Instant>,
    periodic_due: Instant,
    paused_at: Option<Instant>,
    playing: bool,
    trim_interval: Duration,
    pause_debounce: Duration,
    post_gap_delay: Duration,
}

impl TrimPolicy {
    pub fn new(
        trim_interval: Duration,
        pause_debounce: Duration,
        post_gap_delay: Duration,
    ) -> Self {
        Self {
            hydrate_due: None,
            pause_due: None,
            post_gap_due: None,
            low_due: None,
            periodic_due: Instant::now() + trim_interval,
            paused_at: None,
            playing: false,
            trim_interval,
            pause_debounce,
            post_gap_delay,
        }
    }

    pub fn on_page_finished(&mut self, now: Instant) {
        self.hydrate_due = Some(now + HYDRATE_DELAY);
        self.periodic_due = now + self.trim_interval;
    }

    pub fn on_audio_changed(&mut self, now: Instant, playing: bool) {
        if self.playing == playing {
            return;
        }
        self.playing = playing;

        if playing {
            self.pause_due = None;
            if let Some(paused_at) = self.paused_at.take() {
                if now.saturating_duration_since(paused_at) <= SHORT_GAP {
                    self.post_gap_due = Some(now + self.post_gap_delay);
                }
            }
        } else {
            self.paused_at = Some(now);
            self.pause_due = Some(now + self.pause_debounce);
        }
    }

    pub fn poll(&mut self, now: Instant) -> MemoryAction {
        if let Some(due) = self.low_due {
            if now >= due {
                self.low_due = None;
                return MemoryAction::RestoreLow;
            }
            return MemoryAction::None;
        }

        if let Some(due) = self.hydrate_due {
            if now >= due {
                self.hydrate_due = None;
                return self.start_trim(now);
            }
        }

        if let Some(due) = self.post_gap_due {
            if now >= due {
                self.post_gap_due = None;
                return self.start_trim(now);
            }
        }

        if let Some(due) = self.pause_due {
            if now >= due {
                self.pause_due = None;
                if !self.playing {
                    return self.start_trim(now);
                }
            }
        }

        if now >= self.periodic_due {
            return self.start_trim(now);
        }

        MemoryAction::None
    }

    fn start_trim(&mut self, now: Instant) -> MemoryAction {
        if self.low_due.is_some() {
            return MemoryAction::None;
        }
        self.low_due = Some(now + TRIM_RESTORE_DELAY);
        self.periodic_due = now + self.trim_interval;
        MemoryAction::Trim
    }

    pub fn next_deadline(&self) -> Instant {
        let mut deadline = self.periodic_due;
        for value in [
            self.hydrate_due,
            self.pause_due,
            self.post_gap_due,
            self.low_due,
        ]
        .into_iter()
        .flatten()
        {
            if value < deadline {
                deadline = value;
            }
        }
        deadline
    }
}

fn set(webview: &WebView, level: MemoryUsageLevel, label: &str) {
    match webview.set_memory_usage_level(level) {
        Ok(()) => crate::logging::log(format!("memory={label}")),
        Err(error) => crate::logging::log(format!("memory={label} error={error}")),
    }
}

pub fn apply(webview: &WebView, action: MemoryAction) {
    match action {
        MemoryAction::Trim => set(webview, MemoryUsageLevel::Normal, "normal"),
        MemoryAction::RestoreLow => set(webview, MemoryUsageLevel::Low, "low"),
        MemoryAction::None => {}
    }
}

/// Called when the window is hidden to the tray and nothing is playing: the
/// renderer has nothing to draw, so release the memory budget immediately
/// instead of waiting for the periodic trim.
pub fn park(webview: &WebView) {
    set(webview, MemoryUsageLevel::Low, "park");
}

/// Called when the window is shown again or playback starts: give WebView2 its
/// normal budget back so rendering and audio decoding are not constrained.
pub fn wake(webview: &WebView) {
    set(webview, MemoryUsageLevel::Normal, "wake");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> TrimPolicy {
        TrimPolicy::new(
            Duration::from_secs(120),
            Duration::from_secs(25),
            Duration::from_secs(15),
        )
    }

    #[test]
    fn page_finish_schedules_hydrate_trim() {
        let base = Instant::now();
        let mut policy = policy();
        policy.on_page_finished(base);
        assert_eq!(
            policy.poll(base + Duration::from_secs(29)),
            MemoryAction::None
        );
        assert_eq!(
            policy.poll(base + Duration::from_secs(30)),
            MemoryAction::Trim
        );
        assert_eq!(
            policy.poll(base + Duration::from_millis(30_300)),
            MemoryAction::RestoreLow
        );
    }

    #[test]
    fn pause_trim_is_debounced() {
        let base = Instant::now();
        let mut policy = policy();
        policy.on_audio_changed(base, true);
        policy.on_audio_changed(base + Duration::from_secs(1), false);
        assert_eq!(
            policy.poll(base + Duration::from_secs(20)),
            MemoryAction::None
        );
        assert_eq!(
            policy.poll(base + Duration::from_secs(27)),
            MemoryAction::Trim
        );
    }

    #[test]
    fn quick_resume_schedules_post_gap_trim() {
        let base = Instant::now();
        let mut policy = policy();
        policy.on_audio_changed(base, true);
        policy.on_audio_changed(base + Duration::from_secs(1), false);
        policy.on_audio_changed(base + Duration::from_secs(5), true);
        assert_eq!(
            policy.poll(base + Duration::from_secs(20)),
            MemoryAction::Trim
        );
    }

    #[test]
    fn long_pause_does_not_trim_after_resume() {
        let base = Instant::now();
        let mut policy = policy();
        policy.on_audio_changed(base, true);
        policy.on_audio_changed(base + Duration::from_secs(1), false);
        policy.on_audio_changed(base + Duration::from_secs(60), true);
        assert_eq!(
            policy.poll(base + Duration::from_secs(80)),
            MemoryAction::None
        );
    }
}
