//! Whole matches: a real server on a real socket, and bots that play through
//! the same code as the game, over connections made slow and unreliable.

use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc,
    },
    thread::{sleep, spawn},
    time::{Duration, Instant},
};

use sim::{CarKind, Mode, World};

use super::*;
use crate::{SPACINGS, people::Character, shop::Wear};

const FRAME: Duration = Duration::from_millis(8);

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Whole matches keep a computer busy, and one that is too busy fails them for no
/// good reason. So only two are played at a time.
struct Turn;

static PLAYING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

impl Turn {
    fn wait() -> Self {
        let playing = PLAYING.0.lock().unwrap();
        *PLAYING.1.wait_while(playing, |n| *n >= 2).unwrap() += 1;
        Self
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *PLAYING.0.lock().unwrap() -= 1;
        PLAYING.1.notify_one();
    }
}

// ---------------------------------------------------------------- Server

struct Server {
    address: SocketAddr,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Server {
    fn start(config: server::Config) -> Self {
        let (tell, address) = mpsc::channel();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let thread = spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
            runtime.unwrap().block_on(async {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                tell.send(listener.local_addr().unwrap()).unwrap();
                let stop = async { drop(stopped.await) };
                server::run(listener, config, stop).await.unwrap();
            });
        });
        Self { address: address.recv().unwrap(), stop: Some(stop), thread: Some(thread) }
    }

    /// Stops it like SIGTERM would.
    fn stop(&mut self) {
        drop(self.stop.take());
        self.thread.take().map(|t| t.join().unwrap());
    }

    /// What the health check answers.
    fn health(&self) -> String {
        ask(self.address, "GET /health HTTP/1.1\r\nHost: x\r\n\r\n")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

fn ask(address: SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    stream.set_read_timeout(Some(ms(8000))).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer
}

// ----------------------------------------------------------- Bad network

/// Passes a connection on with 50 ms of delay each way, up to 25 ms of jitter
/// and a stall now and then.
struct Line {
    address: SocketAddr,
    bytes: Arc<[AtomicU64; 2]>,
    open: Arc<Mutex<Vec<TcpStream>>>,
    /// While set, new connections are dropped.
    down: Arc<AtomicBool>,
}

impl Line {
    fn new(server: SocketAddr, seed: u64) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let line = Self {
            address: listener.local_addr().unwrap(),
            bytes: Arc::default(),
            open: Arc::default(),
            down: Arc::default(),
        };
        let (bytes, open, down) = (line.bytes.clone(), line.open.clone(), line.down.clone());
        spawn(move || {
            for near in listener.incoming().flatten() {
                if down.load(Relaxed) {
                    continue;
                }
                let Ok(far) = TcpStream::connect(server) else { continue };
                for s in [&near, &far] {
                    s.set_nodelay(true).unwrap();
                    open.lock().unwrap().push(s.try_clone().unwrap());
                }
                let back = (far.try_clone().unwrap(), near.try_clone().unwrap());
                pump(near, far, bytes.clone(), 0, seed);
                pump(back.0, back.1, bytes.clone(), 1, seed + 50);
            }
        });
        line
    }

    fn url(&self) -> String {
        format!("ws://{}/play", self.address)
    }

    fn cut(&self) {
        for s in self.open.lock().unwrap().drain(..) {
            let _ = s.shutdown(Shutdown::Both);
        }
    }

    fn count(&self) -> [u64; 2] {
        [self.bytes[0].load(Relaxed), self.bytes[1].load(Relaxed)]
    }
}

fn pump(mut from: TcpStream, mut to: TcpStream, bytes: Arc<[AtomicU64; 2]>, way: usize, seed: u64) {
    let (push, line) = mpsc::channel::<(Instant, Vec<u8>)>();
    spawn(move || {
        for (due, data) in line {
            sleep(due.saturating_duration_since(Instant::now()));
            if to.write_all(&data).is_err() {
                break;
            }
        }
        let _ = to.shutdown(Shutdown::Both);
    });
    spawn(move || {
        let began = Instant::now();
        let mut noise = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut buffer = [0; 4096];
        while let Ok(n) = from.read(&mut buffer) {
            if n == 0 {
                break;
            }
            bytes[way].fetch_add(n as u64, Relaxed);
            noise ^= noise << 13;
            noise ^= noise >> 7;
            noise ^= noise << 17;
            let mut due = Instant::now() + ms(50) + Duration::from_micros(noise % 25_000);
            // 0.7 s of silence every 9 s, at a different time on every line.
            let phase = (began.elapsed().as_millis() as u64 + seed * 1700) % 9000;
            if phase < 700 {
                due += ms(700 - phase);
            }
            if push.send((due, buffer[..n].to_vec())).is_err() {
                break;
            }
        }
    });
}

// ------------------------------------------------------------------ Bots

/// Where things were, or were shown to be, in one frame.
#[derive(Clone, Copy)]
struct Spot {
    tick: f64,
    who: u8,
    x: f32,
    s: f32,
}

/// Every vehicle's place at some step, and whether it was off the rails.
type Road = Vec<Option<(f32, f32, bool)>>;

struct Bot {
    online: Online,
    session: Session,
    settings: Settings,
    world: Option<World>,
    matches: u32,
    /// Coasts for this long at the start, so that no two bots play the same.
    late: f32,
    /// Goes after this player's ball instead of its own.
    thief_of: Option<u8>,
    /// Stops on the road, sideways, between these times.
    parks: Option<(f32, f32)>,
    /// Gets out and goes for the car of the player in this place, once the other one
    /// who wants it is there too.
    wants: Option<usize>,
    /// How often it got into a car, and was too late for one.
    got_in: u32,
    refused: u32,
    /// The traffic at every whole second of the match.
    traffic: HashMap<u32, Road>,
    /// What this bot really did, and what it saw of the others.
    car: Vec<Spot>,
    ball: Vec<Spot>,
    cars_seen: Vec<Spot>,
    balls_seen: Vec<Spot>,
    ages: Vec<f32>,
    /// Milliseconds from one frame to the next. Long ones mean that this computer
    /// is too busy for the other numbers to say much about the network.
    took: Vec<f32>,
    /// The step of each of our strokes.
    strokes: Vec<u32>,
    stolen: u32,
    /// When step 0 was, by this bot's reckoning, compared to a shared clock.
    zero: Vec<(f64, f64)>,
    frames: [u32; 2],
    slowest_catch_up: u32,
}

impl Bot {
    fn new(name: &str, url: String, car: CarKind, late: f32) -> Self {
        let settings =
            Settings { player_name: name.into(), server: url, car, ..Settings::default() };
        Self {
            online: Online::default(),
            session: Session::default(),
            settings,
            world: None,
            matches: 0,
            late,
            thief_of: None,
            parks: None,
            wants: None,
            got_in: 0,
            refused: 0,
            traffic: HashMap::new(),
            car: Vec::new(),
            ball: Vec::new(),
            cars_seen: Vec::new(),
            balls_seen: Vec::new(),
            ages: Vec::new(),
            took: Vec::new(),
            strokes: Vec::new(),
            stolen: 0,
            zero: Vec::new(),
            frames: [0; 2],
            slowest_catch_up: 0,
        }
    }

    fn ask(&mut self, request: Request) {
        self.online.0.request(&request, &self.settings, &mut self.session);
    }

    fn drive(&self, world: &mut World) -> sim::Input {
        if world.clock < self.late {
            return Default::default();
        }
        if self.parks.is_some_and(|(from, to)| (from..to).contains(&world.clock)) {
            return sim::Input { brake: f32::from(world.car.speed > 1.0), handbrake: true, ..Default::default() };
        }
        if let Some(slot) = self.wants {
            return self.steal(world, world.own(slot));
        }
        let theirs = self.thief_of.and_then(|id| world.guests.iter().find(|g| g.id == id));
        match theirs.map(|g| g.ball).filter(|b| !b.teed) {
            Some(ball) => {
                let own = std::mem::replace(&mut world.ball, ball);
                let input = sim::bot::drive(world);
                world.ball = own;
                input
            }
            None => sim::bot::drive(world),
        }
    }

