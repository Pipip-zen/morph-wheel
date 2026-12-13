//! Global mouse hook (listen-only) + gesture state machine. E0-T03, E0-T04.
//!
//! Emits gesture events to the UI thread via channel. Never consumes input:
//! rdev `listen` callback returns unit, so events always pass through.

use rdev::{listen, Button, Event, EventType, Key};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::config::TriggerButton;

/// Handle the hook uses to wake the UI thread. The overlay stores its egui
/// context here once running, so an event can request an immediate repaint
/// instead of the parked loop polling on a timer.
pub type RepaintHandle = Arc<Mutex<Option<eframe::egui::Context>>>;

/// Requests a repaint if the overlay has registered its context yet.
fn wake(handle: &RepaintHandle) {
    if let Ok(guard) = handle.lock() {
        if let Some(ctx) = guard.as_ref() {
            ctx.request_repaint();
        }
    }
}

/// Maps the configured trigger button to an rdev button.
pub fn rdev_button(button: TriggerButton) -> Button {
    match button {
        TriggerButton::Middle => Button::Middle,
        TriggerButton::Left => Button::Left,
        TriggerButton::Right => Button::Right,
    }
}

/// Events consumed by the overlay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HookEvent {
    /// Hold threshold reached: show wheel at cursor position.
    ShowWheel { x: f64, y: f64 },
    /// Middle button released while wheel visible: confirm gesture.
    Confirm,
    /// Esc pressed while wheel visible: cancel gesture.
    Cancel,
    /// Global cursor moved while wheel visible; screen coords.
    CursorMoved { x: f64, y: f64 },
    /// Kill-switch: Ctrl+Alt+Q pressed; request app shutdown.
    Quit,
    /// Ctrl+Alt+O pressed: reveal the last converted file in Explorer.
    OpenFolder,
}

/// Tracks press/hold/release and cursor position.
#[derive(Debug, Default)]
pub struct HoldTrack {
    pressed_at: Option<Instant>,
    cursor: (f64, f64),
    shown: bool,
    ctrl: bool,
    alt: bool,
}

impl HoldTrack {
    pub fn set_cursor(&mut self, x: f64, y: f64) {
        self.cursor = (x, y);
    }

    /// Returns hold duration if a press was tracked.
    pub fn on_release(&mut self) -> Option<Duration> {
        self.pressed_at.take().map(|t| t.elapsed())
    }
}

/// True when hold duration meets the trigger threshold (PRD F1: 150ms).
pub fn meets_trigger_threshold(hold: Duration, threshold: Duration) -> bool {
    hold >= threshold
}

/// Spawns listen-only hook thread. Sends gesture events to `tx`. `threshold`
/// is the hold duration (from config) before the wheel appears; `button` is the
/// configured trigger button.
pub fn spawn_hook(
    tx: Sender<HookEvent>,
    threshold: Duration,
    button: TriggerButton,
    repaint: RepaintHandle,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let state = Arc::new(Mutex::new(HoldTrack::default()));
        let trigger = rdev_button(button);

        let result = {
            let state = Arc::clone(&state);
            let tx = tx.clone();
            listen(move |event: Event| match event.event_type {
                EventType::MouseMove { x, y } => {
                    if let Ok(mut t) = state.lock() {
                        t.set_cursor(x, y);
                        if t.shown {
                            let _ = tx.send(HookEvent::CursorMoved { x, y });
                        }
                    }
                }
                EventType::ButtonPress(b) if b == trigger => {
                    if let Ok(mut t) = state.lock() {
                        t.pressed_at = Some(Instant::now());
                    }
                    // Timer: emit ShowWheel if hold still active after threshold.
                    let state = Arc::clone(&state);
                    let tx = tx.clone();
                    let repaint = Arc::clone(&repaint);
                    std::thread::spawn(move || {
                        std::thread::sleep(threshold);
                        if let Ok(mut t) = state.lock() {
                            if t.pressed_at.is_some() && !t.shown {
                                t.shown = true;
                                let (x, y) = t.cursor;
                                let _ = tx.send(HookEvent::ShowWheel { x, y });
                                wake(&repaint);
                            }
                        }
                    });
                }
                EventType::ButtonRelease(b) if b == trigger => {
                    if let Ok(mut t) = state.lock() {
                        if let Some(hold) = t.on_release() {
                            if t.shown && meets_trigger_threshold(hold, threshold) {
                                t.shown = false;
                                let _ = tx.send(HookEvent::Confirm);
                                wake(&repaint);
                            } else {
                                t.shown = false;
                            }
                        }
                    }
                }
                EventType::KeyPress(Key::Escape) => {
                    if let Ok(mut t) = state.lock() {
                        if t.shown {
                            t.shown = false;
                            t.pressed_at = None;
                            let _ = tx.send(HookEvent::Cancel);
                            wake(&repaint);
                        }
                    }
                }
                EventType::KeyPress(Key::ControlLeft | Key::ControlRight) => {
                    if let Ok(mut t) = state.lock() {
                        t.ctrl = true;
                    }
                }
                EventType::KeyRelease(Key::ControlLeft | Key::ControlRight) => {
                    if let Ok(mut t) = state.lock() {
                        t.ctrl = false;
                    }
                }
                EventType::KeyPress(Key::Alt | Key::AltGr) => {
                    if let Ok(mut t) = state.lock() {
                        t.alt = true;
                    }
                }
                EventType::KeyRelease(Key::Alt | Key::AltGr) => {
                    if let Ok(mut t) = state.lock() {
                        t.alt = false;
                    }
                }
                EventType::KeyPress(Key::KeyQ) => {
                    if let Ok(t) = state.lock() {
                        if t.ctrl && t.alt {
                            let _ = tx.send(HookEvent::Quit);
                            wake(&repaint);
                        }
                    }
                }
                EventType::KeyPress(Key::KeyO) => {
                    if let Ok(t) = state.lock() {
                        if t.ctrl && t.alt {
                            let _ = tx.send(HookEvent::OpenFolder);
                            wake(&repaint);
                        }
                    }
                }
                _ => {}
            })
        };

        if let Err(e) = result {
            eprintln!("hook error: {e:?}");
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_without_press_returns_none() {
        let mut t = HoldTrack::default();
        assert!(t.on_release().is_none());
    }

    #[test]
    fn press_then_release_measures_hold() {
        let mut t = HoldTrack {
            pressed_at: Some(Instant::now()),
            ..Default::default()
        };
        std::thread::sleep(Duration::from_millis(5));
        let hold = t.on_release();
        assert!(hold.is_some());
        assert!(hold.unwrap() >= Duration::from_millis(5));
    }

    #[test]
    fn second_release_after_one_press_returns_none() {
        let mut t = HoldTrack {
            pressed_at: Some(Instant::now()),
            ..Default::default()
        };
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

    #[test]
    fn cursor_tracked() {
        let mut t = HoldTrack::default();
        t.set_cursor(100.0, 200.0);
        assert_eq!(t.cursor, (100.0, 200.0));
    }

    #[test]
    fn trigger_button_maps_to_rdev() {
        assert_eq!(rdev_button(TriggerButton::Middle), Button::Middle);
        assert_eq!(rdev_button(TriggerButton::Left), Button::Left);
        assert_eq!(rdev_button(TriggerButton::Right), Button::Right);
    }
}
