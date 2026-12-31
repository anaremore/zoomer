//! Clothes that go together: a leather jacket, torn jeans and tall boots, and the uniform of the police.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::super::{
    fine,
    parts::{Kit, WHITE, dim, mix, v},
    rig::{Joint, LEGS},
};
use super::{Cloth, Cut, Hoop, INSIDE, SHIRT, Shell, boot_foot, close, collar, cut, hips, hoop, long_legs, long_sleeves, put, round, sew, trousers, wrap};
use crate::art::{Rgb, Shape, scatter};

const METAL: Rgb = 0xC9C7D6;
const LEATHER: Rgb = 0x2B2347;
/// How high tall boots are, as a share of the shin that is left above them.
pub const TALL: f32 = 0.36;

// ------------------------------------------------------------------- Tools

/// A face that looks out this way, whichever way around its corners are.
fn face(m: &mut Shape, [a, b, c, d]: [Vec3; 4], out: Vec3, color: Rgb) {
    if (c - a).cross(d - b).dot(out) > 0.0 { m.quad(a, b, c, d, color) } else { m.quad(d, c, b, a, color) };
}

/// A strap on the shoulder, from under the collar to over the arm. It lies on whatever is highest there, and is pulled
/// straight in between. The arm turns under it. Gives the places on it, by how far out and how far back.
struct Strap {
    heights: [[f32; Self::STEPS + 1]; 3],
    from: f32,
    to: f32,
    half: f32,
    side: f32,
}

impl Strap {
    const STEPS: usize = 12;

    fn of(kit: &Kit, on: &Shell, side: f32, half: f32) -> Self {
        let (f, r) = (kit.frame, kit.frame.arm_radius + super::CAP);
        let (from, to) = (on.ring(f.torso + 0.027).x, f.shoulders + r * 0.25);
        let heights = [-1.0, 0.0, 1.0].map(|b| {
            let back = b * half;
            let own: [f32; Self::STEPS + 1] = std::array::from_fn(|i| {
                let x = from.lerp(to, i as f32 / Self::STEPS as f32);
                let arm = f.torso - 0.05 + (r * r - (x - f.shoulders).powi(2) - back * back).max(0.0).sqrt();
                // The highest place of the cloth that is as wide.
                let (mut cloth, mut above) = (f.torso - 0.080, f.torso + 0.046);
                for _ in 0..12 {
                    let y = (cloth + above) / 2.0;
                    let h = on.ring(y);
                    let wide = h.x * (1.0 - ((back - h.at.y) / h.z).clamp(-0.9, 0.9).powi(2)).sqrt();
                    *(if wide >= x { &mut cloth } else { &mut above }) = y;
                }
                cloth.max(arm)
            });
            std::array::from_fn(|i| {
                let over = |a: usize, b: usize| if a == b { own[a] } else { own[a].lerp(own[b], (i - a) as f32 / (b - a) as f32) };
                (0..=i).flat_map(|a| (i..=Self::STEPS).map(move |b| (a, b))).map(|(a, b)| over(a, b)).fold(f32::MIN, f32::max)
            })
        });
        Self { heights, from, to, half, side }
    }

    /// `t` is 0 at the collar and 1 over the arm, and `b` from -1 in front to 1 behind.
    fn at(&self, t: f32, b: f32, out: f32) -> Vec3 {
        let far = t * Self::STEPS as f32;
        let i = (far as usize).min(Self::STEPS - 1);
        let row = |r: usize| self.heights[r][i].lerp(self.heights[r][i + 1], far - i as f32);
        let y = if b < 0.0 { row(1).lerp(row(0), -b) } else { row(1).lerp(row(2), b) };
        v(self.side * self.from.lerp(self.to, t), y + out, b * self.half)
    }

