//! What is on the reels. All of it is print: flat pieces with a drawn rim, one over the other. A symbol keeps its
//! outline on every machine, so that what was learned on one holds on all, and only its `Finish` differs.

use protocol::slots::Symbol;

use super::{kit::fan, *};

pub const INK: Rgb = 0x23202E;
/// How far two layers are apart, whatever the size, so that they never flicker. A symbol has six at most.
pub const LAYER: f32 = 0.004;
/// How wide and high a symbol of size 1 is, with its rim.
pub const BOX: (f32, f32) = (0.205, 0.170);
const RIM: f32 = 0.0062;

const PAPER: Rgb = 0xFFFDF2;
const YOLK: Rgb = 0xF2A42C;
const BUTTER: Rgb = 0xFFD677;
const OCHRE: Rgb = 0xB46F1C;
const RED: Rgb = 0xDE3B2C;
const ORANGE: Rgb = 0xF07C2A;

/// How a kind of machine prints its symbols.
pub struct Finish {
    pub ink: Rgb,
    /// What becomes of every color but that of the rim.
    pub paint: fn(Rgb) -> Rgb,
}

/// Bright enamel, as on a badge.
pub const ENAMEL: Finish = Finish { ink: INK, paint: |c| c };

/// Pressed into sheet metal and painted with what the workshop had: cooler, and with a blue shade.
const PRESSED: Finish = Finish { ink: 0x1B2B45, paint: |c| match c {
    0x1FA3A8 | 0x7FE0D6 | 0x147480 => signs::fade(c, 0x2F62B8, 0.62),
    YOLK | BUTTER => signs::fade(c, 0xFF7E2E, 0.30),
    PAPER => 0xFFFFFF,
    INK => 0x1B2B45,
    _ => c,
} };

/// Cut out of paper that has lain in the sand.
const PAPERY: Finish = Finish { ink: 0x54291C, paint: |c| if c == INK { 0x54291C } else { signs::fade(c, 0xE89A4A, 0.20) } };

/// Printed from blocks of wood, as a notice on a door: blue, a dull green, and red and gold for what is worth money.
const STAMPED: Finish = Finish { ink: 0x1C3550, paint: |c| {
    let [r, g, b] = [16, 8, 0].map(|shift| (c >> shift & 0xFF) as f32 / 255.0);
    let light = r * 0.30 + g * 0.59 + b * 0.11;
    if matches!(c, 0x37A75A | 0x1F7547 | 0x86D98A) {
        // Whoever looks for flags looks for green.
        signs::fade(c, 0x35809A, 0.22)
    } else if matches!(c, YOLK | BUTTER | OCHRE) {
        signs::fade(c, 0xC98A3A, 0.35)
    } else if r > 0.5 && g < 0.62 && r - b > 0.35 {
        if light > 0.40 { 0xE4573D } else { 0xA8322E }
    } else if light > 0.72 {
        0xFFF8E6
    } else if light > 0.42 {
        0x6FAFC4
    } else if light > 0.27 {
        0x3B7C98
    } else {
        0x1C3550
    }
} };

/// By the kind of the machine.
pub const FINISHES: [&Finish; 4] = [&ENAMEL, &PRESSED, &PAPERY, &STAMPED];

/// Draws flat pieces by layers, for whoever looks along -z at them. Where they turn doesn't matter.
pub struct Pen<'a> {
    pub m: &'a mut Shape,
    pub finish: &'a Finish,
    pub at: Vec3,
    pub size: f32,
}

type Dot = (f32, f32);

