//! `--repairs <dir>`: a hidden run in which somebody repairs one part after another, with a picture of every
//! third frame. Time goes by in even steps, as for the postcards.
//!
//! `--only "0:front-left=90 1:engine=90:near"` names the takes: a number of the garage, what is broken, and
//! what differs from the usual:
//! - `near`, `side`, `far`, `under` or `player`: where the camera is
//! - `from=X,Z`: where they stand at first, in meters to the right and behind the middle of the car
//! - `who=3`: one of the cast
//! - `lies`: the bike lies on its side at first
//! - `leaves=0.5`: they have had enough when it is that far
//! - `hit=0.5`: a car sends them flying when it is that far
//! - `rival`: another player does it, and we look on
//! - `every`: a picture of every frame
//! - `time`: no pictures, but how long frames take while they work, and then without a repair
//!
//! `--repairs-of-others <dir>` is for a match, with `--net-create`: it stays behind another player and takes
//! pictures while they repair something.

use std::time::Duration;

use bevy::{app::AppExit, prelude::*, render::view::screenshot::save_to_disk, time::TimeUpdateStrategy};
use sim::{Act, Body, CarKind, Input, Phase, Walker};

use super::Repairs;
use crate::{
    Game, MatchSetup,
    foot::Key,
    hud::Hud,
    input::{self, Controls},
    menu::Menu,
    net::{Remote, Session, Status},
    offscreen::Canvas,
    people::{cast, rig::Joint},
    scene::Still,
    settings::Settings,
    timing, wear,
};

const RATE: u32 = 60;
/// For the shaders, and for whoever takes the car to pieces.
const READY: u32 = 80;
const TIMED: u32 = 200;

#[derive(Resource)]
struct Rehearsal {
    folder: String,
    takes: Vec<String>,
    now: usize,
    frame: u32,
    warm: u32,
    /// Seconds that the repair takes.
    takes_long: f32,
    body: Body,
}

pub fn plugin(app: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned());
    if let Some(folder) = value("--repairs-of-others") {
        app.insert_resource(Onlooker { folder, taken: 0, frame: 0 })
            .add_systems(Update, (keep_near.after(crate::net::Receive).before(crate::advance), look_on.after(super::dress)));
    }
    let Some(folder) = value("--repairs") else { return };
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("Could not create {folder}: {e}");
    }
    let takes = value("--only").unwrap_or("0:front-left=90 0:engine=90 0:left=60".into());
    let takes = takes.split_whitespace().map(Into::into).collect();
    let body = sim::Car::new(CarKind::Coupe).body();
    app.insert_resource(Rehearsal { folder, takes, now: 0, frame: 0, warm: 0, takes_long: 0.0, body })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / RATE))
        .add_systems(First, prepare)
        .add_systems(Update, press.after(input::look_around).before(crate::advance))
        .add_systems(Update, guest.after(crate::net::Receive).before(crate::scene::Draw))
        .add_systems(Update, film.after(super::dress))
        .add_systems(PostUpdate, clear.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate));
}

#[derive(Resource)]
struct Onlooker {
    folder: String,
    taken: usize,
    frame: u32,
}

/// Waits a little behind them, wherever they go.
fn keep_near(session: Res<Session>, mut game: ResMut<Game>) {
    if let Some(r) = session.remotes.first().filter(|_| session.status == Status::Playing) {
        // The server throws out whoever jumps there.
        game.bot = game.world.car.s < r.foot.map_or(r.car.s, |f| f.s) - 25.0;
        if !game.bot {
            game.world.car.speed *= 0.9;
        }
    }
}

fn look_on(mut commands: Commands, mut it: ResMut<Onlooker>, (session, game): (Res<Session>, Res<Game>), repairs: Res<Repairs>, mut still: ResMut<Still>, canvas: Res<Canvas>) {
    let Some(r) = session.remotes.first() else { return };
    let (x, s) = r.foot.map_or((r.car.x, r.car.s), |f| (f.x, f.s));
    still.0 = Some([x - 3.0, 3.4, s - 4.4, x + 0.4, 0.7, s, 50.0]);
    it.frame += 1;
    if let Some(f) = r.foot.filter(|f| f.fixing && it.frame.is_multiple_of(20)) {
        let car = game.world.loose_at(r.ride as usize).map(|l| (l.body.x, l.body.s, l.empty.map(|e| e.damage)));
        println!("repairs at {:.1} {:.1}, car {car:?}, we at {:.0}, job {}", f.x, f.s, game.world.car.s, repairs.jobs.contains_key(&Key::Player(r.id)));
    }
    if it.frame.is_multiple_of(6) && it.taken < 300 && let Some(job) = repairs.jobs.get(&Key::Player(r.id)) {
        let name = format!("{}/other-{:03}.png", it.folder, it.taken);
        println!("{name}: {:?} {:.2}, busy {:?}", job.plan.part, job.shown, r.foot.map(|f| f.fixing));
        commands.spawn(canvas.shot()).observe(save_to_disk(name));
        it.taken += 1;
    }
}

