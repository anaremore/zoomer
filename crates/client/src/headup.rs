//! What is lit inside the Chip Shot: the speed and the power as light on the windshield, and on the screen the course
//! with a dot where one is, and under it how far it still is to the flag, and the charge. Every sign is made once, when the car is, and from then on only another one
//! of them is put in its place. The course is drawn anew when it is another one.

use bevy::{light::NotShadowCaster, prelude::*};
use sim::Road;

use crate::{
    Game,
    art::{Ink, Shape},
    cluster::settled,
    input::Controls,
    panels::chip::{self, CELLS, FAR, STEPS},
    scene,
    settings::{Settings, Units, View},
};

/// Seconds between two looks at the speed, as in `cluster`.
const LOOKS: f32 = 0.125;
/// How much of the bar the pedal alone fills. The rest is the boost.
const PEDAL: f32 = 0.72;

/// One thing that is lit, with all that it can look like, and where the eyes of the driver are.
#[derive(Component)]
pub struct Light {
    what: What,
    all: Vec<Handle<Mesh>>,
    eye: Vec3,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    /// A digit of the speed, counted from the last one.
    Speed(usize),
    Power,
    Course,
    Dot,
    Charge,
    /// A digit of how far it still is, counted from the last one.
    Far(usize),
}

/// What stands there now.
#[derive(Default)]
pub struct Reading {
    speed: Option<usize>,
    power: usize,
    looked: f32,
    /// How far it still is, in tens of what the driver counts in.
    far: Option<usize>,
    /// The road whose line is on the screen, and that line.
    road: Option<Road>,
    path: Vec<Vec2>,
}

pub fn spawn(car: &mut ChildSpawnerCommands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, eye: Vec3) {
    let mut all = |shapes: Vec<Shape>| -> Vec<Handle<Mesh>> { shapes.into_iter().map(|m| meshes.add(m.build())).collect() };
    let numbers = all((0..10).map(chip::digit).collect());
    let mut parts: Vec<(What, Vec<Handle<Mesh>>)> = (0..3).map(|back| (What::Speed(back), numbers.clone())).collect();
    parts.push((What::Power, all((0..=STEPS).map(chip::power).collect())));
    parts.push((What::Course, all(vec![chip::course(Road::PuttPalace)])));
    parts.push((What::Dot, all(vec![chip::dot()])));
    parts.push((What::Charge, all((0..=CELLS).map(chip::charge).collect())));
    let small = all((0..10).map(chip::far).collect());
    parts.extend((0..FAR).map(|back| (What::Far(back), small.clone())));
    for (what, all) in parts {
        car.spawn((Mesh3d(all[0].clone()), MeshMaterial3d(ink.clone()), Transform::from_translation(eye), Visibility::Hidden, NotShadowCaster, Light { what, all, eye }));
    }
}

/// How many steps of the bar are lit. It stays as long as the power is about that.
fn stepped(shown: usize, power: f32) -> usize {
    let up = power.clamp(0.0, 1.0) * STEPS as f32;
    if (up - shown as f32).abs() > 0.6 { up.round() as usize } else { shown }
}

/// How far along its road somebody is, or in the middle of the line where the road leads nowhere.
fn share(road: Road, s: f32) -> f32 {
    match chip::length(road) {
        Some(long) if road == Road::CutUp => s.rem_euclid(long) / long,
        Some(long) => s / long,
        None => 0.5,
    }
}

/// How far it still is to the flag, or to the end of a lap, in meters. None where the road leads nowhere.
fn left(road: Road, s: f32) -> Option<f32> {
    let long = chip::length(road)?;
    Some(long - share(road, s).clamp(0.0, 1.0) * long)
}

/// Meters in what the driver counts in: yards, or meters.
fn counted(units: Units, meters: f32) -> f32 {
    match units {
        Units::Standard => meters * 1.093_61,
        Units::Metric => meters,
    }
}

