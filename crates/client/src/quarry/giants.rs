//! What waits at the end of each straight, as big as a house, so that one always drives towards something: a wheel of
//! golf clubs, a golfer cut out of the wall, a saw, a waterfall, an arch, a hall with a mouth, and what became of the one
//! who did dive. Down where somebody drives, all of it stays behind the barriers.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::{BOTTOM, CREAM, DARK, ORANGE, RED, ROAD, benches::{against, mine}, ground, rand, there, v};
use crate::{
    art::{Rgb, Shape},
    place::{bush, umbrella_pine},
    scene::Over,
    signs::{self, Corner, Face, fade, write},
    track::{at, facing},
};

const YELLOW: Rgb = 0xF6B62C;
const SHADE: Rgb = 0xD98F1F;
const STEEL: Rgb = 0xD9DDE8;
const IRON: Rgb = 0x6E6A7C;
const NIGHT: Rgb = 0x2B2438;
const TIMBER: Rgb = 0x8A5A3C;
const WATER: [Rgb; 2] = [0x55D6CE, 0x9DEDE0];
const FOAM: Rgb = 0xF2FFFB;

/// Something that moves by itself: its shape, where it is, and how.
pub enum Moves {
    /// Around its own z axis, by so many radians a second.
    Turn(f32),
    /// Back and forth around its own y axis, like a flag that is too large to flutter.
    Sway,
    /// Not at all, but it is only there when the flag is.
    Pole,
}

/// A bar with corners from one place to another: half its width and depth at both ends.
fn beam(m: &mut Shape, a: Vec3, b: Vec3, (w, d): (f32, f32), (x, y): (f32, f32), color: Rgb) {
    let mut it = Shape::new();
    if m.number() != 1.0 {
        it.numbered(m.number());
    }
    it.block((0.0, a.distance(b)), (w, -d, d), (x, -y, y), color);
    m.add(&it, Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize())));
}

/// A board on two posts, with one line to read at speed.
fn notice(m: &mut Shape, place: Transform, (wide, low): (f32, f32), line: &str, color: Rgb) {
    let mut it = Shape::new();
    let c = v(0.0, low + 1.3, 0.16);
    for x in [-1.0, 1.0] {
        it.cube(v(x * wide * 0.34, (low + 0.4) / 2.0, 0.0), v(0.3, low + 1.6, 0.24), DARK);
    }
    signs::board(&mut it, c, (wide, 2.6), Corner::Cut(0.4), (0.18, 0.14), CREAM, color);
    write(&mut it, Face::Stencil, line, c + Vec3::Z * 0.02, 1.9, wide - 1.1, CREAM);
    m.add(&it, place);
}

// ---------------------------------------------------------------- The Sand Wedge

/// Where the wheel turns: over the rim, straight ahead of the start, and higher than the bridge on the way there.
fn wheel_at() -> Transform {
    Transform::from_translation(at(ROAD, -58.0, 43.0, 340.0)).with_rotation(facing(ROAD, 100.0, 0.0)).with_scale(Vec3::splat(1.7))
}

/// The digger behind it. Its feet are 18 m below the middle of the wheel.
fn wedge() -> Shape {
    let mut m = Shape::new();
    let ground = -18.0;
    for z in [-9.0, -1.0] {
        m.block_at(-37.0, (ground - 1.0, ground + 3.4), (7.0, z - 2.0, z + 2.0), (8.6, z - 2.0, z + 2.0), DARK);
        for i in 0..4 {
            m.rod(v(-42.4 + i as f32 * 3.6, ground + 1.5, z + 1.7), v(-42.4 + i as f32 * 3.6, ground + 1.5, z + 2.25), 1.2, 10, IRON);
        }
    }
    m.block_at(-37.0, (ground + 3.0, ground + 5.0), (5.0, -8.0, -2.0), (4.0, -8.0, -2.0), IRON);
    m.block_at(-38.0, (ground + 5.0, ground + 14.0), (7.0, -9.5, -0.5), (6.2, -9.0, -1.0), YELLOW);
    m.cube(v(-38.0, ground + 9.0, -0.55), v(13.0, 1.2, 0.5), ORANGE);
    for x in [-42.0, -39.4, -36.8] {
        m.cube(v(x, ground + 11.6, -0.75), v(1.8, 1.5, 0.4), NIGHT);
    }
    // One white cab, out in front.
    m.cube(v(-29.4, ground + 9.6, -1.4), v(3.8, 3.8, 3.4), CREAM);
    m.cube(v(-28.9, ground + 10.1, 0.35), v(2.4, 1.7, 0.3), 0x3D6E8C);
    // The mast, and what the long arm hangs from.
    let top = v(-37.0, 24.0, -5.0);
    for x in [-42.0, -33.0] {
        beam(&mut m, v(x, ground + 13.0, -5.0), top, (0.75, 0.75), (0.5, 0.5), ORANGE);
    }
    for (y, x) in [(2.0, 3.2), (9.0, 2.2), (16.0, 1.2)] {
        m.cube(v(-37.3, y, -5.0), v(x * 2.0, 0.6, 0.6), ORANGE);
    }
    beam(&mut m, v(-33.0, ground + 9.0, -4.4), v(2.0, 0.0, -2.6), (1.5, 1.1), (0.9, 0.9), YELLOW);
    for x in [-13.0, 0.0] {
        m.rod(top, v(x, x * 0.26 + 0.6, -3.0), 0.22, 5, DARK);
    }
    // What keeps it from falling into the pit.
    beam(&mut m, v(-43.0, ground + 11.0, -5.0), v(-62.0, 1.0, -5.0), (1.2, 1.0), (0.9, 0.9), YELLOW);
    m.cube(v(-62.0, -0.5, -5.0), v(6.5, 7.0, 6.0), DARK);
    m.rod(top, v(-60.0, 2.6, -5.0), 0.22, 5, DARK);
    m.rod(v(0.0, 0.0, -3.4), v(0.0, 0.0, -1.2), 2.6, 12, DARK);
    let c = v(-19.5, -4.6, -1.0);
    for x in [-5.0, 5.0] {
        m.cube(c + v(x, 0.6, -1.0), v(0.5, 3.2, 1.6), DARK);
    }
    signs::board(&mut m, c, (14.4, 3.4), Corner::Cut(0.5), (0.3, 0.2), CREAM, ORANGE);
    write(&mut m, Face::Stencil, "SAND WEDGE", c + Vec3::Z * 0.04, 2.7, 12.6, CREAM);
    m
}

