//! The slot machine behind the cup of Risky Business. It is only for show: no strokes, no points, and nothing to bet.
//!
//! Somebody nobody sees pulls its lever after every stroke on that hole, and now and then for no reason, but never while a
//! player lines up a shot. What comes up fits what has happened, if anything has. Everybody in a match sees the same: it
//! begins on whole seconds since the hole began, and the rest follows from those and from the seed.

use bevy::light::NotShadowCaster;
use sim::{Mode, Road, TICK_RATE};

use super::{
    ground::face,
    props::{self, white_ball},
    shows::{NEAR, Within},
    *,
};
use crate::{
    film::Aside,
    Game,
    art::Ink,
    epic::puffs::{self, Puff, Puffs},
    net::Session,
    scene::{CHROME, DARK, Ground},
};

/// What is on a reel, in this order.
const BALL: u8 = 0;
const SEVEN: u8 = 1;
const LEMON_: u8 = 2;
const SKULL: u8 = 3;
const FLAG: u8 = 4;
const DUCK: u8 = 5;
const SIDES: u8 = 6;

/// Half as high as one side of a reel, and how far that is from the axle.
const HALF: f32 = 1.12;
const DEEP: f32 = HALF * 1.732;

/// Seconds from the lever to the reels, to where each of them stops, and to the end of the lights after a win.
const TURNS: f32 = 0.35;
const STOPS: [f32; 3] = [1.6, 2.4, 3.3];
/// The last one takes longer if it could still be a win.
const SUSPENSE: f32 = 0.9;
const SHOWS: f32 = 3.2;
/// Alone, the next hole is only a moment away. So a ball that is about to drop well makes it hurry.
const QUICK: [f32; 3] = [0.9, 1.1, 1.3];
/// Radians per second.
const SPEED: f32 = 15.0;

/// Why the lever is pulled, the more important the higher.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Cause {
    Nothing,
    Stroke,
    Lost,
    Under,
    Ace,
}

/// One go: the step of the hole at which it began, and what comes up.
#[derive(Clone, Copy)]
struct Go {
    at: u32,
    sides: [u8; 3],
    wins: bool,
    quick: bool,
}

impl Go {
    fn new(seed: u64, at: u32, cause: Cause) -> Self {
        let r = |k: i32| rand((seed % 9973) as i32 + k * 131, (at / TICK_RATE) as i32 + 977 * k);
        let side = |k: i32| ((r(k) * SIDES as f32) as u8).min(SIDES - 1);
        let three = |k: u8| ([k; 3], k == BALL || k == SEVEN);
        let (sides, wins) = match cause {
            Cause::Ace => three(BALL),
            Cause::Under => three(SEVEN),
            Cause::Lost => three(if r(1) < 0.5 { SKULL } else { DUCK }),
            // Once in a long while, for no reason at all.
            Cause::Nothing if r(2) < 0.03 => three(SEVEN),
            _ => {
                // So close.
                let (a, more) = (side(3), 1 + side(4) % (SIDES - 1));
                let c = (a + more) % SIDES;
                (if r(5) < 0.7 { [a, a, c] } else { [a, c, (c + 1 + side(6) % (SIDES - 1)) % SIDES] }, false)
            }
        };
        Self { at, sides, wins, quick: false }
    }

    /// When reel `k` stops.
    fn stop(&self, k: usize) -> f32 {
        if self.quick {
            return QUICK[k];
        }
        STOPS[k] + if k == 2 && self.sides[0] == self.sides[1] { SUSPENSE } else { 0.0 }
    }

    fn ends(&self) -> f32 {
        self.stop(2) + if self.wins { SHOWS } else { 0.6 }
    }

    /// How far a reel has turned after this many seconds, when it showed `last` before.
    fn turned(&self, k: usize, last: u8, t: f32) -> f32 {
        let (angle, left) = (f32::from(self.sides[k]) * TAU / f32::from(SIDES), self.stop(k) - t);
        if t < TURNS {
            f32::from(last) * TAU / f32::from(SIDES)
        } else if left > 0.0 {
            angle - SPEED * left
        } else {
            // It drops into place.
            angle + 0.16 * (left * 7.0).exp() * (left * 26.0).sin().abs()
        }
    }
}

/// What the machine is up to.
#[derive(Default)]
pub struct State {
    go: Option<Go>,
    /// What shows from the go before.
    last: [u8; 3],
    /// Why there should be another one, and from which step on.
    next: Option<(Cause, u32)>,
    /// How far this one has got, in seconds.
    seen: f32,
    /// Which hole that is about, and since when.
    hole: (usize, u32),
    /// Which balls roll, by player, which lie in a pit, and who is done.
    rolls: Vec<bool>,
    lost: Vec<bool>,
    done: Vec<bool>,
    /// Whether it has hurried already.
    hurried: bool,
    /// When it goes by itself, in steps of the hole.
    idle: u32,
}

