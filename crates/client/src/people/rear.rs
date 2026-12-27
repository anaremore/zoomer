//! What is behind the driver when they turn their head: the rest of the cabin, with seats, walls and a ceiling. The body
//! of a car can only be seen from outside, so without this they would look through it at the road.

use bevy::prelude::*;
use sim::CarKind;

use super::seat::{self, Room};
use crate::{
    art::{Rgb, Shape},
    bodywork::Top,
    fleet, garage,
    panels::{self, shade},
    scene::CHROME,
};

/// How far back the doors reach, from the driver's eyes.
const DOORS: f32 = 0.79;
/// The same for how high.
const EDGE: f32 = -0.255;

/// In the car's own space.
pub fn build(kind: CarKind, paint: Rgb) -> Shape {
    let mut m = Shape::new();
    if kind.is_bike() || kind == CarKind::GolfCart {
        return m;
    }
    if kind == CarKind::ChipShot {
        // Its room is one piece, and only the seats are left to stand in it.
        return panels::chip::seats(seat::chair(kind));
    }
    let (room, eye) = (seat::room(kind), garage::fit(kind).eye);
    let (shell, cover, seam) = panels::covers(kind, paint);
    m.indoors();
    if let Some(hollow) = garage::hollow(kind) {
        walls(&mut m, kind, &room, eye, hollow, (shell, cover));
        if let Some(at) = bench(kind, eye.z, hollow.2) {
            let w = hollow.0 - 0.06;
            // Two that share one, each with a dent of their own.
            for x in [-0.5, 0.5] {
                chair(&mut m, (x * w, w * 0.48), (room.floor, room.belt - 0.16, room.belt + 0.09), (at - 0.42, at), (cover, seam));
            }
        }
    }
    for (x, z) in seat::places(kind) {
        let (sit, shoulder, s) = seat::chair(kind);
        chair(&mut m, (x, 0.24 * s), (room.floor, sit, shoulder - 0.012), (z - 0.3 * s, z + 0.33 * s), (cover, seam));
        if !garage::roofless(kind) {
            let back = z + 0.30 * s;
            for side in [-0.05, 0.05] {
                m.rod(Vec3::new(x + side, shoulder - 0.02, back), Vec3::new(x + side, shoulder + 0.06, back), 0.008, 4, shade(shell, 1.9));
            }
            m.block_at(x, (shoulder + 0.045, shoulder + 0.17), (0.11 * s, back - 0.05, back + 0.04), (0.09 * s, back - 0.03, back + 0.04), cover);
        }
    }
    seat::furnish(&mut m, kind);
    if let Some(top) = fleet::windows(kind) {
        // The posts, which are left out in front of the driver.
        top.lining(&mut m, eye.z + 0.20, shade(shell, 1.1));
    }
    // What is over their head. The posts in front end above it.
    if let Some(((mut w, mut front, back), high)) = garage::roof(kind) {
        // The cab of the ice cream van has no roof of its own but a lip, which reaches a little further.
        if kind == CarKind::IceCream {
            (w, front) = (w + 0.025, front - 0.032);
        }
        // Right up to the edge of the roof over the windshield, and as round, or they would see the sky in between.
        let half = Top::ring((w, front - 0.012, back), high - 0.066, 0.16);
        for two in half.windows(2) {
            let [a, b] = [two[0], two[1]];
            let across = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
            m.quad(across(b), b, a, across(a), shade(shell, 1.28));
        }
    }
    m
}

/// Where the back of a second row is, in a car that has room for one.
pub fn bench(kind: CarKind, eye: f32, back: f32) -> Option<f32> {
    let has = !matches!(kind, CarKind::Van | CarKind::Truck | CarKind::Bus | CarKind::IceCream | CarKind::Pickup);
    (has && back - eye > 0.95).then(|| (back - 0.03).min(eye + 1.50))
}