    fn steal(&self, world: &World, car: u32) -> sim::Input {
        let still = sim::Input { handbrake: true, ..Default::default() };
        let Some(me) = &world.foot else {
            let mine = world.ride == car && self.got_in > 0;
            return if mine { sim::bot::drive(world) } else { sim::Input { door: world.clock > 1.0, ..still } };
        };
        let Some(b) = world.vehicle(car as usize) else { return Default::default() };
        let (x, s) = sim::door(world.traffic.vehicles[car as usize].kind, &b, -1.0);
        let (dx, ds) = (x - me.x, s - me.s);
        let far = dx.hypot(ds);
        let walk = if far > 0.3 { (dx / far, ds / far) } else { (0.0, 0.0) };
        // Around the back of it.
        let walk = if me.x > b.x && far > 1.0 {
            if me.s > b.s - b.half_length - 0.6 { (0.0, -1.0) } else { (-1.0, 0.0) }
        } else {
            walk
        };
        let others = self.session.remotes.iter().filter_map(|r| r.foot);
        let both = others.filter(|w| w.gap(&b) < sim::REACH - 0.4).count() > 0;
        // Not before the test has looked at the car they left.
        let door = world.at_hand() == Some(car) && world.clock > 5.0 && (both || world.clock > 20.0);
        sim::Input { walk, door, ..Default::default() }
    }

    /// One frame, just like `receive` and `advance` in the game.
    fn frame(&mut self, began: Instant) {
        let now = Instant::now();
        self.online.0.dress(&self.settings);
        if let Some(setup) = self.online.0.update(now, &mut self.session) {
            let world = World::with_mode(setup.seed, SPACINGS[setup.density].0, setup.mode)
                .with_road(setup.road)
                .with_car(self.online.0.car())
                .with_slot(self.online.0.slot());
            let world = self.world.insert(world);
            world.show_intro();
            self.matches += 1;
            self.strokes.clear();
            self.traffic.clear();
        }
        let Some(mut world) = self.world.take() else { return };
        self.play(&mut world, now, began);
        self.world = Some(world);
    }

    fn play(&mut self, world: &mut World, now: Instant, began: Instant) {
        let Some(due) = self.online.due(now, world.tick) else { return };
        let tick = self.online.0.tick(now).unwrap();
        if tick > 0.0 {
            let shared = (now - began).as_secs_f64();
            self.zero.push((shared, shared - tick / sim::TICK_RATE as f64));
        }
        if due.steps == 0 {
            return;
        }
        self.online.settle(world);
        self.slowest_catch_up = self.slowest_catch_up.max(due.steps);
        let drive = self.drive(world);
        let mut events = Vec::new();
        for i in 0..due.steps {
            let before = events.len();
            world.step(if i < due.steered { drive } else { Default::default() }, &mut events);
            self.online.stepped(world, &events[before..]);
            if world.tick.is_multiple_of(sim::TICK_RATE) {
                let all = 0..world.traffic.vehicles.len();
                let road = all.map(|i| world.vehicle(i).map(|b| (b.x, b.s, world.loose_at(i).is_some())));
                self.traffic.insert(world.tick, road.collect());
            }
        }
        self.strokes.resize(world.strokes as usize, world.tick);
        self.got_in += events.iter().filter(|e| matches!(e, sim::Event::GotIn)).count() as u32;
        self.refused += events.iter().filter(|e| matches!(e, sim::Event::Refused)).count() as u32;
        self.stolen += events.iter().filter(|e| matches!(e, sim::Event::HitOther(_))).count() as u32;
        let spot = |who, v: sim::Vec3| Spot { tick, who, x: v.x, s: v.s };
        let exact = |who, x, s| Spot { tick: world.tick as f64, who, x, s };
        self.car.push(exact(0, world.car.x, world.car.s));
        self.ball.push(exact(0, world.ball.pos.x, world.ball.pos.s));
        if self.session.status == Status::Playing && world.clock > 2.0 {
            self.frames[0] += 1;
            self.frames[1] += u32::from(self.session.remotes.len() == 3);
            self.ages.push(self.session.remote_age_ms);
            self.cars_seen.extend(self.session.remotes.iter().map(|r| spot(r.id, r.car)));
            self.balls_seen.extend(world.guests.iter().map(|g| exact(g.id, g.shown().x, g.shown().s)));
        }
    }

    fn room(&self) -> &Room {
        self.session.room.as_ref().expect("in a room")
    }

    fn me(&self) -> &Player {
        let room = self.room();
        room.players.iter().find(|p| p.id == room.you).unwrap()
    }
}

/// Runs frames until `done`, or fails after `limit` seconds.
#[track_caller]
fn run(bots: &mut [Bot], began: Instant, limit: u64, mut done: impl FnMut(&mut [Bot]) -> bool) {
    let end = Instant::now() + Duration::from_secs(limit);
    while !done(bots) {
        if Instant::now() > end {
            for b in bots.iter() {
                eprintln!(
                    "{}: {:?} {:?} {:?}",
                    b.settings.player_name, b.session.status, b.session.error, b.session.room
                );
            }
            panic!("took longer than {limit} s");
        }
        let start = Instant::now();
        bots.iter_mut().for_each(|b| b.frame(began));
        sleep((start + FRAME).saturating_duration_since(Instant::now()));
        let took = start.elapsed().as_secs_f32() * 1000.0;
        bots.iter_mut().for_each(|b| b.took.push(took));
    }
}

/// Four players in one room, ready to start.
fn gather(lines: &[Line], began: Instant, setup: MatchSetup) -> Vec<Bot> {
    let cars = [CarKind::Bus, CarKind::Muscle, CarKind::Coupe, CarKind::Police];
    let mut bots: Vec<Bot> = (0..4)
        .map(|i| Bot::new(&format!("Bot {i}"), lines[i].url(), cars[i], i as f32 * 0.4))
        .collect();
    bots[0].ask(Request::Create);
    run(&mut bots, began, 5, |b| b[0].session.status == Status::Lobby);
    let code = bots[0].room().code.clone();
    // One by one, so that everyone's place in the room is known.
    for i in 1..4 {
        bots[i].ask(Request::Join(code.to_lowercase()));
        run(&mut bots, began, 5, |b| {
            b[..=i].iter().all(|b| b.session.room.iter().any(|r| r.players.len() == i + 1))
        });
    }
    bots[0].ask(Request::SetSetup(setup));
    bots[2].ask(Request::SetCar(CarKind::IceCream));
    for bot in &mut bots {
        bot.ask(Request::SetReady(true));
    }
    run(&mut bots, began, 5, |b| {
        b.iter().all(|b| b.room().setup == setup && b.room().players.iter().all(|p| p.ready))
    });
    let seen: Vec<CarKind> = bots[1].room().players.iter().map(|p| p.car).collect();
    assert_eq!(seen, [cars[0], cars[1], CarKind::IceCream, cars[3]]);
    // Everybody sees who drives, also after a change of clothes.
    bots[1].settings.driver = Character::random(99);
    bots[2].settings.wear = Wear::from_text("gold cow donut glow_disco plate_gold ball_eight trail_ducks horn_goat");
    let outfits: Vec<_> = bots.iter().map(|b| (b.settings.driver, b.settings.wear)).collect();
    assert!(outfits[2].1 != Wear::default());
    run(&mut bots, began, 5, |b| {
        b.iter().all(|b| b.room().players.iter().map(|p| (p.driver, p.wear)).eq(outfits.iter().copied()))
    });
    bots
}

