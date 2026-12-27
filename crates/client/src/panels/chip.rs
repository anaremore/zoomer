//! The inside of the Chip Shot, which is later in time than all the others: a bare slab of folded steel from door to
//! door. The speed is light on the windshield, thrown up from a slot in the slab, and beside it one dark slate stands on
//! golden contacts like a chip and shows the course. Nothing else glows but one small lens.
//!
//! Here is what all of that looks like. `headup` says what is lit.

use std::f32::consts::TAU;

use bevy::prelude::*;
use sim::Road;

use super::{DECK, v};
use crate::{
    art::{Rgb, Shape},
    folded::{Fold, Of, middle, stroke},
    legends::chip_shot::GOLD,
};

/// Steel, with its light and its darker neighbors, and two near-blacks.
const STEEL: [Rgb; 4] = [0xB9BCC8, 0xCDD0DA, 0x9EA1B2, 0x9194AA];
const DEEP: Rgb = 0x3A3550;
const BLACK: Rgb = 0x2A2440;
/// The one warm color in here, in a few planes of leather.
pub const RUST: Rgb = 0x8A4B32;
/// What is written in light: the numbers, and the one warm color beside them.
const CREAM: Rgb = 0xFFF2CC;
const WARM: Rgb = 0xFF7A3A;
/// The slab: its top, the fold that catches the light, its face below that, and its rise to the glass.
pub const SLAB: [Rgb; 4] = [0x8C8FA6, 0xA6A9BA, 0x6F728B, 0x676A84];
/// The middle of the car, seen from the driver, and both doors.
const MX: f32 = 0.36;
const XL: f32 = -0.55;
const XR: f32 = 1.27;
/// Where the slab meets the glass and where its top ends. It is as high as every dashboard, and up to `SILL` it folds
/// up to the glass.
const ZB: f32 = -1.085;
const ZD: f32 = -0.74;
const SILL: f32 = -0.14;

/// Everything in here that does not move.
pub fn cabin(_paint: Rgb) -> Shape {
    let mut c = Fold::new();
    c.of(Of::Indoors);
    slab(&mut c);
    slate(&mut c);
    bridge(&mut c);
    for side in [-1.0, 1.0] {
        door(&mut c, side);
        posts(&mut c, side);
    }
    c.of(Of::Indoors).rod(v(MX - 0.72, 0.215, -0.32), v(MX + 0.72, 0.215, -0.32), (0.023, 0.023), 4, BLACK);
    c.m
}

