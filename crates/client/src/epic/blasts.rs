//! What goes off when a ball drops into the hole, or beside the line at the end of a race.
//! A blast is a table of pieces, each with a shape and a function that says where the nth
//! of them is at a moment. Nothing is remembered from one frame to the next.
//!
//! The origin is on the road in the middle of the hole or of the line, and who watches
//! stands at +z.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

use crate::{
    art::{Rgb, Shape, scatter},
    audio::{shots::Shot, shows},
    scene::{ACCENT, DARK, LAMP, TEAL},
};

const CREAM: Rgb = 0xFFF6E4;
const ORANGE: Rgb = 0xF58B3C;

pub struct Blast {
    /// Until the last piece is gone.
    pub seconds: f32,
    pub pieces: &'static [Piece],
    /// What is heard, and when.
    pub cues: &'static [(f32, fn() -> Shot)],
}

pub struct Piece {
    pub count: usize,
    /// Gets the color of the ball.
    pub draw: fn(&mut Shape, Rgb),
    /// Not there when there is nothing.
    pub place: fn(usize, f32, Stage) -> Option<Transform>,
}

/// Where it goes off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Hole,
    /// No ball and no hole, but room on both sides of the road.
    Line,
}
use Stage::*;

/// From the middle of the road to beside the posts of the finish.
const POST: f32 = 16.5;

