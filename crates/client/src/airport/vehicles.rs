//! What drives around the airport and stands around its planes, each on its own wheels. The front is -z, as with the tug, and the foot is at 0.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use super::{AMBER, BLUE, CREAM, DARK, EDGE_LAMP, LAMP, MINT, ORANGE, STEEL, YELLOW, jet::round, slab, v};
use crate::{art::{Rgb, Shape}, lettering::Face, signs::write};

const PANE: Rgb = 0x2B4A78;

/// Words on both sides of something that is `x` wide to each side.
pub fn sides(m: &mut Shape, face: Face, text: &str, (x, y, z): (f32, f32, f32), size: f32, most: f32, color: Rgb) {
    for side in [-1.0f32, 1.0] {
        let mut words = Shape::new();
        write(&mut words, face, text, Vec3::ZERO, size, most, color);
        m.add(&words, Transform::from_xyz(side * x, y, z).with_rotation(Quat::from_rotation_y(side * FRAC_PI_2)));
    }
}

/// Wheels, a frame and a cab, as all trucks here have. `front` is the front of the cab, and `back` the end of the frame.
fn truck(m: &mut Shape, (front, back): (f32, f32), axles: &[f32], color: Rgb) {
    for &z in axles {
        m.wheel(v(-1.12, 0.55, z), 0.55, 0.45, CREAM).wheel(v(1.12, 0.55, z), 0.55, 0.45, CREAM);
    }
    m.cube(v(0.0, 0.92, (front + back) / 2.0 + 0.3), v(2.1, 0.34, back - front - 0.6), DARK);
    m.block((1.0, 2.05), (1.25, front, front + 2.1), (1.25, front + 0.1, front + 2.1), color);
    m.block((2.05, 2.95), (1.2, front + 0.14, front + 2.1), (1.1, front + 0.6, front + 2.0), PANE);
    m.cube(v(0.0, 3.02, front + 1.3), v(2.3, 0.16, 1.6), color);
    m.cube(v(0.0, 0.85, front - 0.02), v(2.5, 0.42, 0.2), DARK);
    m.glowing();
    for x in [-0.85, 0.85] {
        m.cube(v(x, 1.35, front - 0.01), v(0.42, 0.28, 0.14), LAMP);
    }
    m.cube(v(0.0, 3.2, front + 1.3), v(0.9, 0.2, 0.26), AMBER);
    m.lit();
}

/// Full of fuel, or so it says.
pub fn tanker(color: Rgb, says: &str) -> Shape {
    let mut m = Shape::new();
    truck(&mut m, (-4.6, 4.4), &[-3.4, 1.7, 3.1], YELLOW);
    round(&mut m, v(0.0, 2.35, 4.4), &[(0.0, 0.0), (1.0, 0.0), (1.3, 0.3), (1.3, 6.2), (1.0, 6.5), (0.0, 6.5)], 12, |i| if i == 2 { color } else { STEEL });
    sides(&mut m, Face::Road, says, (1.34, 2.35, 1.1), 1.5, 4.8, if color == BLUE { CREAM } else { BLUE });
    m
}

/// Lunch goes up to the plane in a box on crossed legs.
pub fn caterer(up: f32) -> Shape {
    let mut m = Shape::new();
    truck(&mut m, (-4.4, 4.0), &[-3.1, 2.6], CREAM);
    let (low, high) = (1.35 + up, 3.95 + up);
    m.cube(v(0.0, (low + high) / 2.0, 0.9), v(2.5, high - low, 6.2), CREAM);
    m.cube(v(0.0, low + 0.18, 0.9), v(2.56, 0.36, 6.26), ORANGE);
    m.cube(v(0.0, low - 0.06, -2.7), v(2.4, 0.12, 1.5), STEEL);
    sides(&mut m, Face::Script, "Humble Pie", (1.29, low + 1.5, 0.9), 1.7, 5.4, BLUE);
    if up > 0.4 {
        for x in [-0.8, 0.8] {
            slab(&mut m, [v(x, 1.1, -1.9), v(x, 1.1, -1.5), v(x, low, 3.5), v(x, low, 3.1)], Vec3::X * 0.14, YELLOW);
            slab(&mut m, [v(x + 0.16, 1.1, 3.1), v(x + 0.16, 1.1, 3.5), v(x + 0.16, low, -1.5), v(x + 0.16, low, -1.9)], Vec3::X * 0.14, YELLOW);
        }
    }
    m
}