/// One sheet of steel, folded twice toward the driver, with a dark gap under it.
fn slab(c: &mut Fold) {
    let [deck, fold, face, rise] = SLAB;
    // The first fold, the second one, and where the underside ends.
    let (zh, yh, zf, yf, zu, yu) = (-0.64, -0.285, -0.62, -0.335, -0.72, -0.345);
    // It stops short of the doors: a dark gap at each end.
    let (x0, x1) = (XL + 0.075, XR - 0.075);
    let (high, zc) = (SILL - 0.040, ZB - 0.02);
    // The notch that the bridge comes out of.
    let (n0, n1, nz) = (MX - 0.115, MX + 0.115, -0.80);
    let flat = |c: &mut Fold, x: (f32, f32), z: (f32, f32), y: f32, color: Rgb| {
        c.poly(&[v(x.0, y, z.0), v(x.1, y, z.0), v(x.1, y, z.1), v(x.0, y, z.1)], color, Vec3::Y);
    };
    let lens = SLOT.0.0 + 0.038;
    for (x, z) in [((x0, -SLOT.1), (ZB, ZD)), ((-SLOT.1, SLOT.1), (ZB, SLOT.0.0)), ((-SLOT.1, SLOT.1), (SLOT.0.1, ZD)), ((SLOT.1, n0), (ZB, ZD)), ((n0, n1), (ZB, nz)), ((n1, x1), (ZB, ZD))] {
        flat(c, x, z, DECK, deck);
    }
    c.poly(&[v(x0, DECK, ZB), v(x1, DECK, ZB), v(x1, high, zc), v(x0, high, zc)], rise, v(0.0, 0.2, 1.0));
    for (a, b) in [(x0, n0), (n1, x1)] {
        c.poly(&[v(a, DECK, ZD), v(b, DECK, ZD), v(b, yh, zh), v(a, yh, zh)], fold, v(0.0, 1.0, 1.0));
        c.poly(&[v(a, yh, zh), v(b, yh, zh), v(b, yf, zf), v(a, yf, zf)], face, Vec3::Z);
        c.poly(&[v(a, yf, zf), v(b, yf, zf), v(b, yu, zu), v(a, yu, zu)], DEEP, Vec3::NEG_Y);
    }
    let end = |from: f32| [(from, DECK), (ZD, DECK), (zh, yh), (zf, yf), (zu, yu), (from, yu)];
    for (x, out) in [(x0, -1.0), (x1, 1.0)] {
        c.poly(&end(ZB).map(|(z, y)| v(x, y, z)), face, Vec3::X * out);
        c.poly(&[v(x, DECK, ZB), v(x, high, zc), v(x, high, zc - 0.012), v(x, yu, ZB - 0.012), v(x, yu, ZB)], face, Vec3::X * out);
    }
    // Where the light comes from: a shallow dark tray with one lens in it, the one small lamp.
    let low = DECK - 0.012;
    flat(c, (-SLOT.1, SLOT.1), (SLOT.0.1, SLOT.0.0), low, BLACK);
    for (z, out) in [(SLOT.0.0, 1.0), (SLOT.0.1, -1.0)] {
        c.poly(&[v(-SLOT.1, low, z), v(SLOT.1, low, z), v(SLOT.1, DECK, z), v(-SLOT.1, DECK, z)], DEEP, Vec3::Z * out);
    }
    for (x, out) in [(-SLOT.1, 1.0), (SLOT.1, -1.0)] {
        c.poly(&[v(x, low, SLOT.0.0), v(x, low, SLOT.0.1), v(x, DECK, SLOT.0.1), v(x, DECK, SLOT.0.0)], DEEP, Vec3::X * out);
    }
    c.rod(v(0.0, low, lens), v(0.0, low + 0.006, lens), (0.024, 0.024), 14, DEEP);
    c.of(Of::Glow).rod(v(0.0, low + 0.006, lens), v(0.0, low + 0.009, lens), (0.015, 0.015), 14, CREAM);
    c.of(Of::Indoors);
    // The notch is dark inside.
    for (x, out) in [(n0, 1.0), (n1, -1.0)] {
        c.poly(&end(nz).map(|(z, y)| v(x, y, z)), BLACK, Vec3::X * out);
    }
    c.poly(&[v(n0, DECK, nz), v(n1, DECK, nz), v(n1, yu, nz), v(n0, yu, nz)], BLACK, Vec3::Z);
    flat(c, (n0, n1), (zu, nz), yu, BLACK);
    // The dark frame under the glass, and a wall behind everything, so that nothing of the world shows below the
    // windshield.
    let (l, r, floor) = (XL - 0.02, XR + 0.02, -0.72);
    c.poly(&[v(l, high, zc - 0.012), v(r, high, zc - 0.012), v(r, SILL, zc - 0.016), v(l, SILL, zc - 0.016)], BLACK, v(0.0, 0.2, 1.0));
    flat(c, (l, r), (zc - 0.016, zc - 0.036), SILL, BLACK);
    c.poly(&[v(l, floor, zc - 0.036), v(r, floor, zc - 0.036), v(r, SILL, zc - 0.036), v(l, SILL, zc - 0.036)], BLACK, Vec3::Z);
    // Under the slab: the gap, one dark lower plane, and the floor.
    let (ylow, zlow) = (-0.425, -0.70);
    c.poly(&[v(l, yu, zu), v(r, yu, zu), v(r, ylow, zlow), v(l, ylow, zlow)], BLACK, Vec3::Z);
    c.poly(&[v(l, ylow, zlow), v(r, ylow, zlow), v(r, floor, -0.90), v(l, floor, -0.90)], DEEP, v(0.0, 0.3, 1.0));
    flat(c, (l, r), (0.6, -0.95), floor, BLACK);
}

/// The slot in the slab: from where to where it goes, and half its width.
const SLOT: ((f32, f32), f32) = ((-0.995, -0.895), 0.082);

// ---------------------------------------------------------------------------------------------------- The slate

/// Where its lower edge is, how wide and high its face is, and how thick it is.
const SLATE: (Vec3, Vec2, f32) = (Vec3::new(0.33, DECK + 0.022, -0.985), Vec2::new(0.27, 0.090), 0.016);
const DARK: Rgb = 0x1E1930;
const PALE: Rgb = 0xC4BFB2;
const DIM: Rgb = 0x55506F;