const fn piece(count: usize, draw: fn(&mut Shape, Rgb), place: fn(usize, f32, Stage) -> Option<Transform>) -> Piece {
    Piece { count, draw, place }
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 before `from`, 1 after `to`.
fn part(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

/// Quick at first, then slower and slower, a little too far and back.
fn pop(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * t * t * t + 1.4 * t * t
}

fn at(p: Vec3, size: f32) -> Option<Transform> {
    (size > 0.004).then(|| Transform::from_translation(p).with_scale(Vec3::splat(size)))
}

fn rnd(i: usize, k: i32) -> f32 {
    scatter(i as i32 * 7 + 3, k)
}

/// The ball as it is on the road, for the shows that pick it up.
fn ball(m: &mut Shape, color: Rgb) {
    m.sphere(Vec3::ZERO, Vec3::splat(sim::BALL_RADIUS), (10, 16), |_, _| color);
}

/// Drops of water or bits of ground: thrown up around `from`, `t` seconds ago.
fn thrown(i: usize, t: f32, from: Vec3, up: f32, out: f32) -> Option<Transform> {
    if t < 0.0 {
        return None;
    }
    let a = i as f32 * 2.399 + rnd(i, 1);
    let speed = out * (0.35 + rnd(i, 2) * 0.8);
    let p = from + v(a.cos() * speed * t, up * (0.55 + rnd(i, 3) * 0.6) * t - 7.5 * t * t, a.sin() * speed * t);
    if p.y < -0.4 {
        return None;
    }
    let turn = Quat::from_euler(EulerRot::XYZ, t * 7.0 * rnd(i, 4), t * 9.0, a);
    at(p, 0.5 + rnd(i, 5) * 0.7).map(|p| p.with_rotation(turn))
}

// --------------------------------------------------------------- Fireworks

/// When each rocket leaves, how long it flies, and where it goes off.
const ROCKETS: [(f32, f32, [f32; 3]); 6] = [
    (0.20, 0.55, [-3.6, 6.4, -1.5]),
    (0.50, 0.55, [3.4, 7.2, -2.5]),
    (0.85, 0.50, [-1.2, 8.6, -4.0]),
    (1.15, 0.50, [4.8, 5.4, -1.0]),
    (1.40, 0.50, [-5.0, 7.8, -3.0]),
    // The last one takes the ball along.
    (1.75, 0.75, [0.2, 7.6, -1.0]),
];
const SPARKS: usize = 24;
const LAST: usize = ROCKETS.len() - 1;

fn rocket_from(i: usize, stage: Stage) -> Vec3 {
    let side = if i % 2 == 0 { -1.0 } else { 1.0 };
    match stage {
        Hole => v(side * 0.9 * (i != LAST) as i32 as f32, -2.6, rnd(i, 9) - 0.5),
        Line => v(side * POST, 0.3, 0.0),
    }
}

fn rocket_to(i: usize, stage: Stage) -> Vec3 {
    let to = Vec3::from(ROCKETS[i].2);
    match stage {
        Hole => to,
        // Over the banner, from post to post.
        Line => v(to.x * 2.1, to.y + 7.5, to.z),
    }
}

/// A place on the way up, with a wobble that gets smaller.
fn rocket_at(i: usize, t: f32, stage: Stage) -> Vec3 {
    let (from, to) = (rocket_from(i, stage), rocket_to(i, stage));
    let up = 1.0 - (1.0 - t).powf(1.7);
    let bend = v((to.x - from.x) * (up * up - up) * 0.7, 0.0, 0.0);
    let wobble = v((t * 17.0 + i as f32).sin(), 0.0, (t * 13.0).cos()) * 0.22 * (1.0 - t);
    from.lerp(to, up) + bend + wobble
}

fn rocket(i: usize, t: f32, stage: Stage) -> Option<Transform> {
    let (leaves, flies, _) = ROCKETS[i];
    let t = (t - leaves) / flies;
    if !(0.0..1.0).contains(&t) {
        return None;
    }
    let (here, next) = (rocket_at(i, t, stage), rocket_at(i, t + 0.03, stage));
    let size = if i == LAST { 1.7 } else { 1.0 };
    at(here, size).map(|p| p.with_rotation(Quat::from_rotation_arc(Vec3::Y, (next - here).normalize_or(Vec3::Y))))
}

/// Where spark `k` of a burst flies: each has a pattern of its own.
fn spark_way(i: usize, k: usize) -> Vec3 {
    let share = k as f32 / SPARKS as f32;
    let round = |n: usize| {
        // Evenly over a ball.
        let y = 1.0 - (k % n) as f32 / (n - 1) as f32 * 2.0;
        let r = (1.0 - y * y).sqrt();
        let a = k as f32 * 2.399;
        v(a.cos() * r, y, a.sin() * r)
    };
    match i {
        0 => round(SPARKS) * 2.7,
        1 => {
            // A ring with a smaller ball in it.
            let a = share * TAU * 1.5;
            if k < 16 { Quat::from_rotation_x(0.5) * v(a.cos(), 0.0, a.sin()) * 3.3 } else { round(8) * 1.1 }
        }
        2 => {
            // A palm: all of them up and out.
            let a = share * TAU * 3.0;
            v(a.cos() * 2.2, 1.0 + (k % 3) as f32 * 0.75, a.sin() * 2.2)
        }
        3 => {
            // A star that is seen from the front.
            let a = share * TAU + PI / 2.0;
            let r = if k % 4 == 0 { 3.0 } else if k % 2 == 0 { 1.45 } else { 2.05 };
            v(a.cos() * r, a.sin() * r, 0.0)
        }
        4 => round(SPARKS) * if k % 2 == 0 { 3.2 } else { 1.7 },
        // A flag on a pole, which stays for a while.
        _ => match k {
            0..8 => v(-1.6, -2.6 + k as f32 * 0.78, 0.0),
            8..13 => v(-0.95 + (k - 8) as f32 * 0.72, 2.75 - (k - 8) as f32 * 0.26, 0.0),
            13..17 => v(-0.95 + (k - 13) as f32 * 0.72, 0.68 + (k - 13) as f32 * 0.26, 0.0),
            17..20 => v(-0.75 + (k - 17) as f32 * 0.75, 1.72, 0.0),
            _ => v(-3.1 + (k - 20) as f32 * 1.0, -2.75, 0.0),
        },
    }
}

fn spark(i: usize, k: usize, t: f32, stage: Stage) -> Option<Transform> {
    let (leaves, flies, _) = ROCKETS[i];
    let t = t - leaves - flies;
    let flag = i == LAST;
    let life = if flag { 2.6 } else { 1.05 + rnd(k, i as i32) * 0.35 };
    if !(0.0..life).contains(&t) {
        return None;
    }
    let big = if stage == Line { 1.35 } else { 1.0 };
    let way = spark_way(i, k) * big;
    let out = 1.0 - (-t * 4.6).exp();
    let drop = if flag { ((t - 1.7).max(0.0)).powi(2) * 2.2 } else { t * t * 1.5 };
    // The cloth waves.
    let wave = if flag && (8..20).contains(&k) { (t * 6.0 - way.x * 1.4).sin() * 0.16 } else { 0.0 };
    let p = rocket_to(i, stage) + way * out + v(0.0, wave - drop, 0.0);
    let left = 1.0 - (t / life).powi(3);
    let twinkle = if t > life * 0.55 { 0.72 + 0.28 * (t * 34.0 + k as f32 * 2.0).sin() } else { 1.0 };
    let size = left * twinkle * big;
    // Long while it is fast, round when it hangs.
    let speed = (-t * 4.6).exp();
    let ahead = (way * 4.6 * speed - Vec3::Y * 3.0 * t).normalize_or(Vec3::Y);
    let turn = if flag { Quat::IDENTITY } else { Quat::from_rotation_arc(Vec3::Y, ahead) };
    at(p, size).map(|p| Transform { scale: v(1.0, 1.0 + speed * 3.2, 1.0) * size, rotation: turn, ..p })
}

/// A splash of light where it goes off, as comics draw it.
fn flash(i: usize, t: f32, stage: Stage) -> Option<Transform> {
    let (leaves, flies, _) = ROCKETS[i];
    let t = (t - leaves - flies) / 0.16;
    let size = if (0.0..1.0).contains(&t) { (t * PI).sin() * if i == LAST { 2.3 } else { 1.6 } } else { 0.0 };
    at(rocket_to(i, stage), size).map(|p| p.with_rotation(Quat::from_rotation_z(i as f32)))
}

fn glint(m: &mut Shape, color: Rgb) {
    m.glowing().column(Vec3::ZERO, 0.23, (0.13, 0.0), 5, color);
    m.column(-Vec3::Y * 0.17, 0.17, (0.0, 0.13), 5, color);
}

/// A spiky star that looks at +z.
fn star(m: &mut Shape, points: usize, inner: f32, z: f32, color: Rgb) {
    for i in 0..points * 2 {
        let corner = |i: usize| {
            let a = i as f32 / (points * 2) as f32 * TAU;
            v(a.cos(), a.sin(), 0.0) * if i % 2 == 0 { 1.0 } else { inner } + Vec3::Z * z
        };
        m.tri(Vec3::Z * z, corner(i), corner(i + 1), color);
        m.tri(Vec3::Z * z, corner(i + 1), corner(i), color);
    }
}

/// The ball rides up on the last rocket and comes down by parachute.
fn ride(t: f32, stage: Stage) -> Option<Vec3> {
    if stage == Line {
        return None;
    }
    let (leaves, flies, _) = ROCKETS[LAST];
    let up = (t - leaves) / flies;
    if up < 0.0 {
        return (t < leaves).then(|| v(0.0, -2.0, 0.0));
    }
    if up < 1.0 {
        return Some(rocket_at(LAST, up, stage) + Vec3::Y * 1.35);
    }
    let down = t - leaves - flies;
    let sway = (down * 2.1).sin();
    let y = 8.9 + 1.1 * (down * 3.0).min(1.0) - down * 2.35 - 0.9 * ease(down);
    (y > -2.2).then(|| v(0.2 + sway * 1.1 * part(down, 0.2, 1.0) * part(y, -0.5, 3.0), y, -0.4))
}

fn chute(_: usize, t: f32, stage: Stage) -> Option<Transform> {
    let opens = ROCKETS[LAST].0 + ROCKETS[LAST].1 + 0.25;
    let p = ride(t, stage).filter(|_| t > opens)?;
    let size = pop((t - opens) / 0.35) * part(p.y, -1.5, 0.3).max(0.01);
    let sway = ((t - opens + 0.25) * 2.1).cos() * 0.22;
    at(p, size).map(|p| p.with_rotation(Quat::from_rotation_z(sway)))
}

pub static FIREWORKS: Blast = Blast {
    seconds: 7.4,
    pieces: &[
        piece(6, |m, _| {
            m.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.15, 0.0), (0.15, 0.62)], 10, |_| 0xE0733C);
            m.lathe(Vec3::ZERO, &[(0.153, 0.20), (0.153, 0.32)], 10, |_| CREAM);
            m.lathe(Vec3::ZERO, &[(0.22, 0.60), (0.0, 1.02)], 10, |_| TEAL);
            m.lathe(Vec3::ZERO, &[(0.0, 0.598), (0.22, 0.60)], 10, |_| TEAL);
            m.rod(v(0.16, 0.45, 0.0), v(0.16, -0.95, 0.0), 0.022, 5, 0xC9A26A);
            m.glowing();
            m.lathe(Vec3::ZERO, &[(0.0, -1.1), (0.12, -0.3), (0.10, 0.0)], 7, |_| ACCENT);
            m.lathe(Vec3::ZERO, &[(0.0, -0.62), (0.075, -0.2), (0.105, 0.005)], 7, |_| LAMP);
        }, rocket),
        piece(SPARKS, |m, _| glint(m, ACCENT), |k, t, s| spark(0, k, t, s)),
        piece(SPARKS, |m, _| glint(m, 0x35D6C4), |k, t, s| spark(1, k, t, s)),
        piece(SPARKS, |m, _| glint(m, ORANGE), |k, t, s| spark(2, k, t, s)),
        piece(SPARKS, |m, _| glint(m, CREAM), |k, t, s| spark(3, k, t, s)),
        piece(SPARKS, |m, _| glint(m, 0xB6A2FF), |k, t, s| spark(4, k, t, s)),
        piece(8, |m, _| glint(m, CREAM), |k, t, s| spark(LAST, k, t, s)),
        piece(12, |m, _| glint(m, ACCENT), |k, t, s| spark(LAST, k + 8, t, s)),
        piece(4, |m, _| glint(m, 0x35D6C4), |k, t, s| spark(LAST, k + 20, t, s)),
        piece(6, |m, _| {
            m.glowing();
            star(m, 9, 0.55, 0.0, ACCENT);
            star(m, 9, 0.50, 0.05, 0xFFF9D8);
        }, flash),
        piece(1, ball, |_, t, s| ride(t, s).and_then(|p| at(p, 1.0))),
        piece(1, |m, _| {
            for i in 0..8 {
                let turn = Quat::from_rotation_y(i as f32 / 8.0 * TAU);
                m.rod(turn * v(0.35, 0.6, 0.0), turn * v(1.45, 2.3, 0.0), 0.018, 4, CREAM);
            }
            let dome = [(1.5, 2.3), (1.42, 2.75), (1.08, 3.15), (0.55, 3.38), (0.0, 3.45)];
            let rows: Vec<Vec<Vec3>> = dome.iter().map(|&(r, y)| (0..=16).map(|i| {
                let a = (i % 16) as f32 / 16.0 * TAU;
                v(a.cos() * r, y, -a.sin() * r)
            }).collect()).collect();
            m.skin(&rows, |_, i| Some(if i / 2 % 2 == 0 { CREAM } else { ORANGE }));
            let under: Vec<Vec<Vec3>> = rows.into_iter().rev().collect();
            m.skin(&under, |_, i| Some(if i / 2 % 2 == 0 { 0xD8C3B0 } else { 0xBF6229 }));
        }, chute),
    ],
    cues: &[
        (0.05, shows::fuse),
        (0.20, shows::whistle), (0.50, shows::whistle), (0.85, shows::whistle), (1.15, shows::whistle), (1.75, shows::whistle),
        (0.75, shows::boom), (1.05, shows::boom), (1.35, shows::boom), (1.65, shows::boom), (1.90, shows::boom),
        (2.50, shows::big_boom), (2.70, shows::crackle), (3.3, shows::crackle),
    ],
};

