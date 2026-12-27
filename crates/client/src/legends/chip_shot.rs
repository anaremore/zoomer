//! The Chip Shot, the legendary car of Hard Drive: a wedge of folded steel without an engine. Behind its cabin five
//! thick cooling fins stand on a real black chip, whose golden legs reach down to the deck. One plays a chip shot with
//! a wedge, it is one, and it has one.
//!
//! All of it is flat planes with hard edges, so it is folded here and not skinned. Body, fins and wheels are each made
//! on their own, for whatever is to move later. Paint from the shop changes the steel and nothing else.

use super::*;
use crate::{
    art::Facet,
    folded::{Fold, Of, band, clip, inset, is_some, middle, normal},
    panels::chip::CLOTH,
};

/// Raw steel, and beside it what its neighbors are when the car is not painted: the lighter planes that look up, the
/// darker ones, the flank under its fold, the cheeks of the fins and what one sees of them through the slots, and
/// the two halves of the hood.
const STEEL: Rgb = 0xB9BCC8;
const NEIGHBORS: [Rgb; 7] = [0xCDD0DA, 0x9EA1B2, 0x9194AA, 0x7F829C, 0x5E6180, 0xD3D6DF, 0xA6A9BA];
/// Two near-blacks, and the package of the chip between them.
const DEEP: Rgb = 0x3A3550;
const BLACK: Rgb = 0x2A2440;
const PACKAGE: Rgb = 0x322D48;
/// Only for contacts.
pub const GOLD: Rgb = 0xF0B93A;
const WHITE: Rgb = 0xFFF2CC;

/// Nose and tail, the lower edge of the steel and the deck.
const ZN: f32 = -2.36;
const ZT: f32 = 2.34;
const YB: f32 = 0.25;
const YD: f32 = 0.92;
/// Where the hood ends, and how it rises to there.
const ZW: f32 = -1.36;
const RISE: f32 = 0.34;
const YN: f32 = YD + (ZN - ZW) * RISE;
/// The axles, the wheels, and how far out the flank is at its fold.
const ZF: f32 = -1.44;
const ZR: f32 = 1.46;
const R: f32 = 0.38;
const XS: f32 = 1.02;
/// Where the cut corners of the nose leave the flank, and where they reach the nose.
const ZCH: f32 = ZN + 0.30;
const XNO: f32 = 0.66;
/// The ridge down the middle of the hood.
const RIDGE: f32 = 0.08;
/// Where the glass begins, half the width of the cabin at the deck, and its back.
const ZG: f32 = -1.14;
const CW: f32 = 0.84;
const ZC: f32 = 0.02;
/// The roof: its front and back edge, and where the windscreen ends.
const YR0: f32 = 1.25;
const YR1: f32 = 1.29;
const ZR0: f32 = -0.70;
/// The chip: from the cabin to a ledge at the tail, half its width, how much of its corners is cut off, and its
/// underside, waist and top.
const Z0: f32 = ZC + 0.02;
const Z1: f32 = ZT - 0.15;
const PW: f32 = 0.88;
const PC: f32 = 0.22;
const PY: [f32; 3] = [0.965, 1.06, 1.17];
/// The fins: how thick, how far apart, their foot, where they end on the chip, how their cut leans, and the height at
/// which all five end.
const FT: f32 = 0.155;
const FP: f32 = 0.31;
const YF: f32 = PY[2] - 0.01;
const ZE: f32 = Z1 - 0.36;
const LEAN: f32 = 0.55;
const YE: f32 = 1.395;
/// The middle of the chip, between the fins: where smoke comes from when it is broken.
pub const ENGINE: Vec3 = Vec3::new(FP / 2.0, PY[2] + 0.05, (Z0 + ZE) / 2.0);
const PLATE: Vec3 = Vec3::new(0.0, 0.79, ZT - 0.020);

pub fn make() -> Make {
    Make {
        paint: STEEL,
        fit: Fit {
            front: (0.84, ZF, R),
            // Nothing comes out of it. What a boost shows instead is between the fins: see `flame`.
            exhaust: v(0.0, PY[2], Z0),
            camera: (2.3, 6.6),
            eye: v(-0.36, 1.06, -0.30),
            hood: v(0.0, 1.0, -1.5),
        },
        rear: (0.84, ZR, R, 0.28),
        // It ends at the wall that the chip stands behind.
        hollow: (0.80, -0.62, ZC - 0.01),
        room: (0.36, YD, 1.26, 0.82),
        plate: PLATE,
        mirror: v(1.0, 1.02, -1.02),
        open: false,
        body,
        wheel,
    }
}

/// The steel in a paint, and its neighbors in the same one.
#[derive(Clone, Copy)]
struct Steel {
    it: Rgb,
    light: Rgb,
    dark: Rgb,
    under: Rgb,
    cheek: Rgb,
    slot: Rgb,
    hood: [Rgb; 2],
}

impl Steel {
    fn of(paint: Rgb) -> Self {
        // Each as much lighter or darker than the paint as it is than raw steel.
        let like = |neighbor: Rgb| {
            [16, 8, 0].into_iter().fold(0, |all, at| {
                let share = (neighbor >> at & 255) as f32 / (STEEL >> at & 255) as f32;
                all | (((paint >> at & 255) as f32 * share).round().min(255.0) as u32) << at
            })
        };
        let n = NEIGHBORS.map(like);
        Self { it: paint, light: n[0], dark: n[1], under: n[2], cheek: n[3], slot: n[4], hood: [n[5], n[6]] }
    }
}

/// The fold in the flank. It rises to the tail: the wedge, said once more.
fn fold(z: f32) -> f32 {
    0.47 + (z - ZN) * (0.68 - 0.47) / (ZT - ZN)
}

/// A place on the flank. It leans in a little above its fold, and more below it.
fn side(z: f32, y: f32) -> Vec3 {
    let f = fold(z);
    v(if y >= f { XS - (y - f) * 0.04 } else { XS - (f - y) * 0.30 }, y, z)
}

/// The upper edge of the flank, and how far out that is.
fn top(z: f32) -> f32 {
    if z >= ZW { YD } else { YN + (z - ZN) * RISE }
}

fn edge(z: f32) -> f32 {
    side(z, top(z)).x
}

/// How far the cabin leans in at a height.
fn cabin(y: f32) -> f32 {
    CW - (y - YD) * 0.14 / (YR1 - YD)
}