/// The wheel itself, whose buckets are clubs.
fn wheel() -> Shape {
    let mut m = Shape::new();
    let n = 10;
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU;
        let mut one = Shape::new();
        one.cube(v(0.0, 5.0, 0.0), v(0.8, 9.6, 0.7), ORANGE);
        // A piece of the rim, from this spoke to the next.
        let half = 9.3 * (PI / n as f32).tan();
        let mut arc = Shape::new();
        arc.cube(v(0.0, 9.3, 0.0), v(half * 2.0 + 0.3, 1.1, 1.3), YELLOW);
        one.add(&arc, Transform::from_rotation(Quat::from_rotation_z(PI / n as f32)));
        // The head of a sand wedge, with its lines.
        let mut head = Shape::new();
        head.block((0.0, 3.4), (2.0, -0.55, 0.75), (2.5, -0.3, 0.45), STEEL);
        head.block_at(-1.6, (-2.0, 0.1), (0.4, -0.3, 0.3), (0.45, -0.35, 0.4), IRON);
        for y in [0.8, 1.6, 2.4] {
            head.cube(v(0.2, y, 0.78 - y * 0.088), v(3.2, 0.28, 0.12), IRON);
        }
        one.add(&head, Transform::from_xyz(0.6, 10.1, 0.0).with_rotation(Quat::from_rotation_z(-0.42)));
        m.add(&one, Transform::from_rotation(Quat::from_rotation_z(a)));
    }
    m.rod(v(0.0, 0.0, -0.9), v(0.0, 0.0, 0.9), 2.1, 14, YELLOW);
    m.rod(v(0.0, 0.0, 0.8), v(0.0, 0.0, 1.3), 1.1, 12, RED);
    m
}

// ---------------------------------------------------------------- The golfer that is not done

/// In a yard in the wall, turned towards those who arrive.
fn statue_at() -> Transform {
    against(820.0) * Transform::from_xyz(0.0, 0.0, -15.4).with_rotation(Quat::from_rotation_y(-0.62)).with_scale(Vec3::splat(1.28))
}

fn statue() -> Shape {
    let mut m = Shape::new();
    const PALE: Rgb = 0xF7DDAE;
    const DIM: Rgb = 0xE6BC82;
    const ROUGH: [Rgb; 3] = [0xD9A361, 0xE3B06C, 0xCB9150];
    // What nobody has touched yet.
    for (i, (x, high, half, out)) in [(-9.2, 8.4, 3.5, 4.4), (0.0, 8.8, 5.6, 3.6), (9.6, 7.2, 2.9, 4.8), (13.4, 11.0, 1.8, 1.6), (-13.6, 11.5, 1.6, 1.0)].into_iter().enumerate() {
        let back = -8.0 - i as f32 * 0.3;
        m.block_at(x, (-1.0 - i as f32 * 0.1, high), (half, back, out), (half - 0.15, back, out - 0.4), ROUGH[i % 3]);
    }
    for (i, (x, y, half, high)) in [(-5.5, 12.0, 5.0, 11.0), (4.5, 11.0, 5.5, 12.0), (0.0, 24.0, 4.2, 5.5), (9.8, 15.0, 3.2, 7.0)].into_iter().enumerate() {
        let back = -15.0 - i as f32 * 0.4;
        m.block_at(x, (y - high / 2.0 - 2.0 - i as f32 * 0.07, y + high / 2.0), (half, back, -3.6), (half - 0.4, back, -4.2), ROUGH[(i + 1) % 3]);
    }
    m.cube(v(0.0, 9.3, 1.0), v(11.6, 1.6, 12.4), DIM);
    // A sweater that fits him well.
    m.block((10.0, 14.0), (5.6, -5.0, 2.6), (6.4, -5.0, 3.2), DIM);
    m.block((14.0, 20.6), (6.5, -5.0, 3.25), (7.4, -4.4, 1.9), PALE);
    m.block((20.4, 21.8), (7.2, -4.2, 1.7), (3.2, -2.6, 1.3), PALE);
    // And a collar.
    for side in [-1.0f32, 1.0] {
        beam(&mut m, v(side * 2.6, 21.7, 1.5), v(side * 0.3, 19.3, 2.7), (0.9, 0.35), (0.5, 0.35), DIM);
    }
    m.block((21.4, 23.4), (1.7, -2.0, 1.5), (1.7, -2.0, 1.6), DIM);
    // The head: chin, face, ears, a nose with character, and a brow that has read the green for forty years.
    m.block((22.6, 25.0), (1.7, -2.0, 2.4), (2.7, -2.5, 3.0), PALE);
    m.block((25.0, 28.7), (2.7, -2.5, 3.0), (2.9, -2.6, 2.9), PALE);
    m.cube(v(0.0, 24.1, 2.75), v(2.0, 0.34, 0.5), 0xB98450);
    m.block((24.9, 27.4), (0.85, 2.6, 4.5), (0.4, 2.6, 3.4), PALE);
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * 1.45, 26.6, 2.95), v(1.5, 0.95, 0.16), 0xA9713F);
        beam(&mut m, v(side * 0.25, 27.35, 3.3), v(side * 2.7, 27.75, 3.0), (0.42, 0.55), (0.36, 0.5), DIM);
        m.cube(v(side * 3.0, 26.0, 0.2), v(0.7, 1.9, 1.2), DIM);
    }
    m.lathe(v(0.0, 28.4, 0.0), &[(3.3, 0.0), (3.35, 1.3), (2.4, 2.8), (0.0, 3.4)], 10, |i| if i == 0 { DIM } else { PALE });
    m.block((28.3, 29.0), (2.5, 1.6, 6.0), (2.8, 1.4, 5.7), DIM);
    m.cube(v(0.0, 31.8, 0.0), v(0.9, 0.5, 0.9), DIM);
    // One arm is done, and rests on the club.
    let (shoulder, elbow, hand) = (v(-7.4, 19.3, -0.6), v(-9.4, 13.4, 2.4), v(-1.0, 15.3, 6.0));
    m.blob(shoulder, v(2.3, 2.3, 2.2), 0.0, 1, PALE);
    beam(&mut m, shoulder, elbow, (1.9, 1.8), (1.5, 1.5), PALE);
    m.blob(elbow, Vec3::splat(1.7), 0.0, 2, PALE);
    beam(&mut m, elbow, hand, (1.5, 1.4), (1.0, 1.0), DIM);
    m.cube(v(0.0, 15.4, 6.1), v(3.0, 1.9, 2.0), PALE);
    beam(&mut m, v(0.0, 16.9, 6.1), v(0.0, 10.1, 6.2), (0.42, 0.42), (0.34, 0.34), DIM);
    beam(&mut m, v(-0.5, 10.9, 6.2), v(3.2, 10.8, 6.2), (0.7, 0.7), (1.0, 0.9), PALE);
    // The other is still in there.
    m.block_at(8.0, (7.0, 14.0), (3.3, -4.0, 4.0), (3.0, -4.0, 3.6), ROUGH[1]);
    m.block_at(8.6, (14.0, 20.8), (3.0, -4.0, 3.2), (2.6, -4.0, 2.7), ROUGH[0]);
    for i in 0..3 {
        m.cube(v(6.8 + i as f32 * 1.7, 17.2, 3.02), v(0.42, 5.4, 0.3), 0x9C6A3A);
    }
    // Those who are at it.
    for x in [5.4, 9.2, 13.0] {
        m.cube(v(x, 14.8, 5.4), v(0.32, 15.6, 0.32), DARK);
    }
    for y in [11.6, 16.4, 21.2] {
        m.cube(v(9.2, y, 4.8), v(8.6, 0.32, 1.8), TIMBER);
    }
    beam(&mut m, v(5.4, 11.8, 5.4), v(9.2, 16.3, 5.4), (0.16, 0.16), (0.16, 0.16), DARK);
    beam(&mut m, v(13.0, 16.6, 5.4), v(9.2, 21.1, 5.4), (0.16, 0.16), (0.16, 0.16), DARK);
    let foot = v(7.4, 16.56, 4.9);
    m.cube(foot + v(0.0, 0.55, 0.0), v(0.7, 1.1, 0.5), 0x3C5088);
    m.cube(foot + v(0.0, 1.6, 0.0), v(0.95, 1.05, 0.6), ORANGE);
    m.sphere(foot + v(0.0, 2.45, 0.0), Vec3::splat(0.4), (5, 8), |_, _| 0xC98A62);
    m.lathe(foot + v(0.0, 2.55, 0.0), &[(0.62, 0.0), (0.45, 0.1), (0.36, 0.42), (0.0, 0.52)], 8, |_| YELLOW);
    m.rod(foot + v(-0.3, 1.8, 0.1), foot + v(-1.1, 1.9, -0.6), 0.14, 5, ORANGE);
    // Pebbles go down in a bucket.
    m.rod(v(12.2, 21.2, 6.1), v(12.2, 9.4, 6.1), 0.07, 4, DARK);
    m.block_at(12.2, (8.2, 9.5), (0.5, 5.6, 6.6), (0.7, 5.4, 6.8), RED);
    // The old mine is right under him.
    m.add(&mine(), Transform::from_xyz(0.0, 0.0, 3.7));
    let mut all = Shape::new();
    all.add(&m, statue_at());
    notice(&mut all, against(764.0), (12.0, 2.2), "READY IN 40 YEARS", TIMBER);
    all
}

