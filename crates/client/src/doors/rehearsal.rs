//! `--doors <dir>`: a hidden run that gets in and out of cars, and takes a picture of every third frame. Time
//! goes by in even steps, as for the postcards.
//!
//! `--only "0:out 0:in:right:back van:steal"` names the takes: a car, what is done, and what differs from the
//! usual. Cars are numbers of the garage, or `car`, `van`, `truck`, `taxi`, `legend` and `club` from the road.
//! - `out`, `in` or `steal`
//! - `right`: from the side without the wheel
//! - `front`, `back`, `far`, `top`, `inside` or `player`: where the camera is. Without it, square to the door
//! - `hurt`, `torn` or `gone`: what happened to that door before
//! - `off`: they run or drive off as soon as they can
//! - `hood`: nobody does anything, but there is one of these with its hood up
//! - `every`: a picture of every frame
//! - `roll`: the car isn't quite standing yet
//! - `lies`: the bike lies on its side
//! - `tune_lifted`, or whatever else a car wears in the settings file
//!
//! `--doors-of-others <dir>` is for a match, with `--net-create`: it stays behind another player and takes
//! pictures while they use a door.

use std::{sync::Arc, time::Duration};

use bevy::{app::AppExit, prelude::*, render::view::screenshot::save_to_disk, time::TimeUpdateStrategy};
use sim::{Act, Body, CarKind, Damage, Input, Kind, Loose, Part, Phase, Walker, World};

use super::swing::Doors;
use crate::{
    Game, MatchSetup,
    hud::Hud,
    input::{self, Controls},
    menu::Menu,
    net::Session,
    offscreen::Canvas,
    rough::crew,
    scene::{Look, Still},
    settings::Settings,
    shop::Wear,
};

const RATE: u32 = 60;
/// For the shaders, and for whoever builds the door.
const READY: u32 = 80;

#[derive(Resource)]
struct Rehearsal {
    folder: String,
    takes: Vec<String>,
    now: usize,
    frame: u32,
    /// Frames until the first one, for the shaders.
    warm: u32,
    vehicle: u32,
    body: Body,
    done: bool,
}

pub fn plugin(app: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned());
    if let Some(folder) = value("--doors-of-others") {
        app.insert_resource(Onlooker { folder, taken: 0, frame: 0 })
            .add_systems(Update, (keep_near.after(crate::net::Receive).before(crate::advance), look_on.after(super::swing::Swung)));
    }
    let Some(folder) = value("--doors") else { return };
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("Could not create {folder}: {e}");
    }
    let takes = value("--only").unwrap_or("0:out 0:in car:steal".into());
    let takes = takes.split_whitespace().map(Into::into).collect();
    let body = sim::Car::new(CarKind::Coupe).body();
    app.insert_resource(Rehearsal { folder, takes, now: 0, frame: 0, warm: 0, vehicle: 0, body, done: false })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / RATE))
        .add_systems(First, prepare)
        .add_systems(Update, press.after(input::look_around).before(crate::advance))
        .add_systems(Update, film.after(super::swing::Swung))
        .add_systems(PostUpdate, clear.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate));
}

#[derive(Resource)]
struct Onlooker {
    folder: String,
    taken: usize,
    frame: u32,
}

/// Drives until it is near enough to see all of it. The server takes nobody who only turns up there.
fn keep_near(session: Res<Session>, mut game: ResMut<Game>) {
    if let Some(r) = session.remotes.first() {
        game.bot = game.world.car.s < r.foot.map_or(r.car.s, |f| f.s) - 20.0;
    }
}

fn look_on(
    mut commands: Commands,
    mut it: ResMut<Onlooker>,
    session: Res<Session>,
    game: Res<Game>,
    doors: Res<Doors>,
    mut still: ResMut<Still>,
    canvas: Res<Canvas>,
) {
    let Some(r) = session.remotes.first() else { return };
    let (x, s) = r.foot.map_or((r.car.x, r.car.s), |f| (f.x, f.s));
    still.0 = Some([x - 2.6, 4.4, s - 4.4, x + 0.6, 0.7, s, 50.0]);
    let through = r.foot.is_some_and(|f| matches!(f.act, Act::Leaving(_) | Act::Entering(..)));
    let busy = through || doors.pose(crate::foot::Key::Player(r.id)).is_some() || doors.closing(r.ride).is_some();
    it.frame += 1;
    if it.frame.is_multiple_of(3) && it.taken < 400 && busy {
        let name = format!("{}/other-{:03}.png", it.folder, it.taken);
        let pose = doors.pose(crate::foot::Key::Player(r.id));
        let of = r.foot.and_then(|f| if let Act::Entering(v, _) = f.act { Some(v) } else { None }).unwrap_or(r.ride);
        let car = game.world.vehicle(of as usize).map(|b| (b.x, b.s));
        println!("{name}: {:?} {} at {x:.1} {s:.1}, figure {:?}, car {of} {car:?}", r.foot.map(|f| f.act), pose.is_some(), pose.map(|p| p.1.translation));
        commands.spawn(canvas.shot()).observe(save_to_disk(name));
        it.taken += 1;
    }
}

