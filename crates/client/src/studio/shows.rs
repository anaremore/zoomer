//! What moves on the sets. Fronts, feet and stars are where the rules say, at every step the same for everybody.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{light::NotShadowCaster, prelude::*};
use sim::{
    Event, Phase, Road, TICK_RATE,
    studio::{DOOR, FEET, FLAT, FOOT, FRONT, FRONTS, STAR, STARS, Trick, fallen, film, foot_at, is_wet, since_stamp},
};

use super::{
    BRASS, CREAM, DARK, ORANGE, PAINT, ROAD, STEEL, WOOD,
    keys,
    props::{self, fan, round},
    sets::{self, beside},
    there, v,
};
use crate::{
    film::Aside,
    Game,
    art::{Ink, Rgb, Shape},
    audio::{GameEvent, Play, shots},
    epic::puffs::{self, Puff, Puffs},
    net::Session,
    scene::{Ground, pose, puff},
    signs::{self, Corner, Face, write},
    track::at,
};

#[derive(Component, Clone, Copy)]
pub enum Show {
    /// One of the fronts that fall, and the lamps on it that flash before.
    Front(usize),
    Lamp(usize, f32),
    Foot(usize),
    Thigh(usize),
    Shin(usize),
    /// A key that somebody is on, or was a moment ago.
    Key(usize),
    /// A ring on the road that flashes where a foot is about to come down.
    Ring(usize),
    Mole,
    /// The paper of a star, and what is left of it.
    Paper(usize),
    Shreds(usize),
    /// The arm of the big slate at the start.
    Clap,
    /// Goes back and forth and up and down, at its own time.
    Wave(Transform, f32),
    Ship(Transform),
    Arm(Transform, f32),
}

/// Seconds until there is new paper in a star, and until it is all there.
const PAPER: (f32, f32) = (2.6, 3.2);
/// The size of the big slate at the start.
const SLATE: f32 = 9.0;

/// When each star was last torn, in seconds of the match.
#[derive(Resource, Default)]
pub struct Torn([Option<f32>; STARS.len()]);

/// So many keys can glow at once, each for this many seconds.
const LIT: usize = 12;
const GLOWS: f32 = 0.45;

/// The keys that were hit last, and when, in seconds of the match.
#[derive(Resource)]
pub struct Lit([(i32, f32); LIT]);

impl Default for Lit {
    fn default() -> Self {
        Self([(0, f32::MIN); LIT])
    }
}

// ------------------------------------------------------------------ Shapes

