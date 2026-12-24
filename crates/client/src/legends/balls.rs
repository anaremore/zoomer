//! The two golf balls that hang in the windscreen of the Shot Caller, where others have dice. They swing when it brakes,
//! turns or hops, click against each other, and stop at the glass.

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};

use super::drivers::Star;
use crate::{
    art::Shape,
    clips::Cast,
    net::view::Ghost,
    scene::{Draw, Look, PAINT},
    shade::Glow,
};

/// Where both strings are tied, in the car's own space.
const HOOK: Vec3 = Vec3::new(0.0, 1.225, -0.285);
/// How long they are, to the middle of each ball.
const STRINGS: [f32; 2] = [0.185, 0.225];
const RADIUS: f32 = 0.045;
/// A place on the glass, and which way it looks: at the driver.
const GLASS: (Vec3, Vec3) = (Vec3::new(0.0, 1.24, -0.32), Vec3::new(0.0, -0.61, 0.793));
const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);
/// How much of its speed a ball keeps after a second in the air.
const KEEPS: f32 = 0.55;
/// The most that a car can pull at them. More than that is one that was put somewhere else.
const MOST: f32 = 45.0;
const STEP: f32 = 1.0 / 240.0;

/// Seen from the hook, but turned like the world, or a car on its roof would have them hang upwards.
#[derive(Component)]
struct Hung {
    at: [Vec3; 2],
    moves: [Vec3; 2],
    /// Where the hook was, and how fast it went.
    hook: Option<(Vec3, Option<Vec3>)>,
}

impl Default for Hung {
    fn default() -> Self {
        Self { at: [Vec3::new(-0.05, -0.17, 0.0), Vec3::new(0.05, -0.21, 0.0)], moves: default(), hook: None }
    }
}

/// One of the two, or its string.
#[derive(Component)]
enum Part {
    Ball(usize),
    String(usize),
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (hang, swing).chain().after(Draw).in_set(Cast));
}

fn hang(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    look: Res<Look>,
    glows: Query<(&Glow, &ChildOf, Option<&RenderLayers>), Changed<Glow>>,
    vehicles: Query<(Option<&Children>, Option<&MeshMaterial3d<Ghost>>)>,
    hung: Query<(), With<Hung>>,
) {
    for (glow, on, layers) in &glows {
        let Ok((parts, ghost)) = vehicles.get(on.parent()) else { continue };
        let old = parts.and_then(|all| all.iter().find(|c| hung.contains(*c)));
        let wants = glow.bass().is_some_and(|rig| rig.is_caller());
        // The car of another player stays the same entity whatever they drive.
        if let Some(old) = old.filter(|_| !wants) {
            commands.entity(old).despawn();
        }
        if old.is_some() || !wants {
            continue;
        }
        let place = commands.spawn((Hung::default(), Transform::from_translation(HOOK), Visibility::default(), ChildOf(on.parent()))).id();
        for i in 0..2 {
            let (mut ball, mut string) = (Shape::new(), Shape::new());
            ball.sphere(Vec3::ZERO, Vec3::splat(RADIUS), (6, 9), |i, j| if (i + j) % 2 == 0 { PAINT } else { 0xD8D2E4 });
            string.rod(Vec3::ZERO, Vec3::NEG_Y, 0.005, 3, PAINT);
            for (part, shape) in [(Part::Ball(i), ball), (Part::String(i), string)] {
                let mut it = commands.spawn((part, Mesh3d(meshes.add(shape.build())), Transform::default(), NotShadowCaster, ChildOf(place)));
                if let Some(layers) = layers {
                    it.insert(layers.clone());
                }
                match ghost {
                    Some(skin) => it.insert(skin.clone()),
                    None => it.insert(MeshMaterial3d(look.ink.clone())),
                };
            }
        }
    }
}

type Vehicle = (&'static Transform, Option<&'static Star>);