fn p(z: f32, y: f32) -> Vec2 {
    Vec2::new(z, y)
}

/// A piece of the flank, by z and height: steel above the fold and a darker tone below it.
fn flank(c: &mut Fold, shape: &[Vec2], steel: &Steel) {
    for (way, color) in [(1.0, steel.it), (-1.0, steel.under)] {
        let part = clip(shape, |q| way * (q.y - fold(q.x)));
        if is_some(&part) {
            let points: Vec<Vec3> = part.iter().map(|q| side(q.x, q.y)).collect();
            c.poly(&points, color, Vec3::X);
        }
    }
}

/// The opening for a wheel: angular, like the rest.
fn arch(z: f32) -> [Vec2; 6] {
    [p(z - 0.48, YB), p(z - 0.48, 0.57), p(z - 0.26, 0.80), p(z + 0.26, 0.80), p(z + 0.48, 0.57), p(z + 0.48, YB)]
}

fn body(paint: Rgb) -> Shape {
    let steel = Steel::of(paint);
    let mut c = Fold::new();
    c.both = true;
    sides(&mut c, &steel);
    base(&mut c);
    hood(&mut c, &steel);
    tail(&mut c, &steel);
    nose(&mut c, &steel);
    mirrors(&mut c);
    let mut m = c.m;
    // Whoever sits in it is seen: no glass, and the steel around the windows is covered inside as the room is.
    m.add(&greenhouse(&steel).opened(YD, CLOTH[2]), Transform::IDENTITY);
    m.add(&chip(), Transform::IDENTITY);
    m.add(&fins(paint), Transform::IDENTITY);
    m
}

/// Both flanks with real arches, and three panels with tight seams between them: the door is the middle one.
fn sides(c: &mut Fold, steel: &Steel) {
    c.of(Of::Paint);
    for z in [ZF, ZR] {
        let a = arch(z);
        let up = |q: Vec2| p(q.x, top(q.x));
        flank(c, &[a[1], up(a[1]), up(a[2]), a[2]], steel);
        let mut over = vec![a[2], up(a[2])];
        if a[2].x < ZW && ZW < a[3].x {
            over.push(p(ZW, YD));
        }
        over.extend([up(a[3]), a[3]]);
        flank(c, &over, steel);
        flank(c, &[a[3], up(a[3]), up(a[4]), a[4]], steel);
        // The dark inside of the arch.
        c.of(Of::Lit);
        for two in a.windows(2) {
            let (from, to) = (two[0], two[1]);
            let face = [side(from.x, from.y), side(to.x, to.y), v(0.56, to.y, to.x), v(0.56, from.y, from.x)];
            c.poly(&face, BLACK, v(0.0, 0.40 - (from.y + to.y) / 2.0, z - (from.x + to.x) / 2.0));
        }
        c.poly(&a.map(|q| v(0.56, q.y, q.x)), BLACK, Vec3::X);
        c.of(Of::Paint);
    }
    flank(c, &[p(ZCH, 0.375), p(ZCH, top(ZCH)), p(ZF - 0.48, top(ZF - 0.48)), p(ZF - 0.48, 0.375)], steel);
    flank(c, &[p(ZR + 0.48, 0.385), p(ZR + 0.48, YD), p(ZT, YD), p(ZT, fold(ZT)), p(ZT - 0.074, 0.385)], steel);
    let ((d0, d1), (b0, b1), low) = (LEAF, (LEAF.0 - SEAM, LEAF.1 + SEAM), DOOR_LOW + HAIR);
    for (from, to) in [(ZF + 0.48, b0), (b1, ZR - 0.48)] {
        flank(c, &[p(from, YB), p(from, YD), p(to, YD), p(to, YB)], steel);
    }
    // What is under the door stays where it is.
    flank(c, &[p(b0, YB), p(b0, low - SEAM), p(b1, low - SEAM), p(b1, YB)], steel);
    // Its handle is a slot cut into the steel.
    let (door, h) = ([p(d0, low), p(d0, YD), p(d1, YD), p(d1, low)], HANDLE);
    let row = band(&door, h.2, h.3, 1);
    for part in [band(&door, 0.0, h.2, 1), band(&door, h.3, 9.0, 1), band(&row, -9.0, h.0, 0), band(&row, h.1, 9.0, 0)] {
        flank(c, &part, steel);
    }
    c.sunk(&[side(h.0, h.2), side(h.1, h.2), side(h.1, h.3), side(h.0, h.3)], Vec3::X, 0.03, (Of::Lit, BLACK), BLACK, None);
    edges(c, steel);
    crate::panels::chip::door(c, LEAF, low);
    c.of(Of::Paint);
}

