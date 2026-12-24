//! The strips in the doorway of the car wash. They hang there, each for itself, and whatever drives, rolls or walks
//! through pushes them aside. Only a picture: nothing is any slower for it.

use sim::BACKSTOP;

use super::*;
use crate::{Game, art::Ink, net::Session, scene::{Eye, Ground}};

const COUNT: usize = 46;
/// Joints of each one, and how high its rail hangs.
const JOINTS: usize = 8;
const RAIL: f32 = 6.2;
const HALF: f32 = 0.21;
/// How far from the camera they still bother.
const NEAR: f32 = 160.0;
const STEP: f32 = 1.0 / 120.0;

/// One of them: how far apart its joints are, and where those are and were, up and out of the doorway.
struct Strip {
    x: f32,
    link: f32,
    now: [Vec2; JOINTS],
    was: [Vec2; JOINTS],
}

#[derive(Component)]
pub struct Strips {
    all: Vec<Strip>,
    home: Transform,
    /// Time that no step was made for yet.
    left: f32,
}

/// Something that pushes: its middle on the ground, and half its size. It is as round as the back of a turtle.
struct Push {
    at: Vec3,
    half: Vec3,
}

fn hang(i: usize) -> Strip {
    let half = sim::HALF_ROAD + 0.1;
    let x = mix(-half, half, i as f32 / (COUNT - 1) as f32);
    let link = (RAIL - 0.35 - rand(i as i32, 5) * 0.25) / (JOINTS - 1) as f32;
    let now = std::array::from_fn(|k| Vec2::new(-0.1, RAIL - k as f32 * link));
    Strip { x, link, now, was: now }
}

impl Strip {
    fn step(&mut self, i: usize, time: f32, pushes: &[Push]) {
        // A little wind, so that they are never quite still.
        let wind = (time * 0.9 + i as f32 * 0.35).sin() * 0.5 + (time * 0.37 + i as f32 * 1.3).sin() * 0.3;
        for k in 1..JOINTS {
            // No faster than something so light gets in air.
            let speed = ((self.now[k] - self.was[k]) * 0.985).clamp_length_max(16.0 * STEP);
            self.was[k] = self.now[k];
            self.now[k] += speed + Vec2::new(wind, -9.8) * STEP * STEP;
        }
        for _ in 0..6 {
            for k in 1..JOINTS {
                let way = self.now[k] - self.now[k - 1];
                let off = way.normalize_or(Vec2::NEG_Y) * (way.length() - self.link);
                // The rail holds the first one.
                if k == 1 {
                    self.now[k] -= off;
                } else {
                    self.now[k - 1] += off * 0.5;
                    self.now[k] -= off * 0.5;
                }
            }
            for push in pushes {
                let beside = (self.x - push.at.x) / (push.half.x + HALF);
                if beside.abs() >= 1.0 {
                    continue;
                }
                let round = (1.0 - beside.powi(4)).sqrt();
                let size = Vec2::new(push.half.z, push.half.y) * round;
                for p in &mut self.now[1..] {
                    let from = (*p - Vec2::new(push.at.z, push.at.y)) / size;
                    let far = from.length();
                    if far < 1.0 {
                        *p = Vec2::new(push.at.z, push.at.y) + from / far.max(0.05) * size;
                    }
                }
            }
            self.now.iter_mut().for_each(|p| p.y = p.y.max(0.03));
        }
    }

    fn draw(&self, m: &mut Shape, i: usize) {
        let color = [0x5C8FB8, MINT, 0x5C8FB8, CREAM][i % 4];
        let p = |k: usize, side: f32| v(self.x + side * HALF, self.now[k].y, self.now[k].x);
        for k in 1..JOINTS {
            let q = [p(k, -1.0), p(k, 1.0), p(k - 1, 1.0), p(k - 1, -1.0)];
            m.quad(q[0], q[1], q[2], q[3], color).quad(q[3], q[2], q[1], q[0], color);
        }
    }
}