/// Along it, up it, and out of it: it is turned a little to the driver, and leans back.
fn slanted() -> [Vec3; 3] {
    let ((sa, ca), (sb, cb)) = (0.25f32.sin_cos(), 0.17f32.sin_cos());
    let flat = v(-sa, 0.0, ca);
    [v(ca, 0.0, sa), v(-sb * flat.x, cb, -sb * flat.z), v(cb * flat.x, sb, cb * flat.z)]
}

/// A place on its face, from its middle and its lower edge, that far in front of it.
pub fn on_slate(at: Vec2, out: f32) -> Vec3 {
    let [along, up, ahead] = slanted();
    SLATE.0 + along * at.x + up * at.y + ahead * out
}

/// One dark slate in a slim steel edge, on its contacts: a pin under it and a foot on the deck, in one piece.
fn slate(c: &mut Fold) {
    let (from, size, thick) = SLATE;
    let [along, up, ahead] = slanted();
    let (w, edge) = (size.x / 2.0, 0.005);
    c.slanted(from, [along, up, ahead], [(-w, w), (0.0, size.y), (-thick, 0.0)], BLACK);
    for reach in [
        [(-w - edge, w + edge), (size.y, size.y + edge), (-thick, 0.007)],
        [(-w - edge, w + edge), (-edge, 0.0), (-thick, 0.007)],
        [(-w - edge, -w), (0.0, size.y), (-thick, 0.007)],
        [(w, w + edge), (0.0, size.y), (-thick, 0.007)],
    ] {
        c.slanted(from, [along, up, ahead], reach, STEEL[1]);
    }
    let flat = v(ahead.x, 0.0, ahead.z).normalize();
    for i in -2..=2 {
        let foot = v(from.x, DECK, from.z) + along * (i as f32 * 0.05);
        c.slanted(foot, [along, Vec3::Y, flat], [(-0.006, 0.006), (-0.01, 0.022), (-0.013, -0.003)], GOLD);
        c.slanted(foot, [along, Vec3::Y, flat], [(-0.006, 0.006), (-0.01, 0.004), (-0.003, 0.024)], GOLD);
    }
    let corner = |x: f32, y: f32| on_slate(Vec2::new(x, y), 0.004);
    c.of(Of::Glow).poly(&[corner(-w, 0.0), corner(w, 0.0), corner(w, size.y), corner(-w, size.y)], DARK, ahead);
    c.of(Of::Indoors);
}

/// A line on the slate.
fn drawn(m: &mut Shape, points: &[Vec2], width: f32, color: Rgb) {
    let sides = stroke(points, width, false);
    for two in sides.windows(2) {
        let [a, b, c, d] = [two[0][0], two[1][0], two[1][1], two[0][1]].map(|p| on_slate(p, INK));
        quad(m, [a, b, c, d], slanted()[2], color);
    }
}

/// A flat face that looks where `out` is.
fn quad(m: &mut Shape, [a, b, c, d]: [Vec3; 4], out: Vec3, color: Rgb) {
    if (b - a).cross(c - a).dot(out) >= 0.0 { m.quad(a, b, c, d, color) } else { m.quad(d, c, b, a, color) };
}

/// How far in front of the slate what is drawn on it is, and the dot that moves over that.
const INK: f32 = 0.0065;
/// From where to where the line of the course goes, the height of its middle, and how far it may leave that.
const LINE: (f32, f32, f32, f32) = (-0.105, 0.100, 0.044, 0.013);
/// Meters of road between two points of it, and how long a bend takes to leave it again.
const STEP: f32 = 25.0;
const FORGETS: f32 = 260.0;

/// How long the road is that the slate shows, if it is one that leads somewhere.
pub fn length(road: Road) -> Option<f32> {
    match road {
        Road::PuttPalace | Road::CarMeet | Road::Casino => None,
        Road::CutUp => Some(sim::cutup::LAP),
        _ => Some(sim::COURSE_LENGTH),
    }
}

