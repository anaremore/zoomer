//! Draws a clip while nobody drives: in the pause, on the results, in the menus. The game
//! itself stands still then, so a photo of it takes its place on the screen, and everything
//! that draws the world is lent to the clip, one picture in every frame. As soon as somebody
//! drives on, the world has it back, and the clip goes on at the next quiet moment.
//!
//! `begin` puts the moments of the clip in the place of the real world, `Cast` draws them as it
//! would draw anything, and `end` puts the real one back, before the menus look at it.

use std::sync::{Arc, atomic::Ordering};

use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    ecs::system::SystemParam,
    light::{ShadowFilteringMethod, cluster::ClusterConfig},
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
};
use sim::{Event, Mode, Road};

use super::{
    Clips, Kept,
    cut::{Cut, Place, RUN_UP},
    pack::{self, FPS, Piece, Plan, Press, SIZE},
    title::Title,
};
use crate::{
    Game,
    art::Print,
    audio::{GameEvent, Play},
    emotes::Emotes,
    film::Film,
    finale::Finale,
    highway::Wreck,
    menu::Menu,
    net::{Remote, Room, Session, Status},
    palace::Wonder,
    results,
    scene::{Ahead, Draw, Eye, SKY},
    settings::Settings,
    signals::Signals,
    warm::Warming,
};

/// Everything that draws the world, and only that.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Cast;

/// What is laid over it and has to know what is really going on.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Told;

/// Seconds for which nobody has driven before it begins, so that it is never in the way.
const SETTLED: f32 = 0.5;
/// Pictures that may wait to be packed. Each takes up 4 MB.
const BEHIND: u32 = 10;

/// The camera of the clips.
#[derive(Component)]
struct Lens;

/// The photo of the game that is on the screen in the meantime.
#[derive(Component)]
struct Photo;

#[derive(Resource)]
pub struct Studio {
    picture: Handle<Image>,
    rested: f32,
    stage: Stage,
    roll: Option<Roll>,
    /// Counts the clips, and those that began again after a break.
    takes: u32,
    /// The real world, while a picture is drawn.
    live: Option<Box<Live>>,
    /// In the place of the real ones meanwhile, or whoever reads them would miss some later.
    happened: Messages<GameEvent>,
    /// Whether this picture is one of the video, and which.
    number: Option<u32>,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Off,
    /// The photo is being taken.
    Photo,
    On,
}

/// A clip on its way.
struct Roll {
    cut: Cut,
    place: Option<Place>,
    pictures: u32,
    /// The next picture, and how many come before it only to get everything going.
    next: u32,
    warm: u32,
    /// The moment that was drawn last, and which frame that was.
    was: Option<(f64, usize)>,
    outside: bool,
    press: Press,
}

/// Pictures before the first one, here or after a break.
const WARM: u32 = (RUN_UP * FPS as f64) as u32 - 1;

struct Live {
    world: sim::World,
    remotes: Vec<Remote>,
    room: Option<Room>,
    status: Status,
    film: Film,
    finale: Option<Finale>,
    wreck: Option<Wreck>,
    guest: Option<f32>,
    spectates: Option<u8>,
    spectated: Option<(u8, Vec3, Vec3)>,
    onlooker: bool,
    feel: [f32; 3],
    paused: bool,
    traffic: (u64, usize, Mode, Road, u8),
    bursts: Vec<crate::Burst>,
    signals: Signals,
    emotes: Emotes,
    real: Time<Real>,
    time: Time,
}

pub fn plugin(app: &mut App) {
    let picture = Image::new_target_texture(SIZE.0, SIZE.1, TextureFormat::Rgba8UnormSrgb, None);
    let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
    app.insert_resource(Studio { picture, rested: 0.0, stage: Stage::Off, roll: None, takes: 0, live: None, happened: default(), number: None })
        .configure_sets(Update, (Draw.in_set(Cast), Cast.after(begin).before(end), Told.after(end)))
        .add_systems(Startup, setup)
        .add_systems(Update, end);
}

