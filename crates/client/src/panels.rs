//! The instrument panels, as their drivers see them. Six kinds of them for all cars, and in each car its own colors and
//! one thing that somebody left there.
//!
//! Everything is measured from the driver's eyes. Nothing may be higher than `CEILING`, or it hides the road, and
//! what is lower than -0.29 there is out of the picture. Only the two needles move; `scene` turns them.

pub mod craft;
pub mod digital;
mod leisure;
mod office;
pub mod racers;
mod sports;
pub mod wheels;
mod work;

use std::{collections::HashMap, f32::consts::{FRAC_PI_2, PI, TAU}};

use bevy::prelude::*;
use sim::CarKind;


use craft::{LIGHT, Visor, arc, plate, raised, recess, round, sweep, turned};

use crate::{
    art::{Facet, Rgb, Shape},
    bodywork::outline,
    cabins::{Cabin, Make},
    garage::{Panes, gauge_angle},
    scene::{CHROME, DARK},
    signs::{Face, write},
};

const CEILING: f32 = -0.095;
/// Where the faces of all dials and boxes are.
const FRONT: f32 = -0.70;
/// The top of the dashboard, and of the doors, up to which its ends rise.
pub const DECK: f32 = -0.25;
const SILL: f32 = -0.235;
/// How much lighter than all of it the soft edge around the driver is.
const EDGE: f32 = 1.24;

const CREAM: Rgb = 0xFBEBCF;
const AMBER: Rgb = 0xF5B82E;
const BRASS: Rgb = 0xD9A53A;
const INK: Rgb = 0x1B1530;
const RUST: Rgb = 0xE0733C;
const ICE: Rgb = 0x9DF0FF;
const LIME: Rgb = 0xB9F53C;
const WOOD: Rgb = 0x9A6238;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A dial with a needle: where it is, how large next to one of 7 cm, and the color of the needle.
#[derive(Clone, Copy)]
pub struct Gauge {
    pub at: Vec3,
    pub size: f32,
    pub needle: Rgb,
}

#[derive(Clone, Copy, PartialEq)]
enum Family {
    /// A hood for each dial.
    Twin,
    /// One flat box, with dials like old televisions.
    Office,
    /// Wide, with dials for everything that could go wrong.
    Cab,
    /// A counter with a round frame on it.
    Counter,
    /// Long and low.
    Boulevard,
    /// A cowl with two pods, and nothing else.
    Cowl,
}

