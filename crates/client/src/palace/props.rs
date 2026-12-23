//! What stands beside the holes and on their walls: signs, strings of bulbs, the windmill, a face with a
//! tunnel for a mouth, a volcano, far too large golf things, and the palace. Nothing here is in the
//! way of a ball: what is on the course itself lies flat, or is part of a wall, or hangs higher than any ball gets.

use std::sync::OnceLock;

use sim::putt::{Motion, Roof};

use super::{ground::{LAWN, WATER, face, lay, mark, ring}, *};
use crate::{
    crowd::{Holds, Seat, Way},
    people::Character,
    place::{hang, table},
    rides,
    scene::{CHROME, DARK, GLASS},
    shade,
};

/// How a thing stands: across, up, along, and turned to the left.
pub fn stand(x: f32, y: f32, s: f32, turn: f32) -> Transform {
    Transform::from_translation(at(x, y, s)).with_rotation(Quat::from_rotation_y(turn))
}

/// The outermost walls at a distance along the road.
pub fn edges(hole: &Hole, s: f32) -> (f32, f32) {
    let s = s.clamp(hole.from + 0.1, hole.to - 0.1);
    let cross = |w: &putt::Wall| {
        ((w.a.1 > s) != (w.b.1 > s)).then(|| w.a.0 + (s - w.a.1) / (w.b.1 - w.a.1) * (w.b.0 - w.a.0))
    };
    let all = hole.walls[..hole.outline].iter().filter_map(cross);
    all.fold((f32::MAX, f32::MIN), |(low, high), x| (low.min(x), high.max(x)))
}

/// The two parts of a high wall with a door in between: where along the road, half of how wide the
/// door is, and how high the wall.
fn door(hole: &Hole) -> Option<(f32, f32, f32)> {
    let wall = hole.walls[hole.outline..].iter().find(|w| w.height > 2.0 && w.a.1 == w.b.1)?;
    Some((wall.a.1, wall.a.0.abs().min(wall.b.0.abs()), wall.height))
}

/// Over the door of the windmill, and as high as the posts of the gate go.
const LINTEL: f32 = 6.4;

/// What hangs over the course besides its roofs, for the camera.
pub fn overhead(hole: &Hole) -> &'static [Roof] {
    static ALL: OnceLock<Vec<Vec<Roof>>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        putt::holes().iter().map(|hole| {
            let Some((s, half, high)) = door(hole).filter(|_| matches!(theme(hole), Theme::Mill | Theme::Castle)) else { return Vec::new() };
            let area = putt::Area { x: (-half, half), s: (s - WALL_HALF, s + WALL_HALF) };
            let (under, top) = if theme(hole) == Theme::Mill { (LINTEL, high) } else { gate_beam(hole) };
            vec![Roof { area, under, top }]
        }).collect()
    });
    putt::holes().iter().position(|h| h.from == hole.from).map_or(&[], |i| &all[i])
}

/// The beam that the gate hangs from.
fn gate_beam(hole: &Hole) -> (f32, f32) {
    let top = hole.movers.iter().find_map(|m| match m.motion {
        Motion::Lift { at, by } => Some(at.y + by + m.half.y),
        _ => None,
    });
    let top = top.unwrap_or(8.0) + 0.5;
    (top, top + 1.3)
}

/// The color of the felt at a place.
pub fn felt_color(hole: &Hole, x: f32, s: f32) -> Rgb {
    let felt = style(hole).felt;
    match theme(hole) {
        // The volcano is bare rock.
        Theme::Volcano => {
            let on = hole.rises.iter().any(|r| matches!(*r, putt::Rise::Cone { middle, outer, .. } if (x - middle.0).hypot(s - middle.1) < outer));
            if on { 0x6B5668 } else { felt }
        }
        // The plank, between its two pits.
        Theme::Casino => {
            let along = hole.pits.iter().any(|p| (p.s.0..p.s.1).contains(&s));
            let left = hole.pits.iter().map(|p| p.x.1).fold(f32::MAX, f32::min);
            let right = hole.pits.iter().map(|p| p.x.0).fold(f32::MIN, f32::max);
            if along && (left..right).contains(&x) { 0xC2965F } else { felt }
        }
        _ => felt,
    }
}

// ------------------------------------------------------------- Golf things, too large

/// A hexagonal golf pencil from its flat end to its point.
pub fn pencil(m: &mut Shape, from: Vec3, to: Vec3, r: f32, color: Rgb) {
    let long = from.distance(to);
    let mut it = Shape::new();
    let tip = r * 4.0;
    for (y, h, r, c) in [
        (0.0, long * 0.06, (r, r), WHITE),
        (long * 0.06, long * 0.94 - tip, (r, r), color),
        (long - tip, tip * 0.72, (r, r * 0.28), 0xE8C08A),
        (long - tip * 0.28, tip * 0.28, (r * 0.28, 0.0), DARK),
    ] {
        it.column(v(0.0, y, 0.0), h, r, 6, c);
    }
    let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y));
    m.add(&it, Transform::from_translation(from).with_rotation(turn));
}

/// A putter that stands on its head, as high as asked.
fn putter(m: &mut Shape, high: f32, color: Rgb) {
    let r = high * 0.012;
    m.rod(v(0.0, high * 0.05, 0.0), v(0.0, high * 0.72, 0.0), r, 7, CHROME);
    m.rod(v(0.0, high * 0.72, 0.0), v(0.0, high, 0.0), r * 2.2, 8, color);
    for i in 0..5 {
        let y = high * (0.75 + i as f32 * 0.05);
        m.rod(v(0.0, y, 0.0), v(0.0, y + high * 0.012, 0.0), r * 2.7, 8, WHITE);
    }
    m.cube(v(high * 0.055, high * 0.03, 0.0), v(high * 0.17, high * 0.06, high * 0.05), color);
    m.cube(v(high * 0.055, high * 0.03, high * 0.026), v(high * 0.15, high * 0.04, high * 0.005), CHROME);
}

/// A golf ball on a tee, both many times too large.
pub fn ball_on_tee(m: &mut Shape, r: f32, color: Rgb) {
    m.lathe(Vec3::ZERO, &[(0.0, 0.0), (r * 0.16, 0.0), (r * 0.2, r * 1.2), (r * 0.6, r * 1.9), (r * 0.6, r * 2.05), (0.0, r * 2.0)], 10, |_| color);
    white_ball(m, v(0.0, r * 2.85, 0.0), r);
}

pub fn white_ball(m: &mut Shape, at: Vec3, r: f32) {
    m.sphere(at, Vec3::splat(r), (9, 16), |a, b| if (a + b) % 2 == 0 { WHITE } else { 0xE6E2D6 });
}

/// A bush cut into a ball on a stem, or into a cone.
pub fn topiary(m: &mut Shape, kind: i32, size: f32) {
    m.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.75 * size, 0.0), (0.9 * size, 0.8 * size), (0.0, 0.8 * size)], 9, |_| 0xC9743F);
    m.surface(Surface::Leaves);
    let (dark, light) = (0x3B7A4C, 0x4D9156);
    if kind == 0 {
        for (y, r) in [(1.6, 1.0), (3.2, 0.75), (4.4, 0.5)] {
            m.sphere(v(0.0, y * size, 0.0), Vec3::splat(r * size), (6, 9), |r, _| if r < 3 { dark } else { light });
        }
    } else {
        for (y, h, r) in [(0.8, 1.7, 1.15), (1.9, 1.6, 0.9), (3.0, 1.7, 0.62)] {
            m.column(v(0.0, y * size, 0.0), h * size, (r * size, r * size * 0.3), 9, if r > 1.0 { dark } else { light });
        }
    }
    m.lit();
}

/// A bed of flowers.
pub fn flowers(m: &mut Shape, wide: f32, seed: i32) {
    m.blob(Vec3::ZERO, v(wide, 0.35, 1.1), 0.1, seed, 0x4C7F4A);
    for i in 0..(wide * 9.0) as i32 {
        let (x, z) = ((rand(seed, i) * 2.0 - 1.0) * wide * 0.86, (rand(seed, i + 90) - 0.5) * 1.5);
        let up = 0.30 * (1.0 - (x / wide).powi(2)).max(0.0).sqrt() + 0.22 + rand(seed, i + 50) * 0.18;
        let r = 0.16 + rand(seed, i + 130) * 0.02;
        m.sphere(v(x, up, z), v(r, 0.13, r), (3, 6), |_, _| any(&[LEMON, WHITE, TANGERINE, LILAC], rand(seed, i + 200)));
    }
}

/// A rubber duck that looks towards +z. Its water line is at y = 0.
pub fn duck(m: &mut Shape, r: f32) {
    let yellow = 0xFFD12E;
    m.blob(v(0.0, 0.18 * r, 0.0), v(0.78, 0.55, 1.0) * r, 0.0, 1, yellow);
    m.sphere(v(0.0, 0.92 * r, 0.42 * r), Vec3::splat(0.46 * r), (7, 10), |_, _| yellow);
    m.block_at(0.0, (0.78 * r, 0.95 * r), (0.2 * r, 0.8 * r, 1.14 * r), (0.16 * r, 0.8 * r, 1.08 * r), TANGERINE);
    m.quad(v(-0.3, 0.45, -0.7) * r, v(0.3, 0.45, -0.7) * r, v(0.2, 0.85, -1.15) * r, v(-0.2, 0.85, -1.15) * r, yellow);
    m.quad(v(-0.2, 0.85, -1.15) * r, v(0.2, 0.85, -1.15) * r, v(0.3, 0.45, -0.7) * r, v(-0.3, 0.45, -0.7) * r, yellow);
    for x in [-0.2, 0.2] {
        m.sphere(v(x * r, 1.04 * r, 0.82 * r), Vec3::splat(0.07 * r), (4, 6), |_, _| DARK);
    }
}

// ------------------------------------------------------------------------ Signs