/// The course as one line across the slate, point by point: it leaves its middle where the road bends, up for a bend to
/// the left, and comes back to it on a straight. Where there is no course, a calm level line.
pub fn path(road: Road) -> Vec<Vec2> {
    let (from, to, middle, most) = LINE;
    let Some(long) = length(road) else { return vec![Vec2::new(from, middle), Vec2::new(to, middle)] };
    let count = (long / STEP) as usize;
    let mut off = 0.0;
    let ups: Vec<f32> = (0..=count)
        .map(|i| {
            // Finer than the points are apart, or a short bend would fall between two of them.
            for k in 0..5 {
                off += (-road.curvature((i as f32 + k as f32 / 5.0) * STEP) - off / FORGETS) * STEP / 5.0;
            }
            off
        })
        .collect();
    let widest = ups.iter().fold(0.0f32, |most, up| most.max(up.abs()));
    // A road that is nearly straight is drawn as that, not as its smallest wiggle made large.
    let size = most / widest.max(0.25);
    ups.iter().enumerate().map(|(i, up)| Vec2::new(from + (to - from) * i as f32 / count as f32, middle + up * size)).collect()
}

/// Where on that line something is that is this far along the road.
pub fn along(path: &[Vec2], share: f32) -> Vec2 {
    let at = share.clamp(0.0, 1.0) * (path.len() - 1) as f32;
    let i = (at as usize).min(path.len() - 2);
    path[i].lerp(path[i + 1], at - i as f32)
}

/// That line as it is drawn, with a small flag at its end if it has one.
pub fn course(road: Road) -> Shape {
    let (path, mut m) = (path(road), Shape::new());
    m.glowing();
    drawn(&mut m, &path, 0.0065, PALE);
    if length(road).is_some() {
        let end = path[path.len() - 1] + Vec2::new(0.003, 0.004);
        drawn(&mut m, &[end, end + Vec2::Y * 0.028], 0.003, PALE);
        let cloth = [Vec2::new(0.0015, 0.028), Vec2::new(0.0015, 0.014), Vec2::new(0.017, 0.021)].map(|p| on_slate(end + p, INK));
        let out = slanted()[2];
        if (cloth[1] - cloth[0]).cross(cloth[2] - cloth[0]).dot(out) >= 0.0 { m.tri(cloth[0], cloth[1], cloth[2], PALE) } else { m.tri(cloth[0], cloth[2], cloth[1], PALE) };
    }
    m
}

/// Where you are: a warm dot, and around it a gap in the line. Around the lower middle of the slate, to be moved over it.
pub fn dot() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let out = slanted()[2];
    // Far enough apart that the two never fight.
    for (r, ahead, color) in [(0.0135, 0.002, DARK), (0.0085, 0.005, WARM)] {
        let ring: Vec<Vec3> = (0..8).map(|i| on_slate(Vec2::from_angle(i as f32 * TAU / 8.0) * r, INK + ahead) - SLATE.0).collect();
        for i in 1..7 {
            if (ring[i] - ring[0]).cross(ring[i + 1] - ring[0]).dot(out) >= 0.0 { m.tri(ring[0], ring[i], ring[i + 1], color) } else { m.tri(ring[0], ring[i + 1], ring[i], color) };
        }
    }
    m
}

/// Where the dot goes for a place on the line.
pub fn dot_at(at: Vec2) -> Vec3 {
    on_slate(at, 0.0)
}

/// How many cells the charge has.
pub const CELLS: usize = 5;

/// The charge: one short row of cells, this many of them full.
pub fn charge(full: usize) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    for i in 0..CELLS {
        let x = LINE.0 + i as f32 * 0.019;
        let corners = [(x, 0.012), (x + 0.014, 0.012), (x + 0.014, 0.018), (x, 0.018)].map(|(x, y)| on_slate(Vec2::new(x, y), INK));
        quad(&mut m, corners, slanted()[2], if i < full { PALE } else { DIM });
    }
    m
}

// -------------------------------------------------------------------------------------------- Light on the glass

/// Where the numbers float, low over the hood: how far ahead, their foot, how they lean with the glass, and how their
/// digits slant.
const HUD: (f32, f32, f32, f32) = (-0.90, -0.098, 0.5, 0.14);
/// A digit: how high and wide, how thick its strokes, and how far it is to the next one.
const DIGIT: (f32, f32, f32, f32) = (0.046, 0.0285, 0.0060, 0.0400);
/// The dark edge of a stroke: how much wider than it, and how far behind it.
const EDGE: (f32, f32) = (0.0066, 0.003);
/// The bar under them: from where to where, and how far below their foot.
const BAR: (f32, f32, f32) = (-0.068, 0.068, -0.0075);
/// How many steps of power it shows.
pub const STEPS: usize = 16;