// ---------------------------------------------------------------- The Slice

fn saw_at() -> Transform {
    against(1372.0) * Transform::from_xyz(0.0, 0.0, -15.2).with_rotation(Quat::from_rotation_y(-0.72)).with_scale(Vec3::splat(1.2))
}

/// The middle of the blade, from there.
const HUB: Vec3 = Vec3::new(0.0, 20.0, 0.0);

fn saw() -> Shape {
    let mut m = Shape::new();
    let red = ground::stone_at(-50.0);
    let cut = fade(red, CREAM, 0.55);
    // The block that is being cut, in front of the blade and behind it.
    m.block((-1.0, 13.0), (11.0, 1.0, 5.2), (10.8, 1.0, 5.0), red);
    m.block((13.0, 14.4), (10.8, 1.0, 5.0), (10.6, 1.0, 4.8), cut);
    m.block((-1.0, 16.6), (11.4, -8.0, -1.0), (11.2, -8.0, -1.0), red);
    m.block((16.6, 18.0), (11.2, -8.0, -1.0), (11.0, -8.0, -1.0), cut);
    m.block((-1.0, 9.0), (10.9, -1.0, 1.0), (10.9, -1.0, 1.0), NIGHT);
    // The motor, on a tower behind it, with an arm to the middle of the blade.
    for x in [-3.4, 3.4] {
        beam(&mut m, v(x, 15.0, -6.0), v(x * 0.7, 34.0, -5.0), (0.8, 0.8), (0.6, 0.6), ORANGE);
    }
    m.block((33.0, 40.0), (5.4, -8.6, -1.6), (4.8, -8.2, -2.0), YELLOW);
    m.block((40.0, 40.8), (5.6, -9.0, -1.2), (5.4, -9.0, -1.2), DARK);
    for x in [-2.6, 0.0, 2.6] {
        m.cube(v(x, 37.2, -1.75), v(1.7, 1.9, 0.3), NIGHT);
    }
    beam(&mut m, v(0.0, 34.0, 1.6), v(0.0, 20.0, 1.6), (1.1, 0.5), (0.9, 0.5), YELLOW);
    m.cube(v(0.0, 34.4, -0.2), v(2.6, 1.8, 4.4), YELLOW);
    m.rod(HUB + Vec3::Z * 0.6, HUB + Vec3::Z * 2.5, 2.0, 14, DARK);
    m.rod(HUB + Vec3::Z * 2.4, HUB + Vec3::Z * 2.8, 1.1, 12, RED);
    let c = v(0.0, 7.6, 5.5);
    signs::board(&mut m, c, (15.0, 5.0), Corner::Cut(0.5), (0.5, 0.2), CREAM, ORANGE);
    write(&mut m, Face::Stencil, "THE SLICE", c + Vec3::Z * 0.03, 3.0, 13.0, CREAM);
    let mut all = Shape::new();
    all.add(&m, saw_at());
    // What comes off: slices that lean on each other like toast.
    for i in 0..5 {
        let mut toast = Shape::new();
        let high = 14.5 - i as f32 * 0.7;
        toast.block((-0.6, high), (1.0, -4.6, 4.6), (1.0, -4.4, 4.4), [red, fade(red, CREAM, 0.12)][i % 2]);
        for (x, turn) in [(-1.04, -1.0f32), (1.04, 1.0)] {
            // Pale where the blade went through.
            let p = |y: f32, z: f32| v(x, y, z * turn);
            toast.quad(p(0.0, 4.3), p(0.0, -4.3), p(high - 0.4, -4.1), p(high - 0.4, 4.1), cut);
        }
        let s = 1334.0 + i as f32 * 3.6;
        all.add(&toast, against(s) * Transform::from_xyz(0.0, 0.0, -6.4 - i as f32 * 0.5).with_rotation(Quat::from_rotation_z(-0.16)));
    }
    all
}