fn clear(it: Res<Rehearsal>, mut hud: Query<&mut Visibility, With<Hud>>) {
    if it.takes.get(it.now).is_some_and(|t| !has(t, "player")) {
        hud.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    }
}

fn has(take: &str, word: &str) -> bool {
    take.split(':').any(|w| w == word)
}

fn number(take: &str, name: &str) -> Option<f32> {
    take.split(':').find_map(|w| w.strip_prefix(name)?.strip_prefix('=')?.parse().ok())
}

fn broken(take: &str) -> &str {
    take.split(':').nth(1).unwrap_or_default()
}

fn prepare(mut it: ResMut<Rehearsal>, mut game: ResMut<Game>, mut settings: ResMut<Settings>, mut menu: ResMut<Menu>) {
    menu.automated = true;
    settings.commentator = false;
    let Some(take) = it.takes.get(it.now).cloned() else { return };
    if it.warm < 400 {
        (it.warm, it.frame) = (it.warm + 1, 0);
    }
    if it.frame == 0 {
        if let Some(who) = number(&take, "who") {
            settings.driver = cast::look(who as usize);
        }
        let own = take.split(':').next().and_then(|n| n.parse().ok()).map_or(settings.car, CarKind::from_index);
        let setup = MatchSetup { road: game.road, seed: 7, density: 1, ..default() };
        game.at = Some(900.0);
        game.begin(setup, own, false);
        game.world.skip_intro();
    }
    let w = &mut game.world;
    w.phase = Phase::Playing;
    let own = w.ride;
    if it.frame == 0 {
        (0..w.traffic.vehicles.len() as u32).filter(|i| *i != own).for_each(|i| w.drive_off(i));
        it.body = Body { x: 2.0, s: 940.0, yaw: 0.0, vx: 0.0, vs: 0.0, ..w.car.body() };
        w.drop_ball(400.0);
    }
    if it.frame < READY {
        let damage = wear::parse(broken(&take));
        let part = sim::Part::ALL.into_iter().max_by_key(|p| damage.level(*p)).unwrap_or(sim::Part::Engine);
        it.takes_long = sim::Part::ALL.into_iter().filter(|p| damage.step(*p) > 0).map(|p| p.fix_seconds(damage.level(p))).sum();
        let b = it.body;
        // Not before the car is there, as `wear::parked` looks at it only when something changes.
        let damage = if it.frame < 10 { default() } else { damage };
        w.abandon(own, b, damage);
        w.car.damage = damage;
        if has(&take, "lies") {
            w.loose.iter_mut().filter(|l| l.vehicle == own).for_each(|l| l.roll = -sim::LYING);
        }
        let place = wear::spot(w.car.kind, part);
        let mut at = Vec3::new(place.x + part.place().0 * 0.55, 0.0, place.z * 0.98 - if part.place().0 == 0.0 { part.place().1.signum() * 0.6 } else { 0.55 });
        if let Some((x, z)) = take.split(':').find_map(|w| w.strip_prefix("from=")?.split_once(',')) {
            at = Vec3::new(x.parse().unwrap_or(at.x), 0.0, z.parse().unwrap_or(at.z));
        }
        w.foot = Some(Walker::at(b.x + at.x, b.s - at.z, 0.4));
        if has(&take, "rival") {
            // The other one has the player's place, and we stand by.
            w.foot = Some(Walker::at(b.x - 5.0, b.s - 9.0, 0.4));
        }
    }
}

/// Holds the button down.
fn press(it: Res<Rehearsal>, mut game: ResMut<Game>, mut controls: ResMut<Controls>, mut bored: Local<bool>) {
    let Some(take) = it.takes.get(it.now) else { return };
    let whole = game.world.car.damage.is_whole();
    // For good: what was done goes back slowly after they let go.
    *bored = it.frame >= READY && (*bored || number(take, "leaves").is_some_and(|share| game.world.fixing >= share));
    let at_it = it.frame >= READY && !has(take, "rival") && !(has(take, "time") && it.frame > READY + TIMED);
    if number(take, "hit").is_some_and(|share| game.world.fixing >= share) && !*bored {
        *bored = true;
        if let Some(w) = &mut game.world.foot {
            (w.vx, w.vs, w.vy, w.act, w.fixing) = (-4.0, 2.0, 4.5, Act::Tumbling(0.0), false);
        }
    }
    let mut drive = Input { fix: at_it && !whole && !*bored, ..default() };
    if *bored && number(take, "hit").is_none() {
        drive.walk = (-1.0, -0.4);
    }
    controls.drive = drive;
    (game.paused, game.hands_off, game.bot) = (false, false, false);
}

