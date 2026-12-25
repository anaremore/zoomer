//! The machines of the casino, for whoever sits at one: the reels, what they bring, and the lights when they do. Where
//! they stop is up to the server, see `protocol::slots`. Money and buttons are in `table`.

use std::collections::HashMap;

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster};
use protocol::slots::{Bunker, ENTRY, FINDS, Find, Play, REEL, STAKE, Symbol, THREE, opens, pays};
use sim::casino::{SEAT, machine};

use super::{glass::{BEFORE, Size, counted, counted_at, known, on_drum}, symbols::{ENAMEL, FINISHES, INK, symbol}, *};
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
    app.add_plugins(people::plugin).add_systems(Update, (spin, (figures, dollah::lives)).chain().after(Draw));
}

/// Everybody who sits at a machine, for whoever is in the casino.
pub fn plays<'a>(game: &Game, session: &'a Session) -> &'a [Play] {
    let here = game.world.road == Road::Casino && session.status == Status::Playing;
    session.room.as_ref().filter(|_| here).map_or(&[], |r| &r.slots)
}

/// The middle of its front on the floor, turned towards whoever plays.
pub fn place(i: usize) -> Transform {
    let (x, s, side) = machine(i);
    stand(x + side * apart(i), 0.0, s, side * FRAC_PI_2)
}

/// `machine` counts from the middle of the island, where both rows would stand inside each other and hide their glass.
fn apart(i: usize) -> f32 {
    if i < 17 { 0.0 } else { 0.70 }
}

/// Where the stool of a machine stands: 0 is under the buttons, 1 is where one sits on it.
pub fn stool_at(i: usize, out: f32) -> Transform {
    place(i) * Transform::from_xyz(0.0, 0.0, mix(0.25, SEAT, out))
}

pub fn stool(i: usize) -> (f32, f32) {
    let (x, s, side) = machine(i);
    (x + side * (apart(i) + SEAT), s)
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
}