fn blade() -> Shape {
    let mut m = Shape::new();
    let n = 14;
    let p = |r: f32, a: f32, z: f32| v(a.cos() * r, a.sin() * r, z);
    for i in 0..n {
        let (a, b, half) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU, TAU / n as f32 / 2.0);
        for (z, front) in [(0.35, true), (-0.35, false)] {
            let mut four = |q: [Vec3; 4], color: Rgb| if front { m.quad(q[0], q[1], q[2], q[3], color); } else { m.quad(q[3], q[2], q[1], q[0], color); };
            // One bright field, so that one sees it turn.
            four([p(4.4, a, z), p(10.4, a, z), p(10.4, b, z), p(4.4, b, z)], if i == 0 { 0xFFFFFF } else { STEEL });
            four([p(1.0, a, z), p(4.4, a, z), p(4.4, b, z), p(1.0, b, z)], 0x4A4260);
            // Round holes, as in any blade that gets hot.
            if i % 2 == 1 {
                let (c, far) = (p(7.6, (a + b) / 2.0, z), if front { 0.05 } else { -0.05 });
                for k in 0..8 {
                    let e = |k: i32| c + (Vec2::from_angle(k as f32 / 8.0 * TAU) * 0.8).extend(far);
                    four([c + Vec3::Z * far, e(k), e(k + 1), c + Vec3::Z * far], 0x4A4260);
                }
            }
            // A tooth leans the way it goes.
            four([p(10.4, a, z), p(12.3, a + half * 1.5, z), p(12.0, a + half * 1.95, z), p(10.4, b, z)], ORANGE);
        }
        m.quad(p(10.4, a, 0.35), p(10.4, a, -0.35), p(12.3, a + half * 1.5, -0.35), p(12.3, a + half * 1.5, 0.35), SHADE);
        m.quad(p(12.3, a + half * 1.5, 0.35), p(12.3, a + half * 1.5, -0.35), p(12.0, a + half * 1.95, -0.35), p(12.0, a + half * 1.95, 0.35), SHADE);
        m.quad(p(12.0, a + half * 1.95, 0.35), p(12.0, a + half * 1.95, -0.35), p(10.4, b, -0.35), p(10.4, b, 0.35), SHADE);
    }
    m
}

// ---------------------------------------------------------------- Water

/// A sheet of water over the steps of the rock. `lines` go up them, from left to right as seen from the road.
fn sheet(m: &mut Shape, lines: &[Vec<Vec3>]) {
    let n = lines.len();
    let inward = (lines[n / 2][0] - lines[n / 2][lines[0].len() - 1]).with_y(0.0).normalize_or_zero();
    // It bulges where it falls, lies closer where it lands, and its sides go back to the rock.
    let place = |j: usize, i: usize| {
        let side = j == 0 || j == n - 1;
        let (out, up) = [(1.3, 0.0), (1.0, 0.5), (0.45, 0.5)][(i + 1) % 3];
        let p = lines[j][i];
        if side { p - inward * 0.4 - Vec3::Y * 0.2 } else { p + inward * out + Vec3::Y * up }
    };
    for i in 2..lines[0].len() {
        for j in 0..n - 1 {
            let q = [place(j, i - 1), place(j + 1, i - 1), place(j + 1, i), place(j, i)];
            let way = (q[2] - q[0]).cross(q[3] - q[1]);
            if way.length_squared() < 1e-2 {
                continue;
            }
            // Light at both sides and where it lands, and one color between: in stripes it looks like glass.
            let color = if j == 0 || j == n - 2 { WATER[1] } else if i % 3 == 1 { fade(WATER[0], FOAM, 0.5) } else { WATER[0] };
            if way.dot(Vec3::Y * 0.6 + inward) > 0.0 { m.quad(q[0], q[1], q[2], q[3], color) } else { m.quad(q[1], q[0], q[3], q[2], color) };
        }
    }
}

/// Lines up the wall around a place, taken that far to both sides, and moved apart to be half as wide as this at the
/// bottom and at the top.
fn lines(s: f32, along: f32, half: (f32, f32), n: usize, up: impl Fn(f32) -> Vec<Vec3>) -> Vec<Vec<Vec3>> {
    let ahead = facing(ROAD, s, 0.0) * Vec3::NEG_Z;
    (0..=n).map(|j| {
        let u = j as f32 / n as f32 * 2.0 - 1.0;
        let line = up(s + u * along);
        let (low, high) = (line[0].y, line[line.len() - 1].y);
        line.into_iter().map(|p| p + ahead * u * (half.0 - along + (half.1 - half.0) * (p.y - low) / (high - low).max(1.0))).collect()
    }).collect()
}

/// Each drop of the waterfall: where it begins and where it lands.
pub fn drops() -> Vec<(Vec3, Vec3)> {
    let line = ground::climb(ground::GUSH);
    let inward = (line[0] - line[line.len() - 1]).with_y(0.0).normalize_or_zero();
    let edges = (3..line.len() - 1).step_by(3).filter(|&i| line[i].y - line[i - 2].y > 5.0);
    edges.map(|i| (line[i] + inward * 1.7 - Vec3::Y * 0.8, line[i - 2] + inward * 1.7 + Vec3::Y * 1.2)).collect()
}