/// The door is one solid thing, and so is the opening it leaves. Where the steel is cut it returns inwards, on the door
/// with a thin dark seal behind it. The door has an underside, the opening a plate of steel to step over, and each seam
/// is closed a little way in, so that it is one tight dark line and nobody looks through it.
fn edges(c: &mut Fold, steel: &Steel) {
    let ((d0, d1), (b0, b1), low) = (LEAF, (LEAF.0 - SEAM, LEAF.1 + SEAM), DOOR_LOW + HAIR);
    // The steel that returns, and the seal.
    const RETURN: f32 = 0.045;
    const SEAL: f32 = 0.012;
    // One end of the door or of the opening: across the car at `z`, from the cabin out to the steel and from `foot` up
    // to the deck.
    let end = |c: &mut Fold, z: f32, foot: f32, out: f32, sealed: bool| {
        let x = |y: f32, back: f32| side(z, y).x - back;
        let bend = fold(z);
        for (a, b) in [(foot, bend), (bend, YD)] {
            let strip = |c: &mut Fold, from: [f32; 2], to: [f32; 2], color: Rgb| {
                c.poly(&[v(from[0], a, z), v(from[1], b, z), v(to[1], b, z), v(to[0], a, z)], color, Vec3::Z * out);
            };
            let within = if sealed { RETURN + SEAL } else { RETURN };
            c.of(Of::Paint);
            strip(c, [x(a, RETURN), x(b, RETURN)], [x(a, 0.0), x(b, 0.0)], steel.dark);
            strip(c, [CW, CW], [x(a, within), x(b, within)], steel.cheek);
            if sealed {
                c.of(Of::Lit);
                strip(c, [x(a, within), x(b, within)], [x(a, RETURN), x(b, RETURN)], BLACK);
            }
        }
    };
    end(c, d0, low, -1.0, true);
    end(c, d1, low, 1.0, true);
    end(c, b0, low - SEAM, 1.0, false);
    end(c, b1, low - SEAM, -1.0, false);
    c.of(Of::Paint);
    for (z, out) in [(b0, 1.0), (b1, -1.0)] {
        // Down to the plate, the opening is as deep as the floor is wide.
        c.poly(&[v(INNER, low - SEAM, z), v(CW, low - SEAM, z), v(CW, low, z), v(INNER, low, z)], steel.cheek, Vec3::Z * out);
    }
    // The plate that one steps over, which is the top of what is under the door.
    let plate = low - SEAM;
    c.poly(&[v(INNER, plate, b0), side(b0, plate), side(b1, plate), v(INNER, plate, b1)], steel.light, Vec3::Y);
    // The underside of the door.
    c.of(Of::Lit).poly(&[v(INNER + 0.005, low, d0), side(d0, low), side(d1, low), v(INNER + 0.005, low, d1)], BLACK, Vec3::NEG_Y);
    // The seams, closed just inside the steel: before and behind the door, under it, and in the deck. All of it is
    // on the side of the opening, where it stays. No deeper, or one sees the steel of their walls from the side and
    // not the dark.
    const DEEP_IN: f32 = 0.004;
    let at = |z: f32, y: f32| side(z, y) - Vec3::X * DEEP_IN;
    for (from, to) in [(b0, d0 - HAIR * 1.5), (d1 + HAIR * 1.5, b1)] {
        let bend = fold((from + to) / 2.0);
        for (a, b) in [(plate, bend), (bend, YD)] {
            c.poly(&[at(from, a), at(to, a), at(to, b), at(from, b)], BLACK, Vec3::X);
        }
        c.poly(&[v(CW - LIP, YD - DEEP_IN, from), v(edge(from), YD - DEEP_IN, from), v(edge(to), YD - DEEP_IN, to), v(CW - LIP, YD - DEEP_IN, to)], BLACK, Vec3::Y);
        // And from inside, between the walls of the room.
        c.of(Of::Indoors).poly(&[v(CW + 0.002, plate, from), v(CW + 0.002, plate, to), v(CW + 0.002, YD, to), v(CW + 0.002, YD, from)], BLACK, Vec3::NEG_X);
        c.of(Of::Lit);
    }
    c.poly(&[at(b0, plate), at(b1, plate), at(b1, low - HAIR * 1.5), at(b0, low - HAIR * 1.5)], BLACK, Vec3::X);
    c.of(Of::Paint);
}

/// Where the door is cut out of the car: a hair before its front edge and behind its back one, and under its lower
/// edge. Its back edge follows the back of the cabin.
pub const DOOR: (f32, f32) = (-0.78, ZC - 0.02);
pub const DOOR_LOW: f32 = 0.324;
const HAIR: f32 = 0.001;
/// The door itself, and how wide the seams around it are.
const LEAF: (f32, f32) = (DOOR.0 + HAIR, DOOR.1 - HAIR);
const SEAM: f32 = 0.014;
/// Where the wall of the room before the door ends, and how far out the floor of the room goes.
pub const JAMB: f32 = LEAF.0 - SEAM;
/// How far the front edge of the door goes on under the steel before it, and down over the seam under it.
pub const TUCK: (f32, f32) = (0.08, SEAM - HAIR);
const INNER: f32 = 0.795;
/// Its handle: front, back, lower and upper edge.
const HANDLE: (f32, f32, f32, f32) = (-0.21, -0.07, 0.80, 0.835);
/// The middle of that, along the car and by height.
pub const GRIP: (f32, f32) = ((HANDLE.0 + HANDLE.1) / 2.0, (HANDLE.2 + HANDLE.3) / 2.0);

/// The floor, and one dark base that goes round the whole car: a chin that draws back under the nose, the sills, and
/// the same at the tail.
fn base(c: &mut Fold) {
    c.of(Of::Lit);
    let low = |z: f32| side(z, YB).x;
    let (front, back) = (ZF - 0.48, ZR + 0.48);
    c.poly(&[v(0.0, 0.22, ZN + 0.1), v(0.56, 0.22, ZN + 0.1), v(0.56, 0.22, ZT - 0.1), v(0.0, 0.22, ZT - 0.1)], BLACK, Vec3::NEG_Y);
    c.poly(&[v(0.56, YB, ZCH), v(low(ZCH), YB, ZCH), v(low(front), YB, front), v(0.56, YB, front)], BLACK, Vec3::NEG_Y);
    c.poly(&[v(0.56, YB, back), v(low(back), YB, back), v(low(ZT - 0.14), YB, ZT - 0.14), v(0.56, YB, ZT - 0.14)], BLACK, Vec3::NEG_Y);
    // Three faces from an upper outline (x, z) down to a lower one, their lid and their underside.
    let mut skirt = |upper: [(f32, f32); 4], lower: [(f32, f32); 4], y: f32, ways: [Vec3; 3], closes: (f32, f32)| {
        for i in 0..3 {
            let face = [v(upper[i].0, y, upper[i].1), v(upper[i + 1].0, y, upper[i + 1].1), v(lower[i + 1].0, 0.215, lower[i + 1].1), v(lower[i].0, 0.215, lower[i].1)];
            c.poly(&face, DEEP, ways[i]);
        }
        let ring = |line: [(f32, f32); 4], y: f32| -> Vec<Vec3> { line.iter().map(|q| v(q.0, y, q.1)).chain([v(0.0, y, closes.0)]).collect() };
        c.poly(&ring(upper, y), DEEP, Vec3::Y).poly(&ring(lower, 0.215), BLACK, Vec3::NEG_Y);
        let x = if closes.1 < 0.0 { upper[0].0 } else { upper[3].0 };
        c.poly(&[v(x, y, closes.0), v(x - 0.04, 0.215, closes.0), v(0.5, 0.215, closes.0), v(0.5, y, closes.0)], BLACK, v(0.0, 0.0, closes.1));
    };
    let xf = 0.992;
    skirt(
        [(0.0, ZN - 0.012), (XNO + 0.012, ZN - 0.012), (xf, ZCH + 0.012), (xf, front)],
        [(0.0, ZN + 0.11), (XNO - 0.05, ZN + 0.11), (xf - 0.04, ZCH + 0.11), (xf - 0.04, front)],
        0.375,
        [v(0.0, -0.4, -1.0), v(1.0, -0.4, -1.0), v(1.0, -0.2, 0.0)],
        (front, 1.0),
    );
    let xr = 0.945;
    skirt(
        [(xr, back), (xr, ZT - 0.15), (0.83, ZT - 0.02), (0.0, ZT - 0.02)],
        [(xr - 0.04, back), (xr - 0.04, ZT - 0.20), (0.80, ZT - 0.10), (0.0, ZT - 0.10)],
        0.385,
        [v(1.0, -0.2, 0.0), v(1.0, -0.4, 1.0), v(0.0, -0.4, 1.0)],
        (back, -1.0),
    );
    // The sills between the wheels.
    let (xb, za, zb) = (1.006, ZF + 0.48, ZR - 0.48);
    let plan = [(0.0, za), (0.5, za), (xb, za), (xb, zb), (0.5, zb), (0.0, zb)];
    for two in plan.windows(2) {
        let (a, b) = (two[0], two[1]);
        // Its ends are in one plane with the insides of the arches, so they are as dark as those.
        let color = if a.1 == b.1 { BLACK } else { DEEP };
        c.poly(&[v(a.0, 0.17, a.1), v(b.0, 0.17, b.1), v(b.0, 0.30, b.1), v(a.0, 0.30, a.1)], color, v((a.0 + b.0) / 2.0 - 0.3, 0.0, (a.1 + b.1) / 2.0 - (za + zb) / 2.0));
    }
    c.poly(&plan.map(|q| v(q.0, 0.30, q.1)), DEEP, Vec3::Y).poly(&plan.map(|q| v(q.0, 0.17, q.1)), BLACK, Vec3::NEG_Y);
}