/// A saloon, a jail and a chapel, each with a hole where the door was.
fn front(which: usize) -> Shape {
    let (name, color, trim) = [("SALOON", 0xC8553D, CREAM), ("JAIL", 0x4F8A86, CREAM), ("THE END?", 0xE0A33C, 0x7E4E2E)][which];
    let mut m = Shape::new();
    let (half, high) = (FRONT.1, FRONT.0);
    let side = half - DOOR.1;
    for way in [-1.0f32, 1.0] {
        let x = way * (DOOR.1 + side / 2.0);
        m.cube(v(x, high / 2.0, 0.0), v(side, high, 0.2), color);
        props::window(&mut m, x, 2.4, (0.95, 1.5), trim, 0x7FA9B4, false);
        props::window(&mut m, x, 6.6, (0.95, 1.3), trim, 0x7FA9B4, false);
        // The frame of the door.
        m.cube(v(way * (DOOR.1 + 0.1), DOOR.0 / 2.0, 0.02), v(0.26, DOOR.0, 0.32), BRASS);
    }
    m.cube(v(0.0, (DOOR.0 + high) / 2.0, 0.0), v(DOOR.1 * 2.0, high - DOOR.0, 0.2), color);
    m.cube(v(0.0, DOOR.0 + 0.12, 0.02), v(DOOR.1 * 2.0 + 0.4, 0.28, 0.34), BRASS);
    signs::board(&mut m, v(0.0, high - 1.5, 0.24), (half * 1.9, 2.2), Corner::Notch(0.35), (0.16, 0.0), WOOD, trim);
    write(&mut m, Face::West, name, v(0.0, high - 1.5, 0.26), 2.3, half * 1.7, if trim == CREAM { color } else { CREAM });
    m.cube(v(0.0, high - 0.1, 0.04), v(half * 2.0 + 0.2, 0.35, 0.5), trim);
    // Bare from behind, which is what one drives over.
    for way in [-1.0f32, 1.0] {
        let x = way * (DOOR.1 + side / 2.0);
        m.quad(v(x + side / 2.0, 0.0, -0.11), v(x - side / 2.0, 0.0, -0.11), v(x - side / 2.0, high, -0.11), v(x + side / 2.0, high, -0.11), WOOD);
        for y in [0.4, 3.0, 6.0, high - 0.4] {
            m.cube(v(x, y, -0.14), v(side, 0.24, 0.08), 0xB98A52);
        }
    }
    // Timber on edge all around, so that it is high enough to be seen lying there, and striped where one would hit it.
    let deep = FLAT - 0.29;
    let z = -0.11 - deep / 2.0;
    for way in [-1.0f32, 1.0] {
        m.cube(v(way * (half - 0.1), high / 2.0, z), v(0.2, high, deep), 0xB98A52);
        m.cube(v(way * (DOOR.1 + 0.1), DOOR.0 / 2.0, z), v(0.2, DOOR.0, deep), 0xB98A52);
        m.rod(v(way * (half - 0.3), 0.5, z), v(way * (DOOR.1 + 0.3), DOOR.0 - 0.2, z), 0.09, 4, 0xA97B46);
        m.rod(v(way * (half - 0.4), DOOR.0 + 0.3, z), v(way * 0.4, high - 0.6, z), 0.09, 4, 0xA97B46);
    }
    m.cube(v(0.0, DOOR.0 + 0.1, z), v(half * 2.0, 0.2, deep), 0xB98A52);
    let bars = 12;
    for i in 0..bars {
        let wide = half * 2.0 / bars as f32;
        m.cube(v(-half + (i as f32 + 0.5) * wide, high - 0.1, z), v(wide, 0.36, deep + 0.02), if i % 2 == 0 { BRASS } else { 0x2A2238 });
    }
    let (a, b) = (DOOR.1, DOOR.0);
    m.quad(v(a, b, -0.11), v(-a, b, -0.11), v(-a, high, -0.11), v(a, high, -0.11), WOOD);
    // Written so that it can be read once this lies in the road.
    let mut words = Shape::new();
    write(&mut words, Face::Hand, ["TAKE 27", "TAKE 28", "TAKE 29"][which], Vec3::ZERO, 1.7, 5.4, 0x8A5A32);
    m.add(&words, Transform::from_xyz(0.0, 7.4, -0.125).with_rotation(Quat::from_rotation_y(PI) * Quat::from_rotation_z(PI)));
    m
}

const FUR: Rgb = 0x6E5A78;
const FUR_DARK: Rgb = 0x564463;
const SKIN: Rgb = 0xF0B08C;

/// A rubber foot with claws, toes towards whoever comes. It is made this wide, and then as the rules say.
const MADE: f32 = 2.8;