fn water() -> Shape {
    let mut m = Shape::new();
    let s = ground::GUSH;
    sheet(&mut m, &lines(s, 13.4, (13.4, 9.0), 11, ground::climb));
    let turned = there(0.0, 0.0, s).rotation;
    // Clouds of foam where it lands.
    for (k, (_, low)) in drops().into_iter().enumerate() {
        for i in 0..5 {
            let r = |n: i32| rand(k as i32 * 9 + i, n + 900);
            let wide = 11.6 - k as f32 * 0.6;
            let p = low + turned * v(-0.4 + r(1) * 0.9, -1.0 + r(2) * 0.4, (i as f32 / 4.0 * 2.0 - 1.0) * wide);
            m.sphere(p, v(1.7, 1.4 + r(3) * 0.7, 2.8 + r(4) * 0.7), (4, 8), |_, _| FOAM);
        }
    }
    // It collects behind the barrier, and goes under the road through a grid.
    let (a, b) = (s - 15.0, s + 15.0);
    for i in 0..4 {
        let (a, b) = (a + (b - a) * i as f32 / 4.0, a + (b - a) * (i + 1) as f32 / 4.0);
        let p = |x: f32, s: f32| at(ROAD, x, 0.32, s);
        m.quad(p(-18.4, a), p(-14.1, a), p(-14.1, b), p(-18.4, b), WATER[0]);
    }
    let mut grid = Shape::new();
    grid.cube(v(0.0, 0.75, -0.5), v(30.0, 0.3, 0.4), IRON);
    for i in 0..20 {
        grid.cube(v(-14.25 + i as f32 * 1.5, 0.3, -0.5), v(0.3, 0.9, 0.3), IRON);
    }
    m.add(&grid, against(s));
    m
}

// ---------------------------------------------------------------- The Keyhole

const HOLE: [(f32, f32); 10] = [(-14.0, -1.0), (-13.8, 8.0), (-11.0, 14.0), (-4.0, 18.0), (6.0, 19.0), (16.0, 18.0), (23.0, 14.8), (26.6, 9.0), (26.9, 0.0), (27.0, -16.0)];
const HILL: [(f32, f32); 10] = [(-30.0, -1.0), (-30.0, 17.0), (-25.0, 30.0), (-9.0, 31.0), (5.0, 29.5), (18.0, 29.0), (30.0, 25.5), (37.0, 14.0), (45.0, 1.0), (54.0, -16.0)];

/// How high a line like those is at x.
fn height(line: &[(f32, f32)], x: f32) -> f32 {
    let i = line.iter().position(|p| p.0 > x).unwrap_or(line.len() - 1).max(1);
    let (a, b) = (line[i - 1], line[i]);
    a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

const HALL_ROOF: fn(f32) -> Option<(f32, f32)> = |x| (WALLS.0 - 6.0..WALLS.1 + 1.0).contains(&x).then_some((19.5, 23.0));
/// Behind what of the arch, with the ball on it, and of the hall nobody sees a ball: see `scene::Over`.
pub const OVER: [Over; 5] = [
    (2214.0, 8.5, -8.5, |x| {
        let low = if (HOLE[0].0..HOLE[9].0).contains(&x) { height(&HOLE, x) } else { -16.0 };
        (HILL[0].0..HILL[9].0).contains(&x).then(|| (low, if (x - 3.0).abs() < 4.6 { 38.4 } else { height(&HILL, x) }))
    }),
    (FRAMES[0] - 0.9, 3.0, -1.0, |x| {
        let low = if (WALLS.0..WALLS.1).contains(&x) { 17.0 } else { -14.0 };
        (-21.0..32.0).contains(&x).then_some((low, if (x - 6.3).abs() < 17.0 { 37.5 } else { 28.2 }))
    }),
    // Bay by bay, so that it works from under the first one too.
    (FRAMES[0] + 8.0, 8.0, -8.0, HALL_ROOF),
    (FRAMES[1] + 8.0, 8.0, -8.0, HALL_ROOF),
    (FRAMES[2] + 8.0, 8.0, -8.0, HALL_ROOF),
];

fn keyhole() -> Shape {
    let mut m = Shape::new();
    let ground = ROAD.elevation(2214.0);
    let n = HOLE.len() - 1;
    let on = |line: &[(f32, f32)], t: f32| {
        let (i, t) = ((t as usize).min(n - 1), t - (t as usize).min(n - 1) as f32);
        Vec2::from(line[i]).lerp(Vec2::from(line[i + 1]), t)
    };
    let cuts = [0.0, 0.55, 1.0, 1.6, 2.2, 2.7, 3.3, 3.8, 4.4, 4.9, 5.5, 6.2, 6.8, 7.4, 8.0, 8.5, 9.0f32];
    for (i, w) in cuts.windows(2).enumerate() {
        let r = |k: i32| rand(i as i32, k + 930);
        let split = 0.42 + r(1) * 0.2;
        for (k, (from, to)) in [(0.0, split), (split, 1.0)].into_iter().enumerate() {
            let q = [(w[0], from), (w[1], from), (w[1], to), (w[0], to)].map(|(t, up)| on(&HOLE, t).lerp(on(&HILL, t), up));
            // Never two alike beside each other, so that there is an edge.
            let deep = [7.4, 5.6][k] + [0.9, -0.5, 0.3, -0.9][(i + k * 2) % 4] + r(2 + k as i32) * 0.4;
            let mid = (q[0] + q[1] + q[2] + q[3]) / 4.0;
            let color = fade(ground::stone_at(ground + mid.y), CREAM, 0.16 * r(5 + k as i32));
            let p = |c: Vec2, z: f32| c.extend(z);
            m.quad(p(q[0], deep), p(q[1], deep), p(q[2], deep), p(q[3], deep), color);
            m.quad(p(q[1], -deep), p(q[0], -deep), p(q[3], -deep), p(q[2], -deep), color);
            for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
                let color = if a == 2 && k == 1 && mid.y > 18.0 { 0x9FAE58 } else { fade(color, DARK, 0.12) };
                m.quad(p(q[a], -deep), p(q[b], -deep), p(q[b], deep), p(q[a], deep), color);
            }
        }
    }
    let mut it = Shape::new();
    for (x, y, size, seed) in [(-16.0, 30.2, 1.0, 3), (-21.0, 30.0, 1.3, 5), (24.0, 26.6, 0.9, 8)] {
        let mut tree = Shape::new();
        umbrella_pine(&mut tree, size, seed);
        it.add(&tree, Transform::from_xyz(x, y, 1.0));
    }
    for (x, y) in [(-9.0, 30.6), (13.0, 28.8), (18.5, 28.6)] {
        bush(&mut it, v(x, y, 3.0), 1.6, x as i32, 0x7C9A4E);
    }
    m.add(&it, Transform::IDENTITY);
    // Somebody's drive has come to rest here, for now. A piece of wood holds it.
    let c = v(3.0, 33.8, 0.6);
    m.sphere(c, Vec3::splat(4.6), (12, 18), |_, _| 0xFFFBF0);
    for i in 0..60 {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / 60.0;
        let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
        let way = v((1.0 - y * y).sqrt() * cos, y, (1.0 - y * y).sqrt() * sin);
        let mut dent = Shape::new();
        for k in 0..6 {
            let e = |k: i32| Vec2::from_angle(k as f32 / 6.0 * TAU).extend(0.0) * 0.42;
            dent.tri(Vec3::ZERO, e(k), e(k + 1), 0xD5C9BE);
        }
        m.add(&dent, Transform::from_translation(c + way * 4.63).with_rotation(Quat::from_rotation_arc(Vec3::Z, way)));
    }
    m.block_at(6.9, (29.0, 31.4), (1.3, -1.4, 2.6), (0.5, -1.4, 2.6), TIMBER);
    let mut all = Shape::new();
    all.add(&m, there(0.0, 0.0, 2214.0));
    all
}

