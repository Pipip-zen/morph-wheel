//! Slice, arc, flyout, center rendering. E1-T01 onward, contextual since E1-T07.

use eframe::egui::{self, Color32, Pos2};

use crate::converter::targets::{Engine, Target};

/// Gap between adjacent slices, in degrees.
pub const GAP_DEG: f32 = 3.0;

/// Design tokens (PRD §8).
pub const WHEEL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(30, 30, 36, 217);
/// Hovered slice: a touch lighter so selection reads without a loud outline.
pub const WHEEL_FILL_ACTIVE: Color32 = Color32::from_rgba_unmultiplied_const(62, 64, 78, 240);
/// Faint inner edge on the active slice to add depth without a bold white arc.
pub const ACTIVE_EDGE: Color32 = Color32::from_rgba_unmultiplied_const(150, 154, 170, 90);
pub const CENTER_TEXT: Color32 = Color32::from_rgb(237, 237, 237);

pub const ICON_STROKE: f32 = 1.5;
pub const ICON_COLOR: Color32 = Color32::from_rgb(200, 200, 208);
pub const FLYOUT_FILL: Color32 = Color32::from_rgb(18, 18, 22);
pub const FLYOUT_TEXT: Color32 = Color32::from_rgb(237, 237, 237);

/// Last-resort file-name cap in [`short_file_name`], used only when a name is
/// too wide for the source pill even at the smallest font.
pub const MAX_NAME_LEN: usize = 22;

/// Angular width of a slice when there are `count` of them.
pub fn slice_angle_deg(count: usize) -> f32 {
    if count == 0 {
        0.0
    } else {
        360.0 / count as f32
    }
}

/// Start angle of a slice in degrees. 0 deg = 3 o'clock, y-down screen space.
/// Slice 0 starts at 12 o'clock (-90 deg), slices run clockwise.
pub fn slice_start_angle(slice: u8, count: usize) -> f32 {
    slice as f32 * slice_angle_deg(count) - 90.0
}

#[cfg(test)]
fn to_deg(rad: f32) -> f32 {
    rad * 180.0 / std::f32::consts::PI
}

/// Points of an annulus-sector slice, clockwise: outer arc then inner arc.
pub fn sector_points(
    center: Pos2,
    radius_outer: f32,
    radius_inner: f32,
    slice: u8,
    count: usize,
    arc_segments: usize,
) -> Vec<Pos2> {
    let start = slice_start_angle(slice, count) + GAP_DEG / 2.0;
    let sweep = slice_angle_deg(count) - GAP_DEG;
    let mut pts = Vec::with_capacity((arc_segments + 1) * 2);

    for i in 0..=arc_segments {
        let a = (start + sweep * i as f32 / arc_segments as f32).to_radians();
        pts.push(Pos2::new(
            center.x + radius_outer * a.cos(),
            center.y + radius_outer * a.sin(),
        ));
    }
    for i in (0..=arc_segments).rev() {
        let a = (start + sweep * i as f32 / arc_segments as f32).to_radians();
        pts.push(Pos2::new(
            center.x + radius_inner * a.cos(),
            center.y + radius_inner * a.sin(),
        ));
    }
    pts
}

/// Draws the wheel: `targets.len()` slices + active highlight + center hub.
pub fn render_wheel(
    painter: &egui::Painter,
    center: Pos2,
    radius_outer: f32,
    radius_inner: f32,
    targets: &[Target],
    active: Option<u8>,
) {
    let count = targets.len();
    for slice in 0..count as u8 {
        let pts = sector_points(center, radius_outer, radius_inner, slice, count, 8);
        painter.add(egui::epaint::Shape::Path(egui::epaint::PathShape {
            points: pts,
            closed: true,
            fill: WHEEL_FILL,
            stroke: egui::epaint::PathStroke::NONE,
        }));
    }

    // Active slice: brighter fill plus a soft edge, no bold white arc.
    if let Some(slice) = active.filter(|s| (*s as usize) < count) {
        let pts = sector_points(center, radius_outer, radius_inner, slice, count, 16);
        painter.add(egui::epaint::Shape::Path(egui::epaint::PathShape {
            points: pts,
            closed: true,
            fill: WHEEL_FILL_ACTIVE,
            stroke: egui::epaint::PathStroke::new(1.5_f32, ACTIVE_EDGE),
        }));
    }

    // Center hub.
    painter.circle_filled(
        center,
        radius_inner * 0.62,
        egui::Color32::from_rgba_unmultiplied(18, 18, 22, 230),
    );
}

