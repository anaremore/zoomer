//! What the shop sells to be heard with, on every vehicle: where it goes, and what it looks like there. A box of
//! speakers is always seen from behind, since that is how one sees a car in a race. `bass` puts it there and makes it move.
//!
//! The Shot Caller comes with its own, see `legends::caller`.

use std::f32::consts::PI;

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    art::{Rgb, Shape},
    bikes,
    bodywork::RUBBER,
    epic,
    scene::{CHROME, DARK},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Bass(Wood),
    /// Two horns to talk through.
    Horns,
}

/// What a box of speakers is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wood {
    pub wood: Rgb,
    pub ring: Rgb,
    pub cone: Rgb,
}

/// One box: the middle of its front, which looks back, and how wide, high and deep it is. A wide one has a speaker at
/// each end and a grille in between, and a square one has only one.
#[derive(Clone, Copy)]
struct Cabinet {
    at: Vec3,
    size: Vec3,
}

fn cabinet(at: [f32; 3], size: [f32; 3]) -> Cabinet {
    Cabinet { at: at.into(), size: size.into() }
}

/// The same on both sides.
fn pair(at: [f32; 3], size: [f32; 3]) -> Vec<Cabinet> {
    vec![cabinet([-at[0], at[1], at[2]], size), cabinet(at, size)]
}

/// Out of the way of what is tied onto each car, of what stands on its roof, and of its plate.
fn cabinets(car: CarKind) -> Vec<Cabinet> {
    let l = car.spec().half_length;
    match car {
        // Behind the seats, under the rear window.
        CarKind::Coupe => vec![cabinet([0.0, 0.90, 1.29], [1.10, 0.23, 0.29])],
        CarKind::Muscle => vec![cabinet([0.0, 0.985, 1.40], [1.14, 0.22, 0.30])],
        CarKind::Dogleg => vec![cabinet([0.0, 0.90, 1.28], [1.06, 0.23, 0.30])],
        CarKind::Police => vec![cabinet([0.0, 1.02, 1.18], [1.14, 0.25, 0.28])],
        // Luggage, or an advertisement, is in the way of any other place.
        CarKind::Sedan | CarKind::Taxi => vec![cabinet([-0.22, 1.555, 0.93], [0.86, 0.24, 0.34])],
        // In the corners of the bed, looking over the tailgate: its name stays free.
        CarKind::Pickup => pair([0.62, 1.20, 2.46], [0.30, 0.38, 0.20]),
        CarKind::GolfCart => vec![cabinet([0.0, 1.96, 1.04], [0.92, 0.24, 0.30])],
        CarKind::IceCream => pair([0.67, 1.80, 2.635], [0.40, 0.40, 0.14]),
        CarKind::Bus => vec![cabinet([0.0, 1.62, l - 0.30], [1.55, 0.44, 0.45])],
        CarKind::Van => vec![cabinet([0.0, 1.24, l - 0.22], [1.45, 0.36, 0.35])],
        CarKind::Woodie => vec![cabinet([0.0, 1.10, l - 0.42], [1.25, 0.30, 0.34])],
        CarKind::Truck => pair([0.82, 3.34, l + 0.12], [0.50, 0.50, 0.14]),
        CarKind::Albatross => pair([0.30, 1.05, 2.20], [0.26, 0.26, 0.40]),
        // On the tail, between its lights and over the plate.
        CarKind::Bogetta => vec![cabinet([0.0, 0.645, 1.62], [0.30, 0.165, 0.17])],
        CarKind::ShotCaller => Vec::new(),
        // A top case behind whoever sits behind: a putter in its holster, or a bag of clubs, is where the others have theirs.
        CarKind::Scooter => vec![cabinet([0.0, 0.94, 1.16], [0.52, 0.23, 0.26])],
        CarKind::Cruiser => vec![cabinet([0.0, 0.85, 1.33], [0.52, 0.23, 0.26])],
        // Two cases beside the back wheel, below whoever sits behind.
        CarKind::Rocket | CarKind::DirtBike => {
            let Some(make) = bikes::make(car) else { return Vec::new() };
            let p = make.pillion;
            // The exhaust of the dirt bike comes up on the right.
            let x = if car == CarKind::DirtBike { 0.335 } else { 0.25 };
            pair([x, p.y - 0.17, p.z + 0.20], [0.20, 0.24, 0.30])
        }
    }
}

