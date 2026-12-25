//! Whole matches: a real server on a real socket, and bots that play through
//! the same code as the game, over connections made slow and unreliable.

use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc,
    },
    thread::{sleep, spawn},
    time::{Duration, Instant},
};

use sim::{CarKind, Mode, World};

use super::{*, trouble::{Delay, Trouble}};
use crate::{SPACINGS, people::Character, shop::Wear};

const FRAME: Duration = Duration::from_millis(8);

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

// ---------------------------------------------------------------- Server

pub struct Server {
    pub address: SocketAddr,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Server {
    pub fn start(config: server::Config) -> Self {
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

/// Passes a connection on, late and unsteadily.
pub struct Line {
    address: SocketAddr,
    open: Arc<Mutex<Vec<TcpStream>>>,
    /// While set, new connections are dropped.
    pub down: Arc<AtomicBool>,
}

impl Line {
    pub fn new(server: SocketAddr, seed: u64) -> Self {
        Self::with(server, seed, Trouble(50, 25, 700, 0))
    }

    fn with(server: SocketAddr, seed: u64, trouble: Trouble) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let line = Self {
            address: listener.local_addr().unwrap(),
            open: Arc::default(),
            down: Arc::default(),
        };
        let (open, down) = (line.open.clone(), line.down.clone());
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
                pump(near, far, seed, trouble);
                pump(back.0, back.1, seed + 50, trouble);
            }
        });
        line
    }

    pub fn url(&self) -> String {
        format!("ws://{}/play", self.address)
    }

    pub fn cut(&self) {
        for s in self.open.lock().unwrap().drain(..) {
            let _ = s.shutdown(Shutdown::Both);
        }
    }

}

fn pump(mut from: TcpStream, mut to: TcpStream, seed: u64, trouble: Trouble) {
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
        let mut delay = Delay::new(trouble, seed);
        let mut buffer = [0; 4096];
        while let Ok(n) = from.read(&mut buffer) {
            if n == 0 {
                break;
            }
            if push.send((delay.due(), buffer[..n].to_vec())).is_err() {
                break;
            }
        }
    });
}

// ------------------------------------------------------------------ Bots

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
    /// The traffic at every whole second of the match.
    traffic: HashMap<u32, Road>,
    /// The step of each of our strokes.
    strokes: Vec<u32>,
    stolen: u32,
    slowest_catch_up: u32,
    pushes: Pushes,
    /// Kept straight behind the giant ball, so far off its middle.
    rails: Option<f32>,
}

