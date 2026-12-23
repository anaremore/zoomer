//! Whole rounds of mini golf over bad connections. They take minutes, so nothing runs them by itself:
//!
//!     cargo test -p zoomer mini_golf -- --ignored --nocapture

use sim::{Event, Input, putt};

use super::*;
use crate::caddie::Caddie;

/// Seconds for which two go for each other's balls.
const CHASE: f32 = 60.0;

/// Plays, unless it has other plans.
#[derive(Default)]
pub struct Putter {
    caddie: Caddie,
    /// Leaves the car at this hole and doesn't come back.
    pub walks_at: Option<usize>,
    /// Gives its own ball a push off the tee, and then goes for this one's until the clock says so.
    pub thief_of: Option<u8>,
    /// Backs up until then.
    back: u32,
    /// Shoves the other one into the cup again and again, or is the one who is shoved.
    pub shoves: Option<bool>,
    /// Rounds of that in which its ball was sent at the car in the cup, or in which it fell in, and how often by a shove.
    pub sent: Vec<u32>,
    pub pushed: u32,
}

/// Seconds from one shove into the cup to the next, and how many there are.
const AGAIN: f32 = 13.0;
const SHOVES: u32 = 5;

impl Putter {
    pub fn press(&mut self, w: &World) -> Input {
        let stop = Input { brake: if w.car.speed > 0.5 { 1.0 } else { 0.0 }, ..Input::default() };
        let Some(round) = w.putt.filter(|r| !r.done && w.phase == sim::Phase::Playing) else {
            return self.caddie.press(w);
        };
        let ticks = round.ticks(w.tick);
        if self.walks_at == Some(round.hole) {
            // Out as soon as it stands, and then a stroll.
            let door = w.foot.is_none() && ticks > 480 && ticks % 120 == 0;
            let turn = (w.tick / 400) as f32;
            return if w.foot.is_some() { Input { walk: (turn.sin(), turn.cos()), ..Input::default() } } else { Input { door, ..stop } };
        }
        if let Some(id) = self.thief_of {
            return self.chase(w, id);
        }
        self.caddie.press(w)
    }
}

impl Putter {
    /// Both cars are put in their places in front of the cup, in hops that the server believes, and so far apart that
    /// they are solid. Then the one behind
    /// drives into the other.
    pub fn shove(&mut self, w: &mut World, other: Option<sim::Vec3>) -> Option<Input> {
        let pushes = self.shoves?;
        let stop = Input { brake: if w.car.speed > 0.3 { 1.0 } else { 0.0 }, ..Input::default() };
        if w.phase != sim::Phase::Playing || w.clock < 1.0 {
            return Some(stop);
        }
        let (turn, at) = (((w.clock - 1.0) / AGAIN) as u32, (w.clock - 1.0) % AGAIN);
        let cup = w.putt.unwrap().map().cup;
        let long = w.car.kind.spec().half_length;
        let mine = cup.1 - putt::CUP_RADIUS - long - 0.4 - if pushes { 2.0 * long + 16.0 } else { 0.0 };
        if turn >= SHOVES {
            return Some(stop);
        }
        if at < 1.5 && w.crashed <= 0.0 && ((w.car.s - mine).abs() > 0.3 || (w.car.x - cup.0).abs() > 0.3 || w.car.yaw.abs() > 0.1) && w.tick > self.back + 60 {
            self.back = w.tick;
            let s = w.car.s + (mine - w.car.s).clamp(-8.0, 8.0);
            w.car = sim::Car::new(w.car.kind);
            (w.car.x, w.car.s) = (cup.0, s);
        }
        if !pushes {
            if w.crashed > 0.0 && self.sent.last() != Some(&turn) {
                self.sent.push(turn);
                self.pushed += (at < 7.6) as u32;
            }
            // Where cars pass through each other it goes in by itself.
            let goes = (7.6..9.6).contains(&at) && self.sent.last() != Some(&turn);
            return Some(if goes && w.car.speed < 3.0 { Input { throttle: 0.6, ..Input::default() } } else { Input::default() });
        }
        let sits = other.is_some_and(|b| (b.x - cup.0).hypot(b.s - cup.1) < 1.0);
        if sits && at > 3.5 && self.sent.last() != Some(&turn) {
            self.sent.push(turn);
            let round = w.putt.as_mut().unwrap();
            round.card[round.hole] += 1;
            w.strokes += 1;
            let y = round.map().floor(cup.0 + 4.0, cup.1) + sim::BALL_RADIUS;
            w.ball = sim::Ball { pos: sim::Vec3 { x: cup.0 + 4.0, y, s: cup.1 }, vel: sim::Vec3 { x: -4.5, ..Default::default() }, teed: false, ..w.ball };
        }
        // Until the other one is over the edge.
        let near = w.car.s < mine + 17.0 && w.car.speed < 6.0;
        Some(if (2.5..7.5).contains(&at) && near && self.sent.last() != Some(&turn) { Input { throttle: 1.0, ..Input::default() } } else if w.car.s < mine + 17.0 && at < 7.5 { Input::default() } else { stop })
    }