// ---------------------------------------------------------------- The Par Breaker

const FRAMES: [f32; 4] = [2488.0, 2504.0, 2520.0, 2536.0];
/// Its walls across the road. Below 8 m the left one is where the rock was cut back for it.
const WALLS: (f32, f32) = (-14.3, 26.9);
const ROOF: f32 = 21.4;
/// All of its walls inside. It is loud outside, so it is dark and calm in here.
const WITHIN: Rgb = 0x35566F;

fn hall() -> Shape {
    let mut m = Shape::new();
    let (left, right) = WALLS;
    let p = |x: f32, y: f32, s: f32| at(ROAD, x, y, s);
    let (s0, s1) = (FRAMES[0], FRAMES[3]);
    // One sheet beside the other: as they look from inside, which is lit, and from the pit.
    let count = 12;
    for i in 0..count {
        let (a, b) = (s0 + (s1 - s0) * i as f32 / count as f32, s0 + (s1 - s0) * (i + 1) as f32 / count as f32);
        m.indoors();
        m.quad(p(left, -0.5, a), p(left, -0.5, b), p(left, ROOF, b), p(left, ROOF, a), WITHIN);
        m.quad(p(right, 7.0, b), p(right, 7.0, a), p(right, ROOF, a), p(right, ROOF, b), WITHIN);
        m.quad(p(left, ROOF, a), p(left, ROOF, b), p(right, ROOF, b), p(right, ROOF, a), DARK);
        m.lit();
        m.quad(p(right + 0.4, 6.6, a), p(right + 0.4, 6.6, b), p(right + 0.4, ROOF + 0.6, b), p(right + 0.4, ROOF + 0.6, a), [YELLOW, 0xEBA824][i % 2]);
        m.quad(p(right + 0.4, 6.6, b), p(right + 0.4, 6.6, a), p(right, 7.0, a), p(right, 7.0, b), SHADE);
        m.quad(p(left - 6.0, ROOF + 0.6, b), p(left - 6.0, ROOF + 0.6, a), p(right + 1.0, ROOF + 0.6, a), p(right + 1.0, ROOF + 0.6, b), [0x4A4260, 0x544C6E][i % 2]);
    }
    for (i, s) in FRAMES.into_iter().enumerate() {
        let mut it = Shape::new();
        it.indoors();
        for (x, low, side) in [(left - 0.05, -1.0, 1.0f32), (right + 0.05, -12.0, -1.0)] {
            it.cube(v(x, (low + ROOF) / 2.0, 0.0), v(1.0, ROOF - low, 1.6), IRON);
            // Knees, so that it looks like a hall and not like a box.
            beam(&mut it, v(x + side * 0.3, 14.6, 0.0), v(x + side * 5.6, ROOF - 0.7, 0.0), (0.5, 0.6), (0.5, 0.6), IRON);
        }
        it.cube(v((left + right) / 2.0, ROOF - 0.75, 0.0), v(right - left, 1.4, 1.5), IRON);
        m.add(&it, there(0.0, 0.0, s));
        if i == 3 {
            continue;
        }
        // Light in two long rows.
        let mut it = Shape::new();
        for x in [-6.0, 18.6] {
            it.cube(v(x, ROOF - 0.5, 0.0), v(2.0, 0.3, 12.0), DARK);
            it.glowing().cube(v(x, ROOF - 0.72, 0.0), v(1.4, 0.2, 11.4), 0xFFF0C4).lit();
        }
        m.add(&it, there(0.0, 0.0, s + 8.0));
    }
    // Lunch, behind bars, right above those who drive through.
    let mut it = Shape::new();
    it.indoors();
    for i in 0..6 {
        it.cube(v(-0.6 + i as f32 * 2.8, ROOF - 1.6, 0.0), v(0.7, 0.6, 13.6), IRON);
    }
    for (i, (x, z)) in [(1.0, -3.6), (5.6, -2.6), (10.8, -3.8), (2.8, 2.4), (8.4, 2.0), (12.6, 3.4)].into_iter().enumerate() {
        it.blob(v(x, ROOF + 0.5, z), v(2.6, 1.75, 2.5), 0.5, i as i32 + 3, [0xD8D9C4, 0xA9BDB0, 0xC9B79A][i % 3]);
    }
    m.add(&it, there(0.0, 0.0, FRAMES[1] + 8.0));
    m.add(&front(), there(0.0, 0.0, s0 - 0.9));
    m
}

