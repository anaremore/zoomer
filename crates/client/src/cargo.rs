//! Things tied onto the cars. Straps hold them through normal driving, but hard hits
//! and wild spins tear them loose, and then they tumble down the road as solid boxes.
//! They are for show: they never slow a car or move the ball.

use bevy::prelude::*;
use sim::{CarKind, Life, Road, wrap};

use crate::{
    film::Aside,
    Burst, Game,
    art::{Rgb, Shape, scatter},
    cabins::{Cabin, Make},
    clips::Cast,
    garage::{TAN, bag},
    palace,
    scene::{self, ACCENT, Draw, PlayerCar, TEAL},
    settings::Settings,
    shop::Wear,
    track::{facing, on_road},
    tuning::Lows,
};

/// A little heavier than real, like the ball's, so things come down in time to be seen.
const GRAVITY: f32 = 13.0;
const STEP: f32 = 1.0 / 240.0;
/// Acceleration in m/s^2 that a strap can take. Braking and cornering stay below it.
const STRAP: f32 = 17.0;
/// A sudden change of speed (m/s) that snaps a strap at once.
const JOLT: f32 = 5.5;
/// How much more they take on the felt, where bumping into the walls is part of the game.
const ON_FELT: f32 = 2.5;
/// Top of the walls beside the road.
const WALL: f32 = 0.75;

#[derive(Clone, Copy)]
enum Look {
    Box(Rgb),
    Hay(Rgb),
    Board,
    Clubs(Rgb),
    /// Two colors: the board and its stripe.
    Surf(Rgb, Rgb),
    /// Lunch, with the cloth hanging out.
    Basket,
    /// A suitcase that has been to places, lying flat.
    Case(Rgb, Rgb),
    /// A beach ball.
    Ball,
    /// For the grass. Its handle is folded over it.
    Mower,
}

/// One thing on a car: what it is, its middle in the car's own space, and half its size.
#[derive(Clone, Copy)]
struct Thing {
    look: Look,
    home: Vec3,
    half: Vec3,
}

/// With a buddy on board, lunch stays at home: a small racer has only one place for the two.
fn things(kind: CarKind, wear: Wear) -> Vec<Thing> {
    let thing = |look, home: [f32; 3], size: [f32; 3]| Thing {
        look,
        home: home.into(),
        half: Vec3::from(size) / 2.0,
    };
    let h = kind.spec().height;
    match kind {
        CarKind::Pickup => vec![
            thing(Look::Hay(0xE5BE62), [0.45, 0.99, 1.55], [0.74, 0.48, 1.05]),
            thing(Look::Hay(0xDDB04F), [0.42, 1.46, 1.62], [0.68, 0.46, 0.95]),
            thing(Look::Mower, [-0.40, 1.02, 1.90], [0.62, 0.54, 0.90]),
            thing(Look::Clubs(TEAL), [-0.68, 1.26, 1.12], [0.34, 1.0, 0.34]),
        ],
        CarKind::Bus => vec![
            thing(Look::Box(0xC65A3A), [-0.45, h + 0.25, 2.3], [0.85, 0.5, 1.1]),
            thing(Look::Box(0x5C8FB8), [0.42, h + 0.2, 1.9], [0.75, 0.4, 0.8]),
            thing(Look::Box(TAN), [-0.3, h + 0.18, 0.9], [0.95, 0.36, 0.9]),
            thing(Look::Board, [0.5, h + 0.045, -0.4], [0.48, 0.1, 3.2]),
        ],
        CarKind::GolfCart => vec![
            thing(Look::Clubs(0xC65A3A), [0.24, 1.12, 1.0], [0.34, 1.0, 0.34]),
            thing(Look::Clubs(TEAL), [-0.2, 1.12, 1.0], [0.34, 1.0, 0.34]),
        ],
        // Three side by side on the rack, and one across the top of them.
        CarKind::Woodie => vec![
            thing(Look::Surf(TEAL, scene::PAINT), [-0.53, h + 0.13, 0.35], [0.5, 0.09, 2.9]),
            thing(Look::Surf(ACCENT, 0x2A3A66), [0.0, h + 0.13, 0.55], [0.5, 0.09, 2.6]),
            thing(Look::Surf(scene::PAINT, 0xF58B3C), [0.53, h + 0.13, 0.3], [0.5, 0.09, 3.0]),
            thing(Look::Surf(0x4FA8DC, scene::PAINT), [0.2, h + 0.24, 0.45], [0.48, 0.09, 2.5]),
        ],
        CarKind::Sedan => vec![
            thing(Look::Case(0x9C5A3A, 0xE8C48A), [-0.06, 1.055, 1.77], [0.96, 0.17, 0.52]),
            thing(Look::Case(0x2F7F86, scene::PAINT), [-0.20, 1.215, 1.75], [0.62, 0.15, 0.42]),
            thing(Look::Ball, [0.34, 1.30, 1.76], [0.32, 0.32, 0.32]),
        ],
        CarKind::Bogetta if wear.buddy().is_some() => Vec::new(),
        CarKind::Bogetta => vec![thing(Look::Basket, [0.0, 0.92, 1.10], [0.62, 0.34, 0.40])],
        _ => Vec::new(),
    }
}

