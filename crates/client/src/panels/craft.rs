//! What dashboards are made of: rolled edges, visors, rims, vents and knobs. Steps of a few millimeters get no ink line
//! this close to the eye, so what is to stand out has a lighter edge above and a darker one below.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::{INK, shade, v};
use crate::{
    art::{Rgb, Shape},
    bodywork::{Frame, outline},
    lettering::blocks,
    signs::{Face, write},
};

/// How much lighter an edge is that looks up, and how much darker one that looks down.
pub const LIGHT: f32 = 1.28;
pub const DIM: f32 = 0.70;

/// A sheet from left to right in so many steps. `at` is its cross section there, from below up and over to the front, as
/// height and depth. A point that is there twice makes a sharp edge.
pub fn sweep(m: &mut Shape, (from, to): (f32, f32), steps: usize, at: impl Fn(f32) -> Vec<(f32, f32)>, color: impl Fn(usize) -> Option<Rgb>) {
    let across: Vec<(f32, Vec<(f32, f32)>)> = (0..=steps).map(|i| from + (to - from) * i as f32 / steps as f32).map(|x| (x, at(x))).collect();
    let rows: Vec<Vec<Vec3>> = (0..across[0].1.len()).map(|k| across.iter().map(|(x, line)| v(*x, line[k].0, line[k].1)).collect()).collect();
    m.skin(&rows, |i, _| color(i));
}

/// A visor over something: `high` is its upper edge from side to side. It stands `out` in front of a wall that goes
/// down to `low`, is that thick, and lies back to `front`.
pub struct Visor {
    pub low: f32,
    /// Where the wall is, how far the edge comes out of it, and where the top ends.
    pub wall: f32,
    pub out: f32,
    pub front: f32,
    pub thick: f32,
    /// The wall, the edge and the top.
    pub colors: [Rgb; 3],
}

impl Visor {
    pub fn draw(&self, m: &mut Shape, across: (f32, f32), steps: usize, high: impl Fn(f32) -> f32) {
        let [wall, edge, top] = self.colors;
        let lip = self.wall + self.out;
        let round = self.thick * 0.45;
        sweep(
            m,
            across,
            steps,
            |x| {
                let up = high(x).max(self.low);
                // Thin where it runs out.
                let under = (up - self.thick).max(self.low);
                let (a, b) = ((under + round).min(up), (up - round).max(under));
                // It falls towards the windshield, or it would hide more of the road than its edge does.
                let far = (up * 1.02).min(up - 0.004).max(self.low.min(up));
                vec![
                    (self.low, self.wall), (under, self.wall),
                    (under, self.wall), (under, lip - round),
                    (under, lip - round), (a, lip), (b, lip), (up, lip - round),
                    (up, lip - round), (far, self.front),
                ]
            },
            |i| match i {
                0 => Some(wall),
                1 | 3 | 7 => None,
                2 => Some(shade(wall, 0.45)),
                4 => Some(shade(edge, DIM)),
                5 => Some(edge),
                6 => Some(shade(edge, LIGHT)),
                _ => Some(top),
            },
        );
    }
}

/// The outline of a frame, closed, that much smaller all around and that far out.
pub fn ring(at: Vec3, (half, round): Frame, less: f32, z: f32) -> Vec<Vec3> {
    let frame = (half - less, (round - less).max(0.0005));
    let mut all: Vec<Vec3> = outline(frame).into_iter().map(|p| at + p.extend(z)).collect();
    all.push(all[0]);
    all
}

/// The edge of something flat, lighter above than below. `j` is a step of `outline`.
fn edges(j: usize, color: Rgb) -> Rgb {
    match j {
        0..=6 => shade(color, LIGHT),
        8..=14 => shade(color, DIM),
        _ => color,
    }
}

pub fn fill(m: &mut Shape, edge: &[Vec3], color: Rgb) {
    let middle = (edge[0] + edge[8]) / 2.0;
    for two in edge.windows(2) {
        m.tri(middle, two[0], two[1], color);
    }
}

/// A plate with its back at `at`, that thick, whose edge is cut off by `edge` all around.
pub fn plate(m: &mut Shape, at: Vec3, frame: Frame, thick: f32, edge: f32, color: Rgb) {
    let (back, side, front) = (ring(at, frame, 0.0, 0.0), ring(at, frame, 0.0, thick - edge), ring(at, frame, edge, thick));
    m.skin(&[back, side.clone()], |_, _| Some(shade(color, DIM)));
    m.skin(&[side, front.clone()], |_, j| Some(edges(j, color)));
    fill(m, &front, color);
}

const FLOOR: f32 = 0.0013;

