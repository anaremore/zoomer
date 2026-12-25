//! The 19th Floor Tee: golf balls from the roof of The Loft at the roofs of its neighbors. Where a ball flies follows
//! from how it was hit, so everybody is only told that. Nothing is won but a place on the board. Alone it needs no server.

use std::{collections::HashMap, sync::LazyLock};

use protocol::tees::{Drive, Shot};
use sim::{Phase, rooftop::{BOARD, MATS, MATS_AT}};

use super::{*, city::{GONDOLA, NEIGHBORS, TARGETS, Target}};
use crate::{
    audio::{Play, UiSound, range as sounds, shots::Shot as Sound},
    binds::{Action, Names},
    callouts::{Callout, Kind},
    clips::{Cast, Told},
    film::{Named, hide_names},
    input::Controls,
    net::{Request, Session, Status},
    people::{moves, rig::{Frame, Pose}},
    scene::{Draw, Eye, Look},
    settings::PLAYER_COLORS,
};

/// How far to each side one can aim.
const WIDE: f32 = 0.73;
/// How fast the slowest and the fastest ball are, and how steep.
const FAST: (f32, f32) = (17.0, 54.0);
const STEEP: (f32, f32) = (0.48, 0.63);
const GRAVITY: f32 = 9.81;
/// How long the bar takes to the top, and all of a swing.
const RISES: f32 = 1.25;
const SWING: f32 = 1.5;
/// From the moment somebody swings until the ball is gone: for others, who saw nothing of it before, and for oneself.
const LATE: f32 = 0.55;
const SOON: f32 = 0.12;
/// How long somebody must have been quick to share a hit with somebody else.
const SHARED: f32 = 3.0;
/// How long what was hit shows it.
pub const SHOWS: f32 = 1.8;

/// Where a ball lies on its mat.
fn tee(mat: usize) -> Vec3 {
    v(MATS[mat % MATS.len()] - 0.35, 0.10, -MATS_AT)
}

fn way(aim: f32) -> Vec3 {
    v(aim.sin(), 0.0, -aim.cos())
}

fn aim(drive: &Drive) -> f32 {
    f32::from(drive.aim) / 127.0 * WIDE
}

fn flight(from: Vec3, aim: f32, power: f32, t: f32) -> Vec3 {
    let (speed, steep) = (mix(FAST.0, FAST.1, power), mix(STEEP.0, STEEP.1, power));
    from + way(aim) * speed * steep.cos() * t + Vec3::Y * (speed * steep.sin() * t - GRAVITY * t * t / 2.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Target(usize),
    Roof,
    Street,
}

/// Where a ball comes down, and after how many seconds. `clock` is when it leaves.
fn lands(from: Vec3, aim: f32, power: f32, clock: f32) -> (f32, What, Vec3) {
    const STEP: f32 = 1.0 / 120.0;
    for i in 1..1800 {
        let t = i as f32 * STEP;
        let p = flight(from, aim, power, t);
        let hit = |it: &Target| {
            let c = it.middle(clock + t);
            (p.x - c.x).hypot(p.z - c.z) < it.wide && (p.y - c.y).abs() < it.high
        };
        if let Some(i) = TARGETS.iter().position(hit) {
            return (t, What::Target(i), p);
        }
        if NEIGHBORS.iter().any(|n| p.y < n.roof && (p.x - n.x).abs() < n.half.0 && (p.z - n.z).abs() < n.half.1) {
            return (t, What::Roof, p);
        }
        if p.y < city::STREET {
            return (t, What::Street, p);
        }
    }
    (15.0, What::Street, from)
}

/// A ball that somebody has hit. 0 is the player, and others are their number and one.
struct Ball {
    who: u16,
    mat: usize,
    aim: f32,
    power: f32,
    age: f32,
    /// When it leaves.
    late: f32,
    lands: (f32, What, Vec3),
    done: bool,
    parts: [Entity; 2],
}

#[derive(Default, Clone, Copy, PartialEq)]
struct Score {
    hits: u32,
    points: u32,
    streak: u32,
}

#[derive(Resource, Default)]
pub struct Golfer {
    mat: Option<usize>,
    near: f32,
    aim: f32,
    /// Seconds since the bar began to rise, and what it is then.
    rises: Option<f32>,
    /// Seconds since the last swing.
    since: f32,
    /// A drive that has not left this machine yet, and how many have.
    sends: Option<Drive>,
    held: bool,
    balls: Vec<Ball>,
    /// The last ball of each of the others that was seen.
    seen: HashMap<u8, u32>,
    scores: Vec<(u16, Score)>,
    /// Who hit something last, and how long ago.
    last: Option<(u16, f32)>,
    /// How long ago each target was hit.
    hit: [f32; 5],
    windows: u32,
    /// Which meet all of this is from: whether it is one with others, its lobby and its seed.
    meet: (bool, String, u64),
}

impl std::fmt::Display for Golfer {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} balls, board", self.balls.len())?;
        self.scores.iter().try_for_each(|(who, s)| write!(f, " {who}:{}", s.points))
    }
}

