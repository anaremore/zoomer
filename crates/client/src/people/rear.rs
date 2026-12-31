//! What is around the driver when they turn their head or look down: the rest of the cabin, with seats, walls, a ceiling,
//! and the pedals. The body of a car can only be seen from outside, so without this they would look through it at the road.

use bevy::prelude::*;
use sim::CarKind;

use super::seat::{self, Room, Weight};
use crate::{
    art::{Rgb, Shape},
    bodywork::Top,
    cabins::{Cabin, Make},
    fleet, garage,
    panels::{self, shade},
    rough::crew,
    scene::CHROME,
};

/// How far back the doors reach, from the driver's eyes.
const DOORS: f32 = 0.79;
/// The same for how high.
const EDGE: f32 = -0.255;

/// Where the feet are, for the one who looks down at them: as far down as the doors go, and never out of reach.
pub(super) fn floor(cabin: Cabin) -> f32 {
    let kind = cabin.kind;
    if kind == CarKind::GolfCart {
        return seat::room(kind).floor;
    }
    let eye = garage::fit(kind).eye.y;
    // Above the underside of the body, which would show instead of it.
    let least = match kind {
        _ if matches!(cabin.make, Make::Lowrider(_)) => crew::BOAT.sill + crew::LOWER + 0.03,
        // One sits on top of the front wheels.
        CarKind::Van | CarKind::IceCream => 0.80,
        CarKind::Albatross => 0.08,
        CarKind::Bogetta => 0.195,
        _ => fleet::hull(kind).map_or(0.24, |h| h.sill) + 0.03,
    };
    seat::room(kind).floor.clamp(eye - 1.0, eye - 0.92).max(least)
}

/// How far in front of the eyes the floor starts to go up, and where it ends under the dashboard.
fn slope(cabin: Cabin) -> (f32, f32) {
    let eye = garage::fit(cabin.kind).eye;
    let front = garage::hollow(cabin).map_or(f32::MIN, |h| h.1);
    ((eye.z - 0.76).max(front + 0.03), (eye.z - 0.95).max(front + 0.01))
}

/// The middle of the gas and of the brake, in the car's own space. As in a real car they are well beyond the wheel, so that
/// nobody has to pull up their knees.
pub(super) fn pedals(cabin: Cabin) -> [Vec3; 2] {
    let (eye, low) = (garage::fit(cabin.kind).eye, floor(cabin));
    let far = (eye.z - 0.61).max(slope(cabin).0 + 0.09);
    [Vec3::new(eye.x + 0.13, low + 0.12, far), Vec3::new(eye.x - 0.02, low + 0.15, far + 0.03)]
}

/// The gas stands on the floor, where no shoe is in the way of what holds it, and the brake hangs from under the dashboard.
fn hinge(cabin: Cabin, which: usize) -> Vec3 {
    let (at, eye) = (pedals(cabin)[which], garage::fit(cabin.kind).eye);
    match cabin.kind {
        _ if which == 0 => Vec3::new(at.x, floor(cabin) + 0.012, at.z + 0.070),
        // Their wall is right behind the dashboard, so it goes up in front of that.
        CarKind::Bus | CarKind::IceCream => Vec3::new(at.x, eye.y - 0.462, eye.z - 0.707),
        _ => Vec3::new(at.x, at.y + 0.26, slope(cabin).1 + 0.05),
    }
}

/// Where the gas (0) or the brake (1) is that somebody presses so far, 0..1.
pub fn pressed(cabin: Cabin, which: usize, down: f32) -> Transform {
    Transform::from_translation(hinge(cabin, which)).with_rotation(Quat::from_rotation_x(down * [-0.33, 0.10][which]))
}

/// The middle of a pedal then.
pub(super) fn pad(cabin: Cabin, which: usize, down: f32) -> Vec3 {
    pressed(cabin, which, down).transform_point(pedals(cabin)[which] - hinge(cabin, which))
}

/// One of them, from its hinge.
pub fn pedal(cabin: Cabin, which: usize) -> Shape {
    let v = Vec3::new;
    let (half, high) = [(0.030, 0.075), (0.045, 0.036)][which];
    let at = pedals(cabin)[which] - hinge(cabin, which);
    let (mut m, mut one) = (Shape::new(), Shape::new());
    one.indoors();
    one.cube(Vec3::ZERO, v(half * 2.0, high * 2.0, 0.016), CHROME);
    for i in -1..=1 {
        one.cube(v(0.0, i as f32 * high * 0.58, 0.010), v(half * 1.6, high * 0.20, 0.008), 0x1D1830);
    }
    m.indoors();
    m.add(&one, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-0.60)));
    let back = at + v(0.0, -0.005, -0.012);
    if which == 0 {
        m.rod(back, Vec3::ZERO, 0.010, 6, 0x1D1830);
        m.cube(v(0.0, -0.004, 0.0), v(0.060, 0.016, 0.040), 0x1D1830);
    } else {
        // Around the toes of whoever presses it.
        let bend = at + v(0.0, 0.004, (-at.z - 0.004).clamp(-0.088, -0.030));
        m.rod(back, bend, 0.010, 6, 0x1D1830);
        m.rod(bend, Vec3::ZERO, 0.010, 6, 0x1D1830);
        if cabin.kind == CarKind::Woodie {
            // Its dashboard ends higher up.
            m.rod(Vec3::ZERO, v(0.0, 0.045, 0.0), 0.010, 6, 0x1D1830);
        }
    }
    m
}