    fn chase(&mut self, w: &World, id: u8) -> Input {
        let stop = Input { brake: if w.car.speed > 0.5 { 1.0 } else { 0.0 }, ..Input::default() };
        if w.clock > CHASE {
            return stop;
        }
        let ball = match w.guests.iter().find(|g| g.id == id && !g.ball.teed && !g.holed) {
            _ if w.ball.teed => w.ball,
            Some(guest) => guest.ball,
            None => return stop,
        };
        let line = sim::wrap((ball.pos.x - w.car.x).atan2(ball.pos.s - w.car.s) - w.car.yaw);
        if w.car.speed.abs() < 0.3 && w.tick > self.back + 240 && w.clock > 2.0 || line.abs() > 1.3 && w.tick > self.back + 480 {
            self.back = w.tick + 300;
        }
        if w.tick < self.back {
            return Input { steer: (-line * 2.0).clamp(-1.0, 1.0), throttle: 0.0, brake: 1.0, ..Input::default() };
        }
        let fast = if w.ball.teed { 3.0 } else { 7.0 };
        Input { steer: (line * 3.0).clamp(-1.0, 1.0), throttle: if w.car.speed < fast { 1.0 } else { 0.0 }, ..Input::default() }
    }
}

fn putters(lines: &[Line], setup: MatchSetup, computers: u8) -> Vec<Bot> {
    let mut bots: Vec<Bot> =
        lines.iter().enumerate().map(|(i, l)| Bot::new(&format!("Bot {i}"), l.url(), CarKind::Bus, i as f32 * 0.3)).collect();
    bots[0].ask(Request::Create);
    run(&mut bots, 5, |b| b[0].session.status == Status::Lobby);
    let code = bots[0].room().code.clone();
    for i in 1..bots.len() {
        bots[i].ask(Request::Join(code.clone()));
        run(&mut bots, 5, |b| b[..=i].iter().all(|b| b.session.room.iter().any(|r| r.players.len() == i + 1)));
    }
    bots[0].ask(Request::SetSetup(setup));
    run(&mut bots, 5, |b| b.iter().all(|b| b.room().setup == setup));
    bots[0].ask(Request::SetBots(protocol::Bots { count: computers, skill: protocol::Skill::Normal }));
    run(&mut bots, 5, |b| b.iter().all(|b| b.room().players.len() == lines.len() + usize::from(computers)));
    for bot in &mut bots {
        bot.putter = Some(Putter::default());
        bot.ask(Request::SetReady(true));
    }
    run(&mut bots, 5, |b| b[0].room().players.iter().all(|p| p.ready));
    start(&mut bots);
    bots
}

fn round(b: &Bot) -> putt::Round {
    b.world.as_ref().and_then(|w| w.putt).unwrap()
}

fn green(b: &Bot) -> protocol::Green {
    b.room().green.unwrap()
}

/// How close two of them were at the same hole.
fn closest(places: &HashMap<(usize, u8), (f32, f32)>) -> f32 {
    let mut least = f32::MAX;
    for (a, p) in places {
        for (_, q) in places.iter().filter(|(b, _)| b.0 == a.0 && b.1 > a.1) {
            least = least.min((p.0 - q.0).hypot(p.1 - q.1));
        }
    }
    least
}