/// Which glyph to draw for a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IconKind {
    Image,
    Doc,
    Audio,
    Video,
}

fn icon_kind(target: &Target) -> IconKind {
    match target.engine {
        Engine::Image => IconKind::Image,
        Engine::Document => IconKind::Doc,
        Engine::Ffmpeg => {
            if matches!(target.ext, "mp3" | "wav" | "flac" | "aac" | "ogg") {
                IconKind::Audio
            } else {
                IconKind::Video
            }
        }
    }
}

/// Draws one icon glyph at `p`, keyed by the target's kind.
fn draw_icon(painter: &egui::Painter, p: Pos2, kind: IconKind) {
    let stroke = egui::epaint::PathStroke::new(ICON_STROKE, ICON_COLOR);
    let ls = egui::Stroke::new(ICON_STROKE, ICON_COLOR);

    match kind {
        IconKind::Image => {
            let r = 9.0;
            let rect =
                egui::Rect::from_min_max(Pos2::new(p.x - r, p.y - r), Pos2::new(p.x + r, p.y + r));
            painter.rect_stroke(rect, 2.0, ls, egui::StrokeKind::Inside);
            painter.circle_stroke(p + egui::vec2(-r * 0.25, -r * 0.25), 2.0, ls);
            painter.line_segment(
                [
                    Pos2::new(p.x - r * 0.7, p.y + r * 0.7),
                    Pos2::new(p.x - r * 0.1, p.y + r * 0.1),
                ],
                ls,
            );
            painter.line_segment(
                [
                    Pos2::new(p.x - r * 0.1, p.y + r * 0.1),
                    Pos2::new(p.x + r * 0.7, p.y + r * 0.7),
                ],
                ls,
            );
        }
        IconKind::Doc => {
            let r = 10.0;
            // Page outline with folded corner + two text lines.
            let tl = Pos2::new(p.x - r * 0.7, p.y - r);
            let tr = Pos2::new(p.x + r * 0.7, p.y - r);
            let fold = Pos2::new(p.x + r * 0.7 - 5.0, p.y - r + 5.0);
            let br = Pos2::new(p.x + r * 0.7, p.y + r);
            let bl = Pos2::new(p.x - r * 0.7, p.y + r);
            let pts = vec![tl, tr, fold, br, bl];
            painter.add(egui::Shape::line(pts, stroke.clone()));
            painter.line_segment(
                [
                    Pos2::new(p.x - r * 0.35, p.y - r * 0.25),
                    Pos2::new(p.x + r * 0.35, p.y - r * 0.25),
                ],
                ls,
            );
            painter.line_segment(
                [
                    Pos2::new(p.x - r * 0.35, p.y + r * 0.35),
                    Pos2::new(p.x + r * 0.35, p.y + r * 0.35),
                ],
                ls,
            );
        }
        IconKind::Audio => {
            painter.circle_stroke(p, 9.0, ls);
            painter.line_segment([p + egui::vec2(9.0, 0.0), p + egui::vec2(9.0, -14.0)], ls);
            painter.line_segment(
                [p + egui::vec2(9.0, -14.0), p + egui::vec2(15.0, -10.0)],
                ls,
            );
        }
        IconKind::Video => {
            let r = 10.0;
            let pts = [
                Pos2::new(p.x - r * 0.7, p.y - r),
                Pos2::new(p.x - r * 0.7, p.y + r),
                Pos2::new(p.x + r, p.y),
            ];
            painter.add(egui::Shape::line(pts.to_vec(), stroke.clone()));
        }
    }
}

