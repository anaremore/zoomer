//! Runs hole explosions: your own, those of the others, and the one in the shop.

use std::collections::HashMap;

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};
use sim::{Event, Mode, Phase};

use super::{
    OTHERS, Skins,
    blasts::{Blast, FOIL, Stage},
    sheer, stage,
};
use crate::{
    Game,
    art::{Rgb, Shape},
    audio::{GameEvent, Play},
    clips::Cast,
    film::Take,
    finale,
    net::{MAX_PLAYERS, Session, Status, view},
    scene::{BallMesh, Draw, Eye, Look},
    settings::{Screen, Settings},
};

pub fn plugin(app: &mut App) {
    app.init_resource::<Shapes>()
        .add_systems(Update, (light_own, light_theirs).chain().before(Draw).in_set(Cast))
        .add_systems(Update, (run, thin_out).chain().after(Draw).in_set(Cast));
}

/// The meshes of the shows seen so far. There are not many, and all copies share them.
#[derive(Resource, Default)]
pub struct Shapes(HashMap<(usize, Rgb), Vec<Handle<Mesh>>>);

/// Whose it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Me,
    /// The number of a player, and which skin it uses.
    Other(u8, usize),
    /// Goes on and on, without a sound of its own.
    Shop,
}

#[derive(Component)]
pub struct Show {
    blast: &'static Blast,
    stage: Stage,
    pub owner: Owner,
    pub age: f32,
    /// How many of its sounds have been heard.
    heard: usize,
    /// Which piece, and which one of those.
    pieces: Vec<(usize, usize, Entity)>,
}

/// It belongs to this clip, and is over with it.
#[derive(Component)]
struct Filmed(Take);

pub fn spawn<M: Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    shapes: &mut Shapes,
    ink: &Handle<M>,
    (blast, stage, owner): (&'static Blast, Stage, Owner),
    color: Rgb,
    place: Transform,
    layer: usize,
) -> Entity {
    let key = (std::ptr::from_ref(blast) as usize, color);
    let drawn = shapes.0.entry(key).or_insert_with(|| {
        blast.pieces.iter().map(|piece| {
            let mut shape = Shape::new();
            (piece.draw)(&mut shape, color);
            meshes.add(shape.build())
        }).collect()
    });
    let root = commands.spawn((place, Visibility::default(), RenderLayers::layer(layer))).id();
    let mut pieces = Vec::new();
    for (i, (piece, mesh)) in blast.pieces.iter().zip(drawn).enumerate() {
        for n in 0..piece.count {
            let it = commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(ink.clone()),
                Transform::default(),
                Visibility::Hidden,
                RenderLayers::layer(layer),
                NotShadowCaster,
                ChildOf(root),
            ));
            pieces.push((i, n, it.id()));
        }
    }
    commands.entity(root).insert(Show { blast, stage, owner, age: 0.0, heard: 0, pieces });
    root
}

fn stage_of(game: &Game) -> Stage {
    if game.world.mode == Mode::Golf { Stage::Hole } else { Stage::Line }
}

/// Over the hole or the line, whatever the course looks like there.
fn light_own(
    mut commands: Commands,
    game: Res<Game>,
    settings: Res<Settings>,
    screen: Res<State<Screen>>,
    look: Res<Look>,
    mut shapes: ResMut<Shapes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut events: MessageReader<GameEvent>,
    shows: Query<(Entity, &Show)>,
    (time, mut last, mut drops): (Res<Time>, Local<f32>, Local<Option<f32>>),
) {
    // Another round has begun, so everything that is still in the air goes.
    // The replay of a crash is none.
    if game.world.time < *last && !game.film.is_rolling() {
        for (old, show) in &shows {
            if show.owner != Owner::Shop {
                commands.entity(old).despawn();
            }
        }
    }
    if !game.film.is_rolling() {
        *last = game.world.time;
    }
    let over = events.read().any(|e| matches!(e.0, Event::Holed | Event::Finished));
    if *screen.get() != Screen::Playing || game.backdrop {
        *drops = None;
        return;
    }
    // Gold for everybody, as soon as the ball is all the way in. The putts have confetti of their own.
    if over && game.world.mode == Mode::Golf && game.world.road != sim::Road::PuttPalace {
        *drops = Some(0.0);
    }
    if let Some(waited) = &mut *drops {
        *waited += time.delta_secs();
        if game.world.ball.pos.y < -2.0 * sim::BALL_RADIUS || *waited > 1.5 {
            *drops = None;
            let show = spawn(&mut commands, &mut meshes, &mut shapes, &look.ink, (&FOIL, Stage::Hole, Owner::Me), look.ball, stage(game.world.road, false), 0);
            if let Some(clip) = game.film.clip() {
                commands.entity(show).insert(Filmed(clip));
            }
        }
    }
    if !over {
        return;
    }
    let Some(blast) = settings.worn(game.world.own_kind()).wear.blast() else { return };
    let kind = stage_of(&game);
    let place = stage(game.world.road, kind == Stage::Line);
    let show = spawn(&mut commands, &mut meshes, &mut shapes, &look.ink, (blast, kind, Owner::Me), look.ball, place, 0);
    if let Some(clip) = game.film.clip() {
        commands.entity(show).insert(Filmed(clip));
    }
}