#[derive(Component)]
pub enum Part {
    Reel(usize),
    Lever,
    /// Every other bulb of those that flash.
    Bulbs(bool),
}

pub fn run(
    game: Res<Game>,
    session: Res<Session>,
    mut air: ResMut<Puffs>,
    mut heard: MessageWriter<Wonder>,
    (mut state, mut aside): (Local<State>, Local<Aside<State>>),
    mut parts: Query<(&Part, &mut Transform, &mut Visibility)>,
) {
    aside.turn(game.film.clip(), &mut state);
    let w = &game.world;
    let Some(round) = w.putt.as_ref().filter(|_| w.road == Road::PuttPalace && w.mode == Mode::Golf && !game.paused) else { return };
    let hole = round.map();
    if theme(hole) != Theme::Casino {
        return;
    }
    let now = round.ticks(w.tick);
    let it = &mut *state;
    if it.hole != (round.hole, round.since) || now < it.go.map_or(0, |g| g.at) {
        *it = State { last: [BALL, SEVEN, LEMON_], hole: (round.hole, round.since), idle: 9 * TICK_RATE, ..default() };
    }
    let seconds = |ticks: u32| ticks as f32 / TICK_RATE as f32;

    // What has happened, to anybody.
    let room = session.room.as_ref().filter(|_| !session.remotes.is_empty());
    let mine = (w.ball.pos, w.ball.vel.x.hypot(w.ball.vel.s), w.foot.is_none().then_some((w.car.x, w.car.s, w.car.speed)));
    let guests = session.remotes.iter().map(|r| (r.ball, r.ball_speed, r.foot.is_none().then_some((r.car.x, r.car.s, r.car_speed))));
    let players: Vec<_> = std::iter::once(mine).chain(guests).collect();
    it.rolls.resize(players.len(), false);
    it.lost.resize(players.len(), false);
    let mut cause = None;
    let mut aims = false;
    for (i, &(ball, speed, car)) in players.iter().enumerate() {
        let rolls = speed > if it.rolls[i] { 0.3 } else { 1.5 };
        let lost = ball.y < -0.5 && hole.pits.iter().any(|p| p.has(ball.x, ball.s));
        if now > TICK_RATE / 2 {
            cause = cause.max((rolls && !it.rolls[i]).then_some(Cause::Stroke)).max((lost && !it.lost[i]).then_some(Cause::Lost));
        }
        (it.rolls[i], it.lost[i]) = (rolls, lost);
        aims |= !rolls && car.is_some_and(|(x, s, speed)| speed.abs() < 6.0 && (x - ball.x).hypot(s - ball.s) < 12.0);
    }
    let score = |strokes: u32| match strokes {
        1 => Some(Cause::Ace),
        n if n < hole.par => Some(Cause::Under),
        _ => None,
    };
    // In a match the server says so, to everybody.
    let cards: Vec<(bool, u32)> = match room {
        Some(room) => room.players.iter().map(|p| (usize::from(p.card.holes) > round.hole && p.card.sunk, u32::from(p.card.strokes[round.hole]))).collect(),
        None => vec![(round.sunk, round.card[round.hole])],
    };
    it.done.resize(cards.len(), false);
    for (i, &(done, strokes)) in cards.iter().enumerate() {
        if done && !it.done[i] && !it.hurried {
            cause = cause.max(score(strokes));
        }
        it.done[i] = done;
    }
    if room.is_none() && !it.hurried && sinks(w) && let Some(cause) = score(round.card[round.hole]) {
        // If the reels turn already, they go on.
        let (at, seen) = match it.go {
            Some(go) if now - go.at > TICK_RATE / 2 => (now - (TURNS * TICK_RATE as f32) as u32, TURNS),
            _ => {
                heard.write(Marvel::Lever.at(props::jackpot(hole) * v(6.0, 8.0, 0.0)));
                (now, 0.0)
            }
        };
        (it.go, it.next, it.seen) = (Some(Go { quick: true, ..Go::new(game.seed, at, cause) }), None, seen);
        it.hurried = true;
    }
    if now >= it.idle {
        it.idle = now + ((34.0 + 22.0 * rand((game.seed % 9973) as i32, now as i32 / 64)) * TICK_RATE as f32) as u32;
        if !aims {
            cause = cause.max(Some(Cause::Nothing));
        }
    }
    if let Some(cause) = cause {
        // On the second whole second from now, or the first. A delay of a few steps between players is lost in that.
        let from = (now + TICK_RATE / 2).div_ceil(TICK_RATE) * TICK_RATE;
        it.next = Some(it.next.map_or((cause, from), |n| (n.0.max(cause), n.1)));
        it.idle = it.idle.max(now + 20 * TICK_RATE);
    }

    // What is under way.
    let place = props::jackpot(hole);
    let mut say = |what: Marvel, at: Vec3| _ = heard.write(what.at(place * at));
    let window = v(0.0, 7.6, 2.0);
    if let Some(go) = it.go {
        let (was, t) = (it.seen, seconds(now - go.at));
        let passes = |at: f32| was < at && t >= at;
        if passes(TURNS) {
            say(Marvel::Spin, window);
        }
        for k in 0..3 {
            if passes(go.stop(k)) {
                say(Marvel::Stop(k as u8), window);
            }
        }
        let shown = go.stop(2) + 0.2;
        if passes(shown) {
            say(if go.wins { Marvel::Win } else { Marvel::NearMiss }, window);
            if go.sides == [SKULL; 3] {
                for _ in 0..14 {
                    let (way, turn) = (air.any_way(), air.chance() * PI);
                    let speed = way * v(3.0, 1.0, 1.0) + v(0.0, 2.0, 3.0);
                    air.throw(Puff { at: place * window + way, speed, rise: 0.8, drag: 0.8, span: 1.4, size: (0.6, 2.0), color: 0x7E7690, turn, ..default() });
                }
            }
        }
        // Coins out of the tray, for as long as the lights flash.
        if go.wins && t > shown && ((t - shown) * 14.0) as u32 != ((was - shown) * 14.0) as u32 {
            for _ in 0..7 {
                let (way, turn, more) = (air.any_way(), air.chance() * PI, air.chance());
                air.throw(Puff {
                    kind: puffs::Kind::Glint,
                    at: place * (v(0.0, 4.6, 2.6) + way * v(2.6, 0.3, 0.2)),
                    speed: place.rotation * v(way.x * 6.0, 9.0 + 4.0 * more, 6.0 + 4.0 * more.abs()),
                    rise: -15.0,
                    drag: 0.9,
                    span: 1.5,
                    size: (0.62, 0.5),
                    color: any(quirks::GOLD, (more + 1.0) / 2.0),
                    solid: 1.0,
                    turn,
                    ..default()
                });
            }
        }
        it.seen = t;
        if t > go.ends() {
            (it.last, it.go) = (go.sides, None);
        } else if let Some((cause, _)) = it.next && cause > Cause::Stroke && !go.quick && t < STOPS[0] - 0.4 {
            // The reels still turn, so nobody can tell that they have made up their mind.
            it.go = Some(Go { at: go.at, ..Go::new(game.seed, go.at, cause) });
            it.next = None;
        }
    } else if let Some((cause, from)) = it.next && now >= from {
        // Late or not, it is the same for all who began on the same second.
        (it.go, it.next, it.seen) = (Some(Go::new(game.seed, from, cause)), None, 0.0);
        // After a hitch, or behind another one, it begins now.
        if now - from > TICK_RATE / 4 {
            let at = now.div_ceil(TICK_RATE) * TICK_RATE;
            (it.go, it.next) = (None, Some((cause, at)));
        } else {
            say(Marvel::Lever, v(6.0, 8.0, 0.0));
        }
    }

    let go = it.go.map(|go| (go, seconds(now.saturating_sub(go.at))));
    for (part, mut t, mut there) in &mut parts {
        match *part {
            Part::Reel(k) => {
                let angle = go.map_or(f32::from(it.last[k]) * TAU / f32::from(SIDES), |(go, now)| go.turned(k, it.last[k], now));
                t.rotation = place.rotation * Quat::from_rotation_x(angle);
            }
            Part::Lever => {
                // Down at once, and back at leisure.
                let down = go.map_or(0.0, |(_, t)| if t < TURNS { (t / TURNS).powi(2) } else { (1.0 - (t - TURNS) / 0.9).max(0.0) });
                t.rotation = place.rotation * Quat::from_rotation_x(down * 1.7);
            }
            Part::Bulbs(odd) => {
                // Each of them 1.5 times a second, as some people can't stand more.
                let on = go.is_some_and(|(go, t)| go.wins && t > go.stop(2) + 0.2 && ((t * 3.0) as u32 % 2 == 1) == odd);
                there.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
}

// ----------------------------------------------------------------------- Shapes

/// One of the reels, with a picture on each side. Side 0 is at the front, and the next ones come from above.
fn reel() -> Shape {
    let mut m = Shape::new();
    for k in 0..SIDES {
        let mut it = Shape::new();
        let r = DEEP;
        it.glowing();
        face(&mut it, [v(-1.15, -HALF, r), v(1.15, -HALF, r), v(1.15, HALF, r), v(-1.15, HALF, r)], Vec3::Z, CREAM);
        it.lit();
        match k {
            BALL => white_ball(&mut it, v(0.0, 0.0, r), 0.78),
            SEVEN => words(&mut it, "7", v(0.0, 0.0, r + 0.04), 1.75, 1.6, TANGERINE),
            LEMON_ => _ = it.blob(v(0.0, 0.0, r), v(0.9, 0.62, 0.25), 0.0, 1, LEMON),
            SKULL => {
                it.sphere(v(0.0, 0.18, r), v(0.72, 0.66, 0.2), (7, 12), |_, _| NAVY);
                it.cube(v(0.0, -0.52, r + 0.05), v(0.72, 0.5, 0.2), NAVY);
                for x in [-0.28, 0.28] {
                    it.sphere(v(x, 0.12, r + 0.17), v(0.2, 0.22, 0.08), (5, 8), |_, _| CREAM);
                    it.cube(v(x * 0.45, -0.6, r + 0.16), v(0.07, 0.3, 0.04), CREAM);
                }
            }
            FLAG => {
                it.cube(v(-0.4, 0.0, r + 0.05), v(0.13, 1.8, 0.1), DARK);
                it.tri(v(-0.35, -0.05, r + 0.06), v(0.85, 0.42, r + 0.06), v(-0.35, 0.9, r + 0.06), 0x3E9A50);
            }
            _ => {
                // The duck, from its side.
                it.sphere(v(-0.12, -0.28, r), v(0.78, 0.44, 0.2), (7, 12), |_, _| LEMON);
                it.sphere(v(0.36, 0.36, r + 0.04), v(0.38, 0.38, 0.2), (7, 12), |_, _| LEMON);
                it.cube(v(0.84, 0.3, r + 0.06), v(0.34, 0.16, 0.1), TANGERINE);
                it.sphere(v(0.44, 0.46, r + 0.24), Vec3::splat(0.07), (4, 6), |_, _| DARK);
            }
        }
        m.add(&it, Transform::from_rotation(Quat::from_rotation_x(-f32::from(k) * TAU / f32::from(SIDES))));
    }
    m
}

/// The lever, from where it turns.
fn lever() -> Shape {
    let mut m = Shape::new();
    m.sphere(Vec3::ZERO, Vec3::splat(0.42), (6, 10), |_, _| CHROME);
    m.rod(Vec3::ZERO, v(0.3, 4.0, 0.0), 0.22, 8, CHROME);
    m.sphere(v(0.3, 4.2, 0.0), Vec3::splat(0.8), (7, 12), |_, _| TANGERINE);
    m
}

/// Lights round the top and the window.
fn bulbs(odd: bool) -> Shape {
    let mut m = Shape::new();
    m.glowing();
    let color = if odd { LEMON } else { 0xFFFFFF };
    for k in (0..12).filter(|k| (k % 2 == 1) == odd) {
        let a = k as f32 / 12.0 * PI;
        m.sphere(v(a.cos() * 4.6, 11.5 + a.sin() * 3.4, 2.15), Vec3::splat(0.5), (5, 8), |_, _| color);
    }
    for k in (0..10).filter(|k| (k % 2 == 1) == odd) {
        for y in [5.65, 9.55] {
            m.sphere(v(k as f32 - 4.5, y, 2.3), Vec3::splat(0.26), (4, 6), |_, _| color);
        }
    }
    m
}

pub fn liven(commands: &mut Commands, meshes: &mut Assets<Mesh>, ink: &Handle<Ink>, tag: &Ground) {
    let Some(hole) = putt::holes().iter().find(|h| theme(h) == Theme::Casino) else { return };
    let mut add = |mesh: &Handle<Mesh>, place: Vec3, part: Part| {
        let home = props::jackpot(hole) * Transform::from_translation(place);
        commands.spawn((tag.clone(), Mesh3d(mesh.clone()), MeshMaterial3d(ink.clone()), home, NotShadowCaster)).insert_if(Within(NEAR), || !matches!(part, Part::Bulbs(_))).insert(part);
    };
    let it = meshes.add(reel().build());
    for k in 0..3 {
        add(&it, v(k as f32 * 2.6 - 2.6, 7.6, 2.2 - DEEP), Part::Reel(k));
    }
    add(&meshes.add(lever().build()), v(6.0, 6.2, 0.0), Part::Lever);
    for odd in [false, true] {
        add(&meshes.add(bulbs(odd).build()), Vec3::ZERO, Part::Bulbs(odd));
    }
}
