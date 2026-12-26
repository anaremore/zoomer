//! The one dashboard without a needle: a wide dark window with everything in it made of segments, as people thought in
//! the eighties that all of them would be by now. What is not lit is there too, but only just.
//!
//! Here is what they look like. `cluster` says which of them are lit.

use bevy::prelude::*;
use sim::CarKind;

use super::{AMBER, FRONT, LIME, Visor, craft::recess, shade, v};
use crate::{
    art::{Rgb, Shape},
    signs::{Face, write},
};

pub fn has(kind: CarKind) -> bool {
    kind == CarKind::Dogleg
}

/// The middle of the window, and half of it.
const AT: Vec3 = Vec3::new(0.0, -0.1850, FRONT + 0.0005);
const HALF: Vec2 = Vec2::new(0.1855, 0.0600);
/// The bottom of it, what is off, and what is on.
const GLASS: f32 = 0.0013;
const OFF: f32 = GLASS + 0.0015;
const ON: f32 = OFF + 0.0015;
const SMOKE: Rgb = 0x0C0D15;

/// Steps of the revs, and from which on it gets serious.
pub const STEPS: usize = 28;
pub const SERIOUS: usize = 24;

/// Where the last digit of the speed is, the way to the one before it, and how high they are. Above and to the left of
/// where a hand comes past when the wheel is turned.
const SPEED: (Vec2, f32, f32) = (Vec2::new(-0.0450, 0.0135), 0.0465, 0.0690);
const GEAR: (Vec2, f32) = (Vec2::new(0.1190, -0.0215), 0.0440);

/// How it looks when it is off.
fn faint(color: Rgb) -> Rgb {
    let part = |shift: u32| ((((color >> shift) & 255) as f32 * 0.19 + ((SMOKE >> shift) & 255) as f32 * 0.9) as u32) << shift;
    part(16) | part(8) | part(0)
}

/// Its parts are, as everywhere: the top, right above, right below, the bottom, left below, left above, the middle.
fn segments(m: &mut Shape, lit: u8, color: Rgb) {
    const HIGH: f32 = 0.5;
    const WIDE: f32 = 0.27;
    const HALF: f32 = 0.062;
    const GAP: f32 = 0.014;
    let (y, x) = (HIGH - HALF, WIDE - HALF);
    let ends = [
        ((-x, y), (x, y)), ((x, y), (x, 0.0)), ((x, 0.0), (x, -y)), ((-x, -y), (x, -y)), ((-x, 0.0), (-x, -y)), ((-x, y), (-x, 0.0)), ((-x, 0.0), (x, 0.0)),
    ];
    for (i, (a, b)) in ends.into_iter().enumerate().filter(|(i, _)| lit >> i & 1 == 1) {
        let (a, b) = (Vec2::from(a), Vec2::from(b));
        let along = (b - a).normalize();
        let (a, b, side) = (a + along * GAP, b - along * GAP, along.perp() * if i == 6 { HALF * 0.9 } else { HALF });
        // They lean a little, all of them.
        let p = |p: Vec2| v(p.x + p.y * 0.12, p.y, 0.0);
        let (from, to) = (along * HALF, along * -HALF);
        let edge = [a, a + from - side, b + to - side, b, b + to + side, a + from + side].map(p);
        for k in 1..5 {
            m.tri(edge[0], edge[k], edge[k + 1], color);
        }
    }
}

/// Which of them make a sign. The gears that are none are letters.
const fn sign(text: char) -> u8 {
    match text {
        '0' => 0b0111111,
        '1' => 0b0000110,
        '2' => 0b1011011,
        '3' => 0b1001111,
        '4' => 0b1100110,
        '5' => 0b1101101,
        '6' => 0b1111101,
        '7' => 0b0000111,
        '8' => 0b1111111,
        '9' => 0b1101111,
        'r' => 0b1010000,
        'n' => 0b1010100,
        _ => 0,
    }
}

fn digits(signs: &[char], color: Rgb) -> Vec<Shape> {
    signs.iter().map(|text| {
        let mut m = Shape::new();
        segments(m.glowing(), sign(*text), color);
        m
    }).collect()
}

/// 0 to 9.
pub fn numbers() -> Vec<Shape> {
    digits(&['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'], LIME)
}

/// Reverse, nothing, and those that go forward.
pub fn gears() -> Vec<Shape> {
    digits(&['r', 'n', '1', '2', '3', '4', '5', '6'], AMBER)
}

/// Where a digit of the speed goes, counted from the last one, and where the gear.
pub fn place(back: usize) -> Transform {
    let (at, step, high) = SPEED;
    Transform::from_translation(AT + (at - Vec2::X * step * back as f32).extend(ON)).with_scale(Vec3::new(high, high, 1.0))
}

pub fn gear() -> Transform {
    Transform::from_translation(AT + GEAR.0.extend(ON)).with_scale(Vec3::new(GEAR.1, GEAR.1, 1.0))
}

/// Everything else that is lit is drawn where it belongs.
pub fn window() -> Transform {
    Transform::from_translation(AT)
}

