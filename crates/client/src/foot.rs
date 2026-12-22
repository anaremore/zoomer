//! Everybody who is out of their car: the player, the other players, and drivers who
//! have just lost theirs. Also the camera that follows the player on foot, and what
//! the screen says they can do. The rules are in `sim::foot`.

use std::collections::HashMap;

use bevy::prelude::*;
use sim::{Act, CarKind, Event, HALF_ROAD, Kind, Part, Phase, Walker};

use crate::{
    Game,
    audio::GameEvent,
    input::Controls,
    net::{Session, Status},
    people::{
        Character, Dice,
        barks::{Barks, Moment, Who},
        rig::{self, Person, Pose},
        walk,
    },
    scene::{Draw, Look},
    settings::Settings,
    track::{at, facing},
    wear,
};

pub fn plugin(app: &mut App) {
    app.init_resource::<Robbed>().add_systems(Update, (robbed, figures).chain().after(Draw));
}

// ---------------------------------------------------------------- Robbed

/// Seconds after the theft begins at which a driver flies out.
const OUT: f32 = 0.5;
const UP: f32 = 2.1;
const ANGRY: f32 = 3.0;
const LEAVES: f32 = 7.5;
const GONE: f32 = 26.0;

/// A driver who was thrown out. Only for show: everybody sees much the same, but
/// nothing depends on it.
struct Victim {
    vehicle: u32,
    who: Character,
    since: f32,
    walker: Walker,
    /// Which way they fly, and whether they have had their say.
    side: f32,
    said: bool,
}

#[derive(Resource, Default)]
struct Robbed(Vec<Victim>);

fn robbed(
    game: Res<Game>,
    session: Res<Session>,
    time: Res<Time<Real>>,
    mut events: MessageReader<GameEvent>,
    mut barks: ResMut<Barks>,
    mut all: ResMut<Robbed>,
    mut before: Local<f32>,
) {
    let w = &game.world;
    if w.time < *before {
        all.0.clear();
    }
    *before = w.time;
    for GameEvent(event) in events.read() {
        let &Event::Evicted(vehicle) = event else { continue };
        let Some(b) = w.vehicle(vehicle as usize) else { continue };
        // Out on the side of whoever opened the door.
        let thieves = w.foot.iter().chain(session.remotes.iter().filter_map(|r| r.foot.as_ref()));
        let thief = thieves.min_by(|p, q| p.gap(&b).total_cmp(&q.gap(&b)));
        let side = thief.map_or(-1.0, |t| if t.x < b.x { -1.0 } else { 1.0 });
        let (x, s) = sim::door(w.traffic.vehicles[vehicle as usize].kind, &b, side);
        let who = Character::random(vehicle.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995);
        all.0.retain(|v| v.vehicle != vehicle);
        all.0.push(Victim {
            vehicle,
            who,
            since: 0.0,
            walker: Walker::at(x - side * 0.4, s, 0.0),
            side,
            said: false,
        });
    }
    if game.paused {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    for v in &mut all.0 {
        let had = v.since;
        v.since += dt;
        let p = &mut v.walker;
        if had < OUT {
            // Stays with the car until then.
            if let Some(b) = w.vehicle(v.vehicle as usize) {
                p.s += b.vs * dt;
            }
            if v.since >= OUT {
                (p.vx, p.vy, p.vs) = (v.side * 4.2, 3.6, -1.5);
                p.y = 0.7;
                p.yaw = v.side * 1.9;
            }
            continue;
        }
        if v.since < UP {
            p.act = Act::Tumbling(v.since - OUT);
            p.vy -= 9.81 * dt;
            p.y += p.vy * dt;
            if p.y <= 0.0 {
                (p.y, p.vy) = (0.0, if p.vy < -3.0 { -p.vy * 0.35 } else { 0.0 });
                let keep = (1.0 - 3.5 * dt).max(0.0);
                (p.vx, p.vs) = (p.vx * keep, p.vs * keep);
            }
        } else if v.since < ANGRY {
            p.act = Act::Rising(v.since - UP);
            (p.vx, p.vs, p.y) = (0.0, 0.0, 0.0);
        } else {
            p.act = Act::Free;
            if v.since < LEAVES {
                // Has something to say to whoever is in the car now.
                let thief = session.remotes.iter().find(|r| r.ride == v.vehicle).map(|r| (r.car.x, r.car.s));
                let to = thief.unwrap_or((w.car.x, w.car.s));
                p.yaw = turn(p.yaw, (to.0 - p.x).atan2(to.1 - p.s), dt);
                if !v.said && (p.s - w.car.s).abs() < 60.0 && !barks.busy() {
                    v.said = barks.say(Who::Stranger, Moment::Robbed);
                }
            } else {
                // Off to the side of the road, to wait for a lift.
                let edge = (HALF_ROAD - 0.6) * p.x.signum();
                let left = edge - p.x;
                p.vx = left.clamp(-1.6, 1.6);
                p.vs = if left.abs() > 0.5 { 0.3 } else { 0.0 };
                let yaw = if left.abs() > 0.3 { left.signum() * 1.4 } else { -p.x.signum() * 1.57 };
                p.yaw = turn(p.yaw, yaw, dt);
            }
        }
        (p.x, p.s) = (p.x + p.vx * dt, p.s + p.vs * dt);
        p.x = p.x.clamp(0.4 - HALF_ROAD, HALF_ROAD - 0.4);
    }
    all.0.retain(|v| v.since < GONE && (v.walker.s - w.car.s).abs() < 400.0);
}

fn turn(from: f32, to: f32, dt: f32) -> f32 {
    sim::wrap(from + sim::wrap(to - from) * (dt * 8.0).min(1.0))
}

// --------------------------------------------------------------- Figures

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Me,
    Player(u8),
    Victim(u32),
}