/// A card with the par of every hole. The player hasn't filled in anything yet.
fn scorecard(m: &mut Shape) {
    let (w, h) = (9.4, 5.6);
    let tilt = Transform::from_xyz(0.0, 0.2, 0.0).with_rotation(Quat::from_rotation_x(-0.16));
    let mut it = Shape::new();
    it.cube(v(0.0, h / 2.0, 0.0), v(w, h, 0.12), WHITE);
    words(&mut it, "PUTT PALACE", v(0.0, h - 0.7, 0.08), 1.1, w - 1.0, NAVY);
    words(&mut it, "PLEASE COUNT HONESTLY", v(0.0, 0.42, 0.08), 0.5, w - 1.0, 0x8A7F92);
    let cell = (w - 0.8) / 10.0;
    for k in 0..=10 {
        it.cube(v(-w / 2.0 + 0.4 + k as f32 * cell, 2.45, 0.07), v(0.04, 3.0, 0.02), NAVY);
    }
    for k in 0..4 {
        it.cube(v(0.0, 0.95 + k as f32, 0.07), v(w - 0.8, 0.04, 0.02), NAVY);
    }
    for (row, name) in [(2, "HOLE"), (1, "PAR"), (0, "YOU")] {
        words(&mut it, name, v(-w / 2.0 + 0.4 + cell / 2.0, 1.45 + row as f32, 0.08), 0.5, cell * 0.85, NAVY);
    }
    for (i, hole) in putt::holes().iter().enumerate() {
        let x = -w / 2.0 + 0.4 + (i as f32 + 1.5) * cell;
        words(&mut it, &(i + 1).to_string(), v(x, 3.45, 0.08), 0.8, cell * 0.8, NAVY);
        words(&mut it, &hole.par.to_string(), v(x, 2.45, 0.08), 0.8, cell * 0.8, 0x4C8F86);
    }
    m.add(&it, tilt);
    pencil(m, v(w / 2.0 + 0.5, 0.35, 2.2), v(-1.0, 0.35, 3.2), 0.34, LEMON);
    for x in [-3.2, 3.2] {
        m.rod(v(x, 0.0, -2.2), v(x, h * 0.75, -0.75), 0.12, 6, TIMBER);
    }
}

// ----------------------------------------------------------------------- Bulbs

/// The sign at a tee is this much further on than the ball.
pub const SIGN: f32 = 9.0;

/// Poles along both sides, and strings of bulbs from one to the next and some across. Those are a shape of their own, as
/// their shadows look like cracks in the felt. Returns what they light.
pub fn strings(m: &mut Shape, air: &mut Shape, hole: &Hole) -> Vec<Lamp> {
    let trim = style(hole).trim[0];
    const HIGH: f32 = 7.4;
    let bulb = |m: &mut Shape, p: Vec3, k: i32| {
        let color = if k % 5 == 2 { [LEMON, trim][(k / 5) as usize % 2] } else { BULB };
        m.glowing().sphere(p - Vec3::Y * 0.14, v(0.14, 0.17, 0.14), (4, 6), |_, _| color).lit();
    };
    let mut lamps = Vec::new();
    let n = ((hole.to - hole.from - 8.0) / 21.0).round().max(2.0) as i32;
    let spots: Vec<[Vec3; 2]> = (0..=n).map(|k| {
        let s = hole.from + 4.0 + (hole.to - hole.from - 8.0) * k as f32 / n as f32;
        let (l, r) = edges(hole, s);
        // Behind the sign at the tee, and not in front of it.
        let sign = (SIGN - 15.0..SIGN + 5.0).contains(&(s - hole.tee.1));
        let out = [-1.0, 1.0].map(|side| if sign && side == tee::side(theme(hole)) { 12.0 } else { 1.7 });
        [at(l - out[0], HIGH, s), at(r + out[1], HIGH, s)]
    }).collect();
    for (k, pair) in spots.iter().enumerate() {
        for (side, &p) in pair.iter().enumerate() {
            m.rod(p.with_y(LAWN - 0.1), p, 0.13, 7, WHITE);
            m.rod(p.with_y(LAWN - 0.1), p.with_y(0.9), 0.2, 7, style(hole).trim[0]);
            white_ball(m, p + Vec3::Y * 0.2, 0.3);
            if let Some(next) = spots.get(k + 1) {
                hang(air, p, next[side], 1.1, 0.02, 1.5, &bulb);
            }
            // Poles stand outside, and their light falls inside.
            let edge = edges(hole, -p.z);
            let inside = if side == 0 { edge.0 + 1.3 } else { edge.1 - 1.3 };
            lamps.push(Lamp { place: p.with_x(inside), color: 0xFFC777, wide: 0.0, reach: 9.5 });
        }
        // Not where something stands in the way.
        let s = -pair[0].z;
        let clear = door(hole).is_none_or(|d| (d.0 - s).abs() > 9.0)
            && !hole.roofs.iter().any(|r| (r.area.s.0 - 2.0..r.area.s.1 + 2.0).contains(&s));
        if k % 2 == 1 && pair[0].distance(pair[1]) < 32.0 && clear {
            hang(air, pair[0], pair[1], 1.3, 0.02, 1.4, &bulb);
        }
    }
    lamps.truncate(crate::art::LAMPS);
    lamps
}

// ------------------------------------------------------------------- Every hole

/// Where the sign of a hole stands.
pub fn sign_at(hole: &Hole) -> Transform {
    let (left, right) = edges(hole, hole.tee.1);
    let side = tee::side(theme(hole));
    stand(if side < 0.0 { left - 5.6 } else { right + 5.6 }, LAWN, hole.tee.1 + SIGN, -side * 0.34)
}

/// Everything about a hole that isn't felt or wall. Returns the lamps over it.
pub fn dress(m: &mut Shape, i: usize, hole: &Hole) -> Vec<Lamp> {
    let style = style(hole);
    tee_box(m, hole);
    warnings(m, hole);
    let lamps = strings(m, &mut Shape::new(), hole);
    let (left, right) = edges(hole, hole.tee.1);
    let side = tee::side(theme(hole));
    let mut sign = Shape::new();
    tee::sign(&mut sign, i, hole);
    m.add(&sign, sign_at(hole));
    let mut it = Shape::new();
    if i % 2 == 0 { ball_on_tee(&mut it, 1.5, style.trim[0]) } else { putter(&mut it, 9.5, style.trim[0]) }
    // Beside the course also where that gets wider.
    // On the other side of the sign, and not before the card at the first tee.
    let x = if side < 0.0 { right + 4.8 } else { left - 4.8 };
    let far = if i == 0 { 42.0 } else { 12.0 };
    let spot = (0..12).map(|k| hole.tee.1 + far - k as f32).find(|s| clear(hole, x, *s, 3.0));
    m.add(&it, stand(x, LAWN, spot.unwrap_or(hole.tee.1), 0.5));
    // A path to the next one.
    if let Some(next) = putt::holes().get(i + 1) {
        let x = hole.cup.0.clamp(hole.across.0 + 6.0, hole.across.1 - 6.0);
        for k in 0..12 {
            let t = (k as f32 + 0.5) / 12.0;
            let (x, s) = (x + (next.tee.0 - x) * t * t * (3.0 - 2.0 * t), hole.to + 2.0 + (next.from - hole.to - 4.0) * t);
            let turn = Quat::from_rotation_y((rand(k, i as i32) - 0.5) * 0.2);
            let mut slab = Shape::new();
            slab.block((0.0, 0.07), (2.3, -1.25, 1.25), (2.2, -1.15, 1.15), if k % 2 == 0 { 0xE9D9BC } else { 0xDFCBA9 });
            m.add(&slab, Transform::from_translation(at(x, LAWN, s)).with_rotation(turn));
        }
    }
    if i == 0 {
        first(m, hole);
    }
    for of in stands(hole) {
        steps(m, &of);
    }
    match theme(hole) {
        Theme::Plain => {}
        Theme::Bank => bank(m, hole),
        Theme::Mill => windmill(m, hole),
        Theme::Gap => gap(m, hole),
        Theme::Tunnel => tunnel(m, hole),
        Theme::Volcano => volcano(m, hole),
        Theme::Casino => plank(m, hole),
        Theme::Bath => drain(m, hole),
        Theme::Castle => castle(m, hole),
    }
    lamps
}

/// A white frame around where everybody starts, and a spot under the ball.
fn tee_box(m: &mut Shape, hole: &Hole) {
    let low = hole.places.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
    let high = hole.places.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
    let (x, s) = ((low.0 - 1.9, high.0 + 1.9), (low.1 - 3.2, high.1 + 3.2));
    for (x, s) in [
        ((x.0, x.1), (s.1 - 0.16, s.1)), ((x.0, x.1), (s.0, s.0 + 0.16)),
        ((x.0, x.0 + 0.16), s), ((x.1 - 0.16, x.1), s),
    ] {
        mark(m, hole, x, s, 0.06, WHITE);
    }
    // The balls lie side by side on this line, however many there are.
    mark(m, hole, (x.0 + 0.5, x.1 - 0.5), (hole.tee.1 - 0.08, hole.tee.1 + 0.08), 0.06, WHITE);
    // This way.
    for k in 0..3 {
        let s = hole.tee.1 + 3.4 + k as f32 * 1.7;
        for side in [-1.0, 1.0] {
            let p = |x: f32, s: f32| (hole.tee.0 + x * side, s);
            lay(m, hole, [p(0.0, s + 0.75), p(0.95, s), p(0.95, s + 0.4), p(0.0, s + 1.15)], 0.06, WHITE);
        }
    }
}

/// Paint on the felt wherever something moves over it.
fn warnings(m: &mut Shape, hole: &Hole) {
    let mut done: Vec<f32> = Vec::new();
    for mover in &hole.movers {
        match mover.motion {
            Motion::Sweep { hub, arm } => {
                let far = arm + mover.half.s;
                ring(m, hole, (hub.x, hub.s), (far, far + 0.35), 0.02, 56, |k| Some(if k % 4 < 2 { LEMON } else { NAVY }));
                ring(m, hole, (hub.x, hub.s), (0.0, 0.9), 0.02, 18, |_| Some(NAVY));
            }
            Motion::Mill { hub, .. } if !done.contains(&hub.s) => {
                done.push(hub.s);
                stripes(m, hole, hub.s, door(hole).map_or(4.0, |d| d.1), mover.half.s + 0.25);
            }
            Motion::Lift { at, .. } => stripes(m, hole, at.s, mover.half.x, mover.half.s + 0.3),
            _ => {}
        }
    }
}

/// Slanted stripes straight across, where one had better not stop.
fn stripes(m: &mut Shape, hole: &Hole, s: f32, half: f32, deep: f32) {
    let n = (half * 2.0 / 0.8) as i32;
    let step = half * 2.0 / n as f32;
    for k in 0..n {
        let x = -half + k as f32 * step;
        let slant = |x: f32| x.clamp(-half, half);
        let color = if k % 2 == 0 { LEMON } else { NAVY };
        lay(m, hole, [(x, s - deep), (x + step, s - deep), (slant(x + step + 0.5), s + deep), (slant(x + 0.5), s + deep)], 0.03, color);
    }
}