#[test]
fn everyone_agrees_on_what_density_means() {
    assert_eq!(SPACINGS.len(), protocol::SPACINGS.len());
    assert!(SPACINGS.iter().map(|s| s.0).zip(protocol::SPACINGS).all(|(a, b)| a == b));
    assert_eq!(crate::NO_TRAFFIC, protocol::SPACINGS.len() - 1);
}

/// The value that this share of all values stays below.
fn share(values: &mut [f32], q: f32) -> f32 {
    values.sort_by(f32::total_cmp);
    values.get((values.len() as f32 * q) as usize).copied().unwrap_or(0.0)
}

/// How far off things were shown, compared to where they really were at that moment.
fn off(seen: &[Spot], truth: &[&[Spot]]) -> Vec<f32> {
    let gap = |spot: &Spot| {
        let path = truth[spot.who as usize];
        let i = path.partition_point(|p| p.tick <= spot.tick);
        let (a, b) = (path.get(i.checked_sub(1)?)?, path.get(i)?);
        // Not across a hitch, nor the jump of a fresh start.
        if b.tick - a.tick > 30.0 || (b.x - a.x).abs() > 1.5 {
            return None;
        }
        let part = ((spot.tick - a.tick) / (b.tick - a.tick)) as f32;
        let (x, s) = (a.x + (b.x - a.x) * part, a.s + (b.s - a.s) * part);
        Some((spot.x - x).hypot(spot.s - s))
    };
    seen.iter().filter_map(gap).collect()
}

/// Checks what everyone saw of everyone else, and prints how good it was.
fn compare(bots: &[Bot], golf: bool) {
    let cars: Vec<&[Spot]> = bots.iter().map(|b| &b.car[..]).collect();
    let balls: Vec<&[Spot]> = bots.iter().map(|b| &b.ball[..]).collect();
    let mut wrong: Vec<f32> = bots.iter().flat_map(|b| off(&b.cars_seen, &cars)).collect();
    let mut ages: Vec<f32> = bots.iter().flat_map(|b| b.ages.clone()).collect();
    println!(
        "other cars: news {:.0} ms old (95% {:.0}), drawn {:.2} m off (95% {:.2}, 99% {:.2})",
        share(&mut ages, 0.5),
        share(&mut ages, 0.95),
        share(&mut wrong, 0.5),
        share(&mut wrong, 0.95),
        share(&mut wrong, 0.99),
    );
    let mut took = bots[0].took.clone();
    let slow = share(&mut took, 0.99);
    println!("test frames took {slow:.0} ms (99%), at most {:.0} ms", took[took.len() - 1]);
    assert!(wrong.len() > 5000 && share(&mut wrong, 0.5) < 0.6 && share(&mut wrong, 0.9) < 5.0);
    if golf {
        let mut wrong: Vec<f32> = bots.iter().flat_map(|b| off(&b.balls_seen, &balls)).collect();
        println!(
            "other balls: drawn {:.2} m off (95% {:.2}, 99% {:.2})",
            share(&mut wrong, 0.5),
            share(&mut wrong, 0.95),
            share(&mut wrong, 0.99),
        );
        assert!(share(&mut wrong, 0.5) < 0.5);
    }
    // Traffic at the same step. What is off the rails may be on its way to us.
    let (mut rails, mut loose) = (Vec::new(), Vec::new());
    for (tick, road) in &bots[0].traffic {
        for other in bots[1..].iter().filter_map(|b| b.traffic.get(tick)) {
            for (a, b) in road.iter().zip(other) {
                let (Some(a), Some(b)) = (a, b) else { continue };
                // Round the end of the loop.
                let ds = (a.1 - b.1).abs();
                let gap = (a.0 - b.0).hypot(ds.min((5400.0 - ds).abs()));
                if a.2 || b.2 { loose.push(gap) } else { rails.push(gap) }
            }
        }
    }
    println!(
        "traffic: {} on the rails, worst {:.2} m; {} off them, {:.2} m apart (95% {:.2}, 99% {:.2}, worst {:.2})",
        rails.len(),
        share(&mut rails, 0.99999),
        loose.len(),
        share(&mut loose, 0.5),
        share(&mut loose, 0.95),
        share(&mut loose, 0.99),
        share(&mut loose, 0.99999),
    );
    assert!(rails.len() > 3 * 20 * 200 && share(&mut rails, 0.999) < 0.02);
    assert!(share(&mut loose, 0.5) < 0.2 && share(&mut loose, 0.95) < 3.0);
}

fn rates(lines: &[Line], from: &[[u64; 2]], seconds: f64) -> Vec<[f64; 2]> {
    let rate = |a: u64, b: u64| (b - a) as f64 / seconds / 1000.0;
    lines
        .iter()
        .zip(from)
        .map(|(l, f)| [rate(f[0], l.count()[0]), rate(f[1], l.count()[1])])
        .collect()
}

fn clock(b: &Bot) -> f32 {
    b.world.as_ref().unwrap().clock
}

fn start(bots: &mut [Bot], began: Instant) {
    bots[0].ask(Request::Start);
    run(bots, began, 5, |b| b.iter().all(|b| b.session.status == Status::Playing));
}

/// Everybody is on the grid, in a place of their own, and stays there until the go.
fn check_grid(bots: &mut [Bot], began: Instant) {
    run(bots, began, 6, |b| b.iter().all(|b| b.world.as_ref().unwrap().tick > 600));
    for bot in bots.iter() {
        let w = bot.world.as_ref().unwrap();
        assert!(w.intro_left().is_some());
        let mut places = vec![(bot.room().you, w.car.x, w.car.s)];
        places.extend(bot.session.remotes.iter().map(|r| (r.id, r.car.x, r.car.s)));
        places.sort_by_key(|p| p.0);
        assert_eq!(places.len(), 4, "all visible in the introduction");
        for (slot, p) in places.iter().enumerate() {
            let (x, s) = sim::grid(slot);
            assert!((p.1 - x).abs() < 0.02 && (p.2 - s).abs() < 0.02, "{places:?}");
        }
    }
    run(bots, began, 8, |b| {
        for b in b.iter() {
            let w = b.world.as_ref().unwrap();
            if w.clock > 0.0 {
                continue;
            }
            assert!(w.car.speed == 0.0);
            // No traffic in or near any of the places.
            for i in 0..w.traffic.vehicles.len() {
                let Some(v) = w.vehicle(i) else { continue };
                for slot in 0..4 {
                    let (x, s) = sim::grid(slot);
                    assert!((v.x - x).abs() > 2.5 || (v.s - s).abs() > v.half_length + 5.0, "{v:?}");
                }
            }
        }
        b.iter().all(|b| clock(b) > 0.0)
    });
}

/// Everyone sees the same results, which are what each player really did.
fn check_results(bots: &[Bot]) -> Vec<PlayerResult> {
    let results: Vec<_> = bots[0].room().players.iter().map(|p| p.result.unwrap()).collect();
    for bot in bots {
        let same: Vec<_> = bot.room().players.iter().map(|p| p.result.unwrap()).collect();
        assert_eq!(same, results);
        let (mine, w) = (bot.me().result.unwrap(), bot.world.as_ref().unwrap());
        println!("{}: {mine:?}", bot.settings.player_name);
        // A stroke in the last moments may reach the server after time is up.
        let end = sim::GO_TICK + (mine.time * sim::TICK_RATE as f32) as u32;
        let sure = bot.strokes.iter().filter(|&&s| s + sim::TICK_RATE < end).count() as u32;
        let end = (end, &bot.strokes);
        assert!((sure..=w.strokes).contains(&mine.strokes), "{} counted, but {end:?}", mine.strokes);
        if mine.holed {
            assert_eq!(mine.strokes, w.strokes);
            assert_eq!((mine.time, mine.score), (w.clock, w.score()));
            assert_eq!(mine.style_strokes, w.style_strokes());
        }
    }
    results
}