impl Pen<'_> {
    fn dots(&mut self, layer: usize, dots: &[Dot], color: Rgb) {
        let (at, size) = (self.at + Vec3::Z * layer as f32 * LAYER, self.size);
        let area: f32 = (0..dots.len()).map(|i| (dots[i], dots[(i + 1) % dots.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
        let mut all: Vec<Vec3> = dots.iter().map(|d| at + v(d.0, d.1, 0.0) * size).collect();
        if area < 0.0 {
            all[1..].reverse();
        }
        for i in 1..all.len() - 1 {
            self.m.tri(all[0], all[i], all[i + 1], color);
        }
    }

    /// A piece whose every corner is seen from its first.
    pub fn flat(&mut self, layer: usize, dots: &[Dot], color: Rgb) {
        self.dots(layer, dots, (self.finish.paint)(color));
    }

    /// Only the rim of a piece without dents, so that several can share one.
    pub fn rim(&mut self, layer: usize, dots: &[Dot]) {
        let n = dots.len();
        let turns = (0..n).map(|i| (dots[i], dots[(i + 1) % n])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>().signum();
        // Every side goes out by as much. A sharp corner is cut short.
        let out = |i: usize| {
            let (a, b) = (Vec2::from(dots[i % n]), Vec2::from(dots[(i + 1) % n]));
            let way = (b - a).normalize_or_zero();
            Vec2::new(way.y, -way.x) * turns
        };
        let wide: Vec<Dot> = (0..n).map(|i| {
            let (a, b) = (out(i + n - 1), out(i));
            let both = (a + b).normalize_or_zero();
            (Vec2::from(dots[i]) + both * RIM / both.dot(b).max(0.55)).into()
        }).collect();
        self.dots(layer, &wide, self.finish.ink);
    }

    /// A piece with its rim one layer below.
    pub fn piece(&mut self, layer: usize, dots: &[Dot], color: Rgb) {
        self.rim(layer, dots);
        self.flat(layer + 1, dots, color);
    }

    pub fn round(&mut self, layer: usize, c: Dot, (w, h): (f32, f32), sides: usize, color: Rgb) {
        self.flat(layer, &ring(c, (w, h), sides), color);
    }

    /// Round, with its rim one layer below.
    pub fn ball(&mut self, layer: usize, c: Dot, (w, h): (f32, f32), sides: usize, color: Rgb) {
        self.dots(layer, &ring(c, (w + RIM, h + RIM), sides), self.finish.ink);
        self.round(layer + 1, c, (w, h), sides, color);
    }

    /// Part of a ring, between two angles in degrees.
    pub fn bow(&mut self, layer: usize, c: Dot, (from, to): (f32, f32), (inner, outer): (f32, f32), steps: usize, color: Rgb) {
        let at = |i: usize, r: f32| {
            let a = mix(from, to, i as f32 / steps as f32).to_radians();
            (c.0 + a.cos() * r, c.1 + a.sin() * r)
        };
        for i in 0..steps {
            self.dots(layer, &[at(i, inner), at(i, outer), at(i + 1, outer), at(i + 1, inner)], color);
        }
    }

    pub fn word(&mut self, layer: usize, face: Face, text: &str, c: Dot, size: f32, most: f32, color: Rgb) {
        let at = self.at + v(c.0 * self.size, c.1 * self.size, layer as f32 * LAYER);
        write(self.m, face, text, at, size * self.size, most * self.size, (self.finish.paint)(color));
    }
}

fn ring(c: Dot, (w, h): (f32, f32), sides: usize) -> Vec<Dot> {
    (0..sides).map(|i| (i as f32 + 0.5) / sides as f32 * TAU).map(|a| (c.0 + a.cos() * w, c.1 + a.sin() * h)).collect()
}

/// In the middle of a box of `BOX` times `size`, for whoever looks along -z at it.
pub fn symbol(m: &mut Shape, finish: &Finish, what: Symbol, at: Vec3, size: f32) {
    let pen = &mut Pen { m, finish, at, size };
    match what {
        Symbol::Albatross => albatross(pen),
        Symbol::Seven => seven(pen),
        Symbol::Cup => cup(pen),
        Symbol::Tire => tire(pen),
        Symbol::Flag => flag(pen),
        Symbol::Tee => tee(pen),
        // Dollah prints his own: see `dollah::symbol`.
        _ => {}
    }
}

/// Dressed for the occasion, and not impressed by whoever pulls.
fn albatross(pen: &mut Pen) {
    let feathers: [[Dot; 4]; 3] = [
        [(0.030, 0.010), (0.066, 0.004), (0.096, 0.026), (0.093, 0.050)],
        [(0.020, 0.004), (0.052, -0.018), (0.084, -0.006), (0.080, 0.018)],
        [(0.012, 0.000), (0.036, -0.040), (0.064, -0.032), (0.062, 0.002)],
    ];
    let arm: [Dot; 6] = [(0.044, 0.012), (0.060, 0.021), (0.095, 0.052), (0.087, 0.066), (0.052, 0.061), (0.044, 0.054)];
    for side in [-1.0f32, 1.0] {
        let turned = |all: &[Dot]| all.iter().map(|d| (d.0 * side, d.1)).collect::<Vec<Dot>>();
        for one in &feathers {
            pen.piece(0, &turned(one), YOLK);
        }
        pen.rim(0, &turned(&arm));
        pen.flat(2, &turned(&arm), BUTTER);
        for slit in [[(0.044, 0.007), (0.080, 0.011), (0.080, 0.018)], [(0.040, -0.003), (0.062, -0.018), (0.062, -0.010)]] {
            pen.flat(2, &turned(&slit), OCHRE);
        }
    }
    pen.ball(2, (0.0, -0.030), (0.028, 0.045), 10, PAPER);
    pen.ball(2, (-0.005, 0.046), (0.031, 0.031), 12, PAPER);
    pen.flat(4, &[(0.008, -0.070), (0.021, -0.055), (0.025, -0.030), (0.021, -0.008), (0.010, -0.030)], 0xCDB48C);
    // A tie, a beak that has seen better fish, and one eyebrow.
    for side in [-1.0, 1.0] {
        pen.flat(4, &[(0.0, 0.006), (side * 0.021, 0.017), (side * 0.021, -0.005)], RED);
    }
    let (beak, hook) = ([(0.013, 0.037), (0.056, 0.036), (0.062, 0.047), (0.050, 0.055), (0.013, 0.061)], [(0.044, 0.042), (0.060, 0.022), (0.066, 0.040), (0.060, 0.048)]);
    pen.rim(4, &beak);
    pen.rim(4, &hook);
    pen.flat(5, &beak, ORANGE);
    pen.flat(5, &hook, ORANGE);
    pen.round(4, (-0.003, 0.049), (0.0068, 0.0085), 8, INK);
    pen.flat(4, &[(-0.019, 0.060), (0.003, 0.0655), (0.001, 0.0715), (-0.021, 0.066)], INK);
}

/// Cut from a thick board, with a line of light in it.
fn seven(pen: &mut Pen) {
    let parts: [Vec<Dot>; 4] = [
        vec![(-0.078, 0.010), (-0.050, 0.022), (-0.046, 0.050), (-0.046, 0.079), (-0.078, 0.079)],
        vec![(-0.078, 0.042), (0.076, 0.042), (0.076, 0.079), (-0.078, 0.079)],
        vec![(0.016, 0.044), (0.076, 0.044), (0.040, -0.014), (-0.020, -0.014)],
        vec![(-0.020, -0.014), (0.040, -0.014), (0.028, -0.071), (-0.046, -0.071)],
    ];
    for part in &parts {
        let shade: Vec<Dot> = part.iter().map(|d| (d.0 + 0.007, d.1 - 0.007)).collect();
        pen.rim(0, part);
        pen.rim(0, &shade);
        pen.flat(1, &shade, 0x8E1F2B);
        pen.flat(2, part, RED);
    }
    for line in [
        [(-0.066, 0.057), (0.054, 0.057), (0.058, 0.065), (-0.066, 0.065)],
        [(0.040, 0.050), (0.051, 0.050), (0.018, -0.012), (0.008, -0.012)],
        [(0.008, -0.012), (0.018, -0.012), (0.000, -0.060), (-0.014, -0.060)],
    ] {
        pen.flat(3, &line, 0xFFE2B8);
    }
}

/// With what was won in it: one ball.
fn cup(pen: &mut Pen) {
    pen.ball(0, (0.0, 0.052), (0.027, 0.027), 12, PAPER);
    for x in [-0.010, 0.006] {
        pen.round(2, (x, 0.066 + x * 0.3), (0.0034, 0.0034), 5, 0xB9B4A6);
    }
    for (c, turn) in [(-0.056, 90.0), (0.056, -90.0)] {
        let ink = pen.finish.ink;
        pen.bow(0, (c, 0.008), (turn, turn + 180.0), (0.0115, 0.0400), 4, ink);
        pen.bow(1, (c, 0.008), (turn + 4.0, turn + 176.0), (0.0180, 0.0335), 4, YOLK);
    }
    pen.piece(0, &[(-0.010, -0.056), (0.010, -0.056), (0.010, -0.030), (-0.010, -0.030)], YOLK);
    pen.piece(0, &[(-0.046, -0.078), (0.046, -0.078), (0.034, -0.057), (-0.034, -0.057)], 0x8C4A2E);
    pen.piece(2, &[(-0.056, 0.030), (-0.047, -0.008), (-0.022, -0.036), (0.022, -0.036), (0.047, -0.008), (0.056, 0.030)], 0x1FA3A8);
    pen.piece(2, &[(-0.064, 0.034), (0.064, 0.034), (0.064, 0.048), (-0.064, 0.048)], BUTTER);
    pen.flat(4, &[(-0.048, 0.024), (-0.041, -0.006), (-0.030, -0.018), (-0.032, 0.024)], 0x7FE0D6);
    pen.flat(4, &[(0.049, 0.027), (0.042, -0.008), (0.028, -0.006), (0.035, 0.027)], 0x147480);
    pen.flat(4, &[(0.042, -0.008), (0.020, -0.033), (0.010, -0.033), (0.028, -0.006)], 0x147480);
    let star: Vec<Dot> = (0..10).map(|i| (i as f32 / 10.0 * TAU, if i % 2 == 0 { 0.019 } else { 0.0085 })).map(|(a, r)| (a.sin() * r, a.cos() * r)).collect();
    // From its middle, as no corner sees all of it.
    for i in 0..5 {
        let k = i * 2;
        pen.flat(4, &[(0.0, 0.0), star[(k + 9) % 10], star[k], star[k + 1]], BUTTER);
    }
}

/// Good for another thousand miles, says the nail.
fn tire(pen: &mut Pen) {
    let tread: Vec<Dot> = (0..32).map(|i| (((i / 2) as f32 + if i % 2 == 0 { 0.14 } else { 0.86 }) / 16.0 * TAU, if i / 2 % 2 == 0 { 0.0845 } else { 0.0765 })).map(|(a, r)| (a.cos() * r, a.sin() * r)).collect();
    let ink = pen.finish.ink;
    fan(pen.m, pen.at, &tread.iter().map(|d| Vec2::from(*d) * pen.size).collect::<Vec<_>>(), ink);
    pen.round(1, (0.0, 0.0), (0.071, 0.071), 12, 0x4C4658);
    pen.bow(2, (0.0, 0.0), (100.0, 172.0), (0.058, 0.066), 2, 0x9A93A8);
    pen.round(2, (0.0, 0.0), (0.052, 0.052), 12, PAPER);
    pen.round(3, (0.0, 0.0), (0.041, 0.041), 12, INK);
    pen.round(4, (0.0, 0.0), (0.035, 0.035), 12, 0xC4D2D8);
    for i in 0..5 {
        let (way, side) = (Vec2::from_angle((i as f32 + 0.25) / 5.0 * TAU), Vec2::from_angle((i as f32 + 0.25) / 5.0 * TAU + FRAC_PI_2));
        let p = |out: f32, by: f32| (way * out + side * by).into();
        pen.flat(5, &[p(0.013, -0.003), p(0.029, -0.0075), p(0.029, 0.0075), p(0.013, 0.003)], INK);
    }
    pen.round(5, (0.0, 0.0), (0.0085, 0.0085), 6, YOLK);
}

/// On the nineteenth, in the sand: three of them open the bunker.
fn flag(pen: &mut Pen) {
    pen.ball(0, (0.006, -0.060), (0.086, 0.0185), 12, 0xF6D28E);
    pen.round(2, (-0.050, -0.057), (0.018, 0.0065), 8, INK);
    pen.flat(2, &[(-0.030, -0.0765), (0.034, -0.0765), (0.022, -0.0695), (-0.040, -0.0695)], 0xD9A95A);
    for part in [[(-0.040, -0.008), (0.012, 0.006), (0.012, 0.064), (-0.040, 0.077)], [(0.012, 0.006), (0.090, 0.031), (0.090, 0.037), (0.012, 0.064)]] {
        pen.piece(0, &part, 0x37A75A);
    }
    pen.flat(2, &[(-0.040, -0.008), (0.012, 0.006), (0.012, 0.018), (-0.040, 0.005)], 0x1F7547);
    pen.flat(2, &[(0.012, 0.006), (0.090, 0.031), (0.090, 0.034), (0.012, 0.018)], 0x1F7547);
    pen.flat(2, &[(-0.036, 0.065), (0.012, 0.054), (0.012, 0.064), (-0.036, 0.076)], 0x86D98A);
    pen.word(3, Face::Slab, "19", (-0.007, 0.036), 0.066, 0.056, PAPER);
    pen.piece(2, &[(-0.055, -0.056), (-0.046, -0.056), (-0.046, 0.066), (-0.055, 0.066)], PAPER);
    pen.ball(2, (-0.0505, 0.074), (0.0065, 0.0065), 6, YOLK);
    pen.ball(2, (0.048, -0.046), (0.015, 0.015), 8, PAPER);
}

/// It has heard what comes next.
fn tee(pen: &mut Pen) {
    let (plate, stick) = ([(-0.030, -0.024), (0.030, -0.024), (0.050, 0.000), (-0.050, 0.000)], [(-0.004, -0.078), (0.004, -0.078), (0.015, -0.022), (-0.015, -0.022)]);
    pen.rim(0, &plate);
    pen.rim(0, &stick);
    pen.flat(1, &plate, ORANGE);
    pen.flat(1, &stick, ORANGE);
    pen.flat(2, &[(0.012, -0.024), (0.030, -0.024), (0.050, 0.000), (0.037, 0.000)], 0xB14A1C);
    pen.flat(2, &[(0.001, -0.078), (0.004, -0.078), (0.015, -0.024), (0.003, -0.024)], 0xB14A1C);
    pen.flat(2, &[(-0.031, -0.019), (-0.021, -0.019), (-0.035, -0.004), (-0.042, -0.004)], 0xFFB169);
    pen.ball(2, (0.0, 0.036), (0.043, 0.0425), 14, PAPER);
    pen.bow(4, (0.0, 0.036), (-78.0, 28.0), (0.0335, 0.042), 3, 0xD3C8B4);
    for side in [-1.0f32, 1.0] {
        pen.round(4, (side * 0.0135, 0.040), (0.0062, 0.0090), 6, INK);
        pen.flat(5, &[(side * 0.0135 - 0.001, 0.0425), (side * 0.0135 + 0.003, 0.0425), (side * 0.0135 + 0.001, 0.047)], PAPER);
        pen.flat(4, &[(side * 0.008, 0.0585), (side * 0.024, 0.052), (side * 0.024, 0.0575), (side * 0.008, 0.064)], INK);
    }
    for side in [-1.0f32, 1.0] {
        pen.flat(4, &[(side * 0.011, 0.0155), (0.0, 0.0200), (0.0, 0.0250), (side * 0.011, 0.0205)], INK);
    }
}