fn foot() -> Shape {
    let mut m = Shape::new();
    let r = MADE;
    m.lathe(Vec3::ZERO, &[(r * 0.96, 0.0), (r, 0.35), (r * 0.94, 1.2), (r * 0.62, 2.1), (0.0, 2.5)], 18, |_| SKIN);
    m.disc(Vec3::ZERO, 0.0, SKIN);
    for i in -1..=1 {
        let x = i as f32 * 1.55;
        let z = r * (1.0 - 0.18 * (i as f32).abs());
        m.blob(v(x, 0.62, z * 0.82), v(0.85, 0.62, 1.0), 0.0, i + 3, SKIN);
        // Claws of felt.
        let tip = v(x, 0.35, z + 0.9);
        let (a, b, top) = (v(x - 0.42, 0.25, z * 0.98), v(x + 0.42, 0.25, z * 0.98), v(x, 0.95, z * 0.98));
        m.tri(a, tip, top, CREAM).tri(tip, b, top, CREAM).tri(b, a, top, CREAM);
    }
    // What it came out of the box with.
    m.cube(v(-1.9, 1.35, 1.5), v(0.9, 0.55, 0.05), CREAM);
    // The sole, for whoever is under it.
    let mut sole = Shape::new();
    sole.disc(Vec3::ZERO, r * 0.95, 0xD98E6C);
    for (x, y, size) in [(0.0, -0.5, 1.1), (-1.3, 1.2, 0.55), (0.0, 1.7, 0.55), (1.3, 1.2, 0.55)] {
        sole.disc(v(x, y, 0.02), size, 0xB86A50);
    }
    m.add(&sole, Transform::from_xyz(0.0, 0.01, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    m
}

/// How long its thighs and its shins are, where its hips are from under its middle, and how high its ankles are over
/// the soles.
const LEG: f32 = 6.5;
const HIP: Vec3 = Vec3::new(2.9, 12.2, 1.2);
const ANKLE: f32 = 1.4;
/// It stands between its feet.
const MIDDLE: f32 = (FEET[0].1 + FEET[1].1) / 2.0;

/// A thigh from the hip down, and a shin with the knee from there down.
fn legs() -> [Shape; 2] {
    let (mut thigh, mut shin) = (Shape::new(), Shape::new());
    thigh.lathe(Vec3::ZERO, &[(2.5, 0.0), (2.45, 1.6), (2.0, 4.2), (1.6, LEG)], 14, |_| FUR_DARK);
    shin.blob(Vec3::ZERO, Vec3::splat(1.72), 0.0, 9, FUR_DARK);
    shin.lathe(Vec3::ZERO, &[(1.6, 0.0), (1.5, 2.2), (1.25, LEG - 1.0), (1.45, LEG)], 14, |_| FUR_DARK);
    [thigh, shin]
}

/// Where its hip, its knee and its ankle are. The knee gives way to the front and a little to the outside.
fn joints(foot: usize, body: Transform, tick: u32) -> [Vec3; 3] {
    let (x, s) = FEET[foot];
    let side = x.signum();
    let ankle = at(ROAD, x, foot_at(foot, tick) + ANKLE, s);
    let hip = body * (HIP * v(side, 1.0, (MIDDLE - s).signum()));
    let down = ankle - hip;
    let far = down.length().min(2.0 * LEG);
    let out = (body.rotation * v(side * 0.6, 0.0, 1.0)).reject_from(down).normalize_or(Vec3::Z);
    [hip, hip + down / 2.0 + out * (LEG * LEG - far * far / 4.0).max(0.0).sqrt(), ankle]
}

/// The mole from below: somebody in a very large suit, on ropes. Its middle is over the road, and it looks along +z.
fn mole() -> Shape {
    let mut m = Shape::new();
    m.blob(v(0.0, 15.0, 0.0), v(6.0, 6.6, 6.0), 0.03, 1, FUR);
    m.blob(v(0.0, 14.2, 1.5), v(4.6, 5.2, 5.0), 0.0, 2, 0x8E7898);
    m.blob(v(0.0, 21.6, 1.6), v(4.4, 3.9, 4.4), 0.03, 3, FUR);
    // Its nose, which is what it finds its way with.
    m.blob(v(0.0, 20.8, 5.6), v(1.9, 1.5, 2.2), 0.0, 4, 0x8E7898);
    m.blob(v(0.0, 21.0, 7.7), v(0.95, 0.8, 0.8), 0.0, 5, SKIN);
    for side in [-1.0f32, 1.0] {
        // Small dark glasses, since it never sees the sun.
        m.rod(v(side * 1.5, 23.6, 4.8), v(side * 1.5, 23.6, 5.9), 1.15, 14, DARK);
        m.disc(v(side * 1.5, 23.6, 5.92), 0.9, 0x6FA8D8);
        fan(&mut m, &round(side * 1.5 - 0.28, 23.9, 0.22, 0.3, 8), 5.95, CREAM);
        for k in 0..3 {
            let y = 20.9 - k as f32 * 0.35;
            m.rod(v(side * 0.9, y, 7.0), v(side * 3.3, y + 0.5 - k as f32 * 0.5, 7.3), 0.045, 3, CREAM);
        }
        // Arms up, with spades of hands.
        let (shoulder, hand) = (v(side * 5.0, 18.2, 1.0), v(side * 8.6, 21.2, 4.2));
        m.rod(shoulder, hand, 1.3, 9, FUR_DARK);
        m.blob(hand, v(1.8, 1.9, 1.0), 0.0, 6, SKIN);
        for k in -1..=1 {
            let base = hand + v(k as f32 * 1.0, 1.3, 0.2);
            m.column(base, 1.7, (0.38, 0.0), 5, CREAM);
        }
        // The ropes it hangs on.
        m.rod(v(side * 3.4, 19.5, 0.0), v(side * 3.0, 30.4, 0.0), 0.12, 4, CREAM);
        m.blob(v(side * 3.2, 25.0, 0.4), v(0.8, 0.9, 0.4), 0.0, 7, FUR_DARK);
    }
    m.cube(v(0.0, 23.7, 5.7), v(1.3, 0.26, 0.2), DARK);
    // Two teeth.
    for x in [-0.42, 0.42] {
        m.cube(v(x, 19.4, 6.6), v(0.75, 1.1, 0.3), CREAM);
    }
    // The zipper that nobody was meant to see.
    for k in 0..12 {
        let t = k as f32 / 11.0;
        let angle = -0.75 + 1.45 * t;
        let p = v(0.0, 14.2 + 5.25 * angle.sin(), 1.5 + 5.05 * angle.cos());
        m.cube(p, v(if k % 2 == 0 { 0.62 } else { 0.4 }, 0.42, 0.3), if k % 2 == 0 { BRASS } else { STEEL });
    }
    m.ring(v(0.0, 17.2, 6.1), 0.45, 0.11, BRASS);
    // A flag it found on some green, still with a bit of the green.
    let hand = v(8.6, 21.2, 4.2);
    m.rod(hand + v(0.0, -4.0, 0.6), hand + v(0.0, 7.0, 0.6), 0.16, 6, CREAM);
    m.blob(hand + v(0.0, -4.1, 0.6), v(1.1, 0.6, 1.1), 0.3, 8, 0x5E9A5A);
    for back in [false, true] {
        let (a, b, c) = (hand + v(0.0, 7.0, 0.6), hand + v(0.0, 4.4, 0.6), hand + v(-3.8, 5.7, 0.6));
        if back { m.tri(a, c, b, ORANGE) } else { m.tri(a, b, c, ORANGE) };
    }
    m
}

/// A star of paper with five points, seen from both sides.
fn paper() -> Shape {
    let mut m = Shape::new();
    for back in [false, true] {
        let mut one = Shape::new();
        let p = |i: usize, size: f32| {
            let (sin, cos) = (i as f32 / 10.0 * TAU + FRAC_PI_2).sin_cos();
            v(cos, sin, 0.0) * size * if i.is_multiple_of(2) { 1.0 } else { 0.52 }
        };
        for i in 0..10 {
            one.tri(Vec3::ZERO, p(i, 3.6), p(i + 1, 3.6), if i % 2 == 0 { BRASS } else { 0xF7CD66 });
            let near = Vec3::Z * 0.03;
            one.tri(near, p(i, 1.5) + near, p(i + 1, 1.5) + near, CREAM);
        }
        m.add(&one, Transform::from_rotation(Quat::from_rotation_y(if back { PI } else { 0.0 })));
    }
    m
}

/// The tips that hang in the hoop when somebody has been through.
fn shreds() -> Shape {
    let mut m = Shape::new();
    for k in 0..5 {
        let (sin, cos) = (k as f32 / 5.0 * TAU + FRAC_PI_2).sin_cos();
        let (out, side) = (v(cos, sin, 0.0), v(-sin, cos, 0.0));
        let (a, b, c, d) = (out * 3.6, out * 2.6 + side * 0.55, out * 2.6 - side * 0.55, out * 1.9 - Vec3::Z * 1.1 - Vec3::Y * 0.3);
        m.tri(a, b, c, BRASS).tri(a, c, b, BRASS).tri(b, d, c, 0xF7CD66).tri(b, c, d, 0xF7CD66);
    }
    m
}

fn ring() -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let parts = 28;
    for k in 0..parts {
        let p = |k: i32, r: f32| {
            let (sin, cos) = (k as f32 / parts as f32 * TAU).sin_cos();
            v(cos * r, 0.0, -sin * r)
        };
        m.quad(p(k, FOOT + 0.2), p(k, FOOT + 0.9), p(k + 1, FOOT + 0.9), p(k + 1, FOOT + 0.2), ORANGE);
    }
    m
}

// ------------------------------------------------------------------- Spawn

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let mut spawn = |mesh: Handle<Mesh>, place: Transform, show: Show, shadow: bool| {
        let mut it = commands.spawn((tag.clone(), Mesh3d(mesh), MeshMaterial3d(ink.clone()), place, show));
        if !shadow {
            it.insert(NotShadowCaster);
        }
    };
    let lamp = meshes.add(puff(0xFFA63C, true));
    for (i, s) in FRONTS.into_iter().enumerate() {
        spawn(meshes.add(front(i).build()), there(0.0, 0.0, s), Show::Front(i), true);
        for side in [-1.0, 1.0] {
            spawn(lamp.clone(), there(side, 0.0, s).with_scale(Vec3::ZERO), Show::Lamp(i, side), false);
        }
    }
    let foot = meshes.add(foot().build());
    let [thigh, shin] = legs().map(|m| meshes.add(m.build()));
    let mark = meshes.add(ring().build());
    for (i, (x, s)) in FEET.into_iter().enumerate() {
        // Toes a little out, as people stand.
        let turned = Transform::from_rotation(Quat::from_rotation_y(x.signum() * 0.22)).with_scale(Vec3::splat(FOOT / MADE));
        spawn(foot.clone(), there(x, 0.0, s) * turned, Show::Foot(i), true);
        spawn(thigh.clone(), there(x, 0.0, s), Show::Thigh(i), true);
        spawn(shin.clone(), there(x, 0.0, s), Show::Shin(i), true);
        spawn(mark.clone(), there(x, PAINT * 1.5, s).with_scale(Vec3::ZERO), Show::Ring(i), false);
    }
    for i in 0..LIT {
        let mut key = Shape::new();
        let (x, z) = (keys::WIDE - 0.12, keys::LONG / 2.0 - 0.12);
        key.glowing().quad(v(-x, 0.0, z), v(x, 0.0, z), v(x, 0.0, -z), v(-x, 0.0, -z), [0xFF4F9A, 0xF7CD66, 0x3FD0C9, 0xFF9A3C][i % 4]);
        spawn(meshes.add(key.build()), there(0.0, 0.0, keys::FIRST).with_scale(Vec3::ZERO), Show::Key(i), false);
    }
    spawn(meshes.add(mole().build()), there(0.0, 0.0, MIDDLE), Show::Mole, true);
    let (paper, shreds) = (meshes.add(paper().build()), meshes.add(shreds().build()));
    for (i, s) in STARS.into_iter().enumerate() {
        spawn(paper.clone(), there(0.0, 3.5, s), Show::Paper(i), true);
        spawn(shreds.clone(), there(0.0, 3.5, s).with_scale(Vec3::ZERO), Show::Shreds(i), false);
    }
    spawn(meshes.add(props::slate_arm(SLATE).build()), clap(1.0), Show::Clap, true);
    // The sea, one row behind the other.
    let rows = [(0x3FA9AE, 0xE9F8F1), (0x2C919C, 0xD6F0EA), (0x1D7687, 0xC2E6E2)].map(|(color, foam)| meshes.add(sets::waves(27.0, color, foam).build()));
    for i in 0..12 {
        for side in [-1.0f32, 1.0] {
            for (k, row) in rows.iter().enumerate() {
                let (x, s) = (side * (17.5 + k as f32 * 7.5), 2168.0 + i as f32 * 27.6);
                if s < 2495.0 {
                    let place = beside(x, s, 0.0) * Transform::from_xyz(0.0, -1.9 + k as f32 * 0.55, 0.0);
                    spawn(row.clone(), place, Show::Wave(place, k as f32 * 2.1 + i as f32 * 0.7 + side), false);
                }
            }
        }
    }
    let place = there(-30.0, -2.6, 2292.0) * Transform::from_rotation(Quat::from_rotation_y(-2.35)).with_scale(Vec3::splat(0.92));
    spawn(meshes.add(sets::ship().build()), place, Show::Ship(place), true);
    for (n, (x, s, high)) in [(-21.0, 2392.0, 12.0), (24.0, 2415.0, 15.0), (-27.0, 2418.0, 9.0), (27.0, 2222.0, 11.0), (21.0, 2440.0, 8.0)].into_iter().enumerate() {
        let place = beside(x, s, 0.5) * Transform::from_xyz(0.0, -1.6, 0.0);
        spawn(meshes.add(sets::tentacle(high).build()), place, Show::Arm(place, n as f32 * 1.7), true);
    }
}