/// Whether a place on the lawn is this far from the course, whichever way that bends.
pub fn clear(hole: &Hole, x: f32, s: f32, room: f32) -> bool {
    !hole.inside(x, s) && hole.walls[..hole.outline].iter().all(|w| ground::distance(w, (x, s)) > room)
}

/// Three steps to stand on, for `audience`. The front is +z.
#[derive(Clone, Copy)]
struct Stands {
    home: Transform,
    half: f32,
    color: Rgb,
    seed: u32,
}

/// Those around a hole.
fn stands(hole: &Hole) -> Vec<Stands> {
    let of = |home, half, color, seed| Stands { home, half, color, seed };
    let mut all = Vec::new();
    if std::ptr::eq(hole, &putt::holes()[0]) {
        all.push(of(stand(hole.cup.0, LAWN, hole.to + 3.2, 0.0), 7.0, TANGERINE, 3));
    }
    match (theme(hole), hole.pits.first()) {
        (Theme::Gap, Some(pit)) => {
            all.push(of(stand(edges(hole, pit.s.1).0 - 5.0, LAWN, (pit.s.0 + pit.s.1) / 2.0, FRAC_PI_2), 8.0, LEMON, 21));
        }
        (Theme::Castle, _) => {
            all.push(of(stand(hole.across.0 - 4.5, LAWN, hole.cup.1 - 4.0, FRAC_PI_2), 8.0, LILAC, 9));
            all.push(of(stand(hole.across.1 + 4.5, LAWN, hole.cup.1 - 4.0, -FRAC_PI_2), 8.0, AQUA, 11));
        }
        (Theme::Plain, _) => {}
        // A small one behind the cup, beside the path and whatever else is there.
        (theme, _) => {
            let x = match theme {
                Theme::Bank => 6.5,
                Theme::Volcano => 16.0,
                Theme::Bath => 12.0,
                _ => -6.0,
            };
            all.push(of(stand(hole.cup.0 + x, LAWN, hole.to + 3.2, 0.0), 3.6, style(hole).trim[0], 40 + theme as u32));
        }
    }
    all
}

fn steps(m: &mut Shape, of: &Stands) {
    let (half, color) = (of.half, of.color);
    let mut it = Shape::new();
    for k in 0..3 {
        let (y, z) = (0.55 * (k + 1) as f32, -1.3 * k as f32);
        it.cube(v(0.0, y / 2.0, z), v(half * 2.0, y, 1.3), if k % 2 == 0 { color } else { WHITE });
        it.cube(v(0.0, y + 0.03, z), v(half * 2.0 + 0.1, 0.08, 1.34), CREAM);
    }
    it.cube(v(0.0, 2.6, -3.4), v(half * 2.0, 1.1, 0.1), color);
    m.add(&it, of.home);
}

/// Everybody on the stands, one list for each.
pub fn crowd() -> Vec<Vec<Seat>> {
    putt::holes().iter().flat_map(audience).collect()
}

/// People who all came for the golf, for each of the stands of a hole.
fn audience(hole: &Hole) -> Vec<Vec<Seat>> {
    let seats = |of: Stands| {
        let n = (of.half * 1.1) as usize;
        let taken = (0..n * 3).filter(|k| rand(of.seed as i32, *k as i32) > 0.25);
        taken.enumerate().map(|(i, k)| {
            let row = (k / n) as f32;
            let foot = v(((k % n) as f32 + 0.5) / n as f32 * of.half * 2.0 - of.half, 0.55 * (row + 1.0) + 0.07, -1.3 * row);
            // They look towards -z by themselves.
            let turn = Quat::from_rotation_y(PI + (rand(of.seed as i32, i as i32) - 0.5) * 0.7);
            let who = Character::random(of.seed * 31 + i as u32 * 17 + 5);
            let holds = match (rand(of.seed as i32 * 7 + i as i32, 72) * 20.0) as u8 {
                0..3 => Holds::Cup,
                3..5 => Holds::Fan,
                5..8 => Holds::Phone,
                _ => Holds::Nothing,
            };
            Seat::new(who, of.home * Transform::from_translation(foot).with_rotation(turn), Way::Any).with(holds)
        }).collect()
    };
    stands(hole).into_iter().map(seats).collect()
}

// --------------------------------------------------------------------- One by one

/// 1. The shed with the carts, the card, and somebody to watch the first stroke.
fn first(m: &mut Shape, hole: &Hole) {
    let (_, right) = edges(hole, hole.tee.1);
    m.add(&shed(), stand(right + 14.5, LAWN, hole.tee.1 - 9.0, -FRAC_PI_2));
    // The lamps for the start hang from a pencil beside the hole, so that nothing is in front of the name.
    let start = start().translation;
    let c = start + crate::scene::lamp_at(1).with_z(0.0);
    pencil(m, v(c.x, LAWN - 0.2, start.z - 0.4), v(c.x, c.y + 3.2, start.z - 0.4), 0.34, LEMON);
    m.cube(c, v(5.9, 2.0, 0.2), WHITE).cube(c + Vec3::Z * 0.01, v(5.6, 1.7, 0.2), NAVY);
    for k in 0..3 {
        m.disc(start + crate::scene::lamp_at(k), 0.62, 0x3B3156);
    }
    let mut card = Shape::new();
    scorecard(&mut card);
    m.add(&card, stand(right + 14.0, LAWN, hole.tee.1 + 26.0, -0.5));
    let mut name = Shape::new();
    hill_letters(&mut name);
    m.add(&name, stand(hole.cup.0, LAWN, hole.to + 15.0, 0.0));
}

/// Where the carts sleep: a roof on posts, with a plug for each. The front is +z.
fn shed() -> Shape {
    let mut m = Shape::new();
    let half = 9.0;
    m.cube(v(0.0, 0.05, 0.0), v(half * 2.0 + 1.0, 0.1, 6.6), 0xD9C7A8);
    m.cube(v(0.0, 1.7, -2.9), v(half * 2.0, 3.4, 0.16), CREAM);
    for k in 0..(half * 2.0 / 1.2) as i32 {
        m.cube(v(-half + 0.6 + k as f32 * 1.2, 1.7, -2.8), v(0.08, 3.4, 0.06), 0xE6D3B0);
    }
    for k in 0..5 {
        let x = -half + k as f32 * half / 2.0;
        m.cube(v(x, 1.7, 2.6), v(0.22, 3.4, 0.22), WHITE);
        m.cube(v(x, 1.7, -2.6), v(0.22, 3.4, 0.22), WHITE);
    }
    // A striped roof.
    for k in 0..15 {
        let (a, b) = (-half - 0.6 + k as f32 * 1.28, -half - 0.6 + (k + 1) as f32 * 1.28);
        let color = if k % 2 == 0 { AQUA } else { WHITE };
        for (z, ridge) in [(3.5, 1.0), (-3.5, -1.0)] {
            face(&mut m, [v(a, 3.35, z), v(b, 3.35, z), v(b, 4.9, 0.0), v(a, 4.9, 0.0)], v(0.0, 1.0, ridge), color);
            face(&mut m, [v(a, 3.33, z), v(b, 3.33, z), v(b, 4.88, 0.0), v(a, 4.88, 0.0)], v(0.0, -1.0, -ridge), CREAM);
            face(&mut m, [v(a, 2.95, z), v(b, 2.95, z), v(b, 3.35, z), v(a, 3.35, z)], v(0.0, 0.0, ridge), color);
        }
    }
    let c = v(0.0, 5.4, 1.3);
    signs::board(&mut m, c, (10.6, 1.9), Corner::Step(0.5), (0.2, 0.14), LEMON, NAVY);
    signs::bulbs(&mut m, c + Vec3::Z * 0.02, (9.4, 1.76), 0.6, 0.08, &[BULB]);
    signs::shaded(&mut m, Face::Block, "CART PARK", c + v(0.0, 0.0, 0.03), 1.9, 8.6, (LEMON, TANGERINE));
    for k in 0..4 {
        let x = -half + (k as f32 + 0.5) * half / 2.0;
        // One is out.
        if k != 2 {
            let kind = sim::Kind::Own(sim::CarKind::GolfCart);
            let mut cart = rides::shape(kind, k as u32);
            cart.add(&shade::shape(kind, default()), Transform::IDENTITY);
            m.add(&cart, Transform::from_xyz(x + 0.2, 0.1, -0.2).with_rotation(Quat::from_rotation_y(PI)));
        }
        charger(&mut m, v(x - 1.55, 0.1, 1.9), k != 2);
    }
    m
}

/// A post with a plug and a lamp that says whether there is anything on it.
fn charger(m: &mut Shape, p: Vec3, busy: bool) {
    m.cube(p + v(0.0, 0.62, 0.0), v(0.34, 1.24, 0.28), WHITE);
    m.cube(p + v(0.0, 1.0, 0.15), v(0.24, 0.3, 0.03), NAVY);
    m.glowing().cube(p + v(0.0, 1.31, 0.0), v(0.36, 0.13, 0.3), if busy { LEMON } else { 0x6FE08A }).lit();
    let end = p + v(0.95, 0.72, -0.9);
    let start = p + v(0.17, 0.72, 0.0);
    let point = |t: f32| start.lerp(end, t) - Vec3::Y * 1.9 * t * (1.0 - t);
    for k in 0..if busy { 7 } else { 0 } {
        m.rod(point(k as f32 / 7.0), point((k + 1) as f32 / 7.0), 0.035, 4, DARK);
    }
}

/// The name of the place in letters as high as a house, straight ahead and above everything.
fn hill_letters(m: &mut Shape) {
    let (base, high) = (12.8, 10.5);
    let mut name = Shape::new();
    let wide = blocks(&mut name, Face::Block, "PUTT PALACE", high, v(-0.3, -0.35, -1.4), (TANGERINE, NAVY));
    // On its beam: capitals begin that far below the middle of their line.
    m.add(&name, Transform::from_xyz(0.0, base - 0.2 + high * 0.225, 0.0));
    let half = wide / 2.0;
    m.cube(v(0.0, base - 0.5, -0.7), v(wide + 2.0, 0.6, 1.8), WHITE);
    m.cube(v(0.0, base - 0.5, 0.22), v(wide + 2.0, 0.24, 0.06), TANGERINE);
    m.glowing();
    let n = (wide / 1.6) as i32;
    for k in 0..=n {
        m.sphere(v(-half + k as f32 / n as f32 * wide, base - 0.1, 0.1), Vec3::splat(0.24), (4, 6), |_, _| BULB);
    }
    m.lit();
    // Legs with braces between them.
    let legs = 6;
    let x = |k: i32| -half + (k as f32 + 0.5) / legs as f32 * wide;
    for k in 0..legs {
        for z in [0.0, -1.4] {
            m.rod(v(x(k), -0.4, z), v(x(k), base - 0.6, z), 0.18, 6, WHITE);
        }
        if k + 1 < legs {
            m.rod(v(x(k), 0.0, -0.7), v(x(k + 1), base - 0.8, -0.7), 0.1, 5, SKY_BLUE);
            m.rod(v(x(k + 1), 0.0, -0.7), v(x(k), base - 0.8, -0.7), 0.1, 5, SKY_BLUE);
        }
    }
}

