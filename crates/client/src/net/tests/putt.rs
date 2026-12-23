//! Whole rounds of mini golf over bad connections. They take minutes, so nothing runs them by itself:
//!
//!     cargo test -p zoomer mini_golf -- --ignored --nocapture

use sim::{Event, Input, putt};

use super::*;

/// Seconds for which two go for each other's balls.
const CHASE: f32 = 60.0;

/// Plays as somebody would who holds the button that puts the car behind the ball, and drives on.
#[derive(Default)]
pub struct Putter {
    /// The ball lay here when it last asked for that.
    asked: Option<(f32, f32)>,
    /// Leaves the car at this hole and doesn't come back.
    pub walks_at: Option<usize>,
    /// Gives its own ball a push off the tee, and then goes for this one's until the clock says so.
    pub thief_of: Option<u8>,
    /// Backs up until then.
    back: u32,
}

impl Putter {
    pub fn press(&mut self, w: &World) -> Input {
        let stop = Input { brake: if w.car.speed > 0.5 { 1.0 } else { 0.0 }, ..Input::default() };
        let Some(round) = w.putt.filter(|r| !r.done && w.phase == sim::Phase::Playing) else {
            self.asked = None;
            return Input::default();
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
        let ball = w.ball;
        let at = (ball.pos.x, ball.pos.s);
        let (dx, ds) = (at.0 - w.car.x, at.1 - w.car.s);
        let (away, line) = (dx.hypot(ds), sim::wrap(dx.atan2(ds) - w.car.yaw));
        if ball.vel.x.hypot(ball.vel.s) > 0.2 || w.crashed > 0.0 {
            self.asked = None;
            return stop;
        }
        let aim = round.map().aim(at);
        let (tx, ts) = (aim.0 - at.0, aim.1 - at.1);
        let off = sim::wrap(tx.atan2(ts) - w.car.yaw);
        let asked = self.asked.is_some_and(|a| (a.0 - at.0).hypot(a.1 - at.1) < 0.5);
        if line.abs() > 0.5 || away > 25.0 || !asked && off.abs() > 0.2 {
            if w.fixing >= 1.0 {
                self.asked = Some(at);
            }
            return Input { fix: w.fixing < 1.0, ..stop };
        }
        // As fast as takes the ball there and a little further, and a little harder every time.
        let far = tx.hypot(ts) + 4.0 + (round.card[round.hole] % 4) as f32 * 4.0;
        let wanted = (far / 2.0).powf(2.0 / 3.0).min(18.0);
        let lead = if away > 6.0 { off * 0.5 } else { 0.0 };
        let steer = ((line - lead) * 3.0).clamp(-1.0, 1.0);
        let pedal = (wanted - w.car.speed) * 0.8;
        Input { steer, throttle: pedal.clamp(0.0, 1.0), brake: (-pedal - 1.0).clamp(0.0, 1.0), boost: wanted - w.car.speed > 4.0, ..Input::default() }
    }
}

impl Putter {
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

fn putters(lines: &[Line], setup: MatchSetup) -> Vec<Bot> {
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

/// Nine holes, all the same on every card in the end. On the way somebody goes for a walk when a hole
/// is over, somebody loses the connection while they play and again over the change of a hole, and
/// somebody leaves for good.
fn nine_holes(players: usize, trouble: Trouble) {
    let server = Server::start(server::Config::default());
    let lines: Vec<Line> = (0..players).map(|i| Line::with(server.address, i as u64 + 71, trouble)).collect();
    let setup = MatchSetup { road: sim::Road::PuttPalace, mode: Mode::Golf, density: crate::NO_TRAFFIC, seed: 5, ..MatchSetup::default() };
    let mut bots = putters(&lines, setup);
    if let Some(p) = &mut bots[1].putter {
        p.walks_at = Some(1);
    }
    let began = Instant::now();
    let (mut down, mut cuts): (Option<Instant>, _) = (None, vec![(2, 1500, false), (4, 9000, true)]);
    let (mut starts, mut walked, mut aside) = (vec![0; players], false, 0);
    let mut tees: HashMap<(usize, usize), u32> = HashMap::new();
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
            walked |= i == 1 && r.hole == 1 && w.foot.is_some() && !r.done;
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
    assert!(walked && aside > 0 && cuts.is_empty());
    println!("{trouble:?}: {players} players, nine holes in {took} s");
}

/// A whole round for each kind of connection, all at once. Up to fifteen minutes.
#[test]
#[ignore]
fn mini_golf_nine_holes() {
    let runs = [(2, Trouble(1, 0, 0)), (3, Trouble(40, 15, 0)), (4, Trouble(50, 25, 700)), (4, Trouble(90, 40, 700))]
        .map(|(n, t)| spawn(move || nine_holes(n, t)));
    let failed = runs.into_iter().filter_map(|r| r.join().err()).count();
    assert_eq!(failed, 0);
}

/// Two who go for each other's balls. What each says they did to a ball has to have happened to it
/// once, so that in the end both see all balls in the same place.
fn at_each_other(trouble: [Trouble; 2]) {
    let server = Server::start(server::Config::default());
    let lines: Vec<Line> = trouble.iter().enumerate().map(|(i, t)| Line::with(server.address, i as u64 + 31, *t)).collect();
    let setup = MatchSetup { road: sim::Road::PuttPalace, mode: Mode::Golf, density: crate::NO_TRAFFIC, seed: 5, ..MatchSetup::default() };
    let mut bots = putters(&lines, setup);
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
        same(Trouble(1, 0, 0)), same(Trouble(25, 5, 0)), same(Trouble(40, 10, 0)), same(Trouble(50, 25, 0)),
        [Trouble(5, 0, 0), Trouble(60, 15, 0)], same(Trouble(40, 10, 700)), same(Trouble(120, 40, 0)),
    ];
    let failed = all.map(|t| spawn(move || at_each_other(t))).into_iter().filter_map(|r| r.join().err()).count();
    assert_eq!(failed, 0);
}