/// A surfboard lying flat with its nose to -z, `half` its size.
pub fn surfboard(m: &mut Shape, half: Vec3, color: Rgb, stripe: Rgb) {
    const PARTS: i32 = 12;
    // Rounder at the back than at the nose.
    let wide = |i: i32| {
        let t = i as f32 / PARTS as f32;
        half.x * (t.powf(0.62) * (1.0 - t).powf(0.38) * 1.94).min(1.0).max(0.05)
    };
    let at = |x: f32, y: f32, i: i32| {
        let t = i as f32 / PARTS as f32;
        // The nose turns up a little.
        Vec3::new(x, y + half.y * 1.6 * (0.3 - t).max(0.0), half.z * (2.0 * t - 1.0))
    };
    for i in 0..PARTS {
        let (a, b) = (wide(i), wide(i + 1));
        let (h, j) = (half.y, i + 1);
        m.quad(at(-b, h, j), at(b, h, j), at(a, h, i), at(-a, h, i), color);
        m.quad(at(-a, -h, i), at(a, -h, i), at(b, -h, j), at(-b, -h, j), color);
        m.quad(at(a, -h, i), at(a, h, i), at(b, h, j), at(b, -h, j), color);
        m.quad(at(-b, -h, j), at(-b, h, j), at(-a, h, i), at(-a, -h, i), color);
        let s = half.x * 0.16;
        m.quad(at(-s, h + 0.006, j), at(s, h + 0.006, j), at(s, h + 0.006, i), at(-s, h + 0.006, i), stripe);
    }
    // Neither end is quite a point.
    for (i, side) in [(0, 1.0), (PARTS, -1.0)] {
        let (w, h) = (wide(i) * side, half.y);
        m.quad(at(w, -h, i), at(-w, -h, i), at(-w, h, i), at(w, h, i), color);
    }
    // They travel upside down, with the fin up.
    let (a, b, c) = (Vec3::new(0.0, half.y, half.z * 0.62), Vec3::new(0.0, half.y, half.z * 0.86), Vec3::new(0.0, half.y + 0.14, half.z * 0.92));
    m.tri(a, b, c, stripe).tri(c, b, a, stripe);
}

