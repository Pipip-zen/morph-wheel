//! Transparent non-activating overlay window. E0-T02, E0-T04.
//!
//! The window stays "visible" to the OS at all times (so the egui update loop
//! keeps running and hook events keep being drained), but it is parked
//! off-screen while idle and only moved over the cursor while the wheel is up.
//!
//! Confirm spawns a background conversion job; its status is streamed back
//! through a channel and shown as an in-hub progress / toast message.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui;

use crate::converter::targets::{EngineAvailability, SliceConfig, Target};
use crate::converter::JobStatus;
use crate::feedback::Toast;
use crate::input_hook::HookEvent;

const WHEEL_SIZE: f32 = 600.0;
/// Off-screen parking spot (outside any monitor's desktop).
const PARKED: egui::Pos2 = egui::pos2(-20000.0, -20000.0);

pub struct OverlayApp {
    rx: Receiver<HookEvent>,
    status_tx: Sender<JobStatus>,
    status_rx: Receiver<JobStatus>,
    visible: bool,
    /// The wheel is currently on screen awaiting a pick.
    wheel_up: bool,
    /// A conversion job is in flight; new triggers are rejected.
    processing: bool,
    /// Target label of the in-flight job.
    working_label: Option<&'static str>,
    cursor: (f64, f64),
    center_screen: (f64, f64),
    file_name: Option<String>,
    source_path: Option<PathBuf>,
    targets: Vec<Target>,
    /// Last successfully written file; target of `Ctrl+Alt+O`.
    last_output: Option<PathBuf>,
    slices: SliceConfig,
    /// External engines available on this machine; targets needing a missing
    /// tool are hidden so the wheel only offers conversions that can run.
    avail: EngineAvailability,
    source_error: Option<String>,
    toast: Toast,
    /// Set once running so the hook can wake this event loop immediately.
    repaint: crate::input_hook::RepaintHandle,
}

