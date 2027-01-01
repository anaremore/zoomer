//! Everybody who is out of their car: the player, the other players, and drivers who
//! have just lost theirs. Also the camera that follows the player on foot, and what
//! the screen says they can do. The rules are in `sim::foot`.

use std::collections::HashMap;

use bevy::prelude::*;
use sim::{Act, Body, CarKind, Event, HALF_ROAD, Kind, LIVES, Life, Part, Phase, Road, Walker};

use crate::{
    film::Aside,
    lot::casino::{moods::{self, Moods}, table},
    Game,
    mend::Repairs,
    audio::{GameEvent, Play, hidden, hushed, shots},
    clips::Cast,
    emotes::Emotes,
    input::Controls,
    epic::floor::Dancers,
    binds::{Action, Names},
    cabins::Cabin,
    doors::{entry, swing::{self, Doors}},
    legends, palace, ragdoll::{self, Falls},
    net::{Session, Status, view::{Haze, lift}},
    people::{
        self, Character, Dice, Slot, folk,
        barks::{Barks, Moment, Who},
        gestures,
        parts::SOLES,
        rig::{self, Person, Pose},
        seat, walk,
    },
    scene::{Draw, Look},
    settings::Settings,
    skids,
    track::{at, facing, lying, on_road},
    wear,
    tuning::{self, Lows},
};

pub fn plugin(app: &mut App) {
    app.init_resource::<Robbed>().init_resource::<Falls>().init_resource::<Steps>().add_systems(Update, (robbed, tumble, figures.in_set(Figures)).chain().after(Draw).in_set(Cast));
}

/// How far, in a stride, the limbs of somebody who runs are behind.
const LAG: f32 = 0.8;

/// Everybody stands where they should.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Figures;

/// A shoe that just came down.
pub struct Step {
    /// The middle of the sole, on the ground, and which way it points.
    pub at: Vec3,
    pub way: Vec3,
    pub s: f32,
    /// Which shoes they are, and whether it is the right one.
    pub shoe: usize,
    pub right: bool,
    /// How wet it is, 0..1.
    pub wet: f32,
}

/// Those of the last picture, for whoever draws footprints.
#[derive(Resource, Default)]
pub struct Steps(pub Vec<Step>);

/// Wet shoes leave this many prints until they are dry.
const DRIPS: f32 = 16.0;

// ---------------------------------------------------------------- Robbed

/// From here on a driver flies. Until then they are pulled out, for as long as that takes.
const OUT: f32 = 0.5;
const UP: f32 = 2.1;
const ANGRY: f32 = 3.0;
const LEAVES: f32 = 7.5;
const GONE: f32 = 26.0;
/// Whoever still rolls about after this many seconds gets up all the same.
const LONGEST: f32 = 6.0;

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
    /// Whether they get away on their feet, and too scared to complain.
    runs: bool,
    /// The way out of their seat, while somebody has hold of them, and how long that has been.
    held: Option<(entry::Path, f32)>,
    /// There is a doll that says where they are.
    flies: bool,
    /// How often they were run over after that.
    struck: u8,
    /// The rules say what they do from now on, as it was us who took their car. Also how far they
    /// still are from where that has them.
    led: Option<Vec2>,
    /// Shaking a fist, for so long.
    shakes: f32,
}

/// Whether the driver of this one gets away on their feet.
pub fn runs(vehicle: u32) -> bool {
    sim::Foe::runs(vehicle)
}

/// A soft thud when somebody hits something, but not for every bounce.
fn thud(fall: &mut ragdoll::Fall, game: &Game, play: &mut MessageWriter<Play>) {
    let w = &game.world;
    let (hips, speed) = (fall.doll.hips(), fall.doll.hit);
    if speed < 4.5 || fall.heard.0 < 0.3 || fall.heard.1 >= 4 {
        return;
    }
    fall.heard = (0.0, fall.heard.1 + 1);
    let away = (fall.doll.from - hips.z - w.car.s).abs();
    let secret = match fall.key {
        Key::Me => false,
        Key::Player(id) => hidden(game) == Some(id),
        Key::Victim(vehicle) => hushed(game, vehicle, away),
    };
    if secret {
        return;
    }
    play.write(Play(shots::thud(speed).placed((hips.x - w.car.x) / (3.0 + away * 0.3), 0.8 / (1.0 + away / 25.0))));
}

/// With less of everything else, people turn over less, too.
fn wild(settings: &Settings) -> f32 {
    0.35 + 0.65 * settings.effects.strength()
}

/// Throws somebody who is on their feet, or was until now.
fn throw(w: &sim::World, who: &Character, p: &Walker, seed: u32, wild: f32) -> ragdoll::Doll {
    let frame = people::parts::frame(who);
    let above = Walker { y: p.y - w.ground(p.x, p.s), ..*p };
    let (pose, place) = walk::pose(&above, &frame, 0.0, 0.0, false);
    let ground = Transform::from_translation(at(w.road, p.x, stands(w.road, p), p.s)).with_rotation(facing(w.road, p.s, p.yaw));
    ragdoll::throw(w.road, frame, &pose, ground * place, (p.x, p.s), Vec3::new(p.vx, p.vy, p.vs), seed, wild)
}

#[derive(Resource, Default)]
struct Robbed(Vec<Victim>);

