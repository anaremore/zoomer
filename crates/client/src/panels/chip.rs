//! The inside of the Chip Shot, which is later in time than all the others: one long, low, quiet room in off-white, and
//! one line that runs all the way round it. That line is a slim band of persimmon, the wood of old drivers, with a hair of
//! warm light under it. The speed is light on the windshield, and in the middle one large dark screen stands on a short
//! row of golden contacts like a chip and shows the course. Nothing else is there to look at.
//!
//! Here is what all of that looks like, in the car's own space unless it says otherwise. `headup` says what is lit.

use std::f32::consts::TAU;

use bevy::prelude::*;
use sim::Road;

use super::v;
use crate::{
    art::{Rgb, Shape},
    folded::{Fold, Of, middle, stroke},
    legends::chip_shot::{DOOR_LOW, GOLD, JAMB},
};

/// Off-white: as it is, in the light, in the shade, and deep in it.
pub const CLOTH: [Rgb; 4] = [0xE6DFD3, 0xF2ECE2, 0xC9C0C8, 0xA8A0B4];
/// Persimmon, the one warm color in here: in the light, as it is, and in the shade.
pub const WOOD: [Rgb; 3] = [0xCB7A48, 0xB4633A, 0x8E4A30];
/// The hair of light under it.
const LIGHT: Rgb = 0xFFD28C;
/// Two near-blacks, and the little steel there is.
const DEEP: Rgb = 0x3A3550;
const BLACK: Rgb = 0x2A2440;
const STEEL: Rgb = 0xCDD0DA;
/// What is written in light: the numbers, and the one warm color beside them.
const CREAM: Rgb = 0xFFF2CC;
const WARM: Rgb = 0xFF7A3A;
/// Where the driver's eyes are. What is lit is measured from there.
const EYE: Vec3 = Vec3::new(-0.36, 1.06, -0.30);
/// Half the width of the room under its windows, its floor, the lower edge of the windows, and the wall behind the seats.
const HALF: f32 = 0.84;
const FLOOR: f32 = 0.36;
const BELT: f32 = 0.92;
const BACK: f32 = 0.016;
/// The band, from where to where by height, and the lower edge of the light under it.
const BAND: (f32, f32) = (0.728, 0.766);
const LIT: f32 = 0.721;
/// The top of the dashboard, and the free place on it for something that nods: beside the screen, in the car and as far
/// behind the glass as it looks from the seat.
const TOP: f32 = 0.838;
pub const PERCH: Vec3 = Vec3::new(0.44, TOP, GLASS + 0.12);
/// Where the glass begins, which the dashboard is measured from. Whoever drives has it further away: see `cabin`.
const GLASS: f32 = -1.14;

/// A wall of the room from its upper edge down, as how far it comes into the room and how high: it rolls in to the band,
/// which stands out of it, and the light is its lower edge, over the shadow under it. Then what each step of it is made
/// of, and what one sees of it where the wall is cut off.
fn wall(low: f32) -> [(f32, f32); 8] {
    [(0.0, BELT), (0.026, BAND.1), (0.040, BAND.1), (0.040, BAND.0), (0.040, LIT), (0.022, LIT - 0.012), (0.022, 0.50), (0.040, low)]
}

const WALL: [(Rgb, Rgb); 7] = [(CLOTH[0], CLOTH[2]), (WOOD[0], WOOD[2]), (WOOD[1], WOOD[2]), (LIGHT, WOOD[2]), (BLACK, BLACK), (CLOTH[2], CLOTH[3]), (DEEP, BLACK)];

/// The dashboard in the same way, from the glass: a dark sill, a flat top, and the same roll, band and light. Under them
/// it draws back into the dark.
const DASH: [(f32, f32); 10] =
    [(0.0, BELT), (0.035, TOP), (0.205, TOP), (0.260, BAND.1), (0.272, BAND.1), (0.272, BAND.0), (0.272, LIT), (0.254, LIT - 0.012), (0.19, 0.63), (0.19, FLOOR)];
const DASHES: [Rgb; 9] = [BLACK, CLOTH[1], CLOTH[0], WOOD[0], WOOD[1], LIGHT, BLACK, BLACK, DEEP];