fn draw(all: &[Strip]) -> Mesh {
    let mut m = Shape::new();
    all.iter().enumerate().for_each(|(i, strip)| strip.draw(&mut m, i));
    m.build()
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let all: Vec<Strip> = (0..COUNT).map(hang).collect();
    let home = stand(0.0, 0.0, BACKSTOP, 0.0);
    commands.spawn((tag, Mesh3d(meshes.add(draw(&all))), MeshMaterial3d(ink.clone()), home, bevy::camera::visibility::NoFrustumCulling, Strips { all, home, left: 0.0 }));
}

/// Everything near the doorway that is not a picture itself.
fn pushes(game: &Game, session: &Session, home: &Transform) -> Vec<Push> {
    let w = &game.world;
    let back = home.compute_affine().inverse();
    let mut all = Vec::new();
    let mut add = |x: f32, y: f32, s: f32, turn: f32, (wide, high, long): (f32, f32, f32)| {
        if (s - BACKSTOP).abs() > 12.0 {
            return;
        }
        // One that goes through sideways is as wide as it is long.
        let (sin, cos) = (turn.sin().abs(), turn.cos().abs());
        let half = v(wide * cos + long * sin, high, long * cos + wide * sin);
        all.push(Push { at: back.transform_point3(at(ROAD, x, y, s)), half });
    };
    let size = |kind: sim::CarKind| {
        let spec = kind.spec();
        (spec.half_width, spec.height, spec.half_length + 0.1)
    };
    const PERSON: (f32, f32, f32) = (0.35, 1.8, 0.35);
    match &w.foot {
        Some(f) => add(f.x, f.y, f.s, 0.0, PERSON),
        None => add(w.car.x, w.car.fall.y, w.car.s, w.car.yaw + w.car.drift, size(w.car.kind)),
    }
    for r in &session.remotes {
        let what = if r.foot.is_some() { PERSON } else { size(r.kind) };
        add(r.car.x, r.car.y + r.up, r.car.s, r.yaw + r.drift, what);
    }
    for (i, one) in w.traffic.vehicles.iter().enumerate() {
        if let Some(b) = w.vehicle(i) {
            let (_, high, _) = one.kind.size();
            add(b.x, b.y, b.s, b.yaw, (b.half_width, high, b.half_length));
        }
    }
    let ball = sim::BALL_RADIUS;
    for p in std::iter::once(w.ball.pos).filter(|_| w.mode == Mode::Golf).chain(w.guests.iter().map(|g| g.ball.pos)) {
        add(p.x, p.y, p.s, 0.0, (ball, ball, ball));
    }
    all
}

pub fn swing(
    time: Res<Time>,
    game: Res<Game>,
    session: Res<Session>,
    eye: Single<&Transform, (With<Eye>, Without<Strips>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut strips: Query<(&mut Strips, &Mesh3d)>,
) {
    if game.paused || game.world.road != ROAD {
        return;
    }
    for (mut it, mesh) in &mut strips {
        if it.home.translation.distance_squared(eye.translation) > NEAR * NEAR {
            continue;
        }
        let pushes = pushes(&game, &session, &it.home);
        it.left = (it.left + time.delta_secs()).min(0.1);
        while it.left >= STEP {
            it.left -= STEP;
            let now = time.elapsed_secs();
            it.all.iter_mut().enumerate().for_each(|(i, strip)| strip.step(i, now, &pushes));
        }
        _ = meshes.insert(&mesh.0, draw(&it.all));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They part for a car, however fast it is, and hang straight again after it.
    #[test]
    fn strips_part_for_a_car_and_come_back() {
        for speed in [3.0, 25.0, 90.0] {
            let mut strip = hang(COUNT / 2);
            let mut most = 0.0f32;
            for i in 0..(120.0 * (12.0 / speed + 14.0)) as i32 {
                let t = i as f32 * STEP;
                let car = Push { at: v(strip.x, 0.0, 6.0 - t * speed), half: v(0.9, 1.4, 2.3) };
                strip.step(0, t, &[car]);
                most = most.max(strip.now[JOINTS - 1].x.abs());
                assert!(strip.now.iter().all(|p| p.is_finite() && p.y <= RAIL + 0.5), "{speed}");
            }
            let end = strip.now[JOINTS - 1];
            assert!(most > 0.8 && end.x.abs() < 0.9 && end.y < 1.2, "{speed}: {most} {end}");
        }
    }
}