#[test]
fn four_players_finish_a_race() {
    let _turn = Turn::wait();
    let server = Server::start(server::Config::default());
    let lines: Vec<Line> = (0..4).map(|i| Line::new(server.address, i + 1)).collect();
    let began = Instant::now();
    let setup = MatchSetup { mode: Mode::Race, road: sim::Road::CoastBends, seed: 2, density: 1 };
    let mut bots = gather(&lines, began, setup);
    start(&mut bots, began);
    check_grid(&mut bots, began);
    let counted: Vec<[u64; 2]> = lines.iter().map(Line::count).collect();
    let from = Instant::now();

    // Bot 2 loses its connection for two seconds.
    run(&mut bots, began, 20, |b| clock(&b[0]) > 8.0);
    lines[2].down.store(true, Relaxed);
    lines[2].cut();
    run(&mut bots, began, 5, |b| b[2].session.reconnecting && !b[0].room().players[2].connected);
    let until = Instant::now() + ms(2000);
    run(&mut bots, began, 5, |_| Instant::now() > until);
    assert_eq!(bots[2].session.status, Status::Playing, "keeps driving meanwhile");
    lines[2].down.store(false, Relaxed);
    run(&mut bots, began, 8, |b| {
        !b[2].session.reconnecting && b[0].room().players[2].connected && b[2].session.error.is_none()
    });

    // Behind the menus another world plays, which the match must leave alone.
    assert!(bots[0].online.due(Instant::now(), 1).is_none());

    // Bot 3's computer hangs for a second and a half.
    let hang = Instant::now() + ms(1500);
    run(&mut bots[..3], began, 5, |_| Instant::now() > hang);
    run(&mut bots, began, 5, |b| b[3].world.as_ref().unwrap().tick + 12 > b[0].world.as_ref().unwrap().tick);
    assert!(bots[3].slowest_catch_up >= 300);

    // Somebody comes too late.
    let mut late = Bot::new("Bot 0", format!("ws://{}/play", server.address), CarKind::Bus, 0.0);
    late.ask(Request::Join(bots[0].room().code.clone()));
    bots.push(late);
    // The room is full, so they are told to wait outside.
    run(&mut bots, began, 5, |b| b[4].session.error.is_some());
    assert_eq!(bots[4].session.error.as_deref(), Some("That room is full."));
    assert_eq!(bots[4].session.status, Status::Offline);
    bots.pop();

    run(&mut bots, began, 150, |b| b.iter().all(|b| b.session.status == Status::Results));
    let seconds = from.elapsed().as_secs_f64();
    for bot in &mut bots {
        let tick = bot.world.as_ref().unwrap().tick;
        assert!(bot.online.due(Instant::now(), tick).is_none(), "results end the match");
        assert!(bot.session.remotes.is_empty());
    }
    let results = check_results(&bots);
    assert!(results.iter().all(|r| r.holed && r.strokes == 0 && r.score == r.time));
    compare(&bots, false);

    // At the same moment, steps differ only by the error of the clocks.
    let mut worst: f64 = 0.0;
    for second in 3..seconds as u32 {
        let at = (from - began).as_secs_f64() + second as f64;
        let zeros: Vec<f64> = bots
            .iter()
            .filter_map(|b| b.zero.iter().rfind(|z| z.0 <= at).map(|z| z.1))
            .collect();
        let (low, high) =
            zeros.iter().fold((f64::MAX, f64::MIN), |(l, h), &z| (l.min(z), h.max(z)));
        worst = worst.max(high - low);
    }
    println!("{seconds:.0} s of play, clocks within {:.1} ms", worst * 1000.0);
    assert!(worst < 0.03, "clocks {worst} s apart");
    for (i, [up, down]) in rates(&lines, &counted, seconds).into_iter().enumerate() {
        println!("Bot {i}: {up:.2} kB/s up, {down:.2} kB/s down");
        assert!(up < 4.0 && down < 12.0);
    }
    for bot in &bots {
        let shown = bot.frames[1] as f32 / bot.frames[0] as f32;
        println!("{}: all others visible in {:.1}% of frames", bot.settings.player_name, shown * 100.0);
        assert!(shown > 0.8);
    }

    // The host leaves, the next one takes over and starts again.
    drop(bots.remove(0));
    run(&mut bots, began, 5, |b| {
        let first = b[0].room().you;
        b.iter().all(|x| x.room().host == first)
    });
    bots[0].ask(Request::Rematch);
    run(&mut bots, began, 5, |b| b.iter().all(|b| b.session.status == Status::Lobby));
    assert!(bots[0].room().players.len() == 3 && bots[0].me().result.is_none());
    for bot in &mut bots {
        bot.ask(Request::SetReady(true));
    }
    run(&mut bots, began, 5, |b| b[0].room().players.iter().all(|p| p.ready));
    bots[0].ask(Request::Start);
    run(&mut bots, began, 5, |b| b.iter().all(|b| b.matches == 2));

    // This time there is room for a late joiner, who waits for the next match.
    let mut late = Bot::new("Bot 1", format!("ws://{}/play", server.address), CarKind::Bus, 0.0);
    late.ask(Request::Join(bots[0].room().code.clone()));
    bots.push(late);
    run(&mut bots, began, 16, |b| clock(&b[0]) > 2.0 && b[3].session.waiting);
    assert_eq!(bots[3].session.status, Status::Lobby);
    assert_eq!((bots[3].matches, bots[3].me().name.as_str()), (0, "Bot 1 2"));

    // When the last one is gone, so is the room.
    assert!(server.health().contains("rooms 1\nplayers 4"), "{}", server.health());
    bots.clear();
    let end = Instant::now() + ms(4000);
    while !server.health().contains("rooms 0\nplayers 0") {
        assert!(Instant::now() < end, "{}", server.health());
        sleep(ms(50));
    }
}

/// One player goes after another's ball, all the way until time is up.
#[test]
fn balls_can_be_stolen_and_time_runs_out() {
    let _turn = Turn::wait();
    let config = server::Config { match_limit: ms(35_000), ..Default::default() };
    let server = Server::start(config);
    let lines: Vec<Line> = (0..4).map(|i| Line::new(server.address, i + 21)).collect();
    let began = Instant::now();
    let setup = MatchSetup { mode: Mode::Golf, road: sim::Road::LongDrive, seed: 3, density: 0 };
    let mut bots = gather(&lines, began, setup);
    bots[1].thief_of = Some(0);
    bots[3].thief_of = Some(2);
    start(&mut bots, began);
    check_grid(&mut bots, began);
    let counted: Vec<[u64; 2]> = lines.iter().map(Line::count).collect();
    let from = Instant::now();
    run(&mut bots, began, 50, |b| b.iter().all(|b| b.session.status == Status::Results));
    let seconds = from.elapsed().as_secs_f64();
    check_results(&bots);
    let stolen: Vec<u32> = bots.iter().map(|b| b.stolen).collect();
    println!("hits on others' balls: {stolen:?}");
    assert!(stolen.iter().sum::<u32>() > 0);
    compare(&bots, true);
    for (i, [up, down]) in rates(&lines, &counted, seconds).into_iter().enumerate() {
        println!("Bot {i}: {up:.2} kB/s up, {down:.2} kB/s down");
        assert!(up < 5.0 && down < 14.0);
    }
}

