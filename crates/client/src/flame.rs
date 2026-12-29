//! The fire out of the exhausts of whoever boosts: our own car, and those of the others.
//!
//! Besides the one in the game there are three to choose from, see `Cut`. They are for pictures only so far: `fire=` in a
//! list for `--postcards` picks one.

use std::sync::atomic::{AtomicU8, Ordering};

use bevy::{asset::RenderAssetUsages, camera::visibility::NoFrustumCulling, light::NotShadowCaster, mesh::{Indices, PrimitiveTopology}, prelude::*};
use sim::{CarKind, Twist};

use crate::{
    Game,
    art::{Rgb, Shape, linear, scatter},
    clips::Cast,
    emotes::cars::{self, Shows, Trick},
    garage,
    net::Session,
    scene::Draw,
    settings::Settings,
};

/// Its length next to the model. With a boost that never runs out it is a sight of its own.
const USUAL: f32 = 0.8;
const ENDLESS: f32 = 1.5;
/// It shoots out this much longer at first, and takes about this many seconds to settle.
const BURST: (f32, f32) = (0.8, 0.12);
/// Seconds until it is gone.
const DIES: f32 = 0.09;

pub fn plugin(app: &mut App) {
    app.init_resource::<Fire>().add_systems(Update, (burn, redraw, warm).chain().after(Draw).in_set(Cast));
}

#[derive(Resource)]
pub struct Fire(Handle<Mesh>);

/// One exhaust.
#[derive(Component)]
pub struct Flame {
    /// Nobody for our own car, or an index into `Session::remotes`.
    whose: Option<usize>,
    /// Left (-1) or right (1).
    side: f32,
    /// Seconds that it has burned, and how much of it is there.
    burned: f32,
    lit: f32,
    /// How it is drawn now.
    pose: Pose,
    /// Which way the vehicle looked last, and how fast that changes.
    way: f32,
    turns: f32,
}

impl FromWorld for Fire {
    fn from_world(world: &mut World) -> Self {
        Self(world.resource_mut::<Assets<Mesh>>().add(jet().build()))
    }
}

/// Both of a vehicle, made of what it is made of.
pub fn pair<M: Material>(whose: Option<usize>, fire: &Fire, skin: &Handle<M>) -> [impl Bundle + use<M>; 2] {
    [-1.0, 1.0].map(|side| {
        let flame = Flame { whose, side, burned: 0.0, lit: 0.0, pose: Pose::default(), way: 0.0, turns: 0.0 };
        (flame, Mesh3d(fire.0.clone()), MeshMaterial3d(skin.clone()), Transform::from_scale(Vec3::ZERO), Visibility::Inherited, NotShadowCaster)
    })
}