impl Golfer {
    /// Hits a ball without anybody at the keys, for pictures and tests.
    pub fn hits(&mut self, drive: Drive) {
        (self.mat, self.aim, self.near) = (Some(usize::from(drive.mat)), aim(&drive), 1.0);
        (self.rises, self.since, self.sends) = (None, 0.0, Some(drive));
    }

    pub fn plays(&self) -> bool {
        self.mat.is_some()
    }

    fn power(&self) -> f32 {
        // Up, down again, and once more.
        self.rises.map_or(0.0, |t| 1.0 - ((t / RISES).rem_euclid(2.0) - 1.0).abs())
    }

    /// The camera of whoever is on a mat.
    pub fn eyes(&self, behind: Transform) -> Option<Transform> {
        let mat = self.mat.filter(|_| self.near > 0.0)?;
        let share = self.near * self.near * (3.0 - 2.0 * self.near);
        let (ball, way) = (tee(mat), way(self.aim));
        let there = Transform::from_translation(ball - way * 5.2 + Vec3::Y * 3.0).looking_at(ball + way * 26.0 + Vec3::Y * 0.2, Vec3::Y);
        Some(Transform { translation: behind.translation.lerp(there.translation, share), rotation: behind.rotation.slerp(there.rotation, share), ..behind })
    }

    /// Where a golfer stands, and how far they are in their swing. `None` is the player.
    pub fn stance(&self, who: Option<u8>) -> Option<(Transform, f32)> {
        let id = who.map_or(0, |id| u16::from(id) + 1);
        let ball = self.balls.iter().rev().find(|b| b.who == id && b.age < SWING);
        let (mat, aim) = match (who, self.mat, ball) {
            (None, Some(mat), _) => (mat, self.aim),
            (Some(_), _, Some(ball)) => (ball.mat, ball.aim),
            _ => return None,
        };
        let t = match ball {
            // Back, through, and then they look after it.
            Some(b) if b.age < b.late => if who.is_none() { 6.0 + b.age / b.late } else { 3.8 + 3.2 * b.age / b.late },
            Some(b) => 7.0 - 3.6 * ((b.age - b.late - 0.7) / 0.5).clamp(0.0, 1.0),
            None => 3.8 + 2.2 * self.power(),
        };
        let way = way(aim);
        let side = v(-way.z, 0.0, way.x);
        // Beside the ball, with their right to where it goes.
        let at = tee(mat).with_y(0.03) + side * 0.72;
        Some((Transform::from_translation(at).looking_to(-side, Vec3::Y), t))
    }
}

/// A golfer's body, so far in their swing.
pub fn swing(_: &Frame, t: f32) -> Pose {
    moves::perfect_swing(t / 2.0)
}

/// The club in their hands: where those are, seen from where they stand.
pub fn club(stands: &Transform, hands: Vec3, t: f32) -> Transform {
    let back = ((t - 3.8) / 2.2).clamp(0.0, 1.0);
    let hit = ((t - 6.4) / 0.6).clamp(0.0, 1.0).powi(2);
    let turn = -2.2 * back * (1.0 - hit) + 2.1 * hit;
    let down = v(turn.sin(), -turn.cos(), -0.62).normalize();
    Transform::from_translation(stands.transform_point(hands)).with_rotation(stands.rotation * Quat::from_rotation_arc(Vec3::NEG_Y, down))
}

/// Everybody's clubs, as `foot` has just drawn their hands.
#[derive(Resource, Default)]
pub struct Clubs(pub Vec<Transform>);