/// Woven willow with a lid, a checked cloth, and bread and a bottle that don't fit in.
fn basket(m: &mut Shape, c: Vec3, half: Vec3) {
    const WEAVE: [Rgb; 2] = [0xC98B4A, 0xA96F38];
    let at = |x: f32, y: f32, z: f32| c + Vec3::new(x, y, z) * half;
    m.cube(at(0.0, -0.25, 0.0), half * Vec3::new(1.88, 1.4, 1.88), WEAVE[1]);
    let (rows, turns) = (4, 7);
    for i in 0..rows {
        for k in 0..turns {
            let color = WEAVE[(i + k) % 2];
            let y = -0.84 + (i as f32 + 0.5) * 1.3 / rows as f32;
            let along = -0.94 + (k as f32 + 0.5) * 1.88 / turns as f32;
            let size = Vec3::new(1.88 / turns as f32 * 0.94, 1.3 / rows as f32 * 0.88, 0.0);
            for side in [-1.0, 1.0] {
                m.cube(at(along, y, side * 0.95), half * size + Vec3::Z * 0.02, color);
                m.cube(at(side * 0.95, y, along), half * Vec3::new(0.0, size.y, size.x) + Vec3::X * 0.02, color);
            }
        }
    }
    // The cloth, over the front edge and the sides.
    for x in 0..8 {
        for z in 0..5 {
            let color = if (x + z) % 2 == 0 { scene::PAINT } else { 0x3C6FC4 };
            let middle = at(-0.875 + x as f32 * 0.25, 0.50, -0.8 + z as f32 * 0.4);
            m.cube(middle, half * Vec3::new(0.25, 0.10, 0.4), color);
            if z == 4 {
                m.cube(at(-0.875 + x as f32 * 0.25, 0.30, 1.03), half * Vec3::new(0.25, 0.42, 0.05), color);
            }
        }
    }
    m.bar(at(-0.55, 0.72, 0.5), at(0.45, 0.86, -0.3), 0.045, 7, 0xE0A050);
    m.bar(at(0.62, 0.45, 0.35), at(0.72, 1.25, 0.25), 0.036, 8, 0x2C6B45);
    m.bar(at(0.72, 1.25, 0.25), at(0.75, 1.62, 0.22), 0.014, 6, 0x2C6B45);
    // Two handles, standing up.
    for side in [-1.0, 1.0] {
        let x = side * 0.86;
        m.bar(at(x, 0.4, -0.45), at(x, 1.0, -0.25), 0.014, 5, WEAVE[1]);
        m.bar(at(x, 1.0, -0.25), at(x, 1.0, 0.25), 0.014, 5, WEAVE[1]);
        m.bar(at(x, 1.0, 0.25), at(x, 0.4, 0.45), 0.014, 5, WEAVE[1]);
    }
}

/// Leather corners, two belts, a handle at the back, and stickers from every course.
fn suitcase(m: &mut Shape, c: Vec3, half: Vec3, color: Rgb, trim: Rgb) {
    let size = half * 2.0;
    m.cube(c, size, color);
    m.cube(c, size * Vec3::new(1.012, 0.0, 1.02) + Vec3::Y * 0.022, trim);
    for x in [-0.27, 0.27] {
        m.cube(c + Vec3::X * x * size.x, size * Vec3::new(0.0, 1.05, 1.03) + Vec3::X * 0.045, trim);
    }
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.cube(c + Vec3::new(x * (half.x - 0.03), 0.0, z * (half.z - 0.03)), Vec3::new(0.08, size.y + 0.014, 0.08), scene::DARK);
    }
    let back = c + Vec3::Z * (half.z + 0.035);
    m.cube(back, Vec3::new(0.18, 0.03, 0.025), scene::DARK);
    for x in [-0.09, 0.09] {
        m.cube(back + Vec3::new(x, 0.0, -0.015), Vec3::new(0.025, 0.03, 0.055), scene::DARK);
    }
    for (x, z, wide, color) in [(-0.02, 0.35, 0.16, 0xF5B82E), (0.12, -0.3, 0.13, scene::PAINT), (0.40, 0.2, 0.12, 0xE0733C), (-0.40, -0.1, 0.12, 0x4FA8DC)] {
        m.cube(c + Vec3::new(x * size.x, half.y + 0.002, z * half.z), Vec3::new(wide, 0.012, wide * 0.7), color);
    }
}

/// Six colors around a ball.
fn beach_ball(m: &mut Shape, c: Vec3, r: f32) {
    let colors = [0xE0733C, scene::PAINT, 0x2FB5C4, scene::PAINT, 0xF5B82E, scene::PAINT];
    m.sphere(c, Vec3::splat(r), (8, 12), |_, side| colors[side / 2 % 6]);
}