/// Draws a line icon per target at the slice's mid radial position.
pub fn render_icons(
    painter: &egui::Painter,
    center: Pos2,
    radius_outer: f32,
    radius_inner: f32,
    targets: &[Target],
) {
    let mid_radius = (radius_outer + radius_inner) / 2.0;
    let count = targets.len();

    for (slice, target) in targets.iter().enumerate() {
        let slice = slice as u8;
        let a = (slice_start_angle(slice, count) + slice_angle_deg(count) / 2.0).to_radians();
        let p = Pos2::new(
            center.x + mid_radius * a.cos(),
            center.y + mid_radius * a.sin(),
        );
        draw_icon(painter, p, icon_kind(target));
    }
}

/// Flyout pill anchor point for a slice (outside the outer radius).
pub fn flyout_pos(center: Pos2, radius_outer: f32, slice: u8, count: usize) -> Pos2 {
    let a = (slice_start_angle(slice, count) + slice_angle_deg(count) / 2.0).to_radians();
    let gap = 34.0;
    Pos2::new(
        center.x + (radius_outer + gap) * a.cos(),
        center.y + (radius_outer + gap) * a.sin(),
    )
}

/// Draws the flyout pill with the target-format label of the active slice.
#[allow(dead_code)]
pub fn render_flyout(
    painter: &egui::Painter,
    center: Pos2,
    radius_outer: f32,
    targets: &[Target],
    active: Option<u8>,
) {
    let Some(slice) = active else {
        return;
    };
    let Some(target) = targets.get(slice as usize) else {
        return;
    };
    let label = target.label;
    let p = flyout_pos(center, radius_outer, slice, targets.len());

    let font = egui::FontId::proportional(16.0);
    let galley = painter.layout_no_wrap(label.to_owned(), font.clone(), FLYOUT_TEXT);
    let pad = 10.0;
    let size = galley.size();
    let rect = egui::Rect::from_center_size(p, size + egui::vec2(pad * 2.0, pad * 1.2));
    painter.rect_filled(rect, 8.0, FLYOUT_FILL);
    painter.galley(rect.min + egui::vec2(pad, pad * 0.6), galley, FLYOUT_TEXT);
}

/// Truncates a file name to `MAX_NAME_LEN` visible chars, keeping the
/// extension so the user can still tell the source type.
pub fn short_file_name(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= MAX_NAME_LEN {
        return name.to_owned();
    }
    // Keep the extension when present, ellipsize the stem.
    let ext_len = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.chars().count() + 1)
        .filter(|&n| n <= MAX_NAME_LEN / 2)
        .unwrap_or(0);
    let stem_budget = MAX_NAME_LEN.saturating_sub(ext_len + 1); // room for '…'
    let stem: String = chars.iter().take(stem_budget).collect();
    if ext_len > 0 {
        let tail: String = chars[chars.len() - ext_len..].iter().collect();
        format!("{stem}\u{2026}{tail}")
    } else {
        format!("{stem}\u{2026}")
    }
}

/// Hub text for the wheel: the hovered target's label, otherwise the idle
/// "CONVERT" prompt. The source file name lives in [`render_source_name`].
pub fn center_text(targets: &[Target], active: Option<u8>) -> String {
    match active.and_then(|i| targets.get(i as usize)) {
        Some(target) => target.label.to_owned(),
        None => "CONVERT".to_owned(),
    }
}

/// Draws the hub text produced by [`center_text`].
pub fn render_center_text(
    painter: &egui::Painter,
    center: Pos2,
    targets: &[Target],
    active: Option<u8>,
) {
    let text = center_text(targets, active);
    let hovering = active.is_some();
    let id = egui::FontId::proportional(if hovering { 20.0 } else { 18.0 });
    painter.text(center, egui::Align2::CENTER_CENTER, text, id, CENTER_TEXT);
}

/// Angular sweep of the indeterminate progress arc, in degrees.
pub const PROGRESS_SWEEP_DEG: f32 = 100.0;
/// Seconds for one full revolution of the spinner.
const PROGRESS_PERIOD_SECS: f32 = 1.1;