pub fn plugin(app: &mut App) {
    app.init_resource::<Golfer>()
        .init_resource::<Clubs>()
        .add_systems(Update, (fly, show, board).chain().after(Draw).in_set(Told))
        // Also for the credits of Movie Studio, which are written in `Draw`.
        .add_systems(Update, hide_names.after(Draw).in_set(Cast));
}

fn is_here(game: &Game) -> bool {
    game.world.road == Road::Rooftop && game.world.is_meet()
}

/// The mat that the walker could play from now.
fn free(game: &Game) -> Option<usize> {
    let w = &game.world;
    let foot = w.foot.filter(|f| f.act == sim::Act::Free && is_here(game) && w.phase == Phase::Playing && w.at_hand().is_none())?;
    sim::rooftop::mat(foot.x, foot.s)
}

pub fn prompt(game: &Game, me: &Golfer, names: Names) -> Option<String> {
    if me.plays() {
        return Some(match me.rises {
            None => format!("{} Swing   {} Aim   {} Leave", names.taps(), names.sides(), names.hint(Action::Door)),
            Some(_) => format!("{} Hit it", names.taps()),
        });
    }
    free(game).map(|_| format!("{} Tee up", names.hint(Action::Door)))
}

/// Reads what the player wants. Runs after the controls, and takes them from the walker.
pub fn play(time: Res<Time<Real>>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, (game, session): (Res<Game>, Res<Session>), mut c: ResMut<Controls>, mut me: ResMut<Golfer>, mut sounds: MessageWriter<UiSound>) {
    let dt = time.delta_secs().min(0.1);
    let me = &mut *me;
    if me.plays() && (!is_here(&game) || game.world.foot.is_none() || game.world.phase != Phase::Playing || session.watching) {
        (me.mat, me.rises) = (None, None);
    }
    let step = dt / 0.45;
    me.near = (me.near + if me.plays() { step } else { -step }).clamp(0.0, 1.0);
    me.since += dt;
    if game.hands_off || game.paused {
        return;
    }
    if !me.plays() {
        if c.newly(Action::Door) && !session.watching && let Some(mat) = free(&game) {
            c.drive.door = false;
            // Whoever comes with their foot on the gas doesn't swing yet.
            (me.mat, me.aim, me.rises, me.since, me.held) = (Some(mat), 0.0, None, 60.0, c.raw.throttle > 0.5);
            sounds.write(UiSound::Confirm);
        }
        return;
    }
    c.sits = true;
    // On foot only `raw` knows about pedals and steering.
    c.drive = sim::Input::default();
    if c.newly(Action::Door) {
        (me.mat, me.rises) = (None, None);
        sounds.write(UiSound::Back);
        return;
    }
    me.aim = (me.aim + c.raw.steer * dt * if me.rises.is_some() { 0.12 } else { 0.55 }).clamp(-WIDE, WIDE);
    // The gas does it too, for those whose hands are on a wheel.
    let gas = c.raw.throttle > 0.5;
    let taps = c.confirm || keys.just_pressed(KeyCode::Space) || mouse.just_pressed(MouseButton::Left) || gas && !me.held;
    me.held = gas;
    if let Some(t) = &mut me.rises {
        *t += dt;
    }
    if !taps || me.since < SWING {
        return;
    }
    if me.rises.is_none() {
        me.rises = Some(0.0);
        sounds.write(UiSound::Move);
        return;
    }
    let drive = Drive { mat: me.mat.unwrap_or(0) as u8, aim: (me.aim / WIDE * 127.0).round() as i8, power: (me.power() * 255.0).round() as u8 };
    (me.rises, me.since, me.sends) = (None, 0.0, Some(drive));
}