/// 2. A bank, naturally, in the corner that the ball has to bounce off.
fn bank(m: &mut Shape, hole: &Hole) {
    let mut it = Shape::new();
    it.cube(v(0.0, 0.4, 0.0), v(15.0, 0.8, 8.0), 0xD9CBB4);
    it.cube(v(0.0, 3.6, -1.0), v(12.6, 5.6, 5.4), CREAM);
    for k in 0..6 {
        let x = -5.6 + k as f32 * 2.24;
        it.lathe(v(x, 0.8, 2.6), &[(0.62, 0.0), (0.62, 0.3), (0.44, 0.45), (0.38, 5.0), (0.62, 5.3), (0.62, 5.6)], 10, |_| WHITE);
    }
    it.cube(v(0.0, 6.8, 0.0), v(14.4, 0.8, 7.4), 0xEAD9BC);
    for (z, out) in [(3.7, 1.0), (-3.7, -1.0)] {
        let (a, b, c) = (v(-7.2, 7.2, z), v(7.2, 7.2, z), v(0.0, 10.2, z));
        if out > 0.0 { it.tri(a, b, c, WHITE) } else { it.tri(b, a, c, WHITE) };
    }
    for side in [-1.0, 1.0] {
        let (a, b) = (v(side * 7.4, 7.2, 3.8), v(side * 7.4, 7.2, -3.8));
        face(&mut it, [a, b, v(0.0, 10.4, -3.8), v(0.0, 10.4, 3.8)], v(side, 1.0, 0.0), 0x3F94C8);
    }
    words(&mut it, "FIRST BANK SHOT", v(0.0, 6.8, 3.76), 0.86, 12.6, NAVY);
    it.disc(v(0.0, 8.4, 3.76), 0.95, LEMON);
    words(&mut it, "$", v(0.0, 8.4, 3.8), 1.6, 1.6, NAVY);
    it.cube(v(0.0, 2.4, 1.75), v(2.2, 3.2, 0.1), 0x6B4A3A);
    // What it has earned lies before the door, and the largest is on the roof: see `coin`.
    for (x, z, n) in [(-6.4, 5.4, 7), (-5.2, 6.0, 3), (6.0, 5.6, 5), (4.9, 6.3, 2), (7.2, 4.8, 9)] {
        for k in 0..n {
            it.column(v(x + rand(k, 5) * 0.16, k as f32 * 0.26, z), 0.24, (0.72, 0.72), 14, if k % 2 == 0 { 0xF2BE35 } else { 0xFFD766 });
        }
    }
    m.add(&it, premises(hole));
    // Arrows on the slanted wall: this is the one.
    for w in hole.walls[..hole.outline].iter().filter(|w| (w.a.0 - w.b.0).abs() > 1.0 && (w.a.1 - w.b.1).abs() > 1.0) {
        let (dx, ds) = (w.b.0 - w.a.0, w.b.1 - w.a.1);
        let long = dx.hypot(ds);
        // The side of it that looks into the hole.
        let (nx, ns) = (-ds / long, dx / long);
        let flip = if hole.inside(w.a.0 + dx / 2.0 + nx, w.a.1 + ds / 2.0 + ns) { 1.0 } else { -1.0 };
        let (nx, ns) = (nx * flip * (WALL_HALF + 0.03), ns * flip * (WALL_HALF + 0.03));
        let out = v(nx, 0.0, -ns);
        for k in 0..9 {
            let t = (k as f32 + 0.5) / 9.0;
            let p = |along: f32, y: f32| at(w.a.0 + dx * (t + along / long) + nx, y, w.a.1 + ds * (t + along / long) + ns);
            for (a, b) in [(0.14, 0.48), (0.82, 0.48)] {
                face(m, [p(0.45, a), p(-0.15, b), p(0.25, b), p(0.85, a)], out, NAVY);
            }
        }
    }
}

/// Where the bank stands.
fn premises(hole: &Hole) -> Transform {
    stand(hole.across.0 + 6.0, LAWN, hole.to + 13.0, 0.12).with_scale(Vec3::splat(1.45))
}

/// Where the coin on its roof is, and the corner that the ball bounces off.
pub fn vault(hole: &Hole) -> (Transform, Vec3) {
    let slanted = hole.walls[..hole.outline].iter().find(|w| (w.a.0 - w.b.0).abs() > 1.0 && (w.a.1 - w.b.1).abs() > 1.0);
    let corner = slanted.map_or(hole.cup, |w| ((w.a.0 + w.b.0) / 2.0, (w.a.1 + w.b.1) / 2.0));
    (premises(hole) * Transform::from_xyz(0.0, 12.6, 0.0), at(corner.0, 0.0, corner.1))
}

pub fn coin() -> Shape {
    let mut coin = Shape::new();
    coin.rod(v(0.0, 0.0, -0.3), v(0.0, 0.0, 0.3), 2.5, 24, 0xF2BE35);
    for (z, turn) in [(0.31, 0.0), (-0.31, PI)] {
        coin.ring(v(0.0, 0.0, z), 2.1, 0.16, 0xFFDF7A);
        let mut mark = Shape::new();
        words(&mut mark, "$", Vec3::ZERO, 3.8, 3.4, 0xB9821C);
        coin.add(&mark, Transform::from_xyz(0.0, 0.0, z * 1.07).with_rotation(Quat::from_rotation_y(turn)));
    }
    coin
}

/// 3. The mill: a front with a door, and the tower on top of it.
fn windmill(m: &mut Shape, hole: &Hole) {
    let Some((s, half, high)) = door(hole) else { return };
    let style = style(hole);
    let (left, right) = edges(hole, s);
    let brown = 0x7A4E3A;
    m.cube(at(0.0, (LINTEL + high) / 2.0, s), v(half * 2.0, high - LINTEL, WALL_HALF * 2.0), style.house);
    for front in [1.0, -1.0] {
        // Flat things on the plaster, towards the tee or away from it.
        let z = |layer: i32| -s + front * (WALL_HALF + 0.04 + 0.03 * layer as f32);
        let out = Vec3::Z * front;
        // What overlaps lies in layers: bricks, beams, windows, their panes, and the frame of the door.
        let mut board = |layer: i32, a: Vec2, b: Vec2, wide: f32, color: Rgb| {
            let side = (b - a).perp().normalize_or(Vec2::X) * wide / 2.0;
            let p = |q: Vec2| q.extend(z(layer));
            face(m, [p(a - side), p(b - side), p(b + side), p(a + side)], out, color);
        };
        let q = Vec2::new;
        for y in [4.2, 7.9, high - 0.2] {
            board(1, q(left, y), q(-half, y), 0.34, brown);
            board(1, q(half, y), q(right, y), 0.34, brown);
        }
        board(1, q(-half, high - 0.2), q(half, high - 0.2), 0.34, brown);
        for x in [left + 0.2, (left - half) / 2.0, (right + half) / 2.0, right - 0.2] {
            board(1, q(x, 4.2), q(x, high), 0.34, brown);
        }
        for (a, b) in [(left, (left - half) / 2.0), (right, (right + half) / 2.0)] {
            board(1, q(a, 8.0), q(b, high - 0.4), 0.26, brown);
        }
        // Bricks at the bottom.
        for row in 0..5 {
            for (a, b) in [(left, -half), (half, right)] {
                let n = 4;
                for k in 0..n {
                    let w = (b - a) / n as f32;
                    let x = a + (k as f32 + 0.5) * w;
                    let y = 0.35 + row as f32 * 0.72;
                    let color = any(&[0xC98A66, 0xBF7D5C, 0xD39A74], rand(row * 7 + k, front as i32 + 5));
                    board(0, q(x - w / 2.0 + 0.05, y), q(x + w / 2.0 - 0.05, y), 0.64, color);
                }
            }
        }
        // The frame of the door.
        for side in [-1.0, 1.0] {
            board(4, q(side * (half + 0.25), 0.0), q(side * (half + 0.25), LINTEL + 0.4), 0.5, WHITE);
        }
        board(4, q(-half - 0.5, LINTEL + 0.3), q(half + 0.5, LINTEL + 0.3), 0.6, WHITE);
        // Windows with the lights on.
        for x in [(left - half) / 2.0 + 1.3, (right + half) / 2.0 - 1.3, (left - half) / 2.0 - 1.3, (right + half) / 2.0 + 1.3] {
            board(2, q(x, 5.1), q(x, 7.1), 1.5, WHITE);
            for side in [-1.0, 1.0] {
                board(2, q(x + side * 0.95, 5.1), q(x + side * 0.95, 7.1), 0.4, SKY_BLUE);
            }
        }
    }
    for front in [1.0, -1.0] {
        let z = -s + front * (WALL_HALF + 0.13);
        m.glowing();
        for x in [(left - half) / 2.0 + 1.3, (right + half) / 2.0 - 1.3, (left - half) / 2.0 - 1.3, (right + half) / 2.0 + 1.3] {
            for (dx, dy) in [(-0.33, 5.6), (0.33, 5.6), (-0.33, 6.55), (0.33, 6.55)] {
                face(m, [v(x + dx - 0.27, dy - 0.4, z), v(x + dx + 0.27, dy - 0.4, z), v(x + dx + 0.27, dy + 0.4, z), v(x + dx - 0.27, dy + 0.4, z)], Vec3::Z * front, 0xFFD98C);
            }
        }
        m.lit();
    }
    // The tower stands behind the front, on beams.
    let r = 4.7;
    let base = at(0.0, high - 0.6, s + WALL_HALF + r);
    for x in [-3.2, 3.2] {
        m.cube(base + v(x, 0.1, 0.0), v(0.5, 0.6, r * 2.2), brown);
        m.rod(base + v(x, 0.0, r * 0.4), base + v(x, -3.4, r - 0.1), 0.2, 6, brown);
    }
    m.lathe(base, &[(r, 0.3), (r * 1.06, 0.7), (r * 0.92, 0.7), (r * 0.72, 6.4), (r * 0.86, 6.6), (r * 0.86, 7.0)], 12, |k| if k == 0 || k >= 4 { WHITE } else { style.house });
    m.lathe(base, &[(r * 0.84, 7.0), (r * 0.74, 8.6), (r * 0.42, 9.9), (0.0, 10.5)], 12, |_| 0x3F94C8);
    m.rod(base + Vec3::Y * 10.3, base + Vec3::Y * 12.0, 0.1, 5, LEMON);
    white_ball(m, base + Vec3::Y * 12.1, 0.42);
    // The hub.
    if let Some(Motion::Mill { hub, .. }) = hole.movers.first().map(|m| m.motion) {
        let hub = at(hub.x, hub.y, hub.s);
        m.rod(hub.with_z(-s), hub + Vec3::Z * 0.45, 0.5, 12, TIMBER);
        m.rod(hub + Vec3::Z * 0.3, hub + Vec3::Z * 0.75, 0.85, 12, LEMON);
        m.sphere(hub + Vec3::Z * 0.75, v(0.5, 0.5, 0.3), (6, 10), |_, _| WHITE);
    }
    // Tulips and cheese.
    for side in [-1.0, 1.0] {
        for k in 0..36 {
            let (_, r) = edges(hole, s + 14.0);
            let x = side * (r + 3.4 + (k % 4) as f32 * 0.8);
            let p = at(x, LAWN, s + 14.0 + (k / 4) as f32 * 1.1);
            m.rod(p, p + Vec3::Y * 0.8, 0.04, 4, 0x4C8A50);
            let color = [LEMON, TANGERINE, WHITE, LILAC][(k / 4) as usize % 4];
            m.lathe(p + Vec3::Y * 0.75, &[(0.05, 0.0), (0.24, 0.16), (0.2, 0.5), (0.0, 0.36)], 6, |_| color);
        }
    }
    let (_, r) = edges(hole, hole.to - 10.0);
    let mut cheese = Shape::new();
    cheese.lathe(Vec3::ZERO, &[(0.0, 0.0), (1.9, 0.0), (2.2, 0.35), (2.2, 1.2), (1.9, 1.55), (0.0, 1.55)], 18, |_| 0xF2BE35);
    words(&mut cheese, "GOUDA PUTT", v(0.0, 0.8, 2.22), 0.7, 2.6, NAVY);
    m.add(&cheese, stand(r + 5.5, LAWN, hole.to - 12.0, -0.8));
}