/// Red, loud, and older than whoever drives it. It looks to the back.
fn mower(m: &mut Shape, c: Vec3, half: Vec3) {
    let low = c.y - half.y;
    let at = |x: f32, y: f32, z: f32| Vec3::new(c.x + x, low + y, c.z + z);
    const RED: Rgb = 0xC8453A;
    m.block_at(c.x, (low + 0.09, low + 0.24), (0.25, c.z - 0.26, c.z + 0.36), (0.22, c.z - 0.24, c.z + 0.32), RED);
    m.cube(at(0.0, 0.25, 0.04), Vec3::new(0.40, 0.03, 0.50), scene::DARK);
    m.cube(at(0.0, 0.33, 0.06), Vec3::new(0.26, 0.17, 0.28), 0x55506E);
    for i in 0..3 {
        m.cube(at(0.0, 0.28 + i as f32 * 0.036, 0.06), Vec3::new(0.29, 0.014, 0.31), scene::CHROME);
    }
    m.block_at(c.x, (low + 0.39, low + 0.48), (0.17, c.z - 0.13, c.z + 0.25), (0.12, c.z - 0.08, c.z + 0.20), RED);
    m.column(at(0.0, 0.48, 0.06), 0.035, (0.07, 0.06), 9, ACCENT);
    m.bar(at(0.13, 0.34, 0.20), at(0.20, 0.34, 0.30), 0.035, 7, scene::CHROME);
    for (x, z, r) in [(-0.27, -0.22, 0.12), (0.27, -0.22, 0.12), (-0.27, 0.28, 0.09), (0.27, 0.28, 0.09)] {
        m.wheel(at(x, r, z), r, 0.07, ACCENT);
    }
    // The handle goes up at the front and lies back over the engine.
    for x in [-0.21, 0.21] {
        m.bar(at(x, 0.2, -0.26), at(x, 0.50, -0.40), 0.016, 5, scene::CHROME);
        m.bar(at(x, 0.50, -0.40), at(x, 0.54, 0.22), 0.016, 5, scene::CHROME);
    }
    m.bar(at(-0.21, 0.54, 0.22), at(0.21, 0.54, 0.22), 0.026, 6, scene::DARK);
}

fn draw(m: &mut Shape, thing: &Thing, c: Vec3) {
    let size = thing.half * 2.0;
    match thing.look {
        Look::Hay(color) => {
            m.cube(c, size, color);
            // Twine.
            for z in [-0.25, 0.25] {
                m.cube(c + Vec3::Z * z * size.z, size * Vec3::new(1.02, 1.03, 0.0) + Vec3::Z * 0.03, 0xB9775A);
            }
            // Straw sticks out of it wherever it was cut.
            for i in 0..26 {
                let r = |k: i32| scatter(i + (thing.home.y * 90.0) as i32, k);
                let way = [Vec3::Y, Vec3::Z, Vec3::X, Vec3::NEG_X][(r(1) * 3.99) as usize];
                let flat = Vec3::ONE - way.abs();
                let from = c + (Vec3::new(r(2), r(3), r(4)) * 1.8 - 0.9) * thing.half * flat + way * thing.half;
                let along = (Vec3::new(r(5), r(6), r(7)) - 0.5) * flat * 0.2 + way * 0.05;
                m.rod(from - way * 0.02, from + along, 0.011, 3, if i % 2 == 0 { 0xF4D88A } else { 0xC2963C });
            }
        }
        Look::Box(color) => {
            m.cube(c, size, color);
            for x in [-0.28, 0.28] {
                m.cube(c + Vec3::X * x * size.x, size * Vec3::new(0.0, 1.03, 1.02) + Vec3::X * 0.05, scene::DARK);
            }
            m.cube(c + Vec3::Z * thing.half.z, Vec3::new(0.2, 0.05, 0.08), scene::CHROME);
        }
        Look::Board => {
            let (y, z) = ((c.y - thing.half.y, c.y + thing.half.y), thing.half.z);
            m.block_at(c.x, y, (0.24, c.z - z * 0.9, c.z + z), (0.2, c.z - z, c.z + z * 0.95), TEAL);
            m.cube(c + Vec3::Y * thing.half.y, Vec3::new(0.07, 0.01, z * 1.8), scene::PAINT);
        }
        Look::Surf(color, stripe) => {
            let mut it = Shape::new();
            surfboard(&mut it, thing.half, color, stripe);
            m.add(&it, Transform::from_translation(c));
        }
        Look::Basket => basket(m, c, thing.half),
        Look::Case(color, trim) => suitcase(m, c, thing.half, color, trim),
        Look::Ball => beach_ball(m, c, thing.half.x),
        Look::Mower => mower(m, c, thing.half),
        Look::Clubs(color) => bag(m, c - Vec3::Y * thing.half.y, color),
    }
}