fn clear(mut hud: Query<&mut Visibility, With<Hud>>) {
    hud.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
}

fn has(take: &str, word: &str) -> bool {
    take.split(':').any(|w| w == word)
}

/// Finds the car on the road that a take is about. None for the player's own.
fn wanted(w: &World, take: &str) -> Option<u32> {
    let name = take.split(':').next().unwrap_or_default();
    if name.parse::<u8>().is_ok() {
        return None;
    }
    let fits = |i: u32, kind: Kind| match name {
        "van" => kind == Kind::Van,
        "truck" => kind == Kind::Truck,
        "taxi" => kind == Kind::Taxi,
        "legend" => matches!(kind, Kind::Legend(_)),
        "club" => crew::style(w, i).is_some(),
        _ => kind == Kind::Car && crew::style(w, i).is_none(),
    };
    let all = w.traffic.vehicles.iter().enumerate();
    all.map(|(i, v)| (i as u32, v.kind)).find(|(i, kind)| fits(*i, *kind)).map(|(i, _)| i)
}

fn prepare(mut it: ResMut<Rehearsal>, mut game: ResMut<Game>, mut settings: ResMut<Settings>, mut menu: ResMut<Menu>) {
    menu.automated = true;
    settings.commentator = false;
    let Some(take) = it.takes.get(it.now).cloned() else { return };
    if it.warm < 400 {
        (it.warm, it.frame) = (it.warm + 1, 0);
    }
    if it.frame == 0 {
        let own = take.split(':').next().and_then(|n| n.parse().ok()).map_or(settings.car, CarKind::from_index);
        let mine = take.starts_with(|c: char| c.is_ascii_digit());
        settings.looks.put(own, Wear::from_text(&take.replace(':', " ")));
        let mut setup = MatchSetup { road: game.road, seed: 7, density: 1, ..default() };
        game.at = Some(900.0);
        game.begin(setup, own, false);
        // Not everybody is on the road every time.
        while !mine && wanted(&game.world, &take).is_none() && setup.seed < 90 {
            setup.seed += 1;
            game.begin(setup, own, false);
        }
        if !mine && wanted(&game.world, &take).is_none() {
            println!("{take}: not on this road");
        }
        game.world.skip_intro();
        it.done = false;
    }
    let w = &mut game.world;
    w.phase = Phase::Playing;
    let own = w.ride;
    if it.frame == 0 {
        let vehicle = wanted(w, &take).unwrap_or(own);
        it.vehicle = vehicle;
        for i in (0..w.traffic.vehicles.len() as u32).filter(|i| *i != vehicle && *i != own) {
            w.drive_off(i);
        }
        let v = w.traffic.vehicles[vehicle as usize];
        let (half_width, _, half_length) = v.kind.size();
        it.body = Body { half_width, half_length, mass: v.kind.mass(), x: 2.0, s: 940.0, ..w.car.body() };
        (it.body.yaw, it.body.vx, it.body.vs) = (0.0, 0.0, 0.0);
        if vehicle != own {
            Arc::make_mut(&mut w.traffic.vehicles)[vehicle as usize].speed = 0.0;
        }
        w.drop_ball(400.0);
    }
    let mut damage = Damage::default();
    if let Some(level) = [("hurt", 35), ("torn", 60), ("gone", 100)].iter().find(|h| has(&take, h.0)).map(|h| h.1) {
        let part = if has(&take, "right") { Part::Right } else { Part::Left };
        damage.set(part, level);
    }
    // Everything stays where it is until it begins.
    if it.frame < READY {
        let mut b = it.body;
        if has(&take, "roll") {
            b.vs = 4.0;
            b.s -= 4.0 * (READY - it.frame) as f32 / RATE as f32;
        }
        if has(&take, "out") {
            (w.car.x, w.car.s, w.car.yaw, w.car.speed, w.car.damage) = (b.x, b.s, 0.0, b.vs, damage);
            return;
        }
        if has(&take, "steal") {
            let sits = Loose { vehicle: it.vehicle, body: b, rise: 0.0, roll: 0.0, roll_speed: 0.0, wrecked: None, accel: 0.0, aim: b.x, empty: None };
            w.put(sits);
        } else {
            w.abandon(it.vehicle, b, damage);
            if has(&take, "lies") {
                w.loose.iter_mut().filter(|l| l.vehicle == it.vehicle).for_each(|l| l.roll = -sim::LYING);
            }
        }
        if it.vehicle != own {
            w.abandon(own, Body { s: b.s - 40.0, half_width: 0.9, half_length: 2.0, ..b }, Damage::default());
        }
        let side = if has(&take, "right") { 1.0 } else { -1.0 };
        let kind = w.traffic.vehicles[it.vehicle as usize].kind;
        let (x, s) = sim::door(kind, &b, side);
        w.foot = Some(Walker { vs: b.vs, ..Walker::at(x + side * 0.5, s - 0.9, -side * 0.6) });
    }
}