fn on_glass(x: f32, y: f32) -> Vec3 {
    let (z, foot, lean, slant) = HUD;
    v(x + slant * y, foot + y, z + lean * y)
}

/// The strokes of a digit, in a box one wide and one high. Those of the 0 and the 8 are closed.
fn strokes(digit: usize) -> (&'static [&'static [(f32, f32)]], bool) {
    const ALL: [&[&[(f32, f32)]]; 10] = [
        &[&[(0.28, 1.0), (0.72, 1.0), (1.0, 0.80), (1.0, 0.20), (0.72, 0.0), (0.28, 0.0), (0.0, 0.20), (0.0, 0.80)]],
        &[&[(0.30, 0.78), (0.62, 1.0), (0.62, 0.0)]],
        &[&[(0.0, 1.0), (0.72, 1.0), (1.0, 0.80), (1.0, 0.60), (0.0, 0.0), (1.0, 0.0)]],
        &[&[(0.0, 1.0), (1.0, 1.0), (0.44, 0.56), (0.72, 0.56), (1.0, 0.38), (1.0, 0.20), (0.72, 0.0), (0.0, 0.0)]],
        &[&[(0.80, 0.0), (0.80, 1.0), (0.0, 0.30), (1.0, 0.30)]],
        &[&[(1.0, 1.0), (0.0, 1.0), (0.0, 0.56), (0.72, 0.56), (1.0, 0.38), (1.0, 0.20), (0.72, 0.0), (0.0, 0.0)]],
        &[&[(0.86, 1.0), (0.28, 1.0), (0.0, 0.80), (0.0, 0.20), (0.28, 0.0), (0.72, 0.0), (1.0, 0.20), (1.0, 0.38), (0.72, 0.56), (0.0, 0.56)]],
        &[&[(0.0, 1.0), (1.0, 1.0), (0.34, 0.0)]],
        &[
            &[(0.26, 1.0), (0.74, 1.0), (0.94, 0.86), (0.94, 0.68), (0.74, 0.54), (0.26, 0.54), (0.06, 0.68), (0.06, 0.86)],
            &[(0.26, 0.54), (0.74, 0.54), (1.0, 0.38), (1.0, 0.18), (0.74, 0.0), (0.26, 0.0), (0.0, 0.18), (0.0, 0.38)],
        ],
        &[&[(0.14, 0.0), (0.72, 0.0), (1.0, 0.20), (1.0, 0.80), (0.72, 1.0), (0.28, 1.0), (0.0, 0.80), (0.0, 0.62), (0.28, 0.44), (1.0, 0.44)]],
    ];
    (ALL[digit % 10], matches!(digit % 10, 0 | 8))
}

/// One digit of the speed, with its lower left corner in the middle under the numbers.
pub fn digit(digit: usize) -> Shape {
    let (high, wide, thick, _) = DIGIT;
    let mut m = Shape::new();
    m.glowing();
    let (lines, closed) = strokes(digit);
    for line in lines {
        let points: Vec<Vec2> = line.iter().map(|p| Vec2::new(p.0 * wide, p.1 * high)).collect();
        // A dark edge behind every stroke, or the light is lost over pale sand.
        for (thick, behind, color) in [(thick + EDGE.0, EDGE.1, DARK), (thick, 0.0, CREAM)] {
            let sides = stroke(&points, thick, closed);
            for i in 0..if closed { sides.len() } else { sides.len() - 1 } {
                let (a, b) = (sides[i], sides[(i + 1) % sides.len()]);
                let corners = [a[0], b[0], b[1], a[1]].map(|p| on_glass(p.x, p.y) - Vec3::Z * behind);
                quad(&mut m, corners, Vec3::Z, color);
            }
        }
    }
    m
}

/// How far right of the middle one of `count` digits is, counted from the first.
pub fn digit_at(i: usize, count: usize) -> f32 {
    let (_, wide, _, step) = DIGIT;
    (i as f32 - (count as f32 - 1.0) / 2.0) * step - wide / 2.0 - HUD.3 * DIGIT.0 / 2.0
}