/// The hood, folded down its middle into two planes in two tones, the dark trench between it and the glass, and the deck
/// around the cabin and the chip.
fn hood(c: &mut Fold, steel: &Steel) {
    let on = |x: f32, z: f32| v(x, top(z) + RIDGE * (1.0 - x.abs() / edge(z)), z);
    c.both = false;
    c.of(Of::Paint);
    for (way, color) in [(1.0, steel.hood[0]), (-1.0, steel.hood[1])] {
        c.poly(&[on(0.0, ZN), on(way * XNO, ZN), on(way * edge(ZCH), ZCH), on(way * edge(ZW), ZW), on(0.0, ZW)], color, v(0.0, 1.0, -0.3));
    }
    // Its back edge stands over the cowl.
    c.of(Of::Lit).poly(&[v(-edge(ZW), YD, ZW), v(edge(ZW), YD, ZW), v(0.0, YD + RIDGE, ZW)], BLACK, Vec3::Z);
    c.sunk(&[v(-COWL.0, YD, ZW + 0.004), v(COWL.0, YD, ZW + 0.004), v(COWL.0, YD, COWL.1), v(-COWL.0, YD, COWL.1)], Vec3::Y, 0.045, (Of::Lit, BLACK), BLACK, None);
    c.both = true;
    let flat = |c: &mut Fold, x: (f32, f32), z: (f32, f32)| {
        let out = |z: f32| if x.1 > 1.0 { edge(z) } else { x.1 };
        c.poly(&[v(x.0, YD, z.0), v(out(z.0), YD, z.0), v(out(z.1), YD, z.1), v(x.0, YD, z.1)], steel.light, Vec3::Y);
    };
    flat(c, (COWL.0, 9.0), (ZW, COWL.1));
    // In two, so that the middle can go where it would lie over the dashboard: see `hides`.
    flat(c, (0.0, COWL.0), (COWL.1, ZG));
    flat(c, (COWL.0, 9.0), (COWL.1, ZG));
    // Beside the cabin it is the top of the door, which is as wide as that. It goes on a little way under the post and
    // the sail, which stand a hair over it, so that nobody looks through under them.
    for z in [(ZG, LEAF.0 - SEAM), LEAF, (LEAF.1 + SEAM, ZC)] {
        flat(c, (CW - LIP, 9.0), z);
    }
    flat(c, (0.74, 9.0), (ZC, ZT));
    flat(c, (0.0, 0.74), (Z1 - 0.08, ZT));
}

/// How far the deck goes in under the side glass.
const LIP: f32 = 0.005;
/// Half the width of the trench under the windscreen, and where it ends.
const COWL: (f32, f32) = (0.86, ZG - 0.03);

/// The cabin, far forward: glass in frames of steel, a roof that is one line with the fins, and behind the side glass a
/// sail that becomes the outer fin. It is made with its glass, as nobody could look in.
fn greenhouse(steel: &Steel) -> Shape {
    let mut c = Fold::new();
    let (front, back) = (cabin(YR0), cabin(YR1));
    // The windscreen stands on a dark sill that comes up out of the cowl, between steel posts.
    let screen = [v(-CW, YD, ZG), v(CW, YD, ZG), v(front, YR0, ZR0), v(-front, YR0, ZR0)];
    c.sunk(&screen, v(0.0, 1.0, -1.0), 0.018, (Of::Glass, BLACK), BLACK, Some((&[0.14, 0.085, 0.05, 0.085], &[BLACK, steel.it, steel.it, steel.it], Of::Paint)));
    c.poly(&[v(-front, YR0, ZR0), v(front, YR0, ZR0), v(back, YR1, ZC), v(-back, YR1, ZC)], steel.light, Vec3::Y);
    c.of(Of::Lit).poly(&[v(-CW, YD, ZC), v(CW, YD, ZC), v(back, YR1, ZC), v(-back, YR1, ZC)], BLACK, Vec3::Z);
    // And the same wall from inside.
    c.of(Of::Indoors).poly(&[v(-CW, YD, ZC - 0.004), v(CW, YD, ZC - 0.004), v(back, YR1, ZC - 0.004), v(-back, YR1, ZC - 0.004)], CLOTH[2], Vec3::NEG_Z);
    c.both = true;
    c.of(Of::Paint);
    // The side glass ends in a slope. It has no frame along its lower edge, as the door under it has none: post, roof
    // and sail stay where they are when that opens, and stand a hair over it.
    let (slope, foot) = (ZC - 0.42, YD + 0.0003);
    let glass = [v(CW, foot, ZG), v(CW, foot, slope), v(back, YR1, ZC), v(front, YR0, ZR0)];
    let (out, inner) = (v(1.0, 0.3, 0.0), inset(&glass, &[0.0, 0.05, 0.05, 0.05]));
    let deep = normal(&glass, out) * 0.018;
    for i in 1..4 {
        let j = (i + 1) % 4;
        c.of(Of::Paint).poly(&[glass[i], glass[j], inner[j], inner[i]], steel.it, out);
        let wall = [inner[i], inner[j], inner[j] - deep, inner[i] - deep];
        c.of(Of::Lit).poly(&wall, BLACK, middle(&glass) - middle(&wall));
    }
    c.of(Of::Paint).poly(&[v(CW, foot, slope), v(CW, foot, ZC), v(back, YR1, ZC)], steel.it, out);
    c.m
}

