//! Wheel rendering + hit detection. E1.

pub mod render;

use eframe::egui::Pos2;

/// Cursor position mapped to a slice index (0..count), 0 = 12 o'clock, clockwise.
pub fn slice_index_at(center: Pos2, pos: Pos2, count: usize) -> Option<u8> {
    if count == 0 {
        return None;
    }
    let dx = pos.x - center.x;
    let dy = pos.y - center.y;
    let deg = dy.atan2(dx) * 180.0 / std::f32::consts::PI;
    Some(slice_index_from_angle(deg + 90.0, count))
}

/// Slice index from an angle in degrees (0 = 12 o'clock, clockwise).
pub fn slice_index_from_angle(deg: f32, count: usize) -> u8 {
    if count == 0 {
        return 0;
    }
    let slice = 360.0 / count as f32;
    let d = deg.rem_euclid(360.0);
    ((d / slice).floor() as usize).min(count - 1) as u8
}

/// Hit test with center dead-zone: `None` when cursor inside `dead_radius` or
/// when there are no slices.
pub fn hit_test(center: Pos2, pos: Pos2, dead_radius: f32, count: usize) -> Option<u8> {
    if count == 0 {
        return None;
    }
    let dx = pos.x - center.x;
    let dy = pos.y - center.y;
    if (dx * dx + dy * dy).sqrt() < dead_radius {
        return None;
    }
    slice_index_at(center, pos, count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn cursor_picks_slice() {
        let c = Pos2::new(300.0, 300.0);
        assert_eq!(slice_index_at(c, Pos2::new(300.0, 200.0), 8), Some(0));
        assert_eq!(slice_index_at(c, Pos2::new(400.0, 300.0), 8), Some(2));
        assert_eq!(slice_index_at(c, Pos2::new(300.0, 400.0), 8), Some(4));
        let p = Pos2::new(
            300.0 + 50.0 * (PI / 4.0).cos(),
            300.0 - 50.0 * (PI / 4.0).sin(),
        );
        assert_eq!(slice_index_at(c, p, 8), Some(1));
        let p0 = Pos2::new(
            300.0 + 50.0 * (PI / 6.0).sin(),
            300.0 - 50.0 * (PI / 6.0).cos(),
        );
        assert_eq!(slice_index_at(c, p0, 8), Some(0));
    }

    #[test]
    fn four_slice_wheel_maps_quadrants() {
        let c = Pos2::new(0.0, 0.0);
        // 12 o'clock, 3 o'clock, 6 o'clock, 9 o'clock with 90 deg slices.
        assert_eq!(slice_index_at(c, Pos2::new(0.0, -100.0), 4), Some(0));
        assert_eq!(slice_index_at(c, Pos2::new(100.0, 0.0), 4), Some(1));
        assert_eq!(slice_index_at(c, Pos2::new(0.0, 100.0), 4), Some(2));
        assert_eq!(slice_index_at(c, Pos2::new(-100.0, 0.0), 4), Some(3));
    }

    #[test]
    fn zero_slices_hits_nothing() {
        let c = Pos2::new(0.0, 0.0);
        assert_eq!(slice_index_at(c, Pos2::new(100.0, 0.0), 0), None);
        assert_eq!(hit_test(c, Pos2::new(100.0, 0.0), 10.0, 0), None);
    }

    #[test]
    fn dead_zone_returns_none() {
        let c = Pos2::new(0.0, 0.0);
        assert_eq!(hit_test(c, Pos2::new(0.0, 0.0), 80.0, 8), None);
        assert_eq!(hit_test(c, Pos2::new(60.0, 0.0), 80.0, 8), None);
        // Just outside the dead zone maps normally.
        assert_eq!(hit_test(c, Pos2::new(81.0, 0.0), 80.0, 8), Some(2));
    }

    #[test]
    fn dead_zone_threshold_is_strict() {
        // Spec: dead zone when radius < threshold (strict).
        let c = Pos2::new(0.0, 0.0);
        assert_eq!(hit_test(c, Pos2::new(79.99, 0.0), 80.0, 8), None);
        assert_eq!(hit_test(c, Pos2::new(80.0, 0.0), 80.0, 8), Some(2));
    }

    #[test]
    fn boundary_angles_map_exactly() {
        // 45 deg clockwise from 12 o'clock must be slice 1, not 0 or 2.
        let c = Pos2::new(0.0, 0.0);
        let p = Pos2::new(100.0 * (PI / 4.0).cos(), -100.0 * (PI / 4.0).sin());
        assert_eq!(hit_test(c, p, 10.0, 8), Some(1));
        assert_eq!(hit_test(c, Pos2::new(100.0, 0.0), 10.0, 8), Some(2));
        assert_eq!(hit_test(c, Pos2::new(-100.0, 0.0), 10.0, 8), Some(6));
    }
}