/// Nine holes, all the same on every card in the end. On the way somebody goes for a walk when a hole
/// is over, and somebody loses the connection while they play and again over the change of a hole.
fn nine_holes(players: usize, computers: u8, trouble: Trouble) {
    let server = Server::start(server::Config::default());
    let lines: Vec<Line> = (0..players).map(|i| Line::with(server.address, i as u64 + 71, trouble)).collect();
    let setup = MatchSetup { road: sim::Road::PuttPalace, mode: Mode::Golf, density: crate::NO_TRAFFIC, seed: 5, ..MatchSetup::default() };
    let mut bots = putters(&lines, setup, computers);
    if let Some(p) = &mut bots[1].putter {
        p.walks_at = Some(1);
    }
    let began = Instant::now();
    let (mut down, mut cuts): (Option<Instant>, _) = (None, vec![(2, 1500, false), (4, 9000, true)]);
    let (mut starts, mut walked, mut aside) = (vec![0; players], false, 0);
    let mut tees: HashMap<(usize, usize), u32> = HashMap::new();
    // Where each of them stood first after a hole.
    let mut stood: HashMap<(usize, u8), (f32, f32)> = HashMap::new();
    // Where the balls of all lay on the tees, as everybody saw them: hole and player.
    let mut lay: HashMap<(usize, u8), (f32, f32)> = HashMap::new();
    run(&mut bots, 900, |b| {
        for (i, bot) in b.iter().enumerate() {
            let fine = bot.session.reconnecting || bot.session.error.is_none();
            assert!(fine && bot.session.status != Status::Offline, "{i}: {:?} at hole {}", bot.session.error, round(bot).hole + 1);
            let (w, r) = (bot.world.as_ref().unwrap(), round(bot));
            if r.hole > starts[i] {
                starts[i] = r.hole;
                tees.insert((i, r.hole), r.since);
                assert!(w.foot.is_none() && w.ride == w.own(w.me as usize) && w.ball.teed, "{i} isn't at tee {}", r.hole + 1);
            }
            let balls = w.guests.iter().map(|g| (g.id, g.ball)).chain([(bot.room().you, w.ball)]);
            for (id, ball) in balls.filter(|b| b.1.teed) {
                let (x, s) = *lay.entry((r.hole, id)).or_insert((ball.pos.x, ball.pos.s));
                assert!((ball.pos.x - x).hypot(ball.pos.s - s) < 0.02, "{i} sees the ball of {id} elsewhere at tee {}", r.hole + 1);
            }
            walked |= i == 1 && r.hole == 1 && w.foot.is_some() && !r.done;
            if let Some(foot) = w.foot.as_ref().filter(|_| r.watching && r.sunk) {
                stood.entry((r.hole, i as u8)).or_insert((foot.x, foot.s));
            }
            aside += (r.watching && w.foot.is_some()) as u32;
        }
        // The last one loses the connection now and then.
        let last = b.len() - 1;
        if let Some(until) = down {
            if Instant::now() > until {
                lines[players - 1].down.store(false, Relaxed);
                down = None;
            }
        } else if let Some(&(hole, for_ms, done)) = cuts.first()
            && round(&b[last]).hole == hole && round(&b[last]).done == done && clock(&b[last]) > 1.0
            && (done || round(&b[last]).card[hole] > 0)
        {
            cuts.remove(0);
            lines[players - 1].down.store(true, Relaxed);
            lines[players - 1].cut();
            down = Some(Instant::now() + ms(for_ms));
        }
        b.iter().all(|b| b.session.status == Status::Results)
    });
    let took = began.elapsed().as_secs();
    let cards: Vec<_> = bots[0].room().players.iter().map(|p| (p.card, p.result.unwrap())).collect();
    for (i, bot) in bots.iter().enumerate() {
        let same: Vec<_> = bot.room().players.iter().map(|p| (p.card, p.result.unwrap())).collect();
        assert_eq!(same, cards);
        let mine = round(bot);
        let me = bot.me();
        println!("{trouble:?} {i}: {:?} = {}, {} s, own card {:?}, jumps of the ball {:.2?}", me.card.strokes, me.card.total(), me.card.spent / 240, mine.card, bot.jumps);
        assert!(mine.card.iter().zip(me.card.strokes).all(|(a, b)| *a == u32::from(b)), "{i}");
        assert_eq!((usize::from(me.card.holes), me.result.unwrap().strokes), (putt::HOLES, u32::from(me.card.total())));
    }
    for hole in 1..putt::HOLES {
        let since: Vec<_> = (0..players).filter_map(|i| tees.get(&(i, hole))).collect();
        assert!(since.len() == players && since.iter().all(|s| *s == since[0]), "hole {}: {since:?}", hole + 1);
    }
    let (beside, on_tee) = (closest(&stood), closest(&lay));
    assert!(beside > 1.4, "{beside} m apart beside the cup");
    assert_eq!(lay.len(), putt::HOLES * cards.len(), "balls on tees");
    assert!(on_tee > 2.3, "{on_tee} m apart on the tee");
    assert!(walked && aside > 0 && cuts.is_empty());
    println!("{trouble:?}: {players} players and {computers} bots, nine holes in {took} s");
}