/// What is different from car to car.
struct Look {
    family: Family,
    shell: Rgb,
    /// The dials: their faces, what is written on them, where it gets serious, and the needles.
    face: Rgb,
    marks: Rgb,
    hot: Rgb,
    needle: Rgb,
    rim: Rgb,
    font: Face,
    says: [&'static str; 2],
    /// The seats, the middle of the doors and the band along the edge, where they are not what the family has.
    seats: Option<Rgb>,
    door: Option<Rgb>,
    band: Option<Rgb>,
}

fn look(cabin: impl Into<Cabin>) -> Look {
    let cabin = cabin.into();
    let it = usual(cabin.kind);
    let Some(colors) = cabin.colors() else { return it };
    let it = Look { shell: colors.shell, seats: Some(colors.seats), band: Some(colors.band), ..it };
    let long = Look { family: Family::Boulevard, face: 0xFFF1D6, rim: BRASS, font: Face::Deco, ..it };
    match cabin.make {
        Make::Limousine => Look { hot: BRASS, says: ["REV", "SPEED"], ..long },
        Make::Lowrider(_) => Look { hot: shade(cabin.paint, 0.9), says: ["REV", "CRUISE"], ..long },
        // Nobody covered the metal of its doors again.
        Make::Stunt => Look { door: Some(0x9A9FAE), shell: colors.shell, seats: it.seats, band: it.band, ..usual(CarKind::Muscle) },
        Make::Crew => Look { face: 0x171C24, marks: CREAM, hot: AMBER, needle: AMBER, ..it },
        _ => it,
    }
}

fn usual(kind: CarKind) -> Look {
    use Family::*;
    let (seats, door, band) = (None, None, None);
    let dark = |family, shell, face, hot, says| Look { family, shell, face, marks: CREAM, hot, needle: AMBER, rim: CHROME, font: Face::Kanit, says, seats, door, band };
    let light = |family, shell, face, hot, rim, font, says| Look { family, shell, face, marks: 0x3A2E50, hot, needle: 0x2A2140, rim, font, says, seats, door, band };
    match kind {
        CarKind::Muscle => dark(Twin, 0x25273D, 0x181A2E, AMBER, ["REV", "SPEED"]),
        CarKind::Dogleg => dark(Twin, 0x242238, 0x161524, LIME, ["", ""]),
        CarKind::Police => Look { needle: ICE, font: Face::Road, rim: 0x8C96AD, ..dark(Office, 0x2A3150, 0x141A2C, AMBER, ["REV", "PATROL"]) },
        CarKind::Taxi => light(Office, 0x4A3830, CREAM, RUST, AMBER, Face::Road, ["REV", "SPEED"]),
        CarKind::Sedan => light(Office, 0x4A4560, CREAM, 0x4F7F62, CHROME, Face::Road, ["REV", "SPEED"]),
        CarKind::Pickup => Look { font: Face::Road, ..dark(Cab, 0x4A362C, 0x1B1615, RUST, ["REV", "SPEED"]) },
        CarKind::Bus => Look { font: Face::Road, ..dark(Cab, 0x343A50, 0x181A24, RUST, ["REV", "SPEED"]) },
        CarKind::Van => Look { font: Face::Road, ..dark(Cab, 0x3A4A54, 0x181D24, AMBER, ["REV", "SPEED"]) },
        CarKind::Truck => Look { font: Face::Road, ..dark(Cab, 0x3E3440, 0x19171B, AMBER, ["REV", "HAUL"]) },
        CarKind::GolfCart => Look { font: Face::Deco, rim: BRASS, ..dark(Counter, 0x2F7E5E, 0x1E3B31, AMBER, ["REV", "PACE"]) },
        CarKind::IceCream => Look { font: Face::Deco, rim: 0xD9964A, ..dark(Counter, 0x6FB49A, 0x2A3B36, 0xD9964A, ["REV", "MELT"]) },
        CarKind::ShotCaller => light(Boulevard, 0x105E4B, 0xFFF1D6, 0x17A398, BRASS, Face::Deco, ["REV", "CRUISE"]),
        CarKind::Woodie => light(Boulevard, WOOD, 0xF4E6C6, RUST, CHROME, Face::Deco, ["REV", "TIDE"]),
        CarKind::Albatross => Look { needle: ICE, font: Face::Stencil, ..dark(Cowl, 0x22305C, 0x14192B, ICE, ["REV", "MACH"]) },
        CarKind::Bogetta => light(Cowl, 0x1E5A4A, 0xFFF1D6, RUST, BRASS, Face::Deco, ["GIRI", "VIA"]),
        _ => dark(Twin, 0x2F2848, INK, RUST, ["REV", "SPEED"]),
    }
}

impl Gauge {
    /// Where its needle is, from the eyes, at such a share of all it can show.
    pub fn shows(&self, share: f32) -> Transform {
        Transform::from_translation(self.at + Vec3::Z * 0.017).with_rotation(Quat::from_rotation_z(crate::garage::gauge_angle(share)))
    }
}

pub fn needle(gauge: &Gauge) -> Shape {
    let mut m = Shape::new();
    let s = gauge.size;
    m.glowing().cube(Vec3::Y * 0.021 * s, Vec3::new(0.007 * s, 0.062 * s, 0.002), gauge.needle);
    m.disc(Vec3::Z * 0.0015, 0.009 * s, gauge.needle);
    m
}

/// Revs, then speed. Not in the one that has `digital` ones.
pub fn gauges(cabin: impl Into<Cabin>) -> Vec<Gauge> {
    let cabin = cabin.into();
    if digital::has(cabin.kind) {
        return Vec::new();
    }
    let it = look(cabin);
    let [a, b] = match it.family {
        Family::Twin => [(-0.105, -0.182, 1.0), (0.105, -0.182, 1.0)],
        Family::Office => [(-0.102, -0.184, 0.90), (0.102, -0.184, 0.90)],
        Family::Cab => [(-0.160, -0.184, 0.86), (0.0, -0.180, 0.97)],
        Family::Counter => [(-0.094, -0.157, 0.76), (0.094, -0.157, 0.76)],
        Family::Boulevard => [(-0.108, -0.178, 0.84), (0.108, -0.178, 0.84)],
        Family::Cowl => [(-0.102, -0.178, 0.94), (0.102, -0.178, 0.94)],
    };
    [a, b].map(|(x, y, size)| Gauge { at: v(x, y, FRONT), size, needle: it.needle }).to_vec()
}

/// How the box with the dials is moved, from the eyes, for those who look in from outside. The windshield of the real body is
/// closer to the driver than the one they see themselves, and would cut it off.
pub fn shown(cabin: Cabin) -> Transform {
    match cabin.kind {
        _ if matches!(cabin.make, Make::Lowrider(_)) => Transform::from_xyz(0.0, 0.0, 0.040),
        CarKind::IceCream => Transform::from_xyz(0.0, -0.0645, -0.030).with_scale(Vec3::splat(0.85)),
        _ => Transform::IDENTITY,
    }
}

/// The box with the dials for those who look in, where it doesn't come with the dashboard.
pub fn boxed(m: &mut Shape, cabin: Cabin, paint: Rgb, panes: &Panes) {
    if cabin.kind == CarKind::IceCream {
        let place = Place { cabin, kind: cabin.kind, paint, it: look(cabin), middle: 0.0, w: 0.0, front: 0.0, dials: shown(cabin) };
        leisure::stands_back(m, &place, panes, shade(paint, 0.9), leisure::GEARS);
    }
}

/// A place for something that nods, seen from the eyes, and how large it may be there. It is the same for the driver and for
/// those who look in. For them the dashboard ends at the windshield, so it stands close to the driver, and the flatter the
/// glass over it is, the smaller it has to be. It may peek out from behind what lies there already.
pub fn perch(cabin: impl Into<Cabin>) -> (Vec3, f32) {
    let cabin = cabin.into();
    match cabin.kind {
        _ if matches!(cabin.make, Make::Lowrider(_)) => (v(0.54, DECK, -0.690), 0.75),
        // Beside the tree, the clipboard and the monitor, or they would hide half of it.
        _ if matches!(cabin.make, Make::Saloon | Make::Hatchback | Make::Crew) => (v(0.76, DECK, -0.700), 0.80),
        _ if cabin.make == Make::Camper => (v(0.76, DECK, -0.850), 1.15),
        _ if cabin.make == Make::Cart => (v(0.68, DECK, -0.720), 1.15),
        CarKind::Coupe | CarKind::Police => (v(0.58, DECK, -0.705), 0.92),
        CarKind::Muscle | CarKind::Taxi | CarKind::Sedan => (v(0.58, DECK, -0.700), 0.80),
        // The same for its clock.
        CarKind::Woodie => (v(0.70, DECK, -0.710), 0.92),
        CarKind::Dogleg => (v(0.58, DECK, -0.715), 1.03),
        // To the right of its switches, out of reach of the balls on its windshield.
        CarKind::ShotCaller => (v(0.66, DECK, -0.730), 1.0),
        CarKind::Pickup => (v(0.58, DECK, -0.697), 0.90),
        CarKind::IceCream => (v(0.58, DECK, -0.687), 0.82),
        CarKind::Bus => (v(0.55, DECK, -0.715), 1.15),
        CarKind::Van => (v(0.58, DECK, -0.850), 1.15),
        CarKind::Truck => (v(0.58, DECK, -0.800), 1.15),
        CarKind::Albatross => (v(0.33, -0.226, -0.735), 0.80),
        // Behind its clock, as it is no wider than that.
        CarKind::Bogetta => (v(0.222, -0.226, -0.735), 0.68),
        _ => (v(0.58, DECK, -0.720), 1.15),
    }
}

/// Darker or lighter than a color.
pub fn shade(color: Rgb, by: f32) -> Rgb {
    let part = |shift: u32| ((((color >> shift) & 255) as f32 * by).min(255.0) as u32) << shift;
    part(16) | part(8) | part(0)
}

/// What the inside is made of, what the middle of a door is covered with, and the seams in that.
pub fn covers(cabin: impl Into<Cabin>, paint: Rgb) -> (Rgb, Rgb, Rgb) {
    let it = look(cabin);
    let low = shade(it.shell, 0.72);
    let (cover, seam) = match it.family {
        Family::Twin | Family::Cab => (paint, low),
        Family::Office => (shade(it.shell, 1.7), low),
        Family::Counter | Family::Boulevard => (CREAM, shade(CREAM, 0.84)),
        Family::Cowl => (0xB9764A, 0x8F5836),
    };
    let (cover, seam) = it.seats.map_or((cover, seam), |seats| (seats, shade(seats, 0.72)));
    (it.shell, cover, seam)
}

/// Half as wide as a car is from door to door. `w` is that of its body.
fn between(cabin: Cabin, w: f32) -> f32 {
    // Inside the edge of the body, which would show through.
    crate::garage::hollow(cabin).map_or(w, |h| w.min(h.0 + 0.045))
}

/// Whether the edge of its doors goes on over the dashboard, up to the windshield, for those who sit `within`. The hood of a
/// small one is there instead.
fn has_rails(cabin: Cabin) -> bool {
    !matches!(cabin.kind, CarKind::GolfCart) && look(cabin).family != Family::Cowl
}

/// How far to the side there is a dashboard for those who sit in there: up to the middle of those edges, which lie on it.
/// Any further and its corner would come out on the other side of them.
pub fn reach(cabin: Cabin, w: f32) -> f32 {
    if has_rails(cabin) { between(cabin, w) - 0.038 } else { f32::MAX }
}

/// The doors from inside, and the posts of the windshield for those who sit `within`. `roof` is its front corner, if there
/// is one: how far from the middle of the car, and how high and how far ahead of the eyes.
pub fn doors(m: &mut Shape, cabin: Cabin, paint: Rgb, (middle, w): (f32, f32), within: bool, roof: Option<Vec3>) {
    let kind = cabin.kind;
    let it = look(cabin);
    let (shell, cover, seam) = covers(cabin, paint);
    let cover = it.door.unwrap_or(cover);
    let (low, top) = (shade(shell, 0.72), shade(shell, EDGE));
    let w = between(cabin, w);
    // No further ahead than the dashboard goes.
    let ahead = crate::garage::hollow(cabin).filter(|_| roof.is_none()).map_or(-1.05, |h| (h.1 - crate::garage::fit(kind).eye.z).clamp(-1.05, -0.72));
    // Where the posts stand. Those of a lowrider are further back.
    let foot: f32 = if matches!(cabin.make, Make::Lowrider(_)) { -0.82 } else { -1.0 };
    let rails = within && has_rails(cabin);
    m.indoors();
    for side in [-1.0f32, 1.0] {
        let x = middle + side * w;
        let face = x - side * 0.05;
        m.block_at(x, (-0.95, -0.258), (0.05, ahead, 0.80), (0.05, ahead, 0.80), shell);
        // The edge that arms rest on is as soft as that of the dashboard, and runs into it. It ends where the metal begins.
        // From inside it goes on along the corner of the dashboard to the post, as wide as that is there, and ends behind it.
        let line = [(0.0, -0.284), (0.022, -0.280), (0.022, -0.280), (0.030, -0.266), (0.030, -0.250), (0.022, -0.238), (0.022, -0.238), (0.004, SILL), (-0.005, SILL), (-0.005, SILL), (-0.005, -0.256)];
        let row = |(out, y): (f32, f32)| {
            let at = |z: f32, share: f32| v(face - side * if out > 0.0 { out * share } else { out }, y, z);
            let slim = (foot + 0.05).max(ahead + 0.08);
            let mut ends = if rails { vec![at(ahead, 0.0).with_y(y.min(-0.257)), at(slim, 0.0), at(-0.645, 1.0)] } else { vec![at(-0.645, 1.0)] };
            ends.push(at(0.79, 1.0));
            if side < 0.0 {
                ends.reverse();
            }
            ends
        };
        m.skin(&line.map(row), |i, _| match i {
            0 => Some(low),
            1 | 5 | 8 => None,
            2 | 3 => Some(shade(shell, 1.08)),
            _ => Some(top),
        });
        // Something flat on it, drawn as if one stood before it: how far along the middle of that is, and how high.
        let on = |m: &mut Shape, z: f32, y: f32, draw: &dyn Fn(&mut Shape)| {
            let mut it = Shape::new();
            it.indoors();
            draw(&mut it);
            m.add(&it, Transform::from_xyz(face, y, z).with_rotation(Quat::from_rotation_y(-side * FRAC_PI_2)));
        };
        on(m, 0.09, -0.775, &|m| plate(m, Vec3::ZERO, (Vec2::new(0.69, 0.155), 0.030), 0.012, 0.004, low));
        on(m, 0.085, -0.388, &|m| plate(m, Vec3::ZERO, (Vec2::new(0.665, 0.078), 0.022), 0.011, 0.004, cover));
        match it.family {
            // Stitched, as on a good sofa, up to the handle.
            Family::Boulevard | Family::Cowl => {
                for i in 1..12 {
                    on(m, -0.50 + i as f32 * 0.105, -0.388, &|m| {
                        m.cube(v(0.0, 0.0, 0.0075), v(0.010, 0.136, 0.011), seam);
                    });
                }
            }
            Family::Counter => on(m, 0.085, -0.388, &|m| plate(m, Vec3::Z * 0.009, (Vec2::new(0.655, 0.014), 0.004), 0.006, 0.002, paint)),
            _ => on(m, 0.085, -0.452, &|m| plate(m, Vec3::Z * 0.009, (Vec2::new(0.650, 0.007), 0.0065), 0.006, 0.002, if it.family == Family::Twin { it.hot } else { it.rim })),
        }
        // To rest an arm on and pull it shut, and to open it again.
        on(m, -0.16, -0.525, &|m| plate(m, Vec3::ZERO, (Vec2::new(0.285, 0.026), 0.020), 0.062, 0.012, top));
        on(m, -0.505, -0.366, &|m| {
            recess(m, Vec3::Z * 0.0110, (Vec2::new(0.052, 0.027), 0.010), (0.004, 0.003), shade(cover, 0.80), INK);
            plate(m, v(-side * 0.004, 0.003, 0.014), (Vec2::new(0.036, 0.0075), 0.006), 0.014, 0.004, it.rim);
        });
        if matches!(it.family, Family::Twin | Family::Boulevard) && it.door.is_none() {
            on(m, -0.48, -0.735, &|m| {
                turned(m, Vec3::Z * 0.010, &[(0.088, 0.0), (0.086, 0.012), (0.076, 0.013), (0.072, 0.006)], 22, |i| if i < 2 { it.rim } else { INK });
                round(m, Vec3::Z * 0.0165, 0.073, INK);
                for r in [0.058, 0.040] {
                    arc(m, Vec3::Z * 0.018, (r - 0.005, r), (0.0, TAU), 20, shade(shell, 1.3));
                }
                turned(m, Vec3::Z * 0.0165, &[(0.024, 0.0), (0.020, 0.010), (0.0, 0.014)], 16, |_| cover);
            });
        } else {
            // No button does this here.
            on(m, -0.40, -0.640, &|m| {
                turned(m, Vec3::Z * 0.008, &[(0.028, 0.0), (0.026, 0.018), (0.016, 0.026), (0.0, 0.028)], 16, |_| it.rim);
                let end = v(-side * 0.092, 0.040, 0.038);
                m.rod(v(0.0, 0.0, 0.030), end, 0.009, 8, it.rim);
                turned(m, end, &[(0.012, 0.0), (0.015, 0.010), (0.014, 0.028), (0.0, 0.032)], 12, |_| INK);
            });
        }
        // Posts that lean back and inwards to the corner of the roof, and end inside it. What looks back is lighter than
        // what looks across.
        let Some(roof) = roof else { continue };
        let head = v(middle + side * (roof.x - 0.085), roof.y - 0.018, roof.z + 0.095);
        // They go down into the edge of the door, and end below it.
        let stands = v(x * 0.99, DECK, foot);
        let ends = [(stands + (stands - head) * (0.05 / (head.y - DECK)), 0.045, 0.05), (head, 0.04, 0.045)];
        let p = |right: f32, end: usize, back: f32| {
            let (at, wide, deep) = ends[end];
            at + v(right * wide, 0.0, back * deep)
        };
        for (a, b, color) in [((-1.0, 1.0), (1.0, 1.0), top), ((1.0, 1.0), (1.0, -1.0), shade(shell, 1.04)), ((1.0, -1.0), (-1.0, -1.0), shade(shell, 1.04)), ((-1.0, -1.0), (-1.0, 1.0), shade(shell, 1.04))] {
            m.quad(p(a.0, 0, a.1), p(b.0, 0, b.1), p(b.0, 1, b.1), p(a.0, 1, a.1), color);
        }
    }
}

/// Where a dashboard is: the middle of the car, half as wide as it is, where it ends in front, and how its dials are moved.
/// And in what.
struct Place {
    cabin: Cabin,
    kind: CarKind,
    paint: Rgb,
    it: Look,
    middle: f32,
    w: f32,
    front: f32,
    dials: Transform,
}

/// The colors of a dashboard from above: the top, the soft edge, the band in it, what is below, and the frame of what is
/// built into that.
struct Colors {
    top: Rgb,
    edge: Rgb,
    band: Rgb,
    low: Rgb,
}

/// The face of what is below the edge, where radios and glove boxes are: its upper and lower end, as height and depth.
const SHELF: [(f32, f32); 2] = [(-0.326, -0.662), (-0.474, -0.690)];

/// A place on that, `down` from 0 at its upper end to 1, for something flat. It looks down a little.
fn below(x: f32, down: f32) -> Transform {
    let [(y, z), (low, far)] = SHELF;
    let lean = ((z - far) / (y - low)).atan();
    Transform::from_xyz(x, y + (low - y) * down, z + (far - z) * down + 0.0005).with_rotation(Quat::from_rotation_x(lean))
}

impl Place {
    /// All of it but what is on it: a soft edge, a gap below that, and a panel down to where the feet are.
    fn body(&self, m: &mut Shape, it: &Colors) {
        let deck = if self.it.family == Family::Cowl { DECK - 0.0095 } else { DECK };
        // The hood of a small one ends just in front of the dials.
        let front = self.front.min(-0.72);
        let wrap = |x: f32| {
            // Comes round to the doors, if there are any.
            if self.kind == CarKind::GolfCart {
                return 0.0;
            }
            let t = ((x - self.middle).abs() / self.w - 0.80).max(0.0) / 0.20;
            t * t * 0.028
        };
        let closed = !matches!(self.kind, CarKind::GolfCart) && self.it.family != Family::Cowl;
        let [(y, z), (low, far)] = SHELF;
        // Those without a nose have their lamps right behind it.
        let (under, back, wall) = match self.kind {
            CarKind::Bus | CarKind::IceCream => (low - 0.008, far - 0.032, far - 0.032),
            CarKind::Van | CarKind::Truck => (-0.66, -0.90, -0.905),
            _ => (-0.66, -0.90, -1.05),
        };
        let across = (self.middle - self.w, self.middle + self.w);
        sweep(
            m,
            across,
            15,
            |x| {
                let out = wrap(x);
                let edge = |y: f32, z: f32| (y - out * 0.7, z + out);
                vec![
                    (-1.25, wall), (under, wall), (under, wall), (under, back), (under, back), (low - 0.008, far - 0.030), (low - 0.008, far - 0.030), (low, far),
                    (low, far), (y - 0.006, z - 0.001), (y - 0.006, z - 0.001), (y, z - 0.006), (y, -0.704),
                    (y, -0.704), (-0.300, -0.704), (-0.300, -0.704), edge(-0.303, -0.664), edge(-0.303, -0.664), edge(-0.300, -0.655),
                    edge(-0.300, -0.655), edge(-0.291, -0.650), edge(-0.291, -0.650), edge(-0.272, -0.6475),
                    edge(-0.272, -0.6475), edge(-0.262, -0.648), edge(deck - 0.003, -0.654), edge(deck, -0.668), edge(deck, -0.668), (deck, front.max(-0.70)), (deck, front),
                ]
            },
            |i| match i {
                // Behind the pedals there is a wall, and not the inside of the nose.
                0 | 2 if closed => Some(shade(it.low, 0.30)),
                4 => Some(shade(it.low, 0.42)),
                6 => Some(shade(it.low, 0.62)),
                8 => Some(it.low),
                10 | 11 => Some(shade(it.low, LIGHT)),
                13 => Some(INK),
                17 => Some(shade(it.edge, 0.62)),
                19 => Some(shade(it.edge, 0.86)),
                21 => Some(it.band),
                23 | 24 => Some(it.edge),
                25 => Some(shade(it.edge, LIGHT)),
                27 | 28 => Some(it.top),
                _ => None,
            },
        );
    }

