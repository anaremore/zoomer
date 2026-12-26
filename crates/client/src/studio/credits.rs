//! The surprise at the end: the director calls "Cut!", a slate as big as a house is clapped, paper rains, and the credits
//! roll over the road with the names of everybody who played.

use std::f32::consts::PI;

use bevy::{light::NotShadowCaster, prelude::*};
use sim::{COURSE_LENGTH, Phase, Road};

use super::{BRASS, CREAM, ORANGE, ROAD, TEAL, props, sets::{SCREEN, screen}, v};
use crate::{
    Game,
    art::{Rgb, Shape},
    audio::{Play, shots},
    epic::puffs::{self, Puff, Puffs},
    film::{Aside, Named},
    net::{Session, Status},
    scene::{Ground, Look},
    settings::Settings,
    track::at,
};

#[derive(Component)]
pub enum Sheet {
    /// What the screen says until then.
    Quiet,
    /// "CUT!" on a slate, and the arm of it.
    Slate,
    Arm,
    /// A line of the credits, and how far down the list.
    Line(f32),
}

/// Seconds until the slate is clapped, and until the credits take its place.
const CLAP: f32 = 0.45;
pub const ROLL: f32 = 1.7;
/// So long the names stand still, to be read. Then it rolls, in meters a second.
const HOLD: f32 = 2.2;
const SPEED: f32 = 3.0;
/// From the first line to where the list begins again.
const LONG: f32 = 52.0;
const SLATE: f32 = 15.0;

/// What is written, as big as said, for these players and what they drive.
fn lines(players: &[(String, &str)]) -> Vec<(String, f32, Rgb)> {
    let small = |text: &str| (text.to_string(), 1.5, 0xC8A6F2);
    let big = |text: &str| (text.to_string(), 2.4, CREAM);
    let mut all = vec![("THE END".to_string(), 3.8, BRASS), small("STARRING")];
    // Four names fit on the screen together with the title, a size smaller.
    let size = if players.len() > 2 { 1.9 } else { 2.4 };
    all.extend(players.iter().map(|(name, car)| (format!("{} IN {}", name.to_uppercase(), car.to_uppercase()), size, CREAM)));
    for (what, who) in [
        ("THE MOLE", "AS ITSELF"),
        ("SNOW", "THE PAPER SHREDDER"),
        ("SUNSETS", "TWO PEOPLE WITH ROLLERS"),
        ("STUNTS", "WHOEVER WAS IN THE WAY"),
        ("CATERING", "NINETEENTH HOLE"),
    ] {
        all.extend([small(what), big(who)]);
    }
    all.push(small("NO GOLF BALLS WERE HARMED"));
    all
}