/// Something long with such a section: from where to where its upper edge runs, which way the room is, and at which
/// ends one can see it cut off.
fn lined(c: &mut Fold, (from, to): (Vec3, Vec3), inward: Vec3, section: &[(f32, f32)], skin: &[(Rgb, Rgb)], ends: (bool, bool)) {
    let at = |end: Vec3, (deep, y): (f32, f32)| Vec3::new(end.x, y, end.z) + inward * deep;
    for (two, &(color, cut)) in section.windows(2).zip(skin) {
        let (a, b) = (two[0], two[1]);
        c.of(if color == LIGHT { Of::Glow } else { Of::Indoors });
        c.poly(&[at(from, a), at(to, a), at(to, b), at(from, b)], color, inward * (a.1 - b.1) + Vec3::Y * (b.0 - a.0));
        c.of(Of::Indoors);
        if a.1 == b.1 {
            continue;
        }
        for (end, out, seen) in [(from, from - to, ends.0), (to, to - from, ends.1)] {
            let mut cap = vec![at(end, a), at(end, b), at(end, (0.0, b.1))];
            if a.0 > 0.0 {
                cap.push(at(end, (0.0, a.1)));
            }
            if seen {
                c.poly(&cap, cut, out);
            }
        }
    }
}

/// The inside of a door, from its front edge to its back one and down to `low`: the same wall as everywhere, an armrest,
/// and one small button to open it. It belongs to the body, as it opens with that, so whoever stands outside sees just
/// what the driver does. On the right, as the body is made.
pub fn door(c: &mut Fold, z: (f32, f32), low: f32) {
    let long = z.1 - z.0;
    lined(c, (v(HALF, 0.0, z.0), v(HALF, 0.0, z.1)), Vec3::NEG_X, &wall(low), &WALL, (true, true));
    // The armrest grows out of the wall in a wedge, and ends square where the elbow is.
    let (from, to, wedge) = (z.0 + long * 0.30, z.0 + long * 0.93, 0.12);
    let (x0, x1, high, under) = (HALF - 0.022, 0.752, 0.662, 0.607);
    for (y, color, out) in [(high, DEEP, Vec3::Y), (under, BLACK, Vec3::NEG_Y)] {
        c.poly(&[v(x0, y, from), v(x1, y, from + wedge), v(x1, y, to), v(x0, y, to)], color, out);
    }
    c.poly(&[v(x1, high, from + wedge), v(x1, high, to), v(x1, under, to), v(x1, under, from + wedge)], CLOTH[0], Vec3::NEG_X);
    c.poly(&[v(x0, high, from), v(x1, high, from + wedge), v(x1, under, from + wedge), v(x0, under, from)], CLOTH[2], v(-1.0, 0.0, -1.0));
    c.poly(&[v(x0, high, to), v(x1, high, to), v(x1, under, to), v(x0, under, to)], CLOTH[3], Vec3::Z);
    // The button lies flush in the roll under the glass, where the hand finds it.
    let (a, b) = (Vec2::new(HALF, BELT), Vec2::new(HALF - 0.026, BAND.1));
    let (down, at) = ((b - a).normalize(), a.lerp(b, 0.42));
    let off = Vec2::new(down.y, -down.x) * 0.003;
    let on = |along: f32, z: f32| (at + off + down * along).extend(z);
    let middle = z.0 + long * 0.17;
    c.poly(&[on(-0.011, middle - 0.024), on(-0.011, middle + 0.024), on(0.011, middle + 0.024), on(0.011, middle - 0.024)], DEEP, v(-1.0, 0.2, 0.0));
}

/// Everything in here that does not move, as the driver sees it and measured from their eyes. They have the dashboard
/// further away than it is, as in every car, which is how deep it looks from the seat.
pub fn cabin(_paint: Rgb) -> Shape {
    let mut m = Shape::new();
    m.add(&room(EYE.z, true), Transform::from_translation(-EYE));
    m
}

/// The same for whoever looks in from outside, where the dashboard begins at the glass.
pub fn inside() -> Shape {
    room(0.0, false)
}

