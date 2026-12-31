//! The heads of people one looks at from close by: six shapes of face, what is in a face, hair and beards.
//!
//! All shapes have some places in common, so that every hat, all glasses and every beard fit each of them: from the eyes up
//! they are the same, `EYE`, `BROW` and `EAR` never move, and a beard hangs from the `chin` of its shape.
//!
//! - few, large and calm shapes, warm and not young. Nobody has skin like in a photo
//! - the lower lip, the chin and what hangs from it are the `jaw`, a piece of its own. It turns around `HINGE` when somebody
//!   talks, as that of a puppet does, and below it there is a hollow in the head
//! - hair is a sheet that follows the head, with a few large locks

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::{
    fine::{puff, tress, tress_by},
    parts::{Kit, WHITE, dim, mix, v},
};
use crate::art::{Facet, Rgb, Shape, scatter};

const INK: Rgb = 0x241D3A;
const MOUTH: Rgb = 0x4A2430;

/// How far an eye is from the middle, and how high.
const EYE: (f32, f32) = (0.050, 0.223);
const BROW: f32 = 0.263;
/// How high the middle of an ear is, and how far back.
const EAR: (f32, f32) = (0.203, 0.006);

/// What a jaw turns around, and how far when a mouth is wide open. It is about as high as the mouth, so that the lip goes
/// straight down: from higher up it would go back into the head, and from lower down come out of it.
const HINGE: Vec3 = Vec3::new(0.0, 0.112, 0.030);
const WIDE: f32 = 0.21;

/// Where the jaw is in its head, for a mouth that is this far open: 0 is shut, and 1 is wide open.
pub fn talking(open: f32) -> Transform {
    let turn = Quat::from_rotation_x(-open.clamp(0.0, 1.0) * WIDE);
    Transform::from_translation(HINGE - turn * HINGE).with_rotation(turn)
}

/// How far the jaw goes down for a mouth that is so far open and so wide. Round and wide lips have an opening of their own.
pub fn drops(open: f32, wide: f32) -> f32 {
    // Shut as soon as `nearest` is one of those.
    open * (1.0 - (SPREADS - 1) as f32 * wide.abs()).max(0.0)
}

/// How far a mouth is open that says nothing in particular: a few syllables, and a short stop after them.
pub fn chatter(time: f32) -> f32 {
    let beat = time * 4.6;
    let (word, within) = ((beat / 7.0).floor(), beat % 7.0);
    if within > 5.4 + scatter(word as i32, 3) {
        return 0.0;
    }
    let (syllable, t) = (beat.floor(), beat.fract());
    let loud = 0.35 + 0.65 * scatter(syllable as i32, 11);
    loud * (t * PI).sin().max(0.0).powf(0.8)
}