/// A whole round for each kind of connection, all at once. Up to fifteen minutes.
#[test]
#[ignore]
fn mini_golf_nine_holes() {
    let runs = [(2, 2, Trouble(1, 0, 0, 0)), (3, 1, Trouble(40, 15, 0, 3)), (4, 0, Trouble(50, 25, 700, 0)), (4, 0, Trouble(90, 40, 700, 3))]
        .map(|(n, c, t)| spawn(move || nine_holes(n, c, t)));
    let failed = runs.into_iter().filter_map(|r| r.join().err()).count();
    assert_eq!(failed, 0);
}

/// Two who go for each other's balls. What each says they did to a ball has to have happened to it
/// once, so that in the end both see all balls in the same place.
fn at_each_other(trouble: [Trouble; 2]) {
    let server = Server::start(server::Config::default());
    let lines: Vec<Line> = trouble.iter().enumerate().map(|(i, t)| Line::with(server.address, i as u64 + 31, *t)).collect();
    let setup = MatchSetup { road: sim::Road::PuttPalace, mode: Mode::Golf, density: crate::NO_TRAFFIC, seed: 5, ..MatchSetup::default() };
    let mut bots = putters(&lines, setup, 0);
    for i in 0..2 {
        let other = bots[1 - i].room().you;
        bots[i].putter.as_mut().unwrap().thief_of = Some(other);
    }
    let (mut solid, mut frames) = ([0; 2], 0);
    run(&mut bots, 120, |b| {
        if clock(&b[0]) > 0.0 && clock(&b[0]) < CHASE {
            frames += 1;
            for (i, bot) in b.iter().enumerate() {
                solid[i] += bot.world.as_ref().unwrap().guests.iter().any(|g| g.hits) as u32;
            }
        }
        b.iter().all(|b| clock(b) > CHASE + 8.0)
    });
    for (i, bot) in bots.iter().enumerate() {
        assert!(bot.session.error.is_none(), "{:?}", bot.session.error);
        let count = |b: &Bot, f: fn(&Event) -> bool| b.seen.iter().filter(|e| f(&e.1)).count();
        let theirs = bots[1 - i].world.as_ref().unwrap().guests.first().map(|g| g.ball.pos);
        let mine = bot.world.as_ref().unwrap().ball.pos;
        let apart = theirs.map_or(0.0, |t| (t.x - mine.x).hypot(t.s - mine.s));
        // Several within a moment are one push.
        let mut pushes = bots[1 - i].touched.clone();
        pushes.dedup_by(|b, a| *b - *a < 60);
        let mut jumps: Vec<f32> = bot.jumps.clone();
        jumps.sort_by(f32::total_cmp);
        println!(
            "{trouble:?} {i}: could be hit {:.0}% of the time, pushed {} times by the car or ball of the other ({} clacks), {} corrections, middle {:.2} m, worst {:.2} m; strokes {}; in the end {apart:.3} m apart",
            100.0 * solid[1 - i] as f32 / frames as f32, pushes.len(), count(&bots[1 - i], |e| matches!(e, Event::BallTraffic(_))),
            jumps.len(), jumps.get(jumps.len() / 2).copied().unwrap_or(0.0), jumps.last().copied().unwrap_or(0.0), round(bot).total(),
        );
        assert!(apart < 0.05, "{apart} m apart");
    }
}

/// Prints how hits on each other's balls go on all kinds of connections. A minute and a half
#[test]
#[ignore]
fn mini_golf_balls_that_are_hit() {
    let same = |t| [t, t];
    let all = [
        same(Trouble(1, 0, 0, 0)), same(Trouble(25, 5, 0, 0)), same(Trouble(40, 10, 0, 0)), same(Trouble(50, 25, 0, 0)),
        [Trouble(5, 0, 0, 0), Trouble(60, 15, 0, 0)], same(Trouble(40, 10, 700, 0)), same(Trouble(120, 40, 0, 0)),
    ];
    let failed = all.map(|t| spawn(move || at_each_other(t))).into_iter().filter_map(|r| r.join().err()).count();
    assert_eq!(failed, 0);
}