    fn cloth(&self, m: &mut Shape, thick: f32, color: Rgb) {
        let mut it = Shape::new();
        const ACROSS: [(f32, bool); 5] = [(-1.0, false), (-1.0, true), (0.0, true), (1.0, true), (1.0, false)];
        // Its end is round.
        let rows: Vec<Vec<Vec3>> = (0..=Self::STEPS + 1).map(|i| {
            let (t, k) = if i > Self::STEPS { (1.0, 0.62) } else { (i as f32 / Self::STEPS as f32 * 0.93, 1.0) };
            ACROSS.iter().map(|&(b, up)| self.at(t, b * k, if up { thick } else { -0.004 })).collect()
        }).collect();
        for pair in rows.windows(2) {
            for (k, way) in [Vec3::NEG_Z, Vec3::Y, Vec3::Y, Vec3::Z].into_iter().enumerate() {
                face(&mut it, [pair[0][k], pair[0][k + 1], pair[1][k + 1], pair[1][k]], way, color);
            }
        }
        let end = &rows[rows.len() - 1];
        let low = self.at(1.0, 0.0, -0.004);
        face(&mut it, [end[0], end[1], end[2], low], Vec3::X * self.side, color);
        face(&mut it, [low, end[2], end[3], end[4]], Vec3::X * self.side, color);
        it.soften();
        m.add(&it, Transform::IDENTITY);
    }

    /// What sits on it there, and points away from it.
    fn stand(&self, t: f32, b: f32, out: f32) -> Transform {
        let along = self.at((t + 0.05).min(1.0), b, 0.0) - self.at((t - 0.05).max(0.0), b, 0.0);
        let across = self.at(t, (b + 0.2).min(1.0), 0.0) - self.at(t, (b - 0.2).max(-1.0), 0.0);
        let way = along.cross(across).normalize_or(Vec3::Y);
        let way = if way.y < 0.0 { -way } else { way };
        Transform::from_translation(self.at(t, b, 0.0) + way * out).with_rotation(Quat::from_rotation_arc(Vec3::Y, way))
    }
}

/// A shield, so high and so thick, that looks where -Z of `place` does. On a cap there is a ball on a tee in it.
pub fn shield(m: &mut Shape, place: Transform, size: f32, thick: f32, gold: Rgb, ball: bool) {
    const HALF: [(f32, f32); 8] = [(0.0, 0.50), (0.14, 0.44), (0.27, 0.42), (0.40, 0.46), (0.43, 0.16), (0.38, -0.10), (0.24, -0.34), (0.0, -0.50)];
    let mut outline: Vec<Vec2> = HALF.iter().map(|&(x, y)| vec2(x, y) * size).collect();
    outline.extend(HALF[1..7].iter().rev().map(|&(x, y)| vec2(-x, y) * size));
    let row = |k: f32, out: f32| -> Vec<Vec3> { outline.iter().map(|p| (*p * k).extend(-out)).collect() };
    let rows = [row(1.0, -0.006), row(1.0, thick * 0.45), row(0.88, thick), row(0.80, thick), row(0.74, thick * 0.55)];
    let mut it = Shape::new();
    let n = outline.len();
    let inner = if ball { dim(gold, 0.62) } else { dim(gold, 0.86) };
    for (r, pair) in rows.windows(2).enumerate() {
        for i in 0..n {
            let j = (i + 1) % n;
            let way = (outline[i] + outline[j]).extend(0.0).normalize();
            let out = match r { 0 => way, 3 => -Vec3::Z * 2.0 - way, _ => way - Vec3::Z * 2.0 };
            face(&mut it, [pair[0][i], pair[0][j], pair[1][j], pair[1][i]], out, if r == 3 { inner } else { gold });
        }
    }
    let middle = v(0.0, 0.0, -thick * 0.55);
    for i in 0..n {
        let (a, b) = (rows[4][i], rows[4][(i + 1) % n]);
        if (a - middle).cross(b - middle).z < 0.0 { it.tri(middle, a, b, inner) } else { it.tri(middle, b, a, inner) };
    }
    if ball {
        // The cup of the tee is right below the ball.
        let front = -thick * 0.62;
        fine::tress(&mut it, &[(v(0.0, -0.34 * size, front), 0.022 * size, 0.05 * size), (v(0.0, -0.12 * size, front), 0.035 * size, 0.06 * size), (v(0.0, -0.04 * size, front), 0.10 * size, 0.07 * size)], Vec3::NEG_Z, 8, WHITE);
        fine::puff(&mut it, v(0.0, 0.12 * size, front), v(0.155, 0.155, 0.11) * size, (7, 12), WHITE);
    }
    m.add(&it, place);
}

