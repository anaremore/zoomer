//! The machines of the casino, for whoever sits at one: the reels, what they bring, and the lights when they do. Where
//! they stop is up to the server, see `protocol::slots`. Money and buttons are in `table`.

use std::collections::HashMap;

use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster};
use protocol::slots::{Bunker, ENTRY, FINDS, Find, Play, REEL, STAKE, Symbol, THREE, opens, pays};
use sim::casino::{SEAT, machine};

use super::*;
use crate::{audio::{Interlude, Play as Sound, casino as sounds, shows}, callouts::{Callout, Kind}, finale::thousands, net::{Session, Status}, scene::{Draw, Eye, Look}, signs::disk};

const INK: Rgb = 0x23202E;
const RED: Rgb = 0xD2452E;
/// When each reel stands still, in seconds after the pull, and when everybody has seen what it is.
const STOPS: [f32; 3] = [1.1, 1.5, 1.95];
pub const SEEN: f32 = 2.05;
/// The same in the bunker, after a trap was picked: when the bulldozer is there, when it has dug up what is in it, and
/// when the other two show what they had.
const DRIVES: f32 = 0.65;
pub const FOUND: f32 = 1.25;
const OTHERS: f32 = 1.85;
/// How many times the stake makes the whole room turn around, and how long its song takes.
const BIG: u32 = 70;
const SONG: f32 = 7.3;
/// The tow truck that takes away what nobody wins: when it comes, and how fast.
const TOWS: f32 = SEEN + 0.25;
const TOWING: f32 = 0.62;
/// How long the golf cart of a good win drives around.
const LAPS: f32 = 3.0;
/// How far two symbols are apart on a reel, as an angle, and how big the reels are.
const APART: f32 = 0.68;
const ROUND: f32 = 0.205;
/// How far the glass leans back.
pub const LEANS: f32 = 0.197;