/// Hits the balls, lets them fly, and says what became of them.
#[allow(clippy::too_many_arguments)]
fn fly(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (mut game, session, look): (ResMut<Game>, Res<Session>, Option<Res<Look>>),
    mut me: ResMut<Golfer>,
    mut meshes: ResMut<Assets<Mesh>>,
    eye: Query<&Transform, (With<Eye>, Without<Mesh3d>)>,
    (mut requests, mut play): (MessageWriter<Request>, MessageWriter<Play>),
    mut places: Query<&mut Transform, (With<Mesh3d>, Without<Eye>)>,
    mut made: Local<Option<HashMap<Rgb, [Handle<Mesh>; 2]>>>,
) {
    let me = &mut *me;
    if !is_here(&game) {
        if !me.balls.is_empty() || !me.scores.is_empty() || !me.seen.is_empty() {
            for ball in me.balls.drain(..) {
                ball.parts.into_iter().for_each(|p| commands.entity(p).despawn());
            }
            *me = Golfer::default();
        }
        me.hit = [60.0; 5];
        return;
    }
    let (Some(look), Some(eye)) = (look, eye.iter().next()) else { return };
    let dt = if game.paused { 0.0 } else { time.delta_secs().min(0.05) };
    let clock = game.world.tick as f32 / sim::TICK_RATE as f32;
    let online = session.status == Status::Playing;
    // The next meet of the same lobby begins anew, and everybody counts from one again.
    let code = session.room.as_ref().map_or("", |r| &r.code);
    if (me.meet.0, me.meet.1.as_str(), me.meet.2) != (online, code, game.seed) {
        me.meet = (online, code.into(), game.seed);
        for ball in me.balls.drain(..) {
            ball.parts.into_iter().for_each(|p| commands.entity(p).despawn());
        }
        me.seen.clear();
        me.scores.clear();
        (me.last, me.windows) = (None, 0);
    }
    let mut new: Vec<(u16, Drive, f32)> = me.sends.take().map(|d| (0, d, SOON)).into_iter().collect();
    if online {
        if let Some((_, drive, _)) = new.first() {
            requests.write(Request::Tee(*drive));
        }
        if let Some(room) = &session.room {
            for Shot { player, count, drive } in room.tees.iter().copied().filter(|s| s.player != room.you) {
                // Whoever comes later has missed the ones before.
                if me.seen.insert(player, count).map_or(count == 1, |old| old != count) {
                    new.push((u16::from(player) + 1, drive, LATE));
                }
            }
        }
    }
    let made = made.get_or_insert_default();
    let colors = |who: u16| match who {
        0 => look.ball,
        id => session.room.iter().flat_map(|r| &r.players).find(|p| u16::from(p.id) + 1 == id).map_or(CREAM, |p| PLAYER_COLORS[usize::from(p.color) % PLAYER_COLORS.len()].1),
    };
    for (who, drive, late) in new {
        let color = colors(who);
        let [ball, tail] = made.entry(color).or_insert_with(|| [meshes.add(ball(color).build()), meshes.add(tail(color).build())]).clone();
        let ink = MeshMaterial3d(look.ink.clone());
        let hidden = Transform::from_scale(Vec3::ZERO);
        let parts = [ball, tail].map(|m| commands.spawn((Mesh3d(m), ink.clone(), hidden, bevy::light::NotShadowCaster)).id());
        let (mat, aim, power) = (usize::from(drive.mat), aim(&drive), f32::from(drive.power) / 255.0);
        me.balls.push(Ball { who, mat, aim, power, age: 0.0, late, lands: lands(tee(mat), aim, power, clock + late), done: false, parts });
    }
    for since in &mut me.hit {
        *since += dt;
    }
    if let Some(last) = &mut me.last {
        last.1 += dt;
    }
    let mut news = Vec::new();
    let mut heard = |shot: Sound, at: Vec3, loud: f32| {
        let to = (at - eye.translation).normalize_or_zero();
        play.write(Play(shot.placed(to.dot(*eye.right()) * 0.7, loud)));
    };
    for ball in &mut me.balls {
        let before = ball.age;
        ball.age += dt;
        let from = tee(ball.mat);
        if before < ball.late && ball.age >= ball.late {
            let away = from.distance(eye.translation);
            heard(sounds::crack(), from, 1.0 / (1.0 + (away / 12.0).powi(2)));
        }
        let t = ball.age - ball.late;
        let at = |t: f32| flight(from, ball.aim, ball.power, t);
        let (end, what, there) = ball.lands;
        if t >= end && !ball.done {
            ball.done = true;
            let mine = ball.who == 0;
            let quiet = if mine { 1.0 } else { 0.45 };
            let score = match me.scores.iter().position(|s| s.0 == ball.who) {
                Some(i) => &mut me.scores[i].1,
                None => {
                    me.scores.push((ball.who, Score::default()));
                    &mut me.scores.last_mut().expect("just added").1
                }
            };
            match what {
                What::Target(i) => {
                    let it = &TARGETS[i];
                    score.streak += 1;
                    score.hits += 1;
                    score.points += it.points;
                    me.hit[i] = 0.0;
                    heard([sounds::chime, sounds::bong, sounds::bell, sounds::fanfare, sounds::splash][i](), there, 0.9 * quiet);
                    if mine {
                        let more = if score.streak > 2 { format!("   {} in a row", score.streak) } else { String::new() };
                        news.push(Callout::new(Kind::Golf, format!("{}\n{} for the board{more}", it.says, it.points), 2.6));
                    }
                    if me.last.is_some_and(|(who, ago)| who != ball.who && ago < SHARED) {
                        news.push(Callout::new(Kind::News, "GROUP EAGLE\nTwo hits, three seconds, no plan", 3.0));
                    }
                    me.last = Some((ball.who, 0.0));
                }
                What::Roof => {
                    score.streak = 0;
                    heard(sounds::tock(), there, 0.55 * quiet);
                }
                What::Street => {
                    score.streak = 0;
                    heard(sounds::alarm(), there, 0.8 * quiet);
                    if mine {
                        me.windows += 1;
                        const SAYS: [&str; 5] = ["FORE!\nTwelve floors too late", "OUT OF BOUNDS\nAnd into traffic", "FOUND A CAR\nIt has an alarm", "LONG WAY DOWN\nNobody saw anything", "LOST BALL\nIt's a big city"];
                        news.push(Callout::new(Kind::Trouble, SAYS[me.windows as usize % SAYS.len()], 2.2));
                    }
                }
            }
        }
        // On the last bit the ball hops off the roof it has hit, and then nobody looks for it.
        let after = t - end;
        let place = match what {
            _ if t < 0.0 => Transform::from_translation(from),
            _ if after < 0.0 => Transform::from_translation(at(t)),
            What::Roof if after < 0.9 => {
                let hop = (after / 0.45).fract();
                Transform::from_translation(there + way(ball.aim) * after * 6.0 + Vec3::Y * hop * (1.0 - hop) * if after < 0.45 { 9.0 } else { 3.0 })
            }
            _ => Transform::from_scale(Vec3::ZERO),
        };
        // Further off it is drawn larger, or nobody would see it.
        let away = place.translation.distance(eye.translation);
        let size = (0.05f32).max(away * 0.0042);
        if let Ok(mut it) = places.get_mut(ball.parts[0]) {
            *it = place.with_scale(if place.scale == Vec3::ZERO { Vec3::ZERO } else { Vec3::splat(size) });
        }
        if let Ok(mut it) = places.get_mut(ball.parts[1]) {
            let long = t.clamp(0.0, 0.32);
            *it = if t > 0.02 && after < 0.0 {
                let (a, b) = (at(t - long), at(t));
                Transform::from_translation(b).with_rotation(Quat::from_rotation_arc(Vec3::Z, (a - b).normalize_or(Vec3::Z))).with_scale(v(size, size, a.distance(b)))
            } else {
                Transform::from_scale(Vec3::ZERO)
            };
        }
    }
    me.balls.retain(|b| {
        let stays = b.age < b.late + b.lands.0 + 1.2 || b.age < SWING;
        if !stays {
            b.parts.into_iter().for_each(|p| commands.entity(p).despawn());
        }
        stays
    });
    for it in news {
        game.callouts.push(it);
    }
}