// -------------------------------------------------------------------- Punk

/// Worn open over a shirt, with wide lapels, zippers and studs on the shoulders.
pub(super) fn leather(kit: &mut Kit, cloth: Cloth) {
    let (color, under) = (cloth.a, cloth.b);
    let y = kit.frame.torso;
    // The shirt.
    let shirt = cut(kit, SHIRT);
    let mut m = wrap(&shirt.0, 20, [under, dim(under, INSIDE)], |_, _| under);
    let own = shirt.0[shirt.0.len() - 1];
    let neck: Vec<_> = [(0.008, 0.022), (0.006, 0.036), (-0.004, 0.046), (-0.012, 0.042)].map(|(out, up)| Hoop { y: y + up, ..own.more(out) }).to_vec();
    m.add(&wrap(&neck, 20, [dim(under, 0.84), dim(under, INSIDE)], |_, _| dim(under, 0.84)), Transform::IDENTITY);

    let whole = cut(kit, Cut { hangs: true, loose: 0.018, neck: 0.036 });
    let hem = 0.036;
    let mut rows = vec![whole.ring(hem), whole.ring(hem + 0.030)];
    // Thick enough to lie over the shirt on the shoulders, too.
    rows.extend(whole.0.iter().filter(|h| h.y > hem + 0.045).map(|h| Hoop { y: h.y + 0.0072 * ((h.y - y + 0.085) / 0.05).clamp(0.0, 1.0), ..*h }));
    // Half of how far it is open. It never closes.
    let open = |at: f32| 0.052 + 0.014 * ((at / y - 0.45) / 0.55).clamp(0.0, 1.0);
    const STEPS: usize = 26;
    let row = |h: &Hoop, out: f32| -> Vec<Vec3> {
        let gap = (open(h.y) / h.x).min(0.95).asin();
        (0..=STEPS).map(|i| h.point(FRAC_PI_2 + gap + (TAU - 2.0 * gap) * i as f32 / STEPS as f32, out)).collect()
    };
    let (outer, inner): (Vec<_>, Vec<_>) = rows.iter().map(|h| (row(h, 0.0), row(h, -0.008))).unzip();
    let mut coat = Shape::new();
    let band = dim(color, 0.84);
    for r in 0..rows.len() - 1 {
        for i in 0..STEPS {
            coat.quad(outer[r][i], outer[r][i + 1], outer[r + 1][i + 1], outer[r + 1][i], if r == 0 { band } else { color });
            coat.quad(inner[r][i + 1], inner[r][i], inner[r + 1][i], inner[r + 1][i + 1], dim(color, INSIDE));
        }
        for (i, way) in [(0, Vec3::X), (STEPS, Vec3::NEG_X)] {
            face(&mut coat, [outer[r][i], outer[r + 1][i], inner[r + 1][i], inner[r][i]], way, band);
        }
    }
    let last = rows.len() - 1;
    for i in 0..STEPS {
        face(&mut coat, [outer[0][i], outer[0][i + 1], inner[0][i + 1], inner[0][i]], Vec3::NEG_Y, band);
        face(&mut coat, [outer[last][i], outer[last][i + 1], inner[last][i + 1], inner[last][i]], Vec3::Y, band);
    }
    coat.soften();
    m.add(&coat, Transform::IDENTITY);

    let coat = Shell(rows);
    let lapel = mix(color, WHITE, 0.15);
    for side in [-1.0, 1.0] {
        let at = |t: f32, from: f32, to: f32| (y * t, side * (open(y * t) + from), side * (open(y * t) + to));
        // Half of a zipper on each edge, and one on the pocket.
        coat.patch(&mut m, &[(hem + 0.006, side * (open(hem) + 0.0022), side * (open(hem) + 0.0112)), at(0.50, 0.0022, 0.0112)], 0.0035, METAL);
        coat.patch(&mut m, &[at(0.20, 0.030, 0.042), at(0.36, 0.062, 0.074)], 0.0035, METAL);
        // The lapels are cut in twice, as they should be.
        let cloth = [at(0.46, -0.002, 0.006), at(0.60, -0.003, 0.034), at(0.745, -0.003, 0.066), at(0.785, -0.003, 0.034), at(0.90, -0.003, 0.040), at(1.00, -0.003, 0.034)];
        coat.patch(&mut m, &cloth, 0.011, lapel);
        coat.button(&mut m, (side * (open(y * 0.725) + 0.048), y * 0.725), 0.0060, 0.0095, METAL);
    }
    for side in [-1.0, 1.0] {
        let strap = Strap::of(kit, &coat, side, 0.027);
        strap.cloth(&mut m, 0.0085, lapel);
        for t in [0.30, 0.52, 0.74, 0.92] {
            for b in [-0.48, 0.48] {
                let mut stud = Shape::new();
                stud.lathe(Vec3::ZERO, &[(0.0085, -0.004), (0.0080, 0.0015), (0.0, 0.0100)], 4, |_| METAL);
                m.add(&stud, strap.stand(t, b, 0.0085));
            }
        }
    }
    put(kit, Joint::Torso, &m);
    long_sleeves(kit, 0.005, (lapel, 0.003, 0.84, 0.95), cloth.plain());
    // Leather is stiff, so its edge doesn't lie down all the way.
    let lifted = Shell(coat.0.iter().map(|h| Hoop { y: h.y + 0.0040, ..*h }).collect());
    collar(kit, &lifted, (0.80, 0.020), lapel);
}