/// The upper arm of the big slate, `open` from 0 to 1.
fn clap(open: f32) -> Transform {
    sets::slate_at() * Transform::from_xyz(-SLATE / 2.0, SLATE * 0.84, 0.0).with_rotation(Quat::from_rotation_z(open * 0.5))
}

// ------------------------------------------------------------------ Motion

/// Steps that the lamps are on and the wood creaks before a front goes down. It stands for three seconds.
const WARNING: u32 = TICK_RATE * 5 / 2;

/// Whether a front goes down within so many steps from now.
fn is_about_to_fall(front: usize, tick: u32, steps: u32) -> bool {
    fallen(front, tick) < 0.1 && (1..=6).any(|k| fallen(front, tick + steps * k / 6) > 0.12)
}

pub fn animate(time: Res<Time>, game: Res<Game>, torn: Res<Torn>, lit: Res<Lit>, mut things: Query<(&Show, &mut Transform)>) {
    if game.world.road != Road::MovieStudio || game.paused {
        return;
    }
    let (now, tick) = (time.elapsed_secs(), game.world.tick);
    // Its middle sways to the foot it stands on.
    let highs = [0, 1].map(|i| foot_at(i, tick) / sim::studio::LIFT);
    let sway = (highs[0] - highs[1]) * 0.05;
    let lean = highs[0] - highs[1];
    let shift = Transform::from_xyz(lean * 0.7, (now * 1.7).sin() * 0.15, 0.0);
    let body = there(0.0, 0.0, MIDDLE) * shift * Transform::from_rotation(Quat::from_rotation_x(sway) * Quat::from_rotation_z(-lean * 0.05));
    let bone = |from: Vec3, to: Vec3| Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)));
    for (show, mut t) in &mut things {
        match *show {
            Show::Front(i) => {
                let angle = fallen(i, tick);
                // On top of the road, not in it.
                *t = there(0.0, 0.17 * angle.sin(), FRONTS[i]) * Transform::from_rotation(Quat::from_rotation_x(angle));
            }
            Show::Lamp(i, side) => {
                // A steady light, as some people can't stand quick flashes. The same for the ring.
                let on = is_about_to_fall(i, tick, WARNING);
                *t = there(0.0, 0.0, FRONTS[i])
                    * Transform::from_rotation(Quat::from_rotation_x(fallen(i, tick)))
                    * Transform::from_xyz(side * (FRONT.1 - 0.4), FRONT.0 + 0.5, 0.0).with_scale(Vec3::splat(if on { 0.55 } else { 0.0 }));
            }
            Show::Foot(i) => t.translation = at(ROAD, FEET[i].0, foot_at(i, tick), FEET[i].1),
            Show::Thigh(i) => {
                let [hip, knee, _] = joints(i, body, tick);
                *t = bone(hip, knee);
            }
            Show::Shin(i) => {
                let [_, knee, ankle] = joints(i, body, tick);
                *t = bone(knee, ankle);
            }
            Show::Key(i) => {
                let (key, at) = lit.0[i];
                let left = 1.0 - (game.world.time - at) / GLOWS;
                *t = if (0.0..=1.0).contains(&left) {
                    let middle = keys::FIRST + keys::LONG * (key as f32 + 0.5);
                    there(0.0, PAINT * 1.6, middle).with_scale(v(left.sqrt(), 1.0, 1.0))
                } else {
                    Transform::from_scale(Vec3::ZERO)
                };
            }
            Show::Ring(i) => {
                let soon = foot_at(i, tick + TICK_RATE) < 0.1 && foot_at(i, tick) > 3.0;
                t.scale = Vec3::splat(if soon { 1.0 } else { 0.0 });
            }
            Show::Mole => *t = body,
            Show::Paper(i) => {
                let there = torn.0[i].map_or(1.0, |at| ((game.world.time - at - PAPER.0) / (PAPER.1 - PAPER.0)).clamp(0.0, 1.0));
                t.scale = Vec3::splat(there);
            }
            Show::Shreds(i) => {
                let left = torn.0[i].is_some_and(|at| (0.0..PAPER.0).contains(&(game.world.time - at)));
                t.scale = Vec3::splat(if left { 1.0 } else { 0.0 });
                t.rotation = there(0.0, 0.0, STARS[i]).rotation * Quat::from_rotation_x((now * 7.0).sin() * 0.05);
            }
            Show::Clap => {
                let open = match game.world.phase {
                    Phase::Ready(_) => 1.0,
                    _ => (1.0 - game.world.time * 9.0).clamp(0.0, 1.0),
                };
                *t = clap(open);
            }
            Show::Wave(place, phase) => {
                let a = now * 0.9 + phase;
                *t = place * Transform::from_xyz(a.sin() * 1.3, (a * 1.7).cos() * 0.35, 0.0);
            }
            Show::Ship(place) => {
                let a = now * 0.8;
                let rolls = Quat::from_rotation_z(a.sin() * 0.075) * Quat::from_rotation_x((a * 0.7).cos() * 0.05);
                *t = place * Transform::from_xyz(0.0, (a * 1.1).sin() * 0.4, 0.0).with_rotation(rolls);
            }
            Show::Arm(place, phase) => {
                let a = now * 1.3 + phase;
                *t = place * Transform::from_xyz(0.0, (a * 0.8).sin() * 0.6 - 0.4, 0.0).with_rotation(Quat::from_rotation_z(a.sin() * 0.12));
            }
        }
    }
}