impl OverlayApp {
    pub fn new(
        rx: Receiver<HookEvent>,
        config: crate::config::Config,
        avail: EngineAvailability,
        repaint: crate::input_hook::RepaintHandle,
    ) -> Self {
        let (status_tx, status_rx) = channel();
        Self {
            rx,
            status_tx,
            status_rx,
            visible: false,
            wheel_up: false,
            processing: false,
            working_label: None,
            cursor: (0.0, 0.0),
            center_screen: (0.0, 0.0),
            file_name: None,
            source_path: None,
            targets: Vec::new(),
            last_output: None,
            slices: config.slices,
            avail,
            source_error: None,
            toast: Toast::default(),
            repaint,
        }
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                HookEvent::ShowWheel { x, y } => {
                    eprintln!("event: show ({x:.0},{y:.0})");
                    // E2-T04: reject a new trigger while a job is in flight.
                    if self.processing {
                        self.toast.err("Sedang memproses");
                        continue;
                    }
                    self.cursor = (x, y);
                    self.toast.clear();
                    self.source_error = None;
                    self.load_source();
                    self.position_window(ctx, x, y);
                    self.visible = true;
                    self.wheel_up = true;
                }
                HookEvent::CursorMoved { x, y } => {
                    self.cursor = (x, y);
                }
                HookEvent::Confirm => {
                    if !self.wheel_up {
                        return;
                    }
                    self.wheel_up = false;
                    self.confirm(ctx);
                }
                HookEvent::Cancel => {
                    if self.wheel_up || self.toast.active() {
                        eprintln!("event: cancel");
                        self.wheel_up = false;
                        if !self.processing {
                            self.park(ctx);
                        }
                    }
                }
                HookEvent::Quit => {
                    eprintln!("event: quit");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                HookEvent::OpenFolder => match self.last_output.as_deref() {
                    Some(path) if path.exists() => {
                        eprintln!("event: reveal {}", path.display());
                        reveal_in_explorer(path);
                    }
                    _ => eprintln!("event: reveal (no output yet)"),
                },
            }
        }
    }

    /// Reads the clipboard file and derives its targets.
    fn load_source(&mut self) {
        self.file_name = match crate::clipboard::read_clipboard_file() {
            Ok(path) => {
                self.targets = match crate::detect::detect_file(&path) {
                    Ok(kind) => {
                        let all = crate::converter::targets::targets_for_with(&kind, &self.slices);
                        let avail = crate::converter::targets::retain_available(
                            &kind,
                            all.clone(),
                            self.avail,
                        );
                        let labels: Vec<&str> = avail.iter().map(|t| t.label).collect();
                        eprintln!(
                            "detect: {:?} ext={:?} targets={labels:?}",
                            kind.category, kind.ext
                        );
                        if avail.is_empty() {
                            let hint = if !all.is_empty()
                                || crate::converter::targets::is_presentation(&kind)
                            {
                                Some(unavailable_message(&kind))
                            } else {
                                None
                            };
                            if let Some(hint) = hint {
                                eprintln!("detect: no runnable target for this source");
                                self.source_error = Some(hint.to_string());
                            }
                        }
                        avail
                    }
                    Err(e) => {
                        eprintln!("detect: error ({e})");
                        self.source_error = Some("Format tidak dikenali".to_string());
                        Vec::new()
                    }
                };
                eprintln!("clipboard: file = {}", path.display());
                self.source_path = Some(path.clone());
                path.file_name().map(|n| n.to_string_lossy().into_owned())
            }
            Err(e) => {
                eprintln!("clipboard: none ({e})");
                self.targets = Vec::new();
                self.source_path = None;
                self.source_error = Some(clipboard_message(&e).to_string());
                None
            }
        };
    }

    /// Positions the window centered on the cursor (rdev physical → logical).
    fn position_window(&mut self, ctx: &egui::Context, x: f64, y: f64) {
        let scale = ctx.pixels_per_point();
        let half_phys = WHEEL_SIZE * scale / 2.0;
        let phys_origin = (
            (x - half_phys as f64).max(0.0),
            (y - half_phys as f64).max(0.0),
        );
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

    /// Resolves the picked target and starts a background job.
    fn confirm(&mut self, ctx: &egui::Context) {
        // Compute the active slice at release position.
        let radius_inner = WHEEL_SIZE * 0.42 * 0.45;
        let active = active_slice(
            self.center_screen,
            self.cursor,
            radius_inner as f64,
            self.targets.len(),
        );

        let (Some(target), Some(source)) = (
            active.and_then(|i| self.targets.get(i as usize).copied()),
            self.source_path.clone(),
        ) else {
            eprintln!("confirm: no target selected");
            self.park(ctx);
            return;
        };

        eprintln!("confirm: {} -> {}", source.display(), target.label);
        self.processing = true;
        self.working_label = Some(target.label);
        let status = self.status_tx.clone();
        std::thread::spawn(move || {
            crate::converter::run_job(source, target, status);
        });
        // Keep the window at the cursor to show progress / toast.
    }

    fn drain_status(&mut self) {
        while let Ok(status) = self.status_rx.try_recv() {
            match status {
                JobStatus::Started { target } => {
                    self.processing = true;
                    self.working_label = Some(target);
                }
                JobStatus::Done { target, path } => {
                    eprintln!("done: {} -> {}", target, path.display());
                    self.processing = false;
                    self.working_label = None;
                    self.last_output = Some(path);
                    self.toast.ok(format!("{target} selesai"));
                    // No auto-reveal: output lands next to the source. The user
                    // can press Ctrl+Alt+O to reveal it.
                }
                JobStatus::Error { target, message } => {
                    eprintln!("error: {target}: {message}");
                    self.processing = false;
                    self.working_label = None;
                    self.toast.err(message);
                }
            }
        }
    }

    fn park(&mut self, ctx: &egui::Context) {
        self.visible = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(PARKED));
    }
}

