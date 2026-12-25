//! The machines of the casino, for whoever sits at one: the reels, what they bring, and the lights when they do. Where
//! they stop is up to the server, see `protocol::slots`. Money and buttons are in `table`.

use std::collections::HashMap;

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster};
use protocol::slots::{Bunker, DRIVE, ENTRY, FINDS, Find, HITS, PUTT, Play, ROLLS, Roll, SPOTS, STAKE, Symbol, THREE, opens, pays, reel as strip, rolls, shown, starts};
use sim::{TICK_RATE, casino::{DOLLAH, SEAT, machine}};

use super::{glass::{BEFORE, Size, counted, counted_at, known, on_drum}, kit::ROSE, symbols::{ENAMEL, FINISHES, INK, symbol}, *};
use crate::{audio::{Interlude, Play as Sound, casino as sounds, shows}, callouts::{Callout, Kind}, finale::thousands, net::{Session, Status}, scene::{Draw, Eye, Look}, signs::disk};

/// When each reel stands still, in seconds after the pull, and when everybody has seen what it is.
const STOPS: [f32; 3] = [1.1, 1.5, 1.95];
pub const SEEN: f32 = 2.05;
/// The same in the bunker, after a trap was picked: when the bulldozer is there, when it has dug up what is in it, and
/// when the other two show what they had.
const DRIVES: f32 = 0.65;
pub const FOUND: f32 = 1.25;
const OTHERS: f32 = 1.85;
/// For how much of the song of a jackpot every figure in the room looks at whoever has it.
const LOOKS: f32 = 3.2;
/// The tow truck that takes away what nobody wins: when it comes, and how fast.
const TOWS: f32 = SEEN + 0.25;
const TOWING: f32 = 0.70;
/// When the first of what it took drops in again, how much later each of the others does, and how long that takes.
const BACK: f32 = TOWS + 1.95;
const NEXT_BACK: f32 = 0.12;
const FALLS: f32 = 0.45;
/// How long the golf cart of a good win lets everybody look first, and how long it takes from one side to the other.
const WAITS: f32 = 0.8;
const CROSSES: f32 = 1.05;
/// How far the glass leans back.
pub const LEANS: f32 = 0.197;

pub fn plugin(app: &mut App) {
    app.add_plugins((people::plugin, logos::plugin)).add_systems(Update, (spin, (figures, dollah::lives)).chain().after(Draw));
}

/// Everybody who sits at a machine, for whoever is in the casino.
pub fn plays<'a>(game: &Game, session: &'a Session) -> &'a [Play] {
    let here = game.world.road == Road::Casino && session.status == Status::Playing;
    session.room.as_ref().filter(|_| here).map_or(&[], |r| &r.slots)
}

/// The middle of its front on the floor, turned towards whoever plays.
pub fn place(i: usize) -> Transform {
    let (x, s, (dx, ds)) = machine(i);
    stand(x + dx * apart(i), 0.0, s, dx.atan2(-ds))
}

/// `machine` counts from the middle of the island, where both rows would stand inside each other and hide their glass.
fn apart(i: usize) -> f32 {
    if matches!(i, 0..17 | DOLLAH) { 0.0 } else { 0.70 }
}

/// Where the stool of a machine stands: 0 is under the buttons, 1 is where one sits on it. Dollah has a bumper there.
pub fn stool_at(i: usize, out: f32) -> Transform {
    place(i) * Transform::from_xyz(0.0, 0.0, mix(if i == DOLLAH { 0.44 } else { 0.25 }, SEAT, out))
}

pub fn stool(i: usize) -> (f32, f32) {
    let (x, s, (dx, ds)) = machine(i);
    (x + dx * (apart(i) + SEAT), s + ds * SEAT)
}

/// How far a reel has come so many seconds after the pull, in symbols.
fn at(reel: usize, from: u8, to: u8, age: f32) -> f32 {
    let (from, to) = (f32::from(from), f32::from(to));
    let way = (to - from).rem_euclid(20.0) + 20.0 * (1.0 + reel as f32);
    let t = (age / STOPS[reel]).clamp(0.0, 1.0);
    // It runs, and is caught within the last few symbols.
    from + way * (1.0 - (1.0 - t).powf(1.7))
}

/// How far over its place a symbol is that comes back, from 0 to 1: it falls, and jumps once more.
fn falls(t: f32) -> f32 {
    const LANDS: f32 = 0.62;
    if t < LANDS { 1.6 * (1.0 - (t / LANDS).powi(2)) } else { 0.15 * ((t - LANDS) / (1.0 - LANDS) * PI).sin().max(0.0) * f32::from(t < 1.0) }
}

/// A machine that is played.
struct Spins {
    play: Play,
    from: [u8; 3],
    age: f32,
    root: Entity,
    symbols: Vec<Entity>,
    lights: Entity,
    /// What the last pull has brought, in stakes, and how old the pull was then. The bunker pays when it closes.
    win: Option<(u32, f32)>,
    dug: bool,
    /// The bunker, how long it has been like that, and its parts: everything, the ring, the bulldozer, flags, finds.
    sand: Option<Bunker>,
    since: f32,
    bunker: Entity,
    ring: Entity,
    dozer: Entity,
    flags: [Entity; 3],
    finds: [Entity; 3],
    /// What drives over the glass.
    guest: Entity,
    front: Entity,
    /// What a win lights up: its row in the list, and the line across the glass.
    row: Entity,
    line: Entity,
    /// The driveway: how it stands or last stood, the hit that was seen last with its pull, how far its board has come down,
    /// and what is on it.
    roll: Option<Roll>,
    hit: Option<(u32, u8)>,
    down: f32,
    way: Option<Way>,
}

/// What moves on the driveway: himself, a ring around every place where he can end, what he was hit with, and the button of
/// it on the dashboard.
#[derive(Clone, Copy)]
struct Way {
    board: Entity,
    ball: Entity,
    rings: [Entity; 4],
    club: Entity,
    knob: Entity,
}

/// Every mesh that a machine needs while somebody plays it.
struct Kit {
    /// By the kind of the machine, as each prints them in its own way.
    symbols: [[Handle<Mesh>; 6]; 4],
    digits: Vec<Handle<Mesh>>,
    /// By the kind as well, and then as it is, for a good win and for a jackpot.
    front: [[Handle<Mesh>; 3]; 4],
    own: OwnKit,
    lists: [Handle<Mesh>; 4],
    /// For the best line, for the others, and for the small ones under the best.
    rows: [Handle<Mesh>; 3],
    /// What the list turns into at a jackpot.
    jackpot: Handle<Mesh>,
    line: Handle<Mesh>,
    /// See `Size::lamps`.
    bulbs: Vec<Handle<Mesh>>,
    board: Handle<Mesh>,
    ring: Handle<Mesh>,
    dozer: Handle<Mesh>,
    flag: Handle<Mesh>,
    truck: Handle<Mesh>,
    /// To the right, and to the left: turned around in place it would only show its back, which is not there.
    cart: [Handle<Mesh>; 2],
    /// For each dig: the boot, points and the ball.
    finds: [[Handle<Mesh>; 3]; 3],
}

/// The same for Top Dollah, who has everything his own way.
struct OwnKit {
    symbols: Vec<Handle<Mesh>>,
    /// Those of the header, with how wide each is.
    digits: Vec<(Handle<Mesh>, f32)>,
    /// As it is, for a good win and for a jackpot.
    front: [Handle<Mesh>; 3],
    /// What covers the top prize while something is counted: at a win, and at a jackpot.
    counters: [Handle<Mesh>; 2],
    row: Handle<Mesh>,
    board: Handle<Mesh>,
    ball: Handle<Mesh>,
    /// Where a putt ends, and where a drive does.
    rings: [Handle<Mesh>; 2],
    clubs: [Handle<Mesh>; 2],
    knobs: [Handle<Mesh>; 2],
}