/// What one of them saw of the giant ball.
#[derive(Default)]
struct Pushes {
    /// At which step it was where on their screen, and how many goals there had been.
    seen: HashMap<u32, (f32, f32, u8)>,
    /// How far each word of the server moved it.
    corrected: Vec<f32>,
    /// Steps right behind it with full gas, and how many of those the car didn't touch it.
    pushing: u32,
    off: u32,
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
            traffic: HashMap::new(),
            strokes: Vec::new(),
            stolen: 0,
            slowest_catch_up: 0,
            pushes: Pushes::default(),
            rails: None,
        }
    }

    fn ask(&mut self, request: Request) {
        self.online.0.request(&request, &self.settings, &mut self.session);
    }

    fn drive(&mut self, world: &mut World) -> sim::Input {
        if world.clock < self.late {
            return Default::default();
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

    /// One frame, just like `receive` and `advance` in the game.
    fn frame(&mut self) {
        let now = Instant::now();
        self.online.0.dress(&self.settings);
        if let Some(setup) = self.online.0.update(now, &mut self.session) {
            let world = World::with_mode(setup.seed, SPACINGS[setup.density].0, setup.mode)
                .with_road(setup.road)
                .with_harm(setup.harm)
                .with_weather(setup.weather.decide(setup.seed));
            let world = if setup.tug { world.with_tug() } else { world };
            let world = world
                .with_car(self.online.0.car())
                .with_slot(self.online.0.slot());
            let world = self.world.insert(world);
            self.online.0.line_up(world);
            world.show_intro();
            self.matches += 1;
            self.strokes.clear();
            self.traffic.clear();
        }
        let Some(mut world) = self.world.take() else { return };
        self.play(&mut world, now);
        self.world = Some(world);
    }

    fn play(&mut self, world: &mut World, now: Instant) {
        let Some(due) = self.online.due(now, world) else { return };
        if due.steps == 0 {
            return;
        }
        let mut events = Vec::new();
        let ball = world.tug.as_ref().map(|t| (t.heard(), t.ball, t.kickoff));
        self.online.settle(world, &mut events);
        self.look_at_ball(world, ball);
        self.slowest_catch_up = self.slowest_catch_up.max(due.steps);
        let drive = self.drive(world);
        let drive = if self.rails.is_some() { sim::Input { steer: 0.0, ..drive } } else { drive };
        for i in 0..due.steps {
            let before = events.len();
            if let (Some(aside), Some(tug)) = (self.rails.filter(|_| world.clock > 0.0), &world.tug) {
                let way = sim::tug::way(world.me.into());
                (world.car.x, world.car.drift, world.car.spin) = (tug.shown().x + aside * way, 0.0, 0.0);
                world.car.yaw = if way < 0.0 { std::f32::consts::PI } else { 0.0 };
            }
            world.step(if i < due.steered { drive } else { Default::default() }, &mut events);
            self.online.stepped(world, &events[before..]);
            self.look_at_push(world, &drive);
            if world.tick.is_multiple_of(sim::TICK_RATE) {
                let all = 0..world.traffic.vehicles.len();
                let road = all.map(|i| world.vehicle(i).map(|b| (b.x, b.s, world.loose_at(i).is_some())));
                self.traffic.insert(world.tick, road.collect());
            }
        }
        self.strokes.resize(world.strokes as usize, world.tick);
        self.stolen += events.iter().filter(|e| matches!(e, sim::Event::HitOther(_))).count() as u32;
    }

    /// How far it was corrected, if the server has said something new. Not at the start, before it is touched.
    fn look_at_ball(&mut self, world: &World, before: Option<(Option<u32>, sim::tug::Giant, u8)>) {
        let (Some(tug), Some((heard, ball, kickoff))) = (&world.tug, before) else { return };
        if tug.heard() != heard && world.clock > 4.0 && tug.kickoff == kickoff && !tug.game.is_up(world.tick) {
            self.pushes.corrected.push((tug.ball.x - ball.x).hypot(tug.ball.s - ball.s));
        }
    }

    fn look_at_push(&mut self, world: &World, drive: &sim::Input) {
        let Some(tug) = &world.tug else { return };
        let ball = tug.shown();
        if tug.game.is_up(world.tick) {
            return;
        }
        self.pushes.seen.insert(world.tick, (ball.x, ball.s, tug.kickoff));
        let way = sim::tug::way(world.me.into());
        let gap = (ball.s - world.car.s) * way - world.car.kind.spec().half_length;
        let behind = (0.0..sim::tug::RADIUS + 3.0).contains(&gap) && (ball.x - world.car.x).abs() < sim::tug::RADIUS;
        if world.clock > 6.0 && behind && drive.throttle == 1.0 && world.car.heading().cos() * way > 0.7 {
            self.pushes.pushing += 1;
            self.pushes.off += u32::from(!tug.is_pushed(world.tick, 1));
        }
    }

    fn room(&self) -> &Room {
        self.session.played().expect("in a room")
    }

    fn me(&self) -> &Player {
        let room = self.room();
        room.players.iter().find(|p| p.id == room.you).unwrap()
    }
}

/// Runs frames until `done`, or fails after `limit` seconds.
#[track_caller]
fn run(bots: &mut [Bot], limit: u64, mut done: impl FnMut(&mut [Bot]) -> bool) {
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
        bots.iter_mut().for_each(|b| b.frame());
        sleep((start + FRAME).saturating_duration_since(Instant::now()));
    }
}