    /// What the wheel is on, with a lever on both sides. It never turns.
    fn column(&self, m: &mut Shape, color: Rgb, tip: Rgb) {
        let hub = crate::garage::steering(self.kind);
        let axis = Quat::from_rotation_x(-0.38);
        let along = |far: f32, y: f32| hub + axis * v(0.0, y, -far);
        let ring = |half: f32, high: f32, far: f32| -> Vec<Vec3> {
            let mut all: Vec<Vec3> = outline((Vec2::new(half, high), high * 0.7)).into_iter().map(|p| along(far, p.y) + Vec3::X * p.x).collect();
            all.push(all[0]);
            all
        };
        m.skin(&[ring(0.052, 0.046, 0.26), ring(0.046, 0.040, 0.085), ring(0.040, 0.034, 0.075), ring(0.002, 0.002, 0.075)], |i, j| {
            Some(if i > 0 { shade(color, 0.6) } else if j < 7 { shade(color, LIGHT) } else { color })
        });
        for side in [-1.0f32, 1.0] {
            let (root, end) = (along(0.115, 0.008) + Vec3::X * side * 0.040, along(0.100, 0.052) + Vec3::X * side * 0.168);
            m.rod(root, root.lerp(end, 0.80), 0.0052, 7, shade(color, 0.62)).rod(root.lerp(end, 0.80), end, 0.0078, 8, tip);
            m.sphere(end, Vec3::splat(0.0078), (4, 8), |_, _| tip);
        }
    }