/// In the car's own space, without the pedals, which move. Only `within` one sees the posts from their other side.
pub fn build(cabin: Cabin, paint: Rgb, within: bool, driver: &Weight) -> Shape {
    let kind = cabin.kind;
    let mut m = Shape::new();
    if kind.is_bike() || kind == CarKind::GolfCart {
        return m;
    }
    let (mut room, eye) = (seat::room(kind), garage::fit(kind).eye);
    room.floor = floor(cabin);
    let (shell, cover, seam) = panels::covers(cabin, paint);
    m.indoors();
    if let Some(hollow) = garage::hollow(cabin) {
        walls(&mut m, cabin, &room, eye, hollow, (shell, cover), driver);
        if let Some(at) = bench(kind, eye.z, hollow.2) {
            let w = hollow.0 - 0.06;
            // Two that share one, each with a dent of their own.
            let on = seat::in_the_back(kind);
            let sit = on[0].sit(room.belt - 0.16, room.floor + 0.16);
            for x in [-0.5, 0.5] {
                chair(&mut m, &on, (x * w, w * 0.48), (room.floor, sit, room.belt + 0.09), (at - 0.42, at), (cover, seam));
            }
        }
    }
    for (x, z) in seat::places(kind) {
        let (sit, shoulder, s) = seat::chair(kind);
        // Never sunk into the floor.
        let on = [Weight::on(driver, kind, (x, z), 0.0)];
        let sit = on[0].sit(sit, room.floor + 0.16).max(room.floor + 0.16);
        let z = z + on[0].moved(kind, (x, z));
        chair(&mut m, &on, (x, 0.24 * s), (room.floor, sit, shoulder - 0.012), (z - 0.3 * s, z + 0.33 * s), (cover, seam));
        if !garage::roofless(kind) {
            let back = z + 0.30 * s;
            for side in [-0.05, 0.05] {
                m.rod(Vec3::new(x + side, shoulder - 0.02, back), Vec3::new(x + side, shoulder + 0.06, back), 0.008, 4, shade(shell, 1.9));
            }
            m.block_at(x, (shoulder + 0.045, shoulder + 0.17), (0.11 * s, back - 0.02, back + 0.06), (0.09 * s, back, back + 0.06), cover);
        }
    }
    if let Some(hollow) = garage::hollow(cabin) {
        footwell(&mut m, room.floor, eye, hollow.0, slope(cabin), shell);
    }
    seat::furnish(&mut m, cabin);
    if let Some(top) = cabin.top() {
        shelf(&mut m, &top, garage::hollow(cabin).map_or(0.0, |h| h.2), eye.y + EDGE + 0.031, shade(shell, 1.28));
    }
    if let Some(top) = fleet::windows(kind).filter(|_| within) {
        // The posts, which are left out in front of the driver.
        top.lining(&mut m, eye.z + 0.20, shade(shell, 1.1));
    }
    // What is over their head. The posts in front end above it.
    if let Some(((mut w, mut front, back), high)) = garage::roof(cabin) {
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

/// Under the dashboard: where the floor goes up, and mats.
fn footwell(m: &mut Shape, low: f32, eye: Vec3, w: f32, (near, far): (f32, f32), shell: Rgb) {
    let v = Vec3::new;
    m.quad(v(-w, low, near), v(w, low, near), v(w, eye.y - 0.36, far), v(-w, eye.y - 0.36, far), shade(shell, 0.62));
    // A mat for each seat that has one next to it.
    let sides: &[f32] = if eye.x.abs() < 0.05 { &[1.0] } else { &[1.0, -1.0] };
    for side in sides {
        let half = 0.21f32.min(w - eye.x.abs() - 0.03);
        for (grow, up, by) in [(0.0, 0.010, 0.95), (-0.022, 0.014, 0.74)] {
            m.block_at(side * eye.x, (low, low + up), (half + grow, near + 0.03 - grow, eye.z - 0.08 + grow), (half + grow, near + 0.03 - grow, eye.z - 0.08 + grow), shade(shell, by));
        }
    }
}

/// Where the back of a second row is, in a car that has room for one.
pub fn bench(kind: CarKind, eye: f32, back: f32) -> Option<f32> {
    let has = !matches!(kind, CarKind::Van | CarKind::Truck | CarKind::Bus | CarKind::IceCream | CarKind::Pickup);
    (has && back - eye > 0.95).then(|| (back - 0.03).min(eye + 1.50))
}

/// Over the metal behind the last seats, up to the rear window, or one would look at paint from inside.
fn shelf(m: &mut Shape, top: &Top, from: f32, high: f32, color: Rgb) {
    let t = (high - top.y.0) / (top.y.1 - top.y.0);
    let (w, back) = (top.low.0 + (top.high.0 - top.low.0) * t, top.low.2 + (top.high.2 - top.low.2) * t);
    if back - from < 0.12 {
        return;
    }
    // Only the round end of the ring is of use here: what is in front of it lies under the edge that is there already.
    let half = Top::ring((w * 0.985, from, back * 0.985), high, 0.13);
    for two in half.windows(2) {
        let across = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
        m.quad(across(two[0]), two[0], two[1], across(two[1]), color);
    }
}

fn walls(m: &mut Shape, cabin: Cabin, room: &Room, eye: Vec3, (w, front, back): (f32, f32, f32), (shell, cover): (Rgb, Rgb), driver: &Weight) {
    let v = Vec3::new;
    let kind = cabin.kind;
    let (low, top) = (room.floor, eye.y + EDGE);
    let (dark, light) = (shade(shell, 0.72), shade(shell, 1.28));
    let wide = w.max(kind.spec().half_width * 0.9);
    m.floor((-wide, wide), (front, back), low, shade(shell, 0.55));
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
        let high = radius * 2.0 + if garage::roofless(kind) { 0.02 } else { 0.09 };
        let (high, color) = match cabin.make {
            // The boxes of a lowrider come up through the seat, so they are padded like the rest of it.
            Make::Lowrider(_) => (high + 0.10, cover),
            // Not through the seat over it, wherever that gives way.
            _ if bench(kind, eye.z, back).is_some() => (high.min(seat::in_the_back(kind)[0].sit(room.belt - 0.16, room.floor + 0.16) - 0.07), shell),
            _ => (high, shell),
        };
        for side in [-1.0, 1.0] {
            let (inner, outer) = ((x - wide).min(w * 0.40), w);
            let mut on = |inner: f32, outer: f32, front: f32| {
                let size = ((outer - inner) / 2.0, front, back);
                m.block_at(side * (inner + outer) / 2.0, (low, high), size, size, color);
            };
            let front = z - radius * 1.25;
            // Beside a seat that comes back this far, and behind it, but not through it.
            let seat = seat::places(kind).into_iter().find(|at| at.0 * side > 0.0).map(|at| {
                let s = seat::chair(kind).2;
                (at.0.abs() + 0.24 * s + 0.008, at.1 + 0.33 * s + Weight::on(driver, kind, at, 0.0).moved(kind, at) + 0.008)
            });
            match seat.filter(|(beside, behind)| *behind > front && *beside > inner) {
                Some((beside, behind)) => {
                    on(beside.min(outer - 0.02), outer, front);
                    if behind < back {
                        on(inner, beside.min(outer - 0.02), behind);
                    }
                }
                None => on(inner, outer, front),
            }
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
fn chair(m: &mut Shape, on: &[Weight], (x, w): (f32, f32), (floor, sit, top): (f32, f32, f32), (front, back): (f32, f32), (cover, seam): (Rgb, Rgb)) {
    let thick = 0.11;
    // It ends inside the back, or its end would show behind that.
    let high = seat::cushion(m, on, (x, w), (floor, sit - 0.12, sit), (front, back - 0.07), (0.04, shade(cover, 0.9)), cover);
    let least = |z: f32| (0..=16).map(|i| high(x + w * (i as f32 / 8.0 - 1.0), z)).fold(f32::MAX, f32::min);
    let deep = (0..=8).map(|i| least(front + (back - front) * i as f32 / 8.0)).fold(sit - 0.10, f32::min) - 0.02;
    if deep > floor + 0.01 {
        m.block_at(x, (floor, deep), (w * 0.9, front + 0.06, back - 0.06), (w * 0.9, front + 0.06, back - 0.06), shade(seam, 0.6));
    }
    // Down to where even the deepest dent has its end.
    m.block_at(x, (deep.max(floor + 0.006).min(sit - 0.10), top), (w, back - thick - 0.07, back - 0.05), (w * 0.86, back - thick * 0.8, back), cover);
    // Its front.
    let edge = least(front).min(sit - 0.03) - 0.012;
    m.block_at(x, ((edge - 0.085).max(floor + 0.006), edge), (w * 0.93, front - 0.012, front + 0.03), (w * 0.93, front - 0.004, front + 0.03), shade(cover, 0.78));
    // Stitched, on both sides of the back and where one sits.
    for i in [-1.0, 0.0, 1.0] {
        let x = x + i * w * 0.42;
        // It goes down with the cushion.
        let at = |k: usize, side: f32| {
            let (x, z) = (x + side * 0.006, front + 0.045 + (back - front - thick - 0.16) * k as f32 / 8.0);
            Vec3::new(x, high(x, z) + 0.004, z)
        };
        for k in 0..8 {
            m.quad(at(k + 1, -1.0), at(k + 1, 1.0), at(k, 1.0), at(k, -1.0), seam);
        }
        m.rod(Vec3::new(x, sit + 0.01, back - thick - 0.069), Vec3::new(x, top - 0.02, back - thick * 0.8 - 0.004), 0.007, 4, seam);
    }
}