/// `ahead` is how much further away the dashboard is than the glass, and `driven` is for the one who sits in it, who
/// does not see the mirrors and the sill of the body.
fn room(ahead: f32, driven: bool) -> Shape {
    let mut c = Fold::new();
    c.of(Of::Indoors);
    c.both = true;
    let glass = GLASS + ahead;
    // The floor, and what closes it off toward the sills: the doors end above it.
    let fire = glass + DASH[9].0;
    c.poly(&[v(0.0, FLOOR, fire), v(0.795, FLOOR, fire), v(0.795, FLOOR, BACK), v(0.0, FLOOR, BACK)], BLACK, Vec3::Y);
    c.poly(&[v(0.795, 0.30, fire), v(0.795, 0.30, BACK), v(0.795, FLOOR, BACK), v(0.795, FLOOR, fire)], DEEP, Vec3::NEG_X);
    // The walls before the doors and behind the seats, and the dashboard between them: the band goes round.
    // The one before the door reaches over most of the seam, so that the band is all but whole where the door begins.
    lined(&mut c, (v(HALF, 0.0, glass), v(HALF, 0.0, JAMB + 0.010)), Vec3::NEG_X, &wall(DOOR_LOW), &WALL, (false, true));
    lined(&mut c, (v(0.0, 0.0, BACK), v(HALF, 0.0, BACK)), Vec3::NEG_Z, &wall(FLOOR), &WALL, (false, true));
    console(&mut c, glass);
    if driven {
        // Where the sill of the body would be, and the cases of its mirrors: `mirror` draws their glass.
        c.poly(&[v(HALF - 0.002, BELT - 0.003, glass - 0.005), v(0.875, BELT - 0.003, glass - 0.005), v(0.875, BELT - 0.003, GLASS + 0.005), v(HALF - 0.002, BELT - 0.003, GLASS + 0.005)], BLACK, Vec3::Y);
        let at = v(1.0, 1.02, -1.02);
        for (x, y, w, h) in [(0.0, 0.049, 0.19, 0.010), (0.0, -0.049, 0.19, 0.010), (-0.090, 0.0, 0.010, 0.088), (0.090, 0.0, 0.010, 0.088)] {
            c.cube(at + v(x, y, -0.02), v(w, h, 0.05), DEEP);
        }
        c.rod(v(0.93, BELT, at.z - 0.03), v(at.x - 0.03, at.y - 0.05, at.z - 0.035), (0.014, 0.014), 6, BLACK);
    }
    c.both = false;
    // The top of the dashboard, around the tray that the light on the glass comes from: one lens in it, the one small lamp.
    let (tray, wide, sunk) = ((glass + TRAY.0.0, glass + TRAY.0.1), TRAY.1, TOP - 0.012);
    let (x0, x1, z0, z1) = (EYE.x - wide, EYE.x + wide, glass + DASH[1].0, glass + DASH[2].0);
    let flat = |c: &mut Fold, x: (f32, f32), z: (f32, f32), y: f32, color: Rgb| {
        c.poly(&[v(x.0, y, z.0), v(x.1, y, z.0), v(x.1, y, z.1), v(x.0, y, z.1)], color, Vec3::Y);
    };
    // All of the dashboard is cut where the tray is, so that its parts meet corner to corner. Where a corner lies on
    // the edge of the next part, one looks through between the two in dots.
    let (across, skin) = ([-HALF, x0, x1, 0.0, HALF], DASHES.map(|color| (color, color)));
    for (i, x) in across.windows(2).enumerate() {
        let run = (v(x[0], 0.0, glass), v(x[1], 0.0, glass));
        lined(&mut c, run, Vec3::Z, &DASH[..2], &skin[..1], (false, false));
        lined(&mut c, run, Vec3::Z, &DASH[2..], &skin[2..], (false, false));
        for (j, z) in [z0, tray.0, tray.1, z1].windows(2).enumerate() {
            if (i, j) != (1, 1) {
                flat(&mut c, (x[0], x[1]), (z[0], z[1]), TOP, DASHES[1]);
            }
        }
    }
    flat(&mut c, (x0, x1), tray, sunk, BLACK);
    for (z, out) in [(tray.0, 1.0), (tray.1, -1.0)] {
        c.poly(&[v(x0, sunk, z), v(x1, sunk, z), v(x1, TOP, z), v(x0, TOP, z)], DEEP, Vec3::Z * out);
    }
    for (x, out) in [(x0, 1.0), (x1, -1.0)] {
        c.poly(&[v(x, sunk, tray.0), v(x, sunk, tray.1), v(x, TOP, tray.1), v(x, TOP, tray.0)], DEEP, Vec3::X * out);
    }
    let lens = v(EYE.x, sunk, (tray.0 + tray.1) / 2.0);
    c.rod(lens, lens + Vec3::Y * 0.006, (0.022, 0.022), 14, DEEP);
    c.of(Of::Glow).rod(lens + Vec3::Y * 0.006, lens + Vec3::Y * 0.009, (0.014, 0.014), 14, CREAM);
    c.of(Of::Indoors);
    screen(&mut c, ahead);
    c.m
}