fn setup(mut commands: Commands, studio: Res<Studio>) {
    commands.spawn((
        Lens,
        Camera3d::default(),
        // Drawn at first like all that is seen only now and then: see `warm`.
        Camera { order: -4, ..default() },
        RenderTarget::Image(studio.picture.clone().into()),
        RenderLayers::from_layers(&[0, SKY]),
        Tonemapping::None,
        DebandDither::Disabled,
        ShadowFilteringMethod::Hardware2x2,
        ClusterConfig::Single,
        Print::default(),
        Projection::Perspective(PerspectiveProjection { far: 4000.0, ..default() }),
        Transform::default(),
    ));
}

/// For what is better left as it was in the photo.
pub fn is_drawing(game: Res<Game>) -> bool {
    game.film.is_clip()
}

#[derive(SystemParam)]
pub struct Lent<'w> {
    game: ResMut<'w, Game>,
    session: ResMut<'w, Session>,
    signals: ResMut<'w, Signals>,
    emotes: ResMut<'w, Emotes>,
    real: ResMut<'w, Time<Real>>,
    time: ResMut<'w, Time>,
    happened: ResMut<'w, Messages<GameEvent>>,
}

/// Nobody drives, and nothing moves that anybody is looking at.
fn is_quiet(game: &Game, session: &Session, menu: &Menu) -> bool {
    // The film of a course and the car on its turntable show the same world. Nor is it the moment while another is laid out.
    if menu.shows.film || menu.shows.car || menu.laying_out {
        return false;
    }
    match session.status {
        // The others play on, except against bots of our own.
        Status::Playing => game.paused,
        Status::Results => menu.open,
        _ if menu.open => game.backdrop || game.pace() == 0.0,
        _ => game.pace() == 0.0 && (game.finale.is_none() || results::is_ready(game)),
    }
}

#[derive(SystemParam)]
pub struct Cameras<'w, 's> {
    eye: Single<'w, 's, (&'static mut RenderLayers, &'static Camera), (With<Eye>, Without<Lens>)>,
    lens: Single<'w, 's, (&'static mut Camera, &'static mut RenderTarget), (With<Lens>, Without<Eye>)>,
    photos: Query<'w, 's, Entity, With<Photo>>,
}

