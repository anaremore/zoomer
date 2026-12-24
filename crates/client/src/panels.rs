//! The instrument panels, as their drivers see them. Six kinds of them for all cars, and in each car its own colors and
//! one thing that somebody left there.
//!
//! Everything is measured from the driver's eyes. Nothing may be higher than `CEILING`, or it hides the road, and
//! what is lower than -0.29 there is out of the picture. Only the two needles move; `scene` turns them.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::CarKind;

use crate::{
    art::{Rgb, Shape},
    bodywork::{Frame, outline},
    garage::gauge_angle,
    scene::{CHROME, DARK},
    signs::{Face, write},
};

const CEILING: f32 = -0.095;
/// Where the faces of all dials and boxes are.
const FRONT: f32 = -0.70;
/// The top of the dashboard.
const DECK: f32 = -0.25;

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
}

fn look(kind: CarKind) -> Look {
    use Family::*;
    let dark = |family, shell, face, hot, says| Look { family, shell, face, marks: CREAM, hot, needle: AMBER, rim: CHROME, font: Face::Kanit, says };
    let light = |family, shell, face, hot, rim, font, says| Look { family, shell, face, marks: 0x3A2E50, hot, needle: 0x2A2140, rim, font, says };
    match kind {
        CarKind::Muscle => dark(Twin, 0x25273D, 0x181A2E, AMBER, ["REV", "SPEED"]),
        CarKind::Dogleg => Look { needle: LIME, ..dark(Twin, 0x242238, 0x161524, LIME, ["REV", "DRIFT"]) },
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

/// Revs, then speed.
pub fn gauges(kind: CarKind) -> [Gauge; 2] {
    let it = look(kind);
    let [a, b] = match it.family {
        Family::Twin => [(-0.105, -0.182, 1.0), (0.105, -0.182, 1.0)],
        Family::Office => [(-0.102, -0.184, 0.90), (0.102, -0.184, 0.90)],
        Family::Cab => [(-0.160, -0.186, 0.86), (0.0, -0.182, 1.04)],
        Family::Counter => [(-0.094, -0.157, 0.76), (0.094, -0.157, 0.76)],
        Family::Boulevard => [(-0.108, -0.178, 0.84), (0.108, -0.178, 0.84)],
        Family::Cowl => [(-0.102, -0.176, 0.98), (0.102, -0.176, 0.98)],
    };
    [a, b].map(|(x, y, size)| Gauge { at: v(x, y, FRONT), size, needle: it.needle })
}

/// A free place on the dashboard for something that nods, behind the boxes and in nobody's way.
pub fn perch(kind: CarKind) -> Vec3 {
    match (kind, look(kind).family) {
        // Its mirror balls hang in front of the usual place.
        (CarKind::ShotCaller, _) => v(0.40, DECK, -1.00),
        // Its hood is as high as the dashboard.
        (CarKind::Muscle, _) => v(0.58, DECK + 0.012, -1.00),
        (_, Family::Cowl) => v(0.35, -0.205, -0.86),
        _ => v(0.58, DECK, -1.00),
    }
}

/// Darker or lighter than a color.
pub fn shade(color: Rgb, by: f32) -> Rgb {
    let part = |shift: u32| ((((color >> shift) & 255) as f32 * by).min(255.0) as u32) << shift;
    part(16) | part(8) | part(0)
}

/// What the inside is made of, what the middle of a door is covered with, and the seams in that.
pub fn covers(kind: CarKind, paint: Rgb) -> (Rgb, Rgb, Rgb) {
    let it = look(kind);
    let low = shade(it.shell, 0.72);
    let (cover, seam) = match it.family {
        Family::Twin | Family::Cab => (paint, low),
        Family::Office => (shade(it.shell, 1.7), low),
        Family::Counter | Family::Boulevard => (CREAM, shade(CREAM, 0.84)),
        Family::Cowl => (0xB9764A, 0x8F5836),
    };
    (it.shell, cover, seam)
}

/// The doors from inside, and the posts of the windshield. `up` is where the roof is, if there is one.
pub fn doors(m: &mut Shape, kind: CarKind, paint: Rgb, (middle, w): (f32, f32), up: Option<f32>) {
    let it = look(kind);
    let (shell, cover, seam) = covers(kind, paint);
    let (low, top) = (shade(shell, 0.72), shade(shell, 1.28));
    // Inside the edge of the body, which would show through.
    let w = crate::garage::hollow(kind).map_or(w, |h| w.min(h.0 + 0.045));
    m.indoors();
    for side in [-1.0f32, 1.0] {
        let x = middle + side * w;
        // Something on the door: how far it sticks out, from where to where up and along, and its color.
        let face = x - side * 0.05;
        let on = |m: &mut Shape, out: f32, y: (f32, f32), z: (f32, f32), color: Rgb| {
            m.cube(v(face - side * (out / 2.0 - 0.01), (y.0 + y.1) / 2.0, (z.0 + z.1) / 2.0), v(out + 0.02, y.1 - y.0, z.1 - z.0), color);
        };
        m.block_at(x, (-0.95, -0.255), (0.05, -1.05, 0.80), (0.05, -1.05, 0.80), shell);
        on(m, 0.012, (-0.93, -0.62), (-0.60, 0.78), low);
        on(m, 0.022, (-0.275, -0.235), (-0.655, 0.80), top);
        on(m, 0.010, (-0.465, -0.315), (-0.585, 0.75), cover);
        match it.family {
            // Stitched, as on a good sofa.
            Family::Boulevard | Family::Cowl => {
                for i in 0..12 {
                    let z = -0.53 + i as f32 * 0.105;
                    on(m, 0.016, (-0.455, -0.325), (z - 0.006, z + 0.006), seam);
                }
            }
            Family::Counter => on(m, 0.014, (-0.405, -0.375), (-0.585, 0.75), paint),
            _ => on(m, 0.015, (-0.472, -0.458), (-0.60, 0.76), if it.family == Family::Twin { it.hot } else { it.rim }),
        }
        // To pull it shut, and to open it again.
        on(m, 0.066, (-0.545, -0.505), (-0.44, 0.10), top);
        on(m, 0.012, (-0.392, -0.340), (-0.555, -0.455), INK);
        on(m, 0.026, (-0.372, -0.358), (-0.545, -0.475), it.rim);
        let round = |m: &mut Shape, out: f32, y: f32, z: f32, r: f32, color: Rgb| {
            m.rod(v(face, y, z), v(face - side * out, y, z), r, 12, color);
        };
        if matches!(it.family, Family::Twin | Family::Boulevard) {
            round(m, 0.018, -0.735, -0.48, 0.088, it.rim);
            round(m, 0.024, -0.735, -0.48, 0.076, INK);
            round(m, 0.032, -0.735, -0.48, 0.026, cover);
        } else {
            // No button does this here.
            round(m, 0.030, -0.625, -0.40, 0.026, it.rim);
            m.rod(v(face - side * 0.034, -0.625, -0.40), v(face - side * 0.034, -0.575, -0.30), 0.009, 5, it.rim);
            round(m, 0.062, -0.575, -0.30, 0.014, INK);
        }
        // Posts that lean back to the roof, with an edge where the lining ends.
        let post = shade(shell, 1.1);
        let Some(up) = up else { continue };
        m.block_at(x * 0.99, (-0.25, up), (0.045, -1.05, -0.95), (0.04, -0.48, -0.40), post);
    }
}

/// The dashboard from door to door, with everything on it. `middle` is where the middle of the car is, `w` half as
/// wide as it is, and `front` where it ends.
pub fn build(m: &mut Shape, kind: CarKind, paint: Rgb, (middle, w, front): (f32, f32, f32)) {
    let it = look(kind);
    let (shell, top) = (it.shell, shade(it.shell, 1.28));
    m.indoors();
    m.block_at(middle, (-0.62, -0.27), (w, -1.02, -0.70), (w, -1.06, -0.66), shade(shell, 0.72));
    // Lower than the hood where one can see both.
    let deck = if it.family == Family::Cowl { DECK - 0.008 } else { DECK };
    // The hood of a small one ends just in front of the dials.
    let front = front.min(-0.72);
    m.block_at(middle, (-0.27, deck), (w, front, -0.65), (w, front, -0.67), top);
    trim(m, kind, paint, (middle, w));
    let [revs, speed] = gauges(kind);
    match it.family {
        Family::Twin => {
            for x in [-0.105, 0.105] {
                m.block_at(x, (-0.26, -0.112), (0.100, -0.94, FRONT), (0.092, -0.92, FRONT), shell);
                m.block_at(x, (-0.112, CEILING), (0.096, -0.92, FRONT + 0.018), (0.070, -0.90, FRONT + 0.010), top);
            }
            m.cube(v(0.0, -0.215, -0.806), v(0.05, 0.09, 0.2), shade(shell, 0.72));
            m.glowing();
            for i in 0..4 {
                m.cube(v(0.0, -0.236 + i as f32 * 0.017, FRONT + 0.002), v(0.020, 0.009, 0.004), if i < 2 { paint } else { it.hot });
            }
            m.indoors();
            pod(m, 0.312, 0.166, shell);
            for x in [0.273, 0.351] {
                m.cube(v(x, -0.196, FRONT + 0.003), v(0.066, 0.056, 0.006), INK);
                for i in 0..2 {
                    m.cube(v(x, -0.206 + i as f32 * 0.020, FRONT + 0.008), v(0.060, 0.008, 0.008), shade(shell, 1.9));
                }
            }
            let sign = match kind {
                CarKind::Muscle => "V8",
                CarKind::Dogleg => "HOLE 18",
                _ => "PAR 4",
            };
            readout(m, v(0.312, -0.241, FRONT + 0.002), v(0.10, 0.020, 0.004), sign, it.hot);
        }
        Family::Office => {
            m.block((-0.26, -0.120), (0.222, -0.94, FRONT), (0.214, -0.92, FRONT), shell);
            m.block((-0.120, -0.105), (0.218, -0.92, FRONT + 0.016), (0.196, -0.90, FRONT + 0.008), top);
            m.cube(v(0.0, -0.186, FRONT + 0.001), v(0.40, 0.126, 0.004), shade(shell, 0.45));
            m.glowing();
            m.cube(v(0.0, -0.160, FRONT + 0.004), v(0.026, 0.022, 0.004), [0x4FA8F0, 0x4FB878][usize::from(kind != CarKind::Police)]);
            m.cube(v(0.0, -0.188, FRONT + 0.004), v(0.026, 0.022, 0.004), AMBER);
            m.cube(v(0.0, -0.216, FRONT + 0.004), v(0.026, 0.022, 0.004), shade(shell, 0.8));
            m.indoors();
            pod(m, 0.312, 0.166, shell);
            let (sign, lit) = match kind {
                CarKind::Police => ("LOCK 199", ICE),
                CarKind::Taxi => ("$ 18.00", AMBER),
                _ => ("FM 104", 0xFFD890),
            };
            readout(m, v(0.312, -0.187, FRONT + 0.003), v(0.142, 0.042, 0.006), sign, lit);
            let keys = if kind == CarKind::Police { [0x4FA8F0, AMBER, CREAM] } else { [AMBER, CREAM, 0xC98B5A] };
            for (i, key) in keys.into_iter().enumerate() {
                m.cube(v(0.264 + i as f32 * 0.048, -0.234, FRONT + 0.005), v(0.036, 0.026, 0.012), key);
            }
        }
        Family::Cab => {
            m.block_at(0.025, (-0.26, -0.112), (0.275, -0.96, FRONT), (0.262, -0.94, FRONT), shell);
            m.block_at(0.025, (-0.112, -0.097), (0.268, -0.94, FRONT + 0.018), (0.244, -0.92, FRONT + 0.008), top);
            for (i, (x, y)) in [(0.125, -0.150), (0.195, -0.150), (0.160, -0.215)].into_iter().enumerate() {
                let at = v(x, y, FRONT);
                small_dial(m, at, 0.031, &it, [0.7, 0.45, 0.25][i]);
            }
            for i in 0..4 {
                m.cube(v(0.258, -0.142 - i as f32 * 0.028, FRONT + 0.005), v(0.036, 0.020, 0.012), [AMBER, CREAM, paint, RUST][i]);
            }
        }
        Family::Counter => {
            m.block((-0.26, -0.205), (0.12, -0.82, -0.72), (0.12, -0.82, -0.72), shell);
            slab(m, v(0.0, -0.157, FRONT - 0.13), (Vec2::new(0.200, 0.062), 0.050), 0.13, shade(paint, 0.9));
            slab(m, v(0.0, -0.157, FRONT - 0.004), (Vec2::new(0.186, 0.050), 0.042), 0.006, CREAM);
            slab(m, v(0.0, -0.157, FRONT), (Vec2::new(0.021, 0.040), 0.010), 0.006, it.face);
            m.glowing();
            let letters = if kind == CarKind::GolfCart { ["F", "N", "R"] } else { ["1", "2", "3"] };
            for (i, text) in letters.into_iter().enumerate() {
                write(m, Face::Deco, text, v(0.0, -0.131 - i as f32 * 0.026, FRONT + 0.0085), 0.022, 0.034, if i == 0 { AMBER } else { CREAM });
            }
            m.indoors();
        }
        Family::Boulevard => {
            m.block((-0.27, -0.225), (0.19, -0.88, -0.73), (0.19, -0.88, -0.73), shade(shell, 0.72));
            slab(m, v(0.0, -0.178, FRONT - 0.15), (Vec2::new(0.232, 0.067), 0.034), 0.148, shell);
            slab(m, v(0.0, -0.178, FRONT - 0.004), (Vec2::new(0.222, 0.058), 0.028), 0.005, it.rim);
            slab(m, v(0.0, -0.178, FRONT), (Vec2::new(0.212, 0.050), 0.022), 0.004, 0x1C2A2C);
            // A crest between them.
            m.glowing();
            let (a, b) = (v(0.0, -0.178, FRONT + 0.007), 0.022);
            let edge = [v(-b, 0.030, 0.0), v(-b, -0.012, 0.0), v(0.0, -0.036, 0.0), v(b, -0.012, 0.0), v(b, 0.030, 0.0), v(0.0, 0.036, 0.0)];
            for i in 0..6 {
                m.tri(a, a + edge[i], a + edge[(i + 1) % 6], it.rim);
            }
            write(m, Face::Cinema, if kind == CarKind::ShotCaller { "SC" } else { "SW" }, a + Vec3::Z * 0.001, 0.026, 0.036, DARK);
            m.indoors();
        }
        Family::Cowl => {
            // An arch from side to side, in the color of the car.
            let wide = w.min(0.46);
            let high = |x: f32| -0.255 + 0.118 * (x / wide * FRAC_PI_2).cos().max(0.0).powf(0.7);
            let steps = 16;
            for i in 0..steps {
                let x = |i: i32| -wide + 2.0 * wide * i as f32 / steps as f32;
                let (a, b) = (x(i), x(i + 1));
                m.quad(v(a, -0.27, FRONT), v(b, -0.27, FRONT), v(b, high(b), FRONT), v(a, high(a), FRONT), paint);
                m.quad(v(a, high(a), FRONT), v(b, high(b), FRONT), v(b, high(b) - 0.012, -0.96), v(a, high(a) - 0.012, -0.96), shade(paint, 1.12));
            }
            slab(m, v(0.0, -0.200, FRONT - 0.002), (Vec2::new(0.200, 0.052), 0.030), 0.005, shell);
            for gauge in [revs, speed] {
                barrel(m, gauge.at - Vec3::Z * 0.10, 0.074, 0.10, it.rim);
            }
            m.glowing().disc(v(0.0, -0.166, FRONT + 0.004), 0.010, it.hot).indoors();
            slab(m, v(0.0, -0.214, FRONT + 0.003), (Vec2::new(0.024, 0.026), 0.006), 0.004, CREAM);
            m.glowing();
            write(m, it.font, if kind == CarKind::Albatross { "-3" } else { "62" }, v(0.0, -0.214, FRONT + 0.0085), 0.032, 0.040, shell);
            m.indoors();
        }
    }
    for (gauge, says) in [revs, speed].into_iter().zip(it.says) {
        dial(m, gauge, &it, says);
    }
    keepsake(m, kind, paint);
    m.indoors();
}

/// The band under the edge, where the color of the car comes inside.
fn trim(m: &mut Shape, kind: CarKind, paint: Rgb, (middle, w): (f32, f32)) {
    let band = |m: &mut Shape, y: f32, high: f32, color: Rgb| {
        m.cube(v(middle, y, -0.652), v(w * 1.98, high, 0.014), color);
    };
    match kind {
        CarKind::Taxi => {
            band(m, -0.280, 0.018, INK);
            let count = (w / 0.03) as i32;
            for i in 0..count {
                m.cube(v(middle - w + (i as f32 + 0.5) * 0.06, -0.280, -0.644), v(0.030, 0.014, 0.004), paint);
            }
        }
        CarKind::ShotCaller => {
            band(m, -0.266, 0.010, BRASS);
            band(m, -0.283, 0.012, CREAM);
        }
        CarKind::Woodie => {
            band(m, -0.266, 0.010, 0xEBC68C);
            band(m, -0.283, 0.012, paint);
        }
        _ => band(m, -0.278, 0.018, paint),
    }
}

/// A plate with round corners and its back at `at`, that thick.
fn slab(m: &mut Shape, at: Vec3, frame: Frame, thick: f32, color: Rgb) {
    let edge = outline(frame);
    let front = at + Vec3::Z * thick;
    for i in 0..edge.len() {
        let (a, b) = (edge[i].extend(0.0), edge[(i + 1) % edge.len()].extend(0.0));
        m.tri(front, front + a, front + b, color);
        m.quad(at + a, at + b, front + b, front + a, shade(color, 0.86));
    }
}

/// A round tube that points at the driver.
fn barrel(m: &mut Shape, at: Vec3, r: f32, long: f32, color: Rgb) {
    let mut it = Shape::new();
    it.indoors().lathe(Vec3::ZERO, &[(r * 0.9, 0.0), (r, long * 0.3), (r, long), (r * 0.93, long + 0.004), (r * 0.92, long)], 26, |_| color);
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
}

fn dial(m: &mut Shape, gauge: Gauge, it: &Look, says: &str) {
    let (at, size) = (gauge.at, gauge.size);
    let square = it.family == Family::Office;
    if square {
        let frame = (Vec2::new(0.082, 0.066) * size, 0.024 * size);
        slab(m, at + Vec3::Z * 0.004, frame, 0.006, it.rim);
        m.glowing();
        slab(m, at + Vec3::Z * 0.0105, (frame.0 - 0.006, frame.1 - 0.004), 0.001, it.face);
    } else {
        barrel(m, at, 0.072 * size, 0.012, it.rim);
        m.glowing().disc(at + Vec3::Z * 0.0115, 0.067 * size, it.face);
    }
    let face = at + Vec3::Z * 0.0135;
    for i in 0..9 {
        let turn = Quat::from_rotation_z(gauge_angle(i as f32 / 8.0));
        let hot = at.x < 0.0 && i >= 7;
        // The first and the last would leave a square one below.
        let far = if square { 0.049 } else { 0.056 } * size;
        let mut mark = Shape::new();
        mark.glowing().cube(Vec3::Y * far, v(0.008, if i % 2 == 0 { 0.014 } else { 0.008 }, 0.001) * v(size, size, 1.0), if hot { it.hot } else { it.marks });
        m.add(&mark, Transform::from_translation(face).with_rotation(turn));
    }
    write(m, it.font, says, face - Vec3::Y * 0.034 * size, 0.020 * size, 0.056 * size, it.marks);
    m.indoors();
}

/// One for what only the mechanic looks at. Its needle never moves, which is good news.
fn small_dial(m: &mut Shape, at: Vec3, r: f32, it: &Look, share: f32) {
    barrel(m, at, r, 0.008, it.rim);
    m.glowing().disc(at + Vec3::Z * 0.0075, r * 0.9, it.face);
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

/// A box on the dashboard next to the dials.
fn pod(m: &mut Shape, x: f32, wide: f32, color: Rgb) {
    m.block_at(x, (-0.26, -0.158), (wide / 2.0, -0.82, FRONT), (wide / 2.0 - 0.004, -0.81, FRONT), color);
    m.block_at(x, (-0.158, -0.148), (wide / 2.0, -0.81, FRONT + 0.010), (wide / 2.0 - 0.012, -0.80, FRONT + 0.004), shade(color, 1.28));
}

/// Letters that glow in a dark window.
fn readout(m: &mut Shape, at: Vec3, size: Vec3, text: &str, color: Rgb) {
    m.glowing().cube(at, size, INK);
    write(m, Face::Road, text, at + Vec3::Z * (size.z / 2.0 + 0.001), size.y * 0.78, size.x * 0.86, color);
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
fn keepsake(m: &mut Shape, kind: CarKind, paint: Rgb) {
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
            it.cube(Vec3::ZERO, v(0.052, 0.108, 0.003), CREAM);
            it.glowing();
            write(&mut it, Face::Road, "9.8 s", v(0.0, 0.026, 0.003), 0.022, 0.044, DARK);
            it.indoors();
            for i in 0..3 {
                it.cube(v(0.0, 0.004 - i as f32 * 0.016, 0.002), v(0.034, 0.005, 0.001), 0x8A86A0);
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
            (v(0.452, -0.204, -0.69), -0.10)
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
            it.cube(v(0.008, 0.020, 0.004), v(0.086, 0.036, 0.008), paint);
            it.glowing();
            write(&mut it, Face::Road, "HIRED", v(0.008, 0.020, 0.009), 0.024, 0.072, DARK);
            it.indoors();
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
            it.cube(v(0.0, -0.042, 0.0), v(0.140, 0.024, 0.050), CREAM);
            for (i, high) in [0.070, 0.086, 0.062].into_iter().enumerate() {
                it.lathe(v(-0.042 + i as f32 * 0.042, -0.030, 0.0), &[(0.016, 0.0), (0.016, high), (0.011, high + 0.003), (0.0, high + 0.003)], 10, |_| BRASS);
            }
            it.glowing();
            write(&mut it, Face::Road, "ROUTE 18", v(0.0, -0.042, 0.026), 0.018, 0.12, DARK);
            it.indoors();
            (v(0.400, -0.190, -0.72), 0.0)
        }
        CarKind::Pickup => {
            it.lathe(v(0.0, -0.055, 0.0), &[(0.030, 0.0), (0.030, 0.082), (0.024, 0.090)], 14, |i| if i == 0 { 0x5C7F78 } else { CHROME });
            it.lathe(v(0.0, 0.035, 0.0), &[(0.025, 0.0), (0.025, 0.026), (0.0, 0.028)], 14, |_| CHROME);
            it.lathe(v(0.0, -0.030, 0.0), &[(0.031, 0.0), (0.036, 0.004), (0.036, 0.012), (0.031, 0.016)], 14, |_| BRASS);
            it.lathe(v(0.082, -0.055, 0.0), &[(0.022, 0.0), (0.026, 0.040), (0.021, 0.040), (0.0, 0.032)], 12, |i| if i < 2 { CREAM } else { 0x5C3F30 });
            (v(0.370, -0.198, -0.74), 0.0)
        }
        CarKind::Van => {
            it = paper(Vec2::new(0.096, 0.110), WOOD, 3);
            (v(0.390, -0.200, -0.71), -0.10)
        }
        CarKind::Truck => {
            // Pull to stay.
            it.cube(v(0.0, -0.010, -0.010), v(0.080, 0.080, 0.016), INK);
            it.rod(v(0.0, -0.004, 0.0), v(0.0, -0.004, 0.024), 0.008, 7, CHROME);
            let edge: Vec<Vec3> = (0..8).map(|i| {
                let a = (i as f32 + 0.5) * TAU / 8.0;
                v(a.cos() * 0.032, a.sin() * 0.032 - 0.004, 0.034)
            }).collect();
            for i in 0..8 {
                let (a, b) = (edge[i], edge[(i + 1) % 8]);
                it.tri(v(0.0, -0.004, 0.034), a, b, AMBER).quad(a - Vec3::Z * 0.012, b - Vec3::Z * 0.012, b, a, shade(AMBER, 0.8));
            }
            it.glowing();
            write(&mut it, Face::Road, "PULL", v(0.0, -0.004, 0.035), 0.020, 0.046, INK);
            it.indoors();
            for (i, color) in [0x5C8FB8, 0xC65A3A, CREAM].into_iter().enumerate() {
                it.cube(v(0.092, -0.046 + i as f32 * 0.015, 0.0), v(0.082, 0.012, 0.070), color);
            }
            (v(0.365, -0.196, -0.72), 0.0)
        }
        CarKind::GolfCart => {
            // Two balls more than one should need.
            it.cube(v(0.0, -0.022, 0.0), v(0.230, 0.020, 0.080), shade(paint, 0.7));
            for x in [-0.082, -0.030] {
                it.sphere(v(x, 0.008, 0.0), Vec3::splat(0.022), (7, 11), |_, _| 0xFFFBF0);
            }
            for (i, color) in [AMBER, ICE, 0xC98B5A].into_iter().enumerate() {
                it.lathe(v(0.026 + i as f32 * 0.032, -0.012, 0.0), &[(0.005, 0.0), (0.005, 0.040), (0.013, 0.054), (0.0, 0.050)], 9, |_| color);
            }
            (v(0.370, DECK + 0.030, -0.76), 0.0)
        }
        CarKind::IceCream => {
            // For the driver, on hot days. The bell is for the customers.
            it.cube(v(0.0, -0.024, 0.0), v(0.190, 0.010, 0.060), CHROME);
            for (x, scoop) in [(-0.052, 0xF2B8A0), (0.012, 0xB8E0C8)] {
                it.lathe(v(x, -0.022, 0.0), &[(0.004, 0.0), (0.024, 0.056), (0.0, 0.056)], 11, |_| 0xD9964A);
                it.sphere(v(x, 0.044, 0.0), Vec3::splat(0.025), (7, 11), |_, _| scoop);
            }
            it.lathe(v(0.070, -0.020, 0.0), &[(0.024, 0.0), (0.022, 0.010), (0.012, 0.020), (0.0, 0.022)], 12, |_| BRASS);
            (v(0.360, DECK + 0.030, -0.75), 0.0)
        }
        CarKind::ShotCaller => {
            // Up. Down. Up.
            it.cube(Vec3::ZERO, v(0.140, 0.092, 0.020), shade(0x105E4B, 0.6));
            for (x, y, w, h) in [(0.0, 0.045, 0.146, 0.006), (0.0, -0.045, 0.146, 0.006), (-0.070, 0.0, 0.006, 0.084), (0.070, 0.0, 0.006, 0.084)] {
                it.cube(v(x, y, 0.011), v(w, h, 0.004), BRASS);
            }
            it.glowing();
            write(&mut it, Face::Cinema, "UP     DOWN", v(0.0, 0.026, 0.0115), 0.017, 0.116, CREAM);
            it.indoors();
            for i in 0..4 {
                let foot = v(-0.045 + i as f32 * 0.030, -0.014, 0.010);
                let tip = foot + v(0.0, if i % 2 == 0 { 0.018 } else { -0.018 }, 0.022);
                it.rod(foot, tip, 0.0045, 6, CHROME);
                it.sphere(tip, Vec3::splat(0.0078), (5, 7), |_, _| CHROME);
            }
            (v(0.320, -0.202, -0.705), 0.0)
        }
        CarKind::Woodie => {
            // When the next wave is due, more or less.
            it.cube(Vec3::ZERO, v(0.110, 0.092, 0.040), shade(WOOD, 0.75));
            barrel(&mut it, v(0.0, 0.0, 0.016), 0.038, 0.010, BRASS);
            it.glowing().disc(v(0.0, 0.0, 0.0255), 0.034, CREAM);
            it.cube(v(0.0, 0.010, 0.027), v(0.004, 0.024, 0.001), DARK).cube(v(0.008, 0.0, 0.028), v(0.020, 0.004, 0.001), DARK);
            it.indoors();
            it.lathe(v(0.098, -0.048, 0.0), &[(0.030, 0.0), (0.030, 0.016), (0.0, 0.018)], 12, |_| 0xF4EBD8);
            (v(0.330, -0.202, -0.72), 0.0)
        }
        CarKind::Albatross => {
            // Once, with the wind.
            it.cube(Vec3::ZERO, v(0.104, 0.052, 0.006), BRASS);
            it.glowing();
            write(&mut it, Face::Stencil, "300+", v(0.0, 0.0, 0.004), 0.034, 0.084, 0x22305C);
            it.indoors();
            (v(0.300, -0.226, FRONT + 0.004), 0.0)
        }
        CarKind::Bogetta => {
            // It was stopped when the road was empty, sixty years ago.
            barrel(&mut it, Vec3::ZERO, 0.036, 0.012, BRASS);
            it.glowing().disc(v(0.0, 0.0, 0.0115), 0.032, CREAM);
            it.cube(v(0.0, 0.010, 0.013), v(0.004, 0.026, 0.001), DARK);
            it.indoors();
            it.rod(v(0.0, 0.034, 0.006), v(0.0, 0.048, 0.006), 0.006, 7, BRASS);
            (v(0.300, -0.222, FRONT + 0.002), -PI * 0.06)
        }
        _ => return,
    };
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_z(lean)));
}