/// The tray in the top of the dashboard: from where to where behind the glass, and half its width.
const TRAY: ((f32, f32), f32) = ((0.085, 0.165), 0.060);

/// Low, wide and closed, between the seats: light sides, a dark lid, and two shallow places to put something down.
fn console(c: &mut Fold, glass: f32) {
    let (half, rim, high, deep) = (0.13, 0.022, 0.66, 0.012);
    let (front, back) = (glass + 0.20, -0.10);
    let lid = half - rim;
    let flat = |c: &mut Fold, x: (f32, f32), z: (f32, f32), y: f32, color: Rgb| {
        c.poly(&[v(x.0, y, z.0), v(x.1, y, z.0), v(x.1, y, z.1), v(x.0, y, z.1)], color, Vec3::Y);
    };
    c.poly(&[v(half, FLOOR, front), v(half, FLOOR, back), v(half, high, back), v(half, high, front)], CLOTH[2], Vec3::X);
    c.poly(&[v(0.0, FLOOR, back), v(half, FLOOR, back), v(half, high, back), v(0.0, high, back)], CLOTH[3], Vec3::Z);
    flat(c, (lid, half), (front, back), high, CLOTH[0]);
    flat(c, (0.0, lid), (back - rim, back), high, CLOTH[0]);
    // The places, measured from the glass.
    let places = [(glass + 0.34, glass + 0.45), (glass + 0.48, glass + 0.59)];
    let wide = lid - 0.022;
    flat(c, (wide, lid), (front, back - rim), high, DEEP);
    let mut from = front;
    for (a, b) in places {
        flat(c, (0.0, wide), (from, a), high, DEEP);
        flat(c, (0.0, wide), (a, b), high - deep, BLACK);
        for (z, out) in [(a, 1.0), (b, -1.0)] {
            c.poly(&[v(0.0, high - deep, z), v(wide, high - deep, z), v(wide, high, z), v(0.0, high, z)], DEEP, Vec3::Z * out);
        }
        c.poly(&[v(wide, high - deep, a), v(wide, high - deep, b), v(wide, high, b), v(wide, high, a)], DEEP, Vec3::NEG_X);
        from = b;
    }
    flat(c, (0.0, wide), (from, back - rim), high, DEEP);
}

/// Both seats, in the car's own space: off-white, with a dark part for the shoulders and one fold where the two meet.
/// How high one sits in them, where the shoulders are, and the size of people.
pub fn seats((sit, shoulder, s): (f32, f32, f32)) -> Shape {
    let mut c = Fold::new();
    c.of(Of::Indoors);
    c.both = true;
    let (x, w, top) = (-EYE.x, 0.24 * s, shoulder - 0.012);
    let (front, back) = (EYE.z + 0.14 - 0.30 * s, BACK - 0.003);
    // Where the back begins at a height: it leans.
    let fold = sit + (top - sit) * 0.60;
    let lean = |y: f32| -0.075 + (y - sit) / (top - sit) * 0.045;
    // A box with a light top and a front, between two heights, each with its own front edge.
    let mut part = |x: (f32, f32), y: (f32, f32), z: (f32, f32), tones: [Rgb; 3]| {
        let ring = |y: f32, z: f32| [v(x.0, y, z), v(x.1, y, z), v(x.1, y, back), v(x.0, y, back)];
        let (low, high) = (ring(y.0, z.0), ring(y.1, z.1));
        c.poly(&high, tones[0], Vec3::Y);
        c.poly(&[low[0], low[1], high[1], high[0]], tones[1], Vec3::NEG_Z);
        c.poly(&[low[0], high[0], high[3], low[3]], tones[2], Vec3::NEG_X);
        c.poly(&[low[1], high[1], high[2], low[2]], tones[2], Vec3::X);
    };
    part((x - w * 0.86, x + w * 0.86), (FLOOR, sit - 0.12), (front + 0.07, front + 0.07), [BLACK, DEEP, DEEP]);
    part((x - w, x + w), (sit - 0.12, sit), (front, front + 0.015), [CLOTH[1], CLOTH[0], CLOTH[2]]);
    part((x - w, x + w), (sit, fold), (lean(sit), lean(fold)), [CLOTH[1], CLOTH[0], CLOTH[2]]);
    part((x - w + 0.014, x + w - 0.014), (fold, top), (lean(fold) + 0.014, lean(top) + 0.014), [DEEP, DEEP, BLACK]);
    part((x - 0.11 * s, x + 0.11 * s), (top, top + 0.17), (lean(top) + 0.020, lean(top) + 0.030), [DEEP, DEEP, BLACK]);
    c.m
}