/// Somebody else at the player's own car, as the connection would tell it.
fn guest(it: Res<Rehearsal>, mut session: ResMut<Session>, mut game: ResMut<Game>) {
    let Some(take) = it.takes.get(it.now).filter(|t| has(t, "rival")) else { return };
    let damage = wear::parse(broken(take));
    let part = sim::Part::ALL.into_iter().max_by_key(|p| damage.level(*p)).unwrap_or(sim::Part::Engine);
    let place = wear::spot(game.world.car.kind, part);
    let (b, busy) = (it.body, it.frame >= READY);
    let (x, s) = (b.x + place.x + part.place().0 * 0.55, b.s - place.z + if part.place().0 == 0.0 { part.place().1.signum() * 0.6 } else { 0.5 });
    let done = it.frame > READY + (it.takes_long * RATE as f32) as u32 + 8;
    let ride = game.world.ride;
    if done {
        game.world.mend(ride, sim::Damage::default());
        game.world.car.damage = sim::Damage::default();
    }
    session.status = Status::Playing;
    let foot = Walker { fixing: busy && !done, ..Walker::at(x, s, 0.3) };
    session.remotes = vec![Remote { id: 1, slot: 1, kind: game.world.car.kind, car: sim::Vec3 { x, y: 0.0, s }, foot: Some(foot), ride, damage, ..Remote::default() }];
}

fn film(
    mut commands: Commands,
    mut it: ResMut<Rehearsal>,
    game: Res<Game>,
    repairs: Res<Repairs>,
    mut still: ResMut<Still>,
    canvas: Res<Canvas>,
    mut exit: MessageWriter<AppExit>,
) {
    let it = &mut *it;
    let frame = it.frame;
    it.frame += 1;
    let Some(take) = it.takes.get(it.now) else {
        if frame > 200 {
            exit.write(AppExit::Success);
        }
        return;
    };
    let w = &game.world;
    if has(take, "time") {
        if frame == 2 {
            timing::run_free();
        }
        for (from, what) in [(READY, "at work"), (READY + TIMED + 60, "standing by")] {
            if frame == from {
                timing::restart();
            } else if frame == from + TIMED {
                println!("---- {take}, {what}, {:.2} done", w.fixing);
                timing::report();
            }
        }
        if frame > READY + TIMED * 2 + 70 {
            (it.now, it.frame) = (it.now + 1, 0);
        }
        return;
    }
    let key = if has(take, "rival") { Key::Player(1) } else { Key::Me };
    let part = sim::Part::ALL.into_iter().max_by_key(|p| wear::parse(broken(take)).level(*p)).unwrap_or(sim::Part::Engine);
    let spot = wear::spot(w.car.kind, part);
    let (x, end) = (part.place().0, spot.z.signum());
    let look = |eye: Vec3, aim: Vec3| {
        let b = it.body;
        [b.x + eye.x, eye.y, b.s - eye.z, b.x + aim.x, aim.y, b.s - aim.z, 46.0]
    };
    let out = if x == 0.0 { Vec3::Z * end } else { Vec3::X * x };
    let along = if x == 0.0 { Vec3::X } else { Vec3::Z };
    let aim = spot.with_y(0.75) + out * 0.3;
    still.0 = match take.split(':').find(|w| ["near", "side", "far", "under", "player"].contains(w)) {
        Some("near") => Some(look(aim + out * 1.5 + along * 1.5 + Vec3::Y * 0.8, aim)),
        Some("side") => Some(look(aim + out * 0.3 + along * 3.4 + Vec3::Y * 0.35, aim)),
        Some("far") => Some(look(aim + out * 4.6 + along * 4.0 + Vec3::Y * 1.9, aim)),
        Some("under") => Some(look(aim + out * 1.2 + along * 2.4 - Vec3::Y * 0.35, aim.with_y(0.3))),
        Some("player") => None,
        _ => Some(look(aim + out * 2.0 + along * 2.7 + Vec3::Y * 1.0, aim)),
    };
    let every = if has(take, "every") { 1 } else { 3 };
    let ends = READY + ((it.takes_long + 1.4) * RATE as f32) as u32;
    if (READY..=ends).contains(&frame) && (frame - READY).is_multiple_of(every) {
        let name = format!("{}/{}-{:03}.png", it.folder, take.replace([':', '=', ','], "-"), (frame - READY) / every);
        commands.spawn(canvas.shot()).observe(save_to_disk(name));
    }
    // How far the hands are from what they hold, which is hard to see from one side.
    if let Some(job) = repairs.jobs.get(&key) && (frame - READY).is_multiple_of(30) {
        let places = job.now.0.places(&job.frame);
        let hands = [Joint::HandL, Joint::HandR].map(|j| job.now.1.transform_point(places[j as usize].transform_point(Vec3::Y * -0.05)));
        let near = |hand: Vec3| job.things.iter().map(|t| (t.1.translation.distance(hand) * 100.0) as i32).min();
        println!("{take} {frame}: {:?} {:.2}, hands {:?} cm from a tool", job.plan.part, job.shown, hands.map(near));
    }
    if frame > ends + 4 {
        (it.now, it.frame) = (it.now + 1, 0);
    }
}