/// How low what carries the box is, where that is not a rail or a door: the wheel arches, the bench, the floor or the roof.
fn footing(car: CarKind) -> Option<f32> {
    Some(match car {
        CarKind::Coupe | CarKind::Dogleg => 0.765,
        CarKind::Muscle => 0.865,
        CarKind::Police => 0.50,
        CarKind::Sedan | CarKind::Taxi => 1.40,
        CarKind::GolfCart => 1.80,
        CarKind::Bus => 1.02,
        CarKind::Van => 0.80,
        CarKind::Woodie => 0.60,
        CarKind::Albatross => 0.85,
        _ => return None,
    })
}

impl Cabinet {
    /// Where its speakers are on its front, and how large.
    fn speakers(&self) -> Vec<(Vec3, f32)> {
        let (w, h) = (self.size.x, self.size.y);
        if w < h * 1.6 {
            return vec![(self.at, w.min(h) * 0.42)];
        }
        let r = h * 0.41;
        [-1.0, 1.0].map(|side| (self.at + Vec3::X * side * (w / 2.0 - h * 0.5), r)).to_vec()
    }
}

/// Lying shapes, made to look back.
fn upright(at: Vec3) -> Transform {
    Transform::from_translation(at).with_rotation(Quat::from_rotation_x(PI / 2.0))
}

/// The boxes, with everything on them.
pub fn boxes(car: CarKind, sound: Sound) -> Shape {
    let mut m = Shape::new();
    let Sound::Bass(sound) = sound else { return horns(car) };
    for c in cabinets(car) {
        let (at, size) = (c.at, c.size);
        if matches!(car, CarKind::Scooter | CarKind::Cruiser) {
            // A small rack carries it.
            // It starts inside the bodywork, which ends sooner on the scooter.
            let foot = if car == CarKind::Scooter { Vec3::new(1.0, -0.205, -0.37) } else { Vec3::new(1.0, -0.16, -0.26) };
            for x in [-0.09, 0.09] {
                m.rod(at + Vec3::new(x, -size.y / 2.0, -0.05), at + Vec3::new(x * foot.x, -size.y / 2.0 + foot.y, foot.z), 0.011, 6, CHROME);
                m.rod(at + Vec3::new(x, -size.y / 2.0 - 0.008, -0.03), at + Vec3::new(x, -size.y / 2.0 - 0.008, 0.02 - size.z), 0.011, 6, CHROME);
            }
        }
        if matches!(car, CarKind::Rocket | CarKind::DirtBike) {
            // Two bars hold each case, from under the seat.
            for z in [-0.09, -0.22] {
                let (y, side) = (at.y + 0.08, at.x.signum());
                m.rod(Vec3::new(side * 0.04, y, at.z + z), Vec3::new(at.x - side * (size.x / 2.0 - 0.01), y, at.z + z), 0.012, 6, CHROME);
            }
        }
        if let Some(low) = footing(car) {
            // So that it stands on something, and not in the air.
            let high = at.y - size.y / 2.0;
            m.cube(Vec3::new(at.x, (low + high) / 2.0, at.z - size.z / 2.0 - 0.012), Vec3::new(size.x * 0.92, high - low + 0.01, size.z - 0.07), DARK);
        }
        if car == CarKind::Bogetta {
            // It hangs from two rails behind the rack: the basket can come off.
            for x in [-0.12, 0.12] {
                let y = at.y + size.y / 2.0 + 0.008;
                m.rod(Vec3::new(x, y, 1.29), Vec3::new(x, y, at.z - 0.01), 0.012, 6, CHROME);
            }
        }
        let front = |x: f32, y: f32, z: f32| at + Vec3::new(x, y, z);
        m.cube(front(0.0, 0.0, -size.z / 2.0 - 0.012), size - Vec3::Z * 0.024, sound.wood);
        m.cube(front(0.0, 0.0, -0.008), Vec3::new(size.x - 0.03, size.y - 0.03, 0.016), DARK);
        // Metal on its corners, as on what a band takes along.
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            m.cube(front(x * (size.x / 2.0 - 0.018), y * (size.y / 2.0 - 0.018), -0.012), Vec3::new(0.05, 0.05, 0.05), CHROME);
        }
        let speakers = c.speakers();
        for (place, r) in &speakers {
            let mut one = Shape::new();
            one.lathe(Vec3::ZERO, &[(*r, 0.0), (r * 0.93, r * 0.17), (r * 0.80, r * 0.13), (r * 0.72, r * 0.02)], 18, |i| if i < 2 { sound.ring } else { RUBBER });
            one.lathe(Vec3::ZERO, &[(r * 0.72, r * 0.02), (r * 0.30, -r * 0.05), (r * 0.26, r * 0.02), (0.0, r * 0.06)], 18, |i| [sound.cone, sound.ring, sound.ring][i]);
            // In front of the board, so that none of it is cut off by that.
            m.add(&one, upright(*place + Vec3::Z * (r * 0.06)));
        }
        let free = size.x - speakers.len() as f32 * size.y;
        if speakers.len() == 2 && free > 0.12 {
            let (w, h) = (free - 0.05, size.y * 0.62);
            m.cube(front(0.0, 0.0, 0.006), Vec3::new(w, h, 0.018), CHROME);
            for i in 0..5 {
                m.cube(front(0.0, (i as f32 - 2.0) * h * 0.19, 0.018), Vec3::new(w * 0.92, h * 0.08, 0.012), sound.ring);
            }
        }
    }
    m
}

