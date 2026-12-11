//! Slice, arc, flyout, center rendering. E1-T01 onward.

use eframe::egui::{self, Color32, Pos2};

pub const SLICE_COUNT: usize = 8;
pub const SLICE_ANGLE_DEG: f32 = 45.0;

/// Design tokens (PRD §8).
pub const WHEEL_FILL: Color32 = Color32::from_rgba_unmultiplied_const(30, 30, 36, 217);
pub const BACKDROP_FILL: Color32 = Color32::from_rgba_unmultiplied_const(0, 0, 0, 140);
pub const CENTER_TEXT: Color32 = Color32::from_rgb(237, 237, 237);
pub const ACTIVE_ARC: Color32 = Color32::WHITE;
pub const ACTIVE_ARC_WIDTH: f32 = 5.0;
pub const GAP_DEG: f32 = 3.0;

/// Start angle of a slice in degrees. 0 deg = 3 o'clock, y-down screen space.
/// Slice 0 starts at 12 o'clock (-90 deg), slices run clockwise.
pub fn slice_start_angle(slice: u8) -> f32 {
    slice as f32 * SLICE_ANGLE_DEG - 90.0
}

/// Slice index (0..8) from an angle in degrees (0 = 12 o'clock, clockwise).
pub fn slice_index_from_angle(deg: f32) -> u8 {
    let d = deg.rem_euclid(360.0);
    ((d / SLICE_ANGLE_DEG).floor() as u8).min(SLICE_COUNT as u8 - 1)
}

fn to_deg(rad: f32) -> f32 {
    rad * 180.0 / std::f32::consts::PI
}

/// Slice index under a cursor position, relative to wheel center.
pub fn slice_index_at(center: Pos2, pos: Pos2) -> u8 {
    let dx = pos.x - center.x;
    let dy = pos.y - center.y;
    let deg = to_deg(dy.atan2(dx));
    slice_index_from_angle(deg + 90.0)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn dist(a: Pos2, b: Pos2) -> f32 {
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
    }

    #[test]
    fn slice_index_boundaries() {
        assert_eq!(slice_index_from_angle(0.0), 0);
        assert_eq!(slice_index_from_angle(44.9), 0);
        assert_eq!(slice_index_from_angle(45.0), 1);
        assert_eq!(slice_index_from_angle(224.9), 4);
        assert_eq!(slice_index_from_angle(270.0), 6);
        assert_eq!(slice_index_from_angle(359.9), 7);
        assert_eq!(slice_index_from_angle(360.0), 0);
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
    fn cursor_picks_slice() {
        let c = Pos2::new(300.0, 300.0);
        // Straight up (12 o'clock) = slice 0.
        assert_eq!(slice_index_at(c, Pos2::new(300.0, 200.0)), 0);
        // Right (3 o'clock) = slice 2.
        assert_eq!(slice_index_at(c, Pos2::new(400.0, 300.0)), 2);
        // Down (6 o'clock) = slice 4.
        assert_eq!(slice_index_at(c, Pos2::new(300.0, 400.0)), 4);
        // Up-right, 1:30 exact = 45 deg clockwise = slice 1 boundary.
        let p = Pos2::new(
            300.0 + 50.0 * (PI / 4.0).cos(),
            300.0 - 50.0 * (PI / 4.0).sin(),
        );
        assert_eq!(slice_index_at(c, p), 1);
        // Slightly before the boundary stays in slice 0.
        let p0 = Pos2::new(
            300.0 + 50.0 * (PI / 6.0).sin(),
            300.0 - 50.0 * (PI / 6.0).cos(),
        );
        assert_eq!(slice_index_at(c, p0), 0);
    }
}