pub fn plugin(app: &mut App) {
    app.add_plugins(people::plugin).add_systems(Update, (spin, figures).chain().after(Draw));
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

/// About 0.15 wide and high, for whoever looks along -z at it.
pub fn symbol(m: &mut Shape, what: Symbol, at: Vec3, size: f32) {
    let p = |x: f32, y: f32| at + v(x, y, 0.0) * size;
    let front = |x: f32, y: f32| p(x, y) + Vec3::Z * 0.0015;
    let bar = |m: &mut Shape, (x, y): (f32, f32), (w, h): (f32, f32), color: Rgb| {
        m.quad(p(x - w, y - h), p(x + w, y - h), p(x + w, y + h), p(x - w, y + h), color);
    };
    match what {
        Symbol::Albatross => {
            disk(m, p(0.0, 0.0), 0.074 * size, INK);
            disk(m, front(0.0, 0.0), 0.067 * size, GOLD);
            let q = |x: f32, y: f32| front(x, y) + Vec3::Z * 0.0015;
            for side in [-1.0f32, 1.0] {
                let (a, b, c, d) = (q(0.0, 0.010), q(side * 0.030, 0.032), q(side * 0.060, 0.012), q(side * 0.026, 0.008));
                if side > 0.0 { m.quad(a, d, c, b, 0xFFFDF2) } else { m.quad(a, b, c, d, 0xFFFDF2) };
            }
            m.tri(q(-0.012, 0.012), q(0.0, -0.040), q(0.012, 0.012), 0xFFFDF2);
            m.tri(q(-0.007, 0.012), q(0.007, 0.012), q(0.0, 0.034), RED);
        }
        Symbol::Seven => _ = write(m, Face::Slab, "7", p(0.0, 0.0), 0.150 * size, 0.14 * size, RED),
        Symbol::Cup => {
            m.quad(p(-0.030, -0.018), p(0.030, -0.018), p(0.050, 0.062), p(-0.050, 0.062), 0x2A93A0);
            m.quad(front(-0.052, 0.050), front(0.052, 0.050), front(0.054, 0.066), front(-0.054, 0.066), GOLD);
            bar(m, (0.0, -0.034), (0.008, 0.018), GOLD);
            bar(m, (0.0, -0.058), (0.034, 0.009), INK);
        }
        Symbol::Tire => {
            disk(m, p(0.0, 0.0), 0.066 * size, INK);
            disk(m, front(0.0, 0.0), 0.040 * size, 0xC9D2D6);
            disk(m, front(0.0, 0.0) + Vec3::Z * 0.0015, 0.014 * size, INK);
        }
        Symbol::Flag => {
            bar(m, (-0.026, 0.004), (0.005, 0.064), INK);
            m.tri(p(-0.021, 0.066), p(-0.021, 0.008), p(0.056, 0.037), RED);
            bar(m, (0.0, -0.062), (0.052, 0.008), 0x4E9A55);
        }
        Symbol::Tee => {
            m.quad(p(-0.007, -0.070), p(0.007, -0.070), p(0.012, 0.000), p(-0.012, 0.000), 0xE08A2E);
            bar(m, (0.0, 0.004), (0.028, 0.006), 0xE08A2E);
            disk(m, p(0.0, 0.040), 0.034 * size, INK);
            disk(m, front(0.0, 0.040), 0.028 * size, 0xFFFFFF);
        }
    }
}

/// Where a symbol so many places above the middle of the glass is, as if it were on a drum.
fn on_drum(reel: usize, above: f32) -> Option<Transform> {
    let angle = above * APART;
    (angle.abs() < 1.35).then(|| Transform::from_xyz((reel as f32 - 1.0) * 0.25, angle.sin() * ROUND, 0.012).with_scale(v(1.0, angle.cos(), 1.0)))
}

/// The three reels of a machine at which nobody sits, for the middle of its glass.
pub fn still(m: &mut Shape, stops: [usize; 3]) {
    for (reel, stop) in stops.into_iter().enumerate() {
        for by in -1..=1i32 {
            let Some(at) = on_drum(reel, by as f32) else { continue };
            let mut one = Shape::new();
            one.glowing();
            symbol(&mut one, REEL[(stop as i32 + by).rem_euclid(20) as usize], Vec3::ZERO, 1.0);
            m.add(&one, at);
        }
    }
}

/// How far a reel has come so many seconds after the pull, in symbols.
fn at(reel: usize, from: u8, to: u8, age: f32) -> f32 {
    let (from, to) = (f32::from(from), f32::from(to));
    let way = (to - from).rem_euclid(20.0) + 20.0 * (1.0 + reel as f32);
    let t = (age / STOPS[reel]).clamp(0.0, 1.0);
    // It runs, and is caught within the last few symbols.
    from + way * (1.0 - (1.0 - t).powf(1.7))
}

/// A machine that is played.
struct Spins {
    play: Play,
    from: [u8; 3],
    age: f32,
    root: Entity,
    symbols: Vec<Entity>,
    lights: [Entity; 2],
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
    /// What a win lights up: its row in the list, and the line across the glass.
    row: Entity,
    line: Entity,
}

/// Every mesh that a machine needs while somebody plays it.
struct Kit {
    symbols: [Handle<Mesh>; 6],
    front: [Handle<Mesh>; 4],
    row: Handle<Mesh>,
    line: Handle<Mesh>,
    bulbs: [Handle<Mesh>; 2],
    board: Handle<Mesh>,
    ring: Handle<Mesh>,
    dozer: Handle<Mesh>,
    flag: Handle<Mesh>,
    truck: Handle<Mesh>,
    cart: Handle<Mesh>,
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
            symbols: THREE.map(|(what, _)| one(&|m| symbol(m, what, Vec3::ZERO, 1.0))),
            front: [0, 1, 2, 3].map(|kind| one(&|m| _ = m.add(&panel(kind), Transform::IDENTITY))),
            row: one(&row),
            line: one(&line),
            bulbs: [0, 1].map(|k| one(&|m| _ = m.add(&lights(k), Transform::IDENTITY))),
            board: one(&board),
            ring: one(&|m| oval(m, Vec3::ZERO, (0.108, 0.080), GOLD)),
            dozer: one(&dozer),
            truck: one(&truck),
            cart: one(&cart),
            flag: one(&|m| symbol(m, Symbol::Flag, Vec3::ZERO, 0.55)),
            finds: [0, 1, 2].map(|dig| Find::ALL.map(|what| one(&|m| find(m, what, dig)))),
        }
    }
}