/// The thin bar for the power, this many steps of it. What is left of it is only just there.
pub fn power(steps: usize) -> Shape {
    let (from, to, y) = BAR;
    let mut m = Shape::new();
    m.glowing();
    let full = from + (to - from) * steps as f32 / STEPS as f32;
    let mut piece = |a: f32, b: f32, half: f32, color: Rgb| {
        if b > a {
            quad(&mut m, [on_glass(a, y - half), on_glass(b, y - half), on_glass(b, y + half), on_glass(a, y + half)], Vec3::Z, color);
        }
    };
    piece(from, full, 0.0024, WARM);
    piece(full + if steps > 0 { 0.004 } else { 0.0 }, to, 0.0011, 0xB0705A);
    m
}

// ------------------------------------------------------------------------------------------------ Everything else

/// It comes floating out of the notch at the middle of the car, with one big machined knob on it and leather let
/// into its top.
fn bridge(c: &mut Fold) {
    let (top, half, knob) = (-0.275, 0.085, -0.525);
    let (z0, z1) = (-0.76, -0.16);
    let (l, r) = (MX - half, MX + half);
    let section = [(z0, top), (z1, top), (z1 + 0.03, top - 0.03), (z1 + 0.03, top - 0.07), (z0, top - 0.07)];
    let mid = section.iter().fold(Vec2::ZERO, |sum, p| sum + Vec2::new(p.0, p.1)) / section.len() as f32;
    for (i, color) in [None, Some(STEEL[3]), Some(SLAB[2]), Some(DEEP), Some(BLACK)].into_iter().enumerate() {
        let (a, b) = (section[i], section[(i + 1) % section.len()]);
        if let Some(color) = color {
            c.poly(&[v(l, a.1, a.0), v(l, b.1, b.0), v(r, b.1, b.0), v(r, a.1, a.0)], color, v(0.0, (a.1 + b.1) / 2.0 - mid.y, (a.0 + b.0) / 2.0 - mid.x));
        }
    }
    for (x, out) in [(l, -1.0), (r, 1.0)] {
        c.poly(&section.map(|(z, y)| v(x, y, z)), SLAB[2], Vec3::X * out);
    }
    // Its top: steel around the knob, then leather in a frame of it.
    let (rim, from, to, deep) = (0.014, -0.445, z1 - 0.016, 0.008);
    let flat = |c: &mut Fold, x: (f32, f32), z: (f32, f32), y: f32, color: Rgb| {
        c.poly(&[v(x.0, y, z.0), v(x.1, y, z.0), v(x.1, y, z.1), v(x.0, y, z.1)], color, Vec3::Y);
    };
    flat(c, (l, r), (z0, from), top, STEEL[2]);
    flat(c, (l, l + rim), (from, z1), top, STEEL[2]);
    flat(c, (r - rim, r), (from, z1), top, STEEL[2]);
    flat(c, (l + rim, r - rim), (to, z1), top, STEEL[2]);
    flat(c, (l + rim, r - rim), (from, to), top - deep, RUST);
    for (z, out) in [(from, 1.0), (to, -1.0)] {
        c.poly(&[v(l + rim, top - deep, z), v(r - rim, top - deep, z), v(r - rim, top, z), v(l + rim, top, z)], BLACK, Vec3::Z * out);
    }
    for (x, out) in [(l + rim, 1.0), (r - rim, -1.0)] {
        c.poly(&[v(x, top - deep, from), v(x, top - deep, to), v(x, top, to), v(x, top, from)], BLACK, Vec3::X * out);
    }
    // A collar, the knob with its chamfer, a turned disc in its top, and one index across that.
    let dark = 0x5C5F78;
    let at = |up: f32| v(MX, top + up, knob);
    c.rod(at(0.0), at(0.006), (0.058, 0.058), 24, dark);
    c.rod(at(0.006), at(0.034), (0.049, 0.049), 24, BLACK);
    c.rod(at(0.034), at(0.044), (0.049, 0.038), 24, DEEP);
    c.rod(at(0.044), at(0.046), (0.030, 0.030), 24, dark);
    c.cube(at(0.0455) - Vec3::Z * 0.024, v(0.008, 0.006, 0.034), STEEL[1]);
}

