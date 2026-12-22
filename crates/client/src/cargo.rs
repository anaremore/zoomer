//! Things tied onto the cars. Straps hold them through normal driving, but hard hits
//! and wild spins tear them loose, and then they tumble down the road as solid boxes.
//! They are for show: they never slow a car or move the ball.

use bevy::prelude::*;
use sim::{CarKind, Road, wrap};

use crate::{
    Burst, Game,
    art::{Rgb, Shape},
    garage::{TAN, bag},
    scene::{self, ACCENT, Draw, PlayerCar, TEAL},
    track::{at, facing},
};

/// A little heavier than real, like the ball's, so things come down in time to be seen.
const GRAVITY: f32 = 13.0;
const STEP: f32 = 1.0 / 240.0;
/// Acceleration in m/s^2 that a strap can take. Braking and cornering stay below it.
const STRAP: f32 = 17.0;
/// A sudden change of speed (m/s) that snaps a strap at once.
const JOLT: f32 = 5.5;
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
}

/// One thing on a car: what it is, its middle in the car's own space, and half its size.
#[derive(Clone, Copy)]
struct Thing {
    look: Look,
    home: Vec3,
    half: Vec3,
}

fn things(kind: CarKind) -> Vec<Thing> {
    let thing = |look, home: [f32; 3], size: [f32; 3]| Thing {
        look,
        home: home.into(),
        half: Vec3::from(size) / 2.0,
    };
    let h = kind.spec().height;
    match kind {
        CarKind::Pickup => vec![
            thing(Look::Hay(ACCENT), [-0.38, 0.99, 1.6], [0.62, 0.48, 0.95]),
            thing(Look::Hay(0xDFA02A), [0.36, 0.99, 1.85], [0.62, 0.48, 0.95]),
            thing(Look::Hay(0xE8AC34), [-0.05, 1.47, 1.72], [0.62, 0.48, 0.95]),
        ],
        CarKind::Bus => vec![
            thing(Look::Box(0xC65A3A), [-0.45, h + 0.25, 2.3], [0.85, 0.5, 1.1]),
            thing(Look::Box(0x5C8FB8), [0.42, h + 0.2, 1.9], [0.75, 0.4, 0.8]),
            thing(Look::Box(TAN), [-0.3, h + 0.18, 0.9], [0.95, 0.36, 0.9]),
            thing(Look::Board, [0.5, h + 0.16, -0.4], [0.48, 0.1, 3.2]),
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
    // They travel upside down, with the fin up.
    let (a, b, c) = (Vec3::new(0.0, half.y, half.z * 0.62), Vec3::new(0.0, half.y, half.z * 0.86), Vec3::new(0.0, half.y + 0.14, half.z * 0.92));
    m.tri(a, b, c, stripe).tri(c, b, a, stripe);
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
        Look::Clubs(color) => bag(m, c - Vec3::Y * thing.half.y, color),
    }
}

/// Adds everything in its place, for cars that are only looked at.
pub fn load(m: &mut Shape, kind: CarKind) {
    for thing in things(kind) {
        draw(m, &thing, thing.home);
    }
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

/// Across and along the road for a place in the world, starting from a guess.
fn on_road(road: Road, place: Vec3, mut s: f32) -> (f32, f32) {
    let mut x = 0.0;
    for _ in 0..3 {
        let local = facing(road, s, 0.0).inverse() * (place - at(road, 0.0, 0.0, s));
        (x, s) = (local.x, s - local.z);
    }
    (x, s)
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
        self.place += self.velocity * dt;
        self.turn = (Quat::from_scaled_axis(self.spin * dt) * self.turn).normalize();
        let (x, s) = on_road(road, self.place, self.s);
        self.s = s;
        let across = facing(road, s, 0.0) * Vec3::X;
        let mut landed = 0.0_f32;
        for i in 0..8 {
            let sign = |bit: i32| if i & bit == 0 { -1.0 } else { 1.0 };
            let arm = self.turn * (half * Vec3::new(sign(1), sign(2), sign(4)));
            let point = self.place + arm;
            let floor = crate::courses::floor(road, x + arm.dot(across), s);
            if point.y < floor {
                landed = landed.max(-self.velocity.y);
                self.push(half, arm, Vec3::Y, floor - point.y, Vec3::ZERO);
            }
            // The walls keep in whatever does not fly over them.
            let side = x.signum();
            let (edge, way) = road.wall(side, s);
            let out = ((x + arm.dot(across)).abs() - edge) * way.cos();
            if (0.0..0.6).contains(&out) && x.abs() < edge && point.y < WALL {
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
fn ride(thing: &Thing, state: &mut State, now: &Ride, before: &Ride, dt: f32) -> bool {
    let State::Tied(offset, speed, wear) = state else { return false };
    let change = now.velocity - before.velocity;
    let arm = now.pose.rotation * thing.home;
    // What it feels: the car pulling away under it, and being swung round.
    let pull = -change / dt + arm.with_y(0.0) * now.spin * now.spin;
    let felt = now.pose.rotation.inverse() * pull;
    *speed += (felt * 0.55 - *offset * 420.0 - *speed * 18.0) * dt;
    *offset = (*offset + *speed * dt).clamp_length_max(0.09);
    // Each strap is a little different, so not everything goes at once.
    let own = 0.85 + 0.3 * crate::art::scatter((thing.home.x * 97.0) as i32, (thing.home.z * 89.0) as i32);
    let strain = pull.length().min(60.0) / (STRAP * own);
    *wear = (*wear + (strain - 1.0).max(0.0) * dt * 1.6).min(1.0);
    if *wear < 1.0 && change.length() < JOLT * own {
        return false;
    }
    let jolt = change.clamp_length_max(24.0);
    *state = State::Free(Tumble {
        place: now.pose.transform_point(thing.home + *offset) + Vec3::Y * 0.06,
        turn: now.pose.rotation,
        // Keeps going the way it was, and hops as the strap lets go.
        velocity: before.velocity + Vec3::Y * (1.2 + jolt.length() * 0.22) * own
            + Vec3::Y.cross(arm) * before.spin,
        spin: Vec3::Y * now.spin + Vec3::Y.cross(-jolt).clamp_length_max(20.0) * 0.35 * own,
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
    kind: Option<CarKind>,
    things: Vec<(Thing, State)>,
    before: Option<Ride>,
    /// Course time at the last look, to notice a new round.
    time: f32,
    left: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, carry.after(Draw));
}

fn carry(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut game: ResMut<Game>,
    look: Res<scene::Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    car: Query<&Visibility, (With<PlayerCar>, Without<Piece>)>,
    mut pieces: Query<(Entity, &Piece, &mut Transform, &mut Visibility)>,
    mut hold: Local<Hold>,
) {
    let game = &mut *game;
    let (w, hold) = (&game.world, &mut *hold);
    let kind = w.car.kind;
    if hold.kind != Some(kind) || w.time < hold.time {
        let changed = hold.kind != Some(kind);
        hold.kind = Some(kind);
        hold.before = None;
        hold.things =
            things(kind).into_iter().map(|t| (t, State::Tied(Vec3::ZERO, Vec3::ZERO, 0.0))).collect();
        if changed {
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
    let pose = scene::pose(w);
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
            if ride(thing, state, &now, &before, dt) && matches!(thing.look, Look::Hay(_)) {
                bursts.push(Burst::Pileup(w.car.x, w.car.s, 6.0));
            }
        }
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
                    || t.place.y - reach > *height {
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
                visible.set_if_neq(if f.place.y < -4.0 { Visibility::Hidden } else { Visibility::Inherited });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn riding(speed: f32, spin: f32) -> Ride {
        Ride { pose: Transform::default(), velocity: Vec3::NEG_Z * speed, spin }
    }

    /// Drives for a while and counts what came loose.
    fn lost(kind: CarKind, seconds: f32, ride_at: impl Fn(f32) -> Ride) -> usize {
        things(kind)
            .iter()
            .filter(|thing| {
                let mut state = State::Tied(Vec3::ZERO, Vec3::ZERO, 0.0);
                (1..(seconds / DT) as i32).any(|i| {
                    let t = i as f32 * DT;
                    ride(thing, &mut state, &ride_at(t), &ride_at(t - DT), DT)
                })
            })
            .count()
    }

    #[test]
    fn straps_hold_until_something_wild_happens() {
        for kind in [CarKind::Pickup, CarKind::Bus, CarKind::GolfCart] {
            let all = things(kind).len();
            // The hardest braking any of them can do.
            assert_eq!(lost(kind, 3.0, |t| riding(60.0 - 14.0 * t, 0.0)), 0, "{kind:?} brakes");
            assert_eq!(lost(kind, 1.0, |t| riding(20.0, if t > 0.71 { 0.0 } else { 1.0 })), 0, "{kind:?} turns");
            assert_eq!(lost(kind, 1.0, |t| riding(if t > 0.51 { 38.0 } else { 40.0 }, 0.0)), 0, "{kind:?} is nudged");
            let hit = lost(kind, 1.0, |t| riding(if t > 0.51 { 10.0 } else { 40.0 }, 0.0));
            assert_eq!(hit, all, "{kind:?} crashes");
        }
        assert!(lost(CarKind::Pickup, 4.0, |_| riding(12.0, 4.4)) > 0, "spinning like mad");
    }

    #[test]
    fn loose_things_tumble_and_come_to_rest_on_the_ground() {
        for (i, thing) in [CarKind::Pickup, CarKind::Bus, CarKind::GolfCart].into_iter().flat_map(things).enumerate() {
            for road in Road::ALL {
                let s = 300.0;
                let mut t = Tumble {
                    place: at(road, 4.0, 2.5, s),
                    turn: facing(road, s, 0.3),
                    velocity: facing(road, s, 0.25 * i as f32 - 0.5) * Vec3::new(0.0, 3.0, -35.0),
                    spin: Vec3::new(4.0, 2.0, -3.0),
                    s,
                    seconds: 0.0,
                    safe: 0.0,
                };
                let mut turned = 0.0;
                for _ in 0..(14.0 / STEP) as i32 {
                    t.step(thing.half, road, STEP);
                    turned += t.spin.length() * STEP;
                    assert!(t.place.is_finite() && t.velocity.length() < 60.0);
                }
                let (x, s) = on_road(road, t.place, t.s);
                let floor = crate::courses::floor(road, x, s);
                let height = t.place.y - floor;
                assert!(turned > 3.0, "slid without tumbling: {turned}");
                assert!(t.velocity.length() < 0.5, "still going at {:?}", t.velocity);
                assert!((0.0..thing.half.length() + 0.1).contains(&height), "rests at {height}");
            }
        }
    }
}
