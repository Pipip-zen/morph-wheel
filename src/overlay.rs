//! Transparent non-activating overlay window. Implemented in E0-T02.

use eframe::egui;

pub struct OverlayApp {
    pub visible: bool,
}

impl Default for OverlayApp {
    fn default() -> Self {
        Self { visible: true }
    }
}

impl eframe::App for OverlayApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.visible {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let size = 120.0;
                let center = screen.center();
                let rect = egui::Rect::from_center_size(center, egui::vec2(size, size));
                ui.painter().rect_filled(
                    rect,
                    10.0,
                    egui::Color32::from_rgba_unmultiplied(30, 30, 36, 220),
                );
                ui.painter().text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    "OVERLAY",
                    egui::FontId::proportional(18.0),
                    egui::Color32::from_rgb(237, 237, 237),
                );
            });
    }
}

/// Konfigurasi window: transparan, frameless, always-on-top, non-activating.
pub fn window_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
            .with_active(false)
            .with_inner_size(egui::vec2(600.0, 600.0)),
        ..Default::default()
    }
}

pub fn run() -> eframe::Result {
    eframe::run_native(
        "morph-overlay",
        window_options(),
        Box::new(|_cc| Ok(Box::new(OverlayApp::default()))),
    )
}