/// A thick black package with cut corners, on what it stands on, and its few slim legs of gold.
fn chip() -> Shape {
    let mut c = Fold::new();
    c.both = true;
    // How far its waist stands out.
    const OUT: f32 = 0.03;
    let ring = |k: usize| {
        let (w, z1, y) = (PW - if k == 1 { 0.0 } else { OUT }, Z1 - if k == 1 { 0.0 } else { OUT }, PY[k]);
        [v(0.0, y, Z0), v(w, y, Z0), v(w, y, z1 - PC), v(w - PC, y, z1), v(0.0, y, z1)]
    };
    c.of(Of::Lit).cube(v(0.39, (YD + PY[0]) / 2.0, (Z0 + Z1) / 2.0), v(0.78, PY[0] - YD, Z1 - Z0 - 0.10), BLACK);
    for (k, color, up) in [(0, BLACK, -0.6), (1, PACKAGE, 0.6)] {
        let (a, b) = (ring(k), ring(k + 1));
        for i in 0..4 {
            c.poly(&[a[i], a[i + 1], b[i + 1], b[i]], color, v(a[i].x + a[i + 1].x - 0.6, up, a[i].z + a[i + 1].z - (Z0 + Z1)));
        }
    }
    c.poly(&ring(2), DEEP, Vec3::Y).poly(&ring(0), BLACK, Vec3::NEG_Y);
    c.of(Of::Paint);
    for z in LEGS {
        leg(&mut c, v(PW, 0.0, z), Vec3::X, Vec3::Z);
    }
    for x in [0.15, 0.45] {
        leg(&mut c, v(x, 0.0, Z1), Vec3::Z, Vec3::X);
    }
    c.m
}

/// Where the legs along each side are.
const LEGS: [f32; 5] = {
    let (first, last) = (Z0 + 0.24, Z1 - PC - 0.16);
    let step = (last - first) / 4.0;
    [first, first + step, first + step * 2.0, first + step * 3.0, last]
};

/// One leg like a gull's wing: out of the waist, bent down and out, with a flat foot on the deck. Where it leaves,
/// which way is out, and which way is along the edge.
fn leg(c: &mut Fold, from: Vec3, out: Vec3, along: Vec3) {
    const WIDE: f32 = 0.075;
    const THICK: f32 = 0.028;
    let at = |o: f32, y: f32, w: f32| v(from.x + out.x * o + along.x * w, y, from.z + out.z * o + along.z * w);
    let waist = PY[1];
    let parts = [
        (-0.02, 0.050, waist - THICK / 2.0, waist + THICK / 2.0, 0.0),
        (0.050 - THICK, 0.050, YD + THICK, waist - THICK / 2.0, 0.035),
        (0.085 - THICK, 0.125, YD, YD + THICK, 0.0),
    ];
    for (o0, o1, y0, y1, slant) in parts {
        let end = |w: f32| [at(o0 + slant, y0, w), at(o1 + slant, y0, w), at(o1, y1, w), at(o0, y1, w)];
        let corners = [end(-WIDE / 2.0), end(WIDE / 2.0)].concat();
        c.solid(&corners, &[&[0, 1, 2, 3], &[4, 5, 6, 7], &[0, 1, 5, 4], &[1, 2, 6, 5], &[2, 3, 7, 6], &[3, 0, 4, 7]], GOLD);
    }
}

/// Five thick fins, all alike. Their tops go on where the roof stops, and all end on one slanted cut. The outer ones
/// are opened: slots as slanted as that cut go through their cheeks down to the chip, two to each leg, so that from the
/// side one looks into the dark between the blades and not at one panel.
pub fn fins(paint: Rgb) -> Shape {
    let steel = Steel::of(paint);
    let mut c = Fold::new();
    c.of(Of::Paint);
    fin(&mut c, &steel, (-FT / 2.0, FT / 2.0), None);
    c.both = true;
    fin(&mut c, &steel, (FP - FT / 2.0, FP + FT / 2.0), None);
    fin(&mut c, &steel, (cabin(YR1) - FT, cabin(YR1)), Some(cabin(YF)));
    c.m
}