/// A face that eats rock.
fn front() -> Shape {
    let mut m = Shape::new();
    let (left, right) = (WALLS.0 + 0.3, WALLS.1 - 0.3);
    // Cheeks, a lip, and a head.
    m.block_at(left - 3.4, (-1.0, 19.6), (3.4, -0.8, 1.2), (3.4, -0.8, 1.2), YELLOW);
    m.block_at(right + 2.6, (-14.0, 19.6), (2.6, -0.8, 1.2), (2.6, -0.8, 1.2), YELLOW);
    let middle = (left + right) / 2.0;
    m.block_at(middle, (19.6, 27.6), (26.4, -0.8, 1.2), (26.4, -0.8, 1.2), YELLOW);
    m.block_at(middle, (27.6, 36.4), (17.0, -0.8, 1.2), (11.0, -0.8, 1.2), YELLOW);
    m.block_at(middle, (36.4, 37.4), (12.0, -1.6, 2.0), (11.6, -1.4, 1.8), ORANGE);
    m.cube(v(middle, 27.7, 0.3), v(54.0, 0.9, 2.8), ORANGE);
    for side in [-1.0f32, 1.0] {
        let x = middle + side * 6.2;
        // Eyes that turn: see `alive`. Tired ones, after all these years.
        m.rod(v(x, 31.8, 1.1), v(x, 31.8, 1.6), 4.3, 20, NIGHT);
        beam(&mut m, v(middle + side * 1.8, 34.0, 2.9), v(middle + side * 10.6, 36.2, 2.9), (0.75, 0.7), (0.65, 0.7), ORANGE);
        // Smoke, from the ears.
        m.rod(v(middle + side * 21.0, 27.0, -0.2), v(middle + side * 21.0, 33.6, -0.2), 1.5, 12, IRON);
        m.rod(v(middle + side * 21.0, 32.8, -0.2), v(middle + side * 21.0, 33.8, -0.2), 1.85, 12, ORANGE);
    }
    // Teeth that have seen a lot. None hangs lower than 17 m.
    let n = 11;
    let wide = (right - left) / n as f32;
    for i in 0..n {
        let (x, r) = (left + (i as f32 + 0.5) * wide, rand(i, 960));
        let mut tooth = Shape::new();
        tooth.block((0.0, 1.7 + r * 0.7), (wide * 0.47, -0.7, 0.8), (wide * 0.22, -0.4, 0.4), if i == 7 { YELLOW } else { CREAM });
        m.add(&tooth, Transform::from_xyz(x, 19.7, 0.5).with_rotation(Quat::from_rotation_z(PI)));
    }
    for x in [left - 3.4, right + 2.6] {
        signs::hazard(&mut m, v(x, 4.5, 1.24), (4.4, 1.5), (DARK, CREAM));
    }
    let c = v(middle, 23.7, 1.7);
    signs::board(&mut m, c, (31.0, 6.0), Corner::Cut(0.7), (0.6, 0.3), CREAM, DARK);
    write(&mut m, Face::Stencil, "PAR BREAKER", c + Vec3::Z * 0.03, 4.2, 28.0, YELLOW);
    m
}

/// A wheel with teeth, that lies in the x-y plane. Its hole is painted on.
fn gear(r: f32, teeth: usize, color: Rgb, eye: bool) -> Shape {
    let mut m = Shape::new();
    let p = |r: f32, a: f32, z: f32| v(a.cos() * r, a.sin() * r, z);
    m.indoors();
    for i in 0..teeth {
        let t = |k: f32| (i as f32 + k) / teeth as f32 * TAU;
        let low = r - (r * 0.17).max(0.5);
        let rim = [(low, t(0.0)), (r, t(0.12)), (r, t(0.42)), (low, t(0.54)), (low, t(1.0))];
        for w in rim.windows(2) {
            let ((r0, a), (r1, b)) = (w[0], w[1]);
            m.tri(v(0.0, 0.0, 0.4), p(r0, a, 0.4), p(r1, b, 0.4), color);
            m.quad(p(r0, a, 0.4), p(r0, a, -0.4), p(r1, b, -0.4), p(r1, b, 0.4), fade(color, DARK, 0.3));
        }
    }
    let ring = |m: &mut Shape, r: f32, z: f32, color: Rgb| {
        for i in 0..16 {
            m.tri(v(0.0, 0.0, z), p(r, i as f32 / 16.0 * TAU, z), p(r, (i + 1) as f32 / 16.0 * TAU, z), color);
        }
    };
    if eye {
        ring(&mut m, r * 0.44, 0.46, NIGHT);
        // A glint that is off the middle, so that one sees them roll.
        m.add(&{ let mut it = Shape::new(); ring(&mut it, r * 0.13, 0.0, 0xFFFFFF); it }, Transform::from_xyz(r * 0.18, r * 0.18, 0.52));
    } else {
        for i in 0..5 {
            let a = i as f32 / 5.0 * TAU;
            m.add(&{ let mut it = Shape::new(); ring(&mut it, r * 0.17, 0.0, NIGHT); it }, Transform::from_translation(p(r * 0.52, a, 0.44)));
        }
        ring(&mut m, r * 0.2, 0.46, DARK);
    }
    m
}

// ---------------------------------------------------------------- The bottom

/// They were told. In the pond, up to the roof.
fn diver() -> Shape {
    let mut m = Shape::new();
    // The cab leans over, and the arm still points at where it came from.
    let mut it = Shape::new();
    it.block((-4.0, 3.2), (3.0, -4.0, 4.0), (2.8, -3.8, 3.6), YELLOW);
    it.block((3.2, 3.6), (3.1, -4.1, 3.9), (3.0, -4.0, 3.8), SHADE);
    it.cube(v(0.0, 1.7, 3.75), v(4.4, 2.0, 0.5), 0x3D6E8C);
    it.cube(v(2.85, 1.7, 0.6), v(0.5, 2.0, 4.2), 0x3D6E8C);
    it.block_at(0.0, (-4.0, 1.8), (3.4, -10.0, -4.0), (3.2, -9.6, -4.0), YELLOW);
    beam(&mut it, v(-4.2, -2.0, 0.0), v(-7.5, 11.0, 5.0), (1.0, 1.2), (0.8, 0.9), YELLOW);
    beam(&mut it, v(-7.8, 11.6, 4.0), v(-6.0, 6.4, 13.0), (0.9, 0.9), (0.6, 0.7), YELLOW);
    it.rod(v(-5.4, 3.0, 4.0), v(-7.0, 9.4, 8.0), 0.35, 8, IRON);
    it.block_at(-5.9, (3.4, 6.6), (0.9, 12.2, 14.0), (1.3, 11.4, 14.6), IRON);
    it.ring(v(-5.9, 5.0, 14.8), 1.3, 0.36, RED);
    m.add(&it, Transform::from_rotation(Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(0.08)));
    // Rings on the water, wider and wider.
    for (r, wide) in [(9.0, 1.0), (13.5, 0.8), (18.5, 0.6)] {
        for i in 0..22 {
            let p = |r: f32, k: i32| { let a = k as f32 / 22.0 * TAU; v(a.cos() * r, 0.06, -a.sin() * r - 1.0) };
            m.quad(p(r, i), p(r + wide, i), p(r + wide, i + 1), p(r, i + 1), 0xA6EDE2);
        }
    }
    // A buoy with what everybody had read at the gate.
    let b = v(-15.0, 0.0, 6.0);
    m.lathe(b, &[(2.4, -0.6), (2.6, 0.8), (1.8, 1.8), (0.4, 2.0)], 12, |i| if i == 1 { CREAM } else { ORANGE });
    m.rod(b + Vec3::Y * 1.8, b + Vec3::Y * 4.0, 0.24, 6, DARK);
    let c = b + v(0.0, 5.2, 0.3);
    signs::board(&mut m, c, (15.0, 3.4), Corner::Cut(0.4), (0.24, 0.18), CREAM, RED);
    write(&mut m, Face::Stencil, "WE SAID NO DIVING", c + Vec3::Z * 0.03, 2.2, 13.6, CREAM);
    m
}