fn ball(color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.glowing().sphere(Vec3::ZERO, Vec3::ONE, (6, 8), |i, _| if i == 3 { color } else { 0xFFFFFF });
    m
}

/// A point that gets thinner away from the ball, one long.
fn tail(color: Rgb) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    for i in 0..6 {
        let p = |i: i32| v((i as f32 / 6.0 * TAU).cos() * 0.75, (i as f32 / 6.0 * TAU).sin() * 0.75, 0.0);
        m.tri(p(i + 1), p(i), Vec3::Z, color).tri(p(i), p(i + 1), Vec3::Z, color);
    }
    m
}

// ------------------------------------------------------------------- What one sees

#[derive(Component)]
pub enum Part {
    /// The bar beside the ball, what is in it, the arrow, and a ball that waits on its tee.
    Bar,
    Fill,
    Arrow,
    Waits,
    Club(usize),
    /// Moves with the targets: where it is when nothing happens.
    Goal(usize, Transform),
    /// Comes up when that one is hit.
    Cheer(usize, Transform),
    Board(String),
    /// Who has those points, apart from the rest so that clips can go without.
    Names(String),
}

/// The same every time, and a lot of balls to hit for it.
pub static NEEDED: LazyLock<[f32; 5]> = LazyLock::new(needed);