/// One from `x.0` to `x.1` at its top. `foot` is where the outer cheek of an outer one stands, which leans as the cabin
/// does and begins where that ends.
fn fin(c: &mut Fold, steel: &Steel, x: (f32, f32), foot: Option<f32>) {
    let (front, out) = (if foot.is_some() { ZC } else { Z0 + 0.01 }, foot.unwrap_or(x.1));
    let back = ZE - (YE - YF) * LEAN;
    let corners = [
        v(x.0, YF, front), v(out, YF, front), v(x.1, YR1, front), v(x.0, YR1, front),
        v(x.0, YF, ZE), v(out, YF, ZE), v(x.1, YE, back), v(x.0, YE, back),
    ];
    let [p0, p1, p2, p3, p4, p5, p6, p7] = corners;
    c.poly(&[p3, p2, p6, p7], steel.light, Vec3::Y).poly(&[p4, p5, p6, p7], steel.it, v(0.0, 0.4, 1.0));
    if foot.is_none() {
        c.poly(&[p0, p3, p7, p4], steel.cheek, Vec3::NEG_X);
        // What one sees through the slots is darker.
        c.poly(&[p1, p2, p6, p5], if x.0 > 0.0 { steel.slot } else { steel.cheek }, Vec3::X);
        c.poly(&[p0, p1, p2, p3], steel.cheek, Vec3::NEG_Z);
        return;
    }
    let high = |z: f32| YR1 + (YE - YR1) * (z - front) / (back - front);
    let outer = |q: Vec2| v(out + (x.1 - out) * (q.y - YF) / (high(q.x) - YF), q.y, q.x);
    let inner = |q: Vec2| v(x.0, q.y, q.x);
    // The same along every line that leans as the cut does.
    let along = |q: Vec2| q.x + (q.y - YF) * LEAN;
    let whole = [p(front, YF), p(front, YR1), p(back, YE), p(ZE, YF)];
    // The rail along the top stays whole, and the slots stand on the chip.
    let rail = |q: Vec2| high(q.x) - 0.034 - q.y;
    let put = |c: &mut Fold, part: &[Vec2]| {
        if is_some(part) {
            c.poly(&part.iter().map(|q| outer(*q)).collect::<Vec<_>>(), steel.it, Vec3::X);
            c.poly(&part.iter().map(|q| inner(*q)).collect::<Vec<_>>(), steel.cheek, Vec3::NEG_X);
        }
    };
    put(c, &clip(&whole, |q| -rail(q)));
    let cheek = clip(&whole, rail);
    let pitch = (LEGS[1] - LEGS[0]) / 2.0;
    let mut cuts = vec![-9.0];
    for i in 0..SLOTS.0 {
        let z = LEGS[0] + pitch * (i + 1) as f32 + 0.03;
        cuts.extend([z - SLOTS.1 / 2.0, z + SLOTS.1 / 2.0]);
    }
    cuts.push(9.0);
    for (i, two) in cuts.windows(2).enumerate() {
        let part = clip(&clip(&cheek, |q| along(q) - two[0]), |q| two[1] - along(q));
        if i % 2 == 0 {
            put(c, &part);
        } else if is_some(&part) {
            // The walls of a slot.
            let mid = middle(&part.iter().map(|q| outer(*q)).collect::<Vec<_>>());
            c.of(Of::Lit);
            for j in 0..part.len() {
                let (a, b) = (part[j], part[(j + 1) % part.len()]);
                let face = [outer(a), outer(b), inner(b), inner(a)];
                c.poly(&face, BLACK, mid - middle(&face));
            }
            c.of(Of::Paint);
        }
    }
}

/// How many slots there are in an outer fin, and how wide each is.
const SLOTS: (usize, f32) = (8, 0.105);

/// Two plain red lamps cut into bare steel, and between them a bay for the plate, cut in like they are. The fold of the
/// flank goes round.
fn tail(c: &mut Fold, steel: &Steel) {
    let low = fold(ZT);
    let on = |q: Vec2| v(q.x, q.y, if q.y >= low { ZT } else { ZT - 0.08 * (low - q.y) / (low - 0.36) });
    let face = |shape: &[Vec2]| -> Vec<Vec3> { shape.iter().map(|q| on(*q)).collect() };
    let all = [p(0.0, low), p(side(ZT, low).x, low), p(side(ZT, YD).x, YD), p(0.0, YD)];
    let (lamp, bay) = (TAIL_LAMP, 0.27);
    c.both = true;
    c.of(Of::Paint);
    let row = band(&all, lamp.2, lamp.3, 1);
    for part in [band(&all, 0.0, lamp.2, 1), band(&all, lamp.3, 9.0, 1), band(&row, bay, lamp.0, 0), band(&row, lamp.1, 9.0, 0)] {
        c.poly(&face(&part), steel.it, Vec3::Z);
    }
    c.both = false;
    c.sunk(&face(&[p(-bay, lamp.2), p(bay, lamp.2), p(bay, lamp.3), p(-bay, lamp.3)]), Vec3::Z, 0.025, (Of::Lit, DEEP), BLACK, None);
    c.both = true;
    let lens = face(&[p(lamp.0, lamp.2), p(lamp.1, lamp.2), p(lamp.1, lamp.3), p(lamp.0, lamp.3)]);
    c.sunk(&lens, Vec3::Z, 0.05, (Of::Glow, crate::scene::TAIL), BLACK, Some((&[0.022], &[BLACK], Of::Lit)));
    c.poly(&face(&[p(0.0, 0.385), p(side(ZT - 0.074, 0.385).x, 0.385), p(side(ZT, low).x, low), p(0.0, low)]), steel.under, v(0.0, -0.3, 1.0));
}

/// A tail lamp: from where to where across, and its lower and upper edge.
const TAIL_LAMP: (f32, f32, f32, f32) = (0.44, 0.94, 0.695, 0.885);

/// A bare blade. Its own idea is the edge connector in it, a dark slot with golden pads. The lamps sit in its cut
/// corners.
fn nose(c: &mut Fold, steel: &Steel) {
    const LOW: f32 = 0.36;
    let ahead = |y: f32| ZN + (YN - y) * 0.03 / (YN - LOW);
    let face = |shape: &[Vec2]| -> Vec<Vec3> { shape.iter().map(|q| v(q.x, q.y, ahead(q.y))).collect() };
    let (wide, low, high) = (0.40, 0.415, 0.505);
    let all = [p(0.0, LOW), p(XNO, LOW), p(XNO, YN), p(0.0, YN)];
    c.both = true;
    c.of(Of::Paint);
    for part in [band(&all, 0.0, low, 1), band(&all, high, 9.0, 1), band(&band(&all, low, high, 1), wide, 9.0, 0)] {
        c.poly(&face(&part), steel.it, Vec3::NEG_Z);
    }
    // The gable that the ridge of the hood makes.
    let corner = top(ZN) + RIDGE * (1.0 - XNO / edge(ZN));
    c.poly(&[v(0.0, YN, ZN), v(XNO, YN, ZN), v(XNO, corner, ZN), v(0.0, YN + RIDGE, ZN)], steel.it, Vec3::NEG_Z);
    c.both = false;
    c.sunk(&face(&[p(-wide, low), p(wide, low), p(wide, high), p(-wide, high)]), Vec3::NEG_Z, 0.05, (Of::Lit, BLACK), BLACK, None);
    c.both = true;
    for x in [0.065, 0.195, 0.325] {
        c.cube(v(x, (low + high) / 2.0, ahead((low + high) / 2.0) + 0.05 - 0.012), v(0.075, high - low - 0.03, 0.03), GOLD);
    }
    // The cut corner, from the flank (0) to the nose (1).
    let on = |u: f32, y: f32| side(ZCH, y).lerp(v(XNO, y, ahead(y.min(YN))), u);
    let roof = |u: f32| top(ZCH) + (corner - top(ZCH)) * u;
    // The lamp keeps its slit: its top follows the edge the hood would have without its ridge.
    let (from, to, foot) = (0.42, 0.92, 0.505);
    let lid = |u: f32| top(ZCH) + (YN - top(ZCH)) * u - 0.04;
    let way = v(1.0, 0.0, -1.0);
    let bend = fold(ZN);
    c.poly(&[on(0.0, LOW), on(1.0, LOW), on(1.0, bend), on(0.0, bend)], steel.under, way);
    c.poly(&[on(0.0, bend), on(1.0, bend), on(1.0, foot), on(0.0, foot)], steel.dark, way);
    c.poly(&[on(0.0, foot), on(from, foot), on(from, lid(from)), on(0.0, lid(0.0))], steel.dark, way);
    c.poly(&[on(to, foot), on(1.0, foot), on(1.0, lid(1.0)), on(to, lid(to))], steel.dark, way);
    c.poly(&[on(0.0, lid(0.0)), on(1.0, lid(1.0)), on(1.0, roof(1.0)), on(0.0, roof(0.0))], steel.dark, way);
    c.sunk(&[on(from, foot), on(to, foot), on(to, lid(to)), on(from, lid(from))], way, 0.025, (Of::Glow, WHITE), BLACK, None);
}