/// How high the door of a parked plane is.
pub const DOOR: f32 = 5.6;

/// How far behind the middle of its truck the platform of stairs begins that go up so `high`. It ends 1.7 further on.
pub fn platform(high: f32) -> f32 {
    -4.0 + (high - 1.32) * 1.73
}

/// Stairs on a truck, up to a door or to nothing at all. One climbs from behind the cab to the back.
pub fn stairs(high: f32, color: Rgb) -> Shape {
    let mut m = Shape::new();
    let top = platform(high);
    truck(&mut m, (-6.4, top + 1.2), &[-5.2, top - 0.8], CREAM);
    let steps = (high * 1.96).round() as usize;
    let (from, to) = (v(0.0, 1.2, -4.0), v(0.0, high - 0.12, top));
    for i in 0..steps {
        let p = from.lerp(to, i as f32 / (steps - 1) as f32);
        m.cube(v(0.0, p.y - 0.09, p.z), v(1.7, 0.18, 0.76), if i % 2 == 0 { CREAM } else { MINT });
    }
    m.cube(v(0.0, high - 0.1, top + 1.0), v(2.1, 0.2, 1.6), YELLOW);
    for x in [-1.0f32, 1.0] {
        // Its sides, and a rail on them.
        slab(&mut m, [v(x + 0.07, 0.95, -4.4), v(x + 0.07, high - 0.55, top), v(x + 0.07, high + 0.25, top), v(x + 0.07, 1.75, -4.4)], Vec3::NEG_X * 0.14, color);
        m.rod(v(x, 2.5, -4.2), v(x, high + 1.1, top), 0.07, 5, YELLOW).rod(v(x, high + 1.1, top), v(x, high + 1.1, top + 1.7), 0.07, 5, YELLOW);
        for (y, z) in [(1.7, -4.2), (high + 0.1, top), (high, top + 1.7)] {
            m.rod(v(x, y - 0.1, z), v(x, y + 0.95, z), 0.06, 4, YELLOW);
        }
        m.rod(v(x * 0.8, 1.0, top + 0.5), v(x * 0.8, high - 0.2, top + 0.5), 0.13, 5, STEEL);
    }
    m
}

/// Takes everybody a hundred meters, after half an hour.
pub fn bus() -> Shape {
    let mut m = Shape::new();
    for z in [-4.6, 4.6] {
        m.wheel(v(-1.35, 0.45, z), 0.45, 0.35, CREAM).wheel(v(1.35, 0.45, z), 0.45, 0.35, CREAM);
    }
    m.block((0.32, 1.35), (1.55, -7.0, 7.0), (1.55, -7.0, 7.0), BLUE);
    m.block((1.35, 2.7), (1.5, -6.95, 6.95), (1.46, -6.6, 6.8), PANE);
    m.block((2.7, 3.15), (1.55, -6.7, 7.0), (1.4, -6.5, 6.8), CREAM);
    for i in 0..6 {
        let z = -5.0 + i as f32 * 2.1;
        m.cube(v(0.0, 2.0, z), v(3.06, 1.3, 0.24), CREAM);
    }
    m.glowing();
    for side in [-1.0f32, 1.0] {
        for i in 0..5 {
            let z = -3.95 + i as f32 * 2.1;
            slab(&mut m, [v(side * 1.51, 1.55, z + 0.8 * side), v(side * 1.51, 1.55, z - 0.8 * side), v(side * 1.48, 2.6, z - 0.8 * side), v(side * 1.48, 2.6, z + 0.8 * side)], Vec3::X * side * -0.02, 0xF2CF8E);
        }
        m.cube(v(side * 1.05, 0.85, -7.0), v(0.5, 0.26, 0.1), LAMP);
    }
    m.lit();
    sides(&mut m, Face::Road, "STANDING ROOM ONLY", (1.57, 0.86, 0.0), 0.86, 12.0, CREAM);
    m
}

