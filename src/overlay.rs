//! Transparent non-activating overlay window. E0-T02, E0-T04.

use eframe::egui;
use std::sync::mpsc::Receiver;

use crate::input_hook::HookEvent;

const WHEEL_SIZE: f32 = 600.0;

pub struct OverlayApp {
    rx: Receiver<HookEvent>,
    visible: bool,
    cursor: (f64, f64),
}

impl OverlayApp {
    pub fn new(rx: Receiver<HookEvent>) -> Self {
        Self {
            rx,
            visible: false,
            cursor: (0.0, 0.0),
        }
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                HookEvent::ShowWheel { x, y } => {
                    eprintln!("event: show ({x:.0},{y:.0})");
                    self.cursor = (x, y);
                    self.visible = true;
                    // Center wheel on cursor.
                    let pos = egui::pos2(
                        (x as f32 - WHEEL_SIZE / 2.0).max(0.0),
                        (y as f32 - WHEEL_SIZE / 2.0).max(0.0),
                    );
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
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

                crate::wheel::render::render_wheel(
                    ui.painter(),
                    center,
                    radius_outer,
                    radius_inner,
                );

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