/// With a perfect connection, what is left is our own delay.
#[test]
fn little_is_added_to_the_delay_of_the_network() {
    let server = Server::start(server::Config::default());
    let began = Instant::now();
    let mut bots: Vec<Bot> = (0..2)
        .map(|_| Bot::new("Ann", format!("ws://{}/play", server.address), CarKind::Coupe, 0.0))
        .collect();
    bots[0].ask(Request::Create);
    run(&mut bots, began, 5, |b| b[0].session.room.is_some());
    let code = bots[0].room().code.clone();
    bots[1].ask(Request::Join(code));
    run(&mut bots, began, 5, |b| b[0].room().players.len() == 2);
    let setup = MatchSetup { mode: Mode::Race, ..MatchSetup::default() };
    bots[0].ask(Request::SetSetup(setup));
    bots[1].ask(Request::SetReady(true));
    run(&mut bots, began, 5, |b| b[0].room().setup == setup && b[0].room().players[1].ready);
    start(&mut bots, began);
    run(&mut bots, began, 40, |b| clock(&b[0]) > 15.0);
    let cars: Vec<&[Spot]> = bots.iter().map(|b| &b.car[..]).collect();
    let mut wrong: Vec<f32> = bots.iter().flat_map(|b| off(&b.cars_seen, &cars)).collect();
    let mut ages: Vec<f32> = bots.iter().flat_map(|b| b.ages.clone()).collect();
    let (age, off) = (share(&mut ages, 0.5), share(&mut wrong, 0.95));
    println!("on a perfect line: news {age:.0} ms old, cars drawn {off:.2} m off (95%)");
    assert!(age < 40.0 && off < 0.5);
}

/// Everyone stops in the middle of heavy traffic.
#[test]
fn a_pile_up_looks_the_same_to_everyone() {
    let _turn = Turn::wait();
    let server = Server::start(server::Config::default());
    let lines: Vec<Line> = (0..4).map(|i| Line::new(server.address, i + 41)).collect();
    let began = Instant::now();
    let setup = MatchSetup { mode: Mode::Race, road: sim::Road::LongDrive, seed: 5, density: 2 };
    let mut bots = gather(&lines, began, setup);
    for (i, bot) in bots.iter_mut().enumerate() {
        bot.parks = Some((8.0 + i as f32 * 0.5, 60.0));
    }
    start(&mut bots, began);
    run(&mut bots, began, 30, |b| clock(&b[0]) > 7.0);
    let counted: Vec<[u64; 2]> = lines.iter().map(Line::count).collect();
    let (mut most, mut peak) = (0, [0.0_f64; 2]);
    for _ in 0..18 {
        let (second, before) = (Instant::now(), lines.iter().map(Line::count).collect::<Vec<_>>());
        run(&mut bots, began, 5, |_| second.elapsed() > ms(1000));
        for [up, down] in rates(&lines, &before, second.elapsed().as_secs_f64()) {
            peak = [peak[0].max(up), peak[1].max(down)];
        }
        most = most.max(bots[0].world.as_ref().unwrap().loose.len());
    }
    println!("up to {most} vehicles off the rails, busiest second {peak:.1?} kB/s");
    for (i, [up, down]) in rates(&lines, &counted, 18.0).into_iter().enumerate() {
        println!("Bot {i}: {up:.2} kB/s up, {down:.2} kB/s down");
        assert!(up < 5.0 && down < 20.0);
    }
    assert!(most > 20, "{most}");
    compare(&bots, false);
}

/// Two players on foot open the door of the same car at the same moment.
#[test]
fn only_one_of_two_thieves_gets_the_car_and_everyone_knows_who() {
    let _turn = Turn::wait();
    let server = Server::start(server::Config::default());
    let lines: Vec<Line> = (0..4).map(|i| Line::new(server.address, i + 61)).collect();
    let began = Instant::now();
    let setup = MatchSetup { mode: Mode::Race, road: sim::Road::LongDrive, seed: 5, density: 0 };
    let mut bots = gather(&lines, began, setup);
    (bots[0].wants, bots[1].wants) = (Some(0), Some(0));
    start(&mut bots, began);
    // Everyone sees them walk about, and the cars they left.
    run(&mut bots, began, 40, |b| clock(&b[0]) > 3.0);
    for b in &bots {
        let (w, me) = (b.world.as_ref().unwrap(), b.room().you);
        let on_foot = b.session.remotes.iter().filter(|r| r.foot.is_some()).map(|r| r.id);
        let ids: Vec<u8> = bots[..2].iter().map(|b| b.room().you).filter(|id| *id != me).collect();
        assert_eq!(on_foot.collect::<Vec<_>>(), ids);
        for slot in 0..2 {
            let left = w.loose_at(w.own(slot) as usize);
            let name = &b.settings.player_name;
            assert!(left.is_some_and(|l| l.empty.is_some()), "{name} (rides {}, on foot {}) misses car {slot}: {left:?}", w.ride, w.foot.is_some());
        }
        assert!(w.vehicle(w.own(2) as usize).is_none(), "somebody drives this one");
    }
    run(&mut bots, began, 40, |b| b[0].got_in + b[1].got_in > 0 && b[0].refused + b[1].refused > 0);
    let after = clock(&bots[0]);
    run(&mut bots, began, 10, |b| clock(&b[0]) > after + 1.5);
    let got: Vec<u32> = bots.iter().map(|b| b.got_in).collect();
    println!("got in {got:?} at {after:.1} s");
    assert_eq!(got[0] + got[1], 1, "{got:?}");
    let (winner, loser) = if got[0] == 1 { (0, 1) } else { (1, 0) };
    let (car, id) = (bots[0].world.as_ref().unwrap().own(0), bots[winner].room().you);
    assert!(bots[loser].world.as_ref().unwrap().foot.is_some());
    for (i, b) in bots.iter().enumerate().filter(|(i, _)| *i != winner) {
        let r = b.session.remotes.iter().find(|r| r.id == id).unwrap();
        assert!(r.foot.is_none() && r.ride == car && r.kind == CarKind::Bus, "Bot {i} sees {:?} in {}", r.kind, r.ride);
        // It is driven, so it doesn't stand where it was any more.
        assert!(b.world.as_ref().unwrap().vehicle(car as usize).is_none());
    }
}

// ---------------------------------------------------------------- Voices

/// Somebody with a voice connection of their own and no real sound devices.
struct Talk {
    /// Milliseconds from a beep being made to it being heard, and when that was.
    delays: Arc<Mutex<Vec<(Instant, f32)>>>,
    stop: Arc<AtomicBool>,
    line: Option<crate::voice::line::Line>,
}