/// An arch of stars and bulbs over the whole course where it stops, like in a stunt show. `lane` is where the ramp ends
/// and the way round it begins.
fn hoop(m: &mut Shape, (left, right): (f32, f32), lane: f32, s: f32) {
    let (x, r, base) = ((left + right) / 2.0, (right - left) / 2.0 + 1.1, 3.0);
    let p = |k: i32, r: f32, z: f32| {
        let a = k as f32 / 28.0 * PI;
        v(x + a.cos() * r, base + a.sin() * r * 1.05, -s + z)
    };
    let wide = 2.1;
    for k in 0..28 {
        let color = [LEMON, NAVY][k as usize / 2 % 2];
        for (z, out) in [(0.5, Vec3::Z), (-0.5, Vec3::NEG_Z)] {
            face(m, [p(k, r, z), p(k + 1, r, z), p(k + 1, r + wide, z), p(k, r + wide, z)], out, color);
        }
        let middle = p(k, 0.0, 0.0).with_y(base);
        for (r, sign) in [(r + wide, 1.0), (r, -1.0)] {
            let out = (p(k, r, 0.0) - middle).with_z(0.0) * sign;
            face(m, [p(k, r, 0.5), p(k + 1, r, 0.5), p(k + 1, r, -0.5), p(k, r, -0.5)], out, WHITE);
        }
        m.glowing();
        for z in [0.55, -0.55] {
            m.sphere(p(k, r + 0.3, z), Vec3::splat(0.24), (4, 6), |_, _| BULB);
            m.sphere(p(k, r + wide - 0.3, z), Vec3::splat(0.24), (4, 6), |_, _| BULB);
        }
        m.lit();
    }
    for side in [-1.0, 1.0] {
        m.cube(v(x + side * (r + wide / 2.0), base / 2.0 - 0.2, -s), v(wide, base + 0.4, 1.0), NAVY);
    }
    let y = base + (r + wide / 2.0) * 1.05;
    m.cube(v(x, y, -s + 0.6), v(17.4, 4.4, 0.4), LEMON).cube(v(x, y, -s + 0.64), v(16.8, 3.8, 0.4), NAVY);
    words(m, "MIND THE GAP", v(x, y, -s + 0.86), 3.0, 15.6, LEMON);
    for side in [-1.0, 1.0] {
        star(m, v(x + side * 10.6, y - 1.4, -s + 0.88), 2.2, LEMON);
    }
    // Who goes where. High enough for a bus that jumps.
    let y = 10.6;
    for (a, b, text, color, ink) in [(left, lane, "BRAVE", TANGERINE, WHITE), (lane, right, "SENSIBLE", WHITE, NAVY)] {
        let (c, w) = ((a + b) / 2.0, b - a - 1.0);
        m.cube(v(c, y, -s), v(w, 1.9, 0.24), NAVY).cube(v(c, y, -s + 0.02), v(w - 0.3, 1.6, 0.26), color);
        words(m, text, v(c, y, -s + 0.17), 1.2, w - 0.8, ink);
        for side in [-0.4, 0.4] {
            m.rod(v(c + side * w, y + 0.9, -s), v(c + side * w, y + 3.6, -s), 0.05, 4, DARK);
        }
    }
}

fn star(m: &mut Shape, at: Vec3, r: f32, color: Rgb) {
    let p = |k: i32| {
        let (sin, cos) = (k as f32 / 10.0 * TAU).sin_cos();
        at + v(sin, cos, 0.0) * if k % 2 == 0 { r } else { r * 0.45 }
    };
    m.glowing();
    for k in 0..10 {
        m.tri(at, p(k + 1), p(k), color);
    }
    m.lit();
}

/// A one-armed bandit as high as a house. It came up with three things that belong on a golf course.
fn bandit(m: &mut Shape) {
    m.block((0.0, 1.2), (5.2, -2.6, 2.6), (5.0, -2.4, 2.4), NAVY);
    m.block((1.2, 11.5), (4.6, -2.0, 2.0), (4.6, -2.0, 2.0), AQUA);
    for k in 0..12 {
        let p = |k: i32, z: f32| {
            let a = k as f32 / 12.0 * PI;
            v(a.cos() * 4.6, 11.5 + a.sin() * 3.4, z)
        };
        face(m, [v(0.0, 11.5, 2.0), v(0.0, 11.5, 2.0), p(k + 1, 2.0), p(k, 2.0)], Vec3::Z, LEMON);
        face(m, [p(k, -2.0), p(k + 1, -2.0), p(k + 1, 2.0), p(k, 2.0)], p(k, 0.0) - v(0.0, 11.5, 0.0), 0xF2BE35);
        m.glowing().sphere(p(k, 2.1), Vec3::splat(0.26), (4, 6), |_, _| BULB).lit();
    }
    words(m, "LUCKY", v(0.0, 13.1, 2.08), 1.9, 5.0, NAVY);
    // The reels and the lever move: see `slot`.
    m.cube(v(0.0, 7.6, 2.05), v(8.2, 3.4, 0.2), NAVY);
    m.cube(v(0.0, 3.6, 2.2), v(6.4, 1.5, 0.3), NAVY);
    words(m, "DOUBLE OR PUTTING", v(0.0, 3.6, 2.38), 1.0, 5.8, LEMON);
    m.rod(v(4.7, 6.2, 0.0), v(6.0, 6.2, 0.0), 0.3, 8, CHROME);
    // Where the coins come out.
    m.cube(v(0.0, 2.2, 2.9), v(6.0, 0.35, 1.4), CHROME).cube(v(0.0, 2.5, 3.5), v(6.0, 0.6, 0.25), CHROME);
}

/// Where it stands: not behind the flag, which would hide the reels.
pub fn jackpot(hole: &Hole) -> Transform {
    stand(hole.cup.0 + 9.0, LAWN, hole.to + 7.0, 0.0)
}

/// Diamonds along the high walls inside a hole, between two bands.
fn diamonds(m: &mut Shape, hole: &Hole, colors: [Rgb; 2]) {
    for w in hole.walls[hole.outline..].iter().filter(|w| w.height > 2.0) {
        let (dx, ds) = (w.b.0 - w.a.0, w.b.1 - w.a.1);
        let long = dx.hypot(ds);
        let (dx, ds) = (dx / long, ds / long);
        for side in [-1.0, 1.0] {
            let (nx, ns) = (ds * side, -dx * side);
            let out = v(nx, 0.0, -ns);
            let far = WALL_HALF + 0.03;
            // The floor beside it may be a ramp.
            let level = hole.floor(w.a.0 + dx * 0.5 + nx * 0.8, w.a.1 + ds * 0.5 + ns * 0.8).max(0.0);
            let p = |along: f32, y: f32| at(w.a.0 + dx * along + nx * far, level + y, w.a.1 + ds * along + ns * far);
            let top = w.height - level;
            if long < 1.5 || top < 1.6 {
                continue;
            }
            face(m, [p(0.0, top - 0.42), p(long, top - 0.42), p(long, top - 0.12), p(0.0, top - 0.12)], out, colors[0]);
            let n = (long / 3.2).round().max(1.0);
            let (half, middle) = ((top * 0.30).min(1.1), top * 0.46);
            for k in 0..n as i32 {
                let c = (k as f32 + 0.5) / n * long;
                face(m, [p(c - half * 0.72, middle), p(c, middle - half), p(c + half * 0.72, middle), p(c, middle + half)], out, colors[k as usize % 2]);
            }
        }
    }
}