/// What each machine shows now, for the words over it: how much it has just brought, and to whom.
#[derive(Resource, Default)]
pub struct Won {
    pub all: Vec<(Play, u32)>,
    /// Which machines are played, how many seconds ago the last pull was, and whether it brought anything.
    moods: Vec<(usize, f32, bool)>,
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
    let dt = time.delta_secs().min(0.05);
    for play in plays {
        // The machines of others are heard from where they are.
        let mut heard = |shot| plays_sound.write(Sound(near(shot, place(play.machine.into()).translation + Vec3::Y * 1.4, &eye)));
        let it = there.entry(play.player).or_insert_with(|| {
            let ink = MeshMaterial3d(look.ink.clone());
            let part = |mesh: &Handle<Mesh>, shown: Visibility| (Mesh3d(mesh.clone()), ink.clone(), Transform::default(), shown, NotShadowCaster, RenderLayers::layer(0));
            let root = commands.spawn((place(play.machine.into()), Visibility::default())).id();
            let glass = commands.spawn((in_front(), Visibility::default(), ChildOf(root))).id();
            commands.spawn((part(&kit.front[usize::from(play.machine) % 4], Visibility::Inherited), ChildOf(root)));
            let row = commands.spawn((part(&kit.row, Visibility::Hidden), ChildOf(root))).id();
            let line = commands.spawn((part(&kit.line, Visibility::Hidden), ChildOf(glass))).id();
            let lights = [0, 1].map(|k| commands.spawn((part(&kit.bulbs[k], Visibility::Hidden), ChildOf(glass))).id());
            let symbols = (0..15).map(|_| commands.spawn((part(&kit.symbols[0], Visibility::Hidden), ChildOf(glass))).id()).collect();
            let bunker = commands.spawn((part(&kit.board, Visibility::Hidden), ChildOf(glass))).id();
            let mut on_it = |mesh: &Handle<Mesh>| commands.spawn((part(mesh, Visibility::Hidden), ChildOf(bunker))).id();
            let (ring, dozer) = (on_it(&kit.ring), on_it(&kit.dozer));
            let (flags, finds) = ([(); 3].map(|()| on_it(&kit.flag)), [(); 3].map(|()| on_it(&kit.finds[0][0])));
            let guest = commands.spawn((part(&kit.truck, Visibility::Hidden), ChildOf(glass))).id();
            Spins { play: *play, from: play.stops, age: 60.0, root, symbols, lights, sand: None, since: 60.0, bunker, ring, dozer, flags, finds, guest, row, line }
        });
        if it.play.pull != play.pull {
            (it.from, it.play, it.age) = (it.play.stops, *play, 0.0);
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
            match pays(play.stops) {
                0 if opens(play.stops) => _ = heard(sounds::opens()),
                0 => {}
                1..15 => _ = heard(shows::coins()),
                15..70 => _ = (heard(shows::coins()), heard(shows::till())),
                times => {
                    // Everybody hears it, wherever they are.
                    *song = SONG;
                    _ = (heard(shows::coins()), heard(shows::till()));
                    let name = session.room.iter().flat_map(|r| &r.players).find(|p| p.id == play.player).map_or("", |p| p.name.trim());
                    let who = if play.player == you { "You".into() } else if name.is_empty() { "Somebody".into() } else { name.to_string() };
                    news = Some(format!("JACKPOT\n{who} won {} points", thousands(times * STAKE)));
                }
            }
            if (15..BIG).contains(&pays(play.stops)) {
                heard(sounds::honks());
            }
        }
        // Now and then a lost line is towed away, one symbol after the other.
        let lost = pays(play.stops) == 0 && !opens(play.stops);
        let truck = (lost && play.pull % 3 == 1).then(|| -0.42 + (it.age - TOWS) * TOWING).filter(|x| *x > -0.42);
        if truck.is_some() && comes(TOWS + 0.02) {
            heard(sounds::tows());
        }
        for (i, entity) in it.symbols.iter().enumerate() {
            let Ok((mut place, mut shown, mut mesh)) = parts.get_mut(*entity) else { continue };
            let reel = i / 5;
            let now = at(reel, it.from[reel], it.play.stops[reel], it.age);
            let nearest = now.round();
            let which = nearest as i32 + i as i32 % 5 - 2;
            let to = on_drum(reel, which as f32 - now);
            shown.set_if_neq(if to.is_some() { Visibility::Inherited } else { Visibility::Hidden });
            let Some(mut to) = to else { continue };
            // The one on the line hangs on the hook, once the truck has come by.
            if let Some(x) = truck.filter(|_| which as f32 == now) {
                let hook = x - 0.155 - 0.125 * reel as f32;
                if hook > to.translation.x {
                    let swings = (it.age * 9.0 + reel as f32).sin();
                    to = Transform::from_xyz(hook, 0.012 + swings * 0.006, 0.030).with_scale(edge(hook) * 0.8).with_rotation(Quat::from_rotation_z(swings * 0.10));
                }
            }
            place.set_if_neq(to);
            let what = REEL[which.rem_euclid(20) as usize];
            let kind = &kit.symbols[THREE.iter().position(|t| t.0 == what).unwrap_or(0)];
            if mesh.0 != *kind {
                mesh.0 = kind.clone();
            }
        }
        // The bunker.
        if it.sand != play.bunker {
            // Whoever comes later is told how it stands, and need not see it happen again.
            it.since = if it.age > 50.0 { 60.0 } else { 0.0 };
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
        let open = it.sand.filter(|_| it.age > SEEN + 0.6);
        set(it.bunker, open.map(|_| Transform::from_xyz(0.0, 0.0, 0.024)), None);
        if let Some(sand) = open {
            let picked = sand.picked.map(|(trap, _)| usize::from(trap));
            set(it.ring, picked.or(mine).map(|i| Transform::from_translation(trap(i) + Vec3::Z * 0.004)), None);
            // From its corner over the grass, then down to the trap.
            let there = picked.map_or(0.0, |_| (it.since / DRIVES).min(1.0));
            let digs = picked.map_or(0.0, |_| ((it.since - DRIVES) / (FOUND - DRIVES)).clamp(0.0, 1.0));
            let goal = picked.map_or(HOME, |i| trap(i) + v(-0.055, 0.072, 0.0));
            let shakes = (digs * PI * 6.0).sin() * 0.006 * f32::from(digs < 1.0);
            let dozer = HOME.lerp(goal, there * there * (3.0 - 2.0 * there)) + v(digs * 0.05, shakes, 0.024);
            set(it.dozer, Some(Transform::from_translation(dozer).with_rotation(Quat::from_rotation_z(-0.22 * (digs * PI).sin()))), None);
            for i in 0..3 {
                let at = if Some(i) == picked { FOUND } else { OTHERS };
                let found = sand.picked.filter(|_| it.since > at).map(|(_, finds)| finds[i]);
                let grows = ((it.since - at) / 0.18).clamp(0.05, 1.0) * if Some(i) == picked { 1.0 } else { 0.62 };
                set(it.flags[i], found.is_none().then(|| Transform::from_translation(trap(i) + v(0.0, 0.035, 0.008))), None);
                let kind = found.and_then(|f| Some(&kit.finds[usize::from(sand.dig) % 3][Find::ALL.iter().position(|a| *a == f)?]));
                set(it.finds[i], found.map(|_| Transform::from_translation(trap(i) + Vec3::Z * 0.030).with_scale(Vec3::splat(grows))), kind);
            }
        }
        digs |= open.is_some() && play.player == you;
        let laps = it.age - SEEN;
        if let Some(x) = truck {
            let bump = (it.age * 21.0).sin() * 0.002;
            set(it.guest, Some(Transform::from_xyz(x, bump, 0.034).with_scale(edge(x))), Some(&kit.truck));
        } else if (0.0..LAPS).contains(&laps) && pays(play.stops) >= 15 {
            // Donuts, as well as a golf cart can.
            let a = laps / LAPS * TAU * 2.0;
            let grows = (laps.min(LAPS - laps) / 0.25).clamp(0.05, 1.0);
            let turn = Quat::from_rotation_z((-a.sin() * 0.30) + (it.age * 23.0).sin() * 0.03);
            let faces = if a.sin() > 0.0 { -1.0 } else { 1.0 };
            set(it.guest, Some(Transform::from_xyz(a.cos() * 0.25, a.sin() * 0.135, 0.034).with_rotation(turn).with_scale(v(faces * grows, grows, 1.0))), Some(&kit.cart));
        } else {
            set(it.guest, None, None);
        }
        // What the bunker brought is said when it closes.
        let brings = pays(it.play.stops) * STAKE;
        let fresh = brings > 0 && (SEEN..SEEN + 4.0).contains(&it.age);
        if fresh {
            won.all.push((it.play, brings));
        }
        let good = brings > 0 || opens(it.play.stops);
        // Three of a kind have a row of their own in the list.
        let shines = good && (SEEN..SEEN + 4.0).contains(&it.age);
        let shown = it.play.stops.map(|s| REEL[usize::from(s) % REEL.len()]);
        let which = THREE.iter().position(|(what, _)| shown == [*what; 3]).filter(|_| shines);
        set(it.row, which.map(|i| Transform::from_translation(cell(i) + v(0.135, 0.0, -0.0025))), None);
        set(it.line, shines.then_some(Transform::IDENTITY), None);
        won.moods.push((usize::from(it.play.machine), it.age, good));
        // The two halves take turns, each once a second.
        let on = (it.age * 2.0) as usize % 2;
        for (k, light) in it.lights.iter().enumerate() {
            if let Ok((_, mut shown, _)) = parts.get_mut(*light) {
                shown.set_if_neq(if fresh && on == k { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
    interlude.set_if_neq(if *song > 0.0 { Interlude::Jackpot } else if digs { Interlude::Bunker } else { Interlude::None });
    if let Some(text) = news {
        game.callouts.push(Callout::new(Kind::News, text, 4.0));
    }
}

/// Whatever drives over the glass gets narrow at its edges, as if it went around a corner.
fn edge(x: f32) -> Vec3 {
    v(((0.365 - x.abs()) / 0.07).clamp(0.02, 1.0), 1.0, 1.0)
}

/// The tow truck from the side, to the right. What it tows hangs to the left of it.
fn truck(m: &mut Shape) {
    let mut cube = |x: (f32, f32), y: (f32, f32), z: f32, color: Rgb| _ = m.quad(v(x.0, y.0, z), v(x.1, y.0, z), v(x.1, y.1, z), v(x.0, y.1, z), color);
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
    m.quad(v(-0.110, 0.074, 0.003), v(-0.098, 0.066, 0.003), v(0.012, -0.004, 0.003), v(-0.006, -0.004, 0.003), GOLD);
    m.quad(v(-0.110, 0.018, 0.003), v(-0.103, 0.018, 0.003), v(-0.103, 0.072, 0.003), v(-0.110, 0.072, 0.003), INK);
    for x in [-0.052, 0.066] {
        disk(m, v(x, -0.046, 0.003), 0.024, INK);
        disk(m, v(x, -0.046, 0.004), 0.011, 0xC9D2D6);
    }
}

/// A golden golf cart from the side, to the right, with somebody in it who can't believe it.
fn cart(m: &mut Shape) {
    let mut cube = |x: (f32, f32), y: (f32, f32), z: f32, color: Rgb| _ = m.quad(v(x.0, y.0, z), v(x.1, y.0, z), v(x.1, y.1, z), v(x.0, y.1, z), color);
    cube((-0.080, 0.084), (-0.046, 0.006), 0.0, INK);
    cube((-0.074, 0.078), (-0.040, 0.000), 0.001, GOLD);
    cube((-0.058, -0.052), (0.0, 0.080), 0.0, INK);
    cube((0.046, 0.052), (0.0, 0.080), 0.0, INK);
    cube((-0.078, 0.066), (0.076, 0.092), 0.001, CREAM);
    cube((-0.046, -0.010), (0.0, 0.034), 0.001, PALM);
    cube((0.068, 0.079), (-0.018, -0.006), 0.002, LIGHT);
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
    glass() * Transform::from_xyz(0.0, 0.0, 0.035)
}

/// The middle of the list over the glass, and where each of its six rows begins.
const LIST: Vec3 = Vec3::new(0.0, 1.98, -0.168);

fn cell(i: usize) -> Vec3 {
    LIST + v(-0.34 + (i % 2) as f32 * 0.36, 0.125 - (i / 2) as f32 * 0.125, 0.006)
}

/// Behind the row that has won.
fn row(m: &mut Shape) {
    signs::sheet(m, Vec3::ZERO, (0.352, 0.114), Corner::Round(0.02), 0xA8322E);
    signs::rim(m, Vec3::Z * 0.0045, (0.352, 0.114), Corner::Round(0.02), 0.0, 0.008, GOLD);
}

/// Above and below the symbols that count, so that they can still be seen.
fn line(m: &mut Shape) {
    for y in [-0.083, 0.083] {
        m.quad(v(-0.372, y - 0.006, 0.019), v(0.372, y - 0.006, 0.019), v(0.372, y + 0.006, 0.019), v(-0.372, y + 0.006, 0.019), RED);
    }
}

/// Clean reels over the painted ones, whose machine this is, and what everything brings.
fn panel(kind: usize) -> Shape {
    let who = characters::of(kind);
    let mut glass_plate = Shape::new();
    glass_plate.glowing();
    let sharp = Corner::Round(0.012);
    signs::sheet(&mut glass_plate, v(0.0, 0.0, 0.0), (0.77, 0.52), sharp, NIGHT);
    for reel in 0..3 {
        signs::sheet(&mut glass_plate, v((reel as f32 - 1.0) * 0.25, 0.0, 0.006), (0.225, 0.445), sharp, 0xFFF6E0);
    }
    // The line that counts.
    for side in [-1.0f32, 1.0] {
        let x = side * 0.383;
        let (a, b, c) = (v(x, 0.028, 0.008), v(x, -0.028, 0.008), v(x - side * 0.034, 0.0, 0.008));
        if side > 0.0 { glass_plate.tri(a, c, b, RED) } else { glass_plate.tri(b, c, a, RED) };
    }
    for (x, y) in around() {
        disk(&mut glass_plate, v(x, y, 0.010), 0.011, 0xB07A3A);
    }
    // Its name between the list and the reels, as the list covers the painted one, and its color below them.
    let mut strip = |y: f32, high: f32, color: Rgb| signs::sheet(&mut glass_plate, v(0.0, y, -0.012), (0.80, high), Corner::Round(0.014), color);
    strip(0.317, 0.118, who.glow);
    strip(-0.310, 0.100, signs::fade(who.body, who.trim, 0.25));
    signs::sheet(&mut glass_plate, v(0.0, 0.317, -0.009), (0.784, 0.102), Corner::Round(0.012), 0x2B2140);
    write(&mut glass_plate, Face::Slab, who.name, v(0.0, 0.317, -0.006), 0.082, 0.72, who.glow);
    let mut m = Shape::new();
    m.add(&glass_plate, in_front());
    m.glowing();
    let top = LIST;
    signs::sheet(&mut m, top, (0.80, 0.42), Corner::Round(0.02), GOLD);
    signs::sheet(&mut m, top + Vec3::Z * 0.003, (0.77, 0.39), Corner::Round(0.015), 0x2B2140);
    for (i, (what, times)) in THREE.into_iter().enumerate() {
        let cell = cell(i);
        for k in 0..3 {
            symbol(&mut m, what, cell + v(k as f32 * 0.058, 0.0, 0.0), 0.36);
        }
        // The flags bring what is dug up.
        let (text, color) = if what == Symbol::Flag { ("BONUS".into(), GOLD) } else { (thousands(times * STAKE), LIGHT) };
        write(&mut m, Face::Slab, &text, cell + v(0.240, 0.0, 0.0), 0.062, 0.125, color);
    }
    m
}

/// Where the bulbs around the glass are.
fn around() -> impl Iterator<Item = (f32, f32)> {
    let across = (0..10).flat_map(|i| [(-0.36 + i as f32 * 0.08, 0.248), (-0.36 + i as f32 * 0.08, -0.248)]);
    let down = (0..5).flat_map(|i| [(-0.376, 0.16 - i as f32 * 0.08), (0.376, 0.16 - i as f32 * 0.08)]);
    across.chain(down)
}

/// Every other bulb around the glass, for a win.
fn lights(which: usize) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    for (i, (x, y)) in around().enumerate() {
        if (i / 2 + i) % 2 == which {
            disk(&mut m, v(x, y, 0.020), 0.017, GOLD);
        }
    }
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
const HOME: Vec3 = Vec3::new(-0.285, 0.105, 0.0);

fn trap(i: usize) -> Vec3 {
    v((i as f32 - 1.0) * 0.235, -0.085, 0.0)
}

fn oval(m: &mut Shape, at: Vec3, (w, h): (f32, f32), color: Rgb) {
    let mut round = Shape::new();
    round.glowing();
    disk(&mut round, Vec3::ZERO, 1.0, color);
    m.add(&round, Transform::from_translation(at).with_scale(v(w, h, 1.0)));
}

/// Covers the reels: grass, three traps and what it is called.
fn board(m: &mut Shape) {
    signs::sheet(m, Vec3::ZERO, (0.745, 0.480), Corner::Round(0.03), GOLD);
    signs::sheet(m, Vec3::Z * 0.002, (0.725, 0.460), Corner::Round(0.024), 0x2F8A57);
    // Mown in stripes.
    for i in 0..3 {
        let x = -0.24 + i as f32 * 0.24;
        m.quad(v(x - 0.06, -0.228, 0.003), v(x + 0.06, -0.228, 0.003), v(x + 0.06, 0.05, 0.003), v(x - 0.06, 0.05, 0.003), 0x389A63);
    }
    signs::sheet(m, v(0.0, 0.190, 0.004), (0.70, 0.062), Corner::Round(0.012), 0x2B2140);
    write(m, Face::Deco, "THE BUNKER", v(0.0, 0.190, 0.007), 0.052, 0.62, GOLD);
    for i in 0..3 {
        oval(m, trap(i) + Vec3::Z * 0.006, (0.099, 0.072), 0xC08A4A);
        oval(m, trap(i) + v(0.0, -0.004, 0.008), (0.089, 0.062), 0xF0D29A);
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
            write(m, Face::Slab, "OLD BOOT", v(0.0, -0.044, 0.002), 0.030, 0.15, INK);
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
                m.tri(c + way * 0.030 - side, c + way * 0.058, c + way * 0.030 + side, LIGHT);
            }
            disk(m, v(0.0, 0.022, 0.001), 0.035, INK);
            disk(m, v(0.0, 0.022, 0.002), 0.030, GOLD);
            for (x, y) in [(-0.010, 0.030), (0.008, 0.034), (0.0, 0.018), (0.014, 0.020), (-0.012, 0.012)] {
                disk(m, v(x, y, 0.004), 0.004, 0xB87A1E);
            }
        }
    }
    write(m, Face::Slab, &format!("+{}", thousands(brings)), v(0.0, -0.044, 0.004), 0.046, 0.14, INK);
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
    let at = if lever { characters::lever_at() } else { v(0.0, if machine % 4 == 3 { 2.24 } else { 2.26 }, -0.40) };
    place(machine) * Transform::from_translation(at)
}

fn figures(time: Res<Time<Real>>, game: Res<Game>, won: Res<Won>, mut all: Query<(&Part, &mut Transform)>, mut stools: Query<(&mut Pulled, &mut Transform), Without<Part>>) {
    // Nobody sees them from the lot.
    if game.world.road != Road::Casino || !game.world.foot.is_some_and(|f| f.s > casino::FRONT - 12.0) {
        return;
    }
    for (mut it, mut place) in &mut stools {
        let to = f32::from(won.moods.iter().any(|m| m.0 == it.machine));
        if it.out != to {
            it.out += (to - it.out).clamp(-time.delta_secs() * 4.0, time.delta_secs() * 4.0);
            *place = stool_at(it.machine, it.out);
        }
    }
    let t = time.elapsed_secs();
    for (part, mut place) in &mut all {
        let mood = won.moods.iter().find(|m| m.0 == part.machine);
        let home = part_at(part.machine, part.lever);
        let to = if part.lever {
            // Pulled once, and it goes back by itself.
            let age = mood.map_or(60.0, |m| m.1);
            let pulled = if age < 0.22 { age / 0.22 } else { (1.0 - (age - 0.22) / 0.35).max(0.0) };
            home * Transform::from_rotation(Quat::from_rotation_x(-0.18 + 0.85 * pulled))
        } else {
            let own = t + part.machine as f32 * 1.7;
            let since = mood.map_or(60.0, |m| m.1) - SEEN;
            let good = mood.is_some_and(|m| m.2);
            let over = (since / 2.4).clamp(0.0, 1.0);
            // Its moods come and go, and in between it only looks around.
            let mood = if (0.0..2.4).contains(&since) { (over * PI).sin() } else { 0.0 };
            let idle = Quat::from_rotation_y((own * 2.2).sin() * 0.22) * Quat::from_rotation_z((own * 2.6).sin() * 0.02);
            let hop = Vec3::Y * if good { (over * PI * 4.0).sin().abs() * 0.09 * mood } else { 0.0 };
            let turn = if good && since > 0.0 { Quat::from_rotation_y(over * TAU) } else { Quat::from_rotation_x(0.30 * mood * f32::from(!good)) };
            home * Transform::from_translation(hop).with_rotation(idle * turn)
        };
        place.set_if_neq(to);
    }
}