// ---------------------------------------------------------------------------------------------------- The screen

/// Where the middle of its lower edge is, from the driver's eyes, how wide and high its face is, and how thick it is.
const SLATE: (Vec3, Vec2, f32) = (Vec3::new(0.36, -0.273, -0.850), Vec2::new(0.40, 0.22), 0.014);
const DARK: Rgb = 0x1E1930;
const PALE: Rgb = 0xC4BFB2;
const DIM: Rgb = 0x55506F;

/// Along it, up it, and out of it: it is turned a little to the driver, and leans back.
fn slanted() -> [Vec3; 3] {
    let ((sa, ca), (sb, cb)) = (0.14f32.sin_cos(), 0.42f32.sin_cos());
    let flat = v(-sa, 0.0, ca);
    [v(ca, 0.0, sa), v(-sb * flat.x, cb, -sb * flat.z), v(cb * flat.x, sb, cb * flat.z)]
}

/// A place on its face, from its middle and its lower edge, that far in front of it.
pub fn on_slate(at: Vec2, out: f32) -> Vec3 {
    let [along, up, ahead] = slanted();
    SLATE.0 + along * at.x + up * at.y + ahead * out
}

/// One large sheet of dark glass with a slim edge, free in the middle of the car. It stands on a short row of golden
/// contacts, which are plugged into a block that the band puts out for it.
fn screen(c: &mut Fold, ahead: f32) {
    let (from, size, thick) = SLATE;
    // In the car, and as far away as the dashboard is.
    let from = from + v(EYE.x, EYE.y, ahead);
    let [along, up, out] = slanted();
    let (w, edge) = (size.x / 2.0, 0.004);
    c.slanted(from, [along, up, out], [(-w, w), (0.0, size.y), (-thick, 0.0)], DEEP);
    let corner = |x: f32, y: f32| from + along * x + up * y + out * 0.003;
    c.of(Of::Glow).poly(&[corner(-w + edge, edge), corner(w - edge, edge), corner(w - edge, size.y - edge), corner(-w + edge, size.y - edge)], DARK, out);
    c.of(Of::Indoors);
    // The block, which begins in the band.
    let (face, wide, high) = (GLASS + ahead + DASH[4].0, 0.145, BAND.1 + 0.006);
    let front = face + 0.034;
    c.poly(&[v(-wide, high, face), v(wide, high, face), v(wide, high, front), v(-wide, high, front)], WOOD[0], Vec3::Y);
    c.poly(&[v(-wide, BAND.0, front), v(wide, BAND.0, front), v(wide, high, front), v(-wide, high, front)], WOOD[1], Vec3::Z);
    c.poly(&[v(-wide, BAND.0, face), v(wide, BAND.0, face), v(wide, BAND.0, front), v(-wide, BAND.0, front)], WOOD[2], Vec3::NEG_Y);
    for (x, way) in [(-wide, -1.0), (wide, 1.0)] {
        c.poly(&[v(x, BAND.0, face), v(x, BAND.0, front), v(x, high, front), v(x, high, face)], WOOD[2], Vec3::X * way);
    }
    let flat = v(out.x, 0.0, out.z).normalize();
    for i in -2..=2 {
        let foot = v(from.x, high, from.z) + along * (i as f32 * 0.055);
        c.slanted(foot, [along, Vec3::Y, flat], [(-0.007, 0.007), (-0.002, from.y - high + 0.001), (-0.012, -0.002)], GOLD);
    }
}

/// A line on the screen.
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

/// How far in front of the screen what is drawn on it is, and the dot that moves over that.
const INK: f32 = 0.0075;
/// The map takes the upper part: from where to where the line of the course goes, the height of its middle, and how far
/// it may leave that.
const LINE: (f32, f32, f32, f32) = (-0.165, 0.150, 0.128, 0.040);
/// The pole of the flag at its end.
const POLE: f32 = 0.038;
/// Below it one quiet line: its foot, how high its numbers are, and where the cells of the charge begin.
const ROW: (f32, f32, f32) = (0.024, 0.024, 0.062);
/// Meters of road between two points of the line, and how long a bend takes to leave it again.
const STEP: f32 = 25.0;
const FORGETS: f32 = 260.0;