/// A hole with a frame around it: `rim` wide and that far out of `at`. The floor of it is `FLOOR` in front of that, or
/// it would flicker through whatever this is on.
pub fn recess(m: &mut Shape, at: Vec3, frame: Frame, (rim, out): (f32, f32), color: Rgb, floor: Rgb) {
    let (back, front) = (ring(at, frame, 0.0, 0.0), ring(at, frame, rim * 0.3, out));
    let (inner, low) = (ring(at, frame, rim, out), ring(at, frame, rim, FLOOR));
    m.skin(&[back, front.clone()], |_, j| Some(edges(j, color)));
    m.skin(&[front, inner.clone()], |_, _| Some(color));
    m.skin(&[inner, low.clone()], |_, _| Some(shade(floor, 0.6)));
    fill(m, &low, floor);
}

/// Letters that glow at the bottom of a dark window.
pub fn screen(m: &mut Shape, at: Vec3, frame: Frame, edge: (f32, f32), rim: Rgb, (face, text, color): (Face, &str, Rgb)) {
    recess(m, at, frame, edge, rim, INK);
    let was = m.number();
    let (w, h) = ((frame.0.x - edge.0) * 2.0, (frame.0.y - edge.0) * 2.0);
    write(m.glowing(), face, text, at + Vec3::Z * (FLOOR + 0.0015), h * 0.80, w * 0.84, color);
    m.numbered(was);
}

/// The window of an old radio: a scale of fine marks, and the pointer on the only station that comes in here.
pub fn tuner(m: &mut Shape, at: Vec3, half: Vec2, rim: Rgb, marks: Rgb, share: f32) {
    recess(m, at, (half, 0.005), (0.0028, 0.0052), rim, INK);
    let was = m.number();
    m.glowing();
    let (w, h) = ((half.x - 0.0028) * 0.86, half.y - 0.0028);
    let mut line = |x: f32, (low, high): (f32, f32), wide: f32, z: f32, color: Rgb| {
        let q = |x: f32, y: f32| at + v(x, y, FLOOR + z);
        m.quad(q(x - wide, low), q(x + wide, low), q(x + wide, high), q(x - wide, high), color);
    };
    line(0.0, (-h * 0.34, -h * 0.34 + 0.0012), w, 0.0015, marks);
    for i in 0..=24 {
        let long = if i % 6 == 0 { 0.62 } else if i % 2 == 0 { 0.22 } else { 0.0 };
        line(w * (i as f32 / 12.0 - 1.0), (-h * 0.34, h * long), 0.0006, 0.0015, marks);
    }
    line(w * (share * 2.0 - 1.0), (-h * 0.78, h * 0.86), 0.0013, 0.0030, super::AMBER);
    m.numbered(was);
}

/// A word that stands off what it is on, in the same material: the light catches its front, and it is dark below and
/// to the right. `high` is how large the line is, and `most` how wide it may get.
pub fn raised(m: &mut Shape, face: Face, text: &str, at: Vec3, (high, most): (f32, f32), color: Rgb) {
    let mut it = Shape::new();
    it.numbered(m.number());
    let deep = high * 0.11;
    let wide = blocks(&mut it, face, text, high, v(deep * 0.6, -deep * 0.8, -deep), (shade(color, 1.12), shade(color, 0.40)));
    let narrow = (most / wide).min(1.0);
    m.add(&it, Transform::from_translation(at + Vec3::Z * deep).with_scale(Vec3::new(narrow, (narrow / 0.86).min(1.0), 1.0)));
}

