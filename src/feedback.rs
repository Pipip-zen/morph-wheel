//! Toast + progress feedback. E4-T01, E4-T03.
//!
//! A small timed message drawn in the overlay hub. The overlay keeps its window
//! parked off-screen when nothing is showing, so the toast only lives while the
//! conversion runs (or briefly after it finishes).

use std::time::{Duration, Instant};

use eframe::egui;

use crate::wheel::render::CENTER_TEXT;

/// How long a success toast stays on screen.
const TOAST_OK: Duration = Duration::from_millis(1800);
/// How long an error toast stays on screen (longer: needs reading).
const TOAST_ERR: Duration = Duration::from_millis(3200);

/// A transient hub message with expiry.
#[derive(Debug, Default)]
pub struct Toast {
    message: Option<String>,
    is_error: bool,
    until: Option<Instant>,
}

impl Toast {
    /// Shows a success message.
    pub fn ok(&mut self, message: impl Into<String>) {
        self.message = Some(message.into());
        self.is_error = false;
        self.until = Some(Instant::now() + TOAST_OK);
    }

    /// Shows an error message.
    pub fn err(&mut self, message: impl Into<String>) {
        self.message = Some(message.into());
        self.is_error = true;
        self.until = Some(Instant::now() + TOAST_ERR);
    }

    /// True while a message is still worth drawing.
    pub fn active(&self) -> bool {
        self.until.map(|t| Instant::now() < t).unwrap_or(false)
    }

    /// The message text, if still active.
    pub fn text(&self) -> Option<&str> {
        if self.active() {
            self.message.as_deref()
        } else {
            None
        }
    }

    /// Whether the active message is an error.
    pub fn is_error(&self) -> bool {
        self.is_error
    }

    /// Clears the toast.
    pub fn clear(&mut self) {
        self.message = None;
        self.until = None;
        self.is_error = false;
    }

    /// Draws the toast centered in `screen`, if active.
    pub fn render(&self, painter: &egui::Painter, screen: egui::Rect) {
        let Some(text) = self.text() else { return };
        let color = if self.is_error() {
            egui::Color32::from_rgb(255, 138, 128)
        } else {
            CENTER_TEXT
        };
        painter.text(
            screen.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(16.0),
            color,
        );
    }
}

/// Reveals `path` in the OS file manager (Explorer on Windows). E4-T02.
pub fn reveal(path: &std::path::Path) {
    if let Err(e) = opener::reveal(path) {
        eprintln!("reveal failed: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inactive_by_default() {
        let t = Toast::default();
        assert!(!t.active());
        assert!(t.text().is_none());
    }

    #[test]
    fn ok_toast_is_active_and_not_error() {
        let mut t = Toast::default();
        t.ok("done");
        assert!(t.active());
        assert!(!t.is_error());
        assert_eq!(t.text(), Some("done"));
    }

    #[test]
    fn err_toast_is_active_and_error() {
        let mut t = Toast::default();
        t.err("boom");
        assert!(t.active());
        assert!(t.is_error());
    }

    #[test]
    fn clear_deactivates() {
        let mut t = Toast::default();
        t.ok("done");
        t.clear();
        assert!(!t.active());
    }
}