/// 4. A pond, and somewhere to sit beside it.
fn gap(m: &mut Shape, hole: &Hole) {
    let Some(pit) = hole.pits.first() else { return };
    diamonds(m, hole, [LEMON, WHITE]);
    let inner = hole.walls[hole.outline..].iter().map(|w| w.a.0.min(w.b.0)).fold(f32::MAX, f32::min);
    let (left, right) = edges(hole, pit.s.0);
    hoop(m, (left, right), inner.min(right), pit.s.0 + 1.0);
    // Up the ramp in stripes, and at its end there is no doubt.
    let low = hole.rises.iter().filter_map(|r| match r {
        putt::Rise::Slab { area, .. } => Some(area.s.0),
        _ => None,
    }).fold(pit.s.0 - 12.0, f32::min);
    m.surface(Surface::Felt);
    let mut s = low + 0.8;
    while s < pit.s.0 - 2.4 {
        let c = (left + inner) / 2.0;
        for side in [-1.0, 1.0] {
            let p = |x: f32, s: f32| (c + side * x, s);
            lay(m, hole, [p(0.0, s + 1.2), p(4.6, s), p(4.6, s + 1.0), p(0.0, s + 2.2)], 0.03, LEMON);
        }
        s += 2.6;
    }
    m.lit();
    for (x, y) in lips(hole) {
        m.lathe(at(x, y, pit.s.0 - 0.6), &[(0.3, 0.0), (0.75, 0.9), (0.6, 0.9), (0.0, 0.6)], 9, |k| if k < 1 { NAVY } else { 0xFFC94A });
    }
    let mut sign = Shape::new();
    warning(&mut sign, "MIND", "THE GAP");
    m.add(&sign, stand(right + 2.6, LAWN, pit.s.0 - 13.0, -0.45));
    // Next to the stand.
    for k in 0..3 {
        let mut it = Shape::new();
        table(&mut it, any(&BRIGHT, rand(k, 33)));
        m.add(&it, stand(left - 5.0 - (k % 2) as f32 * 3.0, LAWN, (pit.s.0 + pit.s.1) / 2.0 + 11.0 + k as f32 * 4.0, k as f32));
    }
    // Lily pads.
    for k in 0..9 {
        let (x, s) = (pit.x.0 + 1.0 + rand(k, 4) * (pit.x.1 - pit.x.0 - 2.0), pit.s.0 + 1.2 + rand(k, 5) * (pit.s.1 - pit.s.0 - 2.4));
        m.column(at(x, WATER + 0.02, s), 0.05, (0.5 + rand(k, 6) * 0.4, 0.5), 9, 0x4FA058);
    }
}

/// Where flames stand beside the end of the ramp: on top of the walls. Across, and how high.
pub fn lips(hole: &Hole) -> Vec<(f32, f32)> {
    let Some(pit) = hole.pits.first() else { return Vec::new() };
    let s = pit.s.0 - 0.6;
    let mut spots = vec![(edges(hole, s).0 - 1.6, LAWN + 1.6)];
    let inner = hole.walls[hole.outline..].iter().filter(|w| w.a.1.min(w.b.1) < s && w.a.1.max(w.b.1) > s);
    spots.extend(inner.map(|w| (w.a.0, w.height)));
    spots
}

/// A yellow diamond with two lines on it.
fn warning(m: &mut Shape, a: &str, b: &str) {
    m.rod(Vec3::ZERO, v(0.0, 3.0, 0.0), 0.1, 6, WHITE);
    let mut it = Shape::new();
    it.cube(Vec3::ZERO, v(3.1, 3.1, 0.12), NAVY);
    it.cube(v(0.0, 0.0, 0.02), v(2.86, 2.86, 0.12), LEMON);
    m.add(&it, Transform::from_xyz(0.0, 4.2, 0.0).with_rotation(Quat::from_rotation_z(PI / 4.0)));
    words(m, a, v(0.0, 4.65, 0.1), 0.86, 2.7, NAVY);
    words(m, b, v(0.0, 3.85, 0.1), 0.86, 3.0, NAVY);
}

/// The middle of one of the two eyes on a tunnel. What looks out of them is in `shows`.
pub fn eye(roof: &Roof, side: f32) -> Vec3 {
    v(side * 2.15, roof.top + 1.15, -roof.area.s.0 - 1.9)
}

/// 5. Somebody lies here with an open mouth, and wears glasses.
fn tunnel(m: &mut Shape, hole: &Hole) {
    let style = style(hole);
    for roof in &hole.roofs {
        let (x, s) = (roof.area.x, roof.area.s);
        let wide = ((x.1 - x.0) / 2.0, (x.0 + x.1) / 2.0);
        // A little over the tops of the walls around it.
        m.block_at(wide.1, (roof.under, roof.top + 0.03), (wide.0, -s.1, -s.0), (wide.0, -s.1, -s.0), style.house);
        // The channel is where no wall ends: between the ones that run along it.
        let runs = |w: &&putt::Wall| w.a.0 == w.b.0 && (w.a.1 - w.b.1).abs() > 10.0;
        let inner: Vec<f32> = hole.walls[hole.outline..].iter().filter(runs).map(|w| w.a.0).collect();
        let near = |sign: f32| inner.iter().copied().filter(|v| v * sign > 0.0).fold(4.0, |a: f32, v| a.min(v.abs()));
        let half = near(1.0).min(near(-1.0)) - WALL_HALF;
        // Lamps in the tunnel, right under its roof.
        m.glowing();
        let mut at_s = s.0 + 5.0;
        while at_s < s.1 {
            for side in [-1.0, 1.0] {
                m.cube(at(side * (half - 0.08), roof.under - 0.2, at_s), v(0.12, 0.16, 1.1), BULB);
            }
            at_s += 5.0;
        }
        m.lit();
        // The face, above its mouth.
        let front = -s.0 + WALL_HALF + 0.04;
        // Wide open: the lips go all round the way in, and the teeth hang over it.
        let arch = |m: &mut Shape, (a, b): (f32, f32), z: f32, color: Rgb| {
            for k in 0..14 {
                let p = |k: i32, r: f32| {
                    let turn = k as f32 / 14.0 * PI;
                    v(turn.cos() * r, roof.under - 0.3 + turn.sin() * r * 0.42, z)
                };
                face(m, [p(k, a), p(k + 1, a), p(k + 1, b), p(k, b)], Vec3::Z, color);
            }
            for side in [-1.0, 1.0] {
                face(m, [v(side * a, 0.0, z), v(side * b, 0.0, z), v(side * b, roof.under - 0.3, z), v(side * a, roof.under - 0.3, z)], Vec3::Z, color);
            }
        };
        arch(m, (half, half + 0.75), front, TANGERINE);
        for k in 0..14 {
            let p = |k: i32, up: f32| {
                let x = half * (1.0 - k as f32 / 7.0);
                v(x, (roof.under - 0.3 + (1.0 - (x / half).powi(2)).max(0.0).sqrt() * half * 0.42 * up).max(roof.under), front + 0.01)
            };
            face(m, [p(k, 0.0), p(k + 1, 0.0), p(k + 1, 1.0), p(k, 1.0)], Vec3::Z, 0x3A2A55);
        }
        let tooth = half * 2.0 / 5.0;
        for k in 1..4 {
            let x = -half + (k as f32 + 0.5) * tooth;
            m.cube(v(x, roof.under + 0.3, front), v(tooth * 0.86, 0.6, 0.16), WHITE);
        }
        for side in [-1.0, 1.0] {
            let c = eye(roof, side);
            m.sphere(c, Vec3::splat(1.75), (10, 16), |_, _| WHITE);
            m.ring(c + v(0.0, 0.0, 1.55), 1.85, 0.17, NAVY);
            m.rod(c + v(side * 1.85, 0.0, 1.5), c + v(side * 2.6, 0.1, -3.2), 0.15, 6, NAVY);
            // Cheeks.
            m.disc(v(side * (half + 1.7), roof.under + 0.2, front), 0.7, 0xF2A58C);
        }
        m.rod(v(-0.35, roof.top + 1.2, -s.0 - 0.35), v(0.35, roof.top + 1.2, -s.0 - 0.35), 0.15, 6, NAVY);
        // A nose, and what grows on top.
        m.blob(v(0.0, roof.top - 0.35, front + 0.25), v(0.75, 0.6, 0.6), 0.0, 3, 0xF2A58C);
        for k in 0..24 {
            let p = at(x.0 + 0.8 + rand(k, 71) * (wide.0 * 2.0 - 1.6), roof.top, s.0 + 6.0 + rand(k, 72) * (s.1 - s.0 - 8.0));
            let mut it = Shape::new();
            if k % 3 == 0 {
                topiary(&mut it, k % 2, 0.55);
            } else {
                flowers(&mut it, 1.3, k + 700);
            }
            m.add(&it, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(rand(k, 73) * TAU)));
        }
        // Along the side that the car takes, and at the other end.
        let mut text = Shape::new();
        words(&mut text, "TUNNEL VISION", Vec3::ZERO, 3.2, 17.0, LEMON);
        words(&mut text, "CARS THIS WAY  >>>", v(0.0, -2.0, 0.0), 1.2, 13.0, WHITE);
        for (x, turn) in [(x.1 + WALL_HALF + 0.04, FRAC_PI_2), (x.0 - WALL_HALF - 0.04, -FRAC_PI_2)] {
            m.add(&text, Transform::from_translation(at(x, 3.2, (s.0 + s.1) / 2.0)).with_rotation(Quat::from_rotation_y(turn)));
        }
        let mut text = Shape::new();
        words(&mut text, "BYE!", Vec3::ZERO, 1.9, 4.0, LEMON);
        m.add(&text, Transform::from_translation(at(0.0, 3.6, s.1 + WALL_HALF + 0.04)).with_rotation(Quat::from_rotation_y(PI)));
    }
}