/// One person on the road.
struct Seen {
    key: Key,
    who: Character,
    walker: Walker,
    robbing: bool,
    /// Shaking a fist, for this long.
    angry: Option<f32>,
}

/// Somebody who is drawn: where they stand, and their limbs.
struct Figure {
    ground: Entity,
    person: Entity,
    who: Character,
    phase: f32,
    clock: f32,
    place: Transform,
    fresh: bool,
}

fn everybody(game: &Game, session: &Session, settings: &Settings, robbed: &Robbed) -> Vec<Seen> {
    let w = &game.world;
    // Whoever has hold of a car while its driver flies out of it.
    let robbing = |walker: &Walker| match walker.act {
        Act::Entering(vehicle, _) => robbed.0.iter().any(|v| v.vehicle == vehicle && v.since < 1.6),
        _ => false,
    };
    let mut all = Vec::new();
    if let Some(walker) = w.foot {
        let robbing = walker.robbing || robbing(&walker);
        all.push(Seen { key: Key::Me, who: settings.driver, walker, robbing, angry: None });
    }
    let playing = session.status == Status::Playing;
    for r in session.remotes.iter().filter(|_| playing) {
        let Some(walker) = r.foot else { continue };
        let players = session.room.iter().flat_map(|room| &room.players);
        let who = players.into_iter().find(|p| p.id == r.id).map_or(default(), |p| p.driver);
        let robbing = robbing(&walker);
        all.push(Seen { key: Key::Player(r.id), who, walker, robbing, angry: None });
    }
    for v in robbed.0.iter().filter(|v| v.since >= OUT) {
        let angry = (ANGRY..LEAVES).contains(&v.since).then_some(v.since - ANGRY);
        all.push(Seen { key: Key::Victim(v.vehicle), who: v.who, walker: v.walker, robbing: false, angry });
    }
    all
}

fn figures(
    mut commands: Commands,
    game: Res<Game>,
    session: Res<Session>,
    settings: Res<Settings>,
    robbed: Res<Robbed>,
    look: Res<Look>,
    time: Res<Time<Real>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut people: Query<&mut Person>,
    mut places: Query<&mut Transform>,
    mut drawn: Local<HashMap<Key, Figure>>,
) {
    let road = game.world.road;
    let dt = if game.paused { 0.0 } else { time.delta_secs().min(0.05) };
    let all = everybody(&game, &session, &settings, &robbed);
    drawn.retain(|key, figure| {
        let stays = all.iter().any(|s| s.key == *key && s.who == figure.who);
        if !stays {
            commands.entity(figure.ground).despawn();
        }
        stays
    });
    for seen in all {
        let w = &seen.walker;
        let ground = Transform::from_translation(at(road, w.x, w.y, w.s)).with_rotation(facing(road, w.s, w.yaw));
        let figure = drawn.entry(seen.key).or_insert_with(|| {
            let spot = commands.spawn((ground, Visibility::default())).id();
            let person = rig::spawn(&mut commands, &mut meshes, &look.ink, &seen.who, spot, 0, None, false);
            let place = Transform::IDENTITY;
            Figure { ground: spot, person, who: seen.who, phase: 0.0, clock: 0.0, place, fresh: true }
        });
        // They only exist from the next frame on.
        let Ok(mut person) = people.get_mut(figure.person) else { continue };
        let pace = w.pace();
        figure.clock += dt;
        figure.phase += pace * dt / walk::step_length(pace) * std::f32::consts::PI;
        let (mut want, place) = walk::pose(w, &person.frame, figure.phase, figure.clock, seen.robbing);
        if let Some(t) = seen.angry {
            want = walk::shake_fist(t);
        }
        // Smooths over the change from one thing to the next. A tumble is too quick for that.
        let quick = if matches!(w.act, Act::Tumbling(_)) { 40.0 } else { 16.0 };
        let share = if figure.fresh { 1.0 } else { (dt * quick).min(1.0) };
        figure.fresh = false;
        let pose: Pose = person.pose.blend(&want, share);
        person.pose = pose;
        figure.place.translation = figure.place.translation.lerp(place.translation, share);
        figure.place.rotation = figure.place.rotation.slerp(place.rotation, share);
        if let Ok(mut t) = places.get_mut(figure.ground) {
            *t = ground;
        }
        if let Ok(mut t) = places.get_mut(figure.person) {
            *t = figure.place;
        }
    }
}

