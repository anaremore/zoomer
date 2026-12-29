//! Small figures that move by themselves: the buddies on the roof and what wobbles on the
//! dashboard. A doll is a table of parts that hang on each other, and one function that
//! says how they are turned at a moment. Everything else follows from there.

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};
use sim::CarKind;

use crate::{art::Shape, people::Character};

/// Who a doll may look like, and what it may count.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cast {
    pub me: Character,
    /// The last one they beat, if there was one.
    pub rival: Option<Character>,
    /// How often they cut up traffic.
    pub cuts: u32,
    /// The bike that it stands on, where it needs something under its feet.
    pub rides: Option<CarKind>,
}

/// One part: what it hangs on, where, and its shape around that point.
pub struct Bone {
    pub on: Option<usize>,
    pub at: Vec3,
    pub draw: fn(&mut Shape, &Cast),
}

pub const fn root(x: f32, y: f32, z: f32, draw: fn(&mut Shape, &Cast)) -> Bone {
    Bone { on: None, at: Vec3::new(x, y, z), draw }
}

/// `on` comes earlier in the table.
pub const fn bone(on: usize, x: f32, y: f32, z: f32, draw: fn(&mut Shape, &Cast)) -> Bone {
    Bone { on: Some(on), at: Vec3::new(x, y, z), draw }
}

/// Stands on y = 0 and looks to -z, like the cars and the people.
pub struct Doll {
    pub bones: &'static [Bone],
    pub pose: fn(&Feel, &mut Joints),
}

/// What a doll knows of the moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    /// Its own seconds.
    pub t: f32,
    /// Beats of the music so far.
    pub beat: f32,
    /// How far it is swung, in radians: to the right, and backwards.
    pub lean: Vec2,
    /// How fast that changes.
    pub swing: Vec2,
    /// How fast the car is, 0..1.
    pub speed: f32,
    /// Holds on because of the wind, 0..1.
    pub low: f32,
    /// Just missed something, 1 falling to 0.
    pub fear: f32,
    /// It is over and they made it, 0..1.
    pub joy: f32,
    /// Off the car, turning through the air.
    pub flying: bool,
    /// Seconds since the ball was hit.
    pub hit: f32,
    /// Seconds since it last cried out.
    pub cry: f32,
}

impl Default for Feel {
    fn default() -> Self {
        Self {
            t: 0.0,
            beat: 0.0,
            lean: Vec2::ZERO,
            swing: Vec2::ZERO,
            speed: 0.0,
            low: 0.0,
            fear: 0.0,
            joy: 0.0,
            flying: false,
            hit: 99.0,
            cry: 99.0,
        }
    }
}

/// How every part is moved, on top of where it hangs.
pub struct Joints(Vec<Transform>);

impl Joints {
    pub fn turn(&mut self, i: usize, by: Quat) -> &mut Self {
        self.0[i].rotation = by;
        self
    }

    /// Around x, then z: nodding forward and leaning to the right are positive.
    pub fn tilt(&mut self, i: usize, nod: f32, side: f32) -> &mut Self {
        self.turn(i, Quat::from_rotation_z(-side) * Quat::from_rotation_x(-nod))
    }

    pub fn shift(&mut self, i: usize, by: Vec3) -> &mut Self {
        self.0[i].translation = by;
        self
    }

    pub fn size(&mut self, i: usize, size: Vec3) -> &mut Self {
        self.0[i].scale = size;
        self
    }

    /// Taller and thinner, or the other way round.
    pub fn stretch(&mut self, i: usize, by: f32) -> &mut Self {
        let wide = 1.0 / by.max(0.2).sqrt();
        self.size(i, Vec3::new(wide, by, wide))
    }
}

impl Doll {
    /// Every part where it hangs at this moment, from its parent.
    fn places(&self, feel: &Feel) -> impl Iterator<Item = Transform> {
        let mut joints = Joints(vec![Transform::IDENTITY; self.bones.len()]);
        (self.pose)(feel, &mut joints);
        joints.0.into_iter().zip(self.bones).map(|(mut joint, bone)| {
            joint.translation += bone.at;
            joint
        })
    }

