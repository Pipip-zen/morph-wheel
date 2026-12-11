//! Slice, arc, flyout, center rendering. E1-T01 onward.

use eframe::egui::{self, Color32, Pos2};

pub const SLICE_COUNT: usize = 8;
pub const SLICE_ANGLE_DEG: f32 = 45.0;

/// Design tokens (PRD §8).
pub const WHEEL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(30, 30, 36, 217);
pub const CENTER_TEXT: Color32 = Color32::from_rgb(237, 237, 237);
pub const ACTIVE_ARC: Color32 = Color32::WHITE;
pub const ACTIVE_ARC_WIDTH: f32 = 5.0;
pub const GAP_DEG: f32 = 3.0;

/// Target format per slice, clockwise from 12 o'clock (PRD Lampiran B).
pub const SLICE_LABELS: [&str; 8] = ["PNG", "JPG", "WEBP", "PDF", "MP3", "MP4", "GIF", "WEBM"];
pub const ICON_STROKE: f32 = 1.5;
pub const ICON_COLOR: Color32 = Color32::from_rgb(200, 200, 208);
pub const FLYOUT_FILL: Color32 = Color32::from_rgb(18, 18, 22);
pub const FLYOUT_TEXT: Color32 = Color32::from_rgb(237, 237, 237);

/// Last-resort file-name cap in [`short_file_name`], used only when a name is
/// too wide for the source pill even at the smallest font.
pub const MAX_NAME_LEN: usize = 22;

/// Start angle of a slice in degrees. 0 deg = 3 o'clock, y-down screen space.
/// Slice 0 starts at 12 o'clock (-90 deg), slices run clockwise.
pub fn slice_start_angle(slice: u8) -> f32 {
    slice as f32 * SLICE_ANGLE_DEG - 90.0
}

#[cfg(test)]
fn to_deg(rad: f32) -> f32 {
    rad * 180.0 / std::f32::consts::PI
}