/// Presses the buttons.
fn press(it: Res<Rehearsal>, mut game: ResMut<Game>, mut controls: ResMut<Controls>) {
    let Some(take) = it.takes.get(it.now) else { return };
    let mut drive = Input { door: it.frame == READY && !has(take, "hood"), ..default() };
    if has(take, "off") && it.frame > READY + 6 {
        (drive.walk, drive.run, drive.throttle) = ((0.0, 1.0), true, 1.0);
    }
    controls.drive = drive;
    (game.paused, game.hands_off, game.bot) = (false, false, false);
}

fn film(
    mut commands: Commands,
    mut it: ResMut<Rehearsal>,
    game: Res<Game>,
    doors: Res<Doors>,
    mut still: ResMut<Still>,
    canvas: Res<Canvas>,
    (look, mut meshes, mut raised): (Res<Look>, ResMut<Assets<Mesh>>, Local<Vec<Entity>>),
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
    if frame == READY - 40 {
        raised.drain(..).for_each(|e| commands.entity(e).despawn());
        let kind = w.car.kind;
        if has(take, "hood") && let Some(hood) = super::hood(&crate::trim::whole(kind, crate::garage::paint(kind), default()), kind) {
            let car = crate::track::at(w.road, it.body.x + 3.4, 0.0, it.body.s);
            for (shape, place) in [(&hood.rest, default()), (&hood.bay, default()), (&hood.lid, hood.place(1.0))] {
                let part = (Mesh3d(meshes.add(shape.build())), MeshMaterial3d(look.ink.clone()), Transform::from_translation(car) * place);
                raised.push(commands.spawn(part).id());
            }
        }
    }
    let side = if has(take, "right") { 1.0 } else { -1.0 };
    let (long, wide) = (it.body.half_length, it.body.half_width);
    let ahead = sim::door(w.traffic.vehicles[it.vehicle as usize].kind, &it.body, side).1 - it.body.s;
    let far = wide + 3.6;
    let view = match take.split(':').find(|w| ["front", "back", "far", "top", "inside", "player", "hood"].contains(w)) {
        Some("front") => Some((Vec3::new(side * (wide + 2.0), 1.5, ahead + 3.2), Vec3::new(side * wide, 0.8, ahead - 0.3))),
        Some("back") => Some((Vec3::new(side * (wide + 1.9), 1.8, ahead - 3.2), Vec3::new(side * wide, 0.8, ahead))),
        Some("far") => Some((Vec3::new(side * (wide + 5.0), 2.4, -long - 3.5), Vec3::new(side * wide, 0.7, 0.0))),
        Some("top") => Some((Vec3::new(side * (wide + 1.0), 4.4, ahead - 0.8), Vec3::new(side * (wide + 0.2), 0.5, ahead))),
        Some("inside") => Some((Vec3::new(-side * 0.35, 1.5, ahead - 2.2), Vec3::new(side * wide, 0.7, ahead + 0.2))),
        Some("player") => None,
        Some("hood") => Some((Vec3::new(0.9, 2.3, long + 2.4), Vec3::new(3.4, 0.7, long * 0.4))),
        _ => Some((Vec3::new(side * far, 1.35, ahead + 0.1), Vec3::new(0.0, 0.85, ahead))),
    };
    still.0 = view.map(|(eye, aim)| {
        let b = it.body;
        [b.x + eye.x, eye.y, b.s + eye.z, b.x + aim.x, aim.y, b.s + aim.z, 46.0]
    });
    let every = if has(take, "every") { 1 } else { 3 };
    let ends = READY + if has(take, "steal") { 156 } else { 84 };
    if frame + 3 >= READY && (frame + 3 - READY).is_multiple_of(every) && frame <= ends {
        let name = format!("{}/{}-{:03}.png", it.folder, take.replace(':', "-"), (frame + 3 - READY) / every);
        commands.spawn(canvas.shot()).observe(save_to_disk(name));
    }
    // What the rules say, next to what is seen.
    if frame == READY + 2 && w.foot.is_none_or(|f| f.act == Act::Free) {
        println!("{take}: nothing happened");
    }
    if !it.done && frame > READY + 2 && w.foot.is_none_or(|f| f.act == Act::Free) {
        it.done = true;
        println!("{take}: done after {:.2} s, the door {:?}", (frame - READY) as f32 / RATE as f32, doors.car(it.vehicle).is_some());
    }
    if frame > ends + 4 {
        (it.now, it.frame) = (it.now + 1, 0);
    }
}