/// Adds everything in its place, for cars that are only looked at.
pub fn load(m: &mut Shape, kind: CarKind, wear: Wear) {
    for thing in things(kind, wear) {
        draw(m, &thing, thing.home);
    }
}

/// What is in the back of a wagon that is on its way to the sea: behind the last seats and up to the window, but no higher
/// than one can look over.
pub fn holidays(m: &mut Shape) {
    // On the cover of the boot, see `people::rear`.
    const LOW: f32 = 0.948;
    let mut case = |x: f32, y: f32, z: f32, size: Vec3, color: Rgb, trim: Rgb| suitcase(m, Vec3::new(x, LOW + y + size.y / 2.0, z), size / 2.0, color, trim);
    case(-0.10, 0.0, 1.66, Vec3::new(0.88, 0.16, 0.46), 0x9C5A3A, 0xE8C48A);
    case(-0.24, 0.165, 1.65, Vec3::new(0.54, 0.13, 0.36), 0x2F7F86, scene::PAINT);
    beach_ball(m, Vec3::new(0.50, LOW + 0.115, 1.72), 0.115);
}

/// A solid box tumbling through the world.
#[derive(Clone, Copy)]
struct Tumble {
    place: Vec3,
    turn: Quat,
    velocity: Vec3,
    /// rad/s around each axis of the world.
    spin: Vec3,
    /// Last known distance along the road, to find it again quickly.
    s: f32,
    seconds: f32,
    /// Seconds until it can be hit by a car again.
    safe: f32,
}

enum State {
    /// Shifts about a little on its straps. The last number is how worn they are, 0..1.
    Tied(Vec3, Vec3, f32),
    Free(Tumble),
}

/// How the car carrying the load moves, in the world.
#[derive(Clone, Copy)]
struct Ride {
    pose: Transform,
    velocity: Vec3,
    /// rad/s, positive to the left as seen from above.
    spin: f32,
}

impl Tumble {
    /// Pushes one point of the box out of a surface, with bounce and rubbing.
    fn push(&mut self, half: Vec3, arm: Vec3, normal: Vec3, depth: f32, surface: Vec3) {
        // Per unit of mass, so the mass drops out.
        let size = half * half;
        let inertia = Vec3::new(size.y + size.z, size.x + size.z, size.x + size.y) / 3.0;
        let ease = |v: Vec3| self.turn * ((self.turn.inverse() * v) / inertia);
        let moving = self.velocity + self.spin.cross(arm) - surface;
        let into = moving.dot(normal);
        self.place += normal * depth * 0.3;
        if into >= 0.0 {
            return;
        }
        let give = |n: Vec3| 1.0 + ease(arm.cross(n)).cross(arm).dot(n);
        let bounce = if into < -1.5 { 0.28 } else { 0.0 };
        let hit = -(1.0 + bounce) * into / give(normal);
        let along = moving - normal * into;
        let mut impulse = normal * hit;
        if along.length() > 1e-3 {
            let way = along.normalize();
            impulse -= way * (along.length() / give(way)).min(0.55 * hit);
        }
        let turned = ease(arm.cross(impulse));
        self.velocity += impulse;
        self.spin = (self.spin + turned).clamp_length_max(25.0);
    }