/// Where the two horns are: on the roof next to a buddy, or behind the rider of a bike. And how large.
pub fn on_top(car: CarKind) -> (Vec3, f32) {
    let stand = epic::stand(car);
    if car.is_bike() {
        // Behind the back of whoever sits there.
        return (stand + Vec3::new(0.0, 0.10, if car == CarKind::DirtBike { 0.52 } else { 0.42 }), 0.62);
    }
    let l = car.spec().half_length;
    match car {
        // Behind the blue light, and over it.
        CarKind::Police => (Vec3::new(-0.24, 1.695, 0.56), 1.0),
        // Next to the sign.
        CarKind::Taxi => (Vec3::new(-0.41, 1.485, 0.22), 0.85),
        CarKind::Bus => (Vec3::new(0.0, 3.03, 1.2 - l), 1.8),
        CarKind::Truck => (Vec3::new(0.0, 3.12, 0.85 - l), 1.7),
        // On its back, beside what the driver leans their head on.
        CarKind::Albatross => (Vec3::new(-0.43, 0.96, 1.10), 0.85),
        // On the roll bar.
        CarKind::Bogetta => (Vec3::new(-0.05, 1.145, 0.69), 0.75),
        // On the frame of the windscreen.
        CarKind::ShotCaller => (Vec3::new(0.34, 1.30, -0.30), 1.0),
        _ => (Vec3::new(if stand.x > 0.2 { -0.12 } else { -0.42 }, stand.y + 0.05, stand.z), 1.0),
    }
}