pub fn shows(
    (game, settings, controls, time): (Res<Game>, Res<Settings>, Res<Controls>, Res<Time<Real>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut now: Local<Reading>,
    mut parts: Query<(&mut Light, &mut Mesh3d, &mut Transform, &mut Visibility)>,
) {
    if parts.is_empty() {
        *now = Reading::default();
        return;
    }
    let w = &game.world;
    let car = &w.car;
    let on_board = matches!(scene::view(&game, &settings), View::Cockpit | View::Dash);
    let t = time.elapsed_secs_wrapped();
    if now.speed.is_none() || (t - now.looked).abs() >= LOOKS {
        now.looked = t;
        now.speed = Some(settled(now.speed, settings.units.per(car.speed.abs())));
        now.far = left(w.road, car.s).map(|meters| (counted(settings.units, meters) / 10.0).round() as usize * 10);
    }
    let pedal = controls.drive.throttle.clamp(0.0, 1.0) * PEDAL;
    now.power = stepped(now.power, if car.boosting { 1.0 } else { pedal });
    let new_road = now.road != Some(w.road);
    if new_road {
        (now.road, now.path) = (Some(w.road), chip::path(w.road));
    }
    let speed = now.speed.unwrap_or_default();
    let count = 1 + usize::from(speed >= 10) + usize::from(speed >= 100);
    let far = now.far.map(|far| far.min(10usize.pow(FAR as u32) - 1));
    let places = far.map_or(0, |far| far.to_string().len());
    for (mut part, mut mesh, mut place, mut seen) in &mut parts {
        if part.what == What::Course && new_road {
            part.all = vec![meshes.add(chip::course(w.road).build())];
        }
        let (which, at) = match part.what {
            What::Speed(back) => ((back < count).then_some(speed / 10usize.pow(back as u32) % 10), Vec3::X * chip::digit_at(count.saturating_sub(back + 1), count)),
            What::Power => (Some(now.power), Vec3::ZERO),
            What::Course => (Some(0), Vec3::ZERO),
            What::Dot => (Some(0), chip::dot_at(chip::along(&now.path, share(w.road, car.s)))),
            What::Charge => (Some(((w.boost * CELLS as f32 - 0.02).ceil().max(0.0) as usize).min(CELLS)), Vec3::ZERO),
            What::Far(back) => (far.filter(|_| back < places).map(|far| far / 10usize.pow(back as u32) % 10), chip::far_at(places.saturating_sub(back + 1))),
        };
        let new = which.and_then(|i| part.all.get(i)).filter(|_| on_board);
        seen.set_if_neq(if new.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(new) = new.filter(|new| mesh.0 != **new) {
            mesh.0 = new.clone();
        }
        let there = part.eye + at;
        if place.translation != there {
            place.translation = there;
        }
    }
}

/// Everything at once, as it never is, seen from the driver's eyes.
#[cfg(test)]
pub fn all_on() -> Shape {
    let mut m = Shape::new();
    for i in 0..3 {
        m.add(&chip::digit(8), Transform::from_xyz(chip::digit_at(i, 3), 0.0, 0.0));
    }
    m.add(&chip::power(STEPS), Transform::IDENTITY).add(&chip::course(Road::CoastBends), Transform::IDENTITY).add(&chip::charge(CELLS), Transform::IDENTITY);
    m.add(&chip::dot(), Transform::from_translation(chip::dot_at(chip::along(&chip::path(Road::CoastBends), 0.4))));
    for i in 0..FAR {
        m.add(&chip::far(8), Transform::from_translation(chip::far_at(i)));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pedal that is held nearly still does not make the bar go back and forth, and it shows all of a boost.
    #[test]
    fn the_bar_stands_still() {
        let mut shown = stepped(0, 0.5);
        for i in 0..200 {
            let next = stepped(shown, 0.5 + 0.02 * (i as f32 * 1.7).sin());
            assert_eq!(next, shown);
            shown = next;
        }
        assert_eq!(stepped(3, 1.0), STEPS);
        assert_eq!(stepped(STEPS, 0.0), 0);
    }

    /// The dot is at the beginning of the line at the start, at its end at the hole, and stays on it before and after.
    #[test]
    fn the_dot_stays_on_the_line() {
        for road in [Road::LongDrive, Road::MidnightSpiral, Road::CutUp, Road::Casino, Road::HardDrive] {
            let path = chip::path(road);
            for s in [sim::GRID, 0.0, 1500.0, sim::COURSE_LENGTH, 9000.0] {
                let at = chip::along(&path, share(road, s));
                assert!(at.x >= path[0].x - 1e-4 && at.x <= path[path.len() - 1].x + 1e-4, "{road:?} at {s}: {at}");
            }
        }
        assert_eq!(chip::along(&chip::path(Road::LongDrive), share(Road::LongDrive, sim::COURSE_LENGTH)), *chip::path(Road::LongDrive).last().unwrap());
    }

    /// How far it still is counts down to nothing at the flag and stays there, and a lap begins again.
    #[test]
    fn the_way_to_the_flag_ends_at_it() {
        assert_eq!(left(Road::LongDrive, 0.0), Some(sim::COURSE_LENGTH));
        assert_eq!(left(Road::LongDrive, sim::COURSE_LENGTH + 40.0), Some(0.0));
        assert_eq!(left(Road::Casino, 100.0), None);
        let lap = sim::cutup::LAP;
        assert!((left(Road::CutUp, lap + 30.0).unwrap() - (lap - 30.0)).abs() < 0.01);
        assert!((counted(Units::Standard, 914.4) - 1000.0).abs() < 0.01);
    }
}
