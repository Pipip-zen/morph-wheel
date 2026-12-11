//! Transparent non-activating overlay window. E0-T02, E0-T04.

use eframe::egui;
use std::sync::mpsc::Receiver;

use crate::input_hook::HookEvent;

const WHEEL_SIZE: f32 = 600.0;

pub struct OverlayApp {
    rx: Receiver<HookEvent>,
    visible: bool,
    cursor: (f64, f64),
    center_screen: (f64, f64),
}

impl OverlayApp {
    pub fn new(rx: Receiver<HookEvent>) -> Self {
        Self {
            rx,
            visible: false,
            cursor: (0.0, 0.0),
            center_screen: (0.0, 0.0),
        }
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                HookEvent::ShowWheel { x, y } => {
                    eprintln!("event: show ({x:.0},{y:.0})");
                    self.cursor = (x, y);
                    self.visible = true;
                    // Center wheel on cursor, clamped to screen edge.
                    let origin = (
                        (x - WHEEL_SIZE as f64 / 2.0).max(0.0),
                        (y - WHEEL_SIZE as f64 / 2.0).max(0.0),
                    );
                    // Wheel center in global screen coords (origin + half size).
                    self.center_screen = (
                        origin.0 + WHEEL_SIZE as f64 / 2.0,
                        origin.1 + WHEEL_SIZE as f64 / 2.0,
                    );
                    let pos = egui::pos2(origin.0 as f32, origin.1 as f32);
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                }
                HookEvent::CursorMoved { x, y } => {
                    self.cursor = (x, y);
                }
                HookEvent::Confirm | HookEvent::Cancel => {
                    eprintln!("event: hide");
                    self.visible = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
            }
        }
    }
}

impl eframe::App for OverlayApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_events(ctx);

        // Keep idle repaint slow but responsive to new events.
        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        if !self.visible {
            return;
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let center = screen.center();
                let radius_outer = screen.width().min(screen.height()) * 0.42;
                let radius_inner = radius_outer * 0.45;

                // Backdrop dim over whole surface (PRD: #000 @ ~55%).
                ui.painter()
                    .rect_filled(screen, 0.0, crate::wheel::render::BACKDROP_FILL);

                // Active slice from cursor direction relative to wheel center.
                let active = active_slice(self.center_screen, self.cursor, (radius_inner as f64));

                crate::wheel::render::render_wheel(
                    ui.painter(),
                    center,
                    radius_outer,
                    radius_inner,
                    active,
                );

                crate::wheel::render::render_icons(
                    ui.painter(),
                    center,
                    radius_outer,
                    radius_inner,
                );
                crate::wheel::render::render_flyout(ui.painter(), center, radius_outer, active);

                ui.painter().text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    "CONVERT",
                    egui::FontId::proportional(18.0),
                    crate::wheel::render::CENTER_TEXT,
                );
            });
    }
}

/// Active slice under global cursor, or None while inside the hub.
fn active_slice(center: (f64, f64), cursor: (f64, f64), min_dist: f64) -> Option<u8> {
    crate::wheel::hit_test(
        egui::pos2(center.0 as f32, center.1 as f32),
        egui::pos2(cursor.0 as f32, cursor.1 as f32),
        min_dist as f32,
    )
}

/// Window options: transparent, frameless, always-on-top, non-activating.
pub fn window_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
            .with_active(false)
            .with_visible(false)
            .with_inner_size(egui::vec2(WHEEL_SIZE, WHEEL_SIZE)),
        ..Default::default()
    }
}

pub fn run(rx: Receiver<HookEvent>) -> eframe::Result {
    eframe::run_native(
        "morph-overlay",
        window_options(),
        Box::new(|_cc| Ok(Box::new(OverlayApp::new(rx)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_slice_none_inside_hub() {
        let c = (500.0, 500.0);
        assert_eq!(active_slice(c, (500.0, 500.0), 100.0), None);
        assert_eq!(active_slice(c, (510.0, 500.0), 100.0), None);
    }

    #[test]
    fn active_slice_follows_cursor_around_wheel() {
        let c = (500.0, 500.0);
        let radius = 200.0;
        // Clockwise from 12 o'clock: 0=up, 45=up-right, 90=right.
        let at = |deg: f64| {
            let r = deg.to_radians();
            (c.0 + radius * r.sin(), c.1 - radius * r.cos())
        };
        // 12 o'clock = slice 0, clockwise.
        assert_eq!(active_slice(c, at(0.0), 100.0), Some(0));
        assert_eq!(active_slice(c, at(45.0), 100.0), Some(1));
        assert_eq!(active_slice(c, at(90.0), 100.0), Some(2));
        assert_eq!(active_slice(c, at(180.0), 100.0), Some(4));
        assert_eq!(active_slice(c, at(270.0), 100.0), Some(6));
        // 315 deg = slice 7 (up-left).
        assert_eq!(active_slice(c, at(315.0), 100.0), Some(7));
    }
}