    /// A dome over each dial, both out of one piece. No higher than `CEILING`.
    fn domes(&self, m: &mut Shape, half: f32, power: f32, colors: [Rgb; 3]) {
        let dials: Vec<f32> = gauges(self.cabin).iter().map(|g| g.at.x).collect();
        let high = |x: f32| {
            let up = dials.iter().map(|at| (1.0 - ((x - at).abs() / half).min(1.0).powf(power)).powf(1.0 / power)).fold(0.0, f32::max);
            -0.262 + (CEILING - 0.001 + 0.262) * up
        };
        let visor = Visor { low: -0.262, wall: FRONT, out: 0.030, front: -0.91, thick: 0.009, colors };
        // Where they meet is a corner of its own.
        for (from, to) in [(dials[0] - half, 0.0), (0.0, dials[1] + half)] {
            visor.draw(m, (from, to), 14, high);
        }
    }

    /// A smaller one over something flat, this high.
    fn hump(&self, m: &mut Shape, (x, half): (f32, f32), high: f32, front: f32, colors: [Rgb; 3]) {
        let visor = Visor { low: -0.262, wall: FRONT, out: 0.022, front, thick: 0.009, colors };
        visor.draw(m, (x - half, x + half), 14, |at| -0.262 + (high + 0.262) * (1.0 - ((at - x).abs() / half).min(1.0).powi(6)).powf(1.0 / 6.0));
    }