// ------------------------------------------------------------------ Kraken

const JOINTS: usize = 22;
const REACH: f32 = 9.6;
const TENTACLE: Rgb = 0xE0673C;
const PALE: Rgb = 0xF7C79A;

/// How the arm is held: how much of it is out, which way it starts, how far it bends on
/// its way, and how its last third is curled.
#[derive(Clone, Copy)]
struct Hold {
    out: f32,
    lean: f32,
    bend: f32,
    curl: f32,
}

const fn hold(out: f32, lean: f32, bend: f32, curl: f32) -> Hold {
    Hold { out, lean, bend, curl }
}

/// What it does in the hole, and when.
const DEEDS: [(f32, Hold); 14] = [
    (0.50, hold(0.00, 0.0, 0.0, 2.6)),
    // Out with a bang, and up over everybody.
    (0.88, hold(0.95, -0.22, 0.45, 2.3)),
    // Has a look around, and sees it.
    (1.12, hold(0.92, -0.28, 0.55, 3.2)),
    (1.38, hold(0.90, -0.38, 0.30, 3.6)),
    // Down on it.
    (1.66, hold(0.90, -0.10, 3.00, 0.35)),
    (1.86, hold(0.88, -0.05, 2.95, 2.8)),
    // Look what I have got.
    (2.18, hold(1.00, 0.02, 0.10, 3.9)),
    (2.62, hold(0.96, -0.10, 0.20, 4.1)),
    // And gone.
    (2.90, hold(0.05, 0.20, 0.90, 4.1)),
    (3.02, hold(-0.10, 0.10, 0.60, 3.0)),
    // It has manners.
    (3.35, hold(0.36, 0.05, 0.15, 0.8)),
    (5.00, hold(0.36, 0.00, 0.15, 0.8)),
    (5.60, hold(-0.10, 0.10, 0.30, 2.0)),
    (6.20, hold(-0.70, 0.10, 0.30, 2.0)),
];

/// The two beside the road.
const CHEERS: [(f32, Hold); 6] = [
    (0.15, hold(0.00, 0.0, 0.0, 2.6)),
    (0.60, hold(1.08, 0.02, 0.10, 1.0)),
    (0.90, hold(0.98, 0.06, 0.30, 0.6)),
    (4.60, hold(0.98, 0.06, 0.30, 0.6)),
    (5.00, hold(1.05, 0.0, 0.1, 1.6)),
    (5.60, hold(-0.10, 0.0, 0.4, 3.0)),
];

fn held(deeds: &[(f32, Hold)], t: f32) -> Hold {
    let next = deeds.iter().position(|d| d.0 > t);
    let (a, b) = match next {
        Some(0) => return deeds[0].1,
        Some(i) => (deeds[i - 1], deeds[i]),
        None => return deeds[deeds.len() - 1].1,
    };
    let k = ease((t - a.0) / (b.0 - a.0));
    let mix = |x: f32, y: f32| x + (y - x) * k;
    hold(mix(a.1.out, b.1.out), mix(a.1.lean, b.1.lean), mix(a.1.bend, b.1.bend), mix(a.1.curl, b.1.curl))
}