/// A hole in a leg: how high, how far to the side, and half its size.
type Hole = (f32, f32, Vec2);

/// A trouser leg with a hole in it: a frayed edge, and the skin a little further in. Threads go across.
fn torn_leg(hoops: &[Hoop], hole: Option<Hole>, seed: i32, (color, hem, skin): (Rgb, usize, Rgb), ends: [Rgb; 2]) -> Shape {
    const SIDES: usize = 28;
    let tint = |i: usize| if i < hem { dim(color, 0.88) } else { color };
    let Some((high, x, half)) = hole else {
        return wrap(hoops, SIDES, ends, |i, _| tint(i));
    };
    let shell = Shell(hoops.to_vec());
    // What is left out for it lies between these heights, and this far around.
    let (low, top) = (high - half.y * 1.6, high + half.y * 1.6);
    let mut rows: Vec<Hoop> = hoops.iter().filter(|h| h.y < low - 0.004).copied().collect();
    const STEPS: usize = 5;
    let first = rows.len();
    rows.extend((0..=STEPS).map(|i| shell.ring(low.lerp(top, i as f32 / STEPS as f32))));
    rows.extend(hoops.iter().filter(|h| h.y > top + 0.004).copied());
    let points: Vec<Vec<Vec3>> = rows.iter().map(|h| h.points(SIDES)).collect();
    let ring = shell.ring(high);
    let reach = ((half.x * 1.5 / ring.x).min(0.95).asin() / TAU * SIDES as f32).ceil() as usize;
    let (from, to) = (SIDES / 4 - reach, SIDES / 4 + reach);
    let mut m = Shape::new();
    for r in 0..rows.len() - 1 {
        for k in 0..SIDES {
            if !((first..first + STEPS).contains(&r) && (from..to).contains(&k)) {
                let n = (k + 1) % SIDES;
                m.quad(points[r][k], points[r][n], points[r + 1][n], points[r + 1][k], tint(r));
            }
        }
    }
    close(&mut m, &points, ends);
    // Once around what was left out.
    let mut around: Vec<Vec3> = (from..to).map(|k| points[first][k]).collect();
    around.extend((first..first + STEPS).map(|r| points[r][to]));
    around.extend((from + 1..=to).rev().map(|k| points[first + STEPS][k]));
    around.extend((first + 1..=first + STEPS).rev().map(|r| points[r][from]));
    let n = around.len();
    let turn: Vec<Vec2> = around.iter().map(|p| (vec2(p.x - x, p.y - high) / half).normalize()).collect();
    let ring = |far: &dyn Fn(usize) -> f32, out: f32| -> Vec<Vec3> {
        (0..n).map(|i| {
            let p = turn[i] * half * far(i);
            let (at, way) = shell.on(x + p.x, high + p.y, -1.0);
            at + way * out
        }).collect()
    };
    // Torn across, so it has corners, and is wider at one end. Every other tooth is longer.
    let ragged = |i: usize| {
        let d = Vec2::from_angle(0.16).rotate(turn[i]);
        let corners = (d.x.abs().powi(5) + d.y.abs().powi(5)).powf(-0.2);
        let slant = 1.0 + 0.16 * d.x * d.y.signum() * if seed > 5 { -1.0 } else { 1.0 };
        corners.min(1.16) * slant * (0.90 + 0.14 * (scatter(i as i32, seed) - 0.5) + if i.is_multiple_of(2) { 0.05 } else { -0.05 })
    };
    let pale = mix(color, WHITE, 0.42);
    let rings = [
        (around.clone(), color),
        (ring(&|i| ragged(i) + 0.13, 0.0004), color),
        (ring(&ragged, 0.0016), pale),
        (ring(&|i| ragged(i) * 0.97, -0.0060), dim(skin, 0.74)),
        (ring(&|_| 0.50, -0.0060), skin),
        (ring(&|_| 0.0, -0.0060), skin),
    ];
    for pair in rings.windows(2) {
        for i in 0..n {
            let k = (i + 1) % n;
            face(&mut m, [pair[0].0[i], pair[0].0[k], pair[1].0[k], pair[1].0[i]], Vec3::NEG_Z, pair[1].1);
        }
    }
    m.soften();
    for (up, tilt) in [(0.36, 0.0016), (-0.24, -0.0020)] {
        let wide = half.x * 0.90;
        let thread = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|t: f32| {
            let (at, way) = shell.on(x + t * wide, high + up * half.y + t * tilt, -1.0);
            (at - way * 0.0006, 0.0015, 0.0015)
        });
        fine::tress(&mut m, &thread, Vec3::NEG_Z, 5, mix(color, WHITE, 0.72));
    }
    m
}

