//! Switches the segments of the dashboard that has no needles. Every sign it can show is made once, when the car is,
//! and from then on only another one of them is put in its place.

use bevy::{light::NotShadowCaster, prelude::*};

use crate::{
    Game,
    art::{Ink, Shape},
    net::{Session, view::beside},
    panels::digital::{self, SERIOUS, STEPS},
    scene,
    settings::{Settings, Units, View},
};

/// Seconds between two looks at the speed. Nobody can read a digit that changes with every picture.
const LOOKS: f32 = 0.125;
/// How long the last steps of the revs are on, and off, once the engine cannot go any faster: 1.25 times a second.
const BLINK: f32 = 0.4;
const LIMIT: f32 = 0.995;

/// One thing in the window, with all that it can look like.
#[derive(Component)]
pub struct Lit {
    what: What,
    all: Vec<Handle<Mesh>>,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    /// A digit of the speed, counted from the last one.
    Speed(usize),
    Gear,
    Revs,
    Unit,
}

/// What stands there now.
#[derive(Default)]
pub struct Reading {
    speed: Option<usize>,
    steps: usize,
    looked: f32,
}

pub fn spawn(car: &mut ChildSpawnerCommands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, eye: Vec3) {
    let mut all = |shapes: Vec<Shape>| -> Vec<Handle<Mesh>> { shapes.into_iter().map(|m| meshes.add(m.build())).collect() };
    let numbers = all(digital::numbers());
    let mut parts: Vec<(What, Transform, Vec<Handle<Mesh>>)> = (0..3).map(|i| (What::Speed(i), digital::place(i), numbers.clone())).collect();
    parts.push((What::Gear, digital::gear(), all(digital::gears())));
    parts.push((What::Revs, digital::window(), all((1..=STEPS).map(digital::revs).collect())));
    parts.push((What::Unit, digital::window(), all(vec![digital::unit("mph"), digital::unit("km/h")])));
    for (what, at, all) in parts {
        car.spawn((
            Mesh3d(all[0].clone()),
            MeshMaterial3d(ink.clone()),
            Transform::from_translation(eye) * at,
            Visibility::Hidden,
            NotShadowCaster,
            Lit { what, all },
        ));
    }
}

/// The number that belongs there now. It stays as long as the speed is about that, or it would go back and forth
/// between two of them.
fn settled(shown: Option<usize>, speed: f32) -> usize {
    match shown {
        Some(old) if (speed - old as f32).abs() < 0.6 && speed >= 0.5 => old,
        _ => (speed.round() as usize).min(999),
    }
}

/// The same for the steps of the revs. One is always on.
fn climbed(shown: usize, revs: f32) -> usize {
    let up = (revs * STEPS as f32).clamp(1.0, STEPS as f32);
    if up > shown as f32 + 0.2 || up < shown as f32 - 1.2 { up.ceil() as usize } else { shown.max(1) }
}

pub fn shows(game: Res<Game>, session: Res<Session>, settings: Res<Settings>, time: Res<Time<Real>>, mut now: Local<Reading>, mut parts: Query<(&Lit, &mut Mesh3d, &mut Visibility)>) {
    if parts.is_empty() {
        *now = Reading::default();
        return;
    }
    let car = &game.world.car;
    // In the car of somebody else it is theirs that counts.
    let theirs = beside(&game.world, &session).filter(|_| settings.view.on_board());
    let on_board = theirs.is_some() || matches!(scene::view(&game, &settings), View::Cockpit | View::Dash);
    let (speed, gear, revs) = theirs.unwrap_or((car.speed, car.gear, car.revs));
    let t = time.elapsed_secs_wrapped();
    if now.speed.is_none() || (t - now.looked).abs() >= LOOKS {
        now.looked = t;
        now.speed = Some(settled(now.speed, settings.units.per(speed.abs())));
    }
    now.steps = climbed(now.steps, revs);
    let (speed, steps) = (now.speed.unwrap_or_default(), now.steps);
    // By the clock of the world, which stands still in a pause.
    let blinks = revs >= LIMIT && game.world.time % (BLINK * 2.0) >= BLINK;
    for (part, mut mesh, mut seen) in &mut parts {
        let which = match part.what {
            // Nothing is in front of the first digit.
            What::Speed(back) => (back == 0 || speed >= 10usize.pow(back as u32)).then_some(speed / 10usize.pow(back as u32) % 10),
            What::Gear => Some((gear + 1).max(0) as usize),
            What::Revs => Some(if blinks { SERIOUS } else { steps } - 1),
            What::Unit => Some(usize::from(settings.units == Units::Metric)),
        };
        let new = which.and_then(|i| part.all.get(i)).filter(|_| on_board);
        seen.set_if_neq(if new.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(new) = new.filter(|new| mesh.0 != **new) {
            mesh.0 = new.clone();
        }
    }
}

/// Everything at once, as it never is, seen from the driver's eyes.
#[cfg(test)]
pub fn all_on() -> Shape {
    let mut m = Shape::new();
    for back in 0..3 {
        m.add(&digital::numbers()[8], digital::place(back));
    }
    m.add(&digital::gears()[4], digital::gear()).add(&digital::revs(STEPS), digital::window()).add(&digital::unit("km/h"), digital::window());
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A speed right between two numbers may not show both of them in turn, and is never off by more than one.
    #[test]
    fn digits_stand_still() {
        let mut shown = None;
        let mut changes = 0;
        for i in 0..200 {
            let speed = 61.5 + 0.05 * (i as f32 * 1.7).sin();
            let next = settled(shown, speed);
            changes += usize::from(shown.is_some_and(|old| old != next));
            assert!((next as f32 - speed).abs() < 0.6);
            shown = Some(next);
        }
        assert_eq!(changes, 0);
        assert_eq!(settled(Some(1), 0.3), 0);
        assert_eq!(settled(Some(60), 87.2), 87);
    }

    #[test]
    fn there_is_a_sign_for_everything() {
        assert_eq!(digital::numbers().len(), 10);
        // Reverse, neutral, and as many as any car has.
        for gear in -1..=6i8 {
            assert!(digital::gears().get((gear + 1) as usize).is_some_and(|m| m.triangles() > 0), "gear {gear}");
        }
        assert_eq!(climbed(0, 0.0), 1);
        assert_eq!(climbed(27, 1.4), STEPS);
        // An engine that idles unevenly.
        assert_eq!(climbed(4, 0.147), 4);
        assert_eq!(climbed(4, 0.140), 4);
    }
}