/// Joint `i` of an arm: where it is and which way it goes on, around z.
fn arm(i: usize, t: f32, which: usize, stage: Stage) -> (Vec3, f32) {
    let (h, base, waving) = match stage {
        Hole => (held(&DEEDS, t), v(-2.35, -0.6, -0.5), part(t, 3.2, 3.5) * (1.0 - part(t, 4.9, 5.2))),
        Line => {
            let side = if which == 0 { -1.0 } else { 1.0 };
            (held(&CHEERS, t - which as f32 * 0.12), v(side * POST, 0.0, 0.0), 1.0 - part(t, 4.4, 4.8))
        }
    };
    let mirror = if which == 0 { 1.0 } else { -1.0 };
    let step = REACH / JOINTS as f32;
    let mut p = base - Vec3::Y * REACH * (1.0 - h.out);
    let mut angle = h.lean;
    for k in 0..=i {
        let u = k as f32 / JOINTS as f32;
        let d = 1.0 / JOINTS as f32;
        // What is still down there goes straight up.
        let up = part(p.y, base.y - 0.5, base.y + 0.8);
        let sway = (t * 4.2 - u * 5.0).cos() * 0.55 * u + waving * (t * 9.0 - u * 2.2).sin() * 2.2 * u;
        angle += up * d * (h.bend * 1.15 + sway + if u > 0.62 { h.curl / 0.38 } else { 0.0 });
        if k < i {
            let a = angle * if up > 0.0 { 1.0 } else { 0.0 };
            p += v(a.sin() * mirror, a.cos(), 0.0) * step;
        }
    }
    (p, angle * mirror)
}

fn joint(n: usize, t: f32, stage: Stage) -> Option<Transform> {
    let (which, i) = (n / JOINTS, n % JOINTS);
    if which > 0 && stage == Hole {
        return None;
    }
    let (p, angle) = arm(i, t, which, stage);
    // Under the ground there is nothing to see.
    if p.y < if stage == Hole { -3.6 } else { -0.7 } || t < 0.1 {
        return None;
    }
    let u = i as f32 / JOINTS as f32;
    // Muscles run along it when it pulls.
    let thick = 0.82 * (1.0 - u).powf(0.72) + 0.13 + 0.05 * (t * 7.0 - u * 9.0).sin() * (1.0 - u);
    // The suckers are on the inside of the bend.
    let turn = Quat::from_rotation_z(-angle) * if which == 0 { Quat::IDENTITY } else { Quat::from_rotation_y(PI) };
    Some(Transform { translation: p, rotation: turn, scale: v(thick, REACH / JOINTS as f32 * 1.25, thick) })
}

/// The ball: afloat, caught, up in the air, and gone.
fn prey(t: f32, stage: Stage) -> Option<Vec3> {
    if stage == Line || t > 3.0 {
        return None;
    }
    let float = v(1.9, water(t) + 0.35 + (t * 5.0).sin() * 0.12, 0.1);
    let (tip, angle) = arm(JOINTS - 3, t, 0, Hole);
    let grip = tip + v(angle.cos(), -angle.sin(), 0.0) * 0.55 + Vec3::Z * 0.1;
    Some(float.lerp(grip, ease((t - 1.62) / 0.2)))
}

/// How high the water stands in the hole.
fn water(t: f32) -> f32 {
    -2.75 + 2.35 * ease(t / 0.55) - 2.6 * ease((t - 5.5) / 0.9)
}

const SPLASHES: [(f32, Vec3, f32, f32); 3] = [
    (0.52, Vec3::new(-2.3, 0.0, -0.4), 11.0, 3.2),
    (1.66, Vec3::new(1.9, 0.0, 0.0), 7.0, 2.6),
    (2.82, Vec3::new(-1.0, 0.0, 0.0), 12.0, 3.8),
];

fn splash(n: usize, t: f32, stage: Stage) -> Option<Transform> {
    let i = n % 16;
    if stage == Line {
        // Two small ones, where they come out.
        let side = if n % 2 == 0 { -1.0 } else { 1.0 };
        return thrown(n, t - 0.2, v(side * POST, 0.0, 0.0), 8.0, 2.6);
    }
    let (when, from, up, out) = SPLASHES[n / 16];
    thrown(i + n, t - when, from, up, out)
}

fn pool(m: &mut Shape, _: Rgb) {
    m.glowing();
    let h = sim::HOLE_HALF_SIZE - 0.02;
    m.floor((-h, h), (-h, h), 0.0, 0x2E8FA3);
    m.lit();
    // Foam around what comes out of it.
    for (r, x, z, wide) in [(1.25, -2.3, -0.4, 0.13), (1.75, -1.75, -0.2, 0.09), (1.0, 1.9, 0.1, 0.08)] {
        for i in 0..20 {
            let point = |i: usize, r: f32| {
                let a = i as f32 / 20.0 * TAU;
                v((x + a.cos() * r).clamp(-h, h), 0.012, (z + a.sin() * r).clamp(-h, h))
            };
            m.quad(point(i, r + wide), point(i, r), point(i + 1, r), point(i + 1, r + wide), 0xBFE6E2);
            m.quad(point(i + 1, r + wide), point(i + 1, r), point(i, r), point(i, r + wide), 0xBFE6E2);
        }
    }
}

pub static KRAKEN: Blast = Blast {
    seconds: 6.4,
    pieces: &[
        piece(JOINTS * 2, |m, _| {
            m.lathe(Vec3::ZERO, &[(0.94, -0.30), (1.0, 0.0), (1.02, 0.35), (0.96, 0.75), (0.85, 1.1), (0.0, 1.22)], 14, |_| TENTACLE);
            // A pale belly with a sucker on it, at +x.
            let row = |y: f32, r: f32| (0..=6).map(|i| {
                let a = 0.72 - i as f32 / 6.0 * 1.44;
                v(a.cos() * r, y, a.sin() * r)
            }).collect::<Vec<_>>();
            m.skin(&[row(-0.28, 0.97), row(0.0, 1.03), row(0.35, 1.05), row(0.75, 0.99), row(1.05, 0.88)], |_, _| Some(PALE));
            for z in [-0.34, 0.34] {
                m.blob(v(0.98, 0.42, z), v(0.17, 0.36, 0.27), 0.0, 0, CREAM);
                m.blob(v(1.10, 0.42, z), v(0.08, 0.20, 0.15), 0.0, 0, 0xB9543A);
            }
            // Spots on its back.
            for (a, y, r) in [(2.5_f32, 0.3, 0.17), (3.6, 0.7, 0.12), (4.4, 0.1, 0.10)] {
                m.blob(v(a.cos(), y, a.sin()) * v(0.97, 1.0, 0.97), v(r, r * 1.6, r), 0.0, 0, 0xB9472E);
            }
        }, joint),
        piece(1, pool, |_, t, s| (s == Hole && water(t) > -2.74).then(|| Transform::from_xyz(0.0, water(t) + (t * 6.0).sin() * 0.03, 0.0))),
        piece(48, |m, _| _ = m.glowing().blob(Vec3::ZERO, v(0.13, 0.21, 0.13), 0.0, 0, 0x8AD0D6), splash),
        piece(1, ball, |_, t, s| prey(t, s).and_then(|p| at(p, 1.0))),
        // In a race one of them has brought a flag.
        piece(2, |m, _| {
            m.rod(v(0.0, -0.6, 0.0), v(0.0, 3.3, 0.0), 0.06, 6, CREAM);
            for x in 0..6 {
                for y in 0..4 {
                    let color = if (x + y) % 2 == 0 { DARK } else { CREAM };
                    let (a, b) = (0.05 + x as f32 * 0.42, 1.6 + y as f32 * 0.42);
                    let bend = |x: f32| (x * 1.6).sin() * 0.16;
                    let c = [v(a, b, bend(a)), v(a + 0.42, b, bend(a + 0.42)), v(a + 0.42, b + 0.42, bend(a + 0.42)), v(a, b + 0.42, bend(a))];
                    m.quad(c[0], c[1], c[2], c[3], color).quad(c[3], c[2], c[1], c[0], color);
                }
            }
        }, |which, t, stage| {
            let (p, angle) = arm(JOINTS - 2, t, which, stage);
            (stage == Line && p.y > 0.3 && t > 0.2).then(|| Transform::from_translation(p + Vec3::Z * 0.2).with_rotation(Quat::from_rotation_z(-angle * 0.8)))
        }),
    ],
    cues: &[
        (0.02, shows::bubbling), (0.50, shows::splash), (0.62, shows::groan), (1.36, shows::swish), (1.64, shows::splash),
        (1.84, shows::squeeze), (2.10, shows::groan), (2.80, shows::splash), (2.84, shows::slam), (3.30, shows::plop), (5.30, shows::plop),
    ],
};