/// A plane of steel over one of leather with a dark seam between them, and a handle cut into the upper one. Its sill
/// is the deck of the body, which is right there.
fn door(c: &mut Fold, side: f32) {
    // How far a plane leans into the cabin.
    let x = |lean: f32| MX + side * (0.91 - lean);
    let out = Vec3::X * -side;
    let (z0, z1) = (ZB - 0.02, 0.5);
    let (hz0, hz1, hy0, hy1) = (-0.88, -0.67, -0.232, -0.196);
    let (seam0, seam1) = (-0.296, -0.314);
    // The upper plane leans in from the sill down to the seam.
    let up = |y: f32, deep: f32| x((SILL - y) * 0.06 / 0.16 - deep);
    for (za, zb, ya, yb) in [(z0, z1, SILL, hy1), (z0, z1, hy0, seam0), (z0, hz0, hy1, hy0), (hz1, z1, hy1, hy0)] {
        c.poly(&[v(up(ya, 0.0), ya, za), v(up(ya, 0.0), ya, zb), v(up(yb, 0.0), yb, zb), v(up(yb, 0.0), yb, za)], 0x7D8098, out);
    }
    let (a, b) = (hy1 + 0.03, hy0 - 0.03);
    c.poly(&[v(up(a, 0.028), a, hz0 - 0.05), v(up(a, 0.028), a, hz1 + 0.05), v(up(b, 0.028), b, hz1 + 0.05), v(up(b, 0.028), b, hz0 - 0.05)], BLACK, out);
    for y in [hy1, hy0] {
        c.poly(&[v(up(y, 0.0), y, hz0), v(up(y, 0.0), y, hz1), v(up(y, 0.028), y, hz1), v(up(y, 0.028), y, hz0)], DEEP, Vec3::Y * (hy0 + hy1 - 2.0 * y));
    }
    for z in [hz0, hz1] {
        c.poly(&[v(up(hy1, 0.0), hy1, z), v(up(hy0, 0.0), hy0, z), v(up(hy0, 0.028), hy0, z), v(up(hy1, 0.028), hy1, z)], DEEP, Vec3::Z * (hz0 + hz1 - 2.0 * z));
    }
    // The slim lip that one pulls.
    c.cube(v(up(hy0 + 0.008, 0.013), hy0 + 0.008, (hz0 + hz1) / 2.0), v(0.010, 0.006, hz1 - hz0 - 0.03), STEEL[1]);
    let (a, b) = (seam0 + 0.03, seam1 - 0.04);
    c.poly(&[v(up(a, 0.025), a, z0), v(up(a, 0.025), a, z1), v(up(b, 0.025), b, z1), v(up(b, 0.025), b, z0)], BLACK, out);
    c.poly(&[v(up(seam1, 0.0), seam1, z0), v(up(seam1, 0.0), seam1, z1), v(x(0.02), -0.72, z1), v(x(0.02), -0.72, z0)], RUST, out);
}

/// A slim post of the windshield with the edge of the roof behind it, and the case and stalk of a mirror: `mirror`
/// draws its glass.
fn posts(c: &mut Fold, side: f32) {
    let (foot, head) = (v(MX + side * 0.86, SILL, ZB - 0.01), v(MX + side * 0.72, 0.215, -0.32));
    c.rod(foot, head, (0.023, 0.023), 4, BLACK);
    c.rod(head, v(head.x, 0.235, 0.5), (0.023, 0.023), 4, BLACK);
    let at = v(MX + side, -0.04, -0.72);
    for (x, y, w, h) in [(0.0, 0.049, 0.19, 0.010), (0.0, -0.049, 0.19, 0.010), (-0.090, 0.0, 0.010, 0.088), (0.090, 0.0, 0.010, 0.088)] {
        c.cube(at + v(x, y, -0.02), v(w, h, 0.05), DEEP);
    }
    c.rod(v(MX + side * 0.93, SILL, at.z - 0.03), v(at.x - side * 0.03, at.y - 0.05, at.z - 0.035), (0.014, 0.014), 6, BLACK);
}

