//! Hard Drive: through an old computer and over its spinning disk.
//!
//! For now a grey road and plain shapes, to try out the disk. Where everything is stands in `sim::harddrive`.

use std::f32::consts::TAU;

use bevy::prelude::*;
use sim::{
    HALF_ROAD, Mode, Road,
    harddrive::{BUG, CRUMBS, HUB, OFF, ON, RADIUS, RAMPS, TURN},
    studio::{SIDES, floor},
};

use crate::{
    Game,
    airport::jet::clock,
    art::{Ink, Rgb, Shape, build_all},
    courses::{CourseLook, Piece},
    crowd::Seat,
    scene::{self, Ground},
    track::{at, facing, heading},
};

const ROAD: Road = Road::HardDrive;
/// Everything between these is made here.
pub const OWN: std::ops::Range<f32> = -2000.0..9000.0;
const FIRST: f32 = -700.0;
const LAST: f32 = 3900.0;

const TAR: [Rgb; 2] = [0x7F818C, 0x7A7C87];
const LINE: Rgb = 0xE6E6E6;
const VERGE: Rgb = 0x9A9CA6;
const FIELD: Rgb = 0xB4B6BE;
const WALL: Rgb = 0xCDCED4;
const DARK: Rgb = 0x4A4C58;
const YELLOW: Rgb = 0xF2C230;
/// The disk, in two tones by turns, and its edge.
const DISK: [Rgb; 2] = [0x8C7480, 0x6D5863];
const EDGE: Rgb = 0xE08C46;

/// How high the disk lies over the road below it, and how thick it is.
const OVER: f32 = 0.04;
const THICK: f32 = 3.0;
/// The field lies so far below the lowest road.
const FIELD_Y: f32 = -4.0;

fn strip(m: &mut Shape, x: (f32, f32), y: f32, (a, b): (f32, f32), color: Rgb) {
    let p = |x: f32, s: f32| at(ROAD, x, y, s);
    m.quad(p(x.0, a), p(x.1, a), p(x.1, b), p(x.0, b), color);
}

fn road(from: f32) -> Shape {
    let mut m = Shape::new();
    for i in 0..20 {
        let ab = (from + i as f32 * 5.0, from + i as f32 * 5.0 + 5.0);
        let (mid, tar) = (ab.0 + 2.5, TAR[i % 2]);
        // On the disk there is no other ground, and nothing hides the rest of it.
        let on_disk = mid > ON.0 + 30.0 && mid < OFF.1 - 30.0;
        for side in [-1.0f32, 1.0] {
            if on_disk && side < 0.0 {
                continue;
            }
            let mut on = |x0: f32, x1: f32, color: Rgb| strip(&mut m, if side > 0.0 { (x0, x1) } else { (-x1, -x0) }, 0.0, ab, color);
            on(3.55, 3.85, LINE);
            on(3.85, 7.3, tar);
            on(7.3, 7.5, if i % 2 == 0 { LINE } else { tar });
            on(7.5, 11.0, tar);
            on(11.0, 11.3, LINE);
            on(11.3, HALF_ROAD + 0.8, VERGE);
            // Down to the field, as the road is up on a bank.
            let p = |x: f32, y: f32, s: f32| at(ROAD, side * x, y, s);
            let foot = |s: f32| p(HALF_ROAD + 0.8, FIELD_Y - 8.0 - ROAD.elevation(s), s);
            let (a, b) = (p(HALF_ROAD + 0.8, 0.0, ab.0), p(HALF_ROAD + 0.8, 0.0, ab.1));
            if side > 0.0 { m.quad(foot(ab.0), foot(ab.1), b, a, VERGE) } else { m.quad(foot(ab.1), foot(ab.0), a, b, VERGE) };
            let wall = Transform::from_translation(at(ROAD, side * (HALF_ROAD + 0.2), 0.45, mid)).with_rotation(facing(ROAD, mid, 0.0));
            let mut block = Shape::new();
            block.cube(Vec3::ZERO, Vec3::new(0.4, 0.9, 5.05), WALL);
            m.add(&block, wall);
        }
        if !on_disk {
            let crumbs = mid > CRUMBS.0 && mid < CRUMBS.1;
            strip(&mut m, (-3.55, 3.55), 0.0, ab, if crumbs { VERGE } else { tar });
        }
    }
    m
}

fn field() -> Shape {
    let mut m = Shape::new();
    let (a, b) = (at(ROAD, 0.0, 0.0, 0.0), at(ROAD, 0.0, 0.0, 3000.0));
    let (low, high) = (a.min(b) - 2600.0, a.max(b) + 2600.0);
    m.floor((low.x, high.x), (low.z, high.z), FIELD_Y - 8.0, FIELD);
    m
}

fn ramps() -> Shape {
    let mut m = Shape::new();
    let across = [-SIDES.1, -3.3, -SIDES.0, 0.0, SIDES.0, 3.3, SIDES.1];
    for r in &RAMPS {
        let mut along: Vec<f32> = (0..=14).map(|k| r.lip - r.long + r.long * k as f32 / 14.0).collect();
        along.extend((1..=5).map(|k| r.lip + r.back * k as f32 / 5.0));
        for (n, w) in along.windows(2).enumerate() {
            for c in across.windows(2) {
                let p = |x: f32, s: f32| at(ROAD, x, floor(ROAD, x, s) + 0.02, s);
                m.quad(p(c[0], w[0]), p(c[1], w[0]), p(c[1], w[1]), p(c[0], w[1]), if n < 14 && n % 2 == 0 { YELLOW } else { DARK });
            }
        }
    }
    m
}