// -------------------------------------------------------------------- UFO

const HOVER: f32 = 7.4;
const HULL: Rgb = 0xB9C4CE;

/// It comes from far behind, looks down for a while, and is gone in no time.
fn saucer(t: f32, stage: Stage) -> Option<(Vec3, Quat, Vec3)> {
    // On the side where the result doesn't cover it.
    let x = if stage == Hole { 0.0 } else { -POST - 1.0 };
    let rest = v(x, HOVER + if stage == Hole { 0.0 } else { 3.0 }, -0.6);
    let come = pop(part(t, 0.0, 0.62));
    let go = part(t, 3.30, 3.62).powi(2);
    if t > 3.62 {
        return None;
    }
    let bob = v((t * 1.9).sin() * 0.25, (t * 2.7).sin() * 0.16, 0.0);
    let p = rest + bob + v(-16.0, 9.0, -46.0) * (1.0 - come) + v(30.0, 26.0, -70.0) * go;
    // Leans into its brakes, crouches before the jump.
    let crouch = part(t, 3.05, 3.28) * (1.0 - part(t, 3.28, 3.36));
    let tilt = Quat::from_rotation_z((t * 2.3).sin() * 0.07 - 0.35 * crouch) * Quat::from_rotation_x(0.16 + 0.5 * (1.0 - come));
    // It swallows.
    let gulp = (part(t, 2.36, 2.62) * PI).sin();
    let size = v(1.0 + gulp * 0.18 + go * 0.4, 1.0 - gulp * 0.22 + crouch * 0.15, 1.0 + gulp * 0.18);
    Some((p, tilt, size))
}

fn aboard(t: f32, stage: Stage, by: Vec3) -> Option<Transform> {
    saucer(t, stage).map(|(p, turn, size)| Transform { translation: p + turn * (by * size), rotation: turn, scale: size })
}

/// What goes up the beam: 0 at the bottom, 1 inside.
fn lifted(t: f32) -> f32 {
    let u = part(t, 0.86, 2.40);
    // Slow at first, with a second thought half way.
    ease(u) * 0.55 + u.powi(3) * 0.45
}

fn catch(t: f32, stage: Stage) -> Option<Transform> {
    if t > 2.42 {
        return None;
    }
    let u = lifted(t);
    let (ship, ..) = saucer(t.max(0.7), stage)?;
    let from = if stage == Hole { v(0.0, -2.0, 0.0) } else { v(ship.x, 0.0, ship.z) };
    let to = ship - Vec3::Y * 0.7;
    let p = from.lerp(to, u) + v((t * 5.0).sin() * 0.35, 0.0, (t * 4.1).cos() * 0.25) * (u * (1.0 - u) * 4.0);
    let size = 1.0 - 0.55 * part(u, 0.8, 1.0);
    let turn = Quat::from_rotation_y(t * 2.5 * part(t, 0.9, 1.4)) * Quat::from_rotation_x((t * 3.1).sin() * 0.5 * part(t, 0.9, 1.4));
    at(p, size).map(|p| p.with_rotation(turn))
}

