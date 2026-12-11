//! Transparent non-activating overlay window. E0-T02, E0-T04.
//!
//! The window stays "visible" to the OS at all times (so the egui update loop
//! keeps running and hook events keep being drained), but it is parked
//! off-screen while idle and only moved over the cursor while the wheel is up.

use eframe::egui;
use std::sync::mpsc::Receiver;

use crate::input_hook::HookEvent;

const WHEEL_SIZE: f32 = 600.0;
/// Off-screen parking spot (outside any monitor's desktop).
const PARKED: egui::Pos2 = egui::pos2(-20000.0, -20000.0);

pub struct OverlayApp {
    rx: Receiver<HookEvent>,
    visible: bool,
    cursor: (f64, f64),
    center_screen: (f64, f64),
    file_name: Option<String>,
    targets: Vec<crate::converter::targets::Target>,
}

impl OverlayApp {
    pub fn new(rx: Receiver<HookEvent>) -> Self {
        Self {
            rx,
            visible: false,
            cursor: (0.0, 0.0),
            center_screen: (0.0, 0.0),
            file_name: None,
            targets: Vec::new(),
        }
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                HookEvent::ShowWheel { x, y } => {
                    eprintln!("event: show ({x:.0},{y:.0})");
                    self.cursor = (x, y);
                    self.visible = true;
                    // Pull the source file name + contextual targets from the clipboard.
                    self.file_name = match crate::clipboard::read_clipboard_file() {
                        Ok(path) => {
                            self.targets = match crate::detect::detect_file(&path) {
                                Ok(kind) => {
                                    let targets = crate::converter::targets::targets_for(&kind);
                                    let labels: Vec<&str> =
                                        targets.iter().map(|t| t.label).collect();
                                    eprintln!(
                                        "detect: {:?} ext={:?} targets={labels:?}",
                                        kind.category, kind.ext
                                    );
                                    targets
                                }
                                Err(e) => {
                                    eprintln!("detect: error ({e})");
                                    Vec::new()
                                }
                            };
                            eprintln!("clipboard: file = {}", path.display());
                            path.file_name().map(|n| n.to_string_lossy().into_owned())
                        }
                        Err(e) => {
                            eprintln!("clipboard: none ({e})");
                            self.targets = Vec::new();
                            None
                        }
                    };

                    // rdev reports physical pixels; egui viewport coords are logical
                    // and get multiplied by `pixels_per_point` before reaching winit.
                    let scale = ctx.pixels_per_point();
                    let half_phys = WHEEL_SIZE * scale / 2.0;
                    let phys_origin = (
                        (x - half_phys as f64).max(0.0),
                        (y - half_phys as f64).max(0.0),
                    );
                    // Wheel center in physical screen coords = where the cursor is.
                    self.center_screen = (
                        phys_origin.0 + half_phys as f64,
                        phys_origin.1 + half_phys as f64,
                    );
                    let logical_origin = egui::pos2(
                        (phys_origin.0 / scale as f64) as f32,
                        (phys_origin.1 / scale as f64) as f32,
                    );
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(logical_origin));
                }
                HookEvent::CursorMoved { x, y } => {
                    self.cursor = (x, y);
                }
                HookEvent::Confirm | HookEvent::Cancel => {
                    eprintln!("event: hide");
                    self.visible = false;
                    // Park off-screen; window stays visible so the update loop lives.
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(PARKED));
                }
            }
        }
    }
}

impl eframe::App for OverlayApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent: the window is only a canvas for the wheel glyphs.
        [0.0, 0.0, 0.0, 0.0]
    }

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

                // No backdrop layer (user preference): the wheel surface is transparent
                // and only the slices + hub are drawn.

                if self.targets.is_empty() {
                    // Unknown / unsupported source: no wheel, just a message.
                    ui.painter().text(
                        center,
                        egui::Align2::CENTER_CENTER,
                        "Format tidak dikenali",
                        egui::FontId::proportional(16.0),
                        crate::wheel::render::CENTER_TEXT,
                    );
                    if let Some(name) = self.file_name.as_deref() {
                        crate::wheel::render::render_source_name(ui.painter(), screen, name);
                    }
                    return;
                }

                let count = self.targets.len();
                // Active slice from cursor direction relative to wheel center.
                let active =
                    active_slice(self.center_screen, self.cursor, radius_inner as f64, count);

                crate::wheel::render::render_wheel(
                    ui.painter(),
                    center,
                    radius_outer,
                    radius_inner,
                    &self.targets,
                    active,
                );

                crate::wheel::render::render_icons(
                    ui.painter(),
                    center,
                    radius_outer,
                    radius_inner,
                    &self.targets,
                );
                crate::wheel::render::render_flyout(
                    ui.painter(),
                    center,
                    radius_outer,
                    &self.targets,
                    active,
                );

                crate::wheel::render::render_center_text(
                    ui.painter(),
                    center,
                    &self.targets,
                    active,
                );

                if let Some(name) = self.file_name.as_deref() {
                    crate::wheel::render::render_source_name(ui.painter(), screen, name);
                }
            });
    }
}

/// Active slice under global cursor, or None while inside the hub.
fn active_slice(center: (f64, f64), cursor: (f64, f64), min_dist: f64, count: usize) -> Option<u8> {
    crate::wheel::hit_test(
        egui::pos2(center.0 as f32, center.1 as f32),
        egui::pos2(cursor.0 as f32, cursor.1 as f32),
        min_dist as f32,
        count,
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
            .with_taskbar(false)
            .with_visible(true)
            .with_position(PARKED)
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
        assert_eq!(active_slice(c, (500.0, 500.0), 100.0, 8), None);
        assert_eq!(active_slice(c, (510.0, 500.0), 100.0, 8), None);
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
        assert_eq!(active_slice(c, at(0.0), 100.0, 8), Some(0));
        assert_eq!(active_slice(c, at(45.0), 100.0, 8), Some(1));
        assert_eq!(active_slice(c, at(90.0), 100.0, 8), Some(2));
        assert_eq!(active_slice(c, at(180.0), 100.0, 8), Some(4));
        assert_eq!(active_slice(c, at(270.0), 100.0, 8), Some(6));
        // 315 deg = slice 7 (up-left).
        assert_eq!(active_slice(c, at(315.0), 100.0, 8), Some(7));
    }
}