/// Torn above one knee and below the other, with a patch that somebody sewed on, and studs on the belt.
pub(super) fn torn(kit: &mut Kit, cloth: Cloth, boot: f32) {
    let (color, patch, skin) = (cloth.a, cloth.b, kit.skin);
    hips(kit, cloth.plain());
    fine::belt_on(kit, LEATHER);
    let (w, r, flat) = (kit.frame.waist, kit.frame.leg_radius, fine::behind(kit));
    let belt = hoop(0.010, w.0 + 0.0232, w.1.max(r) - flat + 0.0232).back(-flat);
    let mut m = Shape::new();
    for i in 0..18 {
        let a = (i as f32 + 0.5) / 18.0 * TAU;
        // Not under the buckle.
        if (a - FRAC_PI_2).abs() > 0.40 {
            let mut stud = Shape::new();
            stud.lathe(Vec3::ZERO, &[(0.0085, -0.004), (0.0080, 0.0015), (0.0, 0.0065)], 4, |_| METAL);
            let way = (belt.point(a, 0.01) - belt.point(a, 0.0)).normalize();
            m.add(&stud, Transform::from_translation(belt.point(a, 0.0)).with_rotation(Quat::from_rotation_arc(Vec3::Y, way)));
        }
    }
    put(kit, Joint::Hips, &m);
    let (thigh_long, shin_long) = (kit.frame.thigh, kit.frame.shin);
    let [upper, lower] = long_legs(kit, 0.925, boot);
    let hem = if boot > 0.0 { 0 } else { 2 };
    for (thigh, shin, _, side) in LEGS {
        let (above, below) = if side > 0.0 { (Some((-thigh_long * 0.74, 0.004, vec2(0.040, 0.022))), None) } else { (None, Some((-shin_long * 0.23, -0.004, vec2(0.036, 0.018)))) };
        put(kit, thigh, &torn_leg(&upper, above, 3, (color, 0, skin), [color; 2]));
        put(kit, shin, &torn_leg(&lower, below, 11, (color, hem, skin), [dim(color, INSIDE), color]));
    }
    // It is sewn on with large stitches, a little askew.
    let shell = Shell(upper);
    let (middle, half) = (-thigh_long * 0.50, 0.026);
    let turn = Vec2::from_angle(0.12);
    let mut m = Shape::new();
    const CELLS: usize = 4;
    let at = |x: f32, y: f32, out: f32| {
        let p = turn.rotate(vec2(x, y));
        let (at, way) = shell.on(p.x - 0.006, middle + p.y, -1.0);
        at + way * out
    };
    let grid = |k: usize| (k as f32 / CELLS as f32 * 2.0 - 1.0) * half;
    for i in 0..CELLS {
        for k in 0..CELLS {
            let p = [(k, i), (k + 1, i), (k + 1, i + 1), (k, i + 1)].map(|(x, y)| at(grid(x), grid(y), 0.0030));
            face(&mut m, p, Vec3::NEG_Z, patch);
        }
        for s in [-1.0, 1.0] {
            let (a, b) = (grid(i), grid(i + 1));
            face(&mut m, [at(a, s * half, 0.003), at(b, s * half, 0.003), at(b, s * half, -0.003), at(a, s * half, -0.003)], Vec3::Y * s, dim(patch, 0.85));
            face(&mut m, [at(s * half, a, 0.003), at(s * half, b, 0.003), at(s * half, b, -0.003), at(s * half, a, -0.003)], Vec3::X * s, dim(patch, 0.85));
        }
    }
    m.soften();
    for s in [-1.0, 1.0] {
        for t in [-0.62, 0.0, 0.62] {
            for flip in [false, true] {
                let p = |far: f32| if flip { at(t * half, s * far, 0.0030) } else { at(s * far, t * half, 0.0030) };
                fine::tress(&mut m, &[(p(half - 0.007), 0.0016, 0.0016), (p(half + 0.006), 0.0016, 0.0016)], Vec3::NEG_Z, 5, WHITE);
            }
        }
    }
    put(kit, LEGS[0].0, &m);
}