    /// Returns how hard it landed, m/s.
    fn step(&mut self, half: Vec3, road: Road, dt: f32) -> f32 {
        self.seconds += dt;
        self.safe -= dt;
        self.velocity.y -= GRAVITY * dt;
        self.velocity *= 1.0 - 0.12 * dt;
        let was = self.place;
        self.place += self.velocity * dt;
        self.turn = (Quat::from_scaled_axis(self.spin * dt) * self.turn).normalize();
        let (x, s) = on_road(road, self.place, self.s);
        self.s = s;
        let across = facing(road, s, 0.0) * Vec3::X;
        let level = road.elevation(s);
        // On the putting course it can lie in the cup or in a pit, and doesn't get out through the wall.
        let mut bottom = None;
        if road == Road::PuttPalace {
            let deep = |p: Vec3| {
                let y = palace::bottom(p.x, -p.z);
                (y < palace::floor(p.x, -p.z) - 0.5 && p.y < y + 1.8).then_some(y)
            };
            bottom = deep(self.place);
            if bottom.is_none() && let Some(y) = deep(was) {
                bottom = Some(y);
                (self.place.x, self.place.z) = (was.x, was.z);
                (self.velocity.x, self.velocity.z) = (0.0, 0.0);
            }
        }
        let mut landed = 0.0_f32;
        for i in 0..8 {
            let sign = |bit: i32| if i & bit == 0 { -1.0 } else { 1.0 };
            let arm = self.turn * (half * Vec3::new(sign(1), sign(2), sign(4)));
            let point = self.place + arm;
            let floor = bottom.unwrap_or_else(|| level + crate::courses::floor(road, x + arm.dot(across), s));
            if point.y < floor {
                landed = landed.max(-self.velocity.y);
                self.push(half, arm, Vec3::Y, floor - point.y, Vec3::ZERO);
            }
            // The walls keep in whatever does not fly over them.
            let side = x.signum();
            let (edge, way) = road.wall(side, s);
            let out = ((x + arm.dot(across)).abs() - edge) * way.cos();
            if (0.0..0.6).contains(&out) && x.abs() < edge && point.y - level < WALL {
                let normal = facing(road, s, way) * Vec3::X * -side;
                self.push(half, arm, normal, out, Vec3::ZERO);
            }
        }
        if landed > 0.0 && self.velocity.length() < 0.35 && self.spin.length() < 0.6 {
            (self.velocity, self.spin) = (Vec3::ZERO, Vec3::ZERO);
        }
        landed
    }
}

/// Carries one thing on for a step. Returns true when its strap snaps.
fn ride(thing: &Thing, state: &mut State, now: &Ride, before: &Ride, tough: f32, falls: bool, dt: f32) -> bool {
    let State::Tied(offset, speed, wear) = state else { return false };
    let change = now.velocity - before.velocity;
    let arm = now.pose.rotation * thing.home;
    // What it feels: the car pulling away under it, and being swung round.
    let pull = -change / dt + arm.with_y(0.0) * now.spin * now.spin;
    let felt = now.pose.rotation.inverse() * pull;
    *speed += (felt * 0.55 - *offset * 420.0 - *speed * 18.0) * dt;
    *offset = (*offset + *speed * dt).clamp_length_max(0.09);
    // Each strap is a little different, so not everything goes at once.
    let own = tough * (0.85 + 0.3 * crate::art::scatter((thing.home.x * 97.0) as i32, (thing.home.z * 89.0) as i32));
    let strain = pull.length().min(60.0) / (STRAP * own);
    *wear = (*wear + (strain - 1.0).max(0.0) * dt * 1.6).min(1.0);
    if tough > 1.0 {
        // Many small bumps are part of it too.
        *wear = wear.min(0.5);
    }
    if *wear < 1.0 && change.length() < JOLT * own && !falls {
        return false;
    }
    let jolt = change.clamp_length_max(24.0);
    *state = State::Free(Tumble {
        place: now.pose.transform_point(thing.home + *offset) + Vec3::Y * 0.06,
        turn: now.pose.rotation,
        // Keeps going the way it was, and hops as the strap lets go.
        velocity: before.velocity + Vec3::Y * (1.2 + jolt.length() * 0.22) * own / tough
            + Vec3::Y.cross(arm) * before.spin,
        spin: Vec3::Y * now.spin + Vec3::Y.cross(-jolt).clamp_length_max(20.0) * 0.35 * own / tough,
        s: 0.0,
        seconds: 0.0,
        safe: 0.4,
    });
    true
}