/// The pole over the end of the road, which is the hole.
const POLE: (f32, f32, f32) = (6.0, 14.0, 3082.0);

/// A stone cup around the way out.
fn cup() -> Shape {
    let mut m = Shape::new();
    let (inner, outer) = (22.4, 26.4);
    let n = 14;
    let p = |r: f32, k: usize, z: f32| { let a = k as f32 / n as f32 * PI; v(a.cos() * r, a.sin() * r * 0.92, z) };
    for k in 0..n {
        let color = [CREAM, 0xE9D9B8][k % 2];
        m.quad(p(inner, k, 2.6), p(outer, k, 2.6), p(outer, k + 1, 2.6), p(inner, k + 1, 2.6), color);
        m.quad(p(inner, k + 1, 2.6), p(inner, k + 1, -6.0), p(inner, k, -6.0), p(inner, k, 2.6), 0xCDBB98);
        m.quad(p(outer, k, 2.6), p(outer, k, -6.0), p(outer, k + 1, -6.0), p(outer, k + 1, 2.6), 0xE9D9B8);
        m.tri(v(0.0, 0.0, -4.4), p(inner, k, -4.4), p(inner, k + 1, -4.4), NIGHT);
    }
    let mut all = Shape::new();
    all.add(&m, there(6.0, 2.0, 3081.0));
    all
}

/// One sees it from the last ledge.
fn pole() -> Shape {
    let mut m = Shape::new();
    for i in 0..10 {
        m.rod(v(0.0, i as f32 * 5.8, 0.0), v(0.0, (i + 1) as f32 * 5.8, 0.0), 0.55, 8, [CREAM, ORANGE][i % 2]);
    }
    m.sphere(v(0.0, 58.6, 0.0), Vec3::splat(1.2), (6, 9), |_, _| YELLOW);
    m
}

fn flag() -> Shape {
    let mut m = Shape::new();
    // A few folds, seen from both sides.
    let n = 6;
    let p = |k: usize, y: f32, z: f32| { let t = k as f32 / n as f32; v(0.5 + t * 21.0, y - t * 1.4 + (t * 5.0).sin() * 0.5, (t * 6.0).sin() * 1.1 + z) };
    for k in 0..n {
        m.quad(p(k, -11.0, 0.0), p(k + 1, -11.0, 0.0), p(k + 1, 0.0, 0.0), p(k, 0.0, 0.0), CREAM);
        m.quad(p(k + 1, -11.0, -0.1), p(k, -11.0, -0.1), p(k, 0.0, -0.1), p(k + 1, 0.0, -0.1), CREAM);
    }
    for side in [1.0f32, -1.0] {
        let mut word = Shape::new();
        write(&mut word, Face::Stencil, "BOTTOM", Vec3::ZERO, 7.4, 17.6, RED);
        // On the folds, not through them.
        let word = word.refined(1.6).moved(|q| {
            let t = (side * q.x + 10.5) / 21.0;
            let (k, share) = ((t * n as f32).floor().clamp(0.0, n as f32 - 1.0), t * n as f32);
            let fold = p(k as usize, 0.0, 0.0).lerp(p(k as usize + 1, 0.0, 0.0), share - k);
            v(fold.x, q.y - 5.3 + fold.y, fold.z + if side > 0.0 { 0.12 } else { -0.22 })
        });
        m.add(&word, Transform::IDENTITY);
    }
    m
}

// ---------------------------------------------------------------- All of it

pub fn build() -> Vec<Box<dyn FnOnce() -> Shape + Send>> {
    fn placed(it: fn() -> Shape, place: Transform) -> Box<dyn FnOnce() -> Shape + Send> {
        Box::new(move || {
            let mut m = Shape::new();
            m.add(&it(), place);
            m
        })
    }
    // It looks at those who are about to jump into the pond themselves.
    let (pond, eye) = (v(300.0, BOTTOM + 0.75, 40.0), at(ROAD, 0.0, 0.0, 2770.0));
    let pond = Transform::from_translation(pond).with_rotation(Quat::from_rotation_y((eye.x - pond.x).atan2(eye.z - pond.z) + 0.2)).with_scale(Vec3::splat(1.6));
    vec![placed(wedge, wheel_at()), Box::new(statue), Box::new(saw), Box::new(water), Box::new(keyhole), Box::new(hall), placed(diver, pond), Box::new(cup)]
}

/// What of it moves.
pub fn alive() -> Vec<(Shape, Transform, Moves)> {
    let mut all = vec![
        (wheel(), wheel_at(), Moves::Turn(-0.35)),
        (blade(), saw_at() * Transform::from_translation(HUB), Moves::Turn(-0.5)),
        (flag(), there(POLE.0, POLE.1 + 57.0, POLE.2).with_scale(Vec3::splat(1.25)), Moves::Sway),
        (pole(), there(POLE.0, POLE.1, POLE.2), Moves::Pole),
    ];
    let face = there(0.0, 0.0, FRAMES[0] - 0.9);
    let middle = (WALLS.0 + WALLS.1) / 2.0;
    for (side, turn) in [(-1.0, 0.45), (1.0, -0.45)] {
        all.push((gear(3.9, 9, CREAM, true), face * Transform::from_xyz(middle + side * 6.2, 31.8, 2.1), Moves::Turn(turn)));
    }
    // On the wall inside, higher than any roof below it. They turn each other.
    let wall = |s: f32, y: f32| there(WALLS.0 + 0.6, y, s) * Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2));
    all.push((gear(5.2, 14, SHADE, false), wall(2512.0, 13.6), Moves::Turn(0.25)));
    all.push((gear(3.35, 9, SHADE, false), wall(2519.6, 16.6), Moves::Turn(-0.25 * 14.0 / 9.0)));
    all
}