    /// All of it at a moment, as one shape.
    #[cfg(test)]
    pub fn figure(&self, cast: &Cast, feel: &Feel) -> Shape {
        let (mut all, mut world) = (Shape::new(), Vec::<Transform>::new());
        for (bone, place) in self.bones.iter().zip(self.places(feel)) {
            let place = bone.on.map_or(place, |i| world[i] * place);
            let mut limb = Shape::new();
            (bone.draw)(&mut limb, cast);
            all.add(&limb, place);
            world.push(place);
        }
        all
    }
}

/// A doll in the world. Change `feel` and it moves.
#[derive(Component)]
pub struct Puppet {
    doll: &'static Doll,
    limbs: Vec<Entity>,
    pub feel: Feel,
}

pub fn spawn<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ink: &Handle<M>,
    doll: &'static Doll,
    cast: &Cast,
    small: bool,
    layer: usize,
) -> Entity {
    let feel = Feel::default();
    let body = commands.spawn((Transform::default(), Visibility::default())).id();
    let mut limbs: Vec<Entity> = Vec::new();
    for (bone, place) in doll.bones.iter().zip(doll.places(&feel)) {
        let mut shape = Shape::new();
        (bone.draw)(&mut shape, cast);
        let on = bone.on.map_or(body, |i| limbs[i]);
        let mut limb = commands.spawn((
            Mesh3d(meshes.add(shape.build())),
            MeshMaterial3d(ink.clone()),
            place,
            RenderLayers::layer(layer),
            ChildOf(on),
        ));
        if small {
            // Too small for a shadow that anybody would see.
            limb.insert(NotShadowCaster);
        }
        limbs.push(limb.id());
    }
    if let Some(kind) = cast.rides && let Some(foot) = crate::bikes::stand(kind) {
        let place = Transform::from_matrix(super::dash(kind, true).to_matrix().inverse()).with_translation(Vec3::ZERO);
        commands.spawn((Mesh3d(meshes.add(foot.build())), MeshMaterial3d(ink.clone()), place, RenderLayers::layer(layer), NotShadowCaster, ChildOf(body)));
    }
    commands.entity(body).insert(Puppet { doll, limbs, feel });
    body
}

/// Moves the limbs of every doll that can be seen.
pub fn act(dolls: Query<(&Puppet, &Visibility)>, mut limbs: Query<&mut Transform>) {
    for (puppet, visible) in &dolls {
        if *visible == Visibility::Hidden {
            continue;
        }
        for (place, limb) in puppet.doll.places(&puppet.feel).zip(&puppet.limbs) {
            if let Ok(mut at) = limbs.get_mut(*limb) {
                at.set_if_neq(place);
            }
        }
    }
}

/// A weight on a spring: what a car does to it is what it feels.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub at: Vec2,
    pub speed: Vec2,
    /// Swings a second, and how quickly they die down: 1 is not a single one.
    pub quick: f32,
    pub damp: f32,
}

impl Spring {
    pub const fn new(quick: f32, damp: f32) -> Self {
        Self { at: Vec2::ZERO, speed: Vec2::ZERO, quick, damp }
    }

    /// `rest` is where it would come to stand, in radians, and `most` how far it can go.
    pub fn step(&mut self, rest: Vec2, most: f32, dt: f32) {
        const STEP: f32 = 1.0 / 240.0;
        let w = self.quick * std::f32::consts::TAU;
        let steps = (dt / STEP).ceil().clamp(1.0, 24.0);
        let dt = dt.min(0.1) / steps;
        for _ in 0..steps as u32 {
            self.speed += ((rest - self.at) * w * w - self.speed * 2.0 * self.damp * w) * dt;
            self.speed = self.speed.clamp_length_max(40.0);
            self.at += self.speed * dt;
            let far = self.at.length();
            if far > most {
                // Against the stop, with a little bounce.
                let out = self.at / far;
                self.at = out * most;
                self.speed -= out * self.speed.dot(out).max(0.0) * 1.3;
            }
        }
        if !self.at.is_finite() || !self.speed.is_finite() {
            (self.at, self.speed) = (Vec2::ZERO, Vec2::ZERO);
        }
    }

    pub fn kick(&mut self, by: Vec2) {
        self.speed = (self.speed + by).clamp_length_max(30.0);
    }
}