impl eframe::App for OverlayApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent: the window is only a canvas for the wheel glyphs.
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Register the context so hook events can wake this loop directly.
        if let Ok(mut guard) = self.repaint.lock() {
            if guard.is_none() {
                *guard = Some(ctx.clone());
            }
        }

        self.drain_events(ctx);
        self.drain_status();

        // Busy while showing; slow when parked to save CPU (E6-T02). Events
        // wake the parked loop through `repaint`, so the slow tick only costs
        // latency for timers we do not have.
        let interval = if self.visible || self.processing {
            std::time::Duration::from_millis(16)
        } else {
            std::time::Duration::from_millis(500)
        };
        ctx.request_repaint_after(interval);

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

                // In-flight conversion: show progress in the hub.
                if self.processing {
                    let label = self.working_label.unwrap_or("");
                    let time = ctx.input(|i| i.time) as f32;
                    crate::wheel::render::render_progress_ring(
                        ui.painter(),
                        center,
                        radius_inner * 0.8,
                        time,
                    );
                    ui.painter().text(
                        center,
                        egui::Align2::CENTER_CENTER,
                        format!("Mengonversi ke {label}…"),
                        egui::FontId::proportional(16.0),
                        crate::wheel::render::CENTER_TEXT,
                    );
                    if let Some(name) = self.file_name.as_deref() {
                        crate::wheel::render::render_source_name(ui.painter(), screen, name);
                    }
                    return;
                }

                // Transient success / error toast.
                if self.toast.active() {
                    self.toast.render(ui.painter(), screen);
                    if let Some(name) = self.file_name.as_deref() {
                        crate::wheel::render::render_source_name(ui.painter(), screen, name);
                    }
                    return;
                }

                // Toast expired and nothing else to show → park.
                if !self.wheel_up {
                    self.park(ctx);
                    return;
                }

                if self.targets.is_empty() {
                    // Unknown / unsupported source, or every target needs a tool
                    // that is not installed.
                    let msg = self
                        .source_error
                        .as_deref()
                        .unwrap_or("Format tidak dikenali");
                    ui.painter().text(
                        center,
                        egui::Align2::CENTER_CENTER,
                        msg,
                        egui::FontId::proportional(16.0),
                        crate::wheel::render::CENTER_TEXT,
                    );
                    if let Some(name) = self.file_name.as_deref() {
                        crate::wheel::render::render_source_name(ui.painter(), screen, name);
                    }
                    return;
                }

                let count = self.targets.len();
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

/// Message shown when a source's targets all need a tool that is missing.
fn unavailable_message(kind: &crate::detect::SourceKind) -> &'static str {
    use crate::detect::Category;
    if crate::converter::targets::is_presentation(kind) {
        return "Butuh Microsoft PowerPoint untuk konversi ini";
    }
    match kind.category {
        Category::Audio | Category::Video => "Butuh FFmpeg untuk konversi ini",
        _ => "Butuh Microsoft Word untuk konversi ini",
    }
}

/// Builds the Explorer argument that opens the containing folder with `path`
/// selected. Pure so it can be unit-tested without spawning Explorer.
pub fn select_arg(path: &Path) -> String {
    format!("/select,{}", path.display())
}

/// Reveals `path` in Explorer (opens its folder with the file selected).
fn reveal_in_explorer(path: &Path) {
    let _ = std::process::Command::new("explorer.exe")
        .arg(select_arg(path))
        .spawn();
}

/// User-facing hub message for a clipboard failure.
pub fn clipboard_message(e: &crate::clipboard::ClipboardError) -> &'static str {
    use crate::clipboard::ClipboardError;
    match e {
        ClipboardError::Empty | ClipboardError::NoFile => "Tidak ada file di clipboard",
        ClipboardError::NotFound(_) => "File di clipboard tidak ditemukan",
        ClipboardError::IsDirectory(_) => "Clipboard berisi folder, bukan file",
        ClipboardError::Arboard(_) => "Clipboard tidak bisa dibaca",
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

pub fn run(
    rx: Receiver<HookEvent>,
    config: crate::config::Config,
    avail: EngineAvailability,
    repaint: crate::input_hook::RepaintHandle,
) -> eframe::Result {
    eframe::run_native(
        "morph-overlay",
        window_options(),
        Box::new(move |_cc| Ok(Box::new(OverlayApp::new(rx, config, avail, repaint)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_errors_have_actionable_messages() {
        use crate::clipboard::ClipboardError;
        assert_eq!(
            clipboard_message(&ClipboardError::Empty),
            "Tidak ada file di clipboard"
        );
        assert_eq!(
            clipboard_message(&ClipboardError::NoFile),
            "Tidak ada file di clipboard"
        );
        assert_eq!(
            clipboard_message(&ClipboardError::IsDirectory(PathBuf::from("C:/tmp"))),
            "Clipboard berisi folder, bukan file"
        );
    }

    #[test]
    fn select_arg_targets_the_file() {
        assert_eq!(
            select_arg(Path::new(r"C:\Users\me\out.pdf")),
            r"/select,C:\Users\me\out.pdf"
        );
    }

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