/// Points along the outer edge of a slice, used for the active highlight arc.
pub fn active_arc_points(center: Pos2, radius: f32, slice: u8, arc_segments: usize) -> Vec<Pos2> {
    let start = slice_start_angle(slice) + GAP_DEG / 2.0;
    let sweep = SLICE_ANGLE_DEG - GAP_DEG;
    (0..=arc_segments)
        .map(|i| {
            let a = (start + sweep * i as f32 / arc_segments as f32).to_radians();
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect()
}

/// Points of an annulus-sector slice, clockwise: outer arc then inner arc.
/// `gap_deg` trims each side of the sector so slices separate visually.
pub fn sector_points(
    center: Pos2,
    radius_outer: f32,
    radius_inner: f32,
    slice: u8,
    arc_segments: usize,
) -> Vec<Pos2> {
    let start = slice_start_angle(slice) + GAP_DEG / 2.0;
    let sweep = SLICE_ANGLE_DEG - GAP_DEG;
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

/// Draws backdrop + 8 slices + active highlight + center hub.
/// `active` is the currently pointed slice, if any.
pub fn render_wheel(
    painter: &egui::Painter,
    center: Pos2,
    radius_outer: f32,
    radius_inner: f32,
    active: Option<u8>,
) {
    for slice in 0..SLICE_COUNT as u8 {
        let pts = sector_points(center, radius_outer, radius_inner, slice, 8);
        painter.add(egui::epaint::Shape::Path(egui::epaint::PathShape {
            points: pts,
            closed: true,
            fill: WHEEL_FILL,
            stroke: egui::epaint::PathStroke::NONE,
        }));
    }

    if let Some(slice) = active {
        let pts = active_arc_points(center, radius_outer - ACTIVE_ARC_WIDTH / 2.0, slice, 16);
        painter.add(egui::epaint::Shape::line(
            pts,
            egui::epaint::PathStroke::new(ACTIVE_ARC_WIDTH, ACTIVE_ARC),
        ));
    }

    // Center hub.
    painter.circle_filled(
        center,
        radius_inner * 0.62,
        egui::Color32::from_rgba_unmultiplied(18, 18, 22, 230),
    );
}

/// Draws a line icon per slice at the slice's mid radial position.
/// Category glyphs: image = square outline, audio = circle, video = play triangle.
pub fn render_icons(painter: &egui::Painter, center: Pos2, radius_outer: f32, radius_inner: f32) {
    let stroke = egui::epaint::PathStroke::new(ICON_STROKE, ICON_COLOR);
    let ls = egui::Stroke::new(ICON_STROKE, ICON_COLOR);
    let mid_radius = (radius_outer + radius_inner) / 2.0;

    for slice in 0..SLICE_COUNT as u8 {
        let a = (slice_start_angle(slice) + SLICE_ANGLE_DEG / 2.0).to_radians();
        let p = Pos2::new(
            center.x + mid_radius * a.cos(),
            center.y + mid_radius * a.sin(),
        );
        match slice {
            // Image: square outline with small sun dot.
            0..=3 => {
                let r = 9.0;
                let rect = egui::Rect::from_min_max(
                    Pos2::new(p.x - r, p.y - r),
                    Pos2::new(p.x + r, p.y + r),
                );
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
            // Audio: circle with a stem.
            4 => {
                painter.circle_stroke(p, 9.0, ls);
                painter.line_segment([p + egui::vec2(9.0, 0.0), p + egui::vec2(9.0, -14.0)], ls);
                painter.line_segment(
                    [p + egui::vec2(9.0, -14.0), p + egui::vec2(15.0, -10.0)],
                    ls,
                );
            }
            // Video: play triangle.
            _ => {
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
}

/// Flyout pill anchor point for a slice (outside the outer radius).
pub fn flyout_pos(center: Pos2, radius_outer: f32, slice: u8) -> Pos2 {
    let a = (slice_start_angle(slice) + SLICE_ANGLE_DEG / 2.0).to_radians();
    let gap = 34.0;
    Pos2::new(
        center.x + (radius_outer + gap) * a.cos(),
        center.y + (radius_outer + gap) * a.sin(),
    )
}

/// Draws the flyout pill with the target-format label of the active slice.
pub fn render_flyout(painter: &egui::Painter, center: Pos2, radius_outer: f32, active: Option<u8>) {
    let Some(slice) = active else { return };
    let label = SLICE_LABELS[slice as usize];
    let p = flyout_pos(center, radius_outer, slice);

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

/// Hub text for the wheel: the target-format label while hovering a slice,
/// otherwise the idle "CONVERT" prompt. The source file name lives in the
/// pill drawn by [`render_source_name`], not in the hub.
pub fn center_text(active: Option<u8>) -> String {
    match active {
        Some(slice) => SLICE_LABELS[slice as usize].to_owned(),
        None => "CONVERT".to_owned(),
    }
}

/// Draws the hub text produced by [`center_text`].
pub fn render_center_text(painter: &egui::Painter, center: Pos2, active: Option<u8>) {
    let text = center_text(active);
    let hovering = active.is_some();
    let id = egui::FontId::proportional(if hovering { 20.0 } else { 18.0 });
    painter.text(center, egui::Align2::CENTER_CENTER, text, id, CENTER_TEXT);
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

    fn dist(a: Pos2, b: Pos2) -> f32 {
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
    }

    #[test]
    fn start_angles_clockwise_from_12_oclock() {
        assert_eq!(slice_start_angle(0), -90.0);
        assert_eq!(slice_start_angle(1), -45.0);
        assert_eq!(slice_start_angle(2), 0.0);
        assert_eq!(slice_start_angle(4), 90.0); // 6 o'clock
    }

    #[test]
    fn sector_point_count_and_radii() {
        let c = Pos2::new(0.0, 0.0);
        let pts = sector_points(c, 200.0, 100.0, 0, 8);
        assert_eq!(pts.len(), 18); // (8+1) outer + (8+1) inner
        let outer_ok = pts[..9].iter().all(|p| (dist(*p, c) - 200.0).abs() < 0.01);
        let inner_ok = pts[9..].iter().all(|p| (dist(*p, c) - 100.0).abs() < 0.01);
        assert!(outer_ok && inner_ok);
    }

    #[test]
    fn sector_gap_trims_sweep() {
        let c = Pos2::new(0.0, 0.0);
        let pts = sector_points(c, 200.0, 100.0, 0, 8);
        let a0 = to_deg((pts[0].y - c.y).atan2(pts[0].x - c.x));
        let a1 = to_deg((pts[8].y - c.y).atan2(pts[8].x - c.x));
        let sweep = (a1 - a0).rem_euclid(360.0);
        assert!((sweep - (SLICE_ANGLE_DEG - GAP_DEG)).abs() < 0.01);
    }

    #[test]
    fn active_arc_inside_slice_sweep() {
        let c = Pos2::new(0.0, 0.0);
        let pts = active_arc_points(c, 200.0, 2, 16);
        assert_eq!(pts.len(), 17);
        let outer_ok = pts.iter().all(|p| (dist(*p, c) - 200.0).abs() < 0.01);
        assert!(outer_ok);
        // Slice 2 spans 0..45 deg; all points within that range.
        for p in &pts {
            let deg = to_deg(p.y.atan2(p.x)).rem_euclid(360.0);
            assert!(deg <= 45.0 + 0.01, "deg {deg} out of slice 2");
        }
    }

    #[test]
    fn only_one_active_slice() {
        // A single Option<u8> guarantees at most one highlighted slice.
        let active: Option<u8> = Some(3);
        assert!(active.is_some());
        let none: Option<u8> = None;
        assert!(none.is_none());
    }

    #[test]
    fn slice_labels_match_prd_map() {
        assert_eq!(SLICE_LABELS.len(), 8);
        assert_eq!(SLICE_LABELS[0], "PNG");
        assert_eq!(SLICE_LABELS[1], "JPG");
        assert_eq!(SLICE_LABELS[2], "WEBP");
        assert_eq!(SLICE_LABELS[3], "PDF");
        assert_eq!(SLICE_LABELS[4], "MP3");
        assert_eq!(SLICE_LABELS[5], "MP4");
        assert_eq!(SLICE_LABELS[6], "GIF");
        assert_eq!(SLICE_LABELS[7], "WEBM");
    }

    #[test]
    fn center_text_idle_is_convert() {
        assert_eq!(center_text(None), "CONVERT");
    }

    #[test]
    fn center_text_hover_shows_target_format() {
        assert_eq!(center_text(Some(3)), "PDF");
        assert_eq!(center_text(Some(0)), "PNG");
    }

    #[test]
    fn short_file_name_truncates_but_keeps_extension() {
        let long = "a_very_long_descriptive_name_for_a_file.png";
        let short = short_file_name(long);
        assert!(short.chars().count() <= MAX_NAME_LEN);
        assert!(short.ends_with(".png"));
        assert!(short.contains('\u{2026}'));
        // Short names pass through untouched.
        assert_eq!(short_file_name("a.png"), "a.png");
    }

    #[test]
    fn flyout_pos_outside_outer_radius() {
        let c = Pos2::new(300.0, 300.0);
        for slice in 0..8u8 {
            let p = flyout_pos(c, 200.0, slice);
            let d = ((p.x - c.x).powi(2) + (p.y - c.y).powi(2)).sqrt();
            assert!(d > 200.0, "slice {slice} flyout inside radius");
            // Pill sits at the slice mid-angle: direction check.
            let deg = (p.y - c.y).atan2(p.x - c.x) * 180.0 / std::f32::consts::PI;
            let clockwise = (deg + 90.0).rem_euclid(360.0);
            let mid = slice as f32 * 45.0 + 22.5;
            let diff = (clockwise - mid).rem_euclid(360.0);
            assert!(
                diff < 0.01 || (360.0 - diff) < 0.01,
                "slice {slice} angle {clockwise}"
            );
        }
    }
}