/// Four players in one room, ready to start.
fn gather(lines: &[Line], setup: MatchSetup) -> Vec<Bot> {
    let cars = [CarKind::Bus, CarKind::Muscle, CarKind::Coupe, CarKind::Police];
    let mut bots: Vec<Bot> = (0..4)
        .map(|i| Bot::new(&format!("Bot {i}"), lines[i].url(), cars[i], i as f32 * 0.4))
        .collect();
    bots[0].ask(Request::Create);
    run(&mut bots, 5, |b| b[0].session.status == Status::Lobby);
    let code = bots[0].room().code.clone();
    // One by one, so that everyone's place in the room is known.
    for i in 1..4 {
        bots[i].ask(Request::Join(code.to_lowercase()));
        run(&mut bots, 5, |b| {
            b[..=i].iter().all(|b| b.session.room.iter().any(|r| r.players.len() == i + 1))
        });
    }
    // The host doesn't wait for the server to see it, and two quick changes are two.
    let half = MatchSetup { contact: !setup.contact, ..setup };
    for wish in [half, setup] {
        bots[0].ask(Request::SetSetup(wish));
        assert_eq!(bots[0].room().setup, wish);
    }
    bots[2].ask(Request::SetCar(CarKind::IceCream));
    for bot in &mut bots {
        bot.ask(Request::SetReady(true));
    }
    run(&mut bots, 5, |b| {
        b.iter().all(|b| b.room().setup == setup && b.room().players.iter().all(|p| p.ready))
    });
    let seen: Vec<CarKind> = bots[1].room().players.iter().map(|p| p.car).collect();
    assert_eq!(seen, [cars[0], cars[1], CarKind::IceCream, cars[3]]);
    // Everybody sees who drives, also after a change of clothes.
    bots[1].settings.driver = Character::random(99);
    bots[2].settings.wear = Wear::from_text("gold cow donut glow_disco plate_gold ball_eight trail_ducks horn_goat");
    let outfits: Vec<_> = bots.iter().map(|b| (b.settings.driver, b.settings.wear)).collect();
    assert!(outfits[2].1 != Wear::default());
    run(&mut bots, 5, |b| {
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

/// Traffic on the rails is in the same place for everybody at the same step.
fn check_traffic(bots: &[Bot]) {
    let (mut same, mut wrong) = (0, 0);
    for (tick, road) in &bots[0].traffic {
        for other in bots[1..].iter().filter_map(|b| b.traffic.get(tick)) {
            for (a, b) in road.iter().zip(other) {
                let (Some(a), Some(b)) = (a, b) else { continue };
                // What is off the rails may be on its way to us.
                if a.2 || b.2 {
                    continue;
                }
                // Round the end of the loop.
                let ds = (a.1 - b.1).abs();
                let gap = (a.0 - b.0).hypot(ds.min((5400.0 - ds).abs()));
                if gap < 0.02 { same += 1 } else { wrong += 1 }
            }
        }
    }
    assert!(same > 5000 && wrong * 1000 < same, "{wrong} wrong, {same} right");
}

fn clock(b: &Bot) -> f32 {
    b.world.as_ref().unwrap().clock
}

fn start(bots: &mut [Bot]) {
    bots[0].ask(Request::Start);
    run(bots, 5, |b| b.iter().all(|b| b.session.status == Status::Playing));
}

/// Everybody is on the grid, in a place of their own, and stays there until the go.
fn check_grid(bots: &mut [Bot]) {
    run(bots, 6, |b| b.iter().all(|b| b.world.as_ref().unwrap().tick > 600));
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
    run(bots, 8, |b| {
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

/// Everything that can happen in a match, in one: a lost connection, a computer that
/// hangs, somebody who comes too late, thieves of balls, time running out and a new host.
#[test]
fn four_players_play_a_match() {
    let config = server::Config { match_limit: ms(9_000), ..Default::default() };
    let server = Server::start(config);
    let lines: Vec<Line> = (0..4).map(|i| Line::new(server.address, i + 21)).collect();
    let setup = MatchSetup { mode: Mode::Golf, road: sim::Road::LongDrive, seed: 3, density: 0, ..MatchSetup::default() };
    let mut bots = gather(&lines, setup);
    bots[1].thief_of = Some(0);
    bots[3].thief_of = Some(2);
    start(&mut bots);
    check_grid(&mut bots);

    // Bot 2 loses its connection for a second.
    run(&mut bots, 20, |b| clock(&b[0]) > 1.0);
    lines[2].down.store(true, Relaxed);
    lines[2].cut();
    run(&mut bots, 5, |b| b[2].session.reconnecting && !b[0].room().players[2].connected);
    assert_eq!(bots[2].session.status, Status::Playing, "keeps driving meanwhile");
    lines[2].down.store(false, Relaxed);
    run(&mut bots, 8, |b| {
        !b[2].session.reconnecting && b[0].room().players[2].connected && b[2].session.error.is_none()
    });

    // Behind the menus another world plays, which the match must leave alone.
    assert!(bots[0].online.due(Instant::now(), &mut World::new(1, 60.0)).is_none());

    // Bot 3's computer hangs for a second and a half.
    let hang = Instant::now() + ms(1500);
    run(&mut bots[..3], 5, |_| Instant::now() > hang);
    run(&mut bots, 5, |b| b[3].world.as_ref().unwrap().tick + 12 > b[0].world.as_ref().unwrap().tick);
    assert!(bots[3].slowest_catch_up >= 300);

    // Somebody comes too late, and the room is full.
    let mut late = Bot::new("Bot 0", format!("ws://{}/play", server.address), CarKind::Bus, 0.0);
    late.ask(Request::Join(bots[0].room().code.clone()));
    bots.push(late);
    run(&mut bots, 5, |b| b[4].session.error.is_some());
    assert_eq!(bots[4].session.error.as_deref(), Some("That room is full."));
    assert_eq!(bots[4].session.status, Status::Offline);
    bots.pop();

    run(&mut bots, 40, |b| b.iter().all(|b| b.session.status == Status::Results));
    for bot in &mut bots {
        assert!(bot.online.due(Instant::now(), bot.world.as_mut().unwrap()).is_none(), "results end the match");
        assert!(bot.session.remotes.is_empty());
    }
    check_results(&bots);
    check_traffic(&bots);
    assert!(bots.iter().any(|b| b.stolen > 0), "nobody hit another's ball");

    // The host leaves, the next one takes over, while somebody still looks at the results.
    drop(bots.remove(0));
    for bot in &mut bots[..2] {
        bot.ask(Request::Back);
        assert_eq!(bot.session.status, Status::Lobby, "at once");
    }
    run(&mut bots, 5, |b| {
        let first = b[0].room().you;
        b.iter().all(|x| x.session.room.as_ref().unwrap().host == first)
    });
    assert!(bots[0].room().players.len() == 3 && bots[0].me().result.is_none());
    bots[1].ask(Request::SetReady(true));
    run(&mut bots, 5, |b| b[0].room().players.iter().map(|p| (p.ready, p.reading)).eq([(false, false), (true, false), (false, true)]));
    assert_eq!((bots[2].session.status, bots[2].room().players.len()), (Status::Results, 4));

    // When the last one is gone, so is the room.
    bots.clear();
    let end = Instant::now() + ms(4000);
    while !server.health().contains("rooms 0\nplayers 0") {
        assert!(Instant::now() < end, "{}", server.health());
        sleep(ms(50));
    }
}

// ---------------------------------------------------------- The giant ball

/// How a Tug of War went on lines like these.
#[derive(Debug)]
struct Pulled {
    /// The largest 5% of the corrections begin here, for each of them, in meters.
    corrected: Vec<f32>,
    /// How much the ball trembles on the screen of each of them, as its usual change of speed in m/s².
    shaken: Vec<f32>,
    /// The same for how far their screens are apart.
    apart: f32,
    /// Share of the time in which a car that pushes doesn't touch it.
    off: Vec<f32>,
    /// How far it got down the road.
    moved: f32,
    /// How much of the time they pushed at all.
    pushed: Vec<f32>,
}

fn worst(mut all: Vec<f32>) -> f32 {
    all.sort_by(f32::total_cmp);
    all.get(all.len() * 95 / 100).copied().unwrap_or(f32::NAN)
}

/// Everybody pushes for 20 seconds, each on a line of their own. The ball soon slips away to the side, and whoever
/// chases it doesn't touch it. So for that it takes cars on `rails`, straight behind it.
fn pull(players: &[(CarKind, Trouble)], rails: bool) -> Pulled {
    const SECONDS: f32 = 20.0;
    let house = protocol::House::default().with_tug();
    let server = Server::start(server::Config { house, ..Default::default() });
    let lines: Vec<Line> = players.iter().enumerate().map(|(i, p)| Line::with(server.address, i as u64 + 61, p.1)).collect();
    let mut bots: Vec<Bot> = players.iter().zip(&lines).enumerate().map(|(i, (p, line))| Bot::new(&format!("Bot {i}"), line.url(), p.0, 0.0)).collect();
    for (i, bot) in bots.iter_mut().enumerate().filter(|_| rails) {
        // Two of a team side by side.
        bot.rails = Some(if players.len() < 3 { 0.0 } else if i < 2 { 1.05 } else { -1.05 });
    }
    bots[0].ask(Request::Create);
    run(&mut bots, 8, |b| b[0].session.status == Status::Lobby);
    let setup = MatchSetup { mode: Mode::Race, tug: true, ..MatchSetup::default() }.tidy();
    bots[0].ask(Request::SetSetup(setup));
    let code = bots[0].room().code.clone();
    for i in 1..bots.len() {
        bots[i].ask(Request::Join(code.clone()));
        run(&mut bots, 8, |b| b[..=i].iter().all(|b| b.session.room.iter().any(|r| r.players.len() == i + 1)));
    }
    for bot in &mut bots {
        bot.ask(Request::SetReady(true));
    }
    run(&mut bots, 8, |b| b.iter().all(|b| b.room().setup == setup && b.room().players.iter().all(|p| p.ready)));
    bots[0].ask(Request::Start);
    run(&mut bots, 8, |b| b.iter().all(|b| b.session.status == Status::Playing));
    run(&mut bots, 40, |b| b.iter().all(|b| clock(b) > 4.0 + SECONDS));

    let from = sim::GO_TICK + 4 * sim::TICK_RATE;
    let mut apart = Vec::new();
    for tick in (from..from + SECONDS as u32 * sim::TICK_RATE).step_by(24) {
        let all: Vec<(f32, f32, u8)> = bots.iter().filter_map(|b| b.pushes.seen.get(&tick).copied()).collect();
        if all.windows(2).any(|two| two[0].2 != two[1].2) {
            // Not everybody has heard of a goal yet.
            continue;
        }
        let far = |a: &(f32, f32, u8)| all.iter().map(|b| (a.0 - b.0).hypot(a.1 - b.1)).fold(0.0, f32::max);
        apart.push(all.iter().map(far).fold(0.0, f32::max));
    }
    let shaken = |b: &Bot| {
        // From one picture to the next.
        let at = |tick: u32| b.pushes.seen.get(&tick).copied();
        let all: Vec<f32> = (from..from + SECONDS as u32 * sim::TICK_RATE).step_by(4).filter_map(|t| {
            let (a, b, c) = (at(t - 4)?, at(t)?, at(t + 4)?);
            let more = |a: f32, b: f32, c: f32| (a - 2.0 * b + c) * 3600.0;
            (a.2 == c.2).then(|| more(a.0, b.0, c.0).powi(2) + more(a.1, b.1, c.1).powi(2))
        }).collect();
        (all.iter().sum::<f32>() / all.len().max(1) as f32).sqrt()
    };
    let share = |a: u32, b: u32| a as f32 / b.max(1) as f32;
    Pulled {
        shaken: bots.iter().map(shaken).collect(),
        corrected: bots.iter().map(|b| worst(b.pushes.corrected.clone())).collect(),
        apart: worst(apart),
        off: bots.iter().map(|b| share(b.pushes.off, b.pushes.pushing)).collect(),
        moved: bots[0].world.as_ref().unwrap().tug.as_ref().unwrap().shown().s - sim::tug::MIDDLE,
        pushed: bots.iter().map(|b| share(b.pushes.pushing, (SECONDS - 2.0) as u32 * sim::TICK_RATE)).collect(),
    }
}

const FOUR: [CarKind; 4] = [CarKind::Coupe, CarKind::Police, CarKind::Pickup, CarKind::GolfCart];

/// The server falls silent now and then, and nobody may notice more of it than this.
#[test]
fn four_push_a_ball_over_bad_lines() {
    let players = FOUR.map(|car| (car, Trouble(50, 25, 700, 0)));
    std::thread::scope(|scope| {
        for rails in [false, true] {
            scope.spawn(move || {
                let pulled = pull(&players, rails);
                println!("{pulled:?}");
                assert!(pulled.corrected.iter().all(|c| *c <= 0.10) && pulled.apart <= 1.2, "{pulled:?}");
                assert!(!rails || pulled.off.iter().all(|o| *o <= 0.12) && pulled.pushed.iter().all(|p| *p > 0.9), "{pulled:?}");
            });
        }
    });
}

/// Equal cars stay where they are, whoever has the better line.
#[test]
fn a_quick_line_doesnt_push_harder() {
    let pulled = pull(&[(CarKind::Coupe, Trouble(15, 5, 0, 0)), (CarKind::Coupe, Trouble(75, 20, 0, 1))], true);
    println!("{pulled:?}");
    assert!(pulled.moved.abs() <= 3.0, "{pulled:?}");
}

/// The table that says whether this works at all. Look at it after any change to `sim::tug`.
#[test]
#[ignore = "takes a while, and is for reading"]
fn tug_on_all_lines() {
    let good = Trouble(40, 12, 0, 1);
    let same = |t: Trouble| FOUR.map(|car| (car, t)).to_vec();
    let mut slow = same(good);
    slow[1].1 = Trouble(150, 30, 0, 1);
    let two = vec![(CarKind::Coupe, good), (CarKind::Pickup, good)];
    let all = [
        ("four, no trouble", same(Trouble(1, 1, 0, 0))),
        ("two, 40", two),
        ("four, 75", same(Trouble(75, 20, 0, 1))),
        ("four, 50 with silences", same(Trouble(50, 25, 700, 0))),
        ("three, 40, and one, 150", slow),
        ("15 against 75", vec![(CarKind::Coupe, Trouble(15, 5, 0, 0)), (CarKind::Coupe, Trouble(75, 20, 0, 1))]),
        ("75 against 15", vec![(CarKind::Coupe, Trouble(75, 20, 0, 1)), (CarKind::Coupe, Trouble(15, 5, 0, 0))]),
    ];
    std::thread::scope(|scope| {
        for ((name, players), rails) in all.iter().flat_map(|a| [(a, false), (a, true)]) {
            scope.spawn(move || {
                let p = pull(players, rails);
                let list = |all: &[f32], much: f32| all.iter().map(|v| format!("{:.1}", v * much)).collect::<Vec<_>>().join(" ");
                println!("{name:24} {} corrections {} cm, shaken {} m/s², apart {:.2} m, off {} %, pushed {} %, moved {:.1} m", if rails { "straight" } else { "free    " }, list(&p.corrected, 100.0), list(&p.shaken, 1.0), p.apart, list(&p.off, 100.0), list(&p.pushed, 100.0), p.moved);
            });
        }
    });
}

// ---------------------------------------------------------------- Voices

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

    let line = Line::new(server.address, 3);
    let mut bots: Vec<Bot> = ["Ann", "Bob", "Cat", "Dan"]
        .map(|name| Bot::new(name, if name == "Bob" { line.url() } else { url.clone() }, CarKind::Coupe, 0.0))
        .into();
    let refused = |bots: &mut [Bot], who: usize, request: Request, why: &str| {
        bots[who].ask(request);
        run(bots, 5, |b| b[who].session.status == Status::Offline);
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
    run(&mut bots, 5, |b| b[0].session.status == Status::Lobby);
    let house = &bots[0].session.house;
    assert!(!house.voice && !house.chat && house.name == "Club house" && house.reconnect == 5);
    assert_eq!((bots[0].room().seats, bots[0].room().setup.mode), (2, Mode::Race));
    let code = bots[0].room().code.clone();
    bots[1].ask(Request::Join(code.clone()));
    run(&mut bots, 5, |b| b[0].room().players.len() == 2);
    refused(&mut bots, 2, Request::Join(code), "full");
    bots[2].ask(Request::Create);
    run(&mut bots, 5, |b| b[2].session.status == Status::Lobby);
    refused(&mut bots, 3, Request::Create, "full");
    look(&mut browser, &mut list, &|l| l.players == 3);
    assert!(!list.may_create);

    // No chat, and no golf.
    bots[0].ask(Request::Say(protocol::Say::Text("hello?".into())));
    run(&mut bots, 5, |b| b[0].session.error.is_some());
    assert_eq!(bots[0].session.error.as_deref(), Some("That is not possible on this server."));
    bots[0].session.error = None;
    let golf = MatchSetup { mode: Mode::Golf, ..bots[0].room().setup };
    bots[0].ask(Request::SetSetup(golf));
    run(&mut bots, 5, |b| b[0].session.error.is_some());
    assert!(bots[0].room().setup.mode == Mode::Race && bots[1].session.chat.is_empty());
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
    run(&mut bots, 5, |b| b[0].session.status == Status::Offline);
    assert_eq!(bots[0].session.error.as_deref(), Some(protocol::NEWER));
}