/// 6. Lava on the felt, and a larger volcano behind it that does something.
fn volcano(m: &mut Shape, hole: &Hole) {
    for rise in &hole.rises {
        let putt::Rise::Cone { middle, inner, outer, height } = *rise else { continue };
        m.surface(Surface::Felt);
        // None into the crater, where the cup has to be seen.
        for k in 0..if height > 0.0 { 7 } else { 0 } {
            let turn = (k as f32 + 0.35 * rand(k, 81)) / 7.0 * TAU;
            let long = inner + (outer - inner) * (0.45 + 0.5 * rand(k, 82));
            let n = 14;
            let p = |j: i32, side: f32| {
                let t = j as f32 / n as f32;
                let r = inner + (long - inner) * t;
                let wide = (0.85 + 0.35 * (t * 9.0 + k as f32).sin()) * (1.0 - t * t).sqrt().max(0.02);
                let a = turn + 0.09 * (t * 6.0 + k as f32 * 2.0).sin() + side * wide / r;
                (middle.0 + a.cos() * r, middle.1 + a.sin() * r)
            };
            for j in 0..n {
                lay(m, hole, [p(j, -1.0), p(j, 1.0), p(j + 1, 1.0), p(j + 1, -1.0)], 0.06, if j < 4 { 0xF5A62E } else { 0xE8822A });
            }
        }
        let edge = if height > 0.0 { inner } else { outer };
        ring(m, hole, middle, (edge - 0.5, edge + 0.25), 0.075, 40, |_| Some(0xF5A62E));
        m.lit();
    }
    let place = peak(hole);
    let mut it = Shape::new();
    let rows = [(13.0, -0.5), (10.2, 4.0), (7.4, 8.5), (4.9, 13.0), (3.6, 16.0), (3.0, 16.6), (2.4, 15.4)];
    let sides = 13;
    let point = |i: usize, k: usize| {
        let k = k % sides;
        let (r, y) = rows[i];
        let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
        let r = r * (0.9 + 0.2 * rand(i as i32, k as i32 + 60));
        v(cos * r, y, -sin * r)
    };
    for i in 0..rows.len() - 1 {
        for k in 0..sides {
            let hot = (k % 4 == 1 && i >= 1) || i >= 4;
            let color = if hot { [0xE8822A, 0xF5A62E, 0xFFC94A][(i / 2).min(2)] } else { any(&[0x6B5668, 0x5E4B5E, 0x776074], rand(i as i32, k as i32)) };
            if hot {
                it.glowing();
            } else {
                it.lit();
            }
            it.quad(point(i, k), point(i, k + 1), point(i + 1, k + 1), point(i + 1, k), color);
        }
    }
    it.glowing().column(v(0.0, 15.2, 0.0), 0.3, (2.8, 2.8), 12, 0xFFD24A).lit();
    m.add(&it, place);
}

/// How much larger it is than its numbers.
pub const PEAK: f32 = 1.7;

/// Where the crater of the large volcano is above.
pub fn peak(hole: &Hole) -> Transform {
    stand(hole.across.0 + 6.0, LAWN, hole.to + 19.0, 0.4).with_scale(Vec3::splat(PEAK))
}

pub fn tiki_head(m: &mut Shape, color: Rgb) {
    m.block((0.0, 5.2), (1.35, -1.1, 1.1), (1.6, -1.2, 1.2), 0x9A6B47);
    m.block((5.2, 6.2), (1.8, -1.4, 1.4), (1.2, -0.8, 0.8), color);
    m.block((1.15, 2.1), (0.95, 1.0, 1.24), (1.0, 1.0, 1.28), 0x3A2A33);
    for k in 0..4 {
        m.cube(v(-0.66 + k as f32 * 0.44, 1.85, 1.22), v(0.3, 0.42, 0.14), WHITE);
    }
    m.block((2.4, 3.6), (0.42, 1.0, 1.75), (0.25, 1.0, 1.4), 0x86583A);
    for side in [-1.0, 1.0] {
        m.cube(v(side * 0.78, 3.95, 1.16), v(0.86, 0.6, 0.12), WHITE);
        m.cube(v(side * 0.68, 3.9, 1.24), v(0.36, 0.36, 0.1), DARK);
        m.cube(v(side * 0.8, 4.5, 1.25), v(1.1, 0.26, 0.3), color);
    }
}

/// 7. Boards over the water.
fn plank(m: &mut Shape, hole: &Hole) {
    diamonds(m, hole, [LEMON, AQUA]);
    let mut it = Shape::new();
    bandit(&mut it);
    m.add(&it, jackpot(hole));
    let Some(pit) = hole.pits.first() else { return };
    let left = hole.pits.iter().map(|p| p.x.1).fold(f32::MAX, f32::min);
    let right = hole.pits.iter().map(|p| p.x.0).fold(f32::MIN, f32::max);
    let mut s = pit.s.0 + 0.02;
    while s < pit.s.1 {
        mark(m, hole, (left + 0.05, right - 0.05), (s, s + 0.09), 0.028, 0x7A5236);
        s += 1.9;
    }
    // The die slides on a rail: below the level of the felt, so that nothing touches it.
    for mover in &hole.movers {
        let Motion::Slide { from, to } = mover.motion else { continue };
        for p in &hole.pits {
            for ds in [-0.6, 0.6] {
                m.cube(at((p.x.0 + p.x.1) / 2.0, -0.2, from.s + ds), v(p.x.1 - p.x.0, 0.22, 0.22), CHROME);
            }
            let mut x = p.x.0 + 1.0;
            while x < p.x.1 {
                m.cube(at(x, -1.7, from.s), v(0.3, 2.8, 1.5), TIMBER);
                x += 2.4;
            }
        }
        for ds in [-0.6, 0.6] {
            mark(m, hole, (left, right), (from.s + ds - 0.1, from.s + ds + 0.1), 0.034, NAVY);
        }
        let _ = to;
    }
    let (left, _) = edges(hole, pit.s.0);
    let mut sign = Shape::new();
    warning(&mut sign, "DON'T FEED", "THE CROC");
    m.add(&sign, stand(left - 2.6, LAWN, pit.s.0 + 2.0, 0.4));
    // The house in the middle keeps its cards on the roof.
    let block = hole.walls[hole.outline..].iter().filter(|w| w.a.0 > right && w.b.0 > right);
    let (low, high) = block.fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(l, h), w| {
        ((l.0.min(w.a.0), l.1.min(w.a.1)), (h.0.max(w.a.0), h.1.max(w.a.1)))
    });
    if low.0 < high.0 {
        let middle = ((low.0 + high.0) / 2.0, (low.1 + high.1) / 2.0);
        let top = putt::WALL - 0.12;
        // What is between those walls is a flower bed, as nobody gets in there.
        m.floor((low.0, high.0), (-high.1, -low.1), top - 0.2, 0x6A9A4E);
        for k in 0..10 {
            let mut it = Shape::new();
            if k % 3 == 1 { topiary(&mut it, k % 2, 0.7) } else { flowers(&mut it, 2.2, k + 640) }
            let s = low.1 + 3.0 + k as f32 * (high.1 - low.1 - 6.0) / 9.0;
            m.add(&it, stand(middle.0, top - 0.25, s, FRAC_PI_2));
        }
    }
}

/// The bent pipe of the tap, from its foot at 0 to its end at 1.
fn pipe(hole: &Hole, t: f32) -> Vec3 {
    let (sin, cos) = (t * 2.2).sin_cos();
    at(hole.cup.0, LAWN, hole.to + 3.5) + v(0.0, 9.6 + sin * 5.0, 5.0 - cos * 5.0 + t)
}

/// Where the water comes out.
pub fn spout(hole: &Hole) -> Vec3 {
    pipe(hole, 1.0) - Vec3::Y * 1.2
}

/// 8. A bath for a giant. The tap is outside, and far above everybody.
fn drain(m: &mut Shape, hole: &Hole) {
    let base = pipe(hole, 0.0) - Vec3::Y * 9.6;
    m.lathe(base, &[(2.4, 0.0), (2.4, 0.5), (1.5, 0.9), (1.3, 9.0), (1.6, 9.6), (0.0, 10.4)], 14, |_| CHROME);
    let point = |t: f32| pipe(hole, t);
    for k in 0..9 {
        m.rod(point(k as f32 / 9.0), point((k + 1) as f32 / 9.0), 1.05, 12, CHROME);
    }
    m.rod(point(1.0), point(1.0) - v(0.0, 0.9, -0.2), 1.25, 12, 0xC4B6AC);
    for (side, color, text) in [(-1.0, TANGERINE, "HOT"), (1.0, SKY_BLUE, "COLD")] {
        let c = base + v(side * 6.0, 0.0, 0.0);
        m.lathe(c, &[(1.2, 0.0), (1.2, 0.3), (0.6, 0.6), (0.55, 3.2), (0.0, 3.3)], 12, |_| CHROME);
        for k in 0..2 {
            let turn = Quat::from_rotation_y(k as f32 * FRAC_PI_2 + 0.4);
            m.rod(c + turn * v(-1.8, 3.4, 0.0), c + turn * v(1.8, 3.4, 0.0), 0.28, 8, CHROME);
        }
        m.lathe(c + Vec3::Y * 3.4, &[(0.75, 0.0), (0.75, 0.5), (0.0, 0.7)], 12, |_| color);
        m.cube(c + v(0.0, 1.7, 0.95), v(2.2, 1.0, 0.12), WHITE);
        words(m, text, c + v(0.0, 1.7, 1.03), 0.85, 1.9, NAVY);
    }
    let (_, right) = edges(hole, hole.cup.1);
    let mut soap = Shape::new();
    soap.block((0.0, 1.6), (2.6, -1.5, 1.5), (2.3, -1.2, 1.2), 0xBFEBDD);
    words(&mut soap, "SOAP", v(0.0, 0.8, 1.42), 1.1, 3.4, 0x3F94A0);
    m.add(&soap, stand(right + 5.0, LAWN, hole.cup.1 + 8.0, -1.2));
}