/// One shoves the other into the cup. Only whoever sits in a car says that it fell, and everybody has to see the same: that
/// car in the cup, out of it once, and a ball that bounces off it at the same place in the end.
fn into_the_cup(trouble: Trouble) {
    let server = Server::start(server::Config::default());
    let lines: Vec<Line> = (0..2).map(|i| Line::with(server.address, i as u64 + 11, trouble)).collect();
    let setup = MatchSetup { road: sim::Road::PuttPalace, mode: Mode::Golf, density: crate::NO_TRAFFIC, seed: 5, contact: true, balls: false, ..MatchSetup::default() };
    let mut bots = putters(&lines, setup, 0);
    for (i, bot) in bots.iter_mut().enumerate() {
        bot.putter.as_mut().unwrap().shoves = Some(i == 0);
    }
    let cup = putt::holes()[0].cup;
    // Of the one who is shoved, as the two of them see it: whether it is in the cup, and how often it went in and out.
    let (mut inside, mut ins, mut outs) = ([false; 2], [0; 2], [0; 2]);
    let (mut solid, mut frames, mut apart) = (0, 0, Vec::new());
    run(&mut bots, 100, |b| {
        let time = clock(&b[0]);
        if time > 1.0 {
            let own = &b[1].world.as_ref().unwrap().car;
            let seen = b[0].session.remotes.first().map_or((own.x, own.s), |r| (r.car.x, r.car.s));
            for (i, at) in [seen, (own.x, own.s)].into_iter().enumerate() {
                let far = (at.0 - cup.0).hypot(at.1 - cup.1);
                if inside[i] != (far < if inside[i] { 2.4 } else { 1.6 }) {
                    inside[i] = !inside[i];
                    if inside[i] { ins[i] += 1 } else { outs[i] += 1 }
                }
            }
            frames += 1;
            solid += b[0].world.as_ref().unwrap().solid_rivals().next().is_some() as u32;
            // At the end of each round everything lies still.
            let turn = ((time - 1.0) / AGAIN) as usize;
            if (time - 1.0) % AGAIN > AGAIN - 0.5 && apart.len() == turn && turn < SHOVES as usize {
                let ball = b[0].world.as_ref().unwrap().ball.pos;
                let theirs = b[1].world.as_ref().unwrap().guests.first().map_or(ball, |g| g.ball.pos);
                apart.push(((ball.x - theirs.x).hypot(ball.s - theirs.s), (seen.0 - own.x).hypot(seen.1 - own.s)));
            }
        }
        clock(&b[1]) > AGAIN * SHOVES as f32 + 1.5
    });
    let fell: Vec<_> = bots.iter().map(|b| b.seen.iter().filter(|e| e.1 == Event::FellIn).count()).collect();
    let sent = bots[0].putter.as_ref().unwrap().sent.len();
    println!(
        "{trouble:?}: solid {:.0}% of the time; fell in: {}, {} of them shoved (and {} times the other one); into the cup {ins:?}, out of it {outs:?} as seen by the other one and itself; {sent} balls sent; ball and car apart in the end: {apart:.3?}",
        100.0 * solid as f32 / frames as f32, fell[1], bots[1].putter.as_ref().unwrap().pushed, fell[0],
    );
    for bot in &bots {
        assert!(bot.session.error.is_none(), "{:?}", bot.session.error);
    }
    assert!(!round(&bots[0]).done, "the ball went in with a car in the cup");
    assert!(fell[1] == SHOVES as usize && sent > 0, "nothing was tried");
    assert!(ins[0] == ins[1] && outs[0] == outs[1] && fell[1] == ins[1], "they don't agree");
    assert!(apart.iter().all(|a| a.0 < 0.05 && a.1 < 0.3), "{apart:?}");
}

/// Prints how it goes to shove somebody into the cup on all kinds of connections. A minute and a half
#[test]
#[ignore]
fn mini_golf_shoved_into_the_cup() {
    let all = [Trouble(1, 0, 0, 0), Trouble(25, 5, 0, 0), Trouble(20, 5, 0, 3), Trouble(40, 15, 0, 3), Trouble(75, 20, 0, 3), Trouble(150, 30, 0, 3)];
    let failed = all.map(|t| spawn(move || into_the_cup(t))).into_iter().filter_map(|r| r.join().err()).count();
    assert_eq!(failed, 0);
}