// ------------------------------------------------------ What is heard and flies

/// What the director says before each of them, once in a round, and early enough to slow down or go elsewhere.
const CALLS: [(f32, &str); 5] = [
    (120.0, "FALLING FRONTS\nTHROUGH THE DOORS!"),
    (690.0, "LOW GRAVITY"),
    (1160.0, "MIND THE FEET"),
    (2150.0, "STUNT RAMP IN THE MIDDLE"),
    (2572.0, "BURST THE STARS"),
];

pub fn bits(air: &mut Puffs, from: Vec3, count: usize, spread: Vec3, push: Vec3, colors: &[Rgb], size: f32) {
    for k in 0..count {
        let (way, turn, more) = (air.any_way(), air.chance() * PI, air.chance());
        air.throw(Puff {
            kind: puffs::Kind::Glint,
            at: from + way * spread * 0.4,
            speed: way * spread * 1.6 + push,
            rise: -8.0,
            drag: 0.9,
            span: 1.1 + 0.4 * more,
            size: (size, size * 0.5),
            color: colors[k % colors.len()],
            solid: 1.0,
            turn,
            ..default()
        });
    }
}

pub fn dust(air: &mut Puffs, place: Transform, half: Vec2, count: usize, color: Rgb) {
    for _ in 0..count {
        let (way, turn) = (air.any_way(), air.chance() * PI);
        let off = v(way.x.signum() * half.x, 0.3, way.z * half.y);
        air.throw(Puff {
            at: place * off,
            speed: place.rotation * v(off.x * 2.2, 1.2 + way.y, way.z * 3.0),
            rise: 0.3,
            drag: 0.9,
            span: 0.8,
            size: (0.4, 1.5),
            color,
            solid: 0.8,
            turn,
            ..default()
        });
    }
}