pub static UFO: Blast = Blast {
    seconds: 5.0,
    pieces: &[
        piece(1, |m, _| {
            let hull = [(0.0, -0.62), (0.75, -0.60), (1.15, -0.42), (2.55, -0.10), (2.72, 0.05), (2.5, 0.18), (1.25, 0.52), (1.05, 0.58)];
            m.surface(crate::art::Surface::Paint);
            m.lathe(Vec3::ZERO, &hull, 24, |i| if i == 4 || i == 5 { TEAL } else { HULL }).lit();
            m.glowing().lathe(v(0.0, -0.64, 0.0), &[(0.0, 0.0), (0.72, 0.0)], 18, |_| LAMP);
            m.lit().lathe(Vec3::ZERO, &[(1.06, 0.56), (1.10, 0.64), (1.0, 0.70)], 20, |_| 0xE0733C);
        }, |_, t, s| aboard(t, s, Vec3::ZERO)),
        // Lamps that run around it.
        piece(12, |m, _| _ = m.glowing().blob(Vec3::ZERO, Vec3::splat(0.17), 0.0, 0, 0xFFE27A), |i, t, s| {
            let a = i as f32 / 12.0 * TAU + t * 1.3;
            let on = (i as f32 / 3.0 - t * 3.0).rem_euclid(1.0) < 0.45 || (2.36..2.8).contains(&t);
            aboard(t, s, v(a.cos() * 2.45, -0.20, a.sin() * 2.45)).map(|p| Transform { scale: p.scale * if on { 1.25 } else { 0.55 }, ..p })
        }),
        // Who drives it. Waves with its whole body once the deed is done.
        piece(1, |m, _| {
            m.blob(v(0.0, 0.02, 0.0), v(0.36, 0.34, 0.30), 0.0, 0, 0x6FBF6B);
            m.blob(v(0.0, 0.55, 0.0), v(0.52, 0.44, 0.44), 0.0, 0, 0x86D47F);
            for side in [-1.0, 1.0] {
                m.blob(v(side * 0.21, 0.60, 0.35), v(0.15, 0.20, 0.10), 0.0, 0, DARK);
                m.blob(v(side * 0.17, 0.67, 0.44), v(0.045, 0.055, 0.02), 0.0, 0, CREAM);
                m.rod(v(side * 0.16, 0.92, 0.0), v(side * 0.32, 1.22, 0.0), 0.028, 5, 0x6FBF6B);
                m.blob(v(side * 0.32, 1.25, 0.0), Vec3::splat(0.085), 0.0, 0, ACCENT);
            }
            m.rod(v(-0.12, 0.36, 0.40), v(0.12, 0.36, 0.40), 0.028, 5, DARK);
            m.rod(v(0.28, 0.12, 0.05), v(0.62, 0.42, 0.10), 0.07, 6, 0x6FBF6B);
            m.rod(v(0.62, 0.42, 0.10), v(0.66, 0.78, 0.12), 0.06, 6, 0x6FBF6B);
            m.blob(v(0.66, 0.86, 0.12), v(0.12, 0.13, 0.07), 0.0, 0, 0x86D47F);
        }, |_, t, s| {
            let glad = part(t, 2.5, 2.7) * (1.0 - part(t, 3.1, 3.25));
            let down = part(t, 0.8, 1.0) * (1.0 - part(t, 2.2, 2.4));
            aboard(t, s, v(0.0, 0.66 + glad * (t * 14.0).sin().abs() * 0.12, 0.0)).map(|p| Transform {
                rotation: p.rotation * Quat::from_rotation_z(glad * (t * 14.0).sin() * 0.28) * Quat::from_rotation_x(down * 0.42),
                ..p
            })
        }),
        // Bars over its head instead of glass, so that it can be seen.
        piece(1, |m, _| {
            for i in 0..4 {
                let turn = Quat::from_rotation_y(i as f32 / 4.0 * PI + 0.4);
                for k in 0..10 {
                    let p = |k: usize| {
                        let a = k as f32 / 10.0 * PI;
                        turn * v(a.cos() * 1.04, 0.62 + a.sin() * 1.42, 0.0)
                    };
                    m.rod(p(k), p(k + 1), 0.032, 5, 0xDFF3F2);
                }
            }
            m.blob(v(0.0, 2.08, 0.0), v(0.12, 0.12, 0.12), 0.0, 0, 0xE0733C);
        }, |_, t, s| aboard(t, s, Vec3::ZERO)),
        // The beam: rings that rise, getting smaller.
        piece(9, |m, _| {
            m.glowing();
            for (r, wide, color) in [(1.0, 0.055, 0xD8FFF0), (0.93, 0.05, 0x7FE8CF)] {
                m.lathe(Vec3::ZERO, &[(r, 0.0), (r * 0.99, wide)], 26, |_| color);
                m.lathe(Vec3::ZERO, &[(r * 0.985, wide), (r * 0.995, 0.0)], 26, |_| color);
            }
        }, |i, t, s| {
            let on = part(t, 0.66, 0.80) * (1.0 - part(t, 2.44, 2.58));
            let (ship, ..) = saucer(t, s)?;
            let u = (i as f32 / 9.0 + t * 0.55).fract();
            let low = if s == Hole { -0.4 } else { 0.1 };
            let y = low + (ship.y - 0.65 - low) * u;
            let r = 2.7 - 1.95 * u;
            at(v(ship.x * (0.3 + 0.7 * u) + if s == Line { ship.x * 0.7 * (1.0 - u) } else { 0.0 }, y, ship.z * u), r * on)
                .map(|p| Transform { scale: v(r * on, 1.0 + (1.0 - u) * 1.2, r * on), ..p })
        }),
        // Dust and small things that go up with it.
        piece(18, |m, _| _ = m.glowing().cube(Vec3::ZERO, v(0.07, 0.42, 0.07), 0xD8FFF0), |i, t, s| {
            let on = part(t, 0.72, 0.9) * (1.0 - part(t, 2.40, 2.52));
            let (ship, ..) = saucer(t, s)?;
            let u = (rnd(i, 1) + t * (0.6 + rnd(i, 2) * 0.7)).fract();
            let a = i as f32 * 2.4 + t * 0.8;
            let r = (2.3 - 1.7 * u) * (0.35 + 0.6 * rnd(i, 3));
            at(v(ship.x + a.cos() * r, (ship.y - 0.8) * u, ship.z * u + a.sin() * r), on * (1.0 - u * 0.4))
        }),
        piece(1, ball, |_, t, s| if s == Hole { catch(t, s) } else { None }),
        // There is no ball in a race, but there is always a cow.
        piece(1, |m, _| {
            m.blob(v(0.0, 1.05, 0.0), v(0.55, 0.58, 0.98), 0.06, 4, CREAM);
            for (x, y, z, r) in [(0.42, 1.25, 0.3, 0.30), (-0.40, 1.1, -0.3, 0.34), (0.35, 0.95, -0.55, 0.24), (-0.3, 1.40, 0.45, 0.26)] {
                m.blob(v(x, y, z), v(r * 0.65, r, r * 1.1), 0.1, 2, DARK);
            }
            for (x, z) in [(-0.3, -0.65), (0.3, -0.65), (-0.3, 0.65), (0.3, 0.65)] {
                m.rod(v(x, 0.8, z), v(x * 1.4, 0.05, z * 1.2), 0.10, 7, CREAM);
                m.rod(v(x * 1.38, 0.12, z * 1.19), v(x * 1.42, -0.04, z * 1.21), 0.12, 7, DARK);
            }
            m.blob(v(0.0, 1.55, 1.05), v(0.32, 0.36, 0.36), 0.0, 0, CREAM);
            m.blob(v(0.0, 1.42, 1.32), v(0.27, 0.20, 0.20), 0.0, 0, 0xE8A58C);
            for side in [-1.0, 1.0] {
                m.blob(v(side * 0.16, 1.70, 1.32), v(0.09, 0.11, 0.06), 0.0, 0, CREAM);
                m.blob(v(side * 0.15, 1.70, 1.37), v(0.045, 0.06, 0.03), 0.0, 0, DARK);
                m.blob(v(side * 0.42, 1.68, 1.0), v(0.18, 0.09, 0.07), 0.0, 0, DARK);
                m.rod(v(side * 0.17, 1.85, 1.02), v(side * 0.26, 2.05, 1.05), 0.05, 6, 0xD9C08A);
            }
            m.rod(v(0.0, 1.3, -0.95), v(0.12, 0.75, -1.2), 0.035, 5, CREAM);
            m.blob(v(0.0, 0.62, 0.35), v(0.24, 0.18, 0.26), 0.0, 0, 0xE8A58C);
        }, |_, t, s| if s == Line { catch(t, s) } else { None }),
        // A last wink from far away.
        piece(1, |m, _| {
            m.glowing();
            star(m, 4, 0.16, 0.0, CREAM);
        }, |_, t, s| {
            let x = if s == Hole { 0.0 } else { -POST - 1.0 };
            let on = (part(t, 3.60, 4.0) * PI).sin();
            at(v(x + 13.0, HOVER + 13.0, -34.0), on * 3.2).map(|p| p.with_rotation(Quat::from_rotation_z(t * 3.0)))
        }),
    ],
    cues: &[
        (0.00, shows::saucer), (0.68, shows::beam), (1.45, shows::beam), (2.36, shows::gulp), (2.62, shows::chatter), (3.28, shows::zoom), (3.62, shows::twinkle),
    ],
};