/// The symbols that only he has begin here in `Symbol::ALL`.
const OWN_SYMBOLS: usize = 6;

impl Kit {
    fn new(meshes: &mut Assets<Mesh>) -> Self {
        let mut one = |draw: &dyn Fn(&mut Shape)| {
            let mut m = Shape::new();
            m.glowing();
            draw(&mut m);
            meshes.add(m.build())
        };
        Self {
            symbols: FINISHES.map(|finish| THREE.map(|(what, _)| one(&|m| symbol(m, finish, what, Vec3::ZERO, 1.0)))),
            digits: (0..glass::DIGITS.len()).map(|i| one(&|m| glass::digit(m, i))).collect(),
            front: [0, 1, 2, 3].map(|kind| [None, Some(Size::Good), Some(Size::Jackpot)].map(|win| one(&|m| _ = m.add(&panel(kind, win), Transform::IDENTITY)))),
            own: OwnKit {
                symbols: Symbol::ALL[OWN_SYMBOLS..].iter().map(|what| one(&|m| dollah::symbol(m, *what, Vec3::ZERO, 1.0))).collect(),
                digits: glass::DIGITS.char_indices().map(|(i, _)| (one(&|m| _ = dollah::digit(m, i)), dollah::digit(&mut Shape::new(), i))).collect(),
                front: [None, Some(Size::Good), Some(Size::Jackpot)].map(|win| one(&|m| {
                    let mut clean = Shape::new();
                    clean.glowing();
                    dollah::drums(&mut clean, win);
                    m.add(&clean, in_front(DOLLAH));
                })),
                counters: ["YOU WIN", "JACKPOT"].map(|text| one(&|m| dollah::counter(m, text))),
                row: one(&dollah::frame),
                board: one(&dollah::driveway),
                ball: one(&dollah::rolled),
                rings: [AQUA, ROSE].map(|color| one(&|m| dollah::mark(m, color))),
                clubs: [false, true].map(|hard| one(&|m| dollah::told(m, hard))),
                knobs: [false, true].map(|hard| one(&|m| dollah::knob(m, hard))),
            },
            lists: [0, 1, 2, 3].map(|kind| one(&|m| logos::list(m, kind))),
            rows: [0, 1, 2].map(|line| one(&|m| logos::frame(m, line))),
            jackpot: one(&logos::jackpot),
            line: one(&|m| {
                glass::line(m);
                let mut plate = Shape::new();
                plate.glowing();
                glass::plate(&mut plate);
                m.add(&plate, Transform::from_xyz(0.0, 0.0, -BEFORE));
            }),
            bulbs: glass::cheers().iter().map(|it| one(&|m| _ = m.add(it, Transform::from_xyz(0.0, 0.0, -BEFORE)))).collect(),
            board: one(&board),
            ring: one(&|m| oval(m, Vec3::ZERO, (0.117, 0.090), LIGHT)),
            dozer: one(&dozer),
            truck: one(&truck),
            cart: [false, true].map(|left| one(&|m| {
                cart(m);
                if left {
                    // The second half of it is what is in the mirror.
                    let all: Vec<_> = m.mirrored().faces().collect();
                    *m = Shape::new();
                    all[all.len() / 2..].iter().for_each(|f| m.put(f));
                }
            })),
            flag: one(&|m| symbol(m, &ENAMEL, Symbol::Flag, Vec3::ZERO, 0.75)),
            finds: [0, 1, 2].map(|dig| Find::ALL.map(|what| one(&|m| find(m, what, dig)))),
        }
    }
}

/// What each machine shows now, for the words over it: how much it has just brought, and to whom.
#[derive(Resource, Default)]
pub struct Won {
    pub all: Vec<(Play, u32)>,
    /// What is going on at each machine that is played, for whatever moves on all of them.
    pub moods: Vec<Mood>,
}

#[derive(Clone, Copy)]
pub struct Mood {
    pub machine: usize,
    /// Seconds since the last pull.
    pub age: f32,
    /// How large its win is and how many seconds old, once it is seen.
    pub win: Option<(Size, f32)>,
    /// Nothing came of it.
    pub lost: bool,
    /// Dollah is on his driveway, so he is nowhere else.
    pub away: bool,
}