// ---------------------------------------------------------------- Camera

/// What the camera remembers while the player is on foot, and for a moment after.
#[derive(Default)]
pub struct View {
    on: bool,
    /// How far behind them it is now.
    reach: f32,
    /// What is left of the move from one way of looking to the other, 1..0.
    left: f32,
    was: Transform,
    last: Transform,
}

const BACK: f32 = 4.3;

impl View {
    /// Moves the camera over from the car to the player and back, instead of cutting.
    pub fn settle(&mut self, on: bool, now: Transform, dt: f32) -> Transform {
        if self.on != on {
            // A new round is a cut.
            let near = self.last.translation.distance(now.translation) < 40.0;
            (self.on, self.left, self.was) = (on, if near { 1.0 } else { 0.0 }, self.last);
        }
        self.left = (self.left - dt / 0.4).max(0.0);
        let t = 1.0 - self.left;
        let shown = Transform {
            translation: self.was.translation.lerp(now.translation, t * t * (3.0 - 2.0 * t)),
            rotation: self.was.rotation.slerp(now.rotation, t * t * (3.0 - 2.0 * t)),
            ..now
        };
        self.last = if self.left > 0.0 { shown } else { now };
        self.last
    }

    /// Over the player's shoulder, looking `orbit.x` to the right of the road and
    /// `orbit.y` up. Comes closer rather than going through a wall or a truck.
    pub fn behind(&mut self, world: &sim::World, w: &Walker, orbit: Vec2, dt: f32) -> Transform {
        let near: Vec<(sim::Body, f32)> = (0..world.traffic.vehicles.len())
            .filter_map(|i| Some((world.vehicle(i)?, world.traffic.vehicles[i].kind.size().1)))
            .chain(world.cars.iter().map(|b| (*b, 1.5)))
            .filter(|(b, _)| (b.s - w.s).abs() < 16.0)
            .collect();
        let free = |p: sim::Vec3| {
            p.x.abs() < HALF_ROAD - 0.35
                && p.y > 0.3
                && !near.iter().any(|(b, height)| {
                    let ((sin, cos), dx, ds) = (b.yaw.sin_cos(), p.x - b.x, p.s - b.s);
                    let (side, ahead) = (dx * cos - ds * sin, dx * sin + ds * cos);
                    p.y < b.y + height + 0.25
                        && side.abs() < b.half_width + 0.3
                        && ahead.abs() < b.half_length + 0.3
                })
        };
        let ((sin, cos), (rise, flat)) = (orbit.x.sin_cos(), (-orbit.y).sin_cos());
        let head = sim::Vec3 { x: w.x, y: w.y + 1.55, s: w.s };
        let spot = |far: f32| {
            // Off to the right, so they don't stand in front of what they look at.
            let aside = 0.55 * (far / BACK).min(1.0);
            sim::Vec3 {
                x: head.x - sin * flat * far + cos * aside,
                y: head.y + rise * far + 0.1,
                s: head.s - cos * flat * far - sin * aside,
            }
        };
        let steps = 28;
        let clear = (1..=steps).map(|i| BACK * i as f32 / steps as f32).take_while(|&far| free(spot(far))).last();
        let want = clear.unwrap_or(0.0).max(0.7);
        // In at once, and out again at leisure.
        self.reach = if want < self.reach || !self.on { want } else { self.reach + (want - self.reach) * (dt * 5.0).min(1.0) };
        let eye = spot(self.reach);
        let look = facing(world.road, w.s, orbit.x) * Quat::from_rotation_x(orbit.y);
        Transform::from_translation(at(world.road, eye.x, eye.y.max(0.25), eye.s)).with_rotation(look)
    }
}

// ----------------------------------------------------------------- Words