impl Drop for Talk {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

/// Every beep is this long after the one before, which is not a whole number of frames.
const BEEPS: f64 = 1.033;

/// Player 0 beeps, and everyone else talks without ever taking a breath.
/// All listen to player 0 only.
fn talk(bot: &Bot, voice_server: String, began: Instant) -> Talk {
    use crate::{
        audio::voices::{Speaker, Voices},
        voice::{line, mic},
    };
    const RATE: f64 = protocol::VOICE_RATE as f64;
    let me = bot.room().you;
    let (push, mut pull) = rtrb::RingBuffer::new(256);
    let mouth = Arc::new(line::Mouth::default());
    let (code, token) = bot.online.place().unwrap();
    let place = line::Place { server: voice_server, code, token };
    let ear = Arc::new(Mutex::new(push));
    let line = line::Line::open(place, mouth.clone(), Some(ear), Default::default());
    let talk = Talk { delays: Arc::default(), stop: Arc::default(), line: Some(line) };

    let stop = talk.stop.clone();
    spawn(move || {
        let mut talker = mic::Talker::new().unwrap();
        let controls = mic::Shared::default();
        controls.gain.set(1.0);
        controls.talk.store(true, Relaxed);
        let first = (began.elapsed().as_secs_f64() * 50.0) as u64;
        for n in first.. {
            // A frame is there once its last sample is.
            sleep((began + ms(20) * (n as u32 + 1)).saturating_duration_since(Instant::now()));
            if stop.load(Relaxed) {
                return;
            }
            let mut frame = std::array::from_fn(|i| {
                let t = n as f64 * 0.02 + i as f64 / RATE;
                let wave = |f: f64| (t * f * std::f64::consts::TAU).sin() as f32;
                match me {
                    0 if t % BEEPS < 0.15 => 0.5 * wave(600.0),
                    0 => 0.0,
                    _ => (0.2 * wave(170.0) + 0.2 * wave(530.0) + 0.1 * wave(1490.0)) * (1.0 + 0.6 * wave(4.0)),
                }
            });
            talker.hear(&mut frame, &controls, |s| mouth.say(s));
        }
    });

    let (stop, delays) = (talk.stop.clone(), talk.delays.clone());
    spawn(move || {
        let mut voices = Voices::new(RATE as f32);
        let speaker = |id| (id != me).then_some(Speaker { id, gain: f32::from(id == 0), place: None });
        let mut others = (0..4).filter_map(speaker);
        voices.follow(&std::array::from_fn(|_| others.next()));
        let start = Instant::now();
        let (mut played, mut quiet) = (0_u64, 0_u32);
        while !stop.load(Relaxed) {
            sleep(ms(4));
            while let Ok(packet) = pull.pop() {
                voices.hear(packet);
            }
            let now = Instant::now();
            let due = ((now - start).as_secs_f64() * RATE) as u64;
            while played < due {
                if played.is_multiple_of(32) {
                    voices.control();
                }
                played += 1;
                if voices.tick()[0].abs() < 0.1 {
                    quiet += 1;
                    continue;
                }
                // After a quarter of a second of nothing, this is a new one.
                if quiet > 12_000 {
                    let late = (now - began).as_secs_f64() % BEEPS;
                    delays.lock().unwrap().push((now, late as f32 * 1000.0));
                }
                quiet = 0;
            }
        }
    });
    talk
}

/// Two rooms at the same time, with lines that are equally bad. In one of them,
/// everybody talks the whole time.
#[test]
fn voices_arrive_soon_and_do_not_hold_up_the_game() {
    let _turn = Turn::wait();
    let server = Server::start(server::Config::default());
    let new = |i| Line::new(server.address, i);
    let lines: Vec<Line> = (1..5).chain(1..5).map(new).collect();
    let voice_lines: Vec<Line> = (61..65).map(new).collect();
    let began = Instant::now();
    let setup = MatchSetup { mode: Mode::Race, road: sim::Road::LongDrive, seed: 4, density: 1 };
    let mut bots = gather(&lines[..4], began, setup);
    bots.extend(gather(&lines[4..], began, setup));
    let mut talks: Vec<Talk> = (0..4).map(|i| talk(&bots[i], voice_lines[i].url(), began)).collect();
    start(&mut bots[..4], began);
    start(&mut bots[4..], began);
    run(&mut bots, began, 20, |b| clock(&b[0]) > 2.0 && clock(&b[4]) > 2.0);

    let from = Instant::now();
    let counted: Vec<_> = voice_lines.iter().map(Line::count).collect();
    run(&mut bots, began, 40, |_| from.elapsed() > ms(27_000));
    let seconds = from.elapsed().as_secs_f64();
    for (i, [up, down]) in rates(&voice_lines, &counted, seconds).into_iter().enumerate() {
        println!("Bot {i}'s voice, everybody talking: {up:.2} kB/s up, {down:.2} kB/s down");
        assert!(up < 6.0 && down < 16.0);
    }
    let ages = |bots: &[Bot], q| share(&mut bots.iter().flat_map(|b| b.ages.clone()).collect::<Vec<_>>(), q);
    let [(with, with_late), (without, without_late)] =
        [&bots[..4], &bots[4..]].map(|b| (ages(b, 0.5), ages(b, 0.95)));
    println!("news with voices {with:.0} ms old (95% {with_late:.0}), without {without:.0} ms (95% {without_late:.0})");
    assert!(with < without + 25.0);

    let since = |talk: &Talk, time| -> Vec<f32> {
        talk.delays.lock().unwrap().iter().filter(|d| d.0 > time).map(|d| d.1).collect()
    };
    let beeps = seconds / BEEPS;
    for (i, talk) in talks.iter().enumerate().skip(1) {
        let mut heard = since(talk, from);
        let share_heard = heard.len() as f64 / beeps;
        let (half, most) = (share(&mut heard, 0.5), share(&mut heard, 0.9));
        println!("Bot {i} heard {:.0}% of the beeps after {half:.0} ms (90% {most:.0})", share_heard * 100.0);
        assert!(share_heard > 0.75 && half < 400.0, "{heard:?}");
    }

    // The voice connection breaks. The game doesn't notice, and it comes back.
    voice_lines[1].cut();
    let cut = Instant::now();
    run(&mut bots, began, 12, |b| {
        assert!(!b[1].session.reconnecting);
        since(&talks[1], cut + ms(1000)).len() >= 2
    });
    // Whoever hangs up is not heard any more.
    talks[0].line = None;
    let gone = Instant::now();
    run(&mut bots, began, 5, |_| gone.elapsed() > ms(3500));
    assert!(since(&talks[2], gone + ms(1200)).is_empty());
}

/// What we add to the delay of the network ourselves.
#[test]
fn a_voice_is_heard_at_once_on_a_perfect_line() {
    let server = Server::start(server::Config::default());
    let url = format!("ws://{}/play", server.address);
    let began = Instant::now();
    let mut bots: Vec<Bot> = (0..2).map(|_| Bot::new("Ann", url.clone(), CarKind::Coupe, 0.0)).collect();
    bots[0].ask(Request::Create);
    run(&mut bots, began, 5, |b| b[0].session.room.is_some());
    let code = bots[0].room().code.clone();
    bots[1].ask(Request::Join(code));
    run(&mut bots, began, 5, |b| b[0].room().players.len() == 2);
    let talks: Vec<Talk> = bots.iter().map(|b| talk(b, url.clone(), began)).collect();
    run(&mut bots, began, 30, |_| talks[1].delays.lock().unwrap().len() > 14);
    let mut delays: Vec<f32> = talks[1].delays.lock().unwrap().iter().skip(1).map(|d| d.1).collect();
    let (half, most) = (share(&mut delays, 0.5), share(&mut delays, 0.9));
    println!("on a perfect line: voices are heard after {half:.0} ms (90% {most:.0})");
    assert!(half < 120.0, "{delays:?}");
    // In a room without anybody, there is nobody to hear.
    assert!(talks[0].delays.lock().unwrap().is_empty());
}

/// The host drops out for good, and later the server stops.
#[test]
fn a_lost_host_is_replaced_and_a_stopping_server_says_so() {
    let config = server::Config { reconnect: ms(1500), ..Default::default() };
    let mut server = Server::start(config);
    let lines: Vec<Line> = (0..2).map(|i| Line::new(server.address, i + 1)).collect();
    let began = Instant::now();
    let mut bots: Vec<Bot> =
        lines.iter().map(|l| Bot::new("Ann", l.url(), CarKind::Coupe, 0.0)).collect();
    bots[0].ask(Request::Create);
    run(&mut bots, began, 5, |b| b[0].session.room.is_some());
    let code = bots[0].room().code.clone();
    bots[1].ask(Request::Join(code));
    run(&mut bots, began, 5, |b| b[1].session.room.is_some());
    assert_eq!(bots[1].room().host, 0);
    bots[1].ask(Request::Start);
    run(&mut bots, began, 5, |b| b[1].session.error.is_some());
    assert_eq!(bots[1].session.error.as_deref(), Some("Only the host can do that."));

    lines[0].down.store(true, Relaxed);
    lines[0].cut();
    run(&mut bots, began, 6, |b| b[1].room().host == 1 && b[1].room().players.len() == 1);
    lines[0].down.store(false, Relaxed);
    run(&mut bots, began, 6, |b| b[0].session.status == Status::Offline);
    let error = bots[0].session.error.clone().unwrap();
    assert!(error.contains("away too long"), "{error}");

    let stopping = Instant::now();
    server.stop();
    assert!(stopping.elapsed() < ms(4000));
    run(&mut bots, began, 3, |b| b[1].session.status == Status::Offline);
    let error = bots[1].session.error.clone().unwrap();
    assert!(error.contains("restarting"), "{error}");
    // And now there is nobody to talk to.
    bots[1].ask(Request::Create);
    assert_eq!(bots[1].session.status, Status::Connecting);
    run(&mut bots, began, 10, |b| b[1].session.status == Status::Offline);
    assert!(bots[1].session.error.as_ref().unwrap().contains("Can't reach the server"));
}

/// Finds lobbies, opens one with a password, and plays in one that has no host.
#[test]
fn lobbies_are_found_and_joined() {
    let config = server::Config { countdown: ms(500), ..Default::default() };
    let config = config.load(
        r#"{"lobbies": [{"name": "Coast race", "course": "Coast Bends", "mode": "race"}]}"#,
    );
    let mut server = Server::start(config.unwrap());
    let url = format!("ws://{}/play", server.address);
    let began = Instant::now();
    let mut browser = Browser::open(&url, None);
    let mut listing = Listing::default();
    let mut look = |until: &dyn Fn(&Listing) -> bool| {
        let end = Instant::now() + ms(5000);
        while !until(&listing) {
            assert!(Instant::now() < end, "{listing:?}");
            sleep(ms(10));
            browser.update(&mut listing);
        }
        listing.clone()
    };
    let list = look(&|l| l.find == Find::Online && l.ping_ms.is_some());
    assert_eq!((list.lobbies.len(), list.may_create), (1, true));
    let race = list.lobbies[0].clone();
    assert!(race.permanent && race.name == "Coast race" && race.players == 0);

    let mut bots: Vec<Bot> =
        ["Ann", "Bob"].map(|name| Bot::new(name, url.clone(), CarKind::Coupe, 0.0)).into();
    let password = |text: &str| protocol::Password(text.into());
    bots[0].ask(Request::Open { name: String::new(), password: password("pässword") });
    run(&mut bots, began, 5, |b| b[0].session.status == Status::Lobby);
    assert!(bots[0].room().locked && bots[0].room().hosted());
    let list = look(&|l| l.lobbies.len() == 2);
    let own = list.lobbies[1].clone();
    assert!(own.locked && own.name == "Ann's lobby" && own.code == bots[0].room().code);

    // Without the password, with a wrong one, and with the right one.
    let tries = [
        (Request::Join(own.code.clone()), "needs a password"),
        (Request::Unlock { code: own.code.clone(), password: password("password") }, "not the password"),
    ];
    for (request, error) in tries {
        bots[1].ask(request);
        run(&mut bots, began, 5, |b| b[1].session.status == Status::Offline);
        assert_eq!(bots[1].session.locked.as_ref(), Some(&own.code));
        assert!(bots[1].session.error.as_ref().unwrap().contains(error));
    }
    bots[1].ask(Request::Unlock { code: own.code.clone(), password: password("pässword") });
    run(&mut bots, began, 5, |b| b[0].room().players.len() == 2);

    // What one says, both read once and in the same order.
    bots[0].ask(Request::Say(protocol::Say::Text("tea?".into())));
    bots[1].ask(Request::Say(protocol::Say::Phrase(1)));
    run(&mut bots, began, 5, |b| b.iter().all(|b| b.session.chat.len() == 2));
    let said = |b: &Bot| b.session.chat.iter().map(|l| (l.from, l.text.clone())).collect::<Vec<_>>();
    assert_eq!(said(&bots[0]), said(&bots[1]));
    assert!(said(&bots[0]).contains(&(0, "tea?".into())));

    // On to the one without a host. The empty lobby is gone from the list.
    for bot in &mut bots {
        bot.ask(Request::Join(race.code.clone()));
    }
    run(&mut bots, began, 5, |b| {
        b.iter().all(|b| b.session.room.iter().any(|r| r.code == race.code && r.players.len() == 2))
    });
    assert!(!bots[0].room().hosted() && bots[0].session.chat.is_empty());
    let list = look(&|l| l.lobbies.len() == 1 && l.lobbies[0].players == 2);
    assert!(!list.lobbies[0].playing);
    bots.iter_mut().for_each(|b| b.ask(Request::SetReady(true)));
    run(&mut bots, began, 5, |b| b[0].session.starts_in.is_some_and(|left| left < 0.6));
    run(&mut bots, began, 5, |b| b.iter().all(|b| b.session.status == Status::Playing && b.world.is_some()));
    look(&|l| l.lobbies[0].playing);

    server.stop();
    look(&|l| matches!(&l.find, Find::Offline(why) if !why.is_empty()) && l.lobbies.is_empty());
}

/// A server for friends only, with rules of its own.
#[test]
fn a_locked_server_with_rules_lets_the_right_ones_in() {
    let config = server::Config::default().load(
        r#"{"name": "Club house", "welcome": "Tea at four", "password": "sésame", "max_players": 3,
            "players_per_lobby": 2, "voice": false, "chat": false, "player_passwords": false,
            "modes": ["race"], "reconnect_seconds": 5}"#,
    );
    let server = Server::start(config.unwrap());
    let url = format!("ws://{}/play", server.address);
    let password = |text: &str| protocol::Password(text.into());
    let look = |browser: &mut Browser, listing: &mut Listing, until: &dyn Fn(&Listing) -> bool| {
        let end = Instant::now() + ms(5000);
        while !until(listing) {
            assert!(Instant::now() < end, "{listing:?}");
            sleep(ms(5));
            browser.update(listing);
        }
    };
    // Only the name can be seen from outside.
    let (mut browser, mut list) = (Browser::open(&url, None), Listing::default());
    look(&mut browser, &mut list, &|l| l.find == Find::Online);
    assert_eq!((list.gate, list.house.name.as_str(), list.house.welcome.as_str()), (Gate::Locked, "Club house", ""));
    assert!(!list.may_create && list.max_players == 0);

