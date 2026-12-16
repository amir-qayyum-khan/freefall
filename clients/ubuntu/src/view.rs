//! What the window shows. The GTK shell only applies this state.

use freefall_client_core::protocol::Mode;

use crate::marker;

/// One screen of the Ubuntu app.
#[derive(Debug, Clone, PartialEq)]
pub struct AppView {
    pub mode: Mode,
    pub allow_acting: bool,
    pub steps: Vec<String>,
    pub marker: Option<(i64, i64)>,
    pub notice: Option<String>,
    pub rate_limited: bool,
}

impl AppView {
    pub fn new() -> Self {
        AppView {
            mode: Mode::DryRun,
            allow_acting: false,
            steps: Vec::new(),
            marker: None,
            notice: None,
            rate_limited: false,
        }
    }

    /// Background and Drive stay off until the user allows acting.
    /// Turning acting off returns the window to Dry-run.
    pub fn set_allow_acting(&mut self, on: bool) {
        self.allow_acting = on;
        if !on && matches!(self.mode, Mode::Background | Mode::Drive) {
            self.mode = Mode::DryRun;
        }
    }

    /// Pick a mode. Acting modes are refused while the switch is off.
    pub fn set_mode(&mut self, mode: Mode) -> Result<(), String> {
        if matches!(mode, Mode::Background | Mode::Drive) && !self.allow_acting {
            return Err("Turn on Allow acting before Background or Drive.".into());
        }
        self.mode = mode;
        Ok(())
    }

    /// Record one brain command and move the marker when the line has a point.
    pub fn push_command(&mut self, line: &str) {
        if let Some(at) = marker::point(line) {
            self.marker = Some(at);
        }
        self.steps.push(line.to_string());
    }

    /// The brain asked to confirm a risky action. This client denies it.
    pub fn push_denied(&mut self, summary: &str) {
        self.steps.push(format!("Denied: {summary}"));
    }

    pub fn push_say(&mut self, text: &str) {
        self.steps.push(text.to_string());
    }

    /// Show an error. A Gemini rate limit is shown once and blocks another send.
    pub fn on_error(&mut self, message: &str) {
        if is_rate_limit(message) {
            if self.rate_limited {
                return;
            }
            self.rate_limited = true;
            let notice = "Gemini rate limit. Wait, then press Try again. Nothing was retried.".to_string();
            self.notice = Some(notice.clone());
            self.steps.push(notice);
            return;
        }
        self.steps.push(message.to_string());
    }

    /// Clear a rate limit so the user can send one more request.
    pub fn try_again(&mut self) {
        self.rate_limited = false;
        self.notice = None;
    }

    pub fn allow_send(&self) -> bool {
        !self.rate_limited
    }
}

impl Default for AppView {
    fn default() -> Self {
        Self::new()
    }
}

/// True when a provider error is a quota or rate-limit response.
pub fn is_rate_limit(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("429")
        || lower.contains("resource_exhausted")
        || lower.contains("rate limit")
        || lower.contains("rate-limit")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acting_modes_need_the_switch() {
        let mut view = AppView::new();
        assert!(view.set_mode(Mode::Background).is_err());
        assert_eq!(view.mode, Mode::DryRun);
        view.set_allow_acting(true);
        view.set_mode(Mode::Drive).unwrap();
        view.set_allow_acting(false);
        assert_eq!(view.mode, Mode::DryRun);
    }

    #[test]
    fn command_moves_the_marker_and_a_denial_is_listed() {
        let mut view = AppView::new();
        view.push_command("click 640 360");
        assert_eq!(view.marker, Some((640, 360)));
        view.push_denied("send the email");
        assert_eq!(
            view.steps,
            vec!["click 640 360".to_string(), "Denied: send the email".to_string()]
        );
    }

    #[test]
    fn rate_limit_is_shown_once_and_blocks_send() {
        let mut view = AppView::new();
        view.on_error("HTTP 429 from Gemini");
        view.on_error("RESOURCE_EXHAUSTED");
        assert_eq!(view.steps.len(), 1);
        assert!(!view.allow_send());
        view.try_again();
        assert!(view.allow_send());
    }
}