/// The middle of a mirror's housing, and half its size.
const MIRROR: (Vec3, Vec3) = (Vec3::new(1.0, 1.0475, -1.025), Vec3::new(0.10, 0.0525, 0.045));

/// A dark housing on a short thick foot that stands on the deck.
fn mirrors(c: &mut Fold) {
    let (at, half) = MIRROR;
    let (low, high) = (at - half, at + half);
    c.both = true;
    c.of(Of::Lit).cube(v(0.95, (YD + low.y) / 2.0, at.z + 0.02), v(0.07, low.y - YD, 0.06), BLACK);
    let mut corners = Vec::new();
    for x in [low.x, high.x] {
        for y in [low.y, high.y] {
            for z in [low.z, high.z] {
                corners.push(v(x, y, z));
            }
        }
    }
    // Open at the back, where its glass is.
    c.solid(&corners, &[&[0, 1, 3, 2], &[4, 5, 7, 6], &[0, 1, 5, 4], &[2, 3, 7, 6], &[0, 2, 6, 4]], DEEP);
    let glass = [v(low.x, low.y, high.z), v(high.x, low.y, high.z), v(high.x, high.y, high.z), v(low.x, high.y, high.z)];
    c.sunk(&glass, Vec3::Z, 0.012, (Of::Chrome, 0xDDE4F0), BLACK, Some((&[0.016], &[DEEP], Of::Lit)));
}

/// What of the body is in the way of whoever sits in it and has its like in the cabin: the trench under the windscreen
/// with the deck around it, the frame of the windscreen, and the mirrors. `scene` hides it in the views from inside.
pub fn hides(it: &Facet) -> bool {
    let (low, high) = (MIRROR.0 - MIRROR.1 - 0.002, MIRROR.0 + MIRROR.1 + 0.002);
    let mirror = |q: Vec3| q.x.abs() > low.x && q.x.abs() < high.x && q.y > YD - 0.002 && q.y < high.y && q.z > low.z && q.z < high.z + 0.01;
    let cowl = |q: Vec3| q.y > YD - 0.05 && q.y < YD + 0.002 && q.z > ZW - 0.002 && q.z < ZG + 0.002 && q.x.abs() < COWL.0 + 0.002;
    // The frame of the windscreen and its sill: all that lies in the pane.
    let pane = |q: Vec3| {
        let off = ((q.y - YD) * (ZR0 - ZG) - (q.z - ZG) * (YR0 - YD)) / (ZR0 - ZG).hypot(YR0 - YD);
        off.abs() < 0.028 && q.y > YD - 0.03 && q.z < ZR0 + 0.03 && q.x.abs() < CW + 0.002
    };
    it.at.iter().all(|q| mirror(*q)) || it.at.iter().all(|q| cowl(*q)) || it.at.iter().all(|q| pane(*q))
}

/// A machined disc, with five slots milled through it over a dark dish. Its tire and its own steel are one piece.
fn wheel(_: f32, _: f32, side: f32) -> Shape {
    let steel = Steel::of(STEEL);
    let mut c = Fold::new();
    c.of(Of::Lit);
    let rings = [
        (0.22, -0.14), (0.355, -0.14), (R, -0.11), (R, 0.11), (0.355, 0.14), (0.285, 0.14), (0.28, 0.155), (0.25, 0.155),
        (0.235, 0.13), (0.10, 0.03), (0.10, 0.11), (0.045, 0.12), (0.045, 0.09), (0.0, 0.09),
    ];
    let colors = [BLACK, BLACK, BLACK, BLACK, BLACK, steel.dark, steel.light, steel.dark, BLACK, steel.cheek, steel.it, BLACK, BLACK];
    c.lathe(&rings, &colors, 24);
    // Broad flat spokes.
    let at = |x: f32, r: f32, t: f32, o: f32| v(x, r * t.cos() - o * t.sin(), r * t.sin() + o * t.cos());
    for i in 0..5 {
        let t = i as f32 * TAU / 5.0 + 0.3;
        let (r, o, x) = ((0.09, 0.243), (0.032, 0.05), (0.03, 0.118));
        let face = [at(x.1, r.0, t, -o.0), at(x.1, r.0, t, o.0), at(x.1, r.1, t, o.1), at(x.1, r.1, t, -o.1)];
        let deep = face.map(|q| v(x.0, q.y, q.z));
        c.poly(&face, steel.cheek, Vec3::X);
        for j in [1, 3] {
            let k = (j + 1) % 4;
            let wall = [face[j], face[k], deep[k], deep[j]];
            let out = middle(&wall) - middle(&face);
            c.poly(&wall, DEEP, v(0.0, out.y, out.z));
        }
    }
    let mut m = Shape::new();
    m.add(&c.m, Transform::from_rotation(Quat::from_rotation_y(if side > 0.0 { 0.0 } else { PI })));
    m
}