/// How much is needed for each target, if one aims right.
fn needed() -> [f32; 5] {
    std::array::from_fn(|i| {
        let (from, it) = (tee(1), &TARGETS[i]);
        let to = v(it.x, 0.0, it.z) - from.with_y(0.0);
        let aim = to.x.atan2(-to.z);
        let good: Vec<f32> = (0..=100).map(|k| k as f32 / 100.0).filter(|p| {
            // The one that moves is where it is in the middle of its way.
            let (_, what, _) = lands(from, aim, *p, -3.7);
            what == What::Target(i)
        }).collect();
        if good.is_empty() { 1.0 } else { good.iter().sum::<f32>() / good.len() as f32 }
    })
}

const TALL: f32 = 1.5;

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: &Ground) {
    let mut part = |shape: Shape, place: Transform, part: Part| {
        commands
            .spawn((tag.clone(), Mesh3d(meshes.add(shape.build())), MeshMaterial3d(ink.clone()), place, bevy::light::NotShadowCaster))
            .insert_if(Named, || matches!(part, Part::Names(_)))
            .insert(part);
    };
    let hidden = Transform::from_scale(Vec3::ZERO);
    let mut bar = Shape::new();
    signs::board(&mut bar, v(0.0, TALL / 2.0, 0.0), (0.34, TALL + 0.16), Corner::Round(0.08), (0.06, 0.035), BRASS, IRON);
    let needed = *NEEDED;
    for (i, power) in needed.into_iter().enumerate() {
        let y = power * TALL;
        bar.glowing().quad(v(0.17, y - 0.012, 0.01), v(0.24, y - 0.012, 0.01), v(0.24, y + 0.012, 0.01), v(0.17, y + 0.012, 0.01), GOLD);
        // Some are nearly as far as others: those stand side by side.
        let beside = needed[..i].iter().filter(|p| (*p - power).abs() * TALL < 0.26).count();
        let at = v(0.40 + beside as f32 * 0.27, y, 0.01);
        signs::disk(&mut bar, at, 0.125, 0x2B3A46);
        signs::disk(&mut bar, at + Vec3::Z * 0.004, 0.108, 0xC8583A);
        write(&mut bar, Face::Fat, ["1", "2", "3", "4", "5"][i], at + Vec3::Z * 0.008, 0.19, 0.2, CHALK);
        bar.lit();
    }
    part(bar, hidden, Part::Bar);
    let mut fill = Shape::new();
    fill.glowing().quad(v(-0.10, 0.0, 0.012), v(0.10, 0.0, 0.012), v(0.10, 1.0, 0.012), v(-0.10, 1.0, 0.012), GOLD);
    part(fill, hidden, Part::Fill);
    let mut arrow = Shape::new();
    arrow.glowing();
    for i in 0..4 {
        let z = -0.7 - i as f32 * 0.62;
        for side in [-1.0f32, 1.0] {
            let (a, b) = (v(side * 0.16, 0.0, z), v(0.0, 0.0, z - 0.22));
            let (c, d) = (b + Vec3::NEG_Z * 0.09, a + Vec3::NEG_Z * 0.09);
            if side > 0.0 { arrow.quad(a, d, c, b, CHALK) } else { arrow.quad(b, c, d, a, CHALK) };
        }
    }
    part(arrow, hidden, Part::Arrow);
    let mut waits = Shape::new();
    waits.sphere(Vec3::ZERO, Vec3::splat(0.045), (6, 8), |_, _| 0xFFFFFF).rod(v(0.0, -0.045, 0.0), v(0.0, -0.09, 0.0), 0.012, 5, GOLD);
    part(waits, hidden, Part::Waits);
    for i in 0..sim::PLAYERS {
        let mut club = Shape::new();
        club.rod(v(0.0, 0.14, 0.0), v(0.0, -0.12, 0.0), 0.018, 6, IRON).rod(v(0.0, -0.12, 0.0), v(0.0, -0.94, 0.0), 0.009, 5, 0xC9D2D6).cube(v(0.0, -0.96, -0.05), v(0.05, 0.06, 0.13), BRASS);
        part(club, hidden, Part::Club(i));
    }
    for (i, shape, place) in city::goals() {
        part(shape, place, Part::Goal(i, place));
    }
    for (i, shape, place) in city::cheers() {
        part(shape, hidden, Part::Cheer(i, place));
    }
    let place = stand(BOARD.x, 0.0, BOARD.s, 0.0);
    part(numbers(&[], 0), place, Part::Board(String::new()));
    part(who(&[]), place, Part::Names(String::new()));
}