/// Every mesh that a machine needs while somebody plays it.
struct Kit {
    /// By the kind of the machine, as each prints them in its own way.
    symbols: [[Handle<Mesh>; 6]; 4],
    digits: Vec<Handle<Mesh>>,
    /// By the kind as well, and then as it is, for a good win and for a jackpot.
    front: [[Handle<Mesh>; 3]; 4],
    row: Handle<Mesh>,
    /// What the list turns into at a jackpot, by the kind.
    jackpot: [Handle<Mesh>; 4],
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
            row: one(&characters::frame),
            jackpot: [0, 1, 2, 3].map(|kind| one(&|m| characters::jackpot(m, kind))),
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
        let mut heard = |shot| plays_sound.write(Sound(near(shot, place(play.machine.into()).translation + Vec3::Y * 1.4, &eye)));
        let it = there.entry(play.player).or_insert_with(|| {
            let ink = MeshMaterial3d(look.ink.clone());
            let part = |mesh: &Handle<Mesh>, shown: Visibility| (Mesh3d(mesh.clone()), ink.clone(), Transform::default(), shown, NotShadowCaster, RenderLayers::layer(0));
            let root = commands.spawn((place(play.machine.into()), Visibility::default())).id();
            let glass = commands.spawn((in_front(), Visibility::default(), ChildOf(root))).id();
            let front = commands.spawn((part(&kit.front[characters::kind(play.machine.into())][0], Visibility::Inherited), ChildOf(root))).id();
            let row = commands.spawn((part(&kit.row, Visibility::Hidden), ChildOf(root))).id();
            let line = commands.spawn((part(&kit.line, Visibility::Hidden), ChildOf(glass))).id();
            let lights = commands.spawn((part(&kit.bulbs[0], Visibility::Hidden), ChildOf(glass))).id();
            let symbols = (0..15).map(|_| commands.spawn((part(&kit.digits[0], Visibility::Hidden), ChildOf(glass))).id()).collect();
            let bunker = commands.spawn((part(&kit.board, Visibility::Hidden), ChildOf(glass))).id();
            let mut on_it = |mesh: &Handle<Mesh>| commands.spawn((part(mesh, Visibility::Hidden), ChildOf(bunker))).id();
            let (ring, dozer) = (on_it(&kit.ring), on_it(&kit.dozer));
            let (flags, finds) = ([(); 3].map(|()| on_it(&kit.flag)), [(); 3].map(|()| on_it(&kit.finds[0][0])));
            let guest = commands.spawn((part(&kit.truck, Visibility::Hidden), ChildOf(glass))).id();
            let win = Some((pays(play.stops), SEEN)).filter(|w| w.0 > 0 && play.pull > 0);
            Spins { play: *play, from: play.stops, age: 60.0, root, symbols, lights, win, dug: false, sand: None, since: 60.0, bunker, ring, dozer, flags, finds, guest, front, row, line }
        });
        if it.play.pull != play.pull {
            (it.from, it.play, it.age) = (it.play.stops, *play, 0.0);
            (it.win, it.dug) = (None, false);
            heard(sounds::pull());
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
            let times = pays(play.stops);
            it.win = (times > 0).then_some((times, SEEN));
            match Size::of(times) {
                None if opens(play.stops) => _ = heard(sounds::opens()),
                None if times == 0 => {}
                None | Some(Size::Small) => _ = heard(shows::coins()),
                Some(Size::Good) => _ = (heard(shows::coins()), heard(shows::till()), heard(sounds::honks())),
                Some(Size::Jackpot) => {
                    // Everybody hears it, wherever they are.
                    *song = Size::Jackpot.lasts();
                    _ = (heard(shows::coins()), heard(shows::till()));
                    // Whoever sits there is told by the machine, and how much it is it still counts.
                    if play.player != you {
                        let name = session.room.iter().flat_map(|r| &r.players).find(|p| p.id == play.player).map_or("", |p| p.name.trim());
                        news = Some(format!("JACKPOT\n{}, at {}", if name.is_empty() { "Somebody" } else { name }, characters::of(play.machine.into()).name));
                    }
                }
            }
        }
        // Now and then a lost line is towed away, one symbol after the other.
        let lost = pays(play.stops) == 0 && !opens(play.stops);
        let tows = (lost && play.pull % 3 == 1).then(|| -0.42 + (it.age - TOWS) * TOWING).filter(|x| *x > -0.42);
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
        // What the small window says. It stays there until the next pull. What was dug up has been counted already.
        let stakes = pays(it.play.stops);
        let win = it.win.map(|(stakes, from)| (stakes, it.age - from, if it.dug { stakes * STAKE } else { counted(it.age - from, stakes, stakes * STAKE) }));
        let size = win.and_then(|w| Some((Size::of(w.0)?, w.1)));
        let says = match open {
            // Until everybody sees what it is, only what was there before.
            Some(sand) => {
                let new = sand.picked.filter(|_| it.since <= FOUND).map_or(0, |(trap, finds)| finds[usize::from(trap) % 3].brings(sand.dig));
                Some(sand.won.saturating_sub(new) * STAKE)
            }
            None => win.map(|w| w.2),
        }.map(thousands);
        for (i, entity) in it.symbols.iter().enumerate() {
            let Ok((mut place, mut shown, mut mesh)) = parts.get_mut(*entity) else { continue };
            let reel = i / 5;
            let now = at(reel, it.from[reel], it.play.stops[reel], it.age);
            let nearest = now.round();
            let which = nearest as i32 + i as i32 % 5 - 2;
            // The outer two of each reel are out of sight once it stands, and write in that window.
            if let Some(text) = says.as_ref().filter(|_| matches!(i % 5, 0 | 4)) {
                let to = counted_at(text, reel * 2 + usize::from(i % 5 == 4));
                shown.set_if_neq(if to.is_some() { Visibility::Inherited } else { Visibility::Hidden });
                if let Some((digit, at)) = to {
                    place.set_if_neq(Transform::from_translation(at - Vec3::Z * BEFORE));
                    if mesh.0 != kit.digits[digit] {
                        mesh.0 = kit.digits[digit].clone();
                    }
                }
                continue;
            }
            // The bunker needs the room, and covers them anyway.
            let mut to = on_drum(reel, which as f32 - now).filter(|_| open.is_none());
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
            let what = REEL[which.rem_euclid(20) as usize];
            let kind = &kit.symbols[characters::kind(play.machine.into())][known(what)];
            if mesh.0 != *kind {
                mesh.0 = kind.clone();
            }
        }
        // The bunker.
        if it.sand != play.bunker {
            // Whoever comes later is told how it stands, and need not see it happen again.
            it.since = if it.age > 50.0 { 60.0 } else { 0.0 };
            if let (Some(old), None) = (it.sand, play.bunker) {
                (it.win, it.dug) = ((old.won > 0).then_some((old.won, it.age)), true);
                if Size::of(old.won) >= Some(Size::Good) {
                    _ = (heard(shows::coins()), heard(shows::till()));
                }
            }
            it.sand = play.bunker;
            if it.since == 0.0 && play.bunker.is_some_and(|b| b.picked.is_some()) {
                heard(sounds::digs());
            }
        }
        let before = it.since;
        it.since += dt;
        if let Some((trap, finds)) = it.sand.and_then(|s| s.picked).filter(|_| (before..it.since).contains(&FOUND)) {
            heard(match finds[usize::from(trap) % 3] {
                Find::Boot => sounds::boot(),
                Find::Points => shows::coins(),
                Find::Ball => sounds::golden(),
            });
        }
        let mine = (play.player == you).then(|| me.trap());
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
        digs |= open.is_some() && play.player == you;
        let trips = (it.age - SEEN - WAITS) / CROSSES;
        // Under what has won to the right, back over it, and so on. Never before it, as everybody wants to see that.
        let most = match Size::of(stakes) { Some(Size::Jackpot) => 5.0, Some(Size::Good) => 3.0, _ => 0.0 };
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
        if let Some((.., points)) = win.filter(|w| stays(w.1)) {
            won.all.push((it.play, points));
        }
        // Three of a kind have a row of their own in the list.
        let shines = (stakes > 0 || opens(it.play.stops)) && stays(it.age - SEEN);
        let shown = it.play.stops.map(|s| REEL[usize::from(s) % REEL.len()]);
        let which = THREE.iter().position(|(what, _)| shown == [*what; 3]).filter(|_| shines);
        set(it.line, says.map(|_| Transform::IDENTITY), None);
        let on = size.filter(|(size, since)| (0.0..size.lasts()).contains(since));
        let kind = characters::kind(play.machine.into());
        if let Some((Size::Jackpot, _)) = on {
            set(it.row, Some(Transform::IDENTITY), Some(&kit.jackpot[kind]));
        } else {
            set(it.row, which.map(|i| characters::won(kind, i)), Some(&kit.row));
        }
        let gold = match on { Some((Size::Jackpot, _)) => 2, Some((Size::Good, _)) if !it.dug => 1, _ => 0 };
        set(it.front, Some(Transform::IDENTITY), Some(&kit.front[kind][gold]));
        set(it.lights, on.map(|_| Transform::IDENTITY), on.map(|(size, since)| &kit.bulbs[size.lamps(since)]));
        // Three flags are good news, too.
        let opened = opens(it.play.stops).then(|| (Size::Small, it.age - SEEN));
        won.moods.push(Mood { machine: it.play.machine.into(), age: it.age, win: size.or(opened).filter(|w| w.1 >= 0.0), lost });
    }
    interlude.set_if_neq(if *song > 0.0 { Interlude::Jackpot } else if digs { Interlude::Bunker } else { Interlude::None });
    // Not over a jackpot of their own: it would stand right on the sign of their machine.
    let own = there.get(&you).and_then(|it| Some((it.win?, it.age))).is_some_and(|((times, from), age)| matches!(Size::of(times), Some(Size::Jackpot)) && age - from < Size::Jackpot.lasts());
    if let Some(text) = news.filter(|_| !own) {
        game.callouts.push(Callout::new(Kind::News, text, 4.0));
    }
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
fn in_front() -> Transform {
    glass() * Transform::from_xyz(0.0, 0.0, BEFORE)
}