#[derive(Component)]
struct Piece(usize);

#[derive(Default)]
struct Hold {
    /// What we drive, and whether it is a lowrider of the club, which has no luggage.
    kind: Option<(CarKind, bool, bool)>,
    hole: Option<usize>,
    /// Whether we were dead.
    dead: bool,
    /// Whether it lies in the cup or in a pit.
    down: bool,
    things: Vec<(Thing, State)>,
    before: Option<Ride>,
    /// Course time at the last look, to notice a new round.
    time: f32,
    left: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, carry.after(Draw).in_set(Cast));
}

fn carry(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut game: ResMut<Game>,
    look: Res<scene::Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    car: Query<&Visibility, (With<PlayerCar>, Without<Piece>)>,
    mut pieces: Query<(Entity, &Piece, &mut Transform, &mut Visibility)>,
    (mut hold, mut aside): (Local<Hold>, Local<Aside<Hold>>),
    // The pieces that there are, in whichever world.
    mut made: Local<Option<(CarKind, bool, bool)>>,
    (settings, lows): (Res<Settings>, Res<Lows>),
) {
    aside.turn(game.film.take(), &mut hold);
    let game = &mut *game;
    let (w, hold) = (&game.world, &mut *hold);
    let kind = w.car.kind;
    // Whatever is in those from the road is part of them, see `cabins`.
    let wear = settings.worn(w.own_kind()).wear;
    let what = (kind, Cabin::mine(w).make != Make::Usual, wear.buddy().is_some());
    // Somebody picks everything up between two holes, and when the car is put back on the felt.
    let hole = w.putt.as_ref().map(|round| round.hole);
    let tough = if hole.is_some() { ON_FELT } else { 1.0 };
    let down = crate::palace::is_down(w);
    // Nor does a car come back from the dead without its load.
    let was_dead = std::mem::replace(&mut hold.dead, matches!(w.life, Life::Dying(_)));
    if hold.kind != Some(what) || w.time < hold.time || hold.hole != hole || hold.down && !down || was_dead && !hold.dead {
        (hold.kind, hold.hole, hold.down) = (Some(what), hole, false);
        hold.before = None;
        let load = if what.1 { Vec::new() } else { things(kind, wear) };
        hold.things =
            load.into_iter().map(|t| (t, State::Tied(Vec3::ZERO, Vec3::ZERO, 0.0))).collect();
    }
    // In every frame: a clip may have put the load of another car there, and the real round knows nothing of it.
    if made.replace(what) != Some(what) {
        pieces.iter().for_each(|(e, ..)| commands.entity(e).despawn());
        for (i, (thing, _)) in hold.things.iter().enumerate() {
            let mut m = Shape::new();
            draw(&mut m, thing, Vec3::ZERO);
            commands.spawn((
                Piece(i),
                Mesh3d(meshes.add(m.build())),
                MeshMaterial3d(look.ink.clone()),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
    }
    let passed = w.time - hold.time;
    hold.time = w.time;
    if w.foot.is_some() {
        // It stays with the car, which stands there without us.
        hold.before = None;
        for (_, _, _, mut visible) in &mut pieces {
            visible.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let pose = scene::pose(w) * lows.own;
    let way = facing(w.road, w.car.s, w.car.yaw) * Vec3::NEG_Z;
    let bend = w.road.curvature(w.car.s) * w.car.velocity_s();
    let now = Ride { pose, velocity: way * w.car.speed, spin: -(w.car.spin - bend) };
    // Being put back on the road is not an accident.
    let moved = hold.before.map_or(0.0, |b| b.pose.translation.distance(pose.translation));
    if moved > 12.0 {
        hold.before = None;
    }
    let before = *hold.before.get_or_insert(now);
    let mut bursts = Vec::new();
    if passed > 0.0 && !game.paused {
        let dt = passed.min(0.1).max(1.0 / 400.0);
        for (thing, state) in &mut hold.things {
            if ride(thing, state, &now, &before, tough, down && !hold.down, dt) && matches!(thing.look, Look::Hay(_)) {
                bursts.push(Burst::Pileup(w.car.x, w.car.s, 6.0));
            }
        }
        hold.down = down;
        hold.before = Some(now);
        hold.left += time.delta_secs().min(0.05);
    }
    // Everything near enough to run into what lies on the road.
    let near: Vec<(sim::Body, f32)> = if hold.things.iter().any(|(_, s)| matches!(s, State::Free(_))) {
        (0..w.traffic.vehicles.len())
            .filter_map(|i| Some((w.vehicle(i)?, w.traffic.vehicles[i].kind.size().1)))
            .chain([(w.car.body(), kind.spec().height)])
            .filter(|(b, _)| (b.s - w.car.s).abs() < 150.0)
            .collect()
    } else {
        Vec::new()
    };
    while hold.left >= STEP {
        hold.left -= STEP;
        for (thing, state) in &mut hold.things {
            let State::Free(t) = state else { continue };
            if t.s == 0.0 {
                t.s = w.car.s;
            }
            if (t.s - w.car.s).abs() > 400.0 {
                continue;
            }
            let landed = t.step(thing.half, w.road, STEP);
            if landed > 5.0 && matches!(thing.look, Look::Hay(_)) && t.safe < 0.0 {
                bursts.push(Burst::Pileup(on_road(w.road, t.place, t.s).0, t.s, 5.0));
                t.safe = 0.1;
            }
            if t.safe > 0.0 {
                continue;
            }
            let (x, s) = on_road(w.road, t.place, t.s);
            for (b, height) in &near {
                let (sin, cos) = b.yaw.sin_cos();
                let (dx, ds) = (x - b.x, s - b.s);
                let (side, ahead) = (dx * cos - ds * sin, dx * sin + ds * cos);
                let reach = thing.half.min_element();
                if side.abs() > b.half_width + reach || ahead.abs() > b.half_length + reach
                    || t.place.y - w.road.elevation(t.s) - reach > *height {
                    continue;
                }
                let face = facing(w.road, b.s, 0.0);
                let theirs = face * Vec3::new(b.vx, 0.0, -b.vs);
                // Knocked away from the middle of whoever hit it, and up.
                let away = facing(w.road, b.s, b.yaw)
                    * Vec3::new(side / b.half_width * 0.5, 0.0, -ahead / b.half_length).normalize_or(Vec3::X);
                let hit = (theirs - t.velocity).dot(away).max(0.0);
                if hit < 0.5 {
                    continue;
                }
                t.velocity += away * hit * 1.25 + Vec3::Y * (1.0 + hit * 0.22);
                t.spin += Vec3::Y.cross(away) * hit * 0.35 + Vec3::Y * wrap(side * 3.0);
                t.spin = t.spin.clamp_length_max(18.0);
                t.safe = 0.35;
                bursts.push(Burst::Pileup(x, s, hit.min(20.0)));
                break;
            }
        }
    }
    game.bursts.extend(bursts);

    let shown = car.single().copied().unwrap_or(Visibility::Hidden);
    for (_, piece, mut t, mut visible) in &mut pieces {
        let Some((thing, state)) = hold.things.get(piece.0) else { continue };
        match state {
            State::Tied(offset, ..) => {
                *t = pose * Transform::from_translation(thing.home + *offset)
                    .with_rotation(Quat::from_euler(EulerRot::XYZ, offset.z * 1.2, 0.0, -offset.x * 1.2));
                visible.set_if_neq(shown);
            }
            State::Free(f) => {
                *t = Transform::from_translation(f.place).with_rotation(f.turn);
                visible.set_if_neq(if f.place.y - w.road.elevation(f.s) < -4.0 { Visibility::Hidden } else { Visibility::Inherited });
            }
        }
    }
}