fn swing(
    time: Res<Time>,
    vehicles: Query<Vehicle, (Without<Hung>, Without<Part>)>,
    mut hung: Query<(&mut Hung, &mut Transform, &ChildOf, &Children), Without<Part>>,
    mut parts: Query<(&Part, &mut Transform), Without<Hung>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (mut it, mut place, on, children) in &mut hung {
        let Ok((car, star)) = vehicles.get(on.parent()) else { continue };
        // The one in traffic hops without its wheels.
        let body = star.and_then(Star::shell).and_then(|(body, _)| vehicles.get(body).ok()).map_or(Transform::IDENTITY, |(t, _)| *t);
        *place = body * Transform::from_translation(HOOK);
        let hook = *car * *place;
        it.pull(hook.translation, hook.rotation, dt);
        let back = hook.rotation.inverse();
        for child in children {
            let Ok((part, mut t)) = parts.get_mut(*child) else { continue };
            match *part {
                Part::Ball(i) => *t = Transform::from_translation(back * it.at[i]).with_rotation(along(back * it.at[i])),
                Part::String(i) => {
                    let at = back * it.at[i];
                    *t = Transform::from_rotation(along(at)).with_scale(Vec3::new(1.0, at.length().max(0.01), 1.0));
                }
            }
        }
    }
}

fn along(at: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::NEG_Y, at.normalize_or(Vec3::NEG_Y))
}

impl Hung {
    /// The hook is there now, on a car that is turned like that.
    fn pull(&mut self, hook: Vec3, turned: Quat, dt: f32) {
        let speed = self.hook.map(|(was, _)| (hook - was) / dt);
        let before = self.hook.and_then(|(_, speed)| speed);
        let mut pulled = Vec3::ZERO;
        let mut smooth = speed;
        if let (Some(now), Some(was)) = (speed, before) {
            let change = now - was;
            if change.length() < 60.0 {
                // Pictures are not all equally far apart, which must not shake them.
                let step = change * (1.0 - (-dt / 0.05).exp());
                smooth = Some(was + step);
                pulled = (step / dt).clamp_length_max(MOST);
            }
        }
        self.hook = Some((hook, smooth));
        let steps = (dt / STEP).ceil().clamp(1.0, 24.0);
        for _ in 0..steps as usize {
            self.step(GRAVITY - pulled, turned, (dt / steps).min(STEP * 2.0));
        }
    }

    fn step(&mut self, falls: Vec3, turned: Quat, dt: f32) {
        let glass = turned * GLASS.1;
        let from = (HOOK - GLASS.0).dot(GLASS.1);
        for i in 0..2 {
            let (at, moves) = (&mut self.at[i], &mut self.moves[i]);
            *moves = (*moves + falls * dt) * KEEPS.powf(dt);
            *at += *moves * dt;
            let near = from + at.dot(glass) - RADIUS;
            if near < 0.0 {
                *at -= glass * near;
                *moves -= glass * (moves.dot(glass).min(0.0) * 1.4);
            }
        }
        let way = self.at[1] - self.at[0];
        let (far, way) = (way.length(), way.normalize_or(turned * Vec3::X));
        if far < RADIUS * 2.0 {
            let push = way * (RADIUS * 2.0 - far) / 2.0;
            self.at[0] -= push;
            self.at[1] += push;
            let meets = (self.moves[1] - self.moves[0]).dot(way).min(0.0);
            self.moves[0] += way * meets * 0.8;
            self.moves[1] -= way * meets * 0.8;
        }
        for (i, long) in STRINGS.into_iter().enumerate() {
            // A string pulls, but never pushes.
            let (far, out) = (self.at[i].length(), self.at[i].normalize_or(Vec3::NEG_Y));
            if far > long {
                self.at[i] = out * long;
                self.moves[i] -= out * self.moves[i].dot(out).max(0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_swing_when_the_car_brakes_and_come_to_rest() {
        let mut it = Hung::default();
        let (mut z, mut speed) = (0.0f32, 40.0f32);
        let (mut most, dt) = (0.0f32, 1.0 / 60.0);
        for frame in 0..900 {
            // Two seconds along, two on the brakes, and then it stands.
            if frame >= 120 {
                speed = (speed - 20.0 * dt).max(0.0);
            }
            z -= speed * dt;
            it.pull(Vec3::new(0.0, 1.0, z), Quat::IDENTITY, dt);
            assert!(it.at.iter().zip(STRINGS).all(|(p, long)| p.is_finite() && p.length() < long + 1e-3));
            if frame > 120 {
                most = most.min(it.at[1].z);
            }
        }
        // Forward, up to the glass.
        assert!(most < -0.05, "{most}");
        assert!(it.moves.iter().all(|m| m.length() < 0.05), "{:?}", it.moves);
        assert!(it.at[0].distance(it.at[1]) > RADIUS * 1.98 && it.at.iter().all(|p| p.y < -0.15), "{:?}", it.at);
    }
}