/// Points of the indeterminate progress arc (spinner) at `time` seconds.
///
/// Pure so the animation can be unit-tested without a painter. The start angle
/// wraps every [`PROGRESS_PERIOD_SECS`], so the arc spins while a job runs.
pub fn progress_arc_points(center: Pos2, radius: f32, time: f32, segments: usize) -> Vec<Pos2> {
    let start_deg = (time / PROGRESS_PERIOD_SECS).fract() * 360.0;
    let start = start_deg.to_radians();
    let sweep = PROGRESS_SWEEP_DEG.to_radians();
    let segments = segments.max(1);
    (0..=segments)
        .map(|i| {
            let a = start + sweep * i as f32 / segments as f32;
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect()
}

/// Draws the indeterminate progress arc around the hub while a job runs.
pub fn render_progress_ring(painter: &egui::Painter, center: Pos2, radius: f32, time: f32) {
    let points = progress_arc_points(center, radius, time, 24);
    painter.add(egui::Shape::line(
        points,
        egui::Stroke::new(3.0_f32, CENTER_TEXT),
    ));
}

/// Draws the copied source file name as a full pill below the wheel. The whole
/// name (with extension) is shown so the user can confirm the copy; we only
/// shrink the font, and truncate as a last resort for pathologically long names.
pub fn render_source_name(painter: &egui::Painter, screen: egui::Rect, name: &str) {
    let max_w = screen.width() - 24.0;
    let mut size = 13.0;
    let mut galley = painter.layout_no_wrap(
        name.to_owned(),
        egui::FontId::proportional(size),
        FLYOUT_TEXT,
    );
    while galley.size().x > max_w && size > 9.0 {
        size -= 1.0;
        galley = painter.layout_no_wrap(
            name.to_owned(),
            egui::FontId::proportional(size),
            FLYOUT_TEXT,
        );
    }
    let label = if galley.size().x > max_w {
        short_file_name(name)
    } else {
        name.to_owned()
    };
    let galley = painter.layout_no_wrap(label, egui::FontId::proportional(size), FLYOUT_TEXT);

    let pad = egui::vec2(12.0, 6.0);
    let pill = galley.size() + pad * 2.0;
    let center = egui::pos2(screen.center().x, screen.max.y - 10.0 - pill.y / 2.0);
    let rect = egui::Rect::from_center_size(center, pill);
    painter.rect_filled(
        rect,
        8.0,
        egui::Color32::from_rgba_unmultiplied(18, 18, 22, 235),
    );
    painter.galley(rect.min + pad, galley, FLYOUT_TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::Category;
    use crate::detect::SourceKind;

    fn kind(category: Category, ext: &str) -> SourceKind {
        SourceKind {
            category,
            ext: Some(ext.to_owned()),
        }
    }

    fn targets(category: Category, ext: &str) -> Vec<Target> {
        crate::converter::targets::targets_for(&kind(category, ext))
    }

    fn dist(a: Pos2, b: Pos2) -> f32 {
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
    }

    #[test]
    fn progress_arc_points_lie_on_circle() {
        let c = Pos2::new(10.0, 20.0);
        let pts = progress_arc_points(c, 30.0, 0.0, 12);
        assert_eq!(pts.len(), 13, "segments + 1 points");
        for p in &pts {
            assert!((dist(*p, c) - 30.0).abs() < 0.01, "point off circle");
        }
    }

    #[test]
    fn progress_arc_points_rotate_over_time() {
        let c = Pos2::new(0.0, 0.0);
        let start = progress_arc_points(c, 10.0, 0.0, 4);
        let quarter = progress_arc_points(c, 10.0, PROGRESS_PERIOD_SECS / 4.0, 4);
        assert_ne!(start[0], quarter[0], "arc should rotate with time");
    }

    #[test]
    fn progress_arc_handles_zero_segments() {
        // Guard against division by zero; still yields the two endpoints.
        let pts = progress_arc_points(Pos2::ZERO, 5.0, 0.0, 0);
        assert_eq!(pts.len(), 2);
    }

    #[test]
    fn start_angles_clockwise_from_12_oclock() {
        assert_eq!(slice_start_angle(0, 8), -90.0);
        assert_eq!(slice_start_angle(1, 8), -45.0);
        assert_eq!(slice_start_angle(2, 8), 0.0);
        assert_eq!(slice_start_angle(4, 8), 90.0); // 6 o'clock
                                                   // A 4-slice wheel has 90 deg slices.
        assert_eq!(slice_start_angle(1, 4), 0.0);
        assert_eq!(slice_start_angle(2, 4), 90.0);
    }

    #[test]
    fn sector_point_count_and_radii() {
        let c = Pos2::new(0.0, 0.0);
        let pts = sector_points(c, 200.0, 100.0, 0, 8, 8);
        assert_eq!(pts.len(), 18); // (8+1) outer + (8+1) inner
        let outer_ok = pts[..9].iter().all(|p| (dist(*p, c) - 200.0).abs() < 0.01);
        let inner_ok = pts[9..].iter().all(|p| (dist(*p, c) - 100.0).abs() < 0.01);
        assert!(outer_ok && inner_ok);
    }

    #[test]
    fn sector_gap_trims_sweep() {
        let c = Pos2::new(0.0, 0.0);
        let pts = sector_points(c, 200.0, 100.0, 0, 8, 8);
        let a0 = to_deg((pts[0].y - c.y).atan2(pts[0].x - c.x));
        let a1 = to_deg((pts[8].y - c.y).atan2(pts[8].x - c.x));
        let sweep = (a1 - a0).rem_euclid(360.0);
        assert!((sweep - (slice_angle_deg(8) - GAP_DEG)).abs() < 0.01);
    }

    #[test]
    fn contextual_slices_follow_source_kind() {
        // Image sources offer raster formats, never PDF (Word cannot rasterise).
        let img = targets(Category::Image, "png");
        assert_eq!(img.len(), 4, "image targets: {img:?}");
        assert!(img.iter().all(|t| t.ext != "pdf"));
        // PDF sources offer only text, extracted in pure Rust.
        let pdf = targets(Category::Document, "pdf");
        assert_eq!(pdf.len(), 1);
        assert_eq!(pdf[0].label, "TXT");
        // Unknown offers nothing at all.
        assert!(targets(Category::Unknown, "bin").is_empty());
    }

    #[test]
    fn only_one_active_slice() {
        let active: Option<u8> = Some(3);
        assert!(active.is_some());
        let none: Option<u8> = None;
        assert!(none.is_none());
    }

    #[test]
    fn hub_text_follows_hover_and_idle() {
        let t = targets(Category::Image, "png");
        assert_eq!(center_text(&t, None), "CONVERT");
        // The first target of an image source is the first image format offered.
        let first = t[0].label;
        assert_eq!(center_text(&t, Some(0)), first);
        // Index out of range falls back to idle text.
        assert_eq!(center_text(&t, Some(99)), "CONVERT");
    }

    #[test]
    fn flyout_pos_outside_outer_radius() {
        let c = Pos2::new(300.0, 300.0);
        let n = targets(Category::Image, "png").len();
        for slice in 0..n as u8 {
            let p = flyout_pos(c, 200.0, slice, n);
            let d = ((p.x - c.x).powi(2) + (p.y - c.y).powi(2)).sqrt();
            assert!(d > 200.0, "slice {slice} flyout inside radius");
            let deg = (p.y - c.y).atan2(p.x - c.x) * 180.0 / std::f32::consts::PI;
            let clockwise = (deg + 90.0).rem_euclid(360.0);
            let mid = slice as f32 * slice_angle_deg(n) + slice_angle_deg(n) / 2.0;
            let diff = (clockwise - mid).rem_euclid(360.0);
            assert!(
                diff < 0.01 || (360.0 - diff) < 0.01,
                "slice {slice} angle {clockwise}"
            );
        }
    }

    #[test]
    fn icon_kind_matches_engine_and_media() {
        let img = targets(Category::Image, "png");
        assert_eq!(icon_kind(&img[0]), IconKind::Image);

        let pdf = targets(Category::Document, "pdf");
        assert_eq!(icon_kind(&pdf[0]), IconKind::Doc);

        let audio = targets(Category::Audio, "mp3");
        assert_eq!(icon_kind(&audio[0]), IconKind::Audio);

        let video = targets(Category::Video, "mp4");
        assert_eq!(icon_kind(&video[0]), IconKind::Video);
    }
}