/// The revs climb as the engine pulls: hardly at first, and then all at once.
fn ramp(m: &mut Shape, steps: std::ops::Range<usize>, z: f32, color: impl Fn(Rgb) -> Rgb) {
    const REACH: f32 = 0.1735;
    let line = |x: f32| {
        let t = ((x + 0.002) / 0.108).clamp(0.0, 1.0);
        let up = t * t * (3.0 - 2.0 * t);
        (-0.0420 + 0.0800 * up + (x / REACH).max(0.0) * 0.0030, 0.0058 + 0.0052 * up + (x / REACH).max(0.0) * 0.0015)
    };
    let step = REACH * 2.0 / STEPS as f32;
    for i in steps {
        let (a, b) = (-REACH + i as f32 * step + 0.0013, -REACH + (i + 1) as f32 * step - 0.0013);
        let ((ya, ha), (yb, hb)) = (line(a), line(b));
        m.quad(v(a, ya - ha, z), v(b, yb - hb, z), v(b, yb + hb, z), v(a, ya + ha, z), color(if i < SERIOUS { LIME } else { AMBER }));
    }
}

/// The revs, this many steps of them.
pub fn revs(steps: usize) -> Shape {
    let mut m = Shape::new();
    ramp(m.glowing(), 0..steps, ON, |c| c);
    m
}

/// What the speed is in.
pub fn unit(text: &str) -> Shape {
    let mut m = Shape::new();
    write(m.glowing(), Face::Road, text, v(-0.0060, -0.0135, ON), 0.0175, 0.0300, LIME);
    m
}

/// The window with all that is off in it, and the two things that never change: half a tank, and not too warm.
pub fn cluster(m: &mut Shape, rim: Rgb) {
    recess(m, AT, (HALF, 0.007), (0.0045, 0.0080), rim, SMOKE);
    m.glowing();
    let mut off = Shape::new();
    ramp(off.glowing(), 0..STEPS, OFF, faint);
    m.add(&off, window());
    let mut all = |at: Vec2, high: f32, color: Rgb| {
        let mut it = Shape::new();
        segments(it.glowing(), 0b1111111, faint(color));
        m.add(&it, Transform::from_translation(AT + at.extend(OFF)).with_scale(Vec3::new(high, high, 1.0)));
    };
    for back in 0..3 {
        all(SPEED.0 - Vec2::X * SPEED.1 * back as f32, SPEED.2, LIME);
    }
    all(GEAR.0, GEAR.1, AMBER);
    for (x, share) in [(0.1515, 4), (0.1670, 2)] {
        for i in 0..6 {
            let (on, y) = (i < share, -0.0405 + i as f32 * 0.0066);
            m.cube(AT + v(x, y, if on { ON } else { OFF }), v(0.0110, 0.0040, 0.0004), if on { AMBER } else { faint(AMBER) });
        }
    }
    m.indoors();
}

/// A box with its upper corners cut off, open to the driver: the wall, the edge and the top.
fn boxed(m: &mut Shape, (x, half): (f32, f32), high: f32, (out, front): (f32, f32), colors: [Rgb; 3]) {
    const CUT: f32 = 0.016;
    const LOW: f32 = -0.262;
    const THICK: f32 = 0.0085;
    let visor = Visor { low: LOW, wall: FRONT, out, front, thick: THICK, colors };
    let top = |at: f32| high - (CUT - (half - (at - x).abs())).max(0.0);
    for (from, to) in [(-half, CUT - half), (CUT - half, half - CUT), (half - CUT, half)] {
        visor.draw(m, (x + from, x + to), 1, top);
    }
    let [wall, edge, up] = colors;
    let lip = FRONT + out - THICK * 0.45;
    for side in [-1.0f32, 1.0] {
        let (outer, inner) = (x + side * half, x + side * (half - 0.0075));
        let (a, b) = (top(outer) - THICK, top(inner) - THICK);
        let mut sheet = |p: [Vec3; 4], color: Rgb| {
            if side > 0.0 { m.quad(p[0], p[1], p[2], p[3], color) } else { m.quad(p[1], p[0], p[3], p[2], color) };
        };
        sheet([v(inner, LOW, lip), v(outer, LOW, lip), v(outer, a, lip), v(inner, b, lip)], shade(edge, 0.86));
        sheet([v(outer, LOW, lip), v(outer, LOW, front), v(outer, top(outer) - 0.004, front), v(outer, a, lip)], shade(up, 0.80));
        sheet([v(inner, LOW, FRONT), v(inner, LOW, lip), v(inner, b, lip), v(inner, b, FRONT)], shade(wall, 0.55));
    }
}

pub fn hood(m: &mut Shape, colors: [Rgb; 3]) {
    boxed(m, (0.0, 0.1965), -0.1085, (0.030, -0.86), colors);
}

/// The lower one next to it.
pub fn box_beside(m: &mut Shape, colors: [Rgb; 3]) {
    boxed(m, (0.3130, 0.0890), -0.1500, (0.024, -0.80), colors);
}