/// As flat as a tractor can be, and stronger than a plane.
pub fn pusher() -> Shape {
    let mut m = Shape::new();
    for z in [-1.9, 1.9] {
        m.wheel(v(-1.35, 0.6, z), 0.6, 0.5, YELLOW).wheel(v(1.35, 0.6, z), 0.6, 0.5, YELLOW);
    }
    m.block((0.35, 1.25), (1.1, -3.2, 3.2), (1.1, -3.1, 3.1), CREAM);
    m.block((1.25, 1.5), (1.66, -3.1, 3.1), (1.6, -3.0, 3.0), CREAM);
    m.block((1.5, 2.35), (0.95, -2.8, -1.0), (0.8, -2.5, -1.1), PANE);
    m.cube(v(0.0, 2.4, -1.8), v(1.8, 0.12, 1.6), ORANGE);
    m.cube(v(0.0, 0.75, 3.2), v(2.3, 0.4, 0.14), DARK).cube(v(0.0, 0.75, -3.2), v(2.3, 0.4, 0.14), DARK);
    m.glowing().cube(v(0.0, 2.58, -1.8), v(0.34, 0.24, 0.34), AMBER).lit();
    m
}

/// The one car here that knows where it is going. It has a board on its roof for whoever is behind it.
pub fn follow() -> Shape {
    let mut m = Shape::new();
    for z in [-1.35, 1.45] {
        m.wheel(v(-0.85, 0.36, z), 0.36, 0.26, CREAM).wheel(v(0.85, 0.36, z), 0.36, 0.26, CREAM);
    }
    m.block((0.3, 0.95), (0.95, -2.2, 2.2), (0.92, -2.1, 2.15), YELLOW);
    m.block((0.95, 1.55), (0.86, -0.9, 1.9), (0.74, -0.3, 1.6), PANE);
    m.cube(v(0.0, 1.6, 0.65), v(1.56, 0.1, 1.95), YELLOW);
    // Checks along its sides.
    for i in 0..8 {
        for side in [-1.0f32, 1.0] {
            m.cube(v(side * 0.94, if i % 2 == 0 { 0.74 } else { 0.52 }, -1.75 + i as f32 * 0.5), v(0.06, 0.22, 0.5), DARK);
        }
    }
    m.cube(v(0.0, 2.35, 0.7), v(2.5, 1.3, 0.2), DARK);
    m.glowing();
    write(&mut m, Face::Road, "FOLLOW ME", v(0.0, 2.6, 0.82), 0.72, 2.3, YELLOW);
    write(&mut m, Face::Road, "IF YOU MUST", v(0.0, 2.05, 0.82), 0.42, 2.2, CREAM);
    m.cube(v(-0.6, 0.75, -2.2), v(0.36, 0.2, 0.06), LAMP).cube(v(0.6, 0.75, -2.2), v(0.36, 0.2, 0.06), LAMP);
    m.lit();
    m
}

/// They are yellow at airports. It has never been called.
pub fn fire_truck() -> Shape {
    let mut m = Shape::new();
    for z in [-3.4, 1.4, 3.3] {
        m.wheel(v(-1.35, 0.75, z), 0.75, 0.55, CREAM).wheel(v(1.35, 0.75, z), 0.75, 0.55, CREAM);
    }
    m.block((0.7, 1.9), (1.5, -5.4, 5.2), (1.5, -5.4, 5.2), YELLOW);
    m.block((1.9, 3.35), (1.46, -5.3, -2.4), (1.3, -4.7, -2.4), PANE);
    m.block((1.9, 3.5), (1.5, -2.4, 5.2), (1.4, -2.4, 5.0), YELLOW);
    m.cube(v(0.0, 3.44, -3.6), v(2.6, 0.18, 2.4), YELLOW);
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * 1.5, 1.5, 0.0), v(0.08, 0.36, 10.2), DARK);
        for i in 0..3 {
            m.cube(v(side * 1.47, 2.6, -1.2 + i as f32 * 2.2), v(0.1, 1.05, 1.7), STEEL);
        }
        m.rod(v(side * 0.45, 3.7, -1.6), v(side * 0.45, 3.7, 4.8), 0.07, 4, CREAM);
    }
    for i in 0..7 {
        m.cube(v(0.0, 3.7, -1.4 + i as f32), v(0.9, 0.07, 0.12), CREAM);
    }
    m.column(v(0.0, 3.5, -3.4), 0.5, (0.35, 0.3), 8, DARK);
    m.rod(v(0.0, 4.1, -3.2), v(0.0, 4.6, -5.6), 0.16, 7, DARK);
    m.glowing();
    m.cube(v(-0.95, 3.66, -4.2), v(0.5, 0.26, 0.3), EDGE_LAMP).cube(v(0.95, 3.66, -4.2), v(0.5, 0.26, 0.3), EDGE_LAMP);
    m.lit();
    m
}