/// Writes the names on the film, while everybody waits for the start.
pub fn bill(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    game: Res<Game>,
    look: Res<Look>,
    (session, settings): (Res<Session>, Res<Settings>),
    old: Query<(Entity, &Sheet)>,
    mut shown: Local<Vec<(String, &'static str)>>,
) {
    if game.world.road != Road::MovieStudio {
        return;
    }
    let is_new = old.is_empty();
    // Never while somebody drives, unless there is nothing yet.
    if !is_new && !matches!(game.world.phase, Phase::Ready(_)) {
        return;
    }
    let room = session.room.as_ref().filter(|_| session.status == Status::Playing);
    let players: Vec<_> = match room {
        Some(room) => room.players.iter().filter(|p| p.playing).map(|p| (p.name.clone(), p.car.spec().name)).collect(),
        None => {
            let name = settings.player_name.trim();
            vec![(if name.is_empty() { "YOU" } else { name }.to_string(), game.world.car.kind.spec().name)]
        }
    };
    if !is_new && *shown == players {
        return;
    }
    // The names of the last match.
    old.iter().filter(|(_, sheet)| matches!(sheet, Sheet::Line(_))).for_each(|(e, _)| commands.entity(e).despawn());
    let mut spawn = |shape: Shape, sheet: Sheet, named: bool| {
        let hidden = screen().with_scale(Vec3::ZERO);
        commands
            .spawn((Ground, Mesh3d(meshes.add(shape.build())), MeshMaterial3d(look.ink.clone()), hidden, NotShadowCaster, sheet))
            .insert_if(Named, || named);
    };
    if is_new {
        let mut m = Shape::new();
        m.glowing();
        props::text(&mut m, "QUIET PLEASE", v(0.0, 2.2, 0.0), 4.2, 27.0, CREAM);
        props::text(&mut m, "LAST SCENE. ONE TAKE.", v(0.0, -2.8, 0.0), 2.0, 24.0, BRASS);
        spawn(m, Sheet::Quiet, false);
        let mut m = props::slate(SLATE, ["", "", ""]);
        m.glowing();
        props::text(&mut m, "CUT!", v(0.0, SLATE * 0.33, SLATE * 0.06), 8.5, SLATE * 0.86, ORANGE);
        spawn(m, Sheet::Slate, false);
        spawn(props::slate_arm(SLATE), Sheet::Arm, false);
    }
    let mut down = 0.0;
    for (i, (line, size, color)) in lines(&players).into_iter().enumerate() {
        let mut m = Shape::new();
        m.glowing();
        props::text(&mut m, &line, Vec3::ZERO, size, SCREEN.0 - 2.0, color);
        // The players come right after the first two lines.
        spawn(m, Sheet::Line(down), (2..2 + players.len()).contains(&i));
        down += if size > 3.0 { 2.9 } else if size > 2.0 { 2.4 } else { 1.9 };
    }
    *shown = players;
}

const CONFETTI: [Rgb; 5] = [0xF7CD66, TEAL, ORANGE, CREAM, 0xB99AE8];

pub fn run(
    time: Res<Time<Real>>,
    (game, settings): (Res<Game>, Res<Settings>),
    mut sheets: Query<(&Sheet, &mut Transform)>,
    mut air: ResMut<Puffs>,
    mut play: MessageWriter<Play>,
    // Seconds since the end, and how much paper is due.
    mut since: Local<(Option<f32>, f32)>,
    mut aside: Local<Aside<(Option<f32>, f32)>>,
) {
    aside.turn(game.film.clip(), &mut since);
    if game.world.road != Road::MovieStudio {
        since.0 = None;
        return;
    }
    let (age, due) = &mut *since;
    let dt = time.delta_secs().min(0.05);
    let before = *age;
    *age = (game.world.phase == Phase::Done).then(|| before.map_or(0.0, |a| a + dt));
    if let Some(now) = *age {
        let was = before.unwrap_or(0.0);
        if was < CLAP && now >= CLAP {
            play.write(Play(shots::snap(true)));
        }
        // From both sides of the hole, over all of the road.
        *due += if now < 2.6 && settings.effects.throws_paper() { dt * 90.0 } else { 0.0 };
        while *due >= 1.0 {
            *due -= 1.0;
            let (way, turn) = (air.any_way(), air.chance() * PI);
            let side = if way.y < 0.0 { -1.0 } else { 1.0 };
            let toward = super::there(0.0, 0.0, COURSE_LENGTH).rotation * v(-side * (7.0 + 5.0 * way.x), 13.0 + 4.0 * way.z, 5.0 * way.x);
            air.throw(Puff {
                kind: puffs::Kind::Glint,
                at: at(ROAD, side * 12.5, 1.5, COURSE_LENGTH + 10.0 + way.z * 9.0),
                speed: toward,
                rise: -7.0,
                drag: 0.6,
                span: 2.6,
                size: (0.36, 0.22),
                color: CONFETTI[((way.x + 1.0) * 2.49) as usize % 5],
                solid: 1.0,
                turn,
                ..default()
            });
        }
    }
    let (_, low, high) = SCREEN;
    let middle = (low + high) / 2.0;
    for (sheet, mut t) in &mut sheets {
        let mut place = |y: f32, z: f32, size: Vec3| *t = screen() * Transform::from_xyz(0.0, y, z).with_scale(size);
        match (*age, sheet) {
            (None, Sheet::Quiet) => place(middle, 0.1, Vec3::ONE),
            (Some(now), Sheet::Slate | Sheet::Arm) if now < ROLL => {
                let grown = (now * 7.0).min(1.0);
                let shake = if now > CLAP { (-(now - CLAP) * 9.0).exp() * (now * 60.0).sin() * 0.25 } else { 0.0 };
                place(low + 0.9 + shake, 0.8, Vec3::splat(grown));
                if matches!(sheet, Sheet::Arm) {
                    let open = 0.55 * (1.0 - (now / CLAP).powi(3)).max(0.0);
                    *t = *t * Transform::from_xyz(-SLATE / 2.0, SLATE * 0.84, 0.0).with_rotation(Quat::from_rotation_z(open));
                }
            }
            (Some(now), Sheet::Line(down)) if now >= ROLL => {
                let y = high - 2.0 - down + (now - ROLL - HOLD).max(0.0) * SPEED;
                // The list begins again when it is over.
                let y = high - (high - y).rem_euclid(LONG);
                // It comes up from behind the frame.
                let edge = ((y - low - 0.2).min(high - 0.2 - y) / 0.9).clamp(0.0, 1.0);
                place(y, 0.1, v(edge.sqrt(), edge, 1.0));
            }
            _ => t.scale = Vec3::ZERO,
        }
    }
}