fn walls(m: &mut Shape, kind: CarKind, room: &Room, eye: Vec3, (w, front, back): (f32, f32, f32), (shell, cover): (Rgb, Rgb)) {
    let v = Vec3::new;
    let (low, top) = (room.floor, eye.y + EDGE);
    let (dark, light) = (shade(shell, 0.72), shade(shell, 1.28));
    m.floor((-w, w), (front, back), low, shade(shell, 0.55));
    // They go on where the doors end.
    let from = eye.z + DOORS;
    let face = (kind.spec().half_width * 0.9).min(w + 0.045) - 0.05;
    if back - from > 0.05 {
        for side in [-1.0, 1.0] {
            let mut on = |out: f32, y: (f32, f32), z: (f32, f32), color: Rgb| {
                m.block_at(side * (face - out + 0.02), y, (0.02, z.0, z.1), (0.02, z.0, z.1), color);
            };
            on(0.0, (low, top), (from, back), shell);
            on(0.012, (low, (eye.y - 0.62).max(low + 0.01)), (from + 0.02, back), dark);
            on(0.010, (eye.y - 0.465, eye.y - 0.315), (from + 0.02, back - 0.02), cover);
            on(0.022, (top - 0.02, top + 0.02), (from, back), light);
        }
    }
    // Over the back wheels.
    let (x, z, radius, wide) = garage::rear(kind);
    if z - radius * 1.25 < back && kind != CarKind::Van && kind != CarKind::Bus {
        for side in [-1.0, 1.0] {
            let (inner, outer) = ((x - wide).min(w * 0.40), w);
            let size = ((outer - inner) / 2.0, z - radius * 1.25, back);
            m.block_at(side * (inner + outer) / 2.0, (low, radius * 2.0 + if garage::roofless(kind) { 0.02 } else { 0.09 }), size, size, shell);
        }
    }
    // The wall behind everything, up to the windows. Where nothing can be seen through it, up to the roof.
    let high = if kind == CarKind::IceCream { room.roof } else { top.max(room.belt) };
    let wall = back - if kind == CarKind::IceCream { 0.035 } else { 0.02 };
    m.quad(v(w, low, wall), v(-w, low, wall), v(-w, high, wall), v(w, high, wall), shell);
    if kind == CarKind::IceCream {
        // The way to the freezer, and what it is all about.
        let z = wall - 0.01;
        m.cube(v(0.30, (low + high) / 2.0 - 0.04, z), v(0.62, high - low - 0.22, 0.03), cover);
        m.cube(v(0.05, 1.22, z - 0.03), v(0.04, 0.16, 0.05), CHROME);
        m.cube(v(0.30, 1.52, z - 0.01), v(0.34, 0.40, 0.03), dark);
        m.lathe(v(0.30, 1.36, z - 0.03), &[(0.0, 0.0), (0.075, 0.17)], 10, |_| 0xD9964A);
        m.sphere(v(0.30, 1.57, z - 0.03), Vec3::splat(0.085), (6, 10), |_, _| 0xF58FB0);
        m.sphere(v(0.30, 1.665, z - 0.03), Vec3::splat(0.028), (4, 6), |_, _| 0xE0433C);
    }
    m.block((high, high + 0.03), (w, back - 0.05, back + 0.06), (w, back - 0.045, back + 0.05), light);
}

/// A seat: the middle and half the width, the floor, where one sits and the shoulders, and its front and back.
fn chair(m: &mut Shape, (x, w): (f32, f32), (floor, sit, top): (f32, f32, f32), (front, back): (f32, f32), (cover, seam): (Rgb, Rgb)) {
    let thick = 0.11;
    m.block_at(x, (floor, sit - 0.12), (w * 0.9, front + 0.06, back), (w * 0.9, front + 0.06, back), shade(seam, 0.6));
    m.block_at(x, (sit - 0.12, sit), (w, front, back), (w * 0.95, front + 0.02, back), cover);
    m.block_at(x, (sit, top), (w, back - thick - 0.07, back - 0.05), (w * 0.86, back - thick * 0.8, back), cover);
    // Stitched, on both sides of the back and where one sits.
    for i in [-1.0, 0.0, 1.0] {
        let x = x + i * w * 0.42;
        m.cube(Vec3::new(x, sit + 0.007, (front + back - thick - 0.07) / 2.0), Vec3::new(0.012, 0.018, back - front - thick - 0.16), seam);
        m.rod(Vec3::new(x, sit + 0.01, back - thick - 0.069), Vec3::new(x, top - 0.02, back - thick * 0.8 - 0.004), 0.007, 4, seam);
    }
}