/// Lifts suitcases up to the belly of a plane. Its high end is at the front.
pub fn loader() -> Shape {
    let mut m = Shape::new();
    for z in [-1.6, 1.8] {
        m.wheel(v(-0.9, 0.42, z), 0.42, 0.34, CREAM).wheel(v(0.9, 0.42, z), 0.42, 0.34, CREAM);
    }
    m.block((0.4, 0.95), (0.95, -2.5, 2.7), (0.9, -2.4, 2.6), MINT);
    slab(&mut m, [v(-0.55, 1.05, 4.4), v(0.55, 1.05, 4.4), v(0.55, 4.0, -5.0), v(-0.55, 4.0, -5.0)], Vec3::NEG_Y * 0.3, DARK);
    for x in [-0.62, 0.62] {
        slab(&mut m, [v(x - 0.08, 1.3, 4.4), v(x + 0.08, 1.3, 4.4), v(x + 0.08, 4.25, -5.0), v(x - 0.08, 4.25, -5.0)], Vec3::NEG_Y * 0.6, YELLOW);
    }
    m.rod(v(0.0, 0.9, -1.8), v(0.0, 3.0, -2.4), 0.14, 5, STEEL);
    for (k, color) in [(0.25, BLUE), (0.5, ORANGE), (0.78, CREAM)] {
        let at = v(0.0, 1.05, 4.4).lerp(v(0.0, 4.0, -5.0), k);
        m.add(Shape::new().cube(v(0.0, 0.42, 0.0), v(0.7, 0.8, 1.1), color).cube(v(0.0, 0.42, 0.0), v(0.74, 0.84, 0.16), DARK), Transform::from_translation(at).with_rotation(Quat::from_rotation_x(0.30)));
    }
    m
}

/// A box that hums, with power for a plane.
pub fn generator() -> Shape {
    let mut m = Shape::new();
    m.wheel(v(-0.75, 0.3, 0.9), 0.3, 0.2, CREAM).wheel(v(0.75, 0.3, 0.9), 0.3, 0.2, CREAM);
    m.wheel(v(-0.75, 0.3, -0.9), 0.3, 0.2, CREAM).wheel(v(0.75, 0.3, -0.9), 0.3, 0.2, CREAM);
    m.cube(v(0.0, 1.0, 0.0), v(1.5, 1.2, 2.8), ORANGE).cube(v(0.0, 1.66, 0.0), v(1.3, 0.12, 2.5), DARK);
    m.cube(v(0.0, 1.05, 1.42), v(1.1, 0.7, 0.06), DARK);
    m.rod(v(0.4, 1.7, -0.9), v(0.4, 2.2, -0.9), 0.09, 6, STEEL);
    m
}

/// Where the crew has its coffee, and most of its day. Its front is +z.
pub fn hut() -> Shape {
    let mut m = Shape::new();
    m.cube(v(0.0, 1.6, 0.0), v(9.0, 2.9, 3.4), MINT);
    m.cube(v(0.0, 0.14, 0.0), v(9.3, 0.28, 3.7), DARK).cube(v(0.0, 3.15, 0.1), v(9.5, 0.24, 4.0), CREAM);
    m.cube(v(3.0, 1.35, 1.72), v(1.2, 2.2, 0.1), BLUE);
    m.cube(v(-1.4, 1.75, 1.72), v(5.4, 1.5, 0.1), DARK);
    m.glowing();
    for i in 0..3 {
        m.cube(v(-3.1 + i as f32 * 1.7, 1.75, 1.76), v(1.45, 1.2, 0.08), 0xF2CF8E);
    }
    m.lit();
    m.cube(v(0.0, 4.0, 0.4), v(8.0, 1.5, 0.2), DARK);
    m.glowing();
    write(&mut m, Face::Road, "BREAK ROOM", v(0.0, 4.3, 0.52), 0.85, 7.4, YELLOW);
    write(&mut m, Face::Road, "BACK IN 5 HOURS", v(0.0, 3.62, 0.52), 0.46, 7.4, CREAM);
    m.lit();
    m.add(Shape::new().rod(v(0.0, 3.2, 0.0), v(0.0, 4.6, 0.0), 0.1, 6, STEEL), Transform::from_xyz(-4.0, 0.0, -1.0).with_rotation(Quat::from_rotation_y(PI)));
    m
}