/// Everything about the sets that is heard, thrown up or torn.
pub fn warn(
    mut game: ResMut<Game>,
    session: Res<Session>,
    mut events: MessageReader<GameEvent>,
    mut play: MessageWriter<Play>,
    mut air: ResMut<Puffs>,
    (mut torn, mut lit): (ResMut<Torn>, ResMut<Lit>),
    time: Res<Time>,
    // Steps of the round so far, where everybody was, which calls were made, and what is due of the snow.
    mut last: Local<(u32, [f32; sim::PLAYERS + 1], u8, f32)>,
    mut aside: Local<(Aside<Torn>, Aside<Lit>, Aside<(u32, [f32; sim::PLAYERS + 1], u8, f32)>)>,
) {
    let take = game.film.take();
    aside.0.turn(take, &mut torn);
    aside.1.turn(take, &mut lit);
    aside.2.turn(take, &mut last);
    let w = &game.world;
    if w.road != Road::MovieStudio {
        events.clear();
        return;
    }
    let (was, before, told, snow) = &mut *last;
    let passed = w.tick.wrapping_sub(*was);
    let began = w.tick < *was;
    *was = w.tick;
    if began {
        (*torn, *lit, *told) = (Torn::default(), Lit::default(), 0);
    }
    if game.film.is_rolling() {
        events.clear();
        return;
    }
    let here = w.car.s;
    let heard = |s: f32| (1.0 / (1.0 + (s - here).abs() / 30.0), (s - here).abs() < 220.0);
    // Paper tears for whoever goes through it.
    let mine = std::iter::once((w.car.x, w.car.fall.y, w.car.s));
    let others = session.remotes.iter().map(|r| (r.car.x, 0.0, r.car.s));
    for (who, ((x, y, s), before)) in mine.chain(others).zip(before.iter_mut()).enumerate() {
        let from = std::mem::replace(before, s);
        if passed > 0 && y < 0.3 && x.abs() < keys::WIDE + 0.6 && (s - from).abs() < 12.0 {
            let (old, new) = ((from - keys::FIRST) / keys::LONG, (s - keys::FIRST) / keys::LONG);
            // Backwards works too.
            let hit = if new > old { old.floor() as i32 + 1..new.floor() as i32 + 1 } else { new.floor() as i32..old.floor() as i32 };
            for key in hit.filter(|k| (0..keys::COUNT).contains(k)) {
                // Not at the next picture but always this long after it was hit, or the beat would stumble.
                let edge = if new > old { key as f32 } else { key as f32 + 1.0 };
                let ago = (new - edge) / (new - old) * passed as f32 / TICK_RATE as f32;
                let sound = keys::sound(key, x, (0.03 - ago).max(0.0));
                let far = heard(s);
                if who == 0 {
                    play.write(Play(sound));
                } else if far.1 {
                    play.write(Play(sound.placed((x - w.car.x) / 8.0, 0.55 * far.0).aside()));
                }
                lit.0[key as usize % LIT] = (key, w.time);
            }
        }
        for (i, star) in STARS.into_iter().enumerate() {
            let through = from < star && s >= star && s - from < 12.0 && x.abs() < STAR && y < 2.0 * STAR;
            if through && passed > 0 {
                torn.0[i] = Some(w.time);
                let fast = there(0.0, 0.0, star).rotation * v(0.0, 3.0, -22.0);
                bits(&mut air, at(ROAD, x, 2.4, star), 26, v(3.0, 2.6, 1.0), fast, &[BRASS, 0xF7CD66, CREAM], 0.42);
                play.write(Play(shots::snap(true).placed(0.0, heard(star).0)));
            }
        }
    }
    for GameEvent(event) in events.read() {
        let near = |s: &f32| (s - here).abs() < 14.0;
        match event {
            Event::Bump(_) if FRONTS.iter().any(near) && w.car.x.abs() < FRONT.1 + 1.0 => {
                let fast = pose(w).rotation * v(0.0, 5.0, -w.car.speed * 0.8);
                bits(&mut air, pose(w).translation + Vec3::Y, 22, v(2.2, 1.6, 1.4), fast, &[WOOD, 0xB98A52, 0xC8553D], 0.5);
                play.write(Play(shots::clatter(true)));
            }
            Event::Stunt(Trick::Star, _) => _ = play.write(Play(shots::pop())),
            _ => {}
        }
    }
    if passed == 0 || passed > TICK_RATE {
        return;
    }
    let old = w.tick - passed;
    for (i, s) in FRONTS.into_iter().enumerate() {
        let (faint, near) = heard(s);
        if near && fallen(i, old) < FRAC_PI_2 && fallen(i, w.tick) >= FRAC_PI_2 {
            play.write(Play(shots::landing(1.4, 0.7).placed(0.0, faint)));
            dust(&mut air, there(0.0, 0.0, s + -FRONT.0 / 2.0), Vec2::new(FRONT.1, FRONT.0 / 2.0), 14, 0xF1CF9A);
        }
        let creaks = |tick: u32| is_about_to_fall(i, tick, WARNING);
        if near && !creaks(old) && creaks(w.tick) {
            play.write(Play(shots::snap(false).placed(0.0, faint)));
        }
    }
    let mut shake = 0.0_f32;
    for (i, (x, s)) in FEET.into_iter().enumerate() {
        let (faint, near) = heard(s);
        if near && since_stamp(i, w.tick) < passed {
            play.write(Play(shots::blast().placed(0.0, faint * 0.8)));
            dust(&mut air, there(x, 0.0, s), Vec2::splat(FOOT), 16, 0xD9D3E0);
            shake = shake.max(0.7 * (1.0 - (s - here).abs() / 90.0));
        }
    }
    // Through the water rather than over it.
    if is_wet(w.car.x, here) && w.car.fall.y < 0.1 && w.car.speed.abs() > 6.0 {
        let on = pose(w);
        for side in [-1.0, 1.0] {
            let turn = air.chance() * PI;
            air.throw(Puff {
                at: on * v(side * 0.9, 0.2, 0.6),
                speed: on.rotation * v(side * 5.0, 5.0, -w.car.speed * 0.3),
                rise: -10.0,
                drag: 0.4,
                span: 0.7,
                size: (0.35, 1.0),
                color: 0xD6F6F2,
                solid: 0.9,
                turn,
                ..default()
            });
        }
    }
    // It never stops snowing at the inn, but only there.
    if film(here + 20.0) == 4 && film(here) >= 3 {
        *snow += time.delta_secs().min(0.05) * 34.0;
        while *snow > 1.0 {
            *snow -= 1.0;
            let (way, turn) = (air.any_way(), air.chance() * PI);
            let s = here + 26.0 + way.z * 24.0;
            if film(s) == 4 {
                let size = 0.09 + 0.05 * way.y;
                air.throw(Puff {
                    at: at(ROAD, way.x * 15.0, 5.5 + 3.5 * way.y, s),
                    speed: v(way.z, -2.6, way.x),
                    span: 2.4,
                    size: (size, size),
                    color: 0xFFFFFF,
                    solid: 1.0,
                    turn,
                    ..default()
                });
            }
        }
    }
    let playing = w.phase == Phase::Playing && !game.paused;
    let call = CALLS.iter().enumerate().find(|(i, (s, _))| *told & 1 << i == 0 && (*s..*s + 40.0).contains(&here));
    if shake > 0.0 {
        game.jolt(shake);
    }
    if playing && let Some((i, (_, words))) = call {
        *told |= 1 << i;
        play.write(Play(shots::ding()));
        game.say(*words, 1.7);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The picture agrees with the rules: a front that falls does it towards whoever comes along.
    #[test]
    fn fronts_fall_towards_the_start() {
        let lying = there(0.0, 0.0, FRONTS[0]) * Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2));
        let (_, s) = crate::track::on_road(ROAD, lying * v(0.0, FRONT.0, 0.0), FRONTS[0]);
        assert!((s - (FRONTS[0] - FRONT.0)).abs() < 0.05, "{s}");
    }
}