/// What one jumps under: only a block on legs.
fn bug() -> Shape {
    let mut m = Shape::new();
    let mid = (BUG.from + BUG.to) / 2.0;
    m.cube(Vec3::new(0.0, (BUG.under + BUG.top) / 2.0, 0.0), Vec3::new(34.0, BUG.top - BUG.under, BUG.to - BUG.from), EDGE);
    for i in 0..6 {
        let x = if i % 2 == 0 { -18.5 } else { 18.5 };
        m.cube(Vec3::new(x, BUG.under / 2.0 - 3.0, (i / 2) as f32 * 15.0 - 15.0), Vec3::new(3.0, BUG.under + 8.0, 3.0), DARK);
    }
    let mut all = Shape::new();
    all.add(&m, Transform::from_translation(at(ROAD, 0.0, 0.0, mid)).with_rotation(facing(ROAD, mid, 0.0)));
    all
}

/// The disk around its own middle: stripes that show how it turns, and a hub.
fn disk() -> Shape {
    const PARTS: usize = 96;
    const RINGS: [f32; 7] = [44.0, 80.0, 116.0, 150.0, 176.0, 202.5, RADIUS];
    let p = |i: usize, r: f32, y: f32| {
        let a = i as f32 / PARTS as f32 * TAU;
        Vec3::new(a.cos() * r, y, -a.sin() * r)
    };
    let mut m = Shape::new();
    for i in 0..PARTS {
        for (k, w) in RINGS.windows(2).enumerate() {
            let color = if k == RINGS.len() - 2 { EDGE } else { DISK[(i / 2 + k / 2) % 2] };
            m.quad(p(i, w[0], 0.0), p(i, w[1], 0.0), p(i + 1, w[1], 0.0), p(i + 1, w[0], 0.0), color);
        }
        // Lines across, where a car and whoever stands beside it can both see them go by.
        if i % 2 == 0 {
            let a = (i as f32 + 0.5) / PARTS as f32 * TAU;
            let mut line = Shape::new();
            line.floor((186.0, RADIUS - 0.1), (-0.35, 0.35), 0.015, LINE);
            m.add(&line, Transform::from_rotation(Quat::from_rotation_y(a)));
        }
        m.quad(p(i, RADIUS, -THICK), p(i + 1, RADIUS, -THICK), p(i + 1, RADIUS, 0.0), p(i, RADIUS, 0.0), DARK);
    }
    m.column(Vec3::Y * -24.0, 24.0, (60.0, 60.0), 48, DARK);
    m.column(Vec3::ZERO, 12.0, (44.0, 40.0), 48, WALL);
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU;
        m.column(Vec3::new(a.cos() * 28.0, 12.0, a.sin() * 28.0), 3.0, (5.0, 5.0), 6, DARK);
    }
    // Blocks that ride along, further in than the road.
    for i in 0..8 {
        let a = (i as f32 + 0.25) / 8.0 * TAU;
        m.column(Vec3::new(a.cos() * 172.0, 0.0, -a.sin() * 172.0), 5.0, (2.6, 2.0), 8, if i % 2 == 0 { YELLOW } else { WALL });
    }
    m
}

pub fn build() -> Vec<Piece> {
    let mut jobs: Vec<Box<dyn FnOnce() -> Shape + Send>> = vec![Box::new(field), Box::new(ramps), Box::new(bug)];
    for i in 0..((LAST - FIRST) / 100.0) as usize {
        jobs.push(Box::new(move || road(FIRST + i as f32 * 100.0)));
    }
    build_all(jobs).into_iter().map(Piece::from).collect()
}

/// Nobody is here yet.
pub fn crowd() -> Vec<Vec<Seat>> {
    Vec::new()
}

pub fn finish(mode: Mode) -> Shape {
    if mode == Mode::Golf { scene::green(-HALF_ROAD - 1.5) } else { scene::race_finish() }
}

pub fn look() -> CourseLook {
    CourseLook { sea: false, ..crate::quarry::look() }
}

#[derive(Component)]
pub struct Disk;

/// `steps` since the start.
fn turned(steps: f32) -> Transform {
    // It turns to the left, the way the road goes.
    Transform::from_translation(at(ROAD, -HUB.0, OVER, HUB.1)).with_rotation(Quat::from_rotation_y(steps / TURN as f32 * TAU - heading(ROAD, HUB.1)))
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    commands.spawn((tag, Disk, Mesh3d(meshes.add(disk().build())), MeshMaterial3d(ink.clone()), turned(0.0)));
}

pub fn animate(game: Res<Game>, mut disk: Query<&mut Transform, With<Disk>>) {
    if game.world.road != ROAD || game.paused {
        return;
    }
    let (tick, part) = clock(&game.world);
    for mut t in &mut disk {
        *t = turned((tick % TURN) as f32 + part);
    }
}