// ------------------------------------------------------------------ Geyser

const COINS: usize = 96;
const RUSH: f32 = 3.5;

/// How high the jet stands.
fn jet(t: f32) -> f32 {
    let up = pop(part(t, 0.32, 0.72));
    let down = ease(part(t, RUSH, RUSH + 0.7));
    (up * 5.2 + (t * 11.0).sin() * 0.18 * up) * (1.0 - down)
}

/// Where the jets are, and how big.
fn spouts(n: usize, stage: Stage) -> (Vec3, f32) {
    match stage {
        Hole => (Vec3::ZERO, 1.0),
        Line => (v(if n % 2 == 0 { -POST } else { POST }, 0.0, 0.0), 1.25),
    }
}

fn coin(n: usize, t: f32, stage: Stage) -> Option<Transform> {
    let (from, big) = spouts(n, stage);
    // One round of its life after another, as long as the jet runs.
    let life = 1.45 + rnd(n, 1) * 0.5;
    let first = 0.34 + n as f32 / COINS as f32 * life;
    let round = ((t - first) / life).floor();
    if round < 0.0 {
        return None;
    }
    let born = first + round * life;
    if born > RUSH + 0.1 {
        // The last ones are still in the air.
        return None;
    }
    let age = t - born;
    let a = n as f32 * 2.399 + round * 1.7;
    // Up in the jet, then out of the top of it.
    let rise = 0.30;
    let top = jet(born + rise).max(1.0) * (0.72 + 0.28 * rnd(n, 2));
    let mut p = if age < rise {
        let r = 0.42 * (n as f32 * 0.7).sin();
        v(a.cos() * r, -2.4 + (top + 2.4) * (age / rise), a.sin() * r)
    } else {
        let f = age - rise;
        let out = 1.0 + rnd(n, 3) * 2.6;
        v(a.cos() * (0.3 + out * f), top + 3.2 * f - 8.5 * f * f, a.sin() * (0.3 + out * f))
    };
    let mut size = 1.0;
    if p.y < 0.12 && age > rise {
        // Lies there for a moment, unless it went back in.
        let r = p.x.abs().max(p.z.abs());
        if stage == Hole && r < sim::HOLE_HALF_SIZE {
            if p.y < -2.6 { return None }
        } else {
            size = part(age, life, life - 0.25);
            p.y = 0.12;
        }
    }
    let flat = p.y <= 0.12 && age > rise && size < 1.0;
    let turn = if flat { Quat::from_rotation_x(PI / 2.0) } else { Quat::from_rotation_y(a + t * 7.0) * Quat::from_rotation_x(t * (5.0 + rnd(n, 4) * 6.0)) };
    // At the line they fall beside the road.
    if p.x * from.x < 0.0 {
        p.x *= 0.12;
    }
    at(from + p * big, size * big).map(|p| p.with_rotation(turn))
}

/// A coin of radius 1 that looks at both sides of z.
fn gold(m: &mut Shape, sides: usize) {
    let edge = [(0.0, -0.09), (0.80, -0.09), (0.83, -0.13), (1.0, -0.11), (1.0, 0.11), (0.83, 0.13), (0.80, 0.09), (0.0, 0.09)];
    let mut flat = Shape::new();
    flat.surface(crate::art::Surface::Paint);
    flat.lathe(Vec3::ZERO, &edge, sides, |i| if i == 0 || i == 6 { 0xF7C93E } else if i == 3 { 0xC98A1E } else { 0xE9A92A });
    m.add(&flat, Transform::from_rotation(Quat::from_rotation_x(PI / 2.0)));
}