/// What the player can do right now without being in a moving car, for the middle of
/// the screen.
pub fn prompt(game: &Game, controls: &Controls) -> Option<String> {
    let w = &game.world;
    if w.phase != Phase::Playing {
        return None;
    }
    let keys = controls.names();
    let Some(walker) = &w.foot else {
        let stuck = w.disabled() && w.crashed <= 0.0;
        return stuck.then(|| format!("Broken down.  {}: get out and repair it", keys.door));
    };
    if walker.fixing {
        let part = w.mending.map_or("car", wear::name);
        return Some(format!("Repairing the {part}  {:.0}%", w.fixing * 100.0));
    }
    if let Act::Entering(..) = walker.act {
        return walker.robbing.then(|| "Out you get!".into());
    }
    if walker.act != Act::Free {
        return None;
    }
    let mut lines = Vec::new();
    if let Some(vehicle) = w.at_hand() {
        let what = w.traffic.vehicles[vehicle as usize].kind;
        let mine = vehicle == w.own(w.me as usize);
        let verb = if w.has_driver(vehicle) { "steal" } else { "get into" };
        lines.push(format!("{}: {verb} {}", keys.door, name(what, mine)));
    }
    if let Some(part) = w.work_at_hand() {
        let seconds = part.fix_seconds(w.car.damage.level(part));
        lines.push(format!("Hold {}: repair the {}  ({seconds:.1} s)", keys.fix, wear::name(part)));
    } else if w.vehicle(w.ride as usize).is_some_and(|b| walker.gap(&b) < 6.0) {
        // Somewhere else on the car, worst first.
        let damage = &w.car.damage;
        let broken = Part::ALL.into_iter().filter(|p| !p.is_panel() && damage.step(*p) > 0);
        if let Some(part) = broken.max_by_key(|p| damage.level(*p)) {
            lines.push(format!("Broken: {}. Repair it {}", wear::name(part), wear::whereabouts(part)));
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn name(kind: Kind, mine: bool) -> String {
    match kind {
        Kind::Own(car) if mine => format!("your {}", lower(car)),
        Kind::Own(car) => format!("the {}", lower(car)),
        Kind::Car => "the car".into(),
        Kind::Van => "the van".into(),
        Kind::Truck => "the truck".into(),
        Kind::Taxi => "the taxi".into(),
    }
}

fn lower(car: CarKind) -> String {
    car.spec().name.to_lowercase()
}

/// A plate for a vehicle that belongs to nobody in the game.
pub fn some_plate(vehicle: u32) -> crate::plate::Plate {
    let mut dice = Dice(vehicle.wrapping_mul(0x2c1b_3c6d) | 1);
    dice.next();
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPRSTVWXYZ";
    let mut text = String::new();
    for i in 0..7 {
        text.push(match i {
            3 => ' ',
            0..3 => LETTERS[dice.below(LETTERS.len())] as char,
            _ => (b'0' + dice.below(10) as u8) as char,
        });
    }
    crate::plate::Plate::new(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_stays_out_of_walls_and_vehicles() {
        let mut world = sim::World::new(3, 50.0);
        world.time = 20.0;
        let mut closest = f32::MAX;
        for i in 0..400 {
            let s = 200.0 + i as f32 * 5.0;
            let x = (i as f32 * 0.7).sin() * (HALF_ROAD - 0.4);
            let walker = Walker::at(x, s, 0.0);
            let inside = |x: f32, s: f32, y: f32, grow: f32| {
                (0..world.traffic.vehicles.len()).filter_map(|i| Some((world.vehicle(i)?, world.traffic.vehicles[i].kind))).any(|(b, k)| {
                    let ((sin, cos), dx, ds) = (b.yaw.sin_cos(), x - b.x, s - b.s);
                    (dx * cos - ds * sin).abs() < b.half_width + grow
                        && (dx * sin + ds * cos).abs() < b.half_length + grow
                        && y < k.size().1
                })
            };
            // Nobody stands inside a vehicle, or so close that the camera has nowhere to go.
            if inside(x, s, 0.0, 1.2) {
                continue;
            }
            for k in 0..12 {
                let orbit = Vec2::new(k as f32 * 0.52, -0.6 + (k % 4) as f32 * 0.25);
                let mut view = View::default();
                let eye = view.behind(&world, &walker, orbit, 0.1).translation;
                // Straight roads, so the world is the road.
                let (ex, es) = (eye.x, -eye.z);
                closest = closest.min(view.reach);
                assert!(eye.y > 0.2 && !inside(ex, es, eye.y, 0.0), "{walker:?} {orbit}: {eye}");
                assert!(view.reach < 0.8 || ex.abs() < HALF_ROAD, "{eye}");
            }
        }
        assert!(closest < 3.0, "nothing was ever in the way");
    }

    #[test]
    fn plates_differ_and_fit() {
        let plates: std::collections::HashSet<String> = (0..200).map(|i| some_plate(i).text()).collect();
        assert!(plates.len() > 190);
        assert!(plates.iter().all(|p| p.len() == 7), "{plates:?}");
    }
}