fn show(game: Res<Game>, me: Res<Golfer>, clubs: Res<Clubs>, mut parts: Query<(&Part, &mut Transform)>) {
    if !is_here(&game) {
        return;
    }
    let clock = game.world.tick as f32 / sim::TICK_RATE as f32;
    let hidden = Transform::from_scale(Vec3::ZERO);
    let aims = me.mat.filter(|_| me.near > 0.6).map(|mat| Transform::from_translation(tee(mat)).with_rotation(Quat::from_rotation_y(-me.aim)));
    let ready = aims.filter(|_| me.since >= SWING);
    for (part, mut place) in &mut parts {
        let to = match part {
            Part::Bar => ready.map_or(hidden, |a| a * Transform::from_xyz(-1.05, 0.16, -0.7).with_rotation(Quat::from_rotation_y(0.2))),
            Part::Fill => ready.filter(|_| me.rises.is_some()).map_or(hidden, |a| {
                a * Transform::from_xyz(-1.05, 0.16, -0.7).with_rotation(Quat::from_rotation_y(0.2)).with_scale(v(1.0, (me.power() * TALL).max(0.01), 1.0))
            }),
            Part::Arrow => ready.map_or(hidden, |a| a * Transform::from_xyz(0.0, -0.05, 0.0)),
            Part::Waits => me.mat.filter(|_| me.since >= SWING || me.since < SOON).map_or(hidden, |mat| Transform::from_translation(tee(mat))),
            Part::Club(i) => clubs.0.get(*i).copied().unwrap_or(hidden),
            Part::Goal(i, home) => {
                let since = me.hit[*i];
                let shakes = (since * 14.0).sin() * (-since * 2.6).exp() * 0.09;
                let there = if *i == GONDOLA { Transform::from_translation(TARGETS[*i].middle(clock)) } else { *home };
                there * Transform::from_rotation(Quat::from_rotation_z(shakes))
            }
            Part::Cheer(i, home) => {
                let since = me.hit[*i];
                let there = if *i == GONDOLA { Transform::from_translation(TARGETS[*i].middle(clock)) * *home } else { *home };
                // Up with a bounce, and away again.
                let (a, b) = ((since * 3.4).min(1.0) - 1.0, ((SHOWS - since) * 4.0).clamp(0.0, 1.0));
                if since < SHOWS { there * Transform::from_scale(Vec3::splat(((1.0 + 2.7 * a.powi(3) + 1.7 * a.powi(2)) * b).max(0.0))) } else { hidden }
            }
            Part::Board(_) | Part::Names(_) => continue,
        };
        place.set_if_neq(to);
    }
}

/// How far in front of its post the board is written on.
const FRONT: f32 = 0.36;

/// How high up a line of it is.
fn row(i: usize) -> f32 {
    3.32 - i as f32 * 0.44
}

/// The names on the board.
fn who(lines: &[(String, Score, Rgb)]) -> Shape {
    // Those who have been here before anybody.
    const HOUSE: [&str; 4] = ["PAR", "BOGEY", "SHANK", "NOBODY"];
    let mut m = Shape::new();
    for (i, house) in HOUSE.into_iter().enumerate() {
        let (name, color) = lines.get(i).map_or((house, 0x5F6E7A), |(name, _, color)| (name.as_str(), *color));
        write(&mut m, Face::Road, name, v(-0.72, row(i), FRONT + 0.01), 0.24, 1.3, color);
    }
    m
}