/// How long the road is that the screen shows, if it is one that leads somewhere.
pub fn length(road: Road) -> Option<f32> {
    match road {
        Road::PuttPalace | Road::CarMeet | Road::Casino => None,
        Road::CutUp => Some(sim::cutup::LAP),
        _ => Some(sim::COURSE_LENGTH),
    }
}

/// The course as one line across the screen, point by point: it leaves its middle where the road bends, up for a bend to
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

/// A small flag with its foot here.
fn flag(m: &mut Shape, foot: Vec2, high: f32) {
    drawn(m, &[foot, foot + Vec2::Y * high], (high * 0.09).max(0.003), PALE);
    let cloth = [Vec2::new(0.0015, high), Vec2::new(0.0015, high * 0.5), Vec2::new(high * 0.6, high * 0.75)].map(|p| on_slate(foot + p, INK));
    let out = slanted()[2];
    if (cloth[1] - cloth[0]).cross(cloth[2] - cloth[0]).dot(out) >= 0.0 { m.tri(cloth[0], cloth[1], cloth[2], PALE) } else { m.tri(cloth[0], cloth[2], cloth[1], PALE) };
}

/// That line as it is drawn, with a flag at its end if it has one, and the same flag small before how far it still is.
pub fn course(road: Road) -> Shape {
    let (path, mut m) = (path(road), Shape::new());
    m.glowing();
    drawn(&mut m, &path, 0.008, PALE);
    if length(road).is_some() {
        flag(&mut m, path[path.len() - 1] + Vec2::new(0.003, 0.004), POLE);
        flag(&mut m, Vec2::new(LINE.0 + 0.002, ROW.0), ROW.1);
    }
    m
}