/// Clean drums over the painted ones, whose machine this is, and what everything brings.
fn panel(kind: usize, win: Option<Size>) -> Shape {
    let mut clean = Shape::new();
    clean.glowing();
    glass::drums(&mut clean, kind, win);
    let mut m = Shape::new();
    m.add(&clean, in_front());
    characters::list(&mut m, kind);
    m
}

/// What is before a machine that is played, for the test that looks for flickering.
#[cfg(test)]
pub fn played(kind: usize) -> Shape {
    let mut m = panel(kind, None);
    let mut front = Shape::new();
    front.glowing();
    glass::line(&mut front);
    for i in 0..9 {
        let mut one = Shape::new();
        one.glowing();
        symbol(&mut one, glass::finish(kind), REEL[(i * 3 + kind) % 20], Vec3::ZERO, 1.0);
        front.add(&one, on_drum(i % 3, (i / 3) as f32 - 1.0).expect("in sight"));
    }
    m.add(&front, in_front()).add(&glass::cheer(|k| k % 2 == kind % 2), glass());
    m
}

/// Over a machine, for everybody who doesn't play it.
pub fn over(play: &Play) -> Vec3 {
    place(play.machine.into()).transform_point(v(0.0, 2.45, -0.2))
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
    let at = if lever { characters::lever_at(characters::kind(machine)) } else { v(0.0, if characters::kind(machine) == 3 { 2.24 } else { 2.26 }, -0.40) };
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
            let pulled = if age < 0.22 { age / 0.22 } else { (1.0 - (age - 0.22) / 0.35).max(0.0) };
            home * Transform::from_rotation(Quat::from_rotation_x(-0.18 + 0.85 * pulled))
        } else {
            let own = t + part.machine as f32 * 1.7;
            let kind = characters::kind(part.machine);
            let mut idle = Quat::from_rotation_y((own * 2.2).sin() * 0.22) * Quat::from_rotation_z((own * 2.6).sin() * 0.02);
            let mut goes = Vec3::ZERO;
            if kind == 2 {
                // This one digs: two shoves, and then it needs a rest.
                let shove = |from: f32| ((own.rem_euclid(7.0) - from) / 1.4).clamp(0.0, 1.0);
                let (a, b) = ((shove(0.0) * TAU).sin(), (shove(1.5) * TAU).sin());
                idle = Quat::from_rotation_z(-0.105 * (a + b));
                goes.x = 0.030 * ((shove(0.0) * PI).sin() + (shove(1.5) * PI).sin());
            }
            // Two of them have their nose on the side.
            let bow = |much: f32| if matches!(kind, 1 | 2) { Quat::from_rotation_z(-much) } else { Quat::from_rotation_x(much) };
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
                let way = if matches!(kind, 1 | 2) { (-to.z).atan2(to.x) } else { to.x.atan2(to.z) };
                idle = idle.slerp(Quat::from_rotation_y(way) * bow(0.06 + 0.05 * (since * 5.0).sin()), much);
                goes = goes.lerp(Vec3::Y * 0.02 * (since * 5.0).sin().abs(), much);
            }
            home * Transform::from_translation(goes).with_rotation(idle * turn).with_scale(size)
        };
        place.set_if_neq(to);
    }
}