/// The board with everybody's points, as the numbers on it have been turned.
fn numbers(lines: &[(String, Score, Rgb)], windows: u32) -> Shape {
    let mut m = Shape::new();
    let z = FRONT;
    write(&mut m, Face::Slab, "ROOFTOP RANGE", v(0.0, 4.02, z), 0.36, 2.9, GOLD);
    write(&mut m, Face::Road, "POINTS       IN A ROW", v(0.62, 3.66, z), 0.15, 1.7, CHALK);
    for i in 0..4 {
        let y = row(i);
        for (x, wide) in [(-0.72f32, 1.42f32), (0.42, 0.72), (1.17, 0.54)] {
            m.quad(v(x - wide / 2.0, y - 0.18, z), v(x + wide / 2.0, y - 0.18, z), v(x + wide / 2.0, y + 0.18, z), v(x - wide / 2.0, y + 0.18, z), 0x1D272F);
        }
        let Some((_, score, _)) = lines.get(i) else {
            write(&mut m, Face::Slab, "0", v(0.42, y, z + 0.01), 0.26, 0.66, 0x5F6E7A);
            write(&mut m, Face::Slab, "0", v(1.17, y, z + 0.01), 0.26, 0.48, 0x5F6E7A);
            continue;
        };
        write(&mut m, Face::Slab, &score.points.to_string(), v(0.42, y, z + 0.01), 0.26, 0.66, CHALK);
        write(&mut m, Face::Slab, &score.streak.to_string(), v(1.17, y, z + 0.01), 0.26, 0.48, GOLD);
    }
    write(&mut m, Face::Road, &format!("BALLS IN THE STREET: {windows}"), v(0.0, 1.50, z), 0.19, 2.8, CHALK);
    write(&mut m, Face::Road, "WINDOWS BROKEN: 0 (OFFICIALLY)", v(0.0, 1.20, z), 0.24, 2.9, GOLD);
    m
}

fn board(game: Res<Game>, session: Res<Session>, me: Res<Golfer>, look: Option<Res<Look>>, mut meshes: ResMut<Assets<Mesh>>, mut parts: Query<(&mut Part, &Mesh3d)>) {
    if !is_here(&game) {
        return;
    }
    let Some(look) = look else { return };
    for (mut part, mesh) in &mut parts {
        let (shown, names) = match &*part {
            Part::Board(shown) => (shown, false),
            Part::Names(shown) => (shown, true),
            _ => continue,
        };
        let mut all: Vec<_> = me.scores.clone();
        all.sort_by_key(|s| std::cmp::Reverse(s.1.points));
        let player = |who: u16| session.room.iter().flat_map(|r| &r.players).find(|p| u16::from(p.id) + 1 == who);
        let lines: Vec<(String, Score, Rgb)> = all.into_iter().take(4).map(|(who, score)| match player(who) {
            _ if who == 0 => ("YOU".into(), score, look.ball),
            Some(p) => (p.name.trim().to_uppercase(), score, PLAYER_COLORS[usize::from(p.color) % PLAYER_COLORS.len()].1),
            None => ("SOMEBODY".into(), score, CHALK),
        }).collect();
        let now = lines.iter().map(|(name, s, _)| format!("{name} {} {};", s.points, s.streak)).chain([me.windows.to_string()]).collect::<String>();
        if *shown != now {
            let shape = if names { who(&lines) } else { numbers(&lines, me.windows) };
            let _ = meshes.insert(&mesh.0, shape.build());
            *part = if names { Part::Names(now) } else { Part::Board(now) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{binds::{DEVICES, Labels}, settings::Settings};

    #[test]
    fn a_hint_names_a_button_on_every_device() {
        let (game, labels, settings) = (Game::new(default(), default(), false), Labels::default(), Settings::default());
        for (device, rises) in DEVICES.into_iter().flat_map(|d| [(d, None), (d, Some(0.5))]) {
            let me = Golfer { mat: Some(1), rises, ..default() };
            let names = Names { labels: &labels, settings: &settings, style: default(), rim: default(), device };
            let hint = prompt(&game, &me, names).unwrap();
            assert!(!hint.contains("no button"), "{device:?}: {hint}");
        }
    }

    #[test]
    fn every_target_can_be_hit_from_every_mat() {
        for mat in 0..MATS.len() {
            for (i, it) in TARGETS.iter().enumerate() {
                let from = tee(mat);
                let to = v(it.x - from.x, 0.0, it.z - from.z);
                let aim = to.x.atan2(-to.z);
                assert!(aim.abs() < WIDE, "{mat} {i}: {aim}");
                let hits = (0..=255).filter(|p| (0..20).any(|k| lands(from, aim, *p as f32 / 255.0, k as f32).1 == What::Target(i))).count();
                // Not by accident either.
                assert!((8..80).contains(&hits), "{mat} {i}: {hits} of 256");
            }
        }
    }
}