/// Turned like a pot, but lying with its opening to the driver. The profile is radius and how far out.
pub fn turned(m: &mut Shape, at: Vec3, profile: &[(f32, f32)], sides: usize, color: impl Fn(usize) -> Rgb) {
    let mut it = Shape::new();
    it.numbered(m.number());
    it.lathe(Vec3::ZERO, profile, sides, color);
    m.add(&it, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
}

/// A flat round face.
pub fn round(m: &mut Shape, at: Vec3, r: f32, color: Rgb) {
    let sides = if r > 0.03 { 30 } else { 14 };
    let p = |i: usize| at + (Vec2::from_angle(i as f32 / sides as f32 * TAU) * r).extend(0.0);
    for i in 0..sides {
        m.tri(at, p(i), p(i + 1), color);
    }
}

/// Part of a flat ring, from one angle to another against the clock.
pub fn arc(m: &mut Shape, at: Vec3, (inner, outer): (f32, f32), (from, to): (f32, f32), steps: usize, color: Rgb) {
    let p = |i: usize, r: f32| at + (Vec2::from_angle(from + (to - from) * i as f32 / steps as f32) * r).extend(0.0);
    for i in 0..steps {
        m.quad(p(i, inner), p(i, outer), p(i + 1, outer), p(i + 1, inner), color);
    }
}

/// Air comes out between a few thick slats.
pub fn vent(m: &mut Shape, at: Vec3, frame: Frame, slats: usize, rim: Rgb, slat: Rgb) {
    let edge = 0.005;
    recess(m, at, frame, (edge, 0.010), rim, INK);
    let (w, h) = (frame.0.x - edge, (frame.0.y - edge) * 2.0);
    let step = h / slats as f32;
    for i in 0..slats {
        let y = at.y - h / 2.0 + (i as f32 + 0.5) * step;
        // They tip up towards the driver, so their upper sides are what one sees.
        let (low, high) = (y - step * 0.10, y + step * 0.20);
        let q = |x: f32, y: f32, z: f32| v(at.x + x, y, at.z + z);
        // Shorter in the corners.
        let w = w - if i == 0 || i + 1 == slats { frame.1 * 0.45 } else { 0.0 };
        m.quad(q(-w, low, 0.0078), q(w, low, 0.0078), q(w, high, 0.0078), q(-w, high, 0.0078), slat);
        m.quad(q(-w, high, 0.0078), q(w, high, 0.0078), q(w, high + step * 0.10, 0.0015), q(-w, high + step * 0.10, 0.0015), shade(slat, LIGHT));
    }
}

/// A round one that can be turned.
pub fn eyeball(m: &mut Shape, at: Vec3, r: f32, rim: Rgb, slat: Rgb) {
    turned(m, at, &[(r, 0.0), (r, 0.010), (r * 0.92, 0.014), (r * 0.80, 0.012), (r * 0.78, 0.002)], 20, |i| if i < 3 { rim } else { INK });
    round(m, at + Vec3::Z * 0.002, r * 0.79, INK);
    for i in [-1.0f32, 0.0, 1.0] {
        let y = i * r * 0.42;
        let w = ((r * 0.74).powi(2) - y * y).max(0.0).sqrt();
        m.cube(at + v(0.0, y, 0.006), v(w * 2.0, r * 0.18, 0.006), slat);
    }
}

/// Something to turn, with a mark that says how far. `share` is that, 0..1.
pub fn knob(m: &mut Shape, at: Vec3, r: f32, long: f32, (body, cap): (Rgb, Rgb), share: f32) {
    turned(m, at, &[(r * 1.18, 0.0), (r * 1.12, long * 0.22), (r, long * 0.28), (r * 0.94, long * 0.9), (r * 0.80, long)], 12, |i| match i {
        0 | 1 => shade(body, 0.6),
        3 => shade(body, LIGHT),
        _ => body,
    });
    let face = at + Vec3::Z * long;
    let turn = Quat::from_rotation_z(2.2 - 4.4 * share);
    let mut top = Shape::new();
    top.numbered(m.number());
    round(&mut top, Vec3::ZERO, r * 0.80, body);
    let (w, low, high) = (r * 0.12, r * 0.11, r * 0.77);
    top.quad(v(-w, low, 0.0014), v(w, low, 0.0014), v(w, high, 0.0014), v(-w, high, 0.0014), cap);
    m.add(&top, Transform::from_translation(face).with_rotation(turn));
}

/// A key to press, with a line or a lamp on it.
pub fn key(m: &mut Shape, at: Vec3, (w, h): (f32, f32), color: Rgb, mark: Option<Rgb>) {
    plate(m, at, (Vec2::new(w, h) / 2.0, (w.min(h) * 0.18).max(0.001)), 0.009, 0.002, color);
    if let Some(mark) = mark {
        let was = m.number();
        m.glowing().cube(at + v(0.0, h * 0.18, 0.0095), v(w * 0.46, h * 0.14, 0.0012), mark).numbered(was);
    }
}

/// A door in the dashboard with a gap all around it, a latch and a lighter edge above.
pub fn lid(m: &mut Shape, at: Vec3, frame: Frame, color: Rgb, latch: Rgb) {
    let (half, round) = frame;
    plate(m, at, (half + 0.004, round + 0.004), 0.0016, 0.0004, INK);
    plate(m, at + Vec3::Z * 0.0016, frame, 0.008, 0.003, color);
    let hold = at + v(0.0, half.y * 0.62, 0.0096);
    plate(m, hold, (Vec2::new(0.022, 0.0075), 0.0074), 0.006, 0.002, latch);
}

/// A lamp that says something is on, in a small dark ring.
pub fn tell(m: &mut Shape, at: Vec3, r: f32, color: Rgb) {
    turned(m, at, &[(r * 1.5, 0.0), (r * 1.4, 0.003), (r, 0.0035)], 12, |_| INK);
    let was = m.number();
    m.glowing().disc(at + Vec3::Z * 0.0036, r, color).numbered(was);
}

/// Rounded like the end of a loaf: 1 in the middle, 0 at both ends, and steep there.
pub fn arch(t: f32, power: f32) -> f32 {
    (t.clamp(-1.0, 1.0) * PI / 2.0).cos().max(0.0).powf(power)
}