/// 9. The gate of the palace.
fn castle(m: &mut Shape, hole: &Hole) {
    let Some((s, half, high)) = door(hole) else { return };
    let style = style(hole);
    let (left, right) = edges(hole, s);
    let (under, top) = gate_beam(hole);
    // Rails for the gate, on the ends of the walls.
    for side in [-1.0, 1.0] {
        m.cube(at(side * (half + 0.1), (high + top) / 2.0, s), v(0.6, top - high, 0.9), style.trim[0]);
        m.lathe(at(side * (half + 0.1), top, s), &[(0.8, 0.0), (0.8, 0.3), (0.0, 2.2)], 8, |k| if k == 0 { WHITE } else { AQUA });
        white_ball(m, at(side * (half + 0.1), top + 2.3, s), 0.24);
    }
    m.cube(at(0.0, (under + top) / 2.0, s), v(half * 2.0, top - under - 0.02, 0.7), style.house);
    let mut text = Shape::new();
    words(&mut text, "THE LAST ONE", Vec3::ZERO, 1.1, half * 2.0 - 0.8, NAVY);
    m.add(&text, Transform::from_translation(at(0.0, (under + top) / 2.0, s - 0.38)));
    // Gold on the way in, and bulbs all round the gate.
    for x in [-half * 0.72, half * 0.72] {
        let mut from = hole.tee.1 + 9.0;
        while from < s - 2.5 {
            mark(m, hole, (x - 0.16, x + 0.16), (from, from + 2.2), 0.059, LEMON);
            from += 3.0;
        }
    }
    m.glowing();
    for front in [1.0, -1.0] {
        let z = -s + front * 0.62;
        for k in 0..9 {
            let y = 0.8 + k as f32 / 8.0 * (top - 0.8);
            for side in [-1.0, 1.0] {
                m.sphere(v(side * (half + 0.1), y, z), Vec3::splat(0.19), (4, 6), |_, _| BULB);
            }
        }
        for k in 0..13 {
            let x = (k as f32 / 12.0 - 0.5) * (right - left);
            let y = if x.abs() < half { top } else { high - 0.35 };
            m.sphere(v(x, y, z), Vec3::splat(0.19), (4, 6), |_, _| BULB);
        }
    }
    m.lit();
    // Battlements and shields.
    for (a, b) in [(left, -half), (half, right)] {
        let n = ((b - a) / 1.3).round() as i32;
        for k in 0..n {
            if k % 2 == 0 {
                let x = a + (k as f32 + 0.5) * (b - a) / n as f32;
                m.cube(at(x, high + 0.4, s), v((b - a) / n as f32, 0.8, WALL_HALF * 2.0), style.house);
            }
        }
        for front in [1.0, -1.0] {
            let z = -s + front * (WALL_HALF + 0.03);
            let (x, y) = ((a + b) / 2.0, high * 0.55);
            for (w, c, dz) in [(1.2, NAVY, 0.0), (1.0, LEMON, 0.02)] {
                let p = |dx: f32, dy: f32| v(x + dx * w, y + dy * w, z + front * dz);
                face(m, [p(-1.0, 0.0), p(1.0, 0.0), p(1.0, 1.1), p(-1.0, 1.1)], Vec3::Z * front, c);
                face(m, [p(-1.0, 0.0), p(0.0, -1.2), p(0.0, -1.2), p(1.0, 0.0)], Vec3::Z * front, c);
            }
        }
    }
}

// ---------------------------------------------------------------------- The ends

/// Behind the first tee: how one gets in.
pub fn entrance(m: &mut Shape) {
    let hole = &putt::holes()[0];
    let s = hole.from - 24.0;
    let mut it = Shape::new();
    for side in [-1.0, 1.0] {
        let mut club = Shape::new();
        putter(&mut club, 17.0, if side < 0.0 { TANGERINE } else { AQUA });
        it.add(&club, Transform::from_xyz(side * 8.5, 0.0, 0.0).with_rotation(Quat::from_rotation_z(side * 0.24)));
    }
    it.cube(v(0.0, 9.6, 0.0), v(15.0, 3.2, 0.3), NAVY);
    for side in [1.0, -1.0] {
        let mut text = Shape::new();
        words(&mut text, if side > 0.0 { "PUTT PALACE" } else { "COME BACK SOON" }, Vec3::ZERO, 3.0, 13.6, LEMON);
        it.add(&text, Transform::from_xyz(0.0, 9.6, side * 0.18).with_rotation(Quat::from_rotation_y(if side > 0.0 { 0.0 } else { PI })));
    }
    m.add(&it, stand(0.0, LAWN, s, 0.0));
}

/// Where the palace stands.
pub fn throne() -> Transform {
    stand(0.0, LAWN, putt::holes()[HOLES - 1].to + 88.0, 0.0)
}

/// The palace: towers with golf balls for domes, seen from the first tee as a promise.
pub fn palace(m: &mut Shape) {
    let mut it = Shape::new();
    let wall = 0xF6CFA0;
    // Lamps in the grass light it from below, and the balls on the towers from above.
    let warm = |up: f32, side: f32| mix(mix(0x8A6796, 0xFFD18A, up), 0x7E5F98, side);
    it.cube(v(0.0, 9.0, -0.1), v(74.0, 18.0, 15.8), wall);
    it.glowing();
    let (cols, rows) = (48, 5);
    for col in 0..cols {
        for row in 0..rows {
            let (x, w) = (-37.0 + 74.0 * col as f32 / cols as f32, 74.0 / cols as f32);
            let (y, h) = (18.0 * row as f32 / rows as f32, 18.0 / rows as f32);
            // A cone of light every few steps.
            let near = 1.0 - ((col as f32 + 0.5) / 4.0).fract().mul_add(2.0, -1.0).abs();
            let up = (1.15 - row as f32 / rows as f32 * (1.25 - near * 0.7)).clamp(0.0, 1.0);
            it.quad(v(x, y, 8.0), v(x + w, y, 8.0), v(x + w, y + h, 8.0), v(x, y + h, 8.0), warm(up, 0.0));
        }
    }
    it.lit();
    it.cube(v(0.0, 19.0, 0.0), v(76.0, 2.0, 18.0), 0xB98AD0);
    for k in 0..24 {
        it.cube(v(-36.5 + k as f32 * 3.17, 20.8, 8.2), v(1.7, 1.7, 0.9), wall);
    }
    let tower = |it: &mut Shape, x: f32, z: f32, r: f32, h: f32, roof: Rgb| {
        it.glowing();
        let (sides, rows) = (16, 8);
        for k in 0..sides {
            let p = |k: i32, y: f32, r: f32| {
                let (sin, cos) = (k as f32 / sides as f32 * TAU).sin_cos();
                v(x + sin * r, y, z + cos * r)
            };
            let turn = ((k as f32 + 0.5) / sides as f32 * TAU + 0.5).cos();
            for row in 0..rows {
                let (a, b) = (h * row as f32 / rows as f32, h * (row + 1) as f32 / rows as f32);
                let t = (row as f32 + 0.5) / rows as f32;
                let up = 0.35 + 0.65 * (1.0 - t).powi(2) + 0.45 * t.powi(5);
                it.quad(p(k, a, r), p(k + 1, a, r), p(k + 1, b, r), p(k, b, r), warm(up, 0.45 * (1.0 - turn) / 2.0));
            }
        }
        it.lit();
        it.lathe(v(x, h, z), &[(r, 0.0), (r * 1.25, 1.4), (r * 1.25, 2.8), (r * 0.9, 2.8)], 16, |_| 0xFFDDA6);
        // Lit from inside.
        it.glowing().sphere(v(x, h + 2.4 + r, z), Vec3::splat(r * 1.12), (9, 16), |a, b| {
            [[0xFFE7B4, 0xFFD991], [0xFFF3D2, 0xFFE7B4]][(a < 4) as usize][(a + b) % 2]
        }).lit();
        it.rod(v(x, h + r * 2.0, z), v(x, h + r * 2.0 + 7.0, z), 0.16, 5, LEMON);
        let y = h + r * 2.0 + 6.8;
        it.glowing();
        for k in 0..18 {
            let (sin, cos) = (k as f32 / 18.0 * TAU).sin_cos();
            it.sphere(v(x + cos * r * 1.3, h + 1.6, z + sin * r * 1.3), Vec3::splat(0.4), (4, 6), |_, _| BULB);
        }
        it.lit();
        it.tri(v(x, y, z), v(x, y - 2.6, z), v(x + 4.6, y - 1.3, z), roof).tri(v(x + 4.6, y - 1.3, z), v(x, y - 2.6, z), v(x, y, z), roof);
        it.glowing();
        for k in 0..(h / 6.0) as i32 {
            it.cube(v(x, 5.0 + k as f32 * 6.0, z + r * 0.97), v(r * 0.34, 2.4, 0.4), 0xFFD98C);
        }
        it.lit();
    };
    tower(&mut it, -38.0, 2.0, 5.5, 27.0, TANGERINE);
    tower(&mut it, 38.0, 2.0, 5.5, 27.0, AQUA);
    tower(&mut it, -20.0, -4.0, 5.0, 36.0, LEMON);
    tower(&mut it, 20.0, -4.0, 5.0, 36.0, SKY_BLUE);
    tower(&mut it, 0.0, -6.0, 9.5, 48.0, LILAC);
    // The door is a cup, with a flag, of course.
    for (r, z, c) in [(7.6, 8.2, LEMON), (6.8, 8.3, 0x37305F)] {
        for k in 0..18 {
            let p = |k: i32, r: f32| {
                let a = k as f32 / 18.0 * PI;
                v(a.cos() * r, 5.0 + a.sin() * r, z)
            };
            face(&mut it, [p(k, 0.0), p(k + 1, 0.0), p(k + 1, r), p(k, r)], Vec3::Z, c);
        }
        face(&mut it, [v(-r, 0.0, z), v(r, 0.0, z), v(r, 5.0, z), v(-r, 5.0, z)], Vec3::Z, c);
    }
    it.glowing();
    for k in 0..19 {
        let a = k as f32 / 18.0 * PI;
        it.sphere(v(a.cos() * 7.2, 5.0 + a.sin() * 7.2, 8.4), Vec3::splat(0.3), (4, 6), |_, _| BULB);
    }
    for k in 0..12 {
        let x = 11.5 + (k % 6) as f32 * 3.9;
        let x = if k < 6 { x } else { -x };
        it.cube(v(x, 12.0, 8.05), v(1.7, 4.0, 0.3), 0xFFD98C);
        it.cube(v(x, 5.0, 8.05), v(1.7, 4.0, 0.3), if k % 4 == 1 { GLASS } else { 0xFFD98C });
    }
    it.lit();
    // The name, above the gate of the last hole when seen from its tee.
    let (y, z, w, h) = (31.5, 10.4, 70.0, 13.0);
    it.cube(v(0.0, y, z - 0.4), v(w + 1.4, h + 1.4, 0.6), LEMON).cube(v(0.0, y, z), v(w, h, 0.6), 0x3A2466);
    for x in [-26.0, -9.0, 9.0, 26.0] {
        it.rod(v(x, 19.0, z - 0.8), v(x, y, z - 0.8), 0.5, 6, LEMON);
    }
    it.glowing();
    words(&mut it, "PUTT PALACE", v(0.0, y, z + 0.4), 9.6, w - 6.0, 0xFFE08A);
    for k in 0..=34 {
        let x = (k as f32 / 34.0 - 0.5) * (w + 0.6);
        for y in [y - h / 2.0 - 0.3, y + h / 2.0 + 0.3] {
            it.sphere(v(x, y, z + 0.5), Vec3::splat(0.62), (4, 6), |_, _| BULB);
        }
    }
    it.lit();
    m.add(&it, throne().with_scale(Vec3::splat(1.35)));
}
