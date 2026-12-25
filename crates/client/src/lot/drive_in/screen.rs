//! Puts the films on the screen, and lets everybody say what they think of them. What is on depends on nothing but the
//! clock of the match, which is the same for everybody. Cheers and boos are the horns and gestures one sees anyway.

use bevy::{
    camera::{primitives::Aabb, visibility::NoAutoAabb},
    light::NotShadowCaster,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use protocol::Emote;

use super::{
    films::{self, FILMS},
    pen::{EDGE, Pen, Words},
    *,
};
use crate::{audio::Play, clips::{Cast, Told}, emotes::Emotes, net::{Session, Status}, people::gestures::Gesture, scene::{Draw, Eye}, settings::{Screen, Settings}, signals::Signals};

/// Pictures a second, as from a hand that turns the crank.
const RATE: f64 = 12.0;
/// Whoever holds the horn longer than this wants their money back.
const HELD: f32 = 0.8;
/// What is lost in a second without anybody.
const COOLS: f32 = 0.14;
/// How long the stars are up.
const STARS: f32 = 4.0;
/// The middle of the dial.
const DIAL: Vec3 = Vec3::new(0.0, 2.95, 102.95);

/// Shows another part of the program, for pictures.
#[derive(Resource, Default)]
pub struct Skip(pub f64);

#[derive(Component)]
struct Canvas {
    shown: Option<i64>,
    words: Words,
}

/// What a film throws at the lawn, and what is on its way there from another thread.
#[derive(Component)]
struct Spill {
    film: usize,
    next: Option<Task<Mesh>>,
}

/// The color of each film from afar.
const SPILLS: [Rgb; 6] = [0xCBD4E0, 0x5EAAD0, 0x7EC882, 0xE2A242, 0xE8A648, 0xF0B44C];

#[derive(Component)]
struct Needle;

/// The line under the needle, and what it says.
#[derive(Component)]
struct Verdict(&'static str);

#[derive(Component)]
struct Ovation;

/// What the lot thinks: -1 is a scandal and 1 five stars.
#[derive(Resource, Default)]
struct Critics {
    level: f32,
    needle: f32,
    /// For whom a horn or a gesture has been counted, and for how long the horn is held. 0 is the player.
    horns: Vec<(u16, f32)>,
    shown: Vec<(u16, Emote)>,
    /// Seconds since all five stars came up.
    stars: Option<f32>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Skip>().init_resource::<Critics>().add_systems(Update, (project, spill, dial).after(Draw).in_set(Cast)).add_systems(Update, (judge, sound).after(Draw).in_set(Told));
}

fn verdict(text: &str, color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    write(&mut m, Face::Road, text, Vec3::ZERO, 0.86, 11.0, color);
    m
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: Ground) {
    let middle = v(0.0, PICTURE.2 + PICTURE.1 / 2.0, -SCREEN);
    let canvas = Canvas { shown: None, words: default() };
    // As large as any picture gets, with room for all the layers of paper. Whoever looks away doesn't have to draw it, and
    // the sun sees the wall behind it anyway.
    let room = Aabb::from_min_max(v(-PICTURE.0 / 2.0, -PICTURE.1 / 2.0, -0.5), v(PICTURE.0 / 2.0, PICTURE.1 / 2.0, 4.0));
    commands.spawn((tag.clone(), Mesh3d(meshes.add(picture(&mut default(), 0, 0.0).build())), MeshMaterial3d(ink.clone()), Transform::from_translation(middle), (room, NoAutoAabb, NotShadowCaster), canvas));
    commands.spawn((tag.clone(), Mesh3d(meshes.add(super::front(SPILLS[0]).build())), MeshMaterial3d(ink.clone()), Transform::default(), Spill { film: 0, next: None }));
    // The dial: boos on the left, stars on the right.
    let mut face = Shape::new();
    signs::board(&mut face, v(0.0, 0.0, 0.0), (12.4, 5.6), Corner::Step(0.5), (0.4, 0.18), BRASS, NIGHT);
    face.glowing();
    for i in 0..20 {
        let a = |i: i32| PI * (1.0 - i as f32 / 20.0);
        let p = |i: i32, r: f32| v(a(i).cos() * r, a(i).sin() * r - 1.1, 0.05);
        let color = match i { 0..5 => 0xB85A3A, 5..10 => 0x6E6A62, 10..16 => 0x4E8E86, _ => GOLD };
        face.quad(p(i, 2.3), p(i + 1, 2.3), p(i + 1, 2.9), p(i, 2.9), color);
    }
    write(&mut face, Face::Deco, "CRITICS' SCORE", v(0.0, 2.2, 0.05), 0.66, 8.6, GOLD);
    write(&mut face, Face::Road, "BOO", v(-4.5, -0.8, 0.05), 0.8, 2.4, 0xE0906A);
    write(&mut face, Face::Road, "BRAVO", v(4.5, -0.8, 0.05), 0.8, 2.5, GOLD);
    face.lit();
    commands.spawn((tag.clone(), Mesh3d(meshes.add(face.build())), MeshMaterial3d(ink.clone()), Transform::from_translation(DIAL)));
    let mut needle = Shape::new();
    needle.glowing().tri(v(-0.2, 0.0, 0.0), v(0.2, 0.0, 0.0), v(0.0, 2.6, 0.0), CREAM).disc(v(0.0, 0.0, 0.02), 0.4, BRASS);
    commands.spawn((tag.clone(), Mesh3d(meshes.add(needle.build())), MeshMaterial3d(ink.clone()), Transform::from_translation(DIAL + v(0.0, -1.1, 0.09)), Needle));
    let line = Verdict("");
    commands.spawn((tag.clone(), Mesh3d(meshes.add(verdict(HONK, MINT).build())), MeshMaterial3d(ink.clone()), Transform::from_translation(DIAL + v(0.0, -2.08, 0.06)), line));
    // Five stars over the name of the place, for those who have earned them.
    let mut stars = Shape::new();
    stars.glowing();
    for i in 0..5 {
        signs::icon(&mut stars, Icon::Star, v((i as f32 - 2.0) * 3.4, -((i as f32 - 2.0).abs()) * 0.5, 0.0), 1.5, (GOLD, NIGHT));
    }
    commands.spawn((tag, Mesh3d(meshes.add(stars.build())), MeshMaterial3d(ink.clone()), Transform::from_xyz(0.0, PICTURE.2 + PICTURE.1 + 7.2, -SCREEN + 0.9).with_scale(Vec3::ZERO), Ovation));
}

const HONK: &str = "HONK IF YOU LIKE IT";

fn picture(words: &mut Words, film: usize, t: f32) -> Shape {
    let mut out = Shape::new();
    out.glowing();
    let mut pen = Pen::new(&mut out, words, PICTURE.0 / 2.0 / EDGE.x, EDGE);
    (FILMS[film].draw)(&mut pen, t);
    out
}

fn is_here(game: &Game) -> bool {
    game.world.road == Road::DriveIn && game.world.is_meet()
}

fn clock(game: &Game, skip: &Skip) -> f64 {
    f64::from(game.world.tick) / f64::from(sim::TICK_RATE) + skip.0
}

fn project(game: Res<Game>, skip: Res<Skip>, settings: Res<Settings>, eye: Query<&Transform, With<Eye>>, mut meshes: ResMut<Assets<Mesh>>, mut canvas: Query<(&Mesh3d, &mut Canvas)>) {
    if !is_here(&game) {
        return;
    }
    let rate = if settings.lighter { RATE * 2.0 / 3.0 } else { RATE };
    let frame = (clock(&game, &skip) * rate) as i64;
    // From behind it is only a wall.
    let seen = eye.iter().next().is_none_or(|eye| eye.translation.z > -SCREEN && eye.forward().z < 0.75);
    for (mesh, mut canvas) in &mut canvas {
        if canvas.shown == Some(frame) || !seen {
            continue;
        }
        canvas.shown = Some(frame);
        let (film, t) = films::at(frame as f64 / rate);
        let _ = meshes.insert(&mesh.0, picture(&mut canvas.words, film, t).build());
    }
}

/// Paints the lawn in the colors of what is on, whenever that changes. The machine has nothing else to do then, but it is
/// still more than fits between two pictures.
fn spill(game: Res<Game>, skip: Res<Skip>, mut meshes: ResMut<Assets<Mesh>>, mut spills: Query<(&Mesh3d, &mut Spill)>) {
    if !is_here(&game) {
        return;
    }
    let (film, _) = films::at(clock(&game, &skip));
    for (mesh, mut it) in &mut spills {
        if let Some(done) = it.next.as_mut().and_then(|t| block_on(poll_once(t))) {
            it.next = None;
            let _ = meshes.insert(&mesh.0, done);
        }
        if it.film != film && it.next.is_none() {
            it.film = film;
            it.next = Some(AsyncComputeTaskPool::get().spawn(async move { super::front(SPILLS[film]).build() }));
        }
    }
}

/// The films, as loud as the posts are near, and what the audience adds to them.
fn sound(game: Res<Game>, skip: Res<Skip>, screen: Res<State<Screen>>, eye: Query<&Transform, With<Eye>>, mut before: Local<Option<(usize, f32)>>, mut play: MessageWriter<Play>) {
    if !is_here(&game) || *screen.get() != Screen::Playing || game.paused {
        *before = None;
        return;
    }
    let (film, now) = films::at(clock(&game, &skip));
    let Some((was, from)) = before.replace((film, now)) else { return };
    // The first moment of a film belongs to it, however late we are.
    let from = if was == film { from } else { -1.0 };
    if now < from || now - from > 2.0 {
        return;
    }
    let Some(eye) = eye.iter().next() else { return };
    let (x, s) = game.world.foot.map_or((game.world.car.x, game.world.car.s), |f| (f.x, f.s));
    let loud = match s {
        _ if drive_in::is_inside(x, s) => 0.34,
        s if s > ROWS[3] - 6.0 => 0.85,
        s => 0.85 / (1.0 + ((ROWS[3] - 6.0 - s) / 16.0).powi(2)),
    };
    let to = (v(0.0, 10.0, -SCREEN) - eye.translation).normalize_or_zero();
    for (_, cue) in FILMS[film].cues.iter().filter(|(at, _)| *at > from && *at <= now) {
        play.write(Play(cue().placed(to.dot(*eye.right()) * 0.35, loud)));
    }
}

/// Who honks and claps, and who has seen better.
fn judge(game: Res<Game>, time: Res<Time>, signals: Res<Signals>, emotes: Res<Emotes>, session: Res<Session>, mut critics: ResMut<Critics>, mut play: MessageWriter<Play>) {
    if !is_here(&game) {
        if critics.level != 0.0 || critics.stars.is_some() || !critics.horns.is_empty() {
            *critics = default();
        }
        return;
    }
    if game.paused {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let online = session.status == Status::Playing;
    let mut all = vec![(0u16, signals.horn, emotes.me.map(|m| m.emote))];
    if online {
        all.extend(session.remotes.iter().map(|r| (u16::from(r.id) + 1, r.horn, emotes.other(r.id).map(|m| m.emote))));
    }
    // Four who agree need as many tries as one alone.
    let step = 0.30 / (all.len() as f32).sqrt();
    let c = &mut *critics;
    let mut push = 0.0;
    for &(who, horn, shown) in &all {
        let held = c.horns.iter_mut().find(|h| h.0 == who);
        match (horn, held) {
            (true, None) => c.horns.push((who, 0.0)),
            (true, Some(held)) => {
                held.1 += dt;
                if held.1 > HELD {
                    push -= 0.7 * dt / (all.len() as f32).sqrt();
                }
            }
            (false, Some(held)) => {
                // Only a short one is applause, so nobody knows before it ends.
                if held.1 <= HELD {
                    push += step;
                }
                c.horns.retain(|h| h.0 != who);
            }
            _ => {}
        }
        let new = shown.filter(|e| !c.shown.contains(&(who, *e)));
        c.shown.retain(|s| s.0 != who);
        c.shown.extend(shown.map(|e| (who, e)));
        if let Some(Emote::Gesture(i)) = new {
            push += match Gesture::ALL.get(usize::from(i)) {
                Some(Gesture::Clap | Gesture::ThumbsUp | Gesture::Laugh) => step * 1.4,
                Some(Gesture::Facepalm | Gesture::Shrug | Gesture::Fist) => -step * 1.4,
                _ => 0.0,
            };
        }
    }
    c.horns.retain(|h| all.iter().any(|a| a.0 == h.0));
    c.level = (c.level + push).clamp(-1.0, 1.0);
    if c.stars.is_none() && c.level >= 0.98 {
        c.stars = Some(0.0);
        play.write(Play(sounds::stars()));
    }
    if let Some(age) = &mut c.stars {
        *age += dt;
        // They stay up as long as it takes to be proud of them.
        if *age > STARS {
            c.stars = None;
            c.level = 0.35;
        }
    } else {
        c.level -= (COOLS * dt).min(c.level.abs()).copysign(c.level);
    }
}

type Part<'w, 's, T, N> = Query<'w, 's, (&'static mut Transform, &'static mut T), N>;

/// Moves the needle and writes down what it means.
fn dial(
    game: Res<Game>,
    time: Res<Time>,
    session: Res<Session>,
    mut critics: ResMut<Critics>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut needle: Query<&mut Transform, (With<Needle>, Without<Ovation>)>,
    mut stars: Part<Ovation, Without<Needle>>,
    mut line: Query<(&Mesh3d, &mut Verdict)>,
) {
    if !is_here(&game) {
        return;
    }
    let c = &mut *critics;
    c.needle += (c.level - c.needle) * (1.0 - (-time.delta_secs() * 7.0).exp());
    for mut place in &mut needle {
        place.rotation = Quat::from_rotation_z(-c.needle * 1.45);
    }
    for (mut place, _) in &mut stars {
        // One after the other would need five of them. All at once, with a bounce, does.
        let size = c.stars.map_or(0.0, |age| {
            let t = (age * 2.6).min(1.0);
            let end = ((STARS - age) * 4.0).clamp(0.0, 1.0);
            (1.0 + 2.7 * (t - 1.0).powi(3) + 1.7 * (t - 1.0).powi(2)) * end
        });
        place.scale = Vec3::splat(size.max(0.0));
    }
    let many = session.status == Status::Playing && !session.remotes.is_empty();
    let (text, color) = match c.level {
        _ if c.stars.is_some() => (if many { "FIVE STARS! THE LOT AGREES" } else { "FIVE STARS! A STANDING OVATION" }, GOLD),
        l if l < -0.55 => ("REFUND DENIED", 0xE0906A),
        l if l < -0.10 => ("TOUGH CROWD", 0xE0906A),
        l if l < 0.08 => (HONK, MINT),
        l if l < 0.40 => ("POLITE GOLF CLAP", MINT),
        l if l < 0.75 => (if many { "THEY LIKE IT IN ROW 4" } else { "ONE VERY LOUD FAN" }, MINT),
        _ => ("SOMEBODY HAS DROPPED THEIR POPCORN", GOLD),
    };
    for (mesh, mut now) in &mut line {
        if now.0 != text {
            now.0 = text;
            let _ = meshes.insert(&mesh.0, verdict(text, color).build());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_moment_of_the_program_has_a_picture_within_its_frame() {
        let mut words = Words::default();
        for i in 0..(films::program() * 4.0) as i32 {
            let (film, t) = films::at(f64::from(i) / 4.0);
            let shape = picture(&mut words, film, t);
            let (low, high) = shape.bounds();
            assert!(shape.triangles() > 10 && shape.triangles() < 12_000, "{} at {t}: {} triangles", FILMS[film].title, shape.triangles());
            assert!(low.x >= -19.21 && high.x <= 19.21 && low.y >= -10.81 && high.y <= 10.81, "{} at {t}", FILMS[film].title);
        }
        for film in &FILMS {
            assert!(film.cues.is_sorted_by_key(|c| c.0) && film.cues.iter().all(|c| c.0 < film.long), "{}", film.title);
        }
    }
}