/// Where you are: a warm dot, and around it a gap in the line. Around the lower middle of the screen, to be moved over it.
pub fn dot() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let out = slanted()[2];
    // Far enough apart that the two never fight.
    for (r, ahead, color) in [(0.017, 0.002, DARK), (0.011, 0.005, WARM)] {
        let ring: Vec<Vec3> = (0..10).map(|i| on_slate(Vec2::from_angle(i as f32 * TAU / 10.0) * r, INK + ahead) - SLATE.0).collect();
        for i in 1..9 {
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

/// The charge: one short row of cells at the end of the line below, this many of them full.
pub fn charge(full: usize) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let (foot, high, from) = ROW;
    for i in 0..CELLS {
        let x = from + i as f32 * 0.0215;
        let (low, top) = (foot + high * 0.25, foot + high * 0.75);
        let corners = [(x, low), (x + 0.016, low), (x + 0.016, top), (x, top)].map(|(x, y)| on_slate(Vec2::new(x, y), INK));
        quad(&mut m, corners, slanted()[2], if i < full { PALE } else { DIM });
    }
    m
}

/// How many digits the way to the flag may have.
pub const FAR: usize = 4;

/// One digit of how far it still is, with its lower left corner where the screen's is, to be moved over it.
pub fn far(digit: usize) -> Shape {
    let (high, wide) = (ROW.1, ROW.1 * 0.6);
    let mut m = Shape::new();
    m.glowing();
    let (lines, closed) = strokes(digit);
    let out = slanted()[2];
    for line in lines {
        let points: Vec<Vec2> = line.iter().map(|p| Vec2::new(p.0 * wide, p.1 * high)).collect();
        let sides = stroke(&points, high * 0.14, closed);
        for i in 0..if closed { sides.len() } else { sides.len() - 1 } {
            let (a, b) = (sides[i], sides[(i + 1) % sides.len()]);
            quad(&mut m, [a[0], b[0], b[1], a[1]].map(|p| on_slate(p, INK) - SLATE.0), out, PALE);
        }
    }
    m
}

/// Where the digit with this number goes, counted from the first.
pub fn far_at(i: usize) -> Vec3 {
    on_slate(Vec2::new(LINE.0 + 0.026 + i as f32 * ROW.1 * 0.88, ROW.0), 0.0)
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

// ------------------------------------------------------------------------------------------------ The wheel

/// The steering wheel is not round: a slim squared rim, flat above and below, dark, with off-white let into the two grips.
/// Its middle is flat and plain, and a small roller for each thumb is all that is on it. Around its own middle.
pub fn yoke() -> Shape {
    let mut c = Fold::new();
    c.of(Of::Indoors);
    let (thick, deep, cut) = (0.028, 0.014, 0.006);
    let rim = [(-0.095, 0.142), (0.095, 0.142), (0.15, 0.105), (0.15, -0.055), (0.10, -0.115), (-0.10, -0.115), (-0.15, -0.055), (-0.15, 0.105)].map(Vec2::from);
    // Its section, as how far out and how far toward the driver, and a color for each of its sides.
    let h = thick / 2.0;
    let section = [(h, -deep), (h, deep - cut), (h - cut, deep), (-h + cut, deep), (-h, deep - cut), (-h, -deep)];
    let colors = [BLACK, DEEP, 0x4B4666, DEEP, BLACK, BLACK];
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
        // The grips are the two sides.
        let grip = rim[i].x == rim[j].x;
        for (k, color) in colors.into_iter().enumerate() {
            let (a, b) = (section[k], section[(k + 1) % section.len()]);
            let face = [at(i, a), at(j, a), at(j, b), at(i, b)];
            c.poly(&face, if grip && k == 2 { CLOTH[0] } else { color }, middle(&face) - mid);
        }
    }
    // Two slim spokes, and the rollers on them.
    for side in [-1.0, 1.0] {
        let end = |z: f32| [v(side * 0.04, 0.012, z), v(side * 0.15, 0.008, z), v(side * 0.15, -0.014, z), v(side * 0.04, -0.016, z)];
        c.solid(&[end(0.008), end(-0.010)].concat(), &[&[0, 1, 2, 3], &[4, 5, 6, 7], &[0, 1, 5, 4], &[3, 2, 6, 7]], DEEP);
        c.rod(v(side * 0.071, -0.002, 0.009), v(side * 0.087, -0.002, 0.009), (0.0065, 0.0065), 8, STEEL);
    }
    let hub = [(-0.046, 0.028), (0.046, 0.028), (0.058, 0.0), (0.046, -0.032), (-0.046, -0.032), (-0.058, 0.0)].map(Vec2::from);
    let corners: Vec<Vec3> = hub.iter().map(|p| p.extend(0.013)).chain(hub.iter().map(|p| p.extend(-0.03))).collect();
    c.solid(&corners, &[&[6, 7, 8, 9, 10, 11], &[0, 1, 7, 6], &[1, 2, 8, 7], &[2, 3, 9, 8], &[3, 4, 10, 9], &[4, 5, 11, 10], &[5, 0, 6, 11]], BLACK);
    c.poly(&hub.map(|p| p.extend(0.013)), DEEP, Vec3::Z);
    // The column goes straight into the dark under the dashboard.
    c.rod(v(0.0, 0.0, -0.03), v(0.0, 0.0, -0.56), (0.020, 0.020), 8, BLACK);
    c.m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line stays on the screen on every road, and one that bends is not drawn straight.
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
            // The flag is on it too, and the line below is clear of the map.
            assert!(path[path.len() - 1].y + 0.004 + POLE < SLATE.1.y - 0.004 && LINE.2 - LINE.3 > ROW.0 + ROW.1 + 0.012);
            assert!(LINE.1 + 0.003 + POLE * 0.6 < SLATE.1.x / 2.0 - 0.004 && ROW.2 + CELLS as f32 * 0.0215 < SLATE.1.x / 2.0 - 0.004);
            // And how far it still is ends before the charge begins.
            assert!(far_at(FAR - 1).distance(on_slate(Vec2::new(ROW.2, ROW.0), 0.0)) > ROW.1);
        }
    }

    #[test]
    fn there_is_a_sign_for_every_number() {
        for i in 0..10 {
            assert!(digit(i).triangles() > 0 && far(i).triangles() > 0);
        }
        assert!((digit_at(0, 3) + digit_at(2, 3) + DIGIT.1 + HUD.3 * DIGIT.0).abs() < 1e-5);
        assert_eq!(power(0).triangles(), 2);
        assert_eq!(power(STEPS).triangles(), 2);
    }

    /// What is measured from the driver's eyes is measured from where they are.
    #[test]
    fn the_eyes_are_where_the_car_says() {
        assert_eq!(crate::garage::fit(sim::CarKind::ChipShot).eye, EYE);
    }
}