#[allow(private_interfaces)]
pub fn begin(
    mut commands: Commands,
    mut real: Lent,
    (settings, menu, warming): (Res<Settings>, Res<Menu>, Res<Warming>),
    (mut clips, mut studio, mut ahead): (ResMut<Clips>, ResMut<Studio>, ResMut<Ahead>),
    mut images: ResMut<Assets<Image>>,
    mut cameras: Cameras,
) {
    let (clips, studio) = (&mut *clips, &mut *studio);
    studio.number = None;
    let quiet = is_quiet(&real.game, &real.session, &menu);
    studio.rested = if quiet { studio.rested + real.real.delta_secs() } else { 0.0 };
    // It is of no use to anybody any more.
    if studio.roll.is_some() && !clips.busy {
        studio.roll = None;
    }
    if studio.stage == Stage::Off && studio.rested > SETTLED && !warming.is_on() {
        if studio.roll.is_none() && !clips.busy && let Some(cut) = clips.waiting.pop_front() {
            studio.roll = Some(begin_roll(clips, cut, &settings));
            clips.busy = true;
        }
        if let Some(roll) = &studio.roll {
            // Another course has to be made first, while the last one can still be seen.
            let (w, begins) = (&roll.cut.frames[0].scene.world, roll.cut.frames[0].begins);
            let laid = crate::scene::laid(w, begins) == crate::scene::laid(&real.game.world, real.game.begins);
            if laid || ahead.is_ready_from(w.road, w.mode, begins) {
                let size = cameras.eye.1.physical_target_size().unwrap_or(UVec2::new(SIZE.0, SIZE.1));
                let photo = images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None));
                *cameras.lens.1 = RenderTarget::Image(photo.clone().into());
                cameras.lens.0.is_active = true;
                commands.spawn((
                    Photo,
                    ImageNode::new(photo),
                    // It is there from the next frame on, when there is something in it.
                    Visibility::Hidden,
                    GlobalZIndex(i32::MIN),
                    Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
                ));
                studio.stage = Stage::Photo;
                return;
            }
        }
    }
    let over = studio.roll.as_ref().is_none_or(|r| r.next >= r.pictures);
    if studio.stage == Stage::Off || !quiet || over {
        if studio.stage != Stage::Off {
            studio.stage = Stage::Off;
            real.game.film.cut = true;
            *cameras.eye.0 = RenderLayers::from_layers(&[0, SKY]);
            cameras.photos.iter().for_each(|e| commands.entity(e).despawn());
        }
        cameras.lens.0.set_if_changed_active(warming.is_on());
        if let Some(roll) = &mut studio.roll {
            (roll.warm, roll.was) = (WARM, None);
        }
        if over {
            studio.roll = None;
        }
        return;
    }
    if studio.stage == Stage::Photo {
        studio.stage = Stage::On;
        *cameras.eye.0 = RenderLayers::none();
        *cameras.lens.1 = RenderTarget::Image(studio.picture.clone().into());
        cameras.photos.iter().for_each(|e| _ = commands.entity(e).insert(Visibility::Inherited));
    }
    let Some(roll) = &mut studio.roll else { return };
    // If the encoder can't keep up, the same picture stands still for a frame.
    let holds = roll.was.is_some() && roll.press.behind.load(Ordering::Relaxed) >= BEHIND;
    let at = match roll.was {
        Some((was, _)) if holds => was,
        _ => roll.cut.at((f64::from(roll.next) - f64::from(roll.warm)) / f64::from(FPS)).min(roll.cut.to),
    };
    // Where nothing was kept before the first picture, that one is there for longer.
    let index = roll.cut.frame(at);
    let (was, last) = roll.was.unwrap_or((at, index));
    if roll.was.is_none() {
        studio.takes += 1;
    }
    let scene = roll.cut.scene(at);
    let kept: &Arc<Kept> = &roll.cut.frames[index];
    let new = roll.cut.frames.get(last + 1..=index).unwrap_or_default();
    let shot = roll.place.as_ref().filter(|_| roll.cut.is_slow(at)).map(|p| p.shot(&scene.world, at));
    let cut = roll.was.is_none() || roll.outside != shot.is_some();
    (roll.outside, roll.was) = (shot.is_some(), Some((at, index)));
    if !holds {
        if roll.warm > 0 {
            roll.warm -= 1;
        } else {
            studio.number = Some(roll.next);
            roll.next += 1;
            roll.press.behind.fetch_add(1, Ordering::Relaxed);
        }
    }

    // From here on it is the world of the clip.
    let step = std::time::Duration::from_secs_f64((at - was).clamp(0.0, 0.05));
    let (game, session) = (&mut *real.game, &mut *real.session);
    let guided = scene.world.is_guided();
    let feel = std::mem::replace(&mut game.shake, kept.feel[0]);
    let feel = [feel, std::mem::replace(&mut game.scraping, kept.feel[1]), std::mem::replace(&mut game.gray, kept.feel[2])];
    let traffic = (game.seed, game.density, game.mode, game.road, game.begins);
    (game.seed, game.density, game.mode, game.road, game.begins) = (kept.seed, kept.density, scene.world.mode, scene.world.road, kept.begins);
    let live = Live {
        world: std::mem::replace(&mut game.world, scene.world),
        remotes: std::mem::replace(&mut session.remotes, scene.remotes),
        room: std::mem::replace(&mut session.room, roll.cut.room.clone().filter(|_| guided).map(|r| r.as_worn(&kept.wears))),
        status: std::mem::replace(&mut session.status, if guided { Status::Playing } else { Status::Offline }),
        film: std::mem::replace(&mut game.film, Film::for_clip(studio.takes, shot, cut)),
        finale: game.finale.take(),
        wreck: game.wreck.take(),
        guest: game.guest.take(),
        spectates: game.spectates.take(),
        spectated: game.spectated.take(),
        onlooker: std::mem::replace(&mut game.onlooker, kept.onlooker),
        feel,
        paused: std::mem::take(&mut game.paused),
        traffic,
        bursts: std::mem::replace(&mut game.bursts, new.iter().flat_map(|f| f.bursts.iter().copied()).collect()),
        signals: std::mem::replace(&mut *real.signals, kept.signals),
        emotes: std::mem::replace(&mut *real.emotes, kept.emotes.clone()),
        real: *real.real,
        time: *real.time,
    };
    studio.live = Some(Box::new(live));
    // Their clocks count on from the real ones, but only as far as the clip does.
    let mut clock = Time::new_with(());
    clock.advance_to(std::time::Duration::from_secs_f64(at.max(1.0)) - step);
    clock.advance_by(step);
    *real.time = clock;
    let mut clock = *real.real;
    clock.advance_by(step);
    *real.real = clock;
    let count = |m: &Messages<GameEvent>| m.oldest_message_count() + m.len();
    while count(&studio.happened) < count(&real.happened) {
        studio.happened.write(GameEvent(Event::Rub(0.0)));
    }
    studio.happened.clear();
    studio.happened.write_batch(new.iter().flat_map(|f| f.events.iter().copied().map(GameEvent)));
    std::mem::swap(&mut studio.happened, &mut *real.happened);
}