    fn dials(&self, m: &mut Shape) {
        for (gauge, says) in gauges(self.cabin).into_iter().zip(self.it.says) {
            dial(m, gauge, &self.it, says);
        }
    }
}

/// One long hood over everything that has a needle, with its corners rounded off.
fn hood(m: &mut Shape, (from, to): (f32, f32), high: f32, colors: [u32; 3]) {
    let visor = Visor { low: -0.262, wall: FRONT, out: 0.024, front: -0.90, thick: 0.009, colors };
    let (x, half) = ((from + to) / 2.0, (to - from) / 2.0);
    visor.draw(m, (from, to), 26, |at| -0.262 + (high + 0.262) * (1.0 - ((at - x).abs() / half).min(1.0).powi(6)).powf(1.0 / 6.0));
}

/// Puts something flat, drawn around its own middle, onto the panel below the edge.
fn mount(m: &mut Shape, (x, down): (f32, f32), draw: impl FnOnce(&mut Shape)) {
    let mut it = Shape::new();
    it.indoors();
    draw(&mut it);
    m.add(&it, below(x, down));
}

/// The dashboard from door to door, with everything on it. `middle` is where the middle of the car is, `w` half as
/// wide as it is, and `front` where it ends. For `dials` see `shown`.
pub fn build(m: &mut Shape, cabin: Cabin, paint: Rgb, (middle, w, front): (f32, f32, f32), dials: Transform) {
    let (kind, it) = (cabin.kind, look(cabin));
    // Between the doors of a small one, which are further in than its body is wide.
    let w = if it.family == Family::Cowl { crate::garage::hollow(kind).map_or(w, |h| w.min(h.0 + 0.045)) } else { w };
    let place = Place { cabin, kind, paint, it, middle, w, front, dials };
    m.indoors();
    match kind {
        _ if matches!(cabin.make, Make::Limousine | Make::Lowrider(_)) => leisure::long(m, &place),
        _ if cabin.make == Make::Stunt => sports::stunt(m, &place),
        CarKind::Coupe => sports::coupe(m, &place),
        CarKind::Muscle => sports::muscle(m, &place),
        CarKind::Dogleg => sports::dogleg(m, &place),
        CarKind::Pickup => work::pickup(m, &place),
        CarKind::Van => work::van(m, &place),
        CarKind::Truck => work::truck(m, &place),
        CarKind::Bus => work::bus(m, &place),
        CarKind::Police => office::police(m, &place),
        CarKind::Taxi => office::taxi(m, &place),
        CarKind::Sedan => office::sedan(m, &place),
        CarKind::GolfCart => leisure::golf_cart(m, &place),
        CarKind::IceCream => leisure::ice_cream(m, &place),
        CarKind::ShotCaller => leisure::shot_caller(m, &place),
        CarKind::Woodie => leisure::woodie(m, &place),
        CarKind::Albatross => racers::albatross(m, &place),
        CarKind::Bogetta => racers::bogetta(m, &place),
        CarKind::Scooter | CarKind::Cruiser | CarKind::Rocket | CarKind::DirtBike => return,
    }
    keepsake(m, cabin, paint);
    m.indoors();
}

/// The other side of the dashboard, in one dark color, for those who look at it through the windshield. The driver never
/// sees that, so it isn't there for them.
pub fn closed(m: &mut Shape, cabin: Cabin, middle: f32, panes: &Panes) {
    let it = look(cabin);
    // The body itself goes around a cowl.
    if it.family == Family::Cowl {
        return;
    }
    let color = crate::art::linear(shade(it.shell, 0.72), 0.85);
    let all: Vec<_> = m.take(|_| true);
    let walls = fronts(m, &all, middle, panes, shade(it.shell, 0.72));
    let all = behind(all, &walls, panes);
    all.iter().for_each(|f| m.put(f));
    // Where the windshield is so steep that it cuts off a vent or a button, the rest of that would stick out of the wall.
    for f in m.take(|_| true) {
        let ([a, b, c], small) = (f.at, |a: Vec3, b: Vec3, c: Vec3| (b - a).cross(c - a).length() < 0.0012);
        let out = |p: Vec3| walls.iter().any(|(low, high)| (low.x..high.x).contains(&p.x) && (low.y..high.y).contains(&p.y) && (-0.03..0.001).contains(&(p.z - high.z)));
        if !(small(a, b, c) && out((a + b + c) / 3.0)) {
            m.put(&f);
        }
    }
    let seen = Near::new(m.faces().collect());
    let mut backs: Vec<Facet> = Vec::new();
    for mut it in all {
        let [a, b, c] = it.at;
        // Not behind every letter.
        if (b - a).cross(c - a).length() < 0.0004 {
            continue;
        }
        let way = it.way();
        let middle = (a + b + c) / 3.0;
        // Something else that is seen from the front ends there too, and stays before it.
        let covered = |f: &Facet| {
            let to = f.way();
            to.dot(way) < -0.99 && to.dot(f.at[0] - middle).abs() < 0.008
                && (0..3).all(|k| (f.at[(k + 1) % 3] - f.at[k]).cross(middle - f.at[k]).dot(to) >= 0.0)
        };
        if seen.at(middle).any(covered) {
            continue;
        }
        // Those of small parts end up behind those of big ones, not in one plane with them.
        let into = if (b - a).cross(c - a).length() < 0.0012 { 0.0032 } else { 0.0024 };
        it.at = it.at.map(|p| p + way * into);
        it.at.swap(1, 2);
        it.normals = [-way; 3];
        it.colors = [color; 3];
        backs.push(it);
    }
    // What is glued to the driver's side has a back of its own, right behind these. Nobody sees that, but it would shimmer through.
    let backs = Near::new(behind(backs, &walls, panes));
    let within = |f: &Facet, p: Vec3| (0..3).all(|k| (f.at[(k + 1) % 3] - f.at[k]).cross(p - f.at[k]).dot(f.normals[0]) >= -1e-7);
    for f in m.take(|_| true) {
        let [a, b, c] = f.at;
        let (way, small) = (f.way(), (b - a).cross(c - a).length() < 0.004);
        let hides = |p: Vec3| backs.at(p).any(|b| b.normals[0].dot(way) > 0.99 && (0.0..0.003).contains(&(b.at[0] - p).dot(way)) && within(b, p));
        if !(small && [a, b, c].into_iter().all(hides)) {
            m.put(&f);
        }
    }
    backs.all.iter().for_each(|f| m.put(f));
}

/// What a wall right behind the glass doesn't hide. The dashboard goes on up to the glass, and the ends of its edges would be
/// thin lines on the wall. What the wall ends under stays: that covers its upper edge.
fn behind(from: Vec<Facet>, walls: &[(Vec3, Vec3)], panes: &Panes) -> Vec<Facet> {
    let foot = panes.belt.min(DECK) - 0.03;
    let first: Vec<_> = walls.iter().filter(|(low, high)| low.y < foot && high.y > foot + 0.01 && high.z < panes.ahead(high.y) + 0.0035).collect();
    let mut left = Vec::with_capacity(from.len());
    for f in from {
        let (low, high) = f.at.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let over = || first.iter().filter(|(a, b)| a.x < high.x && b.x > low.x);
        let hidden = over().all(|(a, b)| a.y < low.y && b.y > high.y + 0.003);
        let Some((a, b)) = over().max_by(|a, b| a.0.z.total_cmp(&b.0.z)).filter(|_| hidden) else {
            left.push(f);
            continue;
        };
        // The wall leans with the glass down to its foot, and stands straight below that. A little further back than the wall,
        // or their ends would shimmer through it.
        let lean = (b.z - a.z) / (b.y - foot);
        let steep = v(0.0, -lean, 1.0).length();
        let mut within = Vec::new();
        f.cut(v(0.0, -lean, 1.0) / steep, (a.z - lean * foot + 0.0015) / steep, &mut within, &mut Vec::new());
        within.iter().for_each(|f| f.cut(Vec3::Z, a.z + 0.0015, &mut left, &mut Vec::new()));
    }
    left
}

/// Finds those within a centimeter of a place without going through all of them, which took longer than several frames.
struct Near {
    all: Vec<Facet>,
    cells: HashMap<(i32, i32), Vec<usize>>,
}

impl Near {
    fn cell(p: Vec3) -> (i32, i32) {
        ((p.x / 0.03).floor() as i32, (p.y / 0.03).floor() as i32)
    }

    fn new(all: Vec<Facet>) -> Self {
        let mut cells: HashMap<_, Vec<_>> = HashMap::new();
        for (i, f) in all.iter().enumerate() {
            let [a, b, c] = f.at;
            let (from, to) = (Self::cell(a.min(b).min(c) - 0.01), Self::cell(a.max(b).max(c) + 0.01));
            for x in from.0..=to.0 {
                (from.1..=to.1).for_each(|y| cells.entry((x, y)).or_default().push(i));
            }
        }
        Self { all, cells }
    }

