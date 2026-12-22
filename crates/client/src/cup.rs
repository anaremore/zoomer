//! The hole at the end of a golf course: a square cut out of the road, with a liner,
//! earth walls and a floor that whatever falls in lands on.

use bevy::prelude::*;
use sim::{HOLE_DEPTH, HOLE_HALF_SIZE};

use crate::{art::{Rgb, Shape}, scene::PAINT};

const LINER: f32 = 0.7;
const EARTH: [Rgb; 3] = [0x7A4A45, 0x673D42, 0x55333E];
const FLOOR: Rgb = 0x3A2638;
const MARK: Rgb = 0x57394A;

/// The inside of the hole, around the origin.
pub fn inside(m: &mut Shape) {
    let h = HOLE_HALF_SIZE;
    m.indoors();
    let mut wall = |low: f32, high: f32, color: Rgb| {
        for i in 0..4 {
            let turn = Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_2);
            let p = |x: f32, y: f32| turn * Vec3::new(x, y, -h);
            m.quad(p(-h, low), p(h, low), p(h, high), p(-h, high), color);
        }
    };
    wall(-LINER, 0.03, PAINT);
    let layer = (HOLE_DEPTH - LINER) / EARTH.len() as f32;
    for (i, color) in EARTH.into_iter().enumerate() {
        let top = -LINER - layer * i as f32;
        wall(top - layer, top, color);
    }
    m.floor((-h, h), (-h, h), -HOLE_DEPTH, FLOOR);
    // Where everybody aims.
    m.floor((-1.6, 1.6), (-0.25, 0.25), -HOLE_DEPTH + 0.02, MARK);
    m.floor((-0.25, 0.25), (-1.6, 1.6), -HOLE_DEPTH + 0.025, MARK);
    m.lit();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walls_face_the_ball() {
        let mut m = Shape::new();
        inside(&mut m);
        let middle = Vec3::Y * -HOLE_DEPTH / 2.0;
        for (corners, normal) in m.faces() {
            let at = (corners[0] + corners[1] + corners[2]) / 3.0;
            assert!((middle - at).dot(normal) > 0.0, "turned away at {at}");
        }
    }
}