/// When the server says that somebody made it.
fn light_theirs(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut game: ResMut<Game>,
    session: Res<Session>,
    skins: Res<Skins>,
    mut shapes: ResMut<Shapes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut done: Local<[Option<u8>; MAX_PLAYERS]>,
) {
    // The room of a clip is an older one, and nobody makes it twice.
    if game.film.is_clip() {
        return;
    }
    if let Some(t) = game.guest {
        let t = t + time.delta_secs();
        game.guest = (t < finale::GUEST && session.status == Status::Playing).then_some(t);
    }
    let room = session.room.as_ref().filter(|_| session.status == Status::Playing);
    let Some(room) = room else {
        // What is still running at the end of a match runs on. Nothing new starts.
        *done = default();
        return;
    };
    let mut free = 0;
    for player in room.players.iter().filter(|p| p.id != room.you) {
        let skin = free;
        free += 1;
        let made_it = player.result.is_some_and(|r| r.holed);
        let known = done.iter().position(|d| *d == Some(player.id));
        if !made_it {
            if let Some(i) = known {
                done[i] = None;
            }
            continue;
        }
        if known.is_some() || skin >= OTHERS {
            continue;
        }
        let Some(slot) = done.iter_mut().find(|d| d.is_none()) else { continue };
        *slot = Some(player.id);
        let Some(blast) = player.wear.blast() else { continue };
        if game.onlooker || game.world.phase == Phase::Done && game.finale.is_some_and(|f| f.is_over()) {
            game.guest = Some(0.0);
        }
        let kind = stage_of(&game);
        let place = stage(game.world.road, kind == Stage::Line);
        let color = view::COLORS[(player.color as usize).min(view::COLORS.len() - 1)];
        spawn(&mut commands, &mut meshes, &mut shapes, &skins.shows[skin], (blast, kind, Owner::Other(player.id, skin)), color, place, 0);
    }
}

fn run(
    mut commands: Commands,
    time: Res<Time<Real>>,
    game: Res<Game>,
    mut shows: Query<(Entity, &mut Show, &Transform, Option<&Filmed>, &mut Visibility), (Without<ChildOf>, Without<Eye>, Without<BallMesh>)>,
    mut pieces: Query<(&mut Transform, &mut Visibility), (With<ChildOf>, Without<Eye>, Without<BallMesh>)>,
    eye: Single<&Transform, With<Eye>>,
    mut ball: Single<&mut Transform, (With<BallMesh>, Without<Eye>)>,
    mut play: MessageWriter<Play>,
) {
    let dt = time.delta_secs().min(0.1);
    let clip = game.film.clip();
    for (root, mut show, place, filmed, mut seen) in &mut shows {
        let shop = show.owner == Owner::Shop;
        // Those of the round wait until the clip is drawn.
        let here = shop || filmed.map(|f| f.0) == clip;
        seen.set_if_neq(if here { Visibility::Inherited } else { Visibility::Hidden });
        if !here {
            if filmed.is_some() {
                commands.entity(root).despawn();
            }
            continue;
        }
        if shop || !game.paused {
            show.age += dt;
        }
        if show.age >= show.blast.seconds {
            if !shop {
                commands.entity(root).despawn();
                continue;
            }
            (show.age, show.heard) = (0.0, 0);
        }
        while !shop && let Some((when, sound)) = show.blast.cues.get(show.heard).filter(|c| c.0 <= show.age) {
            // Late is worse than never.
            if show.age - when < 0.3 {
                let to = place.translation - eye.translation;
                let far = to.length();
                let side = to.dot(eye.right().as_vec3()) / far.max(1.0);
                let loud = if show.owner == Owner::Me { 1.0 } else { 0.9 / (1.0 + (far / 110.0).powi(2)) };
                play.write(Play(sound().placed(side * 0.6, loud)));
            }
            show.heard += 1;
        }
        // The real one lies in the hole, and the show has a copy of it.
        if show.owner == Owner::Me && show.stage == Stage::Hole && !std::ptr::eq(show.blast, &FOIL) {
            ball.scale = Vec3::ZERO;
        }
        for &(i, n, entity) in &show.pieces {
            let Ok((mut t, mut visible)) = pieces.get_mut(entity) else { continue };
            match (show.blast.pieces[i].place)(n, show.age, show.stage) {
                Some(place) => {
                    *t = place;
                    visible.set_if_neq(Visibility::Inherited);
                }
                None => _ = visible.set_if_neq(Visibility::Hidden),
            }
        }
    }
}

/// Nobody who still plays has to look for the hole behind somebody else's party.
fn thin_out(game: Res<Game>, skins: Res<Skins>, shows: Query<&Show>, mut ghosts: ResMut<Assets<view::Ghost>>) {
    for show in &shows {
        if let Owner::Other(_, skin) = show.owner {
            view::thin(&mut ghosts, &MeshMaterial3d(skins.shows[skin].clone()), sheer(&game.world));
        }
    }
}