fn soft(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Between the numbers of a list that goes up.
fn along(list: &[(f32, f32)], x: f32) -> f32 {
    let i = list.iter().position(|p| p.0 >= x).unwrap_or(list.len() - 1).max(1);
    let (a, b) = (list[i - 1], list[i]);
    a.1 + (b.1 - a.1) * soft(a.0, b.0, x)
}

// ------------------------------------------------------------------- Shapes

/// Height, half width, and how far it reaches forward and back.
type Level = (f32, f32, f32, f32);

/// From the chin to the cheeks. What is above is the same for everybody.
pub struct Build {
    low: [Level; 4],
    /// 2 is round, and more is square.
    edge: f32,
    /// How high the mouth is, and half its width.
    mouth: (f32, f32),
    /// How long, how wide and how far out a nose is, compared to the usual one.
    pub nose: (f32, f32, f32),
    /// How full the cheeks are.
    cheeks: f32,
    /// How deep the lines are that a life leaves.
    pub lines: f32,
    /// How full the lips are: 0 is hardly any upper one.
    pub lips: f32,
}

pub static ROUND: Build = Build {
    low: [(0.036, 0.046, 0.074, 0.000), (0.056, 0.084, 0.104, 0.050), (0.098, 0.114, 0.126, 0.100), (0.150, 0.129, 0.136, 0.130)],
    edge: 2.0, mouth: (0.126, 0.040), nose: (0.90, 1.12, 0.95), cheeks: 1.0, lines: 0.0, lips: 0.0,
};
pub static SQUARE: Build = Build {
    low: [(0.034, 0.064, 0.086, 0.000), (0.050, 0.096, 0.112, 0.050), (0.098, 0.116, 0.130, 0.100), (0.150, 0.124, 0.137, 0.130)],
    edge: 2.7, mouth: (0.122, 0.040), nose: (1.0, 1.08, 1.0), cheeks: 0.25, lines: 0.35, lips: 0.0,
};
pub static LONG: Build = Build {
    low: [(0.006, 0.036, 0.074, 0.000), (0.028, 0.066, 0.102, 0.040), (0.088, 0.094, 0.126, 0.100), (0.150, 0.114, 0.136, 0.130)],
    edge: 2.1, mouth: (0.108, 0.036), nose: (1.28, 0.92, 1.12), cheeks: 0.0, lines: 0.35, lips: 0.0,
};
pub static HEART: Build = Build {
    low: [(0.028, 0.032, 0.076, 0.000), (0.046, 0.060, 0.102, 0.040), (0.096, 0.094, 0.126, 0.100), (0.150, 0.127, 0.136, 0.130)],
    edge: 2.0, mouth: (0.120, 0.034), nose: (0.92, 0.84, 0.84), cheeks: 0.75, lines: 0.0, lips: 0.0,
};
pub static JAW: Build = Build {
    low: [(0.020, 0.070, 0.098, 0.000), (0.040, 0.108, 0.126, 0.050), (0.094, 0.128, 0.138, 0.104), (0.150, 0.127, 0.137, 0.130)],
    edge: 2.4, mouth: (0.122, 0.044), nose: (1.05, 1.18, 1.05), cheeks: 0.0, lines: 0.3, lips: 0.0,
};
pub static WEATHERED: Build = Build {
    low: [(0.026, 0.044, 0.082, 0.000), (0.046, 0.078, 0.110, 0.046), (0.096, 0.102, 0.127, 0.100), (0.150, 0.123, 0.135, 0.130)],
    edge: 2.2, mouth: (0.122, 0.040), nose: (1.16, 1.22, 1.12), cheeks: 0.35, lines: 1.0, lips: 0.0,
};
pub static SOFT: Build = Build {
    low: [(0.024, 0.036, 0.074, 0.000), (0.042, 0.068, 0.102, 0.044), (0.096, 0.104, 0.127, 0.100), (0.150, 0.125, 0.136, 0.130)],
    edge: 2.0, mouth: (0.117, 0.034), nose: (0.84, 0.80, 0.78), cheeks: 0.55, lines: 0.0, lips: 1.0,
};

/// What the head of Gus Woolly is like, for beards that are drawn on it. See `woolly::grown`.
pub static FELT: Build = Build {
    low: [(0.036, 0.050, 0.077, 0.033), (0.048, 0.082, 0.106, 0.070), (0.084, 0.109, 0.128, 0.109), (0.140, 0.1265, 0.135, 0.129)],
    edge: 2.0, mouth: (0.1355, 0.060), nose: (0.90, 1.12, 0.95), cheeks: 0.0, lines: 0.0, lips: 0.0,
};

/// What eyes look like, whoever has them.
pub struct Eyes {
    pub size: f32,
    /// How high the edge of the upper lid is and that of the lower one, as angles on the ball.
    pub lids: (f32, f32),
    /// How much further down the lids are on the outside.
    pub falls: f32,
    pub pupil: f32,
    pub lashes: bool,
}

pub static EASY: Eyes = Eyes { size: 1.0, lids: (0.50, -0.66), falls: 0.05, pupil: 1.0, lashes: false };
pub static AWAKE: Eyes = Eyes { size: 1.08, lids: (0.80, -0.84), falls: 0.0, pupil: 0.86, lashes: false };
pub static SLEEPY: Eyes = Eyes { size: 1.04, lids: (0.14, -0.62), falls: 0.16, pupil: 1.0, lashes: false };
pub static SQUINT: Eyes = Eyes { size: 0.94, lids: (0.30, -0.24), falls: -0.12, pupil: 0.92, lashes: false };
pub static SMILING: Eyes = Eyes { size: 1.0, lids: (0.66, -0.10), falls: 0.10, pupil: 1.06, lashes: false };
pub static LASHES: Eyes = Eyes { size: 1.04, lids: (0.62, -0.72), falls: 0.05, pupil: 1.06, lashes: true };

const HIGH: [Level; 5] = [
    (0.215, 0.127, 0.136, 0.137),
    (0.275, 0.128, 0.141, 0.142),
    (0.325, 0.110, 0.122, 0.123),
    (0.357, 0.074, 0.083, 0.084),
    (0.374, 0.028, 0.032, 0.032),
];

/// The head of one person.
pub struct Face {
    levels: [Level; 9],
    pub build: &'static Build,
}

impl Build {
    /// How high the chin is.
    pub fn chin(&self) -> f32 {
        self.low[0].0
    }
}

impl Face {
    pub fn of(kit: &Kit) -> Self {
        // Whoever has a belly has cheeks and a double chin, too.
        Self::new(kit.shape, kit.belly() / 0.075)
    }

    fn new(build: &'static Build, stout: f32) -> Self {
        let more = [(0.030, 0.022), (0.034, 0.022), (0.028, 0.014), (0.020, 0.008), (0.012, 0.004), (0.005, 0.0)];
        let mut levels = [(0.0, 0.0, 0.0, 0.0); 9];
        for (i, level) in levels.iter_mut().enumerate() {
            *level = if i < 4 { build.low[i] } else { HIGH[i - 4] };
            let (x, z) = more.get(i).copied().unwrap_or_default();
            (level.1, level.2) = (level.1 + x * stout, level.2 + z * stout);
        }
        Self { levels, build }
    }

    /// Half the width, how far forward and how far back it reaches at this height.
    fn level(&self, y: f32) -> (f32, f32, f32) {
        let l = &self.levels;
        let i = l.windows(2).position(|p| y <= p[1].0).unwrap_or(l.len() - 2);
        let (a, b) = (l[i], l[i + 1]);
        let t = ((y - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        // Round between one and the next, instead of a corner at each.
        let bow = |get: fn(&Level) -> f32| {
            let (p, q) = (get(&a), get(&b));
            let before = if i > 0 { get(&l[i - 1]) } else { p };
            let after = if i + 2 < l.len() { get(&l[i + 2]) } else { q };
            let (h0, h1) = (a.0 - if i > 0 { l[i - 1].0 } else { a.0 - 0.02 }, if i + 2 < l.len() { l[i + 2].0 } else { b.0 + 0.02 } - b.0);
            let h = b.0 - a.0;
            // Never past the numbers themselves.
            let slope = |m: f32, n: f32| if m * n <= 0.0 { 0.0 } else { 2.0 * m * n / (m + n) };
            let (m0, m, m1) = ((p - before) / h0, (q - p) / h, (after - q) / h1);
            let (s0, s1) = (if i == 0 { m } else { slope(m0, m) }, if i + 2 < l.len() { slope(m, m1) } else { m });
            let (t2, t3) = (t * t, t * t * t);
            p * (2.0 * t3 - 3.0 * t2 + 1.0) + s0 * h * (t3 - 2.0 * t2 + t) + q * (3.0 * t2 - 2.0 * t3) + s1 * h * (t3 - t2)
        };
        (bow(|l| l.1), bow(|l| l.2), bow(|l| l.3))
    }

    /// As square as the jaw is, and round again where hats begin.
    fn edge(&self, y: f32) -> f32 {
        2.0 + (self.build.edge - 2.0) * (1.0 - soft(0.17, 0.27, y))
    }

    /// How much fuller the cheeks are there. They are a part of the skin and have no edge.
    fn cheek(&self, x: f32, y: f32) -> f32 {
        let far = vec2((x.abs() - 0.070) / 0.040, (y - 0.163) / 0.036).length_squared();
        0.0075 * self.build.cheeks * (-far * 1.4).exp()
    }

    /// A point on the skin, or that far above it: 0 is in front, a quarter to the right is at the right ear.
    pub(super) fn on(&self, a: f32, y: f32, out: f32) -> Vec3 {
        let (w, front, back) = self.level(y);
        let (s, c) = a.sin_cos();
        let k = 2.0 / self.edge(y);
        let deep = if c > 0.0 { front } else { back };
        let out = if c > 0.0 { out + self.cheek(s * w, y) } else { out };
        v(s.signum() * s.abs().powf(k) * w + s * out, y, -c.signum() * c.abs().powf(k) * deep - c * out)
    }

    /// Where the front is at this height, this far from the middle, and which way it looks there.
    pub(super) fn at(&self, x: f32, y: f32) -> (Vec3, Vec3) {
        let deep = |x: f32| {
            let (w, front, _) = self.level(y);
            let n = self.edge(y);
            -front * (1.0 - (x.abs() / w).min(0.995).powf(n)).powf(1.0 / n) - self.cheek(x, y)
        };
        let slope = (deep(x + 0.002) - deep(x - 0.002)) / 0.004;
        (v(x, y, deep(x)), v(slope, 0.0, -1.0).normalize())
    }

    /// How high the line between the lips is, this far from the middle. Whoever is content has it up at the ends.
    fn lips(&self, x: f32, mood: f32) -> f32 {
        let (y, half) = self.build.mouth;
        y + (x / half).powi(2).min(1.6) * 0.0085 * mood
    }
}

/// What makes a head of one shape out of a round one: all that is sewn for Gus Woolly goes through it, his skull and his
/// beard alike, so that they fit each other whatever shape they get.
pub struct Mold {
    face: Face,
    round: Face,
}

impl Mold {
    pub fn of(kit: &Kit) -> Self {
        Self { face: Face::of(kit), round: Face::new(&ROUND, 0.0) }
    }

    /// How much wider it is at this height, and how much further it reaches forward.
    pub fn more(&self, y: f32) -> (f32, f32) {
        let (a, b) = (self.face.level(y), self.round.level(y));
        (a.0 - b.0, a.1 - b.1)
    }

    /// Chin and mouth go where this shape has them. From the eyes up everybody is the same.
    fn height(&self, y: f32) -> f32 {
        let chin = self.round.levels[0].0;
        let moved = [(chin, self.face.levels[0].0 - chin), (FELT.mouth.0, self.face.build.mouth.0 - ROUND.mouth.0), (HIGH[0].0, 0.0)];
        let [a, b, c] = moved;
        let (from, to) = if y < b.0 { (a, b) } else { (b, c) };
        y + from.1.lerp(to.1, ((y - from.0) / (to.0 - from.0)).clamp(0.0, 1.0))
    }

    pub fn press(&self, p: Vec3) -> Vec3 {
        let y = self.height(p.y);
        let (a, b) = (self.face.level(y), self.round.level(p.y));
        // Under the chin nobody reaches back at all, so there is something of a neck in it.
        let (deep, was) = if p.z < 0.0 { (a.1, b.1) } else { (a.2 + 0.04, b.2 + 0.04) };
        // Out into the corners of whoever is square.
        let (way, edge) = (vec2(p.x / b.0, p.z / was).normalize_or(Vec2::Y).abs(), self.face.edge(y));
        let corner = (way.x.powf(edge) + way.y.powf(edge)).powf(-1.0 / edge);
        v(p.x * a.0 / b.0 * corner, y, p.z * deep / was * corner)
    }
}

/// Puts what was made for a plain head on this one, after the first `from` corners. In front, where glasses are, it
/// stays as it was drawn.
pub fn fit(kit: &mut Kit, from: usize) {
    let face = Face::of(kit);
    if kit.belly() > 0.0 {
        kit.head().shift(from, |p| v(p.x * wider(&face, p), p.y, p.z));
    }
}

/// How much wider that makes it.
fn wider(face: &Face, p: Vec3) -> f32 {
    let y = p.y.clamp(0.215, 0.374);
    let i = HIGH.windows(2).position(|p| y <= p[1].0).unwrap_or(HIGH.len() - 2);
    let t = ((y - HIGH[i].0) / (HIGH[i + 1].0 - HIGH[i].0)).clamp(0.0, 1.0);
    let plain = HIGH[i].1.lerp(HIGH[i + 1].1, t);
    let behind = ((p.z + 0.145) / 0.05).clamp(0.0, 1.0);
    1.0.lerp(face.level(y).0 / plain * (1.0 + 0.02 * (face.edge(p.y) - 2.0)), behind).max(1.0)
}

/// What goes around the hair and has no top: from the bottom up, how high it is and how wide and deep on the inside.
pub struct Band {
    pub rings: &'static [(f32, f32, f32)],
    /// How it sits.
    pub tilt: Quat,
}

impl Band {
    /// How far below or above it hair has swollen out again.
    const SWELLS: f32 = 0.030;

    /// How wide and deep hair may be at that height.
    fn room(&self, y: f32) -> (f32, f32) {
        let (first, last) = (self.rings[0], self.rings[self.rings.len() - 1]);
        let over = (first.0 - y).max(y - last.0).max(0.0);
        let more = 0.045 * soft(0.0, Self::SWELLS, over) + (over - Self::SWELLS).max(0.0) * 4.0;
        let (x, z) = if y <= first.0 { (first.1, first.2) } else {
            self.rings.windows(2).find(|r| y <= r[1].0).map_or((last.1, last.2), |r| {
                let t = (y - r[0].0) / (r[1].0 - r[0].0);
                (r[0].1.lerp(r[1].1, t), r[0].2.lerp(r[1].2, t))
            })
        };
        (x + more, z + more)
    }

    /// Where something is as the band sees it.
    fn from(&self, p: Vec3) -> Vec3 {
        PIVOT + self.tilt.inverse() * (p - PIVOT)
    }

    /// Whether a corner of the hair of somebody without a belly comes through it.
    #[cfg(test)]
    pub fn lets_out(&self, p: Vec3) -> bool {
        let p = self.from(p);
        let (x, z) = self.room(p.y);
        Vec2::new(p.x / x, p.z / z).length() > 1.002
    }
}

/// The height around which a crown is tilted.
pub const PIVOT: Vec3 = Vec3::new(0.0, 0.31, 0.0);

/// Presses all hair after the first `from` corners into a band. Below and above it, it swells out again.
pub fn press(kit: &mut Kit, from: usize, band: &Band) {
    // Hats are made wider for a round head only where `fit` does that.
    let (face, stout, rings) = (Face::of(kit), kit.near() && kit.belly() > 0.0, band.rings);
    let (first, last) = (rings[0].0, rings[rings.len() - 1].0);
    let far = |p: Vec3| {
        let (x, z) = band.room(p.y);
        Vec2::new(p.x / (x * if stout { wider(&face, p) } else { 1.0 }), p.z / z).length()
    };
    // It has corners wherever the way in or out has some.
    let mut cuts: Vec<f32> = rings.iter().map(|r| r.0).collect();
    cuts.extend([0.45, 1.0].into_iter().flat_map(|k| [first - Band::SWELLS * k, last + Band::SWELLS * k]));
    let old = std::mem::take(kit.head());
    // All that is pressed lies in one and the same surface, so it has one color there: the one that most of it has.
    let mut colors: Vec<_> = old.faces().skip(from / 3).map(|f| f.colors[0]).collect();
    colors.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let color = colors.chunk_by(|a, b| a == b).max_by_key(|same| same.len()).map(|same| same[0]);
    let m = kit.head();
    for (i, it) in old.faces().enumerate() {
        if i * 3 < from {
            m.put(&it);
            continue;
        }
        let mut parts = vec![Facet { at: it.at.map(|p| band.from(p)), ..it }];
        for &y in &cuts {
            let (mut above, mut below) = (Vec::new(), Vec::new());
            parts.iter().for_each(|f| f.cut(Vec3::Y, y, &mut above, &mut below));
            above.append(&mut below);
            parts = above;
        }
        // What has room as it is stays in one piece.
        if parts.iter().flat_map(|f| f.at).all(|p| far(p) <= 1.0) {
            m.put(&it);
            continue;
        }
        for mut f in parts {
            if let Some(color) = color.filter(|_| f.at.iter().any(|p| far(*p) > 1.0)) {
                f.colors = [color; 3];
            }
            f.at = f.at.map(|p| {
                let far = far(p);
                PIVOT + band.tilt * (p * if far > 1.0 { v(1.0 / far, 1.0, 1.0 / far) } else { Vec3::ONE } - PIVOT)
            });
            m.put(&f);
        }
    }
}

/// The same for hair that was made for one round head, down to the neck: it grows with those that are wider.
pub fn grow(kit: &mut Kit, from: usize) {
    let face = Face::of(kit);
    kit.head().shift(from, |p| {
        let (w, _, back) = face.level(p.y.max(0.075));
        let square = 1.0 + 0.03 * (face.edge(p.y) - 2.0);
        v(p.x * (w * square / 0.126).max(1.0), p.y, if p.z > 0.0 { p.z * (back * square / 0.139).max(1.0) } else { p.z })
    });
}

// --------------------------------------------------------------------- Face

/// A warmer tone of the same skin, for noses, ears and lips.
pub fn flushed(skin: Rgb) -> Rgb {
    mix(skin, 0xC4553F, 0.22)
}

/// Everybody's head: a skull with ears, a nose, eyes and a mouth, with the jaw apart.
pub fn head(kit: &mut Kit, bearded: bool) {
    let (skin, face, neck, mood) = (kit.skin, Face::of(kit), super::fine::neck(kit), kit.mood);
    let ((eyes, iris), hat, hood) = (kit.eyes, kit.tucked, kit.hood);
    let m = kit.head();
    super::fine::sleek(m, &[(-0.05, neck * 1.04, neck, 0.004), (0.0, neck, neck * 0.96, 0.002), (0.09, neck, neck * 0.96, 0.0)], 14, |_, _| skin);
    skull(m, &face, skin, mood);
    nose(m, &face, mix(skin, 0xD9694A, 0.13), 0.0);
    for side in [-1.0, 1.0] {
        if !hood {
            ear(m, &face, side, skin);
        }
        eye(m, &face, side, (skin, iris), eyes);
    }
    lines(m, &face, skin, hat);
    // Teeth, that only show when it is open.
    let half = face.build.mouth.1;
    let teeth = [-0.72, -0.60, 0.0, 0.60, 0.72].map(|t: f32| {
        let (at, way) = face.at(t * half, face.lips(t * half, mood) - 0.0062);
        (at - way * 0.0085, 0.0052, 0.0035)
    });
    tress(m, &teeth, Vec3::NEG_Z, 6, WHITE);
    chin(&mut kit.jaw, &face, skin, mood);
    if kit.speaks {
        kit.lips = (0..SPREADS).map(|i| lips(&face, skin, mood, bearded, spread(i))).collect();
    } else {
        let [upper, lower] = lips(&face, skin, mood, bearded, 0.0);
        kit.head().add(&upper, Transform::IDENTITY);
        kit.jaw.add(&lower, Transform::IDENTITY);
    }
}

/// How many pairs of lips there are for somebody who talks, from round to wide. The one in the middle is at rest.
pub const SPREADS: usize = 9;

/// How wide the lips of a pair are: -1 says "oo", 0 is at rest or says "ah", and 1 says "ee".
fn spread(i: usize) -> f32 {
    i as f32 / (SPREADS / 2) as f32 - 1.0
}

/// Which pair of lips is the closest to that.
pub fn nearest(wide: f32) -> usize {
    ((wide.clamp(-1.0, 1.0) + 1.0) * (SPREADS / 2) as f32).round() as usize
}

/// Which way the skin of head and chin looks there as they are drawn, with few columns, and not as the face really is.
fn lit(face: &Face, x: f32) -> Vec3 {
    let mouth = face.build.mouth.0;
    let angles: Vec<f32> = (0..7).map(|n| column(face, n)).collect();
    let way = |n: usize| {
        let before = if n == 0 { -angles[1] } else { angles[n - 1] };
        let along = face.on(angles[n + 1], mouth, 0.0) - face.on(before, mouth, 0.0);
        (face.on(angles[n], mouth + 0.004, 0.0) - face.on(angles[n], mouth - 0.012, 0.0)).cross(along).normalize()
    };
    let n = (0..5).rfind(|&n| across(face, angles[n]) <= x.abs()).unwrap_or(0);
    let (a, b) = (across(face, angles[n]), across(face, angles[n + 1]));
    let there = way(n).lerp(way(n + 1), ((x.abs() - a) / (b - a)).clamp(0.0, 1.0));
    v(there.x * if x < 0.0 { -1.0 } else { 1.0 }, there.y, there.z).normalize()
}

/// The upper lip with the dark line below it, which belongs to the head, and the lower one, which belongs to the jaw.
fn lips(face: &Face, skin: Rgb, mood: f32, bearded: bool, spread: f32) -> [Shape; 2] {
    let (wide, round) = (spread.max(0.0), (-spread).max(0.0));
    let rest = face.build.mouth.1;
    let half = rest * (1.0 + 0.16 * wide - 0.54 * round);
    // Wide ones go up at the ends.
    let lip = |t: f32, down: f32, out: f32| {
        let (at, way) = face.at(t * half, face.lips(t * half, mood) - down + 0.002 * wide * t * t);
        at + way * out
    };
    let bow = |t: f32| (1.0 - t * t).max(0.0).sqrt();
    // An opening that is as high nearly everywhere, and one that ends in a point.
    let flat = |t: f32| (1.0 - t.abs().powf(3.5)).max(0.0);
    // Round lips come forward around a hole, and lie on the face at its sides.
    let forward = |t: f32| 0.0050 * round * (0.15 + 0.85 * bow(t));
    // Even the least round ones meet at the sides.
    let meets = (round * 4.0).min(1.0);
    let (mut upper, mut lower) = (Shape::new(), Shape::new());
    if round > 0.0 {
        // Skin over the rest of the line between head and jaw, which takes light as the face does.
        let path = [-1.04_f32, -0.94, -0.80, -0.55, -0.28, 0.0, 0.28, 0.55, 0.80, 0.94, 1.04].map(|t| {
            let (at, way) = face.at(t * rest, face.lips(t * rest, mood) - 0.0015);
            let end = t.abs() > 1.0;
            (at - way * if end { 0.0040 } else { 0.0008 }, if end { 0.0020 } else { 0.0062 }, 0.0028)
        });
        tress(&mut upper, &path, Vec3::NEG_Z, 10, skin);
        upper.bend(0, |p| lit(face, p.x));
    }
    let line = [-1.0, -0.94, -0.80, -0.55, -0.28, 0.0, 0.28, 0.55, 0.80, 0.94, 1.0].map(|t: f32| {
        let high = if t.abs() == 1.0 { 0.0010 } else if t.abs() == 0.94 { 0.0032 } else { 0.0042 };
        let high = high.lerp(0.0015 + 0.0125 * bow(t), round).lerp(0.0014 + 0.0068 * flat(t), wide);
        (lip(t * (1.0 - 0.14 * round), 0.0025 * round + 0.0045 * wide * flat(t), 0.0015 + 0.0040 * round * bow(t)), high, 0.0040)
    });
    tress(&mut upper, &line, Vec3::NEG_Z, 6, MOUTH);
    if wide > 0.0 {
        // The upper teeth, in front of the dark.
        let teeth = [-0.82, -0.72, -0.36, 0.0, 0.36, 0.72, 0.82].map(|t: f32| {
            let high = if t.abs() > 0.8 { 0.0026 } else { 0.0036 } * wide;
            (lip(t, 0.0042 * wide * flat(t), 0.0032), high, 0.0034)
        });
        tress(&mut upper, &teeth, Vec3::NEG_Z, 6, WHITE);
    }
    let full = if bearded { 0.0 } else { face.build.lips };
    let red = mix(skin, 0xC4553F, if bearded { 0.30 } else { 0.24 + 0.16 * full });
    // Whoever has hardly any upper lip needs one to say "oo".
    if full.max(round) > 0.0 {
        // With a dip in the middle.
        let path = [-0.90_f32, -0.78, -0.62, -0.42, -0.24, 0.0, 0.24, 0.42, 0.62, 0.78, 0.90].map(|t| {
            let high = if t.abs() > 0.8 { 0.0022 } else if t == 0.0 { 0.0050 } else { 0.0062 } * full.max(0.6 * round);
            // Around the hole they are as thick everywhere, and meet the lower one at its sides.
            let (high, t) = (high.lerp(0.0054, round), (t * (1.0 + 0.1112 * meets)).clamp(-1.0, 1.0));
            (lip(t, (-0.0026 - high).lerp(0.0025 - 0.0140 * bow(t), round), 0.0002 + forward(t)), high, 0.0050 + 0.0015 * round)
        });
        tress(&mut upper, &path, Vec3::NEG_Z, 8, dim(red, 0.93 + 0.07 * round));
    }
    // As wide as the opening, so that nothing of the chin shows beside it.
    let path = [-0.96_f32, -0.88, -0.74, -0.50, -0.25, 0.0, 0.25, 0.50, 0.74, 0.88, 0.96].map(|t| {
        let high = if t.abs() == 0.96 { 0.0030 } else if t.abs() == 0.88 { 0.0054 } else { 0.0078 + 0.0022 * full };
        let high = high.lerp(0.0054, round) * (1.0 - 0.20 * wide);
        let t = (t * (1.0 + 0.0417 * meets)).clamp(-1.0, 1.0);
        let down = (0.0085 + 0.0010 * full - 0.0045 * t.powi(4)).lerp(0.0025 + 0.0150 * bow(t), round).lerp(0.0045 + 0.0105 * flat(t), wide);
        (lip(t, down, 0.0005 + forward(t)), high, (0.0062 + 0.0018 * full).lerp(0.0065, round))
    });
    tress(&mut lower, &path, Vec3::NEG_Z, 8, red);
    [upper, lower]
}

/// The inside of an open mouth. In the shade it looks like `MOUTH` does in the light.
const DEEP: Rgb = 0x5C2408;
const SIDES: usize = 38;

/// 0 below the mouth, and 1 a little to the side of it.
fn beside(face: &Face, x: f32) -> f32 {
    let half = face.build.mouth.1;
    soft(half * RIM, half + 0.016, x.abs())
}

/// How far to the side the opening goes, and where the cheek is back at the front, as shares of half the mouth. The chin
/// covers both, so that nothing of it shows while the mouth is shut.
const OPENING: (f32, f32) = (0.86, 0.92);
/// Up to here the chin is in front of the cheek: just past the opening, or its edge would show as a thin line.
const RIM: f32 = 0.935;

/// How far from the middle a head is at this angle, at the height of the mouth. The squarer it is, the further.
fn across(face: &Face, a: f32) -> f32 {
    face.on(a, face.build.mouth.0, 0.0).x
}

/// The angle for a place at the mouth, as a share of half of it.
fn toward(face: &Face, share: f32) -> f32 {
    let (mouth, half) = face.build.mouth;
    (share * half / face.level(mouth).0).powf(face.edge(mouth) / 2.0).asin()
}

/// How much of the hollow behind the jaw there is: 1 in the middle of the chin, and 0 where head and jaw meet.
fn hollow(face: &Face, a: f32, y: f32, mood: f32) -> f32 {
    let half = face.build.mouth.1;
    let x = across(face, a);
    let below = face.lips(x, mood) - y;
    // Further down than the lip ever gets it only has to let the jaw back a little, and no wall of it may show beside the chin.
    let deep = 1.0 - 0.8 * soft(0.036, 0.048, below);
    deep * soft(0.0, 0.008, below) * (1.0 - soft(half * OPENING.0, half * OPENING.1, x.abs())) * f32::from(a.abs() < 1.05)
}

/// The angle of the `n`th column from the middle. Head and chin have the same ones, and `low_rows` in common, so that they lie
/// flat on each other where one goes into the other.
fn column(face: &Face, n: usize) -> f32 {
    match n {
        // Closer together in front, where there is more to see. The first ones are where the opening of the mouth is.
        1 => toward(face, 0.45),
        2 => toward(face, OPENING.0),
        3 => toward(face, OPENING.1),
        _ => (n as f32 / (SIDES / 2) as f32).powf(1.4) * PI,
    }
}

fn low_rows(face: &Face) -> [f32; 5] {
    let (chin, mouth) = (face.levels[0].0, face.build.mouth.0);
    [chin, chin + 0.008, chin + 0.020, chin.lerp(mouth - 0.034, 0.55), mouth - 0.034]
}

fn skull(m: &mut Shape, face: &Face, skin: Rgb, mood: f32) {
    let mouth = face.build.mouth.0;
    let chin = face.levels[0].0;
    // Close together at the mouth, where they follow its line.
    let [a, b, c, d, e] = low_rows(face);
    let heights = [a, b, c, d, e, mouth - 0.009, mouth - 0.001, mouth + 0.004, mouth.lerp(0.156, 0.6), 0.156, 0.172, 0.188, 0.205, 0.235, 0.275, 0.305, 0.330, 0.350, 0.365, 0.374];
    let angle = |i: usize| {
        let a = column(face, (i % SIDES).abs_diff(SIDES / 2));
        if i % SIDES < SIDES / 2 { a } else { -a }
    };
    let rows: Vec<Vec<Vec3>> = heights.iter().map(|&y| {
        (0..=SIDES).map(|i| {
            let a = angle(i);
            let bend = face.lips(face.on(a, y, 0.0).x, mood) - mouth;
            let y = y + bend * (1.0 - soft(0.004, 0.030, (y - mouth).abs())) * (1.0 - soft(0.7, 1.1, a.abs()));
            face.on(a, y, -0.030 * hollow(face, a, y, mood))
        }).collect()
    }).collect();
    // The hollow is dark as far down as the jaw ever opens it.
    let inside = |row: usize, i: usize| {
        let deep: f32 = [(row, i), (row, i + 1), (row + 1, i), (row + 1, i + 1)].map(|(r, k)| hollow(face, angle(k), rows[r][k].y, mood)).iter().sum();
        row >= 3 && deep > 1.0
    };
    let plain: Vec<Vec<Vec3>> = rows.iter().map(|row| row.iter().enumerate().map(|(i, p)| face.on(angle(i), p.y, 0.0)).collect()).collect();
    m.skin_as(&rows, &plain, |row, i| (!inside(row, i)).then_some(skin));
    // No light gets in there, or the lips would throw ragged shadows on it.
    let from = m.count();
    m.skin(&rows, |row, i| inside(row, i).then_some(DEEP));
    m.bend(from, |_| Vec3::NEG_Y);
    let (low, high) = (&rows[0], &rows[rows.len() - 1]);
    for i in 0..SIDES {
        m.tri(low[i + 1], low[i], v(0.0, chin, -0.02), skin);
        m.tri(high[i], high[i + 1], v(0.0, 0.378, 0.0), skin);
    }
}

/// What is below the lower lip. At its edges it goes into the head, so that nobody sees where it ends.
fn chin(m: &mut Shape, face: &Face, skin: Rgb, mood: f32) {
    const STEPS: usize = 18;
    let mouth = face.build.mouth.0;
    let low = face.levels[0].0;
    let [a, b, c, d, e] = low_rows(face);
    let heights = [low - 0.002, a, b, c, d, e, mouth - 0.012, mouth - 0.002, mouth - 0.018];
    let last = heights.len() - 1;
    let angle = |i: usize| {
        let n = i.abs_diff(STEPS / 2);
        // The third one is at the corner of the mouth.
        let a = if n == 3 { toward(face, RIM) } else { column(face, n) };
        if i < STEPS / 2 { a } else { -a }
    };
    let rows: Vec<Vec<Vec3>> = heights.iter().enumerate().map(|(r, &y)| {
        (0..=STEPS).map(|i| {
            let a = angle(i);
            let x = face.on(a, y, 0.0).x;
            let bend = face.lips(x, mood) - mouth;
            let y = y + bend * soft(0.45, 1.0, (y - low) / (mouth - low));
            // Beside the mouth it is well inside the cheek, which is narrower where its upper edge goes when it opens.
            let side = beside(face, x) * soft(0.070, 0.024, face.lips(x, mood) - y);
            let sunk = -0.0220 * side.max(soft(0.63, 0.78, a.abs()));
            match r {
                0 => v(face.on(a, low, 0.0).x * 0.45, low - 0.0005, -0.035),
                r if r == last => face.on(a, y, -0.020),
                // Thicker right below the lip, as it goes back a little when it opens.
                _ => face.on(a, y, if r == 5 || r == 6 { 0.0017 } else { 0.0006 } + sunk),
            }
        }).collect()
    }).collect();
    // Only between the corners it is dark, or that would show beside them when it opens.
    let within = STEPS / 2 - 2..STEPS / 2 + 2;
    // The first row is below the head, and the last one goes back down behind the lip.
    let plain: Vec<Vec<Vec3>> = rows.iter().enumerate().map(|(r, row)| row.iter().enumerate().map(|(i, p)| match r {
        0 => *p,
        r if r == last => face.on(angle(i), rows[last - 1][i].y + 0.004, 0.0),
        _ => face.on(angle(i), p.y, 0.0),
    }).collect()).collect();
    m.skin_as(&rows, &plain, |r, i| Some(if r + 1 == last && within.contains(&i) { MOUTH } else { skin }));
}

/// They are all a little too large, as those of puppets are.
const NOSE: f32 = 1.16;

/// A long soft pear, and a wing on each side of its tip.
/// `more` is for what goes over it, and leaves the upper half free.
fn nose(m: &mut Shape, face: &Face, warm: Rgb, more: f32) {
    let (long, wide, out) = face.build.nose;
    let wide = wide * NOSE;
    let tip = 0.238 - 0.058 * long;
    let base = -face.level(0.190).1;
    let path = [(0.0, 0.004, 0.0085), (0.26, -0.004, 0.0105), (0.56, -0.012, 0.0135), (0.84, -0.022, 0.0180), (1.0, -0.027, 0.0185), (1.14, -0.022, 0.0140)]
        .map(|(t, z, r): (f32, f32, f32)| (v(0.0, 0.238.lerp(tip, t), base + z * out + 0.002), r * wide + more, r * 0.94 * wide.min(1.1) + more));
    // What goes over it reaches further down, too.
    let path = path.map(|(at, wide, deep)| (at - Vec3::Y * more * ((at.y - 0.238) / (tip - 0.238)), wide, deep));
    tress(m, &path[if more > 0.0 { 2 } else { 0 }..], Vec3::NEG_Z, 12, warm);
    for side in [-1.0, 1.0] {
        puff(m, v(side * 0.0185 * wide, tip - 0.002, base - 0.007 * out), v(0.0105 * wide, 0.0105, 0.0135) + Vec3::splat(more), (6, 9), warm);
    }
}

/// The cloth of a mask over it.
pub fn covered_nose(kit: &mut Kit, color: Rgb) {
    let face = Face::of(kit);
    nose(kit.head(), &face, color, 0.0036);
}

/// A white ball in the head, dark in the middle, with a lid over it and a softer one below.
fn eye(m: &mut Shape, face: &Face, side: f32, (skin, iris): (Rgb, Rgb), eyes: &Eyes) {
    let ball = v(0.0262, 0.0262, 0.0200) * eyes.size;
    let (skin_at, _) = face.at(side * EYE.0, EYE.1);
    let at = skin_at + v(0.0, 0.0, ball.z - 0.0095);
    // Out to the side as the head is round there.
    let turned = Quat::from_rotation_y(-side * 0.14);
    let place = |p: Vec3| at + turned * p;
    let mut white = Shape::new();
    puff(&mut white, Vec3::ZERO, ball, (9, 14), WHITE);
    m.add(&white, Transform::from_translation(at).with_rotation(turned));
    // They look ahead, whichever way the ball is turned.
    let mut disc = |inner: Vec2, r: Vec2, out: f32, off: Vec2, color: Rgb| {
        let on = |p: Vec2| {
            let z = -(1.0 - (p / ball.xy()).length_squared()).max(0.0).sqrt() * ball.z - out;
            place(p.extend(z))
        };
        let middle = off - vec2(side * 0.0026, 0.0);
        for i in 0..14 {
            let [a, b] = [i, i + 1].map(|i| Vec2::from_angle(i as f32 / 14.0 * TAU));
            if inner == Vec2::ZERO {
                m.tri(on(middle), on(middle + r * b), on(middle + r * a), color);
            } else {
                m.quad(on(middle + inner * a), on(middle + inner * b), on(middle + r * b), on(middle + r * a), color);
            }
        }
    };
    let k = eyes.pupil;
    // One around the other and not on top of it, or they would flicker from a little further away.
    let [rim, middle, pupil] = [vec2(0.0148, 0.0158), vec2(0.0122, 0.0132), vec2(0.0080, 0.0092)].map(|r| r * k);
    disc(middle, rim, 0.0012, Vec2::ZERO, dim(iris, 0.58));
    disc(pupil, middle, 0.0012, Vec2::ZERO, iris);
    disc(Vec2::ZERO, pupil, 0.0012, Vec2::ZERO, INK);
    disc(Vec2::ZERO, vec2(0.0032, 0.0032), 0.0026, vec2(-0.0044, 0.0050), WHITE);
    let tilt = Quat::from_rotation_z(-side * eyes.falls);
    let mut lid = |edge: [(f32, f32); 4], color: Rgb| {
        let rows: Vec<Vec<Vec3>> = edge.iter().map(|&(up, big)| {
            let (s, c) = up.sin_cos();
            let mut row: Vec<Vec3> = (0..=10).map(|i| {
                let a = PI * 1.12 * (i as f32 / 10.0) - PI * 0.06;
                place(ball * big * (tilt * v(-a.cos() * c, s, -a.sin() * c)))
            }).collect();
            if edge[3].0 > 0.0 {
                row.reverse();
            }
            row
        }).collect();
        m.skin(&rows, |_, _| Some(color));
    };
    let (up, low) = eyes.lids;
    lid([(up, 1.09), (up + 0.05, 1.15), (up.lerp(1.45, 0.5), 1.16), (1.45, 1.05)], dim(skin, 0.94));
    lid([(low, 1.13), (low - 0.05, 1.165), (low.lerp(-1.45, 0.5), 1.165), (-1.45, 1.03)], mix(skin, 0xC4553F, 0.10));
    if eyes.lashes {
        // One dark line along the edge of the lid, that goes on a little at the outside.
        let line = [-0.62, -0.30, 0.0, 0.32, 0.64, 0.90, 1.16].map(|a: f32| {
            let (s, c) = (up + 0.02 + 0.10 * soft(0.7, 1.16, a)).sin_cos();
            let p = place(ball * (1.12 + 0.26 * soft(0.75, 1.16, a)) * (tilt * v(side * a.sin() * c, s, -a.cos() * c)));
            (p, if a > 1.0 || a < -0.5 { 0.0012 } else { 0.0034 }, 0.0034)
        });
        tress(m, &line, Vec3::Y, 6, INK);
    }
}

/// A bowl with a rim, turned a little to the front.
fn ear(m: &mut Shape, face: &Face, side: f32, skin: Rgb) {
    const AROUND: usize = 12;
    let turn = Quat::from_rotation_y(side * 0.38);
    let row = |out: f32, share: f32| -> Vec<Vec3> {
        (0..=AROUND).map(|i| {
            let (s, c) = ((i % AROUND) as f32 / AROUND as f32 * TAU).sin_cos();
            // Wider at the top than at the lobe.
            let wide = 0.025 + 0.006 * s;
            v(side * (face.level(EAR.0).0 - 0.006), EAR.0, EAR.1) + turn * v(side * out, s * 0.037 * share, -side * c * wide * share)
        }).collect()
    };
    let rows = [row(0.0, 0.80), row(0.020, 1.0), row(0.028, 0.86), row(0.018, 0.58), row(0.015, 0.0)];
    let inside = dim(flushed(skin), 0.80);
    m.skin(&rows, |i, _| Some(if i < 2 { flushed(skin) } else { inside }));
}

/// Beside the nose, below the eyes and on the forehead: folds, that stand out a little.
fn lines(m: &mut Shape, face: &Face, skin: Rgb, hat: bool) {
    let much = face.build.lines;
    if much == 0.0 {
        return;
    }
    let shade = dim(skin, 1.0 - 0.12 * much);
    let mouth = face.build.mouth;
    let mut fold = |points: &[(f32, f32, f32)]| {
        let path: Vec<_> = points.iter().map(|&(x, y, r)| {
            let (at, way) = face.at(x, y);
            (at + way * 0.0002, r, r * 0.8)
        }).collect();
        tress(m, &path, Vec3::NEG_Z, 6, shade);
    };
    let r = 0.0022 + 0.0016 * much;
    for side in [-1.0, 1.0] {
        fold(&[(side * 0.034, 0.182, r * 0.5), (side * 0.047, 0.168, r), (side * (mouth.1 + 0.014), mouth.0 + 0.018, r), (side * (mouth.1 + 0.017), mouth.0 - 0.004, r * 0.4)]);
    }
    // Under a hat nobody sees those.
    if much > 0.8 && !hat {
        for (y, half) in [(0.283, 0.044), (0.297, 0.034)] {
            fold(&[-1.0, -0.5, 0.0, 0.5, 1.0].map(|t: f32| (t * half, y + 0.003 * (1.0 - t * t), if t.abs() == 1.0 { 0.0008 } else { 0.0026 })));
        }
    }
}

/// A mark on the skin, this large.
pub fn mark(kit: &mut Kit, (x, y): (f32, f32), size: (f32, f32), color: Rgb) {
    let face = Face::of(kit);
    const AROUND: usize = 10;
    let on = |p: Vec2| {
        let (at, way) = face.at(x + p.x, y + p.y);
        at + way * 0.0022
    };
    let edge = |i: usize| {
        let (s, c) = (i as f32 / AROUND as f32 * TAU).sin_cos();
        on(vec2(c.signum() * c.abs().powf(0.8) * size.0, s.signum() * s.abs().powf(0.8) * size.1) / 2.0)
    };
    for i in 0..AROUND {
        kit.head().tri(on(Vec2::ZERO), edge(i + 1), edge(i), color);
    }
}

/// Cheeks that have been in the sun, as flat as the skin there.
pub fn rosy(kit: &mut Kit, color: Rgb) {
    let face = Face::of(kit);
    for side in [-1.0, 1.0] {
        // In rings, as it goes around the face.
        let rows: Vec<Vec<Vec3>> = [0.001, 0.4, 0.75, 1.0].iter().map(|k| {
            (0..=16).map(|i| {
                let (s, c) = ((i % 16) as f32 / 16.0 * TAU).sin_cos();
                let (at, way) = face.at(side * 0.070 + c * 0.022 * k, 0.166 + s * 0.017 * k);
                at + way * 0.0016
            }).collect()
        }).collect();
        kit.head().skin(&rows, |_, _| Some(color));
    }
}

/// A strap around the head at this height, so close to the skin that the hair and the ears are over it all the way around.
pub fn strap(kit: &mut Kit, (low, high): (f32, f32), color: Rgb) {
    const AROUND: usize = 34;
    let face = Face::of(kit);
    // A mask is under it, or stubble.
    let more = if kit.hood { 0.0078 } else if kit.shaved { 0.0062 } else { 0.0 };
    let row = |(y, out): (f32, f32)| -> Vec<Vec3> {
        let out = if out > 0.0 { out + more } else { out };
        (0..=AROUND).map(|i| face.on(PI - (i % AROUND) as f32 / AROUND as f32 * TAU, y, out)).collect()
    };
    let rows = [(low, -0.004), (low, 0.0033), ((low + high) / 2.0, 0.0037), (high, 0.0033), (high, -0.004)].map(row);
    kit.head().skin(&rows, |_, _| Some(color));
}

/// Cream on the nose and the cheeks.
pub fn cream(kit: &mut Kit, color: Rgb) {
    let face = Face::of(kit);
    let (long, wide, out) = face.build.nose;
    let wide = wide * NOSE;
    let tip = 0.238 - 0.058 * long;
    let base = -face.level(0.190).1;
    let path = [(0.62, -0.012, 0.0165), (0.78, -0.019, 0.0190), (0.92, -0.024, 0.0200)].map(|(t, z, r): (f32, f32, f32)| (v(0.0, 0.238.lerp(tip, t), base + z * out + 0.001), r * wide, r * wide * 0.96));
    tress(kit.head(), &path, Vec3::NEG_Z, 12, color);
    for side in [-1.0, 1.0] {
        let path = [0.046, 0.062, 0.080].map(|x: f32| {
            let (at, way) = face.at(side * x, 0.172 + (x - 0.046) * 0.18);
            (at + way * 0.0008, if x > 0.05 && x < 0.07 { 0.0075 } else { 0.0055 }, 0.0036)
        });
        tress(kit.head(), &path, Vec3::NEG_Z, 7, color);
    }
}

// ------------------------------------------------------------- Hair on faces

/// One of three tones, by the number of a lock.
fn strand(color: Rgb, lock: i32, seed: i32) -> Rgb {
    match scatter(lock, seed) {
        r if r < 0.32 => dim(color, 0.86),
        r if r < 0.68 => color,
        _ => mix(color, WHITE, 0.07),
    }
}

/// Something of hair on the face, the same on both sides: points with how wide it is there, and how far all of it stands out.
pub fn tuft(kit: &mut Kit, path: &[(f32, f32, f32)], out: f32, color: Rgb) {
    for side in [-1.0, 1.0] {
        tuft_on(kit, side, path, out, color);
    }
}

fn tuft_on(kit: &mut Kit, side: f32, path: &[(f32, f32, f32)], out: f32, color: Rgb) {
    let face = Face::of(kit);
    let path: Vec<_> = path.iter().map(|&(x, y, wide)| {
        let (at, way) = face.at(side * x, y);
        (at + way * out, wide, wide * 0.85)
    }).collect();
    tress_by(kit.head(), &path, Vec3::NEG_Z, 8, |i| strand(color, i as i32, 3));
}

/// What is on the upper lip, from the middle out: how far above the mouth, and how wide.
fn whiskers(kit: &mut Kit, path: &[(f32, f32, f32)], out: f32, color: Rgb) {
    let mouth = kit.shape.mouth.0;
    let path: Vec<_> = path.iter().map(|&(x, up, wide)| (x, mouth + up, wide)).collect();
    tuft(kit, &path, out, color);
}

pub fn moustache(kit: &mut Kit, color: Rgb) {
    whiskers(kit, &[(0.0, 0.027, 0.0100), (0.016, 0.027, 0.0140), (0.036, 0.021, 0.0135), (0.054, 0.010, 0.0100), (0.064, 0.0, 0.0050)], 0.006, color);
}

pub fn handlebar(kit: &mut Kit, color: Rgb) {
    if kit.felt {
        // Felt has no corners, so its ends go around in more steps.
        return whiskers(kit, &[
            (0.0, 0.024, 0.0110), (0.018, 0.025, 0.0145), (0.044, 0.018, 0.0130), (0.064, 0.0135, 0.0102), (0.079, 0.0155, 0.0084), (0.089, 0.023, 0.0072),
            (0.0935, 0.033, 0.0062), (0.0925, 0.043, 0.0052), (0.087, 0.050, 0.0042), (0.079, 0.0525, 0.0032), (0.073, 0.051, 0.0018),
        ], 0.008, color);
    }
    whiskers(kit, &[(0.0, 0.024, 0.0110), (0.018, 0.025, 0.0145), (0.044, 0.018, 0.0130), (0.070, 0.014, 0.0095), (0.088, 0.026, 0.0070), (0.092, 0.044, 0.0050), (0.082, 0.052, 0.0030)], 0.008, color);
}

/// Thick, and flat over the eyes unless somebody is in a mood.
pub fn brows(kit: &mut Kit, color: Rgb) {
    let up = kit.mood.clamp(-0.6, 1.0) * 0.006;
    // Most hats reach down to them. If only their inner ends were left, everybody would look angry.
    let y = if kit.tucked && !kit.low { BROW - 0.008 } else { BROW };
    for side in [-1.0, 1.0] {
        let y = y + kit.cocked(side);
        tuft_on(kit, side, &[(0.024, y + up * 0.4, 0.0062), (0.038, y + 0.002 + up, 0.0088), (0.058, y + 0.002 + up, 0.0085), (0.076, y - 0.004, 0.0050)], 0.004, color);
    }
}

pub fn scowl(kit: &mut Kit, color: Rgb) {
    tuft(kit, &[(0.015, 0.252, 0.0085), (0.036, 0.261, 0.0110), (0.060, 0.274, 0.0105), (0.082, 0.280, 0.0060)], 0.006, color);
}

/// One soft mass from ear to ear that hangs from the jaw, and a moustache that doesn't.
pub fn beard(kit: &mut Kit, color: Rgb) {
    const STEPS: usize = 34;
    let face = Face::of(kit);
    let (mouth, low) = (face.build.mouth.0, face.levels[0].0);
    // How far it stands out, and how high each row is: at the chin, below the cheeks and before the ears.
    let shape = [
        ([low - 0.006, low + 0.004, 0.085], -0.020),
        ([low - 0.034, low - 0.022, 0.066], 0.005),
        ([low - 0.018, low - 0.002, 0.090], 0.019),
        ([low + 0.030, low + 0.046, 0.145], 0.023),
        ([mouth - 0.022, 0.138, 0.235], 0.014),
        ([mouth - 0.015, 0.156, 0.262], -0.002),
    ];
    let rows: Vec<Vec<Vec3>> = shape.iter().map(|&(high, out)| {
        (0..=STEPS).map(|i| {
            let a = (1.0 - i as f32 / STEPS as f32 * 2.0) * (FRAC_PI_2 + 0.30);
            // 0 at the chin and 1 before the ears.
            let far = (a.abs() / FRAC_PI_2).min(1.0);
            let y = if far < 0.5 { high[0].lerp(high[1], soft(0.0, 0.5, far)) } else { high[1].lerp(high[2], far * 2.0 - 1.0) };
            // It hangs down from the jaw and doesn't follow the neck.
            // Every lock is a little thicker than the gap beside it, and ends where it likes.
            let gap = if i % 2 == 0 { 0.0 } else { 0.0042 * soft(0.0, 0.012, out) };
            let mut p = face.on(a, y.max(low + 0.034), out - gap);
            p.y = y + if y < low + 0.01 { gap * 1.6 + 0.006 * scatter(i as i32 / 2, 21) } else { 0.0 };
            p
        }).collect()
    }).collect();
    kit.jaw.skin(&rows, |i, k| Some(if i == 0 { dim(color, 0.75) } else { mix(color, strand(color, (k as i32 + 1) / 2 + i as i32 / 2 * 40, 9), 0.75) }));
    whiskers(kit, &[(0.0, 0.021, 0.0135), (0.022, 0.022, 0.0160), (0.046, 0.016, 0.0150), (0.066, 0.003, 0.0125), (0.078, -0.014, 0.0070)], 0.010, dim(color, 0.90));
}

// --------------------------------------------------------------------- Hair

/// How much of a head hair may cover: there is nothing in the way, a hat is on top, or one that comes down over the neck.
#[derive(Clone, Copy, PartialEq)]
enum Under {
    Nothing,
    Hat,
    Beanie,
}

fn under(kit: &Kit) -> Under {
    match (kit.tucked, kit.low) {
        (_, true) => Under::Beanie,
        (true, _) => Under::Hat,
        _ => Under::Nothing,
    }
}

/// Where the edge of a beanie is, by the angle from the middle of the front: high over the brow and low in the neck.
fn rim(a: f32) -> f32 {
    0.217 + 0.46 * 0.135 * a.cos()
}

/// The edge of hair that leaves the face and the ears free, from the middle of the front to that of the back: `front` is how
/// high it is over the brows, `burns` how far down it goes before the ears, and `nape` how far in the neck.
fn hairline(front: f32, burns: f32, nape: f32) -> impl Fn(f32) -> f32 {
    move |a: f32| along(&[(0.0, front), (0.62, front + 0.004), (0.98, front - 0.020), (1.18, burns), (1.30, burns), (1.40, 0.248), (1.80, 0.246), (2.02, nape + 0.05), (2.35, nape), (PI, nape - 0.004)], a.abs())
}

/// One sheet of hair over the whole head. For each angle `low` says where it begins. `thick` is by the angle and by how far
/// up it is, 0 at the edge and 1 on top. Locks are what `lock` makes thicker or thinner, by the same.
fn sheet(kit: &mut Kit, columns: usize, locks: bool, low: impl Fn(f32) -> f32, thick: impl Fn(f32, f32) -> f32, color: impl Fn(f32, f32) -> Rgb) {
    sheet_to(kit, columns, locks, 0.016, low, thick, color);
}

/// The same, which comes out this far below a hat.
fn sheet_to(kit: &mut Kit, columns: usize, locks: bool, most: f32, low: impl Fn(f32) -> f32, thick: impl Fn(f32, f32) -> f32, color: impl Fn(f32, f32) -> Rgb) {
    const UP: [f32; 9] = [0.0, 0.0, 0.10, 0.26, 0.44, 0.62, 0.78, 0.90, 1.0];
    let (face, under) = (Face::of(kit), under(kit));
    let row = |r: usize| -> Vec<Vec3> {
        (0..=columns).map(|i| {
            let a = PI - (i % columns) as f32 / columns as f32 * TAU;
            let (end, fade) = match under {
                Under::Nothing => (0.366, 0.05),
                Under::Hat => (0.284, 0.05),
                Under::Beanie => (rim(a) + 0.014, 0.036),
            };
            let from = low(a).min(end);
            let y = from.lerp(end, UP[r]);
            // By where it would be on a head without a hat.
            let share = ((y - from) / (0.366 - from).max(0.01)).clamp(0.0, 1.0);
            let gap = if locks && i % 2 == 1 { 0.0026 * soft(1.0, 0.7, share) } else { 0.0 };
            let mut out = if r == 0 { -0.012 } else { (thick(a, share) - gap) * [0.0, 0.62, 0.92, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0][r] };
            if under != Under::Nothing {
                out = out.min(0.0.lerp(most, soft(end, end - fade, y)) + 0.002);
                // All of it is in the hat there.
                if from > end - 0.004 {
                    out = -0.012;
                }
            }
            let mut p = face.on(a, y.max(face.levels[0].0 + 0.05), out);
            p.y = y + if under == Under::Nothing { out * soft(0.45, 1.0, share) } else { 0.0 };
            p
        }).collect()
    };
    let rows: Vec<_> = (0..UP.len()).map(row).collect();
    let tone = |r: usize, i: usize| {
        let lock = (i as i32 + 1) / 2 % (columns as i32 / 2);
        let color = color(PI - ((i as f32 + 0.5) / columns as f32) * TAU, UP[r]);
        if locks { strand(color, lock, 15) } else { color }
    };
    let m = kit.head();
    m.skin(&rows, |r, i| Some(if r == 0 { dim(tone(r, i), 0.75) } else { tone(r, i) }));
    if under == Under::Nothing {
        let high = &rows[rows.len() - 1];
        let middle = high[..columns].iter().sum::<Vec3>() / columns as f32 + Vec3::Y * 0.005;
        for i in 0..columns {
            m.tri(high[i], high[i + 1], middle, tone(8, i));
        }
    }
}

pub fn short(kit: &mut Kit, color: Rgb) {
    short_to(kit, 1.0, color);
}

/// How much of the short hair is left at the back, where something longer grows over it, by the same as in `sheet`.
fn shorn(neck: f32, a: f32, up: f32) -> f32 {
    1.0.lerp(neck, soft(1.55, 1.75, a.abs()) * soft(0.95, 0.74, up))
}

/// The same, only this much of it in the neck, for what else is there.
pub fn short_to(kit: &mut Kit, neck: f32, color: Rgb) {
    let line = hairline(0.292, 0.196, 0.105);
    // A few locks end lower than the ones beside them.
    let low = |a: f32| line(a) - 0.0075 * (a * 5.6 + 0.6).sin().max(0.0) * soft(0.95, 0.75, a.abs());
    sheet(kit, 56, true, low, |a, up| (0.009 + 0.010 * up + 0.006 * soft(1.2, 0.2, a.abs()) * soft(0.0, 0.3, up)) * shorn(neck, a, up), |_, _| color);
}

/// What is left of it: a thick ring from one temple around the back to the other, and nothing on top.
pub fn horseshoe(kit: &mut Kit, color: Rgb) {
    let (face, under) = (Face::of(kit), under(kit));
    const STEPS: usize = 36;
    let (top, full) = match under { Under::Nothing => (0.306, 1.7), Under::Hat => (0.272, 1.0), Under::Beanie => (0.226, 0.6) };
    let rows = [(0.0, -0.012), (0.0, 0.0055), (0.35, 0.015), (0.72, 0.016), (1.0, 0.006), (1.0, -0.012)].map(|(up, out)| {
        (0..=STEPS).map(|i| {
            let a = TAU - 1.16 - (TAU - 2.32) * i as f32 / STEPS as f32;
            let b = if a > PI { TAU - a } else { a };
            let low = along(&[(1.10, 0.214), (1.28, 0.194), (1.40, 0.240), (1.80, 0.240), (2.02, 0.150), (2.40, 0.104), (PI, 0.100)], b);
            let high = if under == Under::Beanie { rim(b) + 0.010 } else { along(&[(1.10, 0.250_f32.min(top)), (1.30, top), (PI, top + 0.006)], b) };
            let out = out - if i % 2 == 1 && out > 0.0 { 0.003 } else { 0.0 };
            face.on(a, low.lerp(high, up), if out > 0.0 { out * full } else { out })
        }).collect::<Vec<_>>()
    });
    kit.head().skin(&rows, |i, k| Some(if i == 0 { dim(color, 0.75) } else { strand(color, (k as i32 + 1) / 2, 19) }));
}

/// Balls of hair on the head, by angle, height and size.
pub fn balls(kit: &mut Kit, all: impl IntoIterator<Item = (f32, f32, f32)>, out: f32, color: Rgb) {
    let (face, under) = (Face::of(kit), under(kit));
    for (i, (a, y, r)) in all.into_iter().enumerate() {
        let end = match under { Under::Nothing => 1.0, Under::Hat => 0.215, Under::Beanie => 0.150 };
        if y > end {
            continue;
        }
        let at = face.on(a, y.min(0.370), out + r * 0.25) + Vec3::Y * (y - 0.370).max(0.0);
        let tone = strand(color, i as i32, 77);
        puff(kit.head(), at, Vec3::splat(r) * v(1.0, 0.94, 1.0), (6, 9), tone);
    }
}

pub fn curls(kit: &mut Kit, color: Rgb) {
    sheet(kit, 24, false, hairline(0.300, 0.200, 0.095), |_, up| 0.018 + 0.016 * up, |_, _| dim(color, 0.86));
    let ring = |n: usize, y: f32, r: f32, from: f32| (0..n).map(move |i| {
        let a = from + (TAU - 2.0 * from) * i as f32 / (n - 1) as f32;
        (a, y + 0.012 * (scatter(i as i32, n as i32) - 0.5), r * (0.92 + 0.16 * scatter(i as i32, 9 + n as i32)))
    });
    let all = ring(8, 0.112, 0.043, 1.75).chain(ring(10, 0.180, 0.047, 1.45)).chain(ring(12, 0.248, 0.048, 1.16)).chain(ring(14, 0.318, 0.047, 0.21)).chain(ring(8, 0.378, 0.046, 0.35)).chain([(0.0, 0.395, 0.060)]);
    balls(kit, all.collect::<Vec<_>>(), 0.014, color);
}

/// Combed back and tied: what a ponytail and a bun have in common.
fn combed(kit: &mut Kit, color: Rgb) {
    sheet(kit, 56, true, hairline(0.296, 0.214, 0.112), |_, up| 0.010 + 0.006 * up, |_, _| color);
}

pub fn ponytail(kit: &mut Kit, color: Rgb) {
    combed(kit, color);
    let (down, back) = if kit.low { (-0.095, 0.0) } else if kit.tucked { (-0.045, 0.0) } else { (0.0, 0.004) };
    let tail = [(0.274, 0.138, 0.018, 0.018), (0.262, 0.176, 0.034, 0.030), (0.200, 0.212, 0.047, 0.038), (0.090, 0.216, 0.049, 0.038), (-0.010, 0.196, 0.036, 0.028), (-0.062, 0.184, 0.008, 0.008)];
    // With a seat behind it, it can't stand out.
    let close = [(0.274, 0.138, 0.018, 0.018), (0.258, 0.166, 0.034, 0.026), (0.200, 0.176, 0.047, 0.029), (0.110, 0.164, 0.050, 0.030), (0.030, 0.140, 0.040, 0.026), (-0.020, 0.124, 0.008, 0.008)];
    let tail = if kit.seated { close.map(|(y, z, wide, thick)| ((y + 0.020) * (0.294 + down) / 0.294 - 0.020 - down, z, wide, thick)) } else { tail };
    let m = kit.head();
    tress(m, &tail.map(|(y, z, wide, thick)| (v(0.0, y + down, z + back), wide * 0.92, thick * 0.92)), Vec3::Z, 10, dim(color, 0.80));
    for (i, x) in [-0.62, 0.0, 0.62].into_iter().enumerate() {
        let lock = tail.map(|(y, z, wide, thick)| (v(x * wide, y + down - 0.004 * i as f32, z + back + 0.30 * thick), wide * 0.44, thick * 0.78));
        tress(m, &lock, Vec3::Z, 8, if i == 1 { mix(color, WHITE, 0.09) } else { color });
    }
    tress(m, &[(v(0.0, 0.272 + down, 0.146 + back), 0.024, 0.024), (v(0.0, 0.268 + down, 0.163 + back), 0.024, 0.024)], Vec3::Y, 10, dim(color, 0.55));
}

pub fn bun(kit: &mut Kit, color: Rgb) {
    combed(kit, color);
    // On top, or in the neck if there is a hat.
    let at = if kit.low { v(0.0, 0.140, 0.158) } else if kit.tucked { v(0.0, 0.190, 0.168) } else { v(0.0, 0.392, 0.062) };
    let way = (at - v(0.0, 0.24, 0.0)).normalize();
    let m = kit.head();
    puff(m, at + way * 0.022, v(0.062, 0.056, 0.062), (8, 12), color);
    let turn = Quat::from_rotation_arc(Vec3::Y, way);
    let mut band = Shape::new();
    super::fine::sleek(&mut band, &[(-0.016, 0.040, 0.040, 0.0), (-0.004, 0.046, 0.046, 0.0), (0.006, 0.040, 0.040, 0.0)], 14, |_, _| dim(color, 0.55));
    m.add(&band, Transform::from_translation(at - way * 0.012).with_rotation(turn));
}

/// Short in front, and down to the shoulders in the back, where the locks turn outward.
pub fn mullet(kit: &mut Kit, color: Rgb) {
    const STEPS: usize = 18;
    if !kit.tucked {
        sheet(kit, 52, true, hairline(0.294, 0.200, 0.140), |a, up| (0.009 + 0.011 * up + 0.006 * soft(1.2, 0.2, a.abs()) * soft(0.0, 0.3, up)) * shorn(0.47, a, up), |_, _| color);
    }
    let face = Face::of(kit);
    let more = face.level(0.12).0 - 0.1145;
    // Ears of felt stand out further.
    let behind = |y: f32| if kit.felt && y < 0.15 { 0.008 } else { 0.0 };
    let top = if kit.low { 0.206 } else { 0.292 };
    let rows: Vec<Vec<Vec3>> = [
        (-0.035, 0.100, 0.010, 0.040, 0.0, 0.0),
        (-0.058, 0.140, 0.122, 0.040, 1.0, 0.0),
        (-0.010, 0.124, 0.110, 0.038, 0.9, 0.0),
        (0.055, 0.146, 0.128, 0.036, 0.8, 0.0),
        (0.125, 0.153, 0.134, 0.030, 0.6, 0.0),
        (0.200, 0.149, 0.130, 0.024, 0.3, 0.02),
        (0.255, 0.142, 0.129, 0.018, 0.1, 0.30),
        (0.290, 0.137, 0.131, 0.012, 0.0, 0.40),
        (0.300, 0.118, 0.112, 0.010, 0.0, 0.40),
    ].iter().filter(|r| r.0 <= top + 0.01).map(|&(y, rx, rz, z, furrows, ahead): &(f32, f32, f32, f32, f32, f32)| {
        (0..=STEPS).map(|i| {
            let a = PI - ahead + (PI + ahead * 2.0) * i as f32 / STEPS as f32;
            let furrow = if i % 2 == 0 { 0.0 } else { furrows };
            // Closer to the neck where a beanie goes over it.
            let k = (1.0 - furrow * 0.060) * if kit.low { 1.0 - 0.09 * soft(0.05, 0.15, y) } else { 1.0 };
            v(a.cos() * (rx + more) * k, y + if y < 0.0 { furrow * 0.020 } else { 0.0 }, z + behind(y) - a.sin() * rz * k)
        }).collect()
    }).collect();
    let m = kit.head();
    m.skin(&rows, |i, k| Some(if i == 0 { dim(color, 0.75) } else { strand(color, (k as i32 + 1) / 2, 17) }));
    for pair in rows.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if b[0].y < 0.15 {
            m.quad(a[STEPS], a[0], b[0], b[STEPS], color);
        } else {
            let inward = |p: Vec3| p * v(0.6, 1.0, 0.6);
            m.quad(inward(a[0]), a[0], b[0], inward(b[0]), color);
            m.quad(a[STEPS], inward(a[STEPS]), inward(b[STEPS]), b[STEPS], color);
        }
    }
}

/// Shaved at the sides, and level on top.
pub fn flat_top(kit: &mut Kit, color: Rgb) {
    sheet(kit, 28, false, hairline(0.292, 0.205, 0.130), |_, up| 0.0052 + 0.004 * up, |_, _| color);
    if kit.tucked {
        return;
    }
    const STEPS: usize = 24;
    let row = |y: f32, k: f32, lift: f32| -> Vec<Vec3> {
        (0..=STEPS).map(|i| {
            let (s, c) = ((i % STEPS) as f32 / STEPS as f32 * TAU).sin_cos();
            let square = |t: f32| t.signum() * t.abs().powf(0.80);
            // Higher in front.
            v(square(c) * 0.128 * k, y + lift * (0.5 + s * 0.5), -square(s) * 0.142 * k)
        }).collect()
    };
    let rows = [row(0.252, 0.95, 0.046), row(0.276, 1.0, 0.030), row(0.330, 1.025, 0.008), row(0.392, 1.035, 0.010), row(0.403, 0.99, 0.012)];
    let m = kit.head();
    m.skin(&rows, |_, _| Some(color));
    let high = &rows[4];
    for i in 0..STEPS {
        m.tri(high[i], high[i + 1], v(0.0, 0.412, 0.0), mix(color, WHITE, 0.07));
    }
}

pub fn afro(kit: &mut Kit, color: Rgb) {
    let under = under(kit);
    if under != Under::Nothing {
        // What is between it and the hat.
        sheet(kit, 48, false, hairline(0.298, 0.222, 0.118), |_, _| 0.010, |_, _| dim(color, 0.92));
    }
    // Knobs that are there from one picture to the next.
    let rough = |i: usize, r: usize| 0.006 * (scatter(i as i32, r as i32 * 7) - 0.5);
    const COLUMNS: usize = 26;
    const ROWS: usize = 12;
    // Under a hat it is lower, and comes out at the sides.
    let (middle, high, wide) = match under { Under::Nothing => (0.262, 0.190, 0.205), Under::Hat => (0.186, 0.108, 0.182), Under::Beanie => (0.140, 0.086, 0.178) };
    let rows: Vec<Vec<Vec3>> = (0..=ROWS).map(|r| {
        let up = r as f32 / ROWS as f32 * PI;
        (0..=COLUMNS).map(|i| {
            let i = i % COLUMNS;
            let a = PI - i as f32 / COLUMNS as f32 * TAU;
            let k = 1.0 + rough(i, r) * 8.0;
            let mut p = v(0.0, middle, 0.030) + v(a.sin() * up.sin() * wide, -up.cos() * high, -a.cos() * up.sin() * wide * 0.95) * k;
            // The face looks out of it.
            let open = soft(1.10, 0.74, a.abs()) * soft(0.330, 0.290, p.y);
            if open > 0.0 {
                p.z = p.z.lerp(p.z.max(-0.096), open);
                p.x *= 1.0 - 0.10 * open;
            }
            p
        }).collect()
    }).collect();
    kit.head().skin(&rows, |r, i| Some(mix(color, strand(color, (r * 40 + i) as i32, 23), 0.45)));
}

/// Braided close to the head, and down to the shoulders.
pub fn braids(kit: &mut Kit, color: Rgb) {
    sheet(kit, 72, false, hairline(0.298, 0.222, 0.118), |a, up| {
        let ridge = ((a * 9.0).cos() * 0.5 + 0.5).powf(0.6);
        0.004 + 0.012 * ridge * soft(1.02, 0.85, up)
    }, |a, _| if (a * 9.0).cos() > -0.3 { mix(color, WHITE, 0.05) } else { dim(color, 0.70) });
    let m = kit.head();
    for side in [-1.0, 1.0] {
        for (from, to, long) in [(v(0.118, 0.150, 0.070), v(0.150, -0.080, 0.020), 8), (v(0.070, 0.135, 0.125), v(0.100, -0.110, 0.120), 9), (v(0.020, 0.130, 0.145), v(0.034, -0.120, 0.150), 9)] {
            for i in 0..long {
                let t = i as f32 / (long - 1) as f32;
                // Out over the shoulders first, and then down.
                let p = from.lerp(to, t) + v(0.0, 0.0, 0.012 * (t * PI).sin());
                let r = 0.0195 * (1.0 - 0.30 * t);
                puff(m, v(p.x * side, p.y, p.z), v(r, r * 1.02, r * 0.9), (5, 7), if i == long - 1 { 0xF5B82E } else { dim(color, if i % 2 == 0 { 1.0 } else { 0.90 }) });
            }
        }
    }
}

/// Combed over from a clean line on one side.
pub fn side_part(kit: &mut Kit, color: Rgb) {
    const PART: f32 = -0.62;
    sheet(kit, 60, true, hairline(0.292, 0.186, 0.104), |a, up| {
        let a = -a;
        let from = a - PART;
        let line = 1.0 - soft(0.16, 0.0, from.abs()) * soft(1.0, 0.75, up) * soft(1.6, 0.9, a.abs());
        // High where it leaves the line, and lower towards the other ear.
        let wave = soft(0.0, 0.25, from) * soft(1.9, 0.5, from) * 0.024 * soft(0.0, 0.35, up);
        (0.010 + 0.010 * up + wave) * (0.25 + 0.75 * line)
    }, |_, _| color);
}

/// Long, sunny, and never combed. It falls to both sides from the middle, and turns outward at the ends.
pub fn shaggy(kit: &mut Kit, color: Rgb) {
    let (face, under) = (Face::of(kit), under(kit));
    let line = |a: f32| along(&[(0.0, 0.312), (0.45, 0.292), (0.85, 0.258), (1.12, 0.215), (1.45, 0.190), (PI, 0.120)], a.abs());
    sheet(kit, 48, true, line, |_, up| 0.013 + 0.014 * up, |_, _| dim(color, 0.88));
    let top = |a: f32| match under { Under::Nothing => 0.364, Under::Hat => 0.270, Under::Beanie => rim(a) + 0.016 };
    // Ears of felt stand out further.
    let clear = if kit.felt { 0.004 } else { 0.0 };
    // For each lock on one side: where it begins and ends, how far down it hangs, and how wide it is.
    let locks = [
        (0.10, 0.74, 0.246, 0.024), (0.40, 1.06, 0.168, 0.027), (0.85, 1.30, 0.062, 0.029), (1.35, 1.66, 0.006, 0.031),
        (1.80, 1.98, -0.030, 0.032), (2.25, 2.34, -0.022, 0.032), (2.72, 2.76, -0.044, 0.033),
    ];
    for (i, &(from, to, end, wide)) in locks.iter().enumerate() {
        for side in [-1.0, 1.0] {
            // Never quite the same on both sides.
            let r = scatter(i as i32, side as i32 + 5);
            let end = end + 0.022 * (r - 0.5);
            // Those of the forehead are under the hat.
            if under != Under::Nothing && i < 2 {
                continue;
            }
            let steps = [0.0, 0.25, 0.55, 0.82, 1.0].map(|t: f32| {
                let y = top(from).lerp(end, t);
                let flick = if end < 0.1 { 0.020 * soft(0.70, 1.0, t) } else { 0.017 * soft(0.5, 1.0, t) };
                let out = if under == Under::Nothing { 0.021 } else { -0.008 + 0.024 * soft(0.0, 0.3, t) + clear * soft(0.15, 0.4, t) } + 0.007 * (t * PI).sin() + flick + 0.0035 * (i % 2) as f32;
                let a = side * from.lerp(to, soft(0.0, 0.85, t));
                let thin = [0.62, 1.0, 0.98, 0.66, 0.12][(t * 4.0).round() as usize];
                (face.on(a, y.max(0.110), out).with_y(y), wide * thin, 0.013 * (1.0 - 0.6 * t))
            });
            tress(kit.head(), &steps, v(side * to.sin(), 0.25, -to.cos()), 8, strand(color, i as i32, side as i32 + 9));
        }
    }
}

/// Smooth, with a fringe, down to the jaw, where it turns in.
pub fn bob(kit: &mut Kit, color: Rgb) {
    let line = |a: f32| along(&[(0.0, 0.276), (0.62, 0.270), (0.78, 0.236), (0.96, 0.070), (1.40, 0.056), (PI, 0.066)], a.abs());
    sheet_to(kit, 64, true, 0.034, line, |a, up| {
        let side = soft(0.70, 1.05, a.abs());
        // It hangs straight down where the head gets narrower.
        let hangs = side * (0.030 * soft(0.62, 0.12, up) + 0.012) - 0.010 * side * soft(0.10, 0.0, up);
        0.0115 + 0.007 * up + hangs
    }, |_, _| color);
}

/// Parted in the middle, and in large waves down to the shoulders.
pub fn waves(kit: &mut Kit, color: Rgb) {
    let (face, under) = (Face::of(kit), under(kit));
    let line = |a: f32| along(&[(0.0, 0.322), (0.40, 0.306), (0.80, 0.270), (1.05, 0.210), (1.40, 0.126), (2.2, 0.074), (PI, 0.060)], a.abs());
    sheet_to(kit, 56, true, 0.022, line, |a, up| 0.014 + 0.010 * up - 0.008 * soft(0.16, 0.0, a.abs()) * soft(0.0, 0.5, up), |_, _| dim(color, 0.90));
    let top = |a: f32| match under { Under::Nothing => 0.352, Under::Hat => 0.268, Under::Beanie => rim(a) + 0.006 };
    // For each lock on one side: where it begins and ends, how far down it hangs, and how wide it is.
    let locks = [
        (0.16, 1.02, -0.020, 0.030), (0.55, 1.24, -0.060, 0.034), (1.05, 1.52, -0.078, 0.036),
        (1.55, 1.86, -0.092, 0.038), (2.05, 2.24, -0.100, 0.038), (2.55, 2.62, -0.106, 0.038), (2.95, 2.98, -0.110, 0.036),
    ];
    const STEPS: usize = 10;
    for (i, &(from, to, end, wide)) in locks.iter().enumerate() {
        for side in [-1.0, 1.0] {
            let r = scatter(i as i32, side as i32 + 21);
            let end = end + 0.016 * (r - 0.5);
            // Those of the forehead are under the hat.
            if under != Under::Nothing && i < 2 {
                continue;
            }
            // Those in front are out of the eyes before they get that far down.
            let aside = if i < 2 { 0.36 } else { 0.62 };
            let steps: Vec<_> = (0..=STEPS).map(|k| {
                let t = k as f32 / STEPS as f32;
                let y = top(from).lerp(end, t);
                // Neighbors go the same way, or there would be gaps between them.
                let bend = ((0.27 - y) * 21.0 + 0.25 * i as f32).sin() * soft(0.25, 0.13, y);
                let near = if under == Under::Nothing { 0.018 } else { -0.004 + 0.023 * soft(0.0, 0.25, t) };
                // Every second one lies over its neighbors, and not in them.
                let out = near + 0.012 * soft(0.20, 0.05, y) + 0.015 * bend + 0.0042 * (i % 2) as f32;
                let a = side * (from.lerp(to, soft(0.0, aside, t)) + 0.085 * bend);
                // Around a square head they are further apart.
                let wide = wide * (1.0 + if i % 2 == 0 { 0.25 } else { 0.15 } * (face.edge(y) - 2.0));
                let thin = [0.60, 0.90, 1.0][k.min(2)] * soft(1.10, 0.86, t).max(0.14_f32);
                (face.on(a, y.max(0.105), out).with_y(y), wide * thin, 0.0165 * thin.max(0.4))
            }).collect();
            tress(kit.head(), &steps, v(side * to.sin(), 0.10, -to.cos()), 8, strand(color, i as i32, side as i32 + 23));
        }
    }
}

/// Shaved at the sides, and a comb of locks that stand up from the forehead to the neck.
pub fn mohawk(kit: &mut Kit, color: Rgb) {
    // What is shaved is hardly more than a shade on the skin.
    let stubble = mix(kit.skin, dim(color, 0.42), 0.26);
    let least = if kit.felt { 0.0056 } else { 0.0031 };
    sheet(kit, 38, false, hairline(0.296, 0.230, 0.130), |_, up| least + 0.0050 * up * up, |_, _| stubble);
    if kit.tucked {
        return;
    }
    const LOCKS: usize = 15;
    // There is a headrest behind whoever sits.
    let low = if kit.seated { 0.55 } else { 1.0 };
    let face = Face::of(kit);
    for i in 0..LOCKS {
        let t = i as f32 / (LOCKS - 1) as f32;
        let a = 0.66 + t * 2.54;
        let (s, c) = a.sin_cos();
        let way = v(0.0, s, -c);
        let y = 0.245 + 0.125 * s;
        // On top the head is flat, and at the ends it is where the face says.
        let root = if s > 0.80 { v(0.0, y, -c * 0.142) } else { face.on(if c > 0.0 { 0.0 } else { PI }, y, 0.0) };
        let long = along(&[(0.0, 0.092), (0.20, 0.150), (0.42, 0.166), (0.72, 0.122), (1.0, 0.056)], t) * 1.0.lerp(low, soft(0.55, 0.85, t)) * if i % 2 == 0 { 1.0 } else { 0.80 };
        // The tips lean back a little.
        let tip = (way + v(0.0, 0.0, 0.16)).normalize();
        let path = [
            (root - way * 0.014, 0.0300, 0.0235),
            (root + way * long * 0.16, 0.0310, 0.0230),
            (root + way * long * 0.52, 0.0270, 0.0165),
            (root + (way * 0.6 + tip * 0.4) * long * 0.82, 0.0130, 0.0085),
            (root + (way * 0.4 + tip * 0.6) * long, 0.0030, 0.0026),
        ];
        tress(kit.head(), &path, Vec3::X, 8, strand(color, i as i32, 41));
    }
}

/// Up and back over the forehead in one large roll.
pub fn pompadour(kit: &mut Kit, color: Rgb) {
    sheet(kit, 56, true, hairline(0.294, 0.180, 0.104), |a, up| {
        let front = soft(1.25, 0.15, a.abs());
        0.009 + 0.010 * up + front * 0.034 * soft(0.0, 0.30, up)
    }, |_, _| color);
    if kit.tucked {
        return;
    }
    let roll = |x: f32| {
        let t = x / 0.105;
        let k = (1.0 - t * t).max(0.0).sqrt();
        (v(x, 0.352 + 0.020 * k, -0.104 + 0.030 * t * t), 0.030 + 0.026 * k, 0.034 + 0.020 * k)
    };
    let path = [-0.098, -0.084, -0.066, -0.044, -0.020, 0.006, 0.030, 0.052, 0.072, 0.088, 0.098].map(roll);
    tress_by(kit.head(), &path, Vec3::NEG_Z, 12, |i| strand(color, i as i32, 29));
}