    let began = Instant::now();
    let line = Line::new(server.address, 3);
    let mut bots: Vec<Bot> = ["Ann", "Bob", "Cat", "Dan"]
        .map(|name| Bot::new(name, if name == "Bob" { line.url() } else { url.clone() }, CarKind::Coupe, 0.0))
        .into();
    let refused = |bots: &mut [Bot], who: usize, request: Request, why: &str| {
        bots[who].ask(request);
        run(bots, began, 5, |b| b[who].session.status == Status::Offline);
        let error = bots[who].session.error.clone().unwrap();
        assert!(error.contains(why), "{error}");
    };
    refused(&mut bots, 0, Request::Create, "This server needs a password");
    bots[0].ask(Request::Knock(password("open")));
    refused(&mut bots, 0, Request::Create, "This server needs a password");
    assert_eq!(bots[0].online.0.password(&url), None, "a wrong password is not tried again");

    browser.knock(password("simsalabim"), &mut list);
    look(&mut browser, &mut list, &|l| !l.checking);
    assert_eq!((list.gate, list.max_players), (Gate::Wrong, 0));
    browser.knock(password("sésame"), &mut list);
    assert_eq!(list.gate, Gate::Locked);
    look(&mut browser, &mut list, &|l| !l.checking);
    assert_eq!((list.gate, list.max_players, list.may_create), (Gate::Open, 3, true));
    assert!(list.house.welcome == "Tea at four" && !list.house.passwords);
    // The next time nobody is asked for it.
    drop(browser);
    let (mut browser, mut list) = (Browser::open(&url, Some(password("sésame"))), Listing::default());
    look(&mut browser, &mut list, &|l| l.find == Find::Online);
    assert_eq!(list.gate, Gate::Open);