trait Switch {
    fn set_if_changed_active(&mut self, on: bool);
}

impl Switch for Mut<'_, Camera> {
    fn set_if_changed_active(&mut self, on: bool) {
        if self.is_active != on {
            self.is_active = on;
        }
    }
}

fn begin_roll(clips: &Clips, cut: Cut, settings: &Settings) -> Roll {
    let w = &cut.frames[cut.frames.len() - 1].scene.world;
    let what = cut.moment.as_ref().map_or("You had to be there".into(), |m| m.what.clone());
    let title = Title { place: crate::menu::pages::road_name(w.road).into(), what };
    let pictures = (cut.length() * f64::from(FPS)) as u32;
    let notes = cut.frames.iter().flat_map(|f| {
        let when = (cut.when(f.at) * f64::from(FPS)) as f32;
        f.notes.iter().map(move |n| (when, *n))
    });
    let plan = Plan { folder: clips.folder.clone().unwrap_or_default(), pictures, title, notes: notes.collect() };
    let place = cut.stand(settings.effects.strength() < 1.0);
    Roll { place, pictures, next: 0, warm: WARM, was: None, outside: false, press: pack::start(plan, clips.done.clone()), cut }
}

fn end(
    mut commands: Commands,
    mut real: Lent,
    mut studio: ResMut<Studio>,
    eye: Single<(&Transform, &Projection, &Print), (With<Eye>, Without<Lens>)>,
    mut lens: Single<(&Camera, &mut Transform, &mut Projection, &mut Print), (With<Lens>, Without<Eye>)>,
    (mut plays, mut wonders): (ResMut<Messages<Play>>, ResMut<Messages<Wonder>>),
) {
    let studio = &mut *studio;
    if lens.0.is_active {
        // It sees what the player would see, but without the blur, which goes by what was drawn last.
        *lens.1 = *eye.0;
        *lens.3 = *eye.2;
        if let (Projection::Perspective(to), Projection::Perspective(from)) = (&mut *lens.2, eye.1) {
            (to.fov, to.near) = (from.fov, from.near);
        }
    }
    let Some(live) = studio.live.take() else { return };
    let live = *live;
    let (game, session) = (&mut *real.game, &mut *real.session);
    (game.world, session.remotes, session.room, session.status) = (live.world, live.remotes, live.room, live.status);
    (game.film, game.finale, game.wreck, game.guest) = (live.film, live.finale, live.wreck, live.guest);
    (game.spectates, game.spectated, game.onlooker) = (live.spectates, live.spectated, live.onlooker);
    (game.paused, game.bursts) = (live.paused, live.bursts);
    [game.shake, game.scraping, game.gray] = live.feel;
    (game.seed, game.density, game.mode, game.road, game.begins) = live.traffic;
    (*real.signals, *real.emotes, *real.real, *real.time) = (live.signals, live.emotes, live.real, live.time);
    // What was heard in the clip is in it already.
    plays.clear();
    wonders.clear();
    std::mem::swap(&mut studio.happened, &mut *real.happened);
    // Whoever has read those of the clip would take as many of the next real ones for them.
    let count = |m: &Messages<GameEvent>| m.oldest_message_count() + m.len();
    while count(&real.happened) < count(&studio.happened) {
        real.happened.write(GameEvent(Event::Rub(0.0)));
    }
    let Some((number, roll)) = studio.number.take().zip(studio.roll.as_ref()) else { return };
    let pieces = roll.press.pieces.clone();
    commands.spawn(Screenshot::image(studio.picture.clone())).observe(move |shot: On<ScreenshotCaptured>| {
        let picture = shot.image.data.clone().unwrap_or_default();
        // Nobody takes it any more if the clip was given up.
        let _ = pieces.send(Piece { number, picture });
    });
}