/// Two gray horns on a rail, looking ahead.
fn horns(car: CarKind) -> Shape {
    const GRAY: Rgb = 0xC9CEDC;
    let mut m = Shape::new();
    m.cube(Vec3::new(0.0, -0.03, 0.0), Vec3::new(0.46, 0.03, 0.05), CHROME);
    if matches!(car, CarKind::Albatross | CarKind::IceCream) {
        // Down to a back or a roof that is round.
        for x in [-0.10, 0.10] {
            m.rod(Vec3::new(x, -0.04, 0.0), Vec3::new(x, -0.24, 0.0), 0.014, 5, CHROME);
        }
    }
    if car == CarKind::Police {
        for x in [-0.20, 0.20] {
            m.rod(Vec3::new(x, -0.04, 0.0), Vec3::new(x * 1.2, -0.25, 0.10), 0.014, 5, CHROME);
        }
    }
    for x in [-0.12, 0.12] {
        let mut one = Shape::new();
        // Its mouth is up here, and looks ahead once it lies down.
        let bell = [(0.030, -0.10), (0.034, 0.0), (0.050, 0.08), (0.085, 0.15), (0.108, 0.19), (0.112, 0.20)];
        one.lathe(Vec3::ZERO, &bell, 14, |_| GRAY);
        one.lathe(Vec3::ZERO, &[(0.112, 0.20), (0.100, 0.195), (0.070, 0.14), (0.0, 0.10)], 14, |i| [GRAY, 0x8A90A6, DARK][i]);
        // What makes the noise, and its cap.
        one.lathe(Vec3::ZERO, &[(0.0, -0.17), (0.055, -0.17), (0.058, -0.09), (0.030, -0.08)], 12, |_| 0x5C6178);
        one.lathe(Vec3::ZERO, &[(0.022, 0.10), (0.026, 0.165), (0.0, 0.18)], 10, |_| 0xF0BE3C);
        m.add(&one, Transform::from_xyz(x, 0.095, 0.0).with_rotation(Quat::from_rotation_x(-PI / 2.0)));
        m.rod(Vec3::new(x, -0.02, 0.03), Vec3::new(x, 0.07, 0.03), 0.014, 5, CHROME);
    }
    // The lamp that says it is on.
    m.column(Vec3::new(0.0, -0.015, 0.06), 0.035, (0.030, 0.030), 10, DARK);
    let (at, size) = on_top(car);
    let mut all = Shape::new();
    all.add(&m, Transform::from_translation(at).with_scale(Vec3::splat(size)));
    if car.is_bike() {
        // Two stays carry them, from the end of the seat.
        let seat = epic::stand(car) + Vec3::new(0.0, -0.025, 0.17);
        for x in [-0.075, 0.075] {
            all.rod(seat + Vec3::X * x, at + Vec3::new(x, -0.03, 0.0), 0.010, 6, CHROME);
        }
    }
    all
}

/// The lamp of the horns while they are on.
pub fn lamp() -> Shape {
    let mut m = Shape::new();
    m.glowing().column(Vec3::new(0.0, 0.02, 0.06), 0.05, (0.028, 0.016), 10, 0xFFB52E);
    m
}

/// What moves of the speakers.
pub fn cones(car: CarKind, sound: Sound) -> Shape {
    let mut m = Shape::new();
    let Sound::Bass(sound) = sound else { return m };
    for (place, r) in cabinets(car).iter().flat_map(Cabinet::speakers) {
        let mut one = Shape::new();
        one.lathe(Vec3::ZERO, &[(r * 0.71, r * 0.03), (r * 0.30, -r * 0.04), (r * 0.26, r * 0.03), (0.0, r * 0.08)], 18, |i| [sound.cone, sound.ring, sound.ring][i]);
        m.add(&one, upright(place + Vec3::Z * (r * 0.06)));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{garage, people::seat, shop::Wear};

    /// Under every box is something that carries it, and none goes through the rear window.
    #[test]
    fn boxes_stand_on_something() {
        let mut bad = Vec::new();
        for car in (0..20).map(CarKind::from_index).filter(|k| !k.is_bike()) {
            let Some(low) = footing(car) else { continue };
            let mut all = seat::vacant_close(car, garage::paint(car), Wear::default());
            all.add(&garage::loaded(car, garage::paint(car)), Transform::IDENTITY);
            let points: Vec<Vec3> = all.points().copied().collect();
            for Cabinet { at, size } in cabinets(car) {
                let under = (0..20).map(|i| (i % 5, i / 5)).map(|(i, k)| {
                    let (x, z) = ((i as f32 / 4.0 - 0.5) * size.x * 0.9, (0.1 + 0.8 * k as f32 / 3.0) * size.z);
                    epic::top(&points, at.x + x, at.z - z, low + 0.05)
                }).fold(0.0, f32::max);
                if (low - under).abs() > 0.05 {
                    bad.push(format!("{car:?} stands at {low:.2} over {under:.2}"));
                }
                if let Some(top) = crate::fleet::windows(car) {
                    let high = at.y + size.y / 2.0;
                    let glass = top.low.2 + (top.high.2 - top.low.2) * (high - top.y.0) / (top.y.1 - top.y.0);
                    if at.z > glass {
                        bad.push(format!("{car:?} goes {:.2} through the window", at.z - glass));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