/// Tongues of fire, one in the middle and the others around it.
fn jet() -> Shape {
    const FIRE: [Rgb; 5] = [0xFFF3CF, 0xFFE27A, 0xF5B82E, 0xF47A2A, 0xFF1F8F];
    let mut tongues = Shape::new();
    tongues.glowing().lathe(Vec3::ZERO, &[(0.08, 0.0), (0.17, 0.2), (0.18, 0.42), (0.14, 0.72), (0.08, 1.02), (0.0, 1.45)], 8, |i| FIRE[i]);
    for i in 0..7 {
        // Each leans out its own way.
        let (a, long) = (i as f32 * 2.4, 0.55 + 0.5 * scatter(i, 77));
        let mut one = Shape::new();
        one.glowing().lathe(Vec3::ZERO, &[(0.02, 0.0), (0.075, 0.3 * long), (0.0, long)], 5, |_| FIRE[2 + i as usize % 3]);
        let lean = Quat::from_axis_angle(Vec3::new(a.cos(), 0.0, a.sin()), 0.2);
        tongues.add(&one, Transform::from_xyz(-a.sin() * 0.1, 0.18 + 0.09 * i as f32, a.cos() * 0.1).with_rotation(lean));
    }
    let mut jet = Shape::new();
    jet.add(&tongues, Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    jet
}

/// Whether there is only one exhaust, on the right.
fn has_one(kind: CarKind) -> bool {
    kind.is_bike() || matches!(kind, CarKind::Dogleg | CarKind::Pickup | CarKind::Bus)
}

fn burn(
    (game, session, settings, time, shows): (Res<Game>, Res<Session>, Res<Settings>, Res<Time>, Res<Shows>),
    mut flames: Query<(&mut Flame, &mut Transform, &mut Visibility, &ChildOf)>,
    cars: Query<&Transform, Without<Flame>>,
) {
    let cut = Cut::now();
    let (w, dt) = (&game.world, time.delta_secs());
    let usual = if w.twist == Some(Twist::FullTank) { ENDLESS } else { USUAL };
    let calm = settings.effects.strength();
    for (mut flame, mut t, mut seen, on) in &mut flames {
        let (kind, boosting) = match flame.whose {
            None => (w.car.kind, w.car.boosting),
            Some(i) => session.remotes.get(i).map_or((CarKind::Coupe, false), |r| (r.kind, r.boosting)),
        };
        if cut != Cut::Usual {
            let boosting = boosting || shows.of(on.parent(), Trick::Flames).is_some_and(cars::spits);
            let (speed, drift, left) = match flame.whose {
                None => (w.car.speed, w.car.drift, w.boost),
                // Nobody is told how much the others have left.
                Some(i) => session.remotes.get(i).map_or((0.0, 0.0, 1.0), |r| (r.car_speed, r.drift, 1.0)),
            };
            let way = cars.get(on.parent()).map_or(0.0, |car| {
                let ahead = car.rotation * Vec3::NEG_Z;
                ahead.x.atan2(-ahead.z)
            });
            flame.turn(way, dt);
            // Out of sight and not small, or motion blur makes a smear of the first picture.
            let burns = flame.goes_on(boosting, dt) && !(has_one(kind) && flame.side < 0.0);
            seen.set_if_neq(if burns { Visibility::Inherited } else { Visibility::Hidden });
            let much = if w.twist == Some(Twist::FullTank) { ENDLESS / USUAL } else { 0.62 + 0.38 * smooth(left / 0.22) };
            let fast = (speed / kind.spec().boost_top_speed).clamp(0.0, 1.0);
            flame.pose = Pose {
                time: w.time + flame.side * 0.37 + flame.whose.map_or(0.0, |i| i as f32 + 1.0) * 0.61,
                burned: flame.burned,
                gone: 1.0 - flame.lit,
                much,
                fast,
                bend: (flame.turns * 1.5 + drift * 0.9).clamp(-0.8, 0.8),
                calm,
            };
            let size = if kind.is_bike() { 0.62 } else { 1.0 };
            *t = Transform::from_translation(garage::fit(kind).exhaust * Vec3::new(flame.side, 1.0, 1.0)).with_scale(Vec3::splat(size));
            continue;
        }
        seen.set_if_neq(Visibility::Inherited);
        let boosting = boosting || shows.of(on.parent(), Trick::Flames).is_some_and(cars::spits);
        if !boosting && flame.lit == 0.0 || has_one(kind) && flame.side < 0.0 {
            t.set_if_neq(Transform::from_scale(Vec3::ZERO));
            continue;
        }
        if boosting {
            flame.burned = if flame.lit == 0.0 { 0.0 } else { flame.burned + dt };
            flame.lit = 1.0;
        } else {
            flame.lit = (flame.lit - dt / DIES).max(0.0);
        }
        // The two of a car don't flicker as one, nor do two cars.
        let phase = w.time * 47.0 + flame.side * 1.3 + flame.whose.map_or(0.0, |i| i as f32 + 1.0) * 2.1;
        let flicker = 0.14 * calm * (phase.sin() + 0.5 * (phase * 2.3).sin());
        let long = usual * (1.0 + BURST.0 * (-flame.burned / BURST.1).exp() + flicker) * flame.lit;
        let wide = (1.0 - 0.5 * flicker) * flame.lit;
        let size = if kind.is_bike() { Vec3::new(0.5, 0.5, 0.6) } else { Vec3::ONE };
        *t = Transform::from_translation(garage::fit(kind).exhaust * Vec3::new(flame.side, 1.0, 1.0))
            .with_scale(size * Vec3::new(wide, wide, long));
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Which fire is drawn.
#[derive(Clone, Copy, PartialEq)]
pub enum Cut {
    /// The one in the game.
    Usual,
    /// Three sheets of color, one in the other, with licks that run down them.
    Paper,
    /// The same colors drawn twelve times a second, and its end tears off.
    Drawn,
    /// A long blade with diamonds in it.
    Blade,
}

static CUT: AtomicU8 = AtomicU8::new(0);

impl Cut {
    pub fn pick(number: u8) {
        CUT.store(number, Ordering::Relaxed);
    }

    fn now() -> Self {
        [Self::Usual, Self::Paper, Self::Drawn, Self::Blade][usize::from(CUT.load(Ordering::Relaxed)).min(3)]
    }
}

/// All that says what a flame looks like in one picture.
#[derive(Clone, Copy, Default)]
struct Pose {
    time: f32,
    /// Seconds since it was lit, and how much of it is over once nobody boosts.
    burned: f32,
    gone: f32,
    /// How long it is next to the usual, and how fast its car is, up to 1.
    much: f32,
    fast: f32,
    /// How far its end hangs to the right, as an angle.
    bend: f32,
    calm: f32,
}

/// It begins this far inside the pipe, as `exhaust` is a little behind that.
const INTO: f32 = 0.09;
/// Seconds that the new ones take to go out: they leave the pipe first and end behind the car.
const FADES: f32 = 0.28;

impl Flame {
    /// A flame lies where its car has been, so it needs to know how that turns.
    fn turn(&mut self, way: f32, dt: f32) {
        let turned = (way - self.way + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.way = way;
        // Put somewhere else, it hasn't turned.
        if dt > 0.0 && turned.abs() < 0.3 {
            self.turns += (turned / dt - self.turns) * (1.0 - (-dt / 0.09).exp());
        }
    }

    /// Whether there is something of it to see.
    fn goes_on(&mut self, boosting: bool, dt: f32) -> bool {
        if boosting {
            self.burned = if self.lit < 0.35 { 0.0 } else { self.burned + dt };
            self.lit = 1.0;
        } else {
            self.lit = (self.lit - dt / FADES).max(0.0);
        }
        self.lit > 0.0
    }
}

/// Corners and colors of a flame that is drawn anew for every picture.
#[derive(Default)]
struct Sheet {
    corners: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

impl Sheet {
    /// A tube along `middle` with these radii at even steps, a point at the end, and a color for each step, or the last for
    /// all that follow. Turned `inside` out only its far side is drawn, so that whatever is in it stands before it, from
    /// wherever one looks, and the color shows as a rim. What is in it has to be thinner everywhere, or it comes through.
    fn tube(&mut self, middle: impl Fn(f32) -> Vec3, radii: &[f32], sides: u32, inside: bool, colors: &[Rgb]) {
        let last = radii.len() - 1;
        let start = self.corners.len() as u32;
        let mut ring = |i: usize, color: Rgb| {
            let (first, at) = (self.corners.len() as u32, middle(i as f32 / last as f32));
            for j in 0..sides {
                // Four stand on a corner, as diamonds do.
                let a = (j as f32 + if sides == 4 { 0.0 } else { 0.5 }) / sides as f32 * std::f32::consts::TAU;
                self.corners.push(at + Vec3::new(a.cos(), a.sin(), 0.0) * radii[i]);
                self.colors.push(linear(color, 0.0));
            }
            first
        };
        let bands: Vec<(u32, u32)> = (0..last)
            .map(|i| {
                let color = colors[i.min(colors.len() - 1)];
                (ring(i, color), ring(i + 1, color))
            })
            .collect();
        let mut face = |a: u32, b: u32, c: u32| self.faces.extend(if inside { [a, c, b] } else { [a, b, c] });
        for (n, (low, high)) in bands.into_iter().enumerate() {
            for j in 0..sides {
                let next = (j + 1) % sides;
                if n + 1 < last {
                    face(low + j, low + next, high + next);
                }
                face(low + j, if n + 1 < last { high + next } else { low + next }, high + j);
            }
        }
        // The end at the pipe is closed.
        for j in 1..sides - 1 {
            face(start, start + j + 1, start + j);
        }
    }

    fn mesh(self) -> Mesh {
        let normals = vec![Vec3::Y; self.corners.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.corners)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.faces))
    }
}

const PINK: Rgb = 0xFF1F8F;
const ORANGE: Rgb = 0xF47A2A;
const YELLOW: Rgb = 0xFFC93C;
const CREAM: Rgb = 0xFFF3CF;

impl Pose {
    /// How far it reaches: it shoots out, falls back a little too far and settles.
    fn long(&self) -> f32 {
        let kick = 1.0 + 0.75 * (-self.burned / 0.11).exp() * (self.burned * 13.0).cos();
        // Not there at once, or it would be a hard cut.
        let out = 0.35 + 0.65 * smooth(self.burned / 0.05);
        self.much * kick * out * (0.86 + 0.28 * self.fast)
    }

    /// Where it is so far behind the pipe. The wave runs down it, and gets wider on the way.
    fn middle(&self, z: f32, wave: f32) -> Vec3 {
        let sway = wave * z * (z * 4.6 - self.time * 21.0).sin();
        Vec3::new(sway + self.bend * z * z * 0.62, 0.05 * z * z + sway * 0.45, z)
    }

    fn draw(&self, cut: Cut) -> Mesh {
        let mut sheet = Sheet::default();
        // Once it goes out its beginning leaves the pipe, and what is left gets thin.
        let from = 0.95 * self.gone.powf(1.3) - INTO;
        let thin = (1.0 - self.gone).powf(0.55);
        let mut it = *self;
        if cut == Cut::Drawn {
            // Held for two pictures of a drawn film.
            it.time = (self.time * 12.0).floor() / 12.0;
        }
        let long = it.long() * (1.0 - 0.55 * self.gone);
        match cut {
            Cut::Blade => {
                let wave = 0.012 * self.calm;
                let tube = |sheet: &mut Sheet, z: (f32, f32), sides, radii: &[f32], inside, colors: &[Rgb]| {
                    let radii: Vec<f32> = radii.iter().map(|r| r * thin).collect();
                    sheet.tube(|s| it.middle(from + z.0 + (z.1 - z.0) * s, wave), &radii, sides, inside, colors);
                };
                let beat = 1.0 + 0.05 * self.calm * (self.time * 26.0).sin();
                tube(&mut sheet, (0.0, 1.75 * long * beat), 6, &[0.055, 0.145, 0.150, 0.125, 0.090, 0.050, 0.0], true, &[ORANGE, ORANGE, PINK]);
                tube(&mut sheet, (0.0, 1.10 * long), 6, &[0.050, 0.118, 0.105, 0.060, 0.0], true, &[ORANGE]);
                for i in 0..3 {
                    let (at, size) = ((0.04 + 0.29 * i as f32) * long, 1.0 - 0.24 * i as f32);
                    tube(&mut sheet, (at, at + 0.33 * long * size), 4, &[0.0, 0.085 * size, 0.0], false, &[if i == 0 { CREAM } else { YELLOW }]);
                }
            }
            _ => {
                let drawn = cut == Cut::Drawn;
                let wave = if drawn { 0.10 } else { 0.075 } * (0.35 + 0.65 * self.calm);
                let tube = |sheet: &mut Sheet, end: f32, radii: &[f32], sides, inside, colors: &[Rgb]| {
                    let radii: Vec<f32> = radii.iter().map(|r| r * thin).collect();
                    sheet.tube(|s| it.middle(from + end * long * s, wave), &radii, sides, inside, colors);
                };
                let end = if drawn { 1.25 } else { 1.42 };
                // Yellow and orange at the pipe, and pink only where it ends.
                tube(&mut sheet, end, &[0.065, 0.185, 0.200, 0.180, 0.135, 0.075, 0.0], 7, true, &[ORANGE, ORANGE, PINK]);
                tube(&mut sheet, end * 0.72, &[0.060, 0.165, 0.160, 0.095, 0.0], 7, true, &[ORANGE]);
                tube(&mut sheet, end * 0.50, &[0.055, 0.138, 0.105, 0.0], 6, true, &[YELLOW]);
                tube(&mut sheet, end * 0.30, &[0.050, 0.085, 0.055, 0.0], 6, false, &[CREAM]);
                // Licks begin in the middle of it, run to its end and are gone there: nothing comes or goes at once.
                // Where it is drawn there is one that lets go.
                let (count, rate) = if drawn { (1, 2.4) } else { (3, 2.6) };
                for i in 0..count {
                    let beat = it.time * rate + i as f32 / count as f32;
                    let (part, round) = (beat.fract(), beat.floor());
                    // To both sides in turn, and rather up than down.
                    let a = if (round as i32 + i) % 2 == 0 { 0.35 } else { 2.79 } + 0.45 * (round * 2.4 + i as f32).sin();
                    let grown = (part * std::f32::consts::PI).sin().powf(0.7) * thin;
                    let (at, size, away) = if drawn { (0.80 + 0.90 * part, 0.48, 0.02) } else { (0.66 + 0.42 * part, 0.58, 0.05 + 0.09 * part) };
                    let place = |s: f32| {
                        let z = from + at * long + size * grown * long * s;
                        it.middle(z, wave) + Vec3::new(a.cos(), a.sin(), 0.0) * away * (0.6 + 1.3 * s)
                    };
                    let r = if drawn { 0.085 } else { 0.070 } * grown;
                    sheet.tube(place, &[0.0, r, r * 0.62, 0.0], if drawn { 6 } else { 4 }, false, &[PINK]);
                }
            }
        }
        sheet.mesh()
    }
}

/// Draws those that burn in another way than usual. Our own also shine on the back of the car.
fn redraw(
    mut commands: Commands,
    fire: Res<Fire>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut flames: Query<(Entity, &Flame, &Visibility, &mut Mesh3d, Has<NoFrustumCulling>)>,
) {
    let cut = Cut::now();
    for (entity, flame, seen, mut mesh, own) in &mut flames {
        if cut == Cut::Usual {
            if own {
                mesh.0 = fire.0.clone();
                commands.entity(entity).remove::<NoFrustumCulling>().despawn_related::<Children>();
            }
        } else if !own {
            mesh.0 = meshes.add(flame.pose.draw(cut));
            let mut it = commands.entity(entity);
            it.insert(NoFrustumCulling);
            if flame.whose.is_none() {
                it.with_child((Warmth, warmth(0.0), Transform::from_xyz(0.0, 0.02, 0.22)));
            }
        } else if *seen != Visibility::Hidden {
            let _ = meshes.insert(mesh.id(), flame.pose.draw(cut));
        }
    }
}

/// The light of our own fire on the back of the car. The ground has none of it, see `from_balls`.
#[derive(Component)]
struct Warmth;

fn warmth(lit: f32) -> PointLight {
    crate::epic::balls::light(false, 0xFF8A3A, 0.42 * lit, 0.8)
}

fn warm(flames: Query<&Flame>, mut lights: Query<(&mut PointLight, &ChildOf), With<Warmth>>) {
    for (mut light, on) in &mut lights {
        // It comes and goes softly, whatever the flame does.
        let lit = flames.get(on.parent()).map_or(0.0, |f| f.lit * smooth(f.burned / 0.08 + 0.3));
        light.intensity = warmth(lit).intensity;
    }
}