/// Laced all the way up to the calf.
pub(super) fn tall_boots(kit: &mut Kit, color: Rgb, laces: Rgb) {
    let (shin, r) = (kit.frame.shin, kit.frame.leg_radius);
    let dark = dim(color, 0.80);
    let mut foot_shape = boot_foot(color, 0x241D3A, None);
    let top = -shin * TALL;
    // As the leg in it: narrow at the ankle, and with a calf.
    let rows = [
        round(-shin - 0.006, 0.050_f32.max(r * 0.70)).back(-0.004),
        round(-shin * 0.90, r * 0.74),
        round(-shin * 0.74, r * 0.78).back(0.002),
        round(-shin * 0.56, r * 0.90).back(0.006),
        round(top - 0.024, r * 0.96).back(0.007),
        round(top - 0.022, r * 0.96 + 0.004).back(0.007),
        round(top - 0.010, r * 0.96 + 0.007).back(0.007),
        round(top, r * 0.96 + 0.004).back(0.007),
        round(top + 0.001, r * 0.96 - 0.004).back(0.007),
    ];
    let mut shaft = wrap(&rows, 16, [color, dim(color, INSIDE)], |i, _| if i > 3 { dark } else { color });
    let shell = Shell(rows.to_vec());
    let lace = |m: &mut Shape, a: Vec3, b: Vec3, c: Vec3| fine::tress(m, &[(a, 0.0032, 0.0032), (b, 0.0032, 0.0032), (c, 0.0032, 0.0032)], Vec3::NEG_Z, 5, laces);
    const CROSSES: usize = 5;
    let (low, high) = (-shin * 0.90, top - 0.034);
    let up = |i: usize| low.lerp(high, i as f32 / CROSSES as f32);
    let on = |x: f32, y: f32| {
        let (at, way) = shell.on(x, y, -1.0);
        at + way * 0.0012
    };
    for i in 0..CROSSES {
        for side in [-1.0, 1.0] {
            lace(&mut shaft, on(side * 0.021, up(i)), on(0.0, (up(i) + up(i + 1)) / 2.0), on(-side * 0.021, up(i + 1)));
        }
    }
    // The last one is straight.
    lace(&mut shaft, on(-0.022, high), on(0.0, high), on(0.022, high));
    super::laces(&mut foot_shape, &[(0.014, -0.138), (0.027, -0.108)], laces);
    for (_, calf, foot, _) in LEGS {
        put(kit, foot, &foot_shape);
        put(kit, calf, &shaft);
    }
}