    fn at(&self, p: Vec3) -> impl Iterator<Item = &Facet> {
        self.cells.get(&Self::cell(p)).into_iter().flatten().map(|i| &self.all[*i])
    }
}

/// Walls wherever the dashboard gets higher on the way from the windshield to the driver, and at its ends, or one would
/// look in behind the gauges and under the shelf. It is looked at from above in squares for that. Where those in front are.
fn fronts(m: &mut Shape, all: &[Facet], middle: f32, panes: &Panes, color: Rgb) -> Vec<(Vec3, Vec3)> {
    const STEP: f32 = 0.02;
    // Finer across, for the round shoulders of a hood.
    const FINE: f32 = 0.01;
    const DEEP: f32 = -1.0;
    // Not behind what only stands on it.
    let wide = |f: &&Facet| (f.at[1] - f.at[0]).cross(f.at[2] - f.at[0]).length() > 0.0012;
    let (low, high) = all.iter().filter(wide).flat_map(|f| f.at).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
    let (across, along) = (((high.x - low.x) / FINE).ceil() as usize, ((high.z - low.z) / STEP).ceil() as usize);
    let mut heights = vec![(DEEP, 0.0); across * along];
    for f in all.iter().filter(wide) {
        let (a, b) = (f.at[0].min(f.at[1]).min(f.at[2]) - low, f.at[0].max(f.at[1]).max(f.at[2]) - low);
        for x in (a.x / FINE) as usize..((b.x / FINE) as usize + 1).min(across) {
            for z in (a.z / STEP) as usize..((b.z / STEP) as usize + 1).min(along) {
                let at = low + v((x as f32 + 0.5) * FINE, 0.0, (z as f32 + 0.5) * STEP);
                if let Some(up) = f.over(at) {
                    let (way, there) = (f.way(), &mut heights[z * across + x]);
                    let high = at.y + up - 0.002;
                    // What reaches far through the glass is cut off there, and would get a wall of its own before the others.
                    if high > there.0 && at.z > panes.ahead(high) - 0.03 {
                        *there = (high, (-way.z / way.y).abs() * STEP);
                    }
                }
            }
        }
    }
    let mut walls = Vec::new();
    // Behind the glass at every height, and down to the metal in one piece with what is above it.
    let foot = panes.belt.min(DECK) - 0.03;
    for z in 0..along {
        // Where it only slopes there is nothing to close.
        let step = |x: usize| {
            let ((from, a), (to, b)) = (if z == 0 { (DEEP, 0.0) } else { heights[(z - 1) * across + x] }, heights[z * across + x]);
            if to - from < 0.012 + a.max(b) { (to, to) } else { (from, to) }
        };
        let mut x = 0;
        while x < across {
            let (from, to) = step(x);
            let first = x;
            x += 1;
            if to - from < 0.012 {
                continue;
            }
            while x < across && (step(x).0 - from).abs() < 0.003 && (step(x).1 - to).abs() < 0.003 {
                x += 1;
            }
            let (left, right) = (low.x + first as f32 * FINE, low.x + x as f32 * FINE);
            let at = |y: f32| (low.z + (z as f32 + 0.5) * STEP).max(panes.ahead(y) + 0.002);
            walls.push((v(left, from, at(from.max(foot))), v(right, to, at(to))));
            let mut wall = |a: f32, b: f32, (za, zb): (f32, f32)| {
                m.quad(v(right, a, za), v(left, a, za), v(left, b, zb), v(right, b, zb), color);
            };
            if from < foot && foot < to {
                wall(from, foot, (at(foot), at(foot)));
                wall(foot, to, (at(foot), at(to)));
            } else {
                wall(from, to, (at(from.max(foot)), at(to)));
            }
        }
    }
    if !panes.has_ends() {
        return walls;
    }
    // The ends, and the corners between them and the front.
    let bottom = foot - 0.25;
    let edge = panes.wide(DECK) - 0.012;
    for side in [-1.0, 1.0] {
        let height = |z: usize| {
            let x = ((middle + side * edge - low.x) / FINE).clamp(0.0, across as f32 - 1.0) as usize;
            heights[z.min(along - 1) * across + x].0
        };
        let end = |y: f32, z: f32| v(middle + side * (panes.wide(y) - 0.0005), y, z);
        let mut wall = |p: [Vec3; 4]| {
            if side < 0.0 { m.quad(p[0], p[1], p[2], p[3], color) } else { m.quad(p[1], p[0], p[3], p[2], color) };
        };
        for z in 0..along {
            let (y, from, to) = (height(z), low.z + z as f32 * STEP, low.z + (z + 1) as f32 * STEP);
            if y > bottom {
                wall([end(bottom, from), end(bottom, to), end(y, to), end(y, from)]);
            }
        }
        if panes.round > 0.0 {
            let c = panes.round + 0.0007;
            let y = height(((panes.ahead(DECK) + c - low.z).max(0.0) / STEP) as usize);
            let (front, back) = (|y: f32| end(y, panes.ahead(y)) - Vec3::X * side * c, |y: f32| end(y, panes.ahead(y) + c));
            if y > bottom {
                wall([front(bottom), back(bottom), back(y), front(y)]);
            }
        }
    }
    walls
}

/// What hangs from the edge of the hood and of the shoulders down to the dashboard, or one could look under the metal and see
/// the road. The body has a hole for the cabin: half its width, its front and its back.
pub fn cowl(m: &mut Shape, cabin: Cabin, body: &Shape, (wide, ahead, behind): (f32, f32, f32), (eye, front): (Vec3, f32)) {
    const STEPS: i32 = 16;
    let color = shade(look(cabin).shell, 0.62);
    let deck = eye.y + DECK - 0.012;
    let metal: Vec<_> = body.faces().filter(|f| f.way().y > 0.6).collect();
    // The lowest there is right above the dashboard: wipers, vents and mirrors are on top of it.
    let edge = |x: f32, deck: f32, z: f32| {
        let at = v(x, deck, z);
        let up = metal.iter().filter_map(|f| f.over(at)).filter(|up| *up > 0.0).fold(f32::MAX, f32::min);
        at + Vec3::Y * if up < 0.14 { up } else { 0.0 } - eye
    };
    let down = |p: Vec3| p.with_y(DECK - 0.10);
    m.indoors();
    let across: Vec<Vec3> = (0..=STEPS).map(|i| edge(wide * (2.0 * i as f32 / STEPS as f32 - 1.0), deck, ahead - 0.004)).collect();
    for p in across.windows(2) {
        m.quad(down(p[0]), down(p[1]), p[1], p[0], color);
    }
    // From there back, past the doors, whose own edge is lower than the shoulder.
    let door = eye.y + SILL - 0.012;
    let color = shade(look(cabin).shell, 0.85);
    for side in [-1.0, 1.0] {
        let mut along: Vec<Vec3> = (0..=2 * STEPS).map(|i| edge(side * (wide + 0.004), door, ahead + (behind - ahead) * i as f32 / (2 * STEPS) as f32)).collect();
        // The foot of a mirror isn't the shoulder, which rises only slowly.
        for i in 1..along.len() {
            along[i].y = along[i].y.min(along[i - 1].y + (along[i].z - along[i - 1].z) * 0.12 + 0.001);
        }
        for p in along.windows(2) {
            if side < 0.0 { m.quad(down(p[1]), down(p[0]), p[0], p[1], color) } else { m.quad(down(p[0]), down(p[1]), p[1], p[0], color) };
        }
    }
    // The dashboard may end before the hood begins.
    let (from, to) = (front, ahead - eye.z - 0.004);
    if to < from {
        let y = DECK - 0.012;
        let (l, r) = (-wide - eye.x, wide - eye.x);
        m.quad(v(l, y, from + 0.02), v(r, y, from + 0.02), v(r, y, to), v(l, y, to), color);
    }
}

/// A round tube that points at the driver.
fn barrel(m: &mut Shape, at: Vec3, r: f32, long: f32, color: Rgb) {
    let mut it = Shape::new();
    it.indoors().lathe(Vec3::ZERO, &[(r * 0.9, 0.0), (r, long * 0.3), (r, long), (r * 0.93, long + 0.004), (r * 0.92, long)], 26, |_| color);
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
}

/// A dial to read at a glance: a deep rim, long marks and short ones, and a band where it gets serious.
fn dial(m: &mut Shape, gauge: Gauge, it: &Look, says: &str) {
    let (at, size) = (gauge.at, gauge.size);
    let square = it.family == Family::Office;
    if square {
        let half = Vec2::new(0.082, 0.066) * size;
        recess(m, at + Vec3::Z * 0.0078, (half, 0.024 * size), (0.0055, 0.0107), it.rim, it.face);
        m.glowing();
        plate(m, at + Vec3::Z * 0.0096, (half - 0.0058, 0.020 * size), 0.0008, 0.0001, it.face);
    } else {
        let r = |x: f32| x * size;
        turned(m, at, &[(r(0.0755), 0.0), (r(0.0755), 0.014), (r(0.0730), 0.0205), (r(0.0690), 0.0205), (r(0.0665), 0.009)], 30, |i| match i {
            1 => shade(it.rim, 1.12),
            3 => shade(it.rim, 0.55),
            _ => it.rim,
        });
        m.glowing();
        round(m, at + Vec3::Z * 0.0095, r(0.0672), it.face);
    }
    let face = at + Vec3::Z * 0.0110;
    let revs = at.x < gauges_middle(it.family);
    // The first and the last would leave a square one below.
    let far = if square { 0.055 } else { 0.0625 } * size;
    let from_x = |share: f32| gauge_angle(share) + FRAC_PI_2;
    if !square {
        arc(m, face, (far - 0.0018 * size, far), (from_x(if revs { 0.80 } else { 1.0 }), from_x(0.0)), 26, it.marks);
        if revs {
            arc(m, face, (far - 0.0065 * size, far), (from_x(1.0), from_x(0.815)), 7, it.hot);
        }
    }
    for i in 0..17 {
        let (share, long) = (i as f32 / 16.0, i % 4 == 0);
        if square && !long && i % 2 == 1 {
            continue;
        }
        let hot = revs && share > 0.80;
        let (wide, high) = if long { (0.0072, 0.0150) } else if i % 2 == 0 { (0.0050, 0.0105) } else { (0.0034, 0.0070) };
        let mut mark = Shape::new();
        let (w, low) = (wide * size / 2.0, far - high * size);
        mark.glowing().quad(v(-w, low, 0.0005), v(w, low, 0.0005), v(w, far, 0.0005), v(-w, far, 0.0005), if hot { it.hot } else { it.marks });
        m.add(&mark, Transform::from_translation(face + Vec3::Z * 0.0005).with_rotation(Quat::from_rotation_z(gauge_angle(share))));
    }
    write(m, it.font, says, face + v(0.0, -0.0375 * size, 0.0008), 0.0215 * size, 0.050 * size, it.marks);
    // Over the needle, which `scene` turns.
    m.indoors();
    turned(m, at + Vec3::Z * 0.0192, &[(0.0125 * size, 0.0), (0.0118 * size, 0.0035), (0.0, 0.0052)], 14, |i| if i == 0 { shade(it.needle, 0.62) } else { it.needle });
}

/// Revs are to the left of this.
fn gauges_middle(family: Family) -> f32 {
    if family == Family::Cab { -0.08 } else { 0.0 }
}

/// One for what only the mechanic looks at. Its needle never moves, which is good news.
fn small_dial(m: &mut Shape, at: Vec3, r: f32, it: &Look, share: f32) {
    turned(m, at, &[(r, 0.0), (r, 0.008), (r * 0.95, 0.012), (r * 0.87, 0.012), (r * 0.84, 0.005)], 22, |i| if i == 3 { shade(it.rim, 0.55) } else { it.rim });
    m.glowing();
    round(m, at + Vec3::Z * 0.0055, r * 0.85, it.face);
    for i in 0..5 {
        let mut mark = Shape::new();
        mark.glowing().cube(Vec3::Y * r * 0.70, v(0.005, 0.007, 0.001), if i == 0 { it.hot } else { it.marks });
        m.add(&mark, Transform::from_translation(at + Vec3::Z * 0.009).with_rotation(Quat::from_rotation_z(gauge_angle(i as f32 / 4.0))));
    }
    let mut needle = Shape::new();
    needle.glowing().cube(Vec3::Y * r * 0.28, v(0.005, r * 0.75, 0.001), it.needle);
    m.add(&needle, Transform::from_translation(at + Vec3::Z * 0.011).with_rotation(Quat::from_rotation_z(gauge_angle(share))));
    m.indoors();
}

/// Paper on a board, with a few lines that somebody wrote.
fn paper(size: Vec2, board: Rgb, lines: i32) -> Shape {
    let mut m = Shape::new();
    m.indoors();
    m.cube(Vec3::ZERO, size.extend(0.008), board);
    m.cube(v(0.0, -0.004, 0.005), v(size.x - 0.010, size.y - 0.016, 0.003), CREAM);
    for i in 0..lines {
        let y = size.y * 0.18 - i as f32 * size.y * 0.18;
        m.cube(v(-0.004, y, 0.0072), v(size.x * [0.62, 0.5, 0.58][i as usize % 3], 0.005, 0.001), 0x6E6A86);
    }
    m.cube(v(0.0, size.y / 2.0, 0.006), v(size.x * 0.36, 0.014, 0.012), BRASS);
    m
}

/// The one thing in here that nobody ordered with the car.
fn keepsake(m: &mut Shape, cabin: Cabin, paint: Rgb) {
    let kind = match cabin.make {
        // Something else is what one remembers of these.
        Make::Wagon | Make::Limousine | Make::Stunt | Make::Crew | Make::Cases | Make::Lowrider(_) => return,
        _ => cabin.kind,
    };
    let mut it = Shape::new();
    it.indoors();
    let (at, lean) = match kind {
        CarKind::Coupe => {
            // The card of a round that went well until the last hole.
            it = paper(Vec2::new(0.078, 0.100), paint, 3);
            it.rod(v(-0.048, -0.040, 0.010), v(-0.030, 0.034, 0.012), 0.005, 6, AMBER);
            (v(0.440, -0.200, -0.69), -0.14)
        }
        CarKind::Muscle => {
            // Nine point eight. It has been hanging there for a while.
            let slip = 0xEAD9B4;
            let rows: Vec<Vec<Vec3>> = [(-0.054, 0.016), (-0.046, 0.007), (-0.032, 0.002), (0.054, 0.0)].map(|(y, z)| vec![v(-0.026, y, z), v(0.026, y, z)]).to_vec();
            it.skin(&rows, |i, _| Some(shade(slip, [1.08, 1.04, 1.0][i])));
            for (y, long) in [(0.040, 0.030), (0.022, 0.020), (0.010, 0.034), (-0.002, 0.026), (-0.014, 0.034)] {
                let (l, r) = (-0.018, long - 0.018);
                it.quad(v(l, y - 0.0021, 0.0032), v(r, y - 0.0021, 0.0032), v(r, y + 0.0021, 0.0032), v(l, y + 0.0021, 0.0032), if y == 0.022 { RUST } else { 0x8A86A0 });
            }
            (v(0.434, -0.202, -0.69), 0.10)
        }
        CarKind::Dogleg => {
            // Every bend of the mountain, marked by hand.
            for (i, x) in [-0.036, 0.0, 0.036].into_iter().enumerate() {
                it.cube(v(x, 0.0, (i % 2) as f32 * 0.004), v(0.036, 0.098, 0.003), if i % 2 == 0 { CREAM } else { 0xE9D9B8 });
            }
            let bends = [(-0.042, -0.036), (0.034, -0.026), (-0.034, -0.004), (0.036, 0.012), (-0.030, 0.034)];
            for pair in bends.windows(2) {
                it.rod(v(pair[0].0, pair[0].1, 0.008), v(pair[1].0, pair[1].1, 0.008), 0.0035, 4, 0x4F7F62);
            }
            (v(0.459, -0.204, -0.69), -0.10)
        }
        CarKind::Police => {
            // The microphone, on its hook.
            it.block((-0.046, 0.046), (0.024, -0.012, 0.012), (0.030, -0.012, 0.012), 0x4A5478);
            for i in 0..3 {
                it.cube(v(0.0, 0.012 + i as f32 * 0.012, 0.013), v(0.036, 0.005, 0.003), INK);
            }
            it.cube(v(0.0, -0.022, 0.014), v(0.026, 0.020, 0.006), AMBER);
            it.rod(v(0.0, -0.046, 0.0), v(0.012, -0.085, 0.0), 0.006, 6, INK);
            (v(0.436, -0.186, -0.69), 0.06)
        }
        CarKind::Taxi => {
            // Down when somebody pays.
            it.rod(v(-0.026, -0.070, 0.0), v(-0.026, 0.020, 0.0), 0.006, 7, CHROME);
            plate(&mut it, v(0.008, 0.020, 0.0), (Vec2::new(0.043, 0.018), 0.005), 0.007, 0.002, paint);
            raised(&mut it, Face::Road, "HIRED", v(0.008, 0.020, 0.007), (0.032, 0.074), paint);
            (v(0.440, -0.170, -0.70), 0.0)
        }
        CarKind::Sedan => {
            // Smells of a forest that nobody has been to.
            it.cube(v(0.0, -0.052, 0.0), v(0.012, 0.024, 0.006), WOOD);
            for i in 0..3 {
                let (y, w) = (-0.042 + i as f32 * 0.028, 0.036 - i as f32 * 0.008);
                let z = 0.004 + i as f32 * 0.002;
                let q = [v(-w, y, z), v(w, y, z), v(0.0, y + 0.044, z)];
                it.tri(q[0], q[1], q[2], [0x3F8A5C, 0x4F9A5C, 0x6DB36A][i]);
            }
            it.cube(v(0.0, -0.066, 0.0), v(0.040, 0.014, 0.020), CHROME);
            (v(0.440, -0.186, -0.70), 0.0)
        }
        CarKind::Bus => {
            // Exact change only.
            it.cube(v(0.0, -0.042, 0.0), v(0.140, 0.024, 0.050), CHROME);
            for (i, high) in [0.070, 0.086, 0.062].into_iter().enumerate() {
                it.lathe(v(-0.042 + i as f32 * 0.042, -0.030, 0.0), &[(0.016, 0.0), (0.016, high), (0.011, high + 0.003), (0.0, high + 0.003)], 10, |_| BRASS);
            }
            (v(0.400, -0.190, -0.72), 0.0)
        }
        CarKind::Pickup => {
            // What the day off left in the pockets. A tray in the top of the dashboard is where it goes.
            let mut tray = Shape::new();
            tray.indoors();
            recess(&mut tray, Vec3::ZERO, (Vec2::new(0.082, 0.036), 0.012), (0.005, 0.0085), 0x6A4E3E, 0x2A1F1B);
            it.add(&tray, Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
            it.sphere(v(-0.040, 0.0225, 0.002), Vec3::splat(0.0215), (8, 14), |_, _| 0xFFFBF0);
            for (from, way, color) in [(v(-0.002, 0.0075, 0.018), 0.06f32, 0xD9A066), (v(0.064, 0.0075, -0.017), PI + 0.10, CREAM)] {
                let mut tee = Shape::new();
                tee.indoors().lathe(Vec3::ZERO, &[(0.0, 0.0), (0.0028, 0.010), (0.0028, 0.040), (0.0060, 0.050), (0.0060, 0.053), (0.0, 0.051)], 8, |_| color);
                it.add(&tee, Transform::from_translation(from).with_rotation(Quat::from_rotation_y(way) * Quat::from_rotation_z(-FRAC_PI_2)));
            }
            (v(0.418, DECK + 0.0015, -0.735), 0.0)
        }
        CarKind::Van => {
            // Lies on the dashboard, where it slides about.
            it.add(&paper(Vec2::new(0.104, 0.112), WOOD, 4), Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2) * Quat::from_rotation_z(-0.10)));
            (v(0.402, DECK + 0.0055, -0.738), 0.0)
        }
        CarKind::Truck => {
            // Pull to stay.
            it.rod(v(0.0, -0.004, -0.018), v(0.0, -0.004, 0.002), 0.017, 18, CHROME);
            it.rod(v(0.0, -0.004, 0.0), v(0.0, -0.004, 0.024), 0.008, 7, CHROME);
            let edge: Vec<Vec3> = (0..8).map(|i| {
                let a = (i as f32 + 0.5) * TAU / 8.0;
                v(a.cos() * 0.027, a.sin() * 0.027 - 0.004, 0.034)
            }).collect();
            for i in 0..8 {
                let (a, b) = (edge[i], edge[(i + 1) % 8]);
                it.tri(v(0.0, -0.004, 0.034), a, b, AMBER).quad(a - Vec3::Z * 0.012, b - Vec3::Z * 0.012, b, a, shade(AMBER, 0.8));
            }
            raised(&mut it, Face::Road, "PULL", v(0.0, -0.004, 0.034), (0.026, 0.044), AMBER);
            (v(0.365, -0.208, -0.72), 0.0)
        }
        CarKind::GolfCart => {
            // Two balls more than one should need.
            it.cube(v(0.0, -0.022, 0.0), v(0.230, 0.020, 0.080), shade(paint, 0.7));
            for x in [-0.082, -0.030] {
                it.sphere(v(x, 0.008, 0.0), Vec3::splat(0.022), (7, 11), |_, _| 0xFFFBF0);
            }
            for (i, color) in [AMBER, ICE, 0xC98B5A].into_iter().enumerate() {
                it.lathe(v(0.026 + i as f32 * 0.032, -0.012, 0.0), &[(0.0034, 0.0), (0.0034, 0.036), (0.0078, 0.046), (0.0, 0.044)], 9, |_| color);
            }
            (v(0.370, DECK + 0.030, -0.76), 0.0)
        }
        CarKind::IceCream => {
            // For the driver, on hot days.
            it.cube(v(-0.020, -0.024, 0.0), v(0.140, 0.010, 0.060), CHROME);
            for (x, scoop) in [(-0.052, 0xF2B8A0), (0.012, 0xB8E0C8)] {
                it.lathe(v(x, -0.022, 0.0), &[(0.004, 0.0), (0.024, 0.056), (0.0, 0.056)], 11, |_| 0xD9964A);
                it.sphere(v(x, 0.044, 0.0), Vec3::splat(0.025), (7, 11), |_, _| scoop);
            }
            (v(0.360, DECK + 0.030, -0.75), 0.0)
        }
        CarKind::Albatross => {
            // Once, with the wind.
            raised(&mut it, Face::Stencil, "300+", -Vec3::Z * 0.0035, (0.050, 0.086), 0xCFC9D8);
            (v(0.268, -0.228, FRONT + 0.004), 0.0)
        }
        CarKind::Bogetta => {
            // It was stopped when the road was empty, sixty years ago.
            barrel(&mut it, Vec3::ZERO, 0.036, 0.012, BRASS);
            it.glowing().disc(v(0.0, 0.0, 0.0115), 0.032, CREAM);
            it.cube(v(0.0, 0.010, 0.013), v(0.004, 0.026, 0.001), DARK);
            it.indoors();
            it.rod(v(0.0, 0.034, 0.006), v(0.0, 0.048, 0.006), 0.006, 7, BRASS);
            (v(0.224, -0.224, FRONT + 0.002), -PI * 0.06)
        }
        _ => return,
    };
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_z(lean)));
}
