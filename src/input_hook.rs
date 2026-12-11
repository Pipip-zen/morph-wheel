//! Global mouse hook (listen-only). Implemented in E0-T03.

use rdev::{listen, Button, Event, EventType};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Middle button sesuai spec E0-T03 (tombol tengah).
const MIDDLE_BUTTON: Button = Button::Middle;

/// Gesture events yang diemit hook.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GestureEvent {
    Press,
    Release { hold: Duration },
}

/// Melacak tekan-tahan untuk mengukur durasi hold.
#[derive(Debug, Default)]
pub struct HoldTracker {
    pressed_at: Option<Instant>,
}

impl HoldTracker {
    pub fn on_press(&mut self) {
        self.pressed_at = Some(Instant::now());
    }

    /// Durasi hold bila ada press yang belum dilepas.
    pub fn on_release(&mut self) -> Option<Duration> {
        self.pressed_at.take().map(|t| t.elapsed())
    }
}

/// Threshold trigger hold (PRD F1: 150ms).
pub fn meets_trigger_threshold(hold: Duration, threshold: Duration) -> bool {
    hold >= threshold
}

/// Spawn thread hook listen-only. Event tidak pernah di-consume
/// (selalu diteruskan ke sistem) agar middle-click normal tetap jalan.
pub fn spawn_hook(mut on_event: impl FnMut(GestureEvent) + Send + 'static) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut tracker = HoldTracker::default();
        let result = listen(move |event: Event| match event.event_type {
            EventType::ButtonPress(MIDDLE_BUTTON) => {
                tracker.on_press();
                on_event(GestureEvent::Press);
            }
            EventType::ButtonRelease(MIDDLE_BUTTON) => {
                if let Some(hold) = tracker.on_release() {
                    on_event(GestureEvent::Release { hold });
                }
            }
            _ => {}
        });
        if let Err(e) = result {
            eprintln!("hook error: {e:?}");
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn release_without_press_returns_none() {
        let mut t = HoldTracker::default();
        assert!(t.on_release().is_none());
    }

    #[test]
    fn press_then_release_measures_hold() {
        let mut t = HoldTracker::default();
        t.on_press();
        std::thread::sleep(Duration::from_millis(5));
        let hold = t.on_release();
        assert!(hold.is_some());
        assert!(hold.unwrap() >= Duration::from_millis(5));
    }

    #[test]
    fn second_release_after_one_press_returns_none() {
        let mut t = HoldTracker::default();
        t.on_press();
        let _ = t.on_release();
        assert!(t.on_release().is_none());
    }

    #[test]
    fn threshold_boundary() {
        let threshold = Duration::from_millis(150);
        assert!(!meets_trigger_threshold(
            Duration::from_millis(149),
            threshold
        ));
        assert!(meets_trigger_threshold(
            Duration::from_millis(150),
            threshold
        ));
    }
}