    for bot in &mut bots {
        bot.ask(Request::Knock(password("sésame")));
    }
    let locked = Request::Open { name: String::new(), password: password("x") };
    refused(&mut bots, 0, locked, "can't have a password");
    bots[0].ask(Request::Create);
    run(&mut bots, began, 5, |b| b[0].session.status == Status::Lobby);
    let house = &bots[0].session.house;
    assert!(!house.voice && !house.chat && house.name == "Club house" && house.reconnect == 5);
    assert_eq!((bots[0].room().seats, bots[0].room().setup.mode), (2, Mode::Race));
    let code = bots[0].room().code.clone();
    bots[1].ask(Request::Join(code.clone()));
    run(&mut bots, began, 5, |b| b[0].room().players.len() == 2);
    refused(&mut bots, 2, Request::Join(code), "full");
    bots[2].ask(Request::Create);
    run(&mut bots, began, 5, |b| b[2].session.status == Status::Lobby);
    refused(&mut bots, 3, Request::Create, "full");
    look(&mut browser, &mut list, &|l| l.players == 3);
    assert!(!list.may_create);

    // No chat, and no golf.
    bots[0].ask(Request::Say(protocol::Say::Text("hello?".into())));
    run(&mut bots, began, 5, |b| b[0].session.error.is_some());
    assert_eq!(bots[0].session.error.as_deref(), Some("That is not possible on this server."));
    bots[0].session.error = None;
    let golf = MatchSetup { mode: Mode::Golf, ..bots[0].room().setup };
    bots[0].ask(Request::SetSetup(golf));
    run(&mut bots, began, 5, |b| b[0].session.error.is_some());
    assert!(bots[0].room().setup.mode == Mode::Race && bots[1].session.chat.is_empty());

    // Back after a moment, and given up when the server gives up.
    line.cut();
    run(&mut bots, began, 5, |b| b[1].session.reconnecting);
    run(&mut bots, began, 5, |b| !b[1].session.reconnecting && b[1].session.room.is_some());
    line.down.store(true, Relaxed);
    line.cut();
    let cut = Instant::now();
    run(&mut bots, began, 14, |b| b[1].session.status == Status::Offline);
    assert!(cut.elapsed() > ms(4500), "{:?}", cut.elapsed());
    assert!(bots[1].session.error.as_ref().unwrap().contains("was lost"));
}

/// Speaks WebSocket without any of the game's manners.
mod rude {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::Message};

    pub type Socket = WebSocketStream<tokio::net::TcpStream>;

    pub async fn connect(address: std::net::SocketAddr) -> Result<Socket, String> {
        open(address, "play").await
    }

    pub async fn open(address: std::net::SocketAddr, door: &str) -> Result<Socket, String> {
        let stream = tokio::net::TcpStream::connect(address).await.unwrap();
        let url = format!("ws://{address}/{door}");
        client_async(url, stream).await.map(|c| c.0).map_err(|e| e.to_string())
    }

    pub async fn send(socket: &mut Socket, bytes: Vec<u8>) {
        let _ = socket.send(Message::Binary(bytes.into())).await;
    }

    /// Everything until the connection closes.
    pub async fn rest(socket: &mut Socket) -> Vec<Vec<u8>> {
        let mut all = Vec::new();
        while let Some(Ok(message)) = socket.next().await {
            if let Message::Binary(bytes) = message {
                all.push(bytes.to_vec());
            }
        }
        all
    }
}

#[test]
fn bad_clients_are_turned_away_and_the_server_carries_on() {
    use protocol::{Enter, Hello, Refusal, ToClient, ToServer};
    let config = server::Config { silence: ms(1500), ..Default::default() };
    let server = Server::start(config);
    let at = server.address;
    assert!(server.health().starts_with("HTTP/1.1 200 OK"));
    assert!(ask(at, "GET /secret HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 404"));
    assert!(ask(at, "GET /play HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 426"));
    assert_eq!(ask(at, "\0\u{1}nonsense\r\n\r\n"), "");
    assert_eq!(ask(at, &"x".repeat(20_000)), "");

    let hello = |enter| protocol::encode_hello(&Hello { name: "R".into(), car: 0, look: Default::default(), password: Default::default(), enter });
    let create = || Enter::Create { name: String::new(), password: Default::default() };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        // Another version hears ours, and nothing else.
        let mut s = rude::connect(at).await.unwrap();
        let mut old = hello(create());
        old[3] = 77;
        rude::send(&mut s, old).await;
        assert_eq!(rude::rest(&mut s).await, [protocol::version_reply()]);

        // Garbage, before and after the welcome, and messages that are too long.
        let mut s = rude::connect(at).await.unwrap();
        rude::send(&mut s, vec![1, 2, 3]).await;
        assert!(rude::rest(&mut s).await.is_empty());
        for bad in [vec![255; 40], vec![0; 100_000]] {
            let mut s = rude::connect(at).await.unwrap();
            rude::send(&mut s, hello(create())).await;
            let long = bad.len() > 1000;
            rude::send(&mut s, bad).await;
            let heard = rude::rest(&mut s).await;
            // Hanging up on a message that is too long may lose the greeting.
            assert!(!heard.is_empty() || long, "no greeting");
            if let Some(first) = heard.first() {
                let greeting = protocol::decode_greeting(first);
                assert!(greeting.is_ok(), "{greeting:?} from {heard:?}");
            }
        }
        // A flood.
        let mut s = rude::connect(at).await.unwrap();
        rude::send(&mut s, hello(create())).await;
        for _ in 0..3000 {
            rude::send(&mut s, protocol::encode(&ToServer::Ping(0))).await;
        }
        let kicked = protocol::encode(&ToClient::Closed(Refusal::Kicked));
        let heard = tokio::time::timeout(ms(5000), rude::rest(&mut s)).await.unwrap();
        // The goodbye may be lost if the flood is still pouring in.
        assert!(heard.last() == Some(&kicked) || heard.len() < 900);

        // A connection that goes quiet is dropped.
        let mut s = rude::connect(at).await.unwrap();
        rude::send(&mut s, hello(create())).await;
        let quiet = Instant::now();
        tokio::time::timeout(ms(5000), rude::rest(&mut s)).await.unwrap();
        assert!(quiet.elapsed() > ms(1300));

        // The list of lobbies isn't there to be talked to, and comes at once.
        let mut s = rude::open(at, "lobbies").await.unwrap();
        rude::send(&mut s, vec![1, 2, 3]).await;
        let heard = tokio::time::timeout(ms(1000), rude::rest(&mut s)).await.unwrap();
        assert!(heard.len() <= 1 && heard.iter().all(|b| protocol::decode_lobbies(b).is_ok()));

        // Too many at once from one address.
        let mut open = Vec::new();
        let refused = loop {
            match rude::connect(at).await {
                Ok(s) => open.push(s),
                Err(error) => break error,
            }
        };
        assert!(open.len() <= 16 && refused.contains("429"), "{} {refused}", open.len());
    });
    assert!(server.health().starts_with("HTTP/1.1 200 OK"));
}

/// A server from the future.
#[test]
fn a_newer_server_means_update_needed() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    spawn(move || {
        use tokio_tungstenite::tungstenite::{Message, accept};
        let mut socket = accept(listener.accept().unwrap().0).unwrap();
        let _ = socket.read();
        let mut reply = protocol::version_reply();
        reply[3] = 200;
        reply.extend([1, 2, 3]);
        let _ = socket.send(Message::Binary(reply.into()));
        let _ = socket.read();
    });
    let mut bots = [Bot::new("A", format!("ws://{address}/play"), CarKind::Coupe, 0.0)];
    bots[0].ask(Request::Create);
    run(&mut bots, Instant::now(), 5, |b| b[0].session.status == Status::Offline);
    assert!(bots[0].session.error.as_ref().unwrap().starts_with("Update needed"));
}

/// The server turns away whoever says they drive somebody else's car.
#[test]
fn the_game_drives_the_car_of_its_own_place() {
    for slot in 0..4 {
        let mut game = crate::Game::new(MatchSetup::default(), CarKind::Muscle, true);
        game.line_up(slot);
        let w = &game.world;
        assert_eq!((w.ride, w.me as usize), (w.own(slot), slot));
        assert_eq!((w.car.x, w.car.s), sim::grid(slot));
    }
}