// ------------------------------------------------------------------ Police

/// With two pockets, flaps on the shoulders and a shield on the chest.
pub(super) fn uniform_shirt(kit: &mut Kit, cloth: Cloth) {
    let (color, gold) = (cloth.a, cloth.b);
    let (body, y) = (cut(kit, SHIRT), kit.frame.torso);
    let (dark, light) = (dim(color, 0.76), mix(color, WHITE, 0.10));
    let mut m = wrap(&body.0, 20, [color, dim(color, INSIDE)], |_, _| color);
    body.patch(&mut m, &[(0.044, 0.015, -0.015), (y + 0.012, 0.015, -0.015)], 0.004, dim(color, 0.86));
    for t in [0.20, 0.38, 0.56, 0.74, 0.90] {
        body.button(&mut m, (0.0, y * t), 0.0070, 0.005, gold);
    }
    let out = kit.frame.chest.0 * 0.44;
    for side in [-1.0, 1.0] {
        let at = |up: f32, half: f32| (y * up, side * (out - half), side * (out + half));
        body.patch(&mut m, &[at(0.545, 0.022), at(0.570, 0.034), at(0.710, 0.034)], 0.0045, light);
        body.patch(&mut m, &[at(0.655, 0.006), at(0.685, 0.036), at(0.730, 0.037)], 0.0095, dark);
        body.button(&mut m, (side * out, y * 0.682), 0.0055, 0.0085, gold);
        let strap = Strap::of(kit, &body, side, 0.023);
        strap.cloth(&mut m, 0.0090, dark);
        let mut button = Shape::new();
        button.lathe(Vec3::ZERO, &[(0.0062, -0.002), (0.0062, 0.003), (0.0038, 0.0050), (0.0, 0.0054)], 9, |_| gold);
        m.add(&button, strap.stand(0.36, 0.0, 0.0090));
    }
    let (at, way) = body.on(-out, y * 0.815, -1.0);
    shield(&mut m, Transform::from_translation(at).looking_to(way, Vec3::Y), 0.056, 0.009, gold, true);
    put(kit, Joint::Torso, &m);
    long_sleeves(kit, 0.0, (dark, 0.004, 0.82, 0.95), cloth.plain());
    collar(kit, &body, (0.15, 0.058), light);
}

/// With a crease and a stripe. `gear` is whether nothing hangs over the belt that a radio would come through.
pub(super) fn uniform_trousers(kit: &mut Kit, cloth: Cloth, boot: f32, gear: bool) {
    let (color, gold) = (cloth.a, cloth.b);
    trousers(kit, cloth.plain(), LEATHER, 0.94, boot);
    let (w, r, flat) = (kit.frame.waist, kit.frame.leg_radius, fine::behind(kit));
    // The usual buckle, only of brass.
    let mut m = Shape::new();
    let z = -w.1 - 0.0262;
    for (at, size) in [(v(0.0, 0.029, z), v(0.069, 0.0125, 0.010)), (v(0.0, -0.011, z), v(0.069, 0.0125, 0.010)), (v(-0.028, 0.009, z), v(0.0125, 0.031, 0.010)), (v(0.028, 0.009, z), v(0.0125, 0.031, 0.010)), (v(0.004, 0.009, z), v(0.044, 0.0100, 0.0095))] {
        m.cube(at, size, gold);
    }
    if gear {
        let belt = hoop(0.0, w.0 + 0.022, w.1.max(r) - flat + 0.022).back(-flat);
        let pouch = mix(LEATHER, WHITE, 0.10);
        for side in [-1.0, 1.0] {
            let a = FRAC_PI_2 - side * 0.92;
            let way = (belt.point(a, 0.01) - belt.point(a, 0.0)).normalize();
            let place = Transform::from_translation(belt.point(a, 0.0)).looking_to(way, Vec3::Y);
            let mut it = Shape::new();
            if side > 0.0 {
                // A pouch with a flap.
                it.add(&soft_box(v(0.0, -0.006, -0.012), v(0.027, 0.038, 0.015), pouch), Transform::IDENTITY);
                it.add(&soft_box(v(0.0, 0.019, -0.013), v(0.0282, 0.015, 0.0165), dim(LEATHER, 0.85)), Transform::IDENTITY);
                fine::puff(&mut it, v(0.0, 0.010, -0.0295), v(0.0050, 0.0050, 0.0030), (5, 8), gold);
            } else {
                // The radio, with its antenna and three slits to speak into.
                it.add(&soft_box(v(0.0, 0.004, -0.012), v(0.023, 0.044, 0.015), pouch), Transform::IDENTITY);
                fine::tress(&mut it, &[(v(0.013, 0.044, -0.012), 0.0042, 0.0042), (v(0.013, 0.098, -0.012), 0.0034, 0.0034)], Vec3::NEG_Z, 7, LEATHER);
                for up in [0.008, 0.018, 0.028] {
                    fine::tress(&mut it, &[(v(-0.012, up, -0.0270), 0.0020, 0.0014), (v(0.012, up, -0.0270), 0.0020, 0.0014)], Vec3::NEG_Z, 5, METAL);
                }
            }
            m.add(&it, place);
        }
    }
    put(kit, Joint::Hips, &m);
    let [upper, lower] = long_legs(kit, 0.94, boot);
    for (thigh, shin, _, side) in LEGS {
        for (joint, hoops, ends) in [(thigh, &upper, [color; 2]), (shin, &lower, [dim(color, INSIDE), color])] {
            // It goes over the plain leg that is there, and hides it.
            let it = pressed_leg(hoops, side, color, gold, ends);
            *kit.limb(joint) = ankle(kit, joint == shin);
            put(kit, joint, &it);
        }
    }
}