/// The steering wheel is not round: a squared rim, flat above and below, with two steel spokes below the hands. Around
/// its own middle.
pub fn yoke() -> Shape {
    let mut c = Fold::new();
    c.of(Of::Indoors);
    let (thick, deep, cut) = (0.036, 0.019, 0.008);
    let rim = [(-0.095, 0.142), (0.095, 0.142), (0.15, 0.105), (0.15, -0.055), (0.10, -0.115), (-0.10, -0.115), (-0.15, -0.055), (-0.15, 0.105)].map(Vec2::from);
    // Its section, as how far out and how far toward the driver, and a color for each of its sides.
    let h = thick / 2.0;
    let section = [(h, -deep), (h, deep - cut), (h - cut, deep), (-h + cut, deep), (-h, deep - cut), (-h, -deep)];
    let colors = [BLACK, 0x4B4666, DEEP, 0x5A5678, BLACK, BLACK];
    let count = rim.len();
    // Which way is out at each corner, by as much as keeps the rim equally thick.
    let outs: Vec<Vec2> = (0..count)
        .map(|i| {
            let across = |a: Vec2, b: Vec2| (b - a).normalize().perp();
            let (a, b) = (across(rim[(i + count - 1) % count], rim[i]), across(rim[i], rim[(i + 1) % count]));
            let miter = (a + b).normalize();
            miter / miter.dot(a)
        })
        .collect();
    let at = |i: usize, (out, z): (f32, f32)| (rim[i] + outs[i] * out).extend(z);
    for i in 0..count {
        let j = (i + 1) % count;
        let mid = ((rim[i] + rim[j]) / 2.0).extend(0.0);
        for (k, color) in colors.into_iter().enumerate() {
            let (a, b) = (section[k], section[(k + 1) % section.len()]);
            let face = [at(i, a), at(j, a), at(j, b), at(i, b)];
            c.poly(&face, color, middle(&face) - mid);
        }
    }
    // A slim steel mark at twelve.
    c.cube(v(0.0, 0.142, deep + 0.002), v(0.060, 0.007, 0.004), STEEL[2]);
    for side in [-1.0, 1.0] {
        let end = |z: f32| [v(side * 0.03, 0.026, z), v(side * 0.15, 0.016, z), v(side * 0.15, -0.022, z), v(side * 0.03, -0.014, z)];
        c.solid(&[end(0.011), end(-0.013)].concat(), &[&[0, 1, 2, 3], &[4, 5, 6, 7], &[0, 1, 5, 4], &[3, 2, 6, 7]], STEEL[1]);
    }
    let hub = [(-0.040, 0.030), (0.040, 0.030), (0.054, 0.0), (0.038, -0.036), (-0.038, -0.036), (-0.054, 0.0)].map(Vec2::from);
    let corners: Vec<Vec3> = hub.iter().map(|p| p.extend(0.018)).chain(hub.iter().map(|p| p.extend(-0.03))).collect();
    c.solid(&corners, &[&[6, 7, 8, 9, 10, 11], &[0, 1, 7, 6], &[1, 2, 8, 7], &[2, 3, 9, 8], &[3, 4, 10, 9], &[4, 5, 11, 10], &[5, 0, 6, 11]], BLACK);
    for i in 0..6 {
        let j = (i + 1) % 6;
        c.poly(&[hub[i].extend(0.018), hub[j].extend(0.018), (hub[j] * 0.78).extend(0.026), (hub[i] * 0.78).extend(0.026)], 0x4B4666, (hub[i] + hub[j]).extend(0.05));
    }
    c.poly(&hub.map(|p| (p * 0.78).extend(0.026)), DEEP, Vec3::Z);
    c.rod(v(0.0, 0.0, -0.03), v(0.0, -0.05, -0.30), (0.03, 0.03), 8, BLACK);
    c.m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line stays on the slate on every road, and one that bends is not drawn straight.
    #[test]
    fn every_course_fits_the_slate() {
        for road in (0..=Road::HardDrive.index()).map(Road::from_index) {
            let path = path(road);
            assert!(path.len() >= 2, "{road:?}");
            for p in &path {
                assert!(p.x >= LINE.0 - 1e-4 && p.x <= LINE.1 + 1e-4 && (p.y - LINE.2).abs() <= LINE.3 + 1e-4, "{road:?} {p}");
            }
            let bends = (0..600).any(|i| road.curvature(i as f32 * 5.0) != 0.0);
            let wide = path.iter().fold(0.0f32, |most, p| most.max((p.y - LINE.2).abs()));
            assert_eq!(length(road).is_some() && bends, wide > 0.0, "{road:?}");
            // The flag and the charge are on it too.
            assert!(path[path.len() - 1].y + 0.004 + 0.028 < SLATE.1.y && LINE.2 - LINE.3 > 0.018 + 0.006);
        }
    }

    #[test]
    fn there_is_a_sign_for_every_number() {
        for i in 0..10 {
            assert!(digit(i).triangles() > 0);
        }
        assert!((digit_at(0, 3) + digit_at(2, 3) + DIGIT.1 + HUD.3 * DIGIT.0).abs() < 1e-5);
        assert_eq!(power(0).triangles(), 2);
        assert_eq!(power(STEPS).triangles(), 2);
    }
}