fn robbed(
    game: Res<Game>,
    session: Res<Session>,
    time: Res<Time<Real>>,
    mut events: MessageReader<GameEvent>,
    mut barks: ResMut<Barks>,
    (mut all, mut falls): (ResMut<Robbed>, ResMut<Falls>),
    (doors, settings): (Res<Doors>, Res<Settings>),
    mut play: MessageWriter<Play>,
    mut before: Local<f32>,
    mut aside: Local<(Aside<Robbed>, Aside<Falls>, Aside<f32>)>,
) {
    let clip = game.film.clip();
    aside.0.turn(clip, &mut all);
    aside.1.turn(clip, &mut falls);
    aside.2.turn(clip, &mut before);
    if game.film.is_replay() {
        return;
    }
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
        let side = doors.thief(vehicle).map_or(side, |t| t.1);
        let (x, s) = sim::door(w.traffic.vehicles[vehicle as usize].kind, &b, side);
        let kind = w.traffic.vehicles[vehicle as usize].kind;
        let who = legends::drivers::person(kind.car()).filter(|_| matches!(kind, Kind::Legend(_)));
        let who = who.unwrap_or_else(|| folk::driver(kind, (vehicle.wrapping_mul(0x9e37_79b9) >> 12) as usize));
        all.0.retain(|v| v.vehicle != vehicle);
        all.0.push(Victim {
            vehicle,
            who,
            since: 0.0,
            walker: Walker::at(x - side * 0.4, s, 0.0),
            side,
            said: false,
            runs: runs(vehicle),
            held: swing::path(w, vehicle, &who, side, None).map(|path| (path, 0.0)),
            flies: false,
            struck: 0,
            led: None,
            shakes: 0.0,
        });
    }
    if game.paused {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    for v in &mut all.0 {
        let p = &mut v.walker;
        if let Some((path, since)) = &mut v.held {
            // Without a thief, whoever that was has run off, and out they go all the same.
            *since = doors.thief(v.vehicle).map_or(*since + dt, |t| t.0);
            let Some(b) = w.vehicle(v.vehicle as usize).filter(|_| *since < entry::FLING) else {
                (v.held, v.since) = (None, OUT);
                continue;
            };
            let thrown = path.driver(entry::FLING).0;
            let (at, (sin, cos)) = (path.let_go(), b.yaw.sin_cos());
            (p.x, p.s) = (b.x + at.x * cos - at.z * sin, b.s - at.x * sin - at.z * cos);
            let out = v.side * if v.runs { 3.4 } else { 4.4 };
            (p.vx, p.vs) = (b.vx + out * cos, b.vs - out * sin);
            (p.y, p.vy) = (0.05, if v.runs { 1.2 } else { 3.2 });
            p.yaw = b.yaw - v.side * 1.3;
            if *since + dt >= entry::FLING {
                (v.held, v.since) = (None, OUT);
                let away = (b.s - w.car.s).abs();
                let shot = shots::thrown(if v.runs { 3.0 } else { 9.0 });
                if !hushed(&game, v.vehicle, away) {
                    play.write(Play(shot.placed((b.x - w.car.x) / (3.0 + away * 0.3), 0.7 / (1.0 + away / 30.0))));
                }
                if !v.runs && let Some(car) = doors.car(v.vehicle) {
                    let (pose, place) = thrown;
                    let vel = Vec3::new(p.vx, p.vy, p.vs);
                    let mut doll = ragdoll::throw(w.road, people::parts::frame(&v.who), &pose, car * place, (p.x, p.s), vel, v.vehicle, wild(&settings));
                    doll.out_of = Some(v.vehicle);
                    v.flies = falls.begin(Key::Victim(v.vehicle), doll, 0.0);
                }
            }
            continue;
        }
        let foe = w.foes.iter().find(|f| f.vehicle == v.vehicle && f.is_up());
        if let Some(foe) = foe.filter(|_| v.led.is_some() || !v.flies && v.since > if v.runs { OUT + STUMBLES } else { ANGRY }) {
            let off = v.led.unwrap_or(Vec2::new(p.x - foe.walker.x, p.s - foe.walker.s)) * (1.0 - 3.0 * dt).max(0.0);
            v.led = Some(off);
            *p = Walker { x: foe.walker.x + off.x, s: foe.walker.s + off.y, ..foe.walker };
            // At the door of whoever sits in their car, and afterwards.
            let shakes = p.act == Act::Free && p.pace() < 0.5 && (foe.pulls > 0.0 || foe.mood == sim::Mood::Done && v.shakes < 3.0);
            v.shakes = if shakes || foe.mood == sim::Mood::Done { v.shakes + dt } else { 0.0 };
            v.runs = foe.mood == sim::Mood::Scared;
            // After this they are on their own again.
            v.since = LEAVES;
            if !v.said && !v.runs && off.length() < 1.0 && (p.s - w.car.s).abs() < 60.0 && !barks.busy() {
                v.said = complain(&mut barks, &game, v.vehicle);
            }
            continue;
        }
        v.led = None;
        v.since += dt;
        let key = Key::Victim(v.vehicle);
        // Also while they get up, which begins as they lay.
        falls.go(key, w, dt, None, w.road.gravity(p.s));
        let fall = falls.of(key);
        if v.flies {
            let Some(fall) = fall else {
                v.flies = false;
                continue;
            };
            thud(fall, &game, &mut play);
            let (hips, vel) = (fall.doll.hips(), fall.doll.velocity());
            (p.x, p.y, p.s) = (hips.x, hips.y, fall.doll.from - hips.z);
            (p.vx, p.vy, p.vs) = (vel.x, vel.y, -vel.z);
            p.act = Act::Tumbling(v.since - OUT);
            v.since = v.since.min(UP - 0.01);
            if fall.doll.asleep || fall.doll.age > LONGEST {
                // The way they lie, and out of the hole if there is one.
                p.yaw = fall.doll.faces().0;
                if w.traffic.hole && sim::over_hole(p.x, p.s) {
                    p.x = (sim::HOLE_HALF_SIZE + 1.0) * if p.x < 0.0 { -1.0 } else { 1.0 };
                }
                (p.vx, p.vy, p.vs, p.y) = (0.0, 0.0, 0.0, stands(w.road, &Walker { y: w.ground(p.x, p.s), ..*p }));
                p.act = Act::Rising(0.0);
                (fall.up, v.flies, v.since) = (Some(0.0), false, UP);
            }
            continue;
        }
        // Whoever stands in the road is hit like anybody else, but not over and over again.
        if fall.is_none() && v.struck < 2 && (v.runs || v.since >= ANGRY)
            && let Some((_, vel)) = ragdoll::struck(w, p).filter(|hit| hit.1.length() > 3.0)
        {
            (p.vx, p.vy, p.vs) = (vel.x * 0.62, 3.2 + vel.length() * 0.14, vel.z * 0.62);
            p.act = Act::Tumbling(0.0);
            v.struck += 1;
            v.flies = falls.begin(key, throw(w, &v.who, p, v.vehicle ^ u32::from(v.struck), wild(&settings)), 0.0);
            (v.runs, v.since) = (false, OUT);
            continue;
        }
        if v.runs {
            flee(v, w, dt);
            continue;
        }
        if v.since < UP {
            p.act = Act::Tumbling(v.since - OUT);
            p.vy -= 9.81 * dt;
            p.y += p.vy * dt;
            let floor = w.ground(p.x, p.s);
            if p.y <= floor {
                (p.y, p.vy) = (floor, if p.vy < -3.0 { -p.vy * 0.35 } else { 0.0 });
                let keep = (1.0 - 3.5 * dt).max(0.0);
                (p.vx, p.vs) = (p.vx * keep, p.vs * keep);
            }
        } else if v.since < ANGRY {
            p.act = Act::Rising(v.since - UP);
            (p.vx, p.vs, p.y) = (0.0, 0.0, w.ground(p.x, p.s));
        } else {
            p.act = Act::Free;
            p.y = w.ground(p.x, p.s);
            if v.since < LEAVES {
                // Has something to say to whoever is in the car now.
                let thief = session.remotes.iter().find(|r| r.ride == v.vehicle).map(|r| (r.car.x, r.car.s));
                let to = thief.unwrap_or((w.car.x, w.car.s));
                p.yaw = turn(p.yaw, (to.0 - p.x).atan2(to.1 - p.s), dt);
                if !v.said && (p.s - w.car.s).abs() < 60.0 && !barks.busy() {
                    v.said = complain(&mut barks, &game, v.vehicle);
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
        p.x = w.road.keep_in(p.x, p.s, 0.4);
    }
    all.0.retain(|v| v.since < GONE && (v.walker.s - w.car.s).abs() < 400.0);
    falls.tidy(|f| if let Key::Victim(of) = f.key { all.0.iter().any(|v| v.vehicle == of) } else { true });
}

/// Says what they think of whoever took their car.
fn complain(barks: &mut Barks, game: &Game, vehicle: u32) -> bool {
    // In a clip they have said it long ago.
    if game.film.is_clip() {
        return true;
    }
    let who = match game.world.traffic.vehicles[vehicle as usize].kind {
        Kind::Legend(car) => Who::Legend(car),
        _ => Who::Stranger,
    };
    barks.say(who, Moment::Robbed)
}

/// Players who fly, and drivers who were knocked down. The rules say where they are, so their dolls stay close to that.
fn tumble(game: Res<Game>, session: Res<Session>, settings: Res<Settings>, robbed: Res<Robbed>, mut falls: ResMut<Falls>, mut play: MessageWriter<Play>) {
    let w = &game.world;
    // By the clock of the world, which is that of the film in a replay, and slower there.
    let dt = w.time - std::mem::replace(&mut falls.time, w.time);
    let playing = session.status == Status::Playing;
    let others = session.remotes.iter().filter(|_| playing).filter_map(|r| Some((Key::Player(r.id), r.foot?, r.ride, r.life)));
    let led = robbed.0.iter().filter(|v| v.led.is_some() && !game.film.is_replay());
    let led = led.map(|v| (Key::Victim(v.vehicle), v.walker, v.vehicle, Life::Alive));
    let all = w.foot.map(|foot| (Key::Me, foot, w.ride, w.life)).into_iter().chain(others).chain(led);
    if falls.all.is_empty() && !all.clone().any(|p| matches!(p.1.act, Act::Tumbling(_))) {
        return;
    }
    let cut = !(0.0..0.3).contains(&dt);
    falls.tidy(|f| matches!(f.key, Key::Victim(_)) || !cut && all.clone().any(|p| p.0 == f.key));
    for (key, walker, ride, life) in all {
        let Act::Tumbling(t) = walker.act else {
            let Some(fall) = falls.of(key) else { continue };
            let tie = ragdoll::tie(&fall.doll, &walker);
            let far = (tie.at - fall.doll.hips()).length();
            // With a truck in between it takes a moment longer, or they would get up right through it.
            let waits = matches!(walker.act, Act::Rising(_)) && far > 1.2 && fall.up.is_none();
            if far > 14.0 || matches!(life, Life::Ghost { .. }) {
                fall.up = Some(f32::MAX);
            } else if !waits {
                fall.up.get_or_insert(0.0);
            }
            falls.go(key, w, dt.max(0.0), Some(tie), sim::GRAVITY);
            continue;
        };
        if matches!(life, Life::Ghost { .. }) {
            continue;
        }
        // Whoever won't get up again flies as far as they fly, because it is all the same to the rules. The film has seen that.
        let free = matches!(life, Life::Dying(_)) && !game.film.is_rolling();
        // Too far off, and it is as if they had been put somewhere else.
        let lost = |f: &ragdoll::Fall| f.up.is_some() || !free && Vec2::new(f.doll.hips().x - walker.x, f.doll.from - f.doll.hips().z - walker.s).length() > 14.0;
        if falls.of(key).is_none_or(|f| lost(f)) {
            if falls.of(key).is_none() && falls.all.len() >= ragdoll::MOST {
                continue;
            }
            let players = session.room.iter().flat_map(|room| &room.players);
            let who = match key {
                Key::Player(id) => players.into_iter().find(|p| p.id == id).map_or(default(), |p| crate::getaway::dressed_player(w, p)),
                Key::Victim(of) => robbed.0.iter().find(|v| v.vehicle == of).map_or(default(), |v| v.who),
                _ => crate::getaway::dressed(w, w.me, settings.worn(w.own_kind()).driver),
            };
            // The same for everybody, and again in the replay.
            let seed = ride.wrapping_mul(0x9e37_79b9) ^ 0x1f35;
            let mut doll = throw(w, &who, &walker, seed, wild(&settings));
            // Whoever was knocked down stands nowhere near a car door.
            doll.out_of = Some(ride).filter(|_| !matches!(key, Key::Victim(_)));
            falls.begin(key, doll, t);
        }
        let Some(fall) = falls.of(key) else { continue };
        if t + 0.15 < fall.since && !free {
            fall.doll.knock(Vec3::new(walker.vx, walker.vy, -walker.vs));
        }
        fall.since = t;
        let tie = (!free).then(|| ragdoll::tie(&fall.doll, &walker));
        falls.go(key, w, dt.max(0.0), tie, sim::GRAVITY);
        if !game.film.is_replay() && let Some(fall) = falls.of(key) {
            thud(fall, &game, &mut play);
        }
    }
    falls.tidy(|_| true);
}

/// Stumbles off, turns round, and makes for the side of the road with both hands in the air.
fn flee(v: &mut Victim, w: &sim::World, dt: f32) {
    let (p, t) = (&mut v.walker, v.since - OUT);
    p.act = Act::Free;
    p.vy -= 9.81 * dt;
    p.y = (p.y + p.vy * dt).max(w.road.floor(p.x, p.s));
    let edge = (HALF_ROAD - 0.6) * v.side;
    let left = edge - p.x;
    let (vx, vs) = if t < STUMBLES {
        (p.vx * (1.0 - 1.5 * dt), p.vs * (1.0 - 1.5 * dt))
    } else if left.abs() > 0.4 && t < 20.0 {
        (left.clamp(-1.0, 1.0) * 3.2, -3.0)
    } else {
        (0.0, 0.0)
    };
    let share = (dt * 7.0).min(1.0);
    (p.vx, p.vs) = (p.vx + (vx - p.vx) * share, p.vs + (vs - p.vs) * share);
    let to = if p.pace() > 0.5 { p.vx.atan2(p.vs) } else { -v.side * 1.57 };
    p.yaw = turn(p.yaw, to, dt);
    (p.x, p.s) = (p.x + p.vx * dt, p.s + p.vs * dt);
    p.x = w.road.keep_in(p.x, p.s, 0.4);
}

/// Seconds for which somebody who was let go looks for their balance.
const STUMBLES: f32 = 0.7;

fn turn(from: f32, to: f32, dt: f32) -> f32 {
    sim::wrap(from + sim::wrap(to - from) * (dt * 8.0).min(1.0))
}

// --------------------------------------------------------------- Figures

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Me,
    Player(u8),
    Victim(u32),
}

/// How high up somebody stands. On the putting course that is never below the felt.
fn stands(road: Road, w: &Walker) -> f32 {
    if road == Road::PuttPalace { w.y.max(palace::floor(w.x, w.s)) } else { w.y }
}

/// One person on the road.
struct Seen {
    key: Key,
    who: Character,
    walker: Walker,
    robbing: bool,
    /// Has nothing to do but dance, for as long as they stand still.
    free: bool,
    /// Shaking a fist, for this long.
    angry: Option<f32>,
    ghost: bool,
    ride: Option<Ride>,
    /// Where they look: to the right and up, from where they face.
    gaze: (f32, f32),
    /// Their limbs and their place, for whoever is busy with a door.
    staged: Option<(Pose, Transform)>,
    /// That is because they repair a car.
    mends: bool,
    /// How long somebody has been running away with their hands up.
    scared: Option<f32>,
}

/// What a ghost rides on, and how many others got there first.
#[derive(Clone, Copy)]
struct Ride {
    cabin: Cabin,
    body: Body,
    /// How much lower that car is than others.
    low: f32,
    place: usize,
    /// Traffic has dark windows.
    dark: bool,
}

/// Somebody who is drawn: where they stand, and their limbs.
struct Figure {
    ground: Entity,
    person: Entity,
    who: Character,
    ghost: bool,
    /// Where they sit on what they ride, which takes a while to work out.
    perch: Option<((Cabin, usize, bool), (Transform, Pose))>,
    phase: f32,
    clock: f32,
    /// For how long somebody who is free stands still.
    still: f32,
    place: Transform,
    fresh: bool,
    /// How they stood when they went for a door, and how much of that has gone.
    before: Option<(Transform, Pose, f32)>,
    /// They were repairing a car in the last picture.
    mends: bool,
    /// The camera is in their head.
    unseen: bool,
    /// They stand beside the place where the rules have them, until they walk on.
    aside: bool,
    /// The foot that they stand on, and how wet their shoes are, 1..0.
    right: bool,
    wet: f32,
}

/// The view of whoever sits in somebody else's car: from their seat, turned to where they look.
pub fn beside(w: &sim::World, session: &Session, lows: &Lows, orbit: Vec2) -> Option<Transform> {
    let Act::Riding(vehicle) = w.foot?.act else { return None };
    let (b, kind) = (w.anywhere(vehicle)?, w.traffic.vehicles.get(vehicle as usize)?.kind.car());
    let cabin = Cabin::at(w, vehicle, kind);
    let first = session.remotes.iter().filter(|r| r.slot < w.me && r.foot.is_some_and(|f| f.act == Act::Riding(vehicle))).count();
    let car = Transform::from_translation(at(w.road, b.x, b.y, b.s)).with_rotation(lying(w.road, b.s, b.yaw)) * tuning::down(lows.of(w, vehicle));
    let look = facing(w.road, b.s, orbit.x) * Quat::from_rotation_x(orbit.y);
    Some(Transform::from_translation((car * cabin.frame()).transform_point(seat::beside(cabin.kind, first))).with_rotation(look))
}

impl Seen {
    /// Where they look from how they stand, or from how they sit in there.
    fn looks(&self, sits: Quat) -> (f32, f32) {
        let (side, up) = self.gaze;
        let side = match &self.ride {
            Some(ride) => {
                let ahead = sits * Vec3::NEG_Z;
                sim::wrap(side + self.walker.yaw - ride.body.yaw - ahead.x.atan2(-ahead.z))
            }
            None => side,
        };
        // Whoever looks at their own face from the front doesn't turn that face away.
        (side * ((3.0 - side.abs()) / 0.9).clamp(0.0, 1.0), up * 0.7)
    }
}

fn everybody(game: &Game, session: &Session, settings: &Settings, controls: Option<&Controls>, robbed: &Robbed, doors: &Doors, repairs: &Repairs, lows: &Lows) -> Vec<Seen> {
    let w = &game.world;
    // Whoever has hold of a car while its driver flies out of it.
    let robbing = |walker: &Walker| match walker.act {
        Act::Entering(vehicle, _) => robbed.0.iter().any(|v| v.vehicle == vehicle && v.since < 1.6),
        _ => false,
    };
    let playing = session.status == Status::Playing;
    // Ghosts on the same vehicle sit in the order of the grid, for everybody alike.
    let mut riders: Vec<(u32, u8)> = Vec::new();
    riders.extend(w.rides_on().map(|v| (v, w.me)));
    riders.extend(session.remotes.iter().filter(|_| playing).filter_map(|r| Some((r.life.rides_on(r.foot)?, r.slot))));
    let ride = |life: Life, foot: Walker, slot: u8| {
        let vehicle = life.rides_on(Some(foot))?;
        let own = (vehicle == w.ride && w.foot.is_none()).then(|| w.car.body());
        let body = own.or_else(|| w.anywhere(vehicle))?;
        let kind = w.traffic.vehicles.get(vehicle as usize)?.kind.car();
        let place = riders.iter().filter(|(v, other)| *v == vehicle && *other < slot).count();
        let driven = own.is_some() || w.driven.iter().any(|d| d.vehicle == vehicle);
        Some(Ride { cabin: Cabin::at(w, vehicle, kind), body, low: lows.of(w, vehicle), place, dark: !driven })
    };
    let staged = |key: Key| doors.pose(key).map(|p| (p, false)).or_else(|| Some((repairs.pose(key)?, true)));
    let mut all = Vec::new();
    if let Some(walker) = w.foot {
        let it = staged(Key::Me);
        let robbing = walker.robbing || robbing(&walker);
        let free = w.putt.is_some_and(|round| round.watching);
        all.push(Seen { free, key: Key::Me, who: crate::getaway::dressed(w, w.me, settings.worn(w.own_kind()).driver), walker, robbing, angry: None, ghost: w.is_ghost(), ride: ride(w.life, walker, w.me), gaze: controls.map_or((0.0, 0.0), |c| c.gaze(Some(&walker))), staged: it.map(|p| p.0), mends: it.is_some_and(|p| p.1), scared: None });
    }
    for r in session.remotes.iter().filter(|_| playing) {
        let Some(walker) = r.foot else { continue };
        let players = session.room.iter().flat_map(|room| &room.players);
        let player = players.into_iter().find(|p| p.id == r.id);
        let who = player.map_or(default(), |p| crate::getaway::dressed_player(w, p));
        let free = w.putt.is_some_and(|round| player.is_some_and(|p| usize::from(p.card.holes) > round.hole));
        let robbing = robbing(&walker);
        let it = staged(Key::Player(r.id));
        all.push(Seen { free, key: Key::Player(r.id), who, walker, robbing, angry: None, ghost: matches!(r.life, Life::Ghost { .. }), ride: ride(r.life, walker, r.slot), gaze: r.gaze, staged: it.map(|p| p.0), mends: it.is_some_and(|p| p.1), scared: None });
    }
    for v in &robbed.0 {
        let angry = match v.led {
            Some(_) => (v.shakes > 0.0 && v.shakes < 3.0 && v.walker.act == Act::Free).then_some(v.shakes),
            None => (!v.runs && (ANGRY..LEAVES).contains(&v.since)).then_some(v.since - ANGRY),
        };
        let staged = v.held.as_ref().and_then(|(path, t)| {
            let (pose, place) = path.driver(*t).0;
            Some((pose, doors.car(v.vehicle)? * place))
        });
        if v.held.is_some() && staged.is_none() {
            continue;
        }
        let scared = (v.runs && matches!(v.walker.act, Act::Free)).then_some(v.since - OUT);
        all.push(Seen { free: false, key: Key::Victim(v.vehicle), who: v.who, walker: v.walker, robbing: false, angry, ghost: false, ride: None, gaze: (0.0, 0.0), staged, mends: false, scared });
    }
    all
}

fn figures(
    mut commands: Commands,
    game: Res<Game>,
    session: Res<Session>,
    settings: Res<Settings>,
    (robbed, falls, emotes, doors, repairs, playing, moods): (Res<Robbed>, Res<Falls>, Res<Emotes>, Res<Doors>, Res<Repairs>, Res<table::Playing>, Res<Moods>),
    (mut dancers, mut steps): (ResMut<Dancers>, ResMut<Steps>),
    // Missing when only the menus are tried, without a network.
    (look, lows, haze, controls, voice): (Res<Look>, Res<Lows>, Option<Res<Haze>>, Option<Res<Controls>>, Option<Res<crate::voice::Voice>>),
    time: Res<Time<Real>>,
    mut people: Query<&mut Person>,
    mut places: Query<&mut Transform>,
    mut drawn: Local<HashMap<Key, Figure>>,
) {
    let road = game.world.road;
    let dt = if game.paused { 0.0 } else { time.delta_secs().min(0.05) };
    let all = everybody(&game, &session, &settings, controls.as_deref().filter(|_| !game.film.is_clip()), &robbed, &doors, &repairs, &lows);
    drawn.retain(|key, figure| {
        let stays = all.iter().any(|s| s.key == *key && s.who == figure.who && s.ghost == figure.ghost);
        if !stays {
            commands.entity(figure.ground).despawn();
        }
        stays
    });
    dancers.0.clear();
    steps.0.clear();
    for mut seen in all {
        let w = &seen.walker;
        let ground = match seen.ride {
            Some(Ride { body: b, low, .. }) => {
                Transform::from_translation(at(road, b.x, b.y, b.s)).with_rotation(lying(road, b.s, b.yaw)) * tuning::down(low)
            }
            None => Transform::from_translation(at(road, w.x, stands(road, w), w.s)).with_rotation(facing(road, w.s, w.yaw)),
        };
        // At the table everybody has a stool.
        let stool = match seen.key {
            Key::Me => table::seat_of(&game, &session, &playing, None),
            Key::Player(id) => table::seat_of(&game, &session, &playing, Some(id)),
            Key::Victim(_) => None,
        };
        let ground = stool.map_or(ground, |s| s.0);
        let figure = drawn.entry(seen.key).or_insert_with(|| {
            let spot = commands.spawn((ground, Visibility::default())).id();
            let person = if let Some(haze) = haze.as_ref().filter(|_| seen.ghost) {
                rig::spawn(&mut commands, &haze.0, &seen.who, spot, 0, None, None, true)
            } else {
                rig::spawn(&mut commands, &look.ink, &seen.who, spot, 0, None, None, true)
            };
            let place = Transform::IDENTITY;
            Figure { ground: spot, person, who: seen.who, ghost: seen.ghost, perch: None, phase: 0.0, clock: 0.0, still: 0.0, place, fresh: true, before: None, mends: false, unseen: false, aside: false, right: false, wet: 0.0 }
        });
        let fallen = falls.drawn(seen.key, road).filter(|_| seen.ride.is_none());
        // They only exist from the next frame on. Whoever goes through a door must not be seen anywhere else.
        let Ok(mut person) = people.get_mut(figure.person) else {
            if let Some((pose, there)) = seen.staged.or(fallen) {
                let there = Transform::from_matrix(ground.to_matrix().inverse() * there.to_matrix());
                figure.place = there;
                commands.entity(figure.person).insert(there).entry::<Person>().and_modify(move |mut p| p.pose = pose);
            }
            continue;
        };
        person.says = voice.as_ref().map_or(0.0, |voice| match seen.key {
            Key::Me => voice.own_mouth(&settings),
            Key::Player(id) => voice.mouth(id, &settings),
            Key::Victim(_) => 0.0,
        });
        person.wide = voice.as_ref().map_or(0.0, |voice| if let Key::Player(id) = seen.key { voice.wide(id, &settings) } else { 0.0 });
        let unseen = seen.key == Key::Me && settings.view.on_board() && doors.eyes().is_some_and(|e| e.1 > 0.5);
        let unseen = unseen || seen.key == Key::Me && (table::hides(&playing) || settings.view.on_board() && matches!(w.act, Act::Riding(_)));
        if figure.unseen != unseen {
            figure.unseen = unseen;
            commands.entity(figure.ground).insert(if unseen { Visibility::Hidden } else { Visibility::default() });
        }
        let pace = w.pace();
        figure.clock += dt;
        figure.phase += pace * dt / walk::step_length(pace) * std::f32::consts::PI;
        // How high above the ground they are, which is not level everywhere.
        let above = Walker { y: w.y - game.world.ground(w.x, w.s), ..*w };
        let above = crate::tumbling::crawls(&game.world, w).map_or(above, |act| Walker { act, ..above });
        let (mut want, mut place) = walk::pose(&above, &person.frame, figure.phase, figure.clock, seen.robbing);
        if let Some(share) = crate::tumbling::heaves(&game.world, w) {
            want = crate::tumbling::heave(share, figure.clock);
        }
        if let Some(ride) = seen.ride {
            let spot = (ride.cabin, ride.place, ride.dark);
            if figure.perch.is_none_or(|(at, _)| at != spot) {
                figure.perch = Some((spot, seat::perch(ride.cabin.kind, &seen.who, ride.place, ride.dark)));
            }
            if let Some((_, (there, sitting))) = figure.perch {
                (place, want) = (ride.cabin.frame() * there, sitting);
            }
        }
        let shown = match seen.key {
            Key::Me => emotes.me.as_ref(),
            Key::Player(id) => emotes.other(id),
            Key::Victim(_) => None,
        };
        let shown = shown.filter(|_| matches!(w.act, Act::Free | Act::Riding(_)));
        if let Some((_, high, chair)) = stool {
            (want, place) = (moods::moved(&person.frame, figure.clock, high, chair, moods.of(chair)), Transform::IDENTITY);
        }
        // The part of a dance that they are at, and which one.
        let mut dance = None;
        figure.still = if shown.is_none() && seen.free && stool.is_none() && pace < 0.3 && w.act == Act::Free { figure.still + dt } else { 0.0 };
        if figure.still > 1.2 {
            dance = Some((seen.who.pick(Slot::Celebration).part, figure.still - 1.2));
        }
        if let Some(shown) = shown {
            let (t, busy) = (shown.time(), seen.ride.is_some() || stool.is_some() || pace > 0.3);
            let sits = seen.ride.filter(|r| !r.dark).zip(figure.perch).and_then(|(r, (_, there))| {
                seat::shows(r.cabin.kind, there, &person.frame, r.place, shown.gesture(), t)
            });
            match (shown.gesture(), shown.emote) {
                _ if sits.is_some() => want = sits.unwrap_or(want),
                (Some(gesture), _) => {
                    let show = gestures::stand(gesture, &person.frame, t);
                    want = if busy { gestures::above(&want, &show) } else { show };
                }
                (None, protocol::Emote::Dance(which)) if !busy => dance = Some((which, t)),
                _ if seen.ride.is_some() || stool.is_some() => want = gestures::above(&want, &gestures::groove(t)),
                _ => {}
            }
        }
        if let Some((which, t)) = dance {
            want = rig::dance(which, t);
            if Slot::Celebration.parts().get(usize::from(which)).is_some_and(|p| p.floor) {
                dancers.0.push(ground);
            }
        }
        if let Some(t) = seen.angry {
            want = walk::shake_fist(t);
        }
        if let Some(t) = seen.scared {
            walk::panic(&mut want, t, t < STUMBLES);
        }
        if dance.is_none() && shown.is_none() && stool.is_none() && seen.angry.is_none() && seen.scared.is_none() && matches!(w.act, Act::Free | Act::Riding(_)) {
            want.look(seen.looks(place.rotation));
        }
        if fallen.is_some() {
            let own = if matches!(w.act, Act::Rising(_)) { rig::idle(0.0) } else { want };
            seen.staged = falls.rises(seen.key, road, &person.frame, ground, &own, pace > 0.3 || !matches!(w.act, Act::Rising(_) | Act::Free)).or(fallen);
        }
        // Smooths over the change from one thing to the next. A tumble is too quick for that.
        let quick = if matches!(w.act, Act::Tumbling(_)) { 40.0 } else { 16.0 };
        let share = if figure.fresh { 1.0 } else { (dt * quick).min(1.0) };
        if figure.mends != seen.mends {
            (figure.mends, figure.before) = (seen.mends, None);
        }
        if let Some((pose, there)) = seen.staged {
            // Goes by the door and not by where the rules have them, so nothing may lag behind.
            let there = Transform::from_matrix(ground.to_matrix().inverse() * there.to_matrix());
            let (from, limbs, gone) = figure.before.get_or_insert((figure.place, person.pose, if figure.fresh { 1.0 } else { 0.0 }));
            *gone = (*gone + dt / 0.14).min(1.0);
            let t = *gone * *gone * (3.0 - 2.0 * *gone);
            person.pose = limbs.blend(&pose, t);
            figure.place = Transform {
                translation: from.translation.lerp(there.translation, t),
                rotation: from.rotation.slerp(there.rotation, t),
                scale: from.scale.lerp(there.scale, t),
            };
            (figure.fresh, figure.aside) = (false, true);
            if let Ok(mut t) = places.get_mut(figure.ground) {
                *t = ground;
            }
            if let Ok(mut t) = places.get_mut(figure.person) {
                *t = figure.place;
            }
            continue;
        }
        figure.before = None;
        figure.fresh = false;
        person.pose = person.pose.blend(&want, share);
        // From beside the door to where they are, as they walk, and not by sliding.
        let walks = if figure.aside && w.act == Act::Free && !w.fixing { (dt * w.pace() * 1.4).min(1.0) } else { share };
        let level = Vec3::new(walks, share, walks);
        figure.place.translation += (place.translation - figure.place.translation) * level;
        figure.aside &= figure.place.translation.xz().distance(place.translation.xz()) > 0.02;
        figure.place.rotation = figure.place.rotation.slerp(place.rotation, share);
        figure.place.scale = figure.place.scale.lerp(place.scale, share);
        let stands = matches!(w.act, Act::Free | Act::Punching(_) | Act::Leaving(_)) && above.y < 0.05 && stool.is_none();
        if stands && seen.ride.is_none() && dance.is_none() && shown.is_none() {
            // Limbs lag a little behind, each in its own way, so only now it is known how low the feet are.
            let shoe = seen.who.pick(Slot::Shoes).part as usize % SOLES.len();
            let whole = ground * figure.place;
            let middle = skids::ground(road, ground.translation, w.s).0;
            let feet = walk::soles(&person.pose, &person.frame, &SOLES[shoe]).map(|(sole, way)| {
                let spot = whole.transform_point(sole);
                let floor = ground.translation.y + skids::ground(road, spot, w.s).0 - middle;
                (spot, whole.rotation * way, spot.y - floor)
            });
            let right = feet[1].2 < feet[0].2;
            let low = feet[usize::from(right)];
            person.pose.hips.y += (walk::bounce(figure.phase - LAG, pace) - low.2).clamp(-0.3, 0.3);
            // Both are down for a moment, which is not another step.
            if right != figure.right && (feet[0].2 - feet[1].2).abs() > 0.004 {
                figure.right = right;
                if pace > 0.4 && matches!(w.act, Act::Free | Act::Punching(_)) && !seen.ghost {
                    if skids::wets(&game.world, w.x, w.s) {
                        figure.wet = 1.0;
                    }
                    steps.0.push(Step { at: low.0.with_y(low.0.y - low.2), way: low.1, s: w.s, shoe, right, wet: figure.wet });
                    figure.wet = (figure.wet - 1.0 / DRIPS).max(0.0);
                }
            }
        }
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
    /// They look out of somebody else's car, and whether they did in the last frame.
    pub sits: bool,
    sat: bool,
    /// How far behind them it is now.
    reach: f32,
    /// How much further than usual it is from their car at a meet.
    further: f32,
    /// What is left of the move from one way of looking to the other, 1..0.
    left: f32,
    /// There is next to nothing between the two.
    soon: bool,
    /// They saw with their own eyes in the last frame on foot.
    inside: bool,
    was: Transform,
    last: Transform,
    /// Where the player was in the last frame.
    at: Vec3,
    /// How far a passenger looks over to the driver, who shows them something.
    aside: f32,
}

const BACK: f32 = 4.3;

impl View {
    /// Where a passenger looks. When the driver has something to say with their hands, that is over to them as far as it
    /// takes to see it, unless they look somewhere else on purpose.
    pub fn over(&mut self, w: &sim::World, session: &Session, emotes: &Emotes, orbit: Vec2, dt: f32) -> Vec2 {
        let vehicle = lift(w);
        let host = session.remotes.iter().find(|r| Some(r.ride) == vehicle && r.foot.is_none()).filter(|r| !r.kind.is_bike());
        let shows = host.and_then(|r| emotes.other(r.id)).is_some_and(|s| s.trick().is_none());
        let mut want = 0.0;
        if let (Some(r), Some(foot)) = (host.filter(|_| shows), w.foot) {
            let side = if crate::garage::fit(Cabin::at(w, r.ride, r.kind).kind).eye.x > 0.05 { 1.0 } else { -1.0 };
            let now = sim::wrap(orbit.x - foot.yaw);
            if now * side > -0.4 {
                want = side * (0.88 - now * side).max(0.0);
            }
        }
        self.aside += (want - self.aside) * (dt * 5.0).min(1.0);
        orbit + Vec2::X * self.aside
    }

    /// Moves the camera over from the car to the player and back, instead of cutting.
    /// Those who drive `on_board`, from the seat, see with their own `eyes` how they get there, and out.
    pub fn settle(&mut self, world: &sim::World, mut now: Transform, eyes: Option<(Transform, f32)>, on_board: bool, dt: f32) -> Transform {
        let on = world.foot.is_some();
        let begins = on_board && matches!(world.foot, Some(Walker { act: Act::Leaving(t), .. }) if t < 0.05);
        if let Some((eyes, share)) = eyes.filter(|_| on).or(begins.then_some((self.last, 1.0))) {
            now.translation = now.translation.lerp(eyes.translation, share);
            now.rotation = now.rotation.slerp(eyes.rotation, share);
            self.inside = share > 0.9;
        }
        let soon = on_board && self.inside;
        self.inside &= on;
        if self.on != on || self.sat != self.sits {
            self.sat = self.sits;
            // A new round is a cut.
            let near = self.last.translation.distance(now.translation) < 40.0;
            (self.on, self.left, self.was, self.soon) = (on, if near { 1.0 } else { 0.0 }, self.last, soon);
        }
        // Whoever is thrown off goes on flying, and the old view goes along. Otherwise it would stop and then run after them.
        let here = at(world.road, world.car.x, 0.0, world.car.s);
        let moved = here - std::mem::replace(&mut self.at, here);
        if moved.length() < 3.0 {
            self.was.translation += moved;
        }
        self.left = (self.left - dt / if self.soon { 0.12 } else { 0.4 }).max(0.0);
        let t = 1.0 - self.left;
        let shown = Transform {
            translation: self.was.translation.lerp(now.translation, t * t * (3.0 - 2.0 * t)),
            rotation: self.was.rotation.slerp(now.rotation, t * t * (3.0 - 2.0 * t)),
            ..now
        };
        self.last = if self.left > 0.0 { shown } else { now };
        self.last
    }

    /// Where the camera behind a car is at a meet when it is `zoom` times as far away as usual: not behind a wall or a post.
    pub fn out(&mut self, world: &sim::World, middle: Vec3, eye: Vec3, zoom: f32, dt: f32) -> Vec3 {
        if zoom <= 1.0 || !world.is_meet() {
            self.further = 0.0;
            return eye;
        }
        let place = |k: f32| middle.lerp(eye, k / zoom);
        let free = |k: &f32| {
            let p = place(*k);
            let (x, s) = on_road(world.road, p, world.car.s);
            world.road.keep_in(x, s, 0.35) == x && sim::meet::is_clear(world.road, sim::Vec3 { x, y: p.y, s }, 0.25)
        };
        let want = (0..=24).map(|i| 1.0 + (zoom - 1.0) * i as f32 / 24.0).take_while(free).last().unwrap_or(1.0) - 1.0;
        // In at once, and out again at leisure.
        self.further = if want < self.further { want } else { self.further + (want - self.further) * (dt * 5.0).min(1.0) };
        place(1.0 + self.further)
    }

    /// Over the player's shoulder, looking `orbit.x` to the right of the road and
    /// `orbit.y` up. Comes closer rather than going through a wall or a truck.
    pub fn behind(&mut self, world: &sim::World, w: &Walker, orbit: Vec2, zoom: f32, dt: f32) -> Transform {
        let on = world.rides_on();
        let ridden = on.and_then(|v| world.anywhere(v));
        let back = BACK * zoom + ridden.map_or(0.0, |b| b.half_length + 1.5);
        let near: Vec<(sim::Body, f32)> = (0..world.traffic.vehicles.len())
            .filter_map(|i| {
                let (b, tall) = (world.vehicle(i)?, world.traffic.vehicles[i].kind.size().1);
                // One sees over a bike that lies there. Otherwise it would push the camera into whoever fell off.
                let lies = world.is_bike(i as u32) && world.loose_at(i).is_some_and(|l| l.roll.abs() > 0.6);
                Some((b, if lies { tall.min(0.8) } else { tall }))
            })
            .chain(world.cars.iter().map(|b| (*b, 1.5)))
            .filter(|(b, _)| (b.s - w.s).abs() < 16.0)
            // Not what a ghost sits on, which it looks over from further back.
            .filter(|(b, _)| ridden.is_none_or(|r| (b.s - r.s).abs() + (b.x - r.x).abs() > 1.0))
            .collect();
        let free = |p: sim::Vec3| {
            (if world.road == Road::PuttPalace { palace::is_free(p) } else { world.road.keep_in(p.x, p.s, 0.35) == p.x && p.y > world.road.floor(p.x, p.s) + 0.3 && (!world.is_meet() || sim::meet::is_clear(world.road, p, 0.25)) })
                && !near.iter().any(|(b, height)| {
                    let ((sin, cos), dx, ds) = (b.yaw.sin_cos(), p.x - b.x, p.s - b.s);
                    let (side, ahead) = (dx * cos - ds * sin, dx * sin + ds * cos);
                    p.y < b.y + height + 0.25
                        && side.abs() < b.half_width + 0.3
                        && ahead.abs() < b.half_length + 0.3
                })
        };
        let ((sin, cos), (rise, flat)) = (orbit.x.sin_cos(), (-orbit.y).sin_cos());
        let head = sim::Vec3 { x: w.x, y: stands(world.road, w) + 1.55 + if on.is_some() { 1.0 } else { 0.0 }, s: w.s };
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
        let clear = (1..=steps).map(|i| back * i as f32 / steps as f32).take_while(|&far| free(spot(far))).last();
        let want = clear.unwrap_or(0.0).max(0.7);
        // In at once, and out again at leisure.
        self.reach = if want < self.reach || !self.on { want } else { self.reach + (want - self.reach) * (dt * 5.0).min(1.0) };
        let eye = spot(self.reach);
        let look = facing(world.road, w.s, orbit.x) * Quat::from_rotation_x(orbit.y);
        let ground = if world.road == Road::PuttPalace { palace::floor(eye.x, eye.s) } else { world.road.floor(eye.x, eye.s) };
        Transform::from_translation(at(world.road, eye.x, eye.y.max(ground + 0.25), eye.s)).with_rotation(look)
    }
}

// ----------------------------------------------------------------- Words

/// Seconds at a meet for which the screen says where one is.
pub const WELCOME: f32 = 4.0;

/// What the player can do right now without being in a moving car, for the middle of
/// the screen.
pub fn prompt(game: &Game, names: Names, has_sprinted: bool, has_walked: bool) -> Option<String> {
    let w = &game.world;
    if w.phase != Phase::Playing {
        return None;
    }
    let (door, fix) = (names.hint(Action::Door), names.hint(Action::Fix));
    match w.life {
        Life::Alive => {}
        Life::Dying(_) => return None,
        Life::Ghost { on, .. } => {
            let lives = LIVES.saturating_sub(w.deaths);
            let news = match lives {
                0 => "You are out, but the others are not. Watch them".into(),
                1 => "Back in your car at zero, for the last time".into(),
                _ => format!("Back in your car at zero    {lives} lives left"),
            };
            let act = match (on, w.passing()) {
                (Some(_), _) => format!("\n{door} Hop off"),
                (None, Some(v)) => {
                    let what = w.traffic.vehicles[v as usize].kind;
                    format!("\n{door} Hop on {}", name(what, v == w.own(w.me as usize)))
                }
                _ => String::new(),
            };
            return Some(news + &act);
        }
    }
    if let Some(text) = crate::tumbling::prompt(w, &names).filter(|_| !w.road.coasts()) {
        return Some(text);
    }
    let Some(walker) = &w.foot else {
        if w.road.coasts() {
            let still = w.car.speed.abs() < 3.0 && w.clock > 6.0 && w.crashed <= 0.0;
            return still.then(|| format!("Stuck?  {door} Back to the start"));
        }
        if w.is_meet() && w.disabled() && w.crashed <= 0.0 {
            return Some(format!("Broken down.  {door} Get out and repair it    {} Take another car", names.hint(Action::Car)));
        }
        // The tables and the machines are for people on foot, and so is having a look around.
        if w.is_meet() && !has_walked && w.clock >= WELCOME && w.car.speed.abs() < 0.5 {
            return Some(format!("{door} Get out"));
        }
        let stuck = w.disabled() && w.crashed <= 0.0;
        return stuck.then(|| format!("Broken down.  {door} Get out and repair it"));
    };
    if walker.fixing {
        let part = w.mending.map_or("car", |p| wear::name(w.car.kind, p));
        return Some(format!("Repairing the {part}  {:.0}%", w.fixing * 100.0));
    }
    if let Act::Entering(..) = walker.act {
        return walker.robbing.then(|| "Out you get!".into());
    }
    if let Act::Riding(_) = walker.act {
        return w.may_get_out().then(|| format!("{door} Get out"));
    }
    if walker.act != Act::Free {
        return None;
    }
    let mut lines = Vec::new();
    let near = |f: &&sim::Foe| f.mood == sim::Mood::Angry && f.is_up() && (f.walker.x - walker.x).hypot(f.walker.s - walker.s) < 7.0;
    if w.foes.iter().find(near).is_some() {
        lines.push(format!("{} Punch", names.hint(Action::Punch)));
    }
    if let Some(vehicle) = w.lift_at_hand() {
        lines.push(format!("{door} Ride along in {}", name(w.traffic.vehicles[vehicle as usize].kind, vehicle == w.own(w.me as usize))));
    } else if let Some(vehicle) = w.at_hand() {
        let what = w.traffic.vehicles[vehicle as usize].kind;
        let mine = vehicle == w.own(w.me as usize);
        let verb = if w.has_driver(vehicle) { "Steal" } else if w.is_bike(vehicle) { "Get on" } else { "Get into" };
        lines.push(format!("{door} {verb} {}", name(what, mine)));
    }
    if let Some(part) = w.work_at_hand() {
        let seconds = part.fix_seconds(w.car.damage.level(part));
        lines.push(format!("Hold {fix} to repair the {}  ({seconds:.1}\u{a0}s)", wear::name(w.car.kind, part)));
    } else if w.vehicle(w.ride as usize).is_some_and(|b| walker.gap(&b) < 6.0) {
        // Somewhere else on the car, worst first.
        let damage = &w.car.damage;
        let broken = Part::ALL.into_iter().filter(|p| !p.is_panel() && damage.step(*p) > 0);
        if let Some(part) = broken.max_by_key(|p| damage.level(*p)) {
            lines.push(format!("Broken: {}. Repair it {}", wear::name(w.car.kind, part), wear::whereabouts(w.car.kind, part)));
        }
    }
    if lines.is_empty() && !has_sprinted && w.boost > 0.1 {
        let cost = if w.putt.is_some() { "" } else { "  (uses boost)" };
        lines.push(format!("Hold {} to sprint{cost}", names.hint(Action::Run)));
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
        Kind::Dumper => "the dump truck".into(),
        Kind::Legend(CarKind::Woodie) => "the surf wagon".into(),
        Kind::Legend(car) => format!("the {}", lower(car)),
    }
}

/// Without the article some of their names start with.
fn lower(car: CarKind) -> String {
    let name = car.spec().name.to_lowercase();
    name.trim_start_matches("the ").trim_start_matches("la ").into()
}

/// A plate for a vehicle that belongs to nobody in the game.
pub fn plate_of(world: &sim::World, vehicle: u32) -> crate::plate::Plate {
    if let Some(Kind::Legend(car)) = world.traffic.vehicles.get(vehicle as usize).map(|v| v.kind)
        && let Some(plate) = legends::drivers::plate(car)
    {
        return plate;
    }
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
    use sim::{Car, Input, World};

    /// The camera neither stops nor jumps about when somebody is thrown off at speed.
    #[test]
    fn the_camera_goes_along_with_whoever_is_thrown_off() {
        let mut all = 0;
        for (speed, aside, yaw) in [(14.0, 0.0, 0.0), (26.0, 0.9, 0.0), (20.0, 0.0, 0.8), (22.0, 0.4, 0.0), (30.0, 0.0, 0.0), (22.0, 0.0, 0.35), (30.0, 0.5, -0.3), (18.0, 0.8, 0.15)] {
            let mut w = World::new(3, 1000.0).with_road(Road::CarMeet).with_car(CarKind::DirtBike).with_slot(0);
            (0..sim::TICK_RATE * 3).for_each(|_| w.step(Input::default(), &mut Vec::new()));
            // Into the tail of one of the cars that are parked there.
            let there = sim::meet::home(Road::CarMeet, 0).unwrap();
            let (sin, cos) = f32::sin_cos(yaw);
            w.car = Car::new(CarKind::DirtBike);
            (w.car.x, w.car.s, w.car.yaw, w.car.speed) = (there.x + aside - sin * 14.0, there.s - cos * 14.0, yaw, speed);
            let (mut view, dt) = (View::default(), 1.0 / 60.0);
            let (mut cams, mut men): (Vec<Vec3>, Vec<Vec3>) = default();
            let mut thrown = None;
            for frame in 0..240 {
                (0..4).for_each(|_| w.step(Input { throttle: if w.foot.is_none() { 1.0 } else { 0.0 }, ..Input::default() }, &mut Vec::new()));
                let eye = match &w.foot {
                    Some(p) => view.behind(&w, p, Vec2::new(yaw, -0.15), 1.0, dt),
                    None => Transform::from_translation(at(w.road, w.car.x - sin * 5.5, 2.2, w.car.s - cos * 5.5)).with_rotation(facing(w.road, w.car.s, yaw)),
                };
                if w.foot.is_some() && thrown.is_none() {
                    thrown = Some(frame);
                }
                cams.push(view.settle(&w, eye, None, false, dt).translation);
                men.push(at(w.road, w.car.x, 0.0, w.car.s));
            }
            let Some(from) = thrown else { continue };
            let pace = |all: &[Vec3], i: usize| (all[i] - all[i - 1]).xz().length() / dt;
            let worst = (from..240).map(|i| (pace(&cams, i) - pace(&men, i)).abs()).fold(0.0, f32::max);
            assert!(worst < 7.0, "thrown off after {speed} m/s, and the camera is {worst:.1} m/s faster or slower");
            all += 1;
        }
        assert!(all > 5, "only {all} were thrown off");
    }

    /// What is shown of them stays out of the shops and off the street as they do themselves, and gets up where they are.
    #[test]
    fn nobody_is_thrown_into_a_shop() {
        for road in Road::MEETS {
            let inside = |p: Vec3, from: f32| sim::meet::solids(road).any(|b| p.y < b.high - 0.1 && (p.x - b.x).abs() < b.half_width - 0.05 && (from - p.z - b.s).abs() < b.half_length - 0.05);
            let grid = sim::meet::grid(0);
            for i in 0..240 {
                let mut w = World::new(3, 1000.0).with_road(road).with_car(CarKind::DirtBike).with_slot(0);
                let (yaw, pace) = (i as f32 * 2.4, 6.0 + (i % 5) as f32 * 2.0);
                let mut p = Walker::at(0.0, grid.1 + 20.0, sim::wrap(yaw));
                (p.y, p.vx, p.vs, p.vy) = (0.5, yaw.sin() * pace, yaw.cos() * pace, 3.0 + (i % 3) as f32);
                // From all over the lot, but not out of something.
                (p.x, p.s) = ((i as f32 * 7.3) % 90.0 - 45.0, grid.1 - 40.0 + (i as f32 * 11.7) % 110.0);
                if road.keep_in(p.x, p.s, 1.0) != p.x || !sim::meet::is_clear(road, sim::Vec3 { x: p.x, y: 0.5, s: p.s }, 0.8) {
                    continue;
                }
                p.act = Act::Tumbling(0.0);
                w.foot = Some(p);
                let (mut falls, mut far) = (Falls::default(), 0.0_f32);
                falls.begin(Key::Me, throw(&w, &default(), &p, i, 1.0), 0.0);
                for _ in 0..240 {
                    (0..4).for_each(|_| w.step(Input::default(), &mut Vec::new()));
                    let Some(now) = w.foot.filter(|p| matches!(p.act, Act::Tumbling(_))) else { break };
                    let tie = ragdoll::tie(&falls.of(Key::Me).unwrap().doll, &now);
                    falls.go(Key::Me, &w, 1.0 / 60.0, Some(tie), sim::GRAVITY);
                    let doll = &falls.of(Key::Me).unwrap().doll;
                    assert!(!inside(doll.hips(), doll.from), "{road:?} {i}: in something at {} {}", doll.hips(), doll.from);
                    far = far.max((doll.hips() - tie.at).xz().length());
                }
                assert!(far < 8.0, "{road:?} {i}: {far:.1} m away from where they are");
            }
        }
    }
}