/// All that is left of a leg in trousers.
fn ankle(kit: &Kit, shin: bool) -> Shape {
    let mut m = Shape::new();
    if shin {
        let long = kit.frame.shin;
        fine::sleek(&mut m, &[(0.004 - long, 0.035, 0.035, 0.0), (-long * 0.72, 0.035, 0.035, 0.0)], 10, |_, _| kit.skin);
    }
    m
}

/// A leg with an edge down its front, and a stripe on the outside.
fn pressed_leg(hoops: &[Hoop], side: f32, color: Rgb, stripe: Rgb, ends: [Rgb; 2]) -> Shape {
    let outer = if side > 0.0 { 0.0 } else { PI };
    let wide = hoops.iter().map(|h| h.x).fold(0.0, f32::max);
    let half = 0.0070 / wide;
    // From one edge of the stripe all the way around to the other.
    const STEPS: usize = 13;
    let mut angles = vec![outer - half, outer + half];
    angles.extend((1..STEPS).map(|i| outer + half + (TAU - 2.0 * half) * i as f32 / STEPS as f32));
    let front = if side > 0.0 { FRAC_PI_2 } else { FRAC_PI_2 + TAU };
    let near = (2..angles.len()).min_by(|a, b| (angles[*a] - front).abs().total_cmp(&(angles[*b] - front).abs())).unwrap_or(2);
    angles[near] = front;
    let rows: Vec<Vec<Vec3>> = hoops.iter().map(|h| angles.iter().enumerate().map(|(i, a)| h.point(*a, if i == near { h.x * 0.055 } else { 0.0 })).collect()).collect();
    sew(&rows, ends, |_, k| if k == 0 { stripe } else { color })
}

/// A box with round edges, by its middle and half its size.
fn soft_box(at: Vec3, half: Vec3, color: Rgb) -> Shape {
    let row = |y: f32, k: f32| -> Vec<Vec3> {
        (0..20).map(|i| {
            let (s, c) = ((i as f32 + 0.5) / 20.0 * TAU).sin_cos();
            let far = (c.abs().powf(6.0) + s.abs().powf(6.0)).powf(-1.0 / 6.0) * k;
            at + half * v(c * far, y, -s * far)
        }).collect()
    };
    sew(&[row(-1.0, 0.80), row(-0.96, 0.93), row(-0.86, 1.0), row(0.86, 1.0), row(0.96, 0.93), row(1.0, 0.80)], [color; 2], |_, _| color)
}

/// Whether nothing of this top hangs over a belt.
pub fn leaves_the_belt_free(top: &str) -> bool {
    matches!(top, "polo" | "argyle" | "scoop" | "racer" | "uniform")
}