/// What a boost shows on a car without a pipe: the dark between the fins on one side lights up, cold white at the cabin
/// and warm at the tail. It lies around the middle of the car and begins at z = 0, to be drawn out to its length.
pub fn glow() -> Shape {
    const TONES: [Rgb; 4] = [0xEAF4FF, 0xF6F2E2, 0xFFF2CC, 0xFFE3AA];
    let mut m = Shape::new();
    m.glowing();
    let long = (ZE - 0.10 - Z0) / TONES.len() as f32;
    for gap in [FP / 2.0, (FP + FT / 2.0 + cabin(YR1) - FT) / 2.0] {
        let half = if gap < FP { (FP - FT) / 2.0 } else { (cabin(YR1) - FT - FP - FT / 2.0) / 2.0 } - 0.012;
        for (i, color) in TONES.into_iter().enumerate() {
            let (from, to) = (0.03 + i as f32 * long, 0.03 + (i + 1) as f32 * long);
            // Seen from above on either side of the car, where it is its own mirror image.
            m.quad(v(gap - half, 0.012, to), v(gap + half, 0.012, to), v(gap + half, 0.012, from), v(gap - half, 0.012, from), color);
            m.quad(v(gap - half, 0.012, from), v(gap + half, 0.012, from), v(gap + half, 0.012, to), v(gap - half, 0.012, to), color);
        }
    }
    m
}

// ------------------------------------------------------------------ Overclock

/// Its signature move: the five fins come up out of the chip one after the other, the dark between them fills with
/// warm light, the heat leaves, and they drop back one after the other. All of it is only for show.
pub mod overclock {
    use super::*;

    /// Seconds for all of it.
    pub const LENGTH: f32 = 4.5;
    /// How far a fin comes up.
    const HIGH: f32 = 0.15;
    /// When the first one starts up, how long after it the next one does, and how long it takes.
    const UP: (f32, f32, f32) = (0.20, 0.25, 0.32);
    /// The same on the way down, which is a fall.
    const DOWN: (f32, f32, f32) = (3.00, 0.24, 0.11);
    /// When the heat leaves.
    pub const PUFF: f32 = 1.95;

    /// How far the fin with this number is out at a moment, counted from the left. It comes up with a little too much
    /// and settles, and it lands hard.
    pub fn lift(fin: usize, t: f32) -> f32 {
        let up = ((t - UP.0 - fin as f32 * UP.1) / UP.2).clamp(0.0, 1.0) - 1.0;
        let down = ((t - DOWN.0 - fin as f32 * DOWN.1) / DOWN.2).clamp(0.0, 1.0);
        HIGH * (1.0 + 2.2 * up * up * up + 1.2 * up * up) * (1.0 - down * down)
    }

    /// When each of them starts up, and when it lands.
    pub fn starts(fin: usize) -> f32 {
        UP.0 + fin as f32 * UP.1
    }

    pub fn lands(fin: usize) -> f32 {
        DOWN.0 + fin as f32 * DOWN.1 + DOWN.2
    }

    /// How much of the light is there, 0..1: it comes once, slowly, and goes once.
    pub fn warmth(t: f32) -> f32 {
        let ease = |x: f32| x * x * (3.0 - 2.0 * x);
        ease(((t - 0.45) / 1.2).clamp(0.0, 1.0)) * (1.0 - ease(((t - 2.9) / 1.1).clamp(0.0, 1.0)))
    }

    /// From where to where across each fin is, at its widest. They are the same on both sides.
    fn across(fin: usize) -> (f32, f32) {
        let x = match fin.abs_diff(2) {
            0 => (-FT / 2.0, FT / 2.0),
            1 => (FP - FT / 2.0, FP + FT / 2.0),
            _ => (cabin(YR1) - FT, cabin(YF)),
        };
        if fin < 2 { (-x.1, -x.0) } else { x }
    }

    /// Takes the fins out of a finished car that has no dents yet: what is left, and each of the five around the
    /// place where it stands. Each brings the post that it comes up on, which is inside the chip until then.
    pub fn apart(whole: &Shape, paint: Rgb) -> (Shape, [Shape; 5]) {
        const NEAR: f32 = 0.003;
        let steel = Steel::of(paint);
        let mut rest = whole.clone();
        let fins = std::array::from_fn(|fin| {
            let x = across(fin);
            let is_in = |q: &Vec3| q.x > x.0 - NEAR && q.x < x.1 + NEAR && q.y > YF - NEAR && q.z > ZC - NEAR && q.z < ZE + NEAR;
            let mut it = Shape::new();
            rest.take(|f| f.at.iter().all(is_in)).iter().for_each(|f| it.put(f));
            let mut post = Fold::new();
            let (mid, wide) = ((x.0 + x.1) / 2.0, FT - 0.07);
            post.of(Of::Lit).cube(v(mid, YF - HIGH / 2.0 + 0.01, (Z0 + ZE) / 2.0), v(wide, HIGH + 0.02, ZE - Z0 - 0.50), BLACK);
            if fin.abs_diff(2) == 2 {
                // An outer one has no front, as it begins in the cabin. Up there it needs one.
                let (side, inner, top, foot) = ((fin as f32 - 2.0).signum(), cabin(YR1) - FT, cabin(YR1), cabin(YF));
                let front = [v(side * inner, YF, ZC), v(side * foot, YF, ZC), v(side * top, YR1, ZC), v(side * inner, YR1, ZC)];
                post.of(Of::Paint).poly(&front, steel.cheek, Vec3::NEG_Z);
            }
            it.add(&post.m, Transform::IDENTITY);
            it
        });
        (rest, fins)
    }

    /// The warm light on the chip, between the fins and under them. It begins at z = 0, to be drawn out to its length.
    pub fn heat() -> Shape {
        const TONES: [Rgb; 4] = [0xFFE3AA, 0xFFCF7A, 0xFFB85C, 0xFFA24A];
        let mut m = Shape::new();
        m.glowing();
        let (half, long) = (cabin(YR1) - 0.02, (ZE - 0.12 - Z0) / TONES.len() as f32);
        for (i, color) in TONES.into_iter().enumerate() {
            m.floor((-half, half), (0.03 + i as f32 * long, 0.03 + (i + 1) as f32 * long), 0.0, color);
        }
        m
    }

    /// Where that light lies, this much of it.
    pub fn warm(much: f32) -> Transform {
        Transform::from_xyz(0.0, PY[2] + 0.017, Z0).with_scale(Vec3::new(1.0, 1.0, much.max(0.001)))
    }

    /// Where the heat leaves: over the gaps between the fins.
    pub fn vents() -> [Vec3; 4] {
        [-1.5, -0.5, 0.5, 1.5].map(|gap: f32| v(gap * FP, YE + HIGH, (Z0 + ZE) / 2.0))
    }
}