pub static GEYSER: Blast = Blast {
    seconds: 5.6,
    pieces: &[
        piece(COINS, |m, _| {
            let mut one = Shape::new();
            gold(&mut one, 12);
            m.add(&one, Transform::from_scale(Vec3::splat(0.30)));
        }, coin),
        // What pushes them up.
        piece(10, |m, _| {
            m.glowing();
            m.lathe(Vec3::ZERO, &[(0.55, 0.0), (0.72, 0.5), (0.60, 1.0)], 10, |_| 0xFFE27A);
        }, |n, t, s| {
            let count = if s == Hole { 10 } else { 5 };
            let (from, big) = spouts(n, s);
            let i = if s == Hole { n } else { n / 2 };
            let top = jet(t);
            let u = ((i as f32 + (t * 6.0).fract()) / count as f32).min(1.0);
            let low = if s == Hole { -2.6 } else { -0.5 };
            let y = low + (top - low) * u;
            let wide = 1.0 - u * 0.35 + (t * 19.0 + i as f32 * 2.0).sin() * 0.10;
            (top > 0.1).then(|| Transform::from_translation(from + v(0.0, y, 0.0) * big).with_scale(v(wide, (top - low) / count as f32 * 1.05, wide) * big))
        }),
        // The ball sits on top of it like a king, and has the crown for it.
        piece(1, |m, color| {
            ball(m, color);
            let crown = [(0.50, 0.60), (0.56, 0.86)];
            m.surface(crate::art::Surface::Paint).lathe(Vec3::ZERO, &crown, 18, |_| 0xF7C93E);
            let inside = [(0.55, 0.86), (0.49, 0.60)];
            m.lathe(Vec3::ZERO, &inside, 18, |_| 0xB97A1A);
            for i in 0..6 {
                let turn = Quat::from_rotation_y(i as f32 / 6.0 * TAU);
                let (a, b, c) = (turn * v(0.55, 0.84, -0.24), turn * v(0.55, 0.84, 0.24), turn * v(0.64, 1.28, 0.0));
                m.tri(a, c, b, 0xF7C93E).tri(a, b, c, 0xB97A1A);
                m.blob(c, Vec3::splat(0.075), 0.0, 0, if i % 2 == 0 { TEAL } else { CREAM });
            }
        }, |_, t, s| {
            let y = if t < 0.4 { -2.0 } else { jet(t) + 0.75 };
            let lost = part(t, RUSH, RUSH + 0.3);
            let wobble = (t * 3.7).sin() * 0.16;
            (s == Hole && t < RUSH + 0.75).then(|| {
                Transform::from_xyz((t * 2.9).sin() * 0.30, y - lost * lost * 1.2, 0.0)
                    .with_rotation(Quat::from_rotation_z(wobble) * Quat::from_rotation_y((t * 1.6).sin() * 0.8))
            })
        }),
        // And at last the big one.
        piece(2, |m, _| {
            gold(m, 30);
            for turn in [0.0, PI] {
                let mut flag = Shape::new();
                flag.lit();
                flag.cube(v(-0.18, 0.02, 0.105), v(0.07, 0.98, 0.04), 0x9A5F12);
                flag.tri(v(-0.15, 0.50, 0.125), v(-0.15, 0.06, 0.125), v(0.42, 0.28, 0.125), 0x9A5F12);
                flag.cube(v(-0.02, -0.48, 0.105), v(0.62, 0.07, 0.04), 0x9A5F12);
                m.add(&flag, Transform::from_rotation(Quat::from_rotation_y(turn)));
            }
        }, |n, t, s| {
            if s == Hole && n > 0 {
                return None;
            }
            let u = t - 1.75;
            let (from, _) = spouts(n, s);
            let y = -2.0 + 13.2 * u - 5.0 * u * u;
            let side = if s == Hole { 2.7 } else { 0.0 };
            (u > 0.0 && y > -2.6).then(|| {
                let size = 1.55;
                // Hangs in the air for a moment and shows itself.
                Transform::from_translation(from + v(side * part(u, 0.0, 0.8), y, 1.2))
                    .with_rotation(Quat::from_rotation_y(u * 7.5 + 0.6))
                    .with_scale(Vec3::splat(size))
            })
        }),
        piece(14, |m, _| {
            m.glowing();
            star(m, 4, 0.14, 0.0, 0xFFF9D8);
        }, |i, t, s| {
            let k = (t * 2.2 + rnd(i, 1) * 3.0).fract();
            let turn = (t * 2.2 + rnd(i, 1) * 3.0).floor() as i32;
            let (from, big) = spouts(i, s);
            let on = part(t, 0.6, 0.8) * (1.0 - part(t, RUSH, RUSH + 0.6));
            let p = v(rnd(i, 20 + turn) * 5.0 - 2.5, rnd(i, 60 + turn) * 6.0 + 0.6, 1.0 + rnd(i, 90 + turn));
            at(from + p * big, (k * PI).sin() * 0.42 * on)
        }),
    ],
    cues: &[
        (0.00, shows::rumble), (0.34, shows::gush), (0.55, shows::coins), (0.95, shows::coins), (1.35, shows::coins), (1.75, shows::big_coin),
        (2.10, shows::coins), (2.6, shows::coins), (3.1, shows::coins), (3.65, shows::coins), (3.95, shows::till),
    ],
};

// ----------------------------------------------------- What everybody has

/// Foil that is shot out of the hole, hangs in the air for a moment and flutters down around it.
/// Each piece slows down by itself, so that it is quick at first and then only sinks.
fn foil(i: usize, k: i32, t: f32) -> Option<Transform> {
    const DRAG: f32 = 2.1;
    let t = t - rnd(i, k) * 0.16;
    if t < 0.0 {
        return None;
    }
    let a = i as f32 * 2.399 + rnd(i, k + 1);
    let (up, out) = (9.0 + rnd(i, k + 2) * 13.0, 1.0 + rnd(i, k + 3) * 8.0);
    let sink = 1.7 + rnd(i, k + 4) * 1.0;
    let slowed = (1.0 - (-DRAG * t).exp()) / DRAG;
    // It sways more the slower it is.
    let sway = part(t, 0.5, 1.3) * 0.38;
    let beat = t * (3.0 + rnd(i, k + 5) * 1.6) + a;
    let mut p = v(a.cos() * out * slowed + beat.sin() * sway, -1.7 + (up + sink) * slowed - sink * t, a.sin() * out * slowed + (beat * 0.8).cos() * sway);
    let mut turn = Quat::from_euler(EulerRot::YXZ, a + t * 2.0, beat * 2.1, t * (4.0 - 2.5 * part(t, 0.3, 1.4)));
    let hole = p.x.abs() < sim::HOLE_HALF_SIZE && p.z.abs() < sim::HOLE_HALF_SIZE;
    if p.y < 0.1 && t > 0.6 {
        if hole {
            return None;
        }
        // What has come down lies flat.
        p.y = 0.1 + rnd(i, k + 6) * 0.03;
        turn = Quat::from_euler(EulerRot::YXZ, a, PI / 2.0, 0.0);
    }
    at(p, (0.8 + rnd(i, k + 7) * 0.45) * (1.0 - part(t, 3.5, 4.0))).map(|p| p.with_rotation(turn))
}

/// A bit of foil with a fold down its middle, bright on one side and darker on the other. It is as bright at night.
fn leaf(m: &mut Shape, (wide, high): (f32, f32), bright: [Rgb; 2], dark: [Rgb; 2]) {
    m.glowing();
    let p = |x: f32, y: f32| v(x * wide, y * high, 0.18 * wide * (1.0 - 2.0 * x.abs()));
    for (i, (a, b)) in [(-0.5, 0.0), (0.0, 0.5)].into_iter().enumerate() {
        let [a, b, c, d] = [p(a, -0.5), p(b, -0.5), p(b, 0.5), p(a, 0.5)];
        m.quad(a, b, c, d, bright[i]).quad(b, a, d, c, dark[i]);
    }
}

pub static FOIL: Blast = Blast {
    seconds: 4.2,
    pieces: &[
        piece(64, |m, _| leaf(m, (0.32, 0.46), [0xFFDC68, 0xFFC73C], [0xEBA62E, 0xDB9226]), |i, t, _| foil(i, 10, t)),
        piece(26, |m, _| leaf(m, (0.26, 0.38), [CREAM, 0xFCE6BC], [0xF6CE7C, 0xEFC069]), |i, t, _| foil(i, 40, t)),
        piece(12, |m, _| {
            for (turn, color) in [(0.0, 0xFFE27A), (PI, 0xF2B233)] {
                let mut side = Shape::new();
                side.glowing();
                star(&mut side, 5, 0.46, 0.02, color);
                m.add(&side, Transform::from_rotation(Quat::from_rotation_x(turn)).with_scale(Vec3::splat(0.38)));
            }
        }, |i, t, _| foil(i, 70, t)),
    ],
    // The cup and those who watch are heard already.
    cues: &[],
};