fn spin(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (mut game, session, look, me): (ResMut<Game>, Res<Session>, Option<Res<Look>>, Res<super::table::Playing>),
    mut meshes: ResMut<Assets<Mesh>>,
    (mut won, mut plays_sound, eye): (ResMut<Won>, MessageWriter<Sound>, Single<&Transform, (With<Eye>, Without<Mesh3d>)>),
    (mut interlude, mut song): (ResMut<Interlude>, Local<f32>),
    mut made: Local<Option<Kit>>,
    mut there: Local<HashMap<u8, Spins>>,
    mut parts: Query<(&mut Transform, &mut Visibility, &mut Mesh3d)>,
) {
    let Some(look) = look else { return };
    let plays = plays(&game, &session);
    if plays.is_empty() && there.is_empty() {
        *song = 0.0;
        interlude.set_if_neq(Interlude::None);
        return;
    }
    *song = (*song - time.delta_secs()).max(0.0);
    let mut digs = false;
    let mut news = None;
    let you = session.room.as_ref().map_or(u8::MAX, |r| r.you);
    let kit = made.get_or_insert_with(|| Kit::new(&mut meshes));
    there.retain(|player, spins| {
        let stays = plays.iter().any(|p| p.player == *player && p.machine == spins.play.machine);
        if !stays {
            commands.entity(spins.root).despawn();
        }
        stays
    });
    won.all.clear();
    won.moods.clear();
    // No less than in `table::play`, or its words would be ahead of the reels on a slow computer.
    let dt = time.delta_secs().min(0.1);
    for play in plays {
        // The machines of others are heard from where they are.
        let here = usize::from(play.machine);
        let kind = characters::kind(here);
        let mut heard = |shot| plays_sound.write(Sound(near(shot, place(play.machine.into()).translation + Vec3::Y * 1.4, &eye)));
        let it = there.entry(play.player).or_insert_with(|| {
            let ink = MeshMaterial3d(look.ink.clone());
            let part = |mesh: &Handle<Mesh>, shown: Visibility| (Mesh3d(mesh.clone()), ink.clone(), Transform::default(), shown, NotShadowCaster, RenderLayers::layer(0));
            let root = commands.spawn((place(play.machine.into()), Visibility::default())).id();
            let own = here == DOLLAH;
            let glass = commands.spawn((in_front(here), Visibility::default(), ChildOf(root))).id();
            let front = commands.spawn((part(if own { &kit.own.front[0] } else { &kit.front[kind][0] }, Visibility::Inherited), ChildOf(root))).id();
            // His own list is always there.
            if !own {
                commands.spawn((part(&kit.lists[kind], Visibility::Hidden), logos::Listed(here), ChildOf(root)));
            }
            let row = commands.spawn((part(&kit.rows[0], Visibility::Hidden), ChildOf(root))).id();
            let line = commands.spawn((part(if own { &kit.own.counters[0] } else { &kit.line }, Visibility::Hidden), ChildOf(glass))).id();
            let lights = commands.spawn((part(&kit.bulbs[0], Visibility::Hidden), ChildOf(glass))).id();
            let symbols = (0..15).map(|_| commands.spawn((part(&kit.digits[0], Visibility::Hidden), ChildOf(glass))).id()).collect();
            let bunker = commands.spawn((part(&kit.board, Visibility::Hidden), ChildOf(glass))).id();
            let mut on_it = |mesh: &Handle<Mesh>| commands.spawn((part(mesh, Visibility::Hidden), ChildOf(bunker))).id();
            let (ring, dozer) = (on_it(&kit.ring), on_it(&kit.dozer));
            let (flags, finds) = ([(); 3].map(|()| on_it(&kit.flag)), [(); 3].map(|()| on_it(&kit.finds[0][0])));
            let guest = commands.spawn((part(&kit.truck, Visibility::Hidden), ChildOf(glass))).id();
            let way = own.then(|| {
                let board = commands.spawn((part(&kit.own.board, Visibility::Hidden), ChildOf(glass))).id();
                let mut on_it = |mesh: &Handle<Mesh>| commands.spawn((part(mesh, Visibility::Hidden), ChildOf(board))).id();
                let rings = [0, 0, 1, 1].map(|i| on_it(&kit.own.rings[i]));
                let (ball, club) = (on_it(&kit.own.ball), on_it(&kit.own.clubs[0]));
                let knob = commands.spawn((part(&kit.own.knobs[0], Visibility::Hidden), ChildOf(root))).id();
                Way { board, ball, rings, club, knob }
            });
            // Whoever comes later is told how it stands, and need not see it happen again.
            let win = Some((pays(here, play.stops), SEEN)).filter(|w| w.0 > 0 && play.pull > 0);
            Spins { play: *play, from: play.stops, age: 60.0, root, symbols, lights, win, dug: false, sand: play.bunker, since: 60.0, bunker, ring, dozer, flags, finds, guest, front, row, line, roll: play.roll, hit: play.roll.map(|r| (play.pull, r.hits)), down: 0.0, way }
        });
        if it.play.pull != play.pull {
            (it.from, it.play, it.age) = (it.play.stops, *play, 0.0);
            (it.win, it.dug) = (None, false);
            heard(if here == DOLLAH { sounds::purrs() } else { sounds::pull() });
        }
        let before = it.age;
        it.age += dt;
        let comes = |at: f32| (before..it.age).contains(&at);
        for (reel, at) in STOPS.into_iter().enumerate() {
            if comes(at) {
                heard(sounds::stop(reel));
            }
        }
        if comes(SEEN) {
            let times = pays(here, play.stops);
            it.win = (times > 0).then_some((times, SEEN));
            match Size::of(times) {
                None if opens(here, play.stops) || starts(here, play.stops) => _ = heard(sounds::opens()),
                // Two lemons only give back the stake, which is no win.
                None => {}
                Some(Size::Small) => _ = heard(shows::coins()),
                Some(Size::Good) => _ = (heard(shows::coins()), heard(shows::till()), heard(sounds::honks())),
                Some(Size::Jackpot) => {
                    // Everybody hears it, wherever they are.
                    *song = Size::Jackpot.lasts();
                    _ = (heard(shows::coins()), heard(shows::till()));
                    // Whoever sits there is told by the machine, and how much it is it still counts.
                    if play.player != you {
                        news = Some(format!("JACKPOT\n{}, at {}", name_of(&session, play.player), characters::of(here).name));
                    }
                }
            }
        }
        // Now and then a lost line is towed away, one symbol after the other.
        let lost = pays(here, play.stops) == 0 && !opens(here, play.stops) && !starts(here, play.stops);
        let tows = (lost && kind < characters::OWN && play.pull % 3 == 1).then(|| -0.42 + (it.age - TOWS) * TOWING).filter(|x| *x > -0.42);
        if tows.is_some() && comes(TOWS + 0.02) {
            heard(sounds::tows());
        }
        // Then there are new ones, or the window would stay empty.
        let back = |reel: usize| (it.age - BACK - reel as f32 * NEXT_BACK) / FALLS;
        for reel in 0..3 {
            if tows.is_some() && comes(BACK + reel as f32 * NEXT_BACK + FALLS * 0.62) {
                heard(sounds::stop(reel));
            }
        }
        let open = it.sand.filter(|_| it.age > SEEN + 0.6);
        // The driveway. He is hit, rolls, and everybody sees where he stops before anything is said about it.
        // More time for whoever has the line back is not another hit.
        if let Some(roll) = play.roll {
            it.roll = Some(roll);
            if it.hit.replace((play.pull, roll.hits)) != Some((play.pull, roll.hits)) {
                it.since = 0.0;
            }
            if roll.hits > 0 && it.since == 0.0 {
                heard(if roll.hard { sounds::drive() } else { sounds::putt() });
                heard(sounds::rolls(roll.at > roll.from));
            }
        }
        if let Some(roll) = it.roll {
            let to = if play.roll.is_some() && it.age > COMES_DOWN { 1.0 } else { 0.0 };
            it.down += (to - it.down).clamp(-dt / 0.35, dt / 0.35);
            if roll.hits == 0 && comes(ROLLED_UP - ROLLS_IN) {
                heard(sounds::rolls(true));
            }
            if roll.hits > 0 && (it.since..it.since + dt).contains(&ROLLING) {
                heard(if roll.at > roll.from { sounds::golden() } else { sounds::boot() });
                if roll.hits >= HITS {
                    // The points are theirs once he sleeps, but everybody sees it now.
                    it.win = Some((roll.brings(), it.age));
                    heard(shows::coins().later(0.5));
                    if roll.brings() >= HORN {
                        _ = (heard(shows::till().later(0.5)), heard(sounds::honks().later(0.6)));
                    }
                    if Size::of(roll.brings()) == Some(Size::Jackpot) {
                        *song = Size::Jackpot.lasts();
                        if play.player != you {
                            news = Some(format!("TOP DOLLAH\n{} drove him home. {} points", name_of(&session, play.player), thousands(roll.brings() * STAKE)));
                        }
                    }
                }
            }
            if play.roll.is_none() && it.down == 0.0 {
                it.roll = None;
            }
        }
        // What the small window says. It stays there until the next pull. What was dug up has been counted already.
        let stakes = pays(here, it.play.stops);
        let win = it.win.map(|(stakes, from)| (stakes, it.age - from, if it.dug { stakes * STAKE } else { counted(it.age - from, stakes, stakes * STAKE) }));
        let size = win.and_then(|w| Some((Size::of(w.0)?, w.1)));
        let says = match open {
            // Until everybody sees what it is, only what was there before.
            Some(sand) => {
                let new = sand.picked.filter(|_| it.since <= FOUND).map_or(0, |(trap, finds)| finds[usize::from(trap) % 3].brings(sand.dig));
                Some(sand.won.saturating_sub(new) * STAKE)
            }
            // That he gives back the stake is said, but nobody counts it.
            None => win.filter(|_| here != DOLLAH || size.is_some()).map(|w| w.2),
        }.map(thousands);
        for (i, entity) in it.symbols.iter().enumerate() {
            let Ok((mut place, mut shown, mut mesh)) = parts.get_mut(*entity) else { continue };
            let reel = i / 5;
            let now = at(reel, it.from[reel], it.play.stops[reel], it.age);
            let nearest = now.round();
            let which = nearest as i32 + i as i32 % 5 - 2;
            // The outer two of each reel are out of sight once it stands, and write in that window.
            if let Some(text) = says.as_ref().filter(|_| matches!(i % 5, 0 | 4)) {
                let nth = reel * 2 + usize::from(i % 5 == 4);
                let to = if here == DOLLAH { dollah::counted_at(text, nth, |i| kit.own.digits[i].1) } else { counted_at(text, nth).map(|(digit, at)| (digit, Transform::from_translation(at - Vec3::Z * BEFORE))) };
                shown.set_if_neq(if to.is_some() { Visibility::Inherited } else { Visibility::Hidden });
                if let Some((digit, at)) = to {
                    place.set_if_neq(at);
                    let drawn = if here == DOLLAH { &kit.own.digits[digit].0 } else { &kit.digits[digit] };
                    if mesh.0 != *drawn {
                        mesh.0 = drawn.clone();
                    }
                }
                continue;
            }
            // The bunker needs the room, and covers them anyway.
            let above = which as f32 - now;
            let mut to = if here == DOLLAH { dollah::on_reel(reel, above) } else { on_drum(reel, above) }.filter(|_| open.is_none() && it.down < 1.0);
            // Three keys turn, all of them at once.
            if let Some(to) = to.as_mut().filter(|_| it.roll.is_some() && above == 0.0) {
                to.rotation *= Quat::from_rotation_z(-FRAC_PI_2 * smooth(((it.age - SEEN - 0.1) / 0.4).clamp(0.0, 1.0)));
            }
            // The one on the line hangs on the hook, once the truck has come by.
            if let (Some(at), Some(x)) = (to, tows.filter(|_| which as f32 == now)) {
                let (back, hook) = (back(reel), x - 0.185 - 0.155 * reel as f32);
                if back >= 0.0 {
                    // In front of the one over it, until it lies.
                    to = on_drum(reel, falls(back)).map(|at| at.with_translation(at.translation + Vec3::Z * 0.028 * f32::from(back < 1.0)));
                } else if hook > 0.36 {
                    to = None;
                } else if hook > at.translation.x {
                    let swings = (it.age * 9.0 + reel as f32).sin();
                    to = Some(Transform::from_xyz(hook, 0.012 + swings * 0.006, 0.062).with_scale((edge(hook) * 0.75).with_z(1.0)).with_rotation(Quat::from_rotation_z(swings * 0.10)));
                }
            }
            shown.set_if_neq(if to.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            let Some(mut to) = to else { continue };
            // A line that brings something swells once.
            let (more, long) = if matches!(size, Some((Size::Jackpot, _))) { (0.18, 0.9) } else { (0.10, 0.5) };
            let since = (it.age - SEEN) / long;
            if size.is_some() && stakes > 0 && which as f32 == now && (0.0..1.0).contains(&since) {
                to.scale *= v(1.0, 1.0, 0.3) * more * (since * PI).sin() + 1.0;
            }
            place.set_if_neq(to);
            let what = strip(here, reel)[which.rem_euclid(20) as usize];
            let own = || Symbol::ALL[OWN_SYMBOLS..].iter().position(|s| *s == what).unwrap_or(0);
            let drawn = if here == DOLLAH { &kit.own.symbols[own()] } else { &kit.symbols[kind][known(what)] };
            if mesh.0 != *drawn {
                mesh.0 = drawn.clone();
            }
        }
        // The bunker.
        if it.sand.map(dug) != play.bunker.map(dug) {
            it.since = 0.0;
            if let (Some(old), None) = (it.sand, play.bunker) {
                (it.win, it.dug) = ((old.won > 0).then_some((old.won, it.age)), true);
                if Size::of(old.won) >= Some(Size::Good) {
                    _ = (heard(shows::coins()), heard(shows::till()));
                }
            }
            if play.bunker.is_some_and(|b| b.picked.is_some()) {
                heard(sounds::digs());
            }
        }
        it.sand = play.bunker;
        let before = it.since;
        it.since += dt;
        if let Some((trap, finds)) = it.sand.and_then(|s| s.picked).filter(|_| (before..it.since).contains(&FOUND)) {
            heard(match finds[usize::from(trap) % 3] {
                Find::Boot => sounds::boot(),
                Find::Points => shows::coins(),
                Find::Ball => sounds::golden(),
            });
        }
        let mine = (play.player == you).then(|| me.picks());
        let mut set = |entity: Entity, to: Option<Transform>, kind: Option<&Handle<Mesh>>| {
            let Ok((mut place, mut shown, mut mesh)) = parts.get_mut(entity) else { return };
            shown.set_if_neq(if to.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            if let Some(to) = to {
                place.set_if_neq(to);
            }
            if let Some(kind) = kind.filter(|k| mesh.0 != **k) {
                mesh.0 = kind.clone();
            }
        };
        set(it.bunker, open.map(|_| Transform::from_xyz(0.0, 0.0, 0.047).with_scale(v(0.985, 0.925, 0.6))), None);
        if let Some(sand) = open {
            let picked = sand.picked.map(|(trap, _)| usize::from(trap));
            set(it.ring, picked.or(mine).map(|i| Transform::from_translation(trap(i) + Vec3::Z * 0.004)), None);
            // From its place at the left down to the trap, and back, so that everybody sees what it has found.
            let there = picked.map_or(0.0, |_| (it.since / DRIVES).min(1.0));
            let digs = picked.map_or(0.0, |_| ((it.since - DRIVES) / (FOUND - DRIVES)).clamp(0.0, 1.0));
            let goal = picked.map_or(HOME, |i| trap(i) + v(-0.088, 0.050, 0.0));
            let shakes = (digs * PI * 6.0).sin() * 0.006 * f32::from(digs < 1.0);
            let leaves = smooth(picked.map_or(0.0, |_| ((it.since - FOUND) / 0.55).clamp(0.0, 1.0)));
            let dozer = HOME.lerp(goal + Vec3::X * digs * 0.05, smooth(there) * (1.0 - leaves)) + v(0.0, shakes, 0.044);
            set(it.dozer, Some(Transform::from_translation(dozer).with_scale(v(1.6, 1.6, 4.0)).with_rotation(Quat::from_rotation_z(-0.22 * (digs * PI).sin()))), None);
            for i in 0..3 {
                let at = if Some(i) == picked { FOUND } else { OTHERS };
                let found = sand.picked.filter(|_| it.since > at).map(|(_, finds)| finds[i]);
                let grows = ((it.since - at) / 0.18).clamp(0.05, 1.0) * if Some(i) == picked { 1.4 } else { 0.87 };
                set(it.flags[i], found.is_none().then(|| Transform::from_translation(trap(i) + v(0.0, 0.052, 0.020))), None);
                let kind = found.and_then(|f| Some(&kit.finds[usize::from(sand.dig) % 3][Find::ALL.iter().position(|a| *a == f)?]));
                set(it.finds[i], found.map(|_| Transform::from_translation(trap(i) + v(0.0, 0.010 * grows, 0.022)).with_scale(v(grows, grows, 4.0))), kind);
            }
        }
        if let Some(way) = it.way {
            let roll = it.roll.filter(|_| it.down > 0.0);
            // Like a blind: its upper edge stays where it is.
            let k = smooth(it.down).max(0.02);
            let board = dollah::on_the_glass() * Transform::from_xyz(0.0, dollah::BOARD.1 / 2.0 * (1.0 - k), 0.0).with_scale(v(1.0, k, 1.0));
            set(way.board, roll.map(|_| board), None);
            if let Some(roll) = roll {
                let [from, to] = [roll.from, roll.at].map(f32::from);
                let hit = roll.hits > 0;
                let now = if hit { rolled(from, to, if roll.hard { DRIVE } else { PUTT }, it.since / ROLLING) } else { mix(-0.5, to, smooth(((it.age - ROLLED_UP) / ROLLS_IN + 1.0).clamp(0.0, 1.0))) };
                set(way.ball, Some(dollah::on_his_way(now, to)), None);
                let lies = if hit { it.since > ROLLING } else { it.age > ROLLED_UP };
                let at = usize::from(roll.at);
                let ends = |far: usize| [false, true].map(|up| rolls(at, far, up));
                let [a, b] = ends(PUTT);
                let [c, d] = ends(DRIVE);
                for (i, (ring, to)) in way.rings.into_iter().zip([a, b, c, d]).enumerate() {
                    let club = i / 2;
                    // The road ends, so he can also stay where he is. And both clubs can end at the same place.
                    let shown = lies && roll.hits < HITS && to != at;
                    let under = club == 1 && [a, b].contains(&to);
                    let size = match mine { Some(pick) if pick == club => 1.12, Some(_) => 0.92, None => 1.0 } * if under { 1.22 } else { 1.0 };
                    let at = dollah::along(to as f32) - Vec3::Z * if under { dollah::UNDER } else { 0.0 };
                    set(ring, shown.then(|| Transform::from_translation(at).with_scale(v(size, size, 1.0))), None);
                }
                set(way.club, (hit && !lies).then_some(Transform::IDENTITY), Some(&kit.own.clubs[usize::from(roll.hard)]));
                // Up while he can still be hit with it, and all the way down when he was.
                let club = if hit && !lies { Some((usize::from(roll.hard), 0.0)) } else { mine.filter(|_| me.may_hit()).map(|pick| (pick.min(1), 1.0)) };
                set(way.knob, club.map(|(club, up)| dollah::knob_at(club == 1, up)), club.map(|(club, _)| &kit.own.knobs[club]));
            } else {
                set(way.knob, None, None);
            }
        }
        digs |= open.is_some() && play.player == you;
        let trips = (it.age - SEEN - WAITS) / CROSSES;
        // Under what has won to the right, back over it, and so on. Never before it, as everybody wants to see that.
        let most = match Size::of(stakes) { _ if here == DOLLAH => 0.0, Some(Size::Jackpot) => 5.0, Some(Size::Good) => 3.0, _ => 0.0 };
        if let Some(x) = tows.filter(|x| *x < 0.50) {
            let bump = (it.age * 21.0).sin() * 0.002;
            set(it.guest, Some(Transform::from_xyz(x, bump, 0.085).with_scale(edge(x))), Some(&kit.truck));
        } else if (0.0..most).contains(&trips) {
            let left = usize::from(trips as u32 % 2 == 1);
            let way = 1.0 - 2.0 * left as f32;
            let x = way * (trips.fract() * 0.90 - 0.45);
            // It jumps at every gap between two reels.
            let jump = |gap: f32| (1.0 - ((x - gap) / 0.055).powi(2)).max(0.0);
            let up = jump(-0.125) + jump(0.125);
            let turn = Quat::from_rotation_z(way * 0.10 * up + (it.age * 23.0).sin() * 0.03);
            set(it.guest, Some(Transform::from_xyz(x, [-0.166, 0.134][left] + up * 0.010, 0.067).with_rotation(turn).with_scale(edge(x) * v(0.85, 0.85, 1.0))), Some(&kit.cart[left]));
        } else {
            set(it.guest, None, None);
        }
        // What the bunker brought is said when it closes. The label counts as the window does.
        let stays = |since: f32| (0.0..size.map_or(4.0, |s| s.0.lasts()).max(4.0)).contains(&since);
        if let Some((.., points)) = win.filter(|w| stays(w.1) && size.is_some()) {
            won.all.push((it.play, points));
        }
        // Three of a kind have a row of their own in the list.
        let good = opens(here, it.play.stops) || starts(here, it.play.stops);
        let shines = (Size::of(stakes).is_some() || good) && stays(it.age - SEEN);
        let line = shown(here, it.play.stops);
        let which = logos::line_of(line).filter(|_| shines);
        let jackpot = matches!(size, Some((Size::Jackpot, _)));
        set(it.line, says.map(|_| Transform::IDENTITY), (here == DOLLAH).then(|| &kit.own.counters[usize::from(jackpot)]));
        let on = size.filter(|(size, since)| (0.0..size.lasts()).contains(since));
        if here == DOLLAH {
            set(it.row, dollah::line(line).filter(|_| shines).map(dollah::won), Some(&kit.own.row));
        } else if let Some((Size::Jackpot, _)) = on {
            set(it.row, Some(Transform::IDENTITY), Some(&kit.jackpot));
        } else {
            set(it.row, which.map(logos::won), which.map(|i| &kit.rows[logos::framed(i)]));
        }
        let gold = match on { Some((Size::Jackpot, _)) => 2, Some((Size::Good, _)) if !it.dug => 1, _ => 0 };
        set(it.front, Some(Transform::IDENTITY), Some(if here == DOLLAH { &kit.own.front[gold] } else { &kit.front[kind][gold] }));
        // His lamps are where he wants them: see `dollah::lives`.
        if here != DOLLAH {
            set(it.lights, on.map(|_| Transform::IDENTITY), on.map(|(size, since)| &kit.bulbs[size.lamps(since)]));
        }
        // Three flags are good news, too, and so are three keys.
        let opened = good.then(|| (Size::Small, it.age - SEEN));
        won.moods.push(Mood { machine: here, age: it.age, win: size.or(opened).filter(|w| w.1 >= 0.0), lost, away: it.down > 0.0 });
    }
    interlude.set_if_neq(if *song > 0.0 { Interlude::Jackpot } else if digs { Interlude::Bunker } else { Interlude::None });
    // Not over a jackpot of their own: it would stand right on the sign of their machine.
    let own = there.get(&you).and_then(|it| Some((it.win?, it.age))).is_some_and(|((times, from), age)| matches!(Size::of(times), Some(Size::Jackpot)) && age - from < Size::Jackpot.lasts());
    if let Some(text) = news.filter(|_| !own) {
        game.callouts.push(Callout::new(Kind::News, text, 4.0));
    }
}

/// What the others are told about somebody.
fn name_of(session: &Session, player: u8) -> &str {
    let name = session.room.iter().flat_map(|r| &r.players).find(|p| p.id == player).map_or("", |p| p.name.trim());
    if name.is_empty() { "Somebody" } else { name }
}

/// Whatever drives over the glass gets narrow at its edges, as if it went around a corner. Its layers are pulled apart.
fn edge(x: f32) -> Vec3 {
    v(((0.365 - x.abs()) / 0.07).clamp(0.02, 1.0), 1.0, 3.0)
}

/// The tow truck from the side, to the right. What it tows hangs to the left of it.
fn truck(m: &mut Shape) {
    let mut cube = |x: (f32, f32), y: (f32, f32), z: f32, color: Rgb| _ = m.quad(v(x.0, y.0, z), v(x.1, y.0, z), v(x.1, y.1, z), v(x.0, y.1, z), color);
    // Cut out with a white edge, like a sticker, or it is lost among the symbols.
    cube((-0.101, 0.111), (-0.070, 0.009), -0.001, CREAM);
    cube((0.001, 0.073), (0.0, 0.079), -0.001, CREAM);
    cube((-0.094, 0.104), (-0.046, 0.002), 0.0, INK);
    cube((0.008, 0.066), (0.0, 0.062), 0.0, INK);
    cube((0.060, 0.104), (0.0, 0.020), 0.0, INK);
    cube((-0.088, 0.020), (-0.036, -0.004), 0.001, CLAY);
    cube((0.014, 0.060), (-0.036, 0.056), 0.001, CLAY);
    cube((0.058, 0.098), (-0.036, 0.014), 0.001, CLAY);
    cube((0.022, 0.054), (0.018, 0.048), 0.002, 0xBFE8E0);
    cube((0.090, 0.099), (-0.010, 0.004), 0.002, LIGHT);
    cube((0.028, 0.046), (0.060, 0.072), 0.002, GOLD);
    cube((-0.088, 0.098), (-0.040, -0.030), 0.002, GOLD);
    // The boom, and a cable with a hook that is in what it tows.
    let mut beam = |a: (f32, f32), b: (f32, f32), w: f32, z: f32, color: Rgb| {
        let (a, b) = (Vec2::from(a), Vec2::from(b));
        let along = (b - a).normalize_or_zero() * w / 2.0;
        let side = along.perp();
        let p = |p: Vec2| p.extend(z);
        m.quad(p(a - along - side), p(b + along - side), p(b + along + side), p(a - along + side), color);
    };
    let (foot, tip) = ((-0.012, 0.004), (-0.150, 0.110));
    let hook = [(tip, (-0.150, 0.060)), ((-0.150, 0.060), (-0.174, 0.054)), ((-0.174, 0.054), (-0.178, 0.072))];
    for (a, b) in hook {
        beam(a, b, 0.022, -0.001, CREAM);
        beam(a, b, 0.010, 0.0, INK);
    }
    for (w, z, color) in [(0.042, -0.001, CREAM), (0.030, 0.001, INK), (0.019, 0.003, GOLD)] {
        beam(foot, tip, w, z, color);
    }
    for x in [-0.052, 0.066] {
        disk(m, v(x, -0.046, 0.003), 0.024, INK);
        disk(m, v(x, -0.046, 0.004), 0.011, 0xC9D2D6);
    }
}

/// A golden golf cart from the side, to the right, with somebody in it who can't believe it.
fn cart(m: &mut Shape) {
    let mut cube = |x: (f32, f32), y: (f32, f32), z: f32, color: Rgb| _ = m.quad(v(x.0, y.0, z), v(x.1, y.0, z), v(x.1, y.1, z), v(x.0, y.1, z), color);
    // Ink around the white: at a jackpot everything behind it is gold as well.
    cube((-0.095, 0.099), (-0.076, 0.021), -0.002, INK);
    cube((-0.073, 0.067), (0.0, 0.088), -0.002, INK);
    cube((-0.099, 0.087), (0.055, 0.113), -0.002, INK);
    cube((-0.087, 0.091), (-0.068, 0.013), -0.001, 0xFFFDF2);
    cube((-0.065, 0.059), (0.0, 0.080), -0.001, 0xFFFDF2);
    cube((-0.091, 0.079), (0.063, 0.105), -0.001, 0xFFFDF2);
    cube((-0.080, 0.084), (-0.046, 0.006), 0.0, INK);
    cube((-0.074, 0.078), (-0.040, 0.000), 0.001, GOLD);
    cube((-0.058, -0.052), (0.0, 0.080), 0.0, INK);
    cube((0.046, 0.052), (0.0, 0.080), 0.0, INK);
    cube((-0.084, 0.072), (0.070, 0.098), 0.0, INK);
    cube((-0.078, 0.066), (0.076, 0.092), 0.001, CREAM);
    cube((-0.078, 0.066), (0.076, 0.082), 0.002, CLAY);
    cube((-0.052, -0.004), (0.0, 0.040), 0.0, INK);
    cube((-0.046, -0.010), (0.0, 0.034), 0.001, PALM);
    cube((0.068, 0.079), (-0.018, -0.006), 0.002, LIGHT);
    disk(m, v(-0.022, 0.050, 0.0), 0.022, INK);
    disk(m, v(-0.022, 0.050, 0.002), 0.017, 0xF0DFC4);
    m.quad(v(-0.028, 0.020, 0.003), v(0.030, 0.052, 0.003), v(0.026, 0.060, 0.003), v(-0.032, 0.030, 0.003), 0xF0DFC4);
    for x in [-0.046, 0.050] {
        disk(m, v(x, -0.044, 0.003), 0.022, INK);
        disk(m, v(x, -0.044, 0.004), 0.010, 0xC9D2D6);
    }
}

/// The middle of the glass over the reels.
pub fn glass() -> Transform {
    Transform::from_xyz(0.0, 1.37, -0.05 - 0.47 / 0.85 * 0.17 + 0.040).with_rotation(Quat::from_rotation_x(-LEANS))
}

/// The same for a machine that is played, whose reels cover the painted ones.
pub fn in_front(machine: usize) -> Transform {
    if machine == DOLLAH { dollah::glass() * Transform::from_xyz(0.0, 0.0, dollah::BEFORE) } else { glass() * Transform::from_xyz(0.0, 0.0, BEFORE) }
}

/// Clean drums over the painted ones.
fn panel(kind: usize, win: Option<Size>) -> Shape {
    let mut clean = Shape::new();
    clean.glowing();
    glass::drums(&mut clean, kind, win);
    let mut m = Shape::new();
    m.add(&clean, in_front(kind));
    m
}

/// What is before a machine that is played, for the test that looks for flickering.
#[cfg(test)]
pub fn played(kind: usize) -> Shape {
    use protocol::slots::REEL;
    let mut m = panel(kind, None);
    logos::list(&mut m, kind);
    logos::jackpot(&mut m);
    let mut front = Shape::new();
    front.glowing();
    glass::line(&mut front);
    for i in 0..9 {
        let mut one = Shape::new();
        one.glowing();
        symbol(&mut one, FINISHES[kind], REEL[(i * 3 + kind) % 20], Vec3::ZERO, 1.0);
        front.add(&one, on_drum(i % 3, (i / 3) as f32 - 1.0).expect("in sight"));
    }
    m.add(&front, in_front(kind)).add(&glass::cheer(|k| k % 2 == kind % 2), glass());
    m
}

/// Over a machine, for everybody who doesn't play it.
pub fn over(play: &Play) -> Vec3 {
    // Dollah has a roof, and his name begins right over it.
    place(play.machine.into()).transform_point(if usize::from(play.machine) == DOLLAH { v(0.0, 2.62, 0.05) } else { v(0.0, 2.45, -0.2) })
}

/// A sound from somewhere in the room, as it is heard from here.
pub fn near(shot: crate::audio::shots::Shot, from: Vec3, eye: &Transform) -> crate::audio::shots::Shot {
    let to = from - eye.translation;
    let far = to.length();
    let side = to.normalize_or_zero().dot(*eye.right());
    shot.placed(side * (far / 3.0).min(0.8), 1.0 / (1.0 + (far / 4.0).powi(2)))
}

// ------------------------------------------------------------------------ The bunker

/// Where the bulldozer waits, and the middle of each trap.
const HOME: Vec3 = Vec3::new(-0.268, 0.066, 0.0);

fn trap(i: usize) -> Vec3 {
    v((i as f32 - 1.0) * 0.238, -0.092, 0.0)
}

fn oval(m: &mut Shape, at: Vec3, (w, h): (f32, f32), color: Rgb) {
    let mut round = Shape::new();
    round.glowing();
    disk(&mut round, Vec3::ZERO, 1.0, color);
    m.add(&round, Transform::from_translation(at).with_scale(v(w, h, 1.0)));
}

/// Covers the reels: the last of the sun, a course that nobody mows any more, and three traps in it.
fn board(m: &mut Shape) {
    let (w, high, sky) = (0.3675, 0.236, 0.040);
    let mut pane = |x: (f32, f32), y: (f32, f32), z: f32, color: Rgb| _ = m.quad(v(x.0, y.0, z), v(x.1, y.0, z), v(x.1, y.1, z), v(x.0, y.1, z), color);
    for (from, to, color) in [(0.148, high, 0xF07F48), (0.094, 0.148, 0xFFA850), (sky, 0.094, 0xFFD084)] {
        pane((-w, w), (from, to), 0.0, color);
    }
    // Mown in stripes.
    for i in 0..7 {
        let x = |k: i32| -w + k as f32 / 7.0 * w * 2.0;
        pane((x(i), x(i + 1)), (-high, sky), 0.0, if i % 2 == 0 { 0x2F8A57 } else { 0x3C9E67 });
    }
    let dunes = [(-w, 0.082), (-0.255, 0.120), (-0.13, 0.076), (0.01, 0.110), (0.15, 0.070), (0.275, 0.106), (w, 0.078)];
    for two in dunes.windows(2) {
        m.quad(v(two[0].0, sky, 0.004), v(two[1].0, sky, 0.004), v(two[1].0, two[1].1, 0.004), v(two[0].0, two[0].1, 0.004), 0xC05A3C);
    }
    write(m, Face::Deco, "THE BUNKER", v(0.0, 0.176, 0.006), 0.092, 0.62, 0x4A1838);
    signs::rim(m, Vec3::Z * 0.012, (0.745, 0.480), Corner::Round(0.03), 0.0, 0.012, GOLD);
    for i in 0..3 {
        // Dug out: a dark edge, and light on the sand in it.
        oval(m, trap(i) + Vec3::Z * 0.008, (0.109, 0.083), 0x7A4524);
        oval(m, trap(i) + v(0.0, -0.005, 0.012), (0.101, 0.073), 0xDDAA68);
        oval(m, trap(i) + v(0.0, -0.016, 0.016), (0.084, 0.050), 0xF7DCA0);
        for (y, w) in [(0.040, 0.050), (0.052, 0.034)] {
            let c = trap(i) + v(0.0, y, 0.016);
            m.quad(c + v(-w, -0.0025, 0.0), c + v(w, -0.0025, 0.0), c + v(w, 0.0025, 0.0), c + v(-w, 0.0025, 0.0), 0xA8713C);
        }
    }
}

/// From the side, to the right.
fn dozer(m: &mut Shape) {
    let mut cube = |x: (f32, f32), y: (f32, f32), z: f32, color: Rgb| _ = m.quad(v(x.0, y.0, z), v(x.1, y.0, z), v(x.1, y.1, z), v(x.0, y.1, z), color);
    cube((-0.050, 0.030), (-0.040, -0.012), 0.0, INK);
    cube((-0.046, 0.034), (-0.014, 0.014), 0.001, GOLD);
    cube((-0.042, -0.006), (0.012, 0.044), 0.001, INK);
    cube((-0.037, -0.011), (0.016, 0.036), 0.002, 0xBFE8E0);
    cube((-0.048, 0.000), (0.042, 0.049), 0.002, GOLD);
    cube((0.014, 0.020), (0.012, 0.040), 0.001, INK);
    cube((0.030, 0.050), (-0.022, -0.014), 0.001, INK);
    cube((0.048, 0.058), (-0.042, 0.010), 0.002, 0xC9D2D6);
    for x in [-0.036, -0.010, 0.016] {
        disk(m, v(x, -0.026, 0.002), 0.010, GOLD);
    }
}

/// What was in the sand, with what it brings.
fn find(m: &mut Shape, what: Find, dig: usize) {
    let brings = what.brings(dig as u8) * STAKE;
    match what {
        Find::Boot => {
            let p = |x: f32, y: f32| v(x, y + 0.018, 0.0);
            let front = Vec3::Z * 0.002;
            m.quad(p(-0.034, -0.014), p(0.004, -0.014), p(0.004, 0.054), p(-0.030, 0.054), 0x8F5238);
            m.quad(p(-0.034, -0.020), p(0.046, -0.020), p(0.040, 0.008), p(-0.034, 0.012), 0x8F5238);
            m.quad(p(-0.038, -0.030), p(0.050, -0.030), p(0.048, -0.018), p(-0.036, -0.018), INK);
            m.quad(p(-0.034, 0.046) + front, p(0.008, 0.046) + front, p(0.008, 0.058) + front, p(-0.034, 0.058) + front, 0xC98E5A);
            for y in [0.014, 0.028] {
                m.quad(p(-0.008, y) + front, p(0.006, y) + front, p(0.006, y + 0.005) + front, p(-0.008, y + 0.005) + front, CREAM);
            }
            write(m, Face::Slab, "BOOT", v(0.0, -0.036, 0.002), 0.048, 0.15, INK);
            return;
        }
        Find::Points => {
            for (i, x) in [-0.022f32, 0.022, 0.0].into_iter().enumerate() {
                let at = v(x, if i == 2 { 0.036 } else { 0.012 }, i as f32 * 0.002);
                disk(m, at, 0.027, INK);
                disk(m, at + Vec3::Z * 0.001, 0.022, [CLAY, 0x35809A, GOLD][i]);
            }
        }
        Find::Ball => {
            for i in 0..8 {
                let a = i as f32 / 8.0 * TAU;
                let (way, side) = (v(a.cos(), a.sin(), 0.0), v(-a.sin(), a.cos(), 0.0) * 0.008);
                let c = v(0.0, 0.022, 0.0);
                m.tri(c + way * 0.030 - side, c + way * 0.058, c + way * 0.030 + side, 0xF07C2A);
            }
            disk(m, v(0.0, 0.022, 0.001), 0.035, INK);
            disk(m, v(0.0, 0.022, 0.002), 0.030, GOLD);
            for (x, y) in [(-0.010, 0.030), (0.008, 0.034), (0.0, 0.018), (0.014, 0.020), (-0.012, 0.012)] {
                disk(m, v(x, y, 0.004), 0.004, 0xB87A1E);
            }
        }
    }
    write(m, Face::Slab, &format!("+{}", thousands(brings)), v(0.0, -0.036, 0.004), 0.050, 0.145, INK);
}

/// All of the bunker but how long it is open: what has been dug up there.
pub fn dug(sand: Bunker) -> (u8, Option<(u8, [Find; 3])>) {
    (sand.dig, sand.picked)
}

/// What a trap has brought, or what it could at best, for the words below.
pub fn told(sand: &Bunker, since: f32) -> String {
    let had = |s: u32| thousands(s * STAKE);
    match sand.picked {
        None if sand.dig == 0 => format!("The Bunker is open. {} points to begin with", had(ENTRY)),
        None => format!("Dig {} of {}.  {} points so far", sand.dig + 1, FINDS.len(), had(sand.won)),
        Some(_) if since < FOUND => "Digging".into(),
        Some((trap, finds)) => match finds[usize::from(trap) % 3] {
            Find::Boot => format!("An old boot. Not even yours.  {} points in all", had(sand.won)),
            Find::Ball if sand.dig < 2 => "A golden ball. Dig again".into(),
            _ => format!("{} points in all", had(sand.won)),
        },
    }
}

// ---------------------------------------------------------------------- The driveway

/// When the keys have turned and Dollah lies there, in seconds after the pull, and how long he rolls after a hit.
pub const ROLLED_UP: f32 = 3.6;
pub const ROLLING: f32 = ROLLS as f32 / TICK_RATE as f32;

/// When the board begins to come down, and how long he takes to roll in from the street.
const COMES_DOWN: f32 = SEEN + 0.6;
const ROLLS_IN: f32 = 0.55;
/// From so many stakes on the horn is heard.
const HORN: u32 = 20;

/// Where on his road he is, from 0 to 1 of the time that he rolls. Both ways begin the same, so nobody knows at once: up he
/// just makes it, and down he rolls back past the place that he came from.
fn rolled(from: f32, to: f32, far: usize, t: f32) -> f32 {
    // Where he turns around, if he does.
    const TURNS: f32 = 0.42;
    let (t, far) = (t.clamp(0.0, 1.0), far as f32);
    let climbs = |t: f32| from + far * (1.0 - (1.0 - t).powi(2));
    let now = if to > from {
        // At the end of the road there is less of it.
        if to - from < far { from + (to - from) * (1.0 - (1.0 - t).powi(2)) } else { climbs(t) }
    } else if t < TURNS {
        // Slower and slower, to a stop.
        from + far * 0.45 * (1.0 - (1.0 - t / TURNS).powi(2))
    } else {
        mix(from + far * 0.45, to, smooth((t - TURNS) / (1.0 - TURNS)))
    };
    now.min(9.12)
}

/// What one of the clubs can bring, for the words below.
pub fn ends(roll: &Roll, far: usize) -> String {
    let [down, up] = [false, true].map(|up| thousands(SPOTS[rolls(roll.at.into(), far, up)] * STAKE));
    format!("{down} or {up}")
}

/// What is going on with Dollah, so many seconds after he was hit. How much it is the sign counts first, and he shuts his eye
/// only after that.
pub fn told_there(roll: &Roll, since: f32) -> String {
    let (since, size) = (since - ROLLING, Size::of(roll.brings()));
    match roll.hits {
        0 => "Three keys. Dollah rolls up".into(),
        _ if since < 0.0 => "He rolls".into(),
        HITS.. if !glass::counts(since, roll.brings()) => {
            let sleeps = if size.is_none_or(|s| since > s.lasts()) { ". He is asleep already" } else { "" };
            format!("{} points{sleeps}", thousands(roll.brings() * STAKE))
        }
        _ => String::new(),
    }
}

/// How far to the left and to the right a machine reaches for whoever sits there, for whatever should not lie over it.
pub fn sides(machine: usize) -> [Vec3; 2] {
    let (w, z) = if machine == DOLLAH { (1.02, 0.0) } else { (0.56, 0.0) };
    [-w, w].map(|x| place(machine).transform_point(v(x, 1.5, z)))
}

// --------------------------------------------------------------- Figures and levers

/// Moves on a machine: the figure on top, or its lever.
#[derive(Component)]
pub struct Part {
    pub machine: usize,
    pub lever: bool,
}

/// A stool, and how far it is pulled out. They are no solids, so they only stand in the way while somebody sits there.
#[derive(Component)]
pub struct Pulled {
    pub machine: usize,
    pub out: f32,
}

/// Where it is while nothing happens.
pub fn part_at(machine: usize, lever: bool) -> Transform {
    if machine == DOLLAH {
        return place(machine) * dollah::lever_at();
    }
    let at = if lever { characters::lever_at(characters::kind(machine)) } else { v(0.0, 2.26, -0.40) };
    place(machine) * Transform::from_translation(at)
}

/// Where one looks who looks at a machine.
fn place_of(machine: usize) -> Vec3 {
    place(machine).transform_point(v(0.0, 2.3, 0.2))
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn figures(time: Res<Time<Real>>, game: Res<Game>, won: Res<Won>, mut all: Query<(&Part, &mut Transform)>, mut stools: Query<(&mut Pulled, &mut Transform), Without<Part>>) {
    // Nobody sees them from the lot.
    if game.world.road != Road::Casino || !game.world.foot.is_some_and(|f| f.s > casino::FRONT - 12.0) {
        return;
    }
    for (mut it, mut place) in &mut stools {
        let to = f32::from(won.moods.iter().any(|m| m.machine == it.machine));
        if it.out != to {
            it.out += (to - it.out).clamp(-time.delta_secs() * 4.0, time.delta_secs() * 4.0);
            *place = stool_at(it.machine, it.out);
        }
    }
    let t = time.elapsed_secs();
    let star = won.moods.iter().find_map(|m| Some((m.machine, m.win.filter(|w| w.0 == Size::Jackpot && w.1 < 5.0)?.1)));
    for (part, mut place) in &mut all {
        let mood = won.moods.iter().find(|m| m.machine == part.machine);
        let home = part_at(part.machine, part.lever);
        let to = if part.lever {
            // Pulled once, and it goes back by itself.
            let age = mood.map_or(60.0, |m| m.age);
            // His takes its time, like everything in there.
            let (down, up, rests) = if part.machine == DOLLAH { (0.40, 0.90, 0.0) } else { (0.22, 0.35, -0.18) };
            let pulled = if age < down { age / down } else { (1.0 - (age - down) / up).max(0.0) };
            home * Transform::from_rotation(Quat::from_rotation_x(rests + 0.85 * pulled))
        } else {
            let own = t + part.machine as f32 * 1.7;
            let mut idle = Quat::from_rotation_y((own * 2.2).sin() * 0.22) * Quat::from_rotation_z((own * 2.6).sin() * 0.02);
            let mut goes = Vec3::ZERO;
            let bow = Quat::from_rotation_x;
            let (mut turn, mut size) = (Quat::IDENTITY, Vec3::ONE);
            match mood.and_then(|m| m.win) {
                // It nods twice: not bad.
                Some((Size::Small, since)) => turn = bow(0.17 * (1.0 - ((since / 1.3).min(1.0) * TAU * 2.0).cos())),
                Some((win, since)) => {
                    let (long, turns, hops) = if win == Size::Good { (2.4, 1.0, 4.0) } else { (4.6, 2.0, 8.0) };
                    let over = (since / long).clamp(0.0, 1.0);
                    turn = Quat::from_rotation_y(smooth(over) * TAU * turns);
                    // The last ones are lower, and it gets flat wherever it lands.
                    let up = (over * PI * hops).sin().abs();
                    let much = 1.0 - over.powi(3);
                    goes.y = up * 0.11 * much;
                    if over < 1.0 {
                        let flat = (0.16 * (1.0 - up * 2.2) * much).max(-0.08) * (since / 0.12).min(1.0);
                        size = v(1.0 + flat * 0.5, 1.0 - flat, 1.0 + flat * 0.5);
                    }
                }
                None if mood.is_some_and(|m| m.lost) => {
                    let over = ((mood.map_or(60.0, |m| m.age) - SEEN) / 2.4).clamp(0.0, 1.0);
                    turn = bow(0.30 * (over * PI).sin());
                }
                None => {}
            }
            // Everybody else wants to see who that was, those close by first.
            if let Some((machine, since)) = star.filter(|s| s.0 != part.machine) {
                let to = home.rotation.inverse() * (place_of(machine) - home.translation);
                let since = since - 0.15 - to.length() * 0.05;
                let much = smooth((since / 0.45).clamp(0.0, 1.0)) * smooth(((LOOKS - since) / 0.6).clamp(0.0, 1.0));
                idle = idle.slerp(Quat::from_rotation_y(to.x.atan2(to.z)) * bow(0.06 + 0.05 * (since * 5.0).sin()), much);
                goes = goes.lerp(Vec3::Y * 0.02 * (since * 5.0).sin().abs(), much);
            }
            home * Transform::from_translation(goes).with_rotation(idle * turn).with_scale(size)
        };
        place.set_if_neq(to);
    }
}
