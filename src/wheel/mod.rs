//! Wheel rendering. Implemented in E1.

pub mod render;

use eframe::egui::Pos2;

/// Cursor position mapped to a slice index (0..8), 0 = 12 o'clock, clockwise.
pub fn slice_index_at(center: Pos2, pos: Pos2) -> u8 {
    let dx = pos.x - center.x;
    let dy = pos.y - center.y;
    let deg = dy.atan2(dx) * 180.0 / std::f32::consts::PI;
    slice_index_from_angle(deg + 90.0)
}

/// Slice index (0..8) from an angle in degrees (0 = 12 o'clock, clockwise).
pub fn slice_index_from_angle(deg: f32) -> u8 {
    let d = deg.rem_euclid(360.0);
    ((d / 45.0).floor() as u8).min(render::SLICE_COUNT as u8 - 1)
}

/// Hit test with center dead-zone: `None` when cursor inside `dead_radius`.
pub fn hit_test(center: Pos2, pos: Pos2, dead_radius: f32) -> Option<u8> {
    let dx = pos.x - center.x;
    let dy = pos.y - center.y;
    if (dx * dx + dy * dy).sqrt() < dead_radius {
        return None;
    }
    Some(slice_index_at(center, pos))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn cursor_picks_slice() {
        let c = Pos2::new(300.0, 300.0);
        assert_eq!(slice_index_at(c, Pos2::new(300.0, 200.0)), 0);
        assert_eq!(slice_index_at(c, Pos2::new(400.0, 300.0)), 2);
        assert_eq!(slice_index_at(c, Pos2::new(300.0, 400.0)), 4);
        let p = Pos2::new(
            300.0 + 50.0 * (PI / 4.0).cos(),
            300.0 - 50.0 * (PI / 4.0).sin(),
        );
        assert_eq!(slice_index_at(c, p), 1);
        let p0 = Pos2::new(
            300.0 + 50.0 * (PI / 6.0).sin(),
            300.0 - 50.0 * (PI / 6.0).cos(),
        );
        assert_eq!(slice_index_at(c, p0), 0);
    }

    #[test]
    fn dead_zone_returns_none() {
        let c = Pos2::new(0.0, 0.0);
        assert_eq!(hit_test(c, Pos2::new(0.0, 0.0), 80.0), None);
        assert_eq!(hit_test(c, Pos2::new(60.0, 0.0), 80.0), None);
        // Just outside the dead zone maps normally.
        assert_eq!(hit_test(c, Pos2::new(81.0, 0.0), 80.0), Some(2));
    }

    #[test]
    fn dead_zone_threshold_is_strict() {
        // Spec: dead zone when radius < threshold (strict).
        let c = Pos2::new(0.0, 0.0);
        assert_eq!(hit_test(c, Pos2::new(79.99, 0.0), 80.0), None);
        assert_eq!(hit_test(c, Pos2::new(80.0, 0.0), 80.0), Some(2));
    }

    #[test]
    fn boundary_angles_map_exactly() {
        // 45 deg clockwise from 12 o'clock must be slice 1, not 0 or 2.
        let c = Pos2::new(0.0, 0.0);
        let p = Pos2::new(100.0 * (PI / 4.0).cos(), -100.0 * (PI / 4.0).sin());
        assert_eq!(hit_test(c, p, 10.0), Some(1));
        assert_eq!(hit_test(c, Pos2::new(100.0, 0.0), 10.0), Some(2));
        assert_eq!(hit_test(c, Pos2::new(-100.0, 0.0), 10.0), Some(6));
    }
}
