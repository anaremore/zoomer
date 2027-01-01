use super::{store::*, *};
use futures_util::{SinkExt, StreamExt};
use identity::boards::{Week, entry};
use protocol::{Ask, Desk, Listing, Mode, When, decode_desk, decode_reply, encode_ask};
use sim::{COUNTDOWN_TICKS, Harm, Input, Phase, Recorder, Road, Weather, bot};
use std::net::SocketAddr;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::Message};

/// An empty folder that goes away again.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("zoomer-boards-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    pub fn file(&self) -> PathBuf {
        self.0.join("boards.db")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn setup(week: &Week, car: CarKind) -> Setup {
    let (road, mode, density) = (Road::LongDrive, sim::Mode::Race, 0);
    Setup { road, mode, density, car, harm: Harm::Normal, weather: Weather::Clear, tires: Default::default(), seed: week.seed(road, mode, density) }
}

/// A round from start to end, by the bot or whoever `drive` is.
fn play(setup: Setup, mut drive: impl FnMut(&sim::World) -> Input) -> Recording {
    let (mut world, mut recorder) = (setup.world(), Recorder::new(setup));
    while world.phase != Phase::Done {
        let input = recorder.take(drive(&world));
        world.step(input, &mut Vec::new());
    }
    recorder.finish(&world).unwrap()
}

fn by_bot(setup: Setup) -> Recording {
    let mut wanted = Input::default();
    play(setup, |w| {
        if w.tick % 8 == 0 {
            wanted = bot::drive(w);
        }
        wanted
    })
}

/// They are ranked in ways of their own, and only the traffic of the week counts there too.
#[tokio::test(flavor = "multi_thread")]
async fn mini_golf_cut_up_and_downhill_count() {
    let folder = Folder::new("special");
    let table = Table::open(&folder).await;
    let week = table.visit().await.week().await;
    let player = Identity::new().unwrap();
    let card = card("Mika", Shown::Name, now()).sign(&player).unwrap();
    let base = setup(&week, CarKind::GolfCart);
    let putts = Setup { road: Road::PuttPalace, mode: sim::Mode::Golf, density: sim::NO_TRAFFIC, seed: week.seed(Road::PuttPalace, sim::Mode::Race, 1), ..base };
    let first = week.next_run(5);
    let run = |seed| Setup { road: Road::CutUp, mode: sim::Mode::Race, density: 2, harm: Harm::Off, car: CarKind::Coupe, seed, ..base };
    assert!(week.has(Road::CutUp, sim::Mode::Race, 2, first) && week.next_run(first) != first);
    let mut seed = first;
    (0..Week::RUNS).for_each(|_| seed = week.next_run(seed));
    assert_eq!(seed, first, "all of them have their turn");
    let hill = Setup { road: Road::Downhill, mode: sim::Mode::Race, density: sim::NO_TRAFFIC, harm: Harm::Off, car: CarKind::Scooter, seed: week.seed(Road::Downhill, sim::Mode::Race, sim::NO_TRAFFIC), ..base };
    for (setup, counts) in [(putts, true), (run(first), true), (hill, true), (Setup { seed: 5, ..hill }, false), (run(5), false), (Setup { car: CarKind::Coupe, ..putts }, false)] {
        let round = by_bot(setup);
        // Nobody may sit there silent for as long as the bot can take.
        let mut visit = table.visit().await;
        let verdict = visit.hand_in(player.sign_recording(&round).unwrap(), card.clone()).await;
        assert_eq!(matches!(verdict, Verdict::Counts { best: true, week: Some((1, 1)), .. }), counts, "{setup:?} {verdict:?}");
        if counts {
            let board = Board { solo: true, rules: sim::rules_of(setup.car), road: setup.road.index(), mode: setup.mode.into(), density: setup.density, damage: setup.harm.index(), weather: 0 };
            let class = Class::of(setup.car.index());
            let Some(Reply::Board(mut found)) = visit.ask(Ask::Board(Query { board, when: When::Always, class, me: None, friends: false }, vec![])).await else { panic!("no board") };
            let row = found.rows.remove(0);
            assert_eq!((row.ticks, row.strokes, row.style_strokes), (round.claim.ticks, round.claim.strokes, round.claim.style_strokes));
        }
    }
    table.close().await;
}

/// What the judge writes down about it.
fn trace(round: &Recording) -> Vec<u8> {
    let (mut playback, mut trace) = (round.playback().unwrap(), Vec::new());
    loop {
        if playback.world.tick % (sim::TICK_RATE / MARKS) == 0 {
            trace.extend(mark(&playback.world.car));
        }
        if playback.step().is_some() {
            return trace;
        }
    }
}

/// The same round begun a little later is still the same, and what others do on the same road never is.
#[test]
fn only_the_same_hand_makes_a_copy() {
    // A round, by somebody who thinks so often and does everything so many steps late.
    let drives = |road, density, every: u32, late: u32, drive: &dyn Fn(&sim::World) -> Input| {
        let mut world = Setup { road, density, seed: 7, ..setup(&Week { number: 1, root: [1; 16] }, CarKind::Coupe) }.world();
        let (mut wanted, mut trace) = (vec![Input::default(); late as usize], Vec::new());
        while world.phase != Phase::Done && world.played < 90 * sim::TICK_RATE {
            if world.tick % (sim::TICK_RATE / MARKS) == 0 {
                trace.extend(mark(&world.car));
            }
            let last = wanted.last().copied().unwrap_or_default();
            wanted.push(if world.tick % every == 0 { drive(&world) } else { last });
            world.step(wanted[world.tick as usize], &mut Vec::new());
        }
        (trace, wanted)
    };
    let empty = sim::NO_TRAFFIC;
    let on_green = |w: &sim::World| if w.phase == Phase::Playing { bot::drive(w) } else { Input::default() };
    let (first, inputs) = drives(Road::CoastBends, empty, 8, 0, &on_green);
    let then = |w: &sim::World| inputs.get(w.tick as usize).copied().unwrap_or_default();
    let busy = [8, 24].map(|every| drives(Road::LongDrive, 0, every, 0, &bot::drive).0);
    // Flat out in a lane there is only one way to drive.
    let straight = [0, 10].map(|late| drives(Road::LongDrive, empty, 1, late, &|_| Input { throttle: 1.0, boost: true, ..Input::default() }).0);
    for density in [0, empty] {
        for late in [0, 10, 500] {
            let again = drives(Road::CoastBends, empty, 1, late, &then).0;
            assert!(is_same(&first, &again, density), "{late} steps later, {density}");
            // Nor does another line at the very end make it another round.
            let moved = |w: &sim::World| {
                let taps = w.tick / sim::TICK_RATE == 60;
                Input { steer: then(w).steer + if taps { 0.05 } else { 0.0 }, ..then(w) }
            };
            let again = drives(Road::CoastBends, empty, 1, late, &moved).0;
            assert!(is_same(&first, &again, density), "another end, {late} steps later, {density}");
        }
        assert!(!is_same(&busy[0], &busy[1], density) && !is_same(&straight[0], &straight[1], density));
    }
}

fn card(name: &str, shown: Shown, at: u64) -> Card {
    Card { at, shown, name: name.into() }
}

fn board(solo: bool) -> Board {
    Board { solo, rules: sim::RULES, road: 0, mode: Mode::Race, density: 0, damage: 1, weather: 0 }
}

fn run(player: u8, seconds: u32, week: u32) -> Run {
    let claim = Outcome { ticks: seconds * sim::TICK_RATE, strokes: 0, style_strokes: 0 };
    Run { board: board(false), week, car: 0, claim, player: Id([player; 32]), card: card("Robin", Shown::Name, 1), at: 1, proof: None }
}

fn all(store: &Store, when: When) -> Listing {
    store.listing(&Query { board: board(false), when, class: Class::Cars, me: Some([1; 32]), friends: false }, &[]).unwrap()
}

/// Those who left are forgotten for good, and what the owner takes down stays down.
#[test]
fn whoever_leaves_is_forgotten() {
    let folder = Folder::new("last");
    let mut store = Store::open(&folder.file(), PAGES).unwrap();
    for (player, seconds, week) in [(2, 80, 500), (1, 70, 499), (1, 85, 500)] {
        store.add(&run(player, seconds, week)).unwrap();
    }
    let always = |store: &Store| all(store, When::Always).rows;
    // An older word doesn't count any more.
    store.card(Id([1; 32]), &card("Robin", Shown::Hidden, 5)).unwrap();
    store.card(Id([1; 32]), &card("Robin", Shown::Name, 4)).unwrap();
    assert!(always(&store)[0].name.is_empty() && always(&store)[0].tag == [0; 4]);
    store.card(Id([1; 32]), &card("Robin", Shown::Off, 6)).unwrap();
    assert_eq!(always(&store).len(), 1);
    store.clean(identity::boards::end_of(530)).unwrap();
    store.card(Id([1; 32]), &card("Robin", Shown::Name, 7)).unwrap();
    assert_eq!(always(&store).len(), 1, "their results are really gone");

    let number = always(&store)[0].number;
    assert!(store.strike_player(number).unwrap());
    assert_eq!(store.add(&run(2, 60, 531)).unwrap(), Added::Struck);
    let copy = folder.0.join("copy.db");
    store.back_up(&copy).unwrap();
    assert!(Store::open(&copy, PAGES).is_ok());
}

/// A record on an empty road is known again however old it is, and whatever others hand in meanwhile.
#[test]
fn an_old_record_can_still_not_be_taken() {
    let folder = Folder::new("old-record");
    let mut store = Store::open(&folder.file(), PAGES).unwrap().in_a_hurry();
    let hand_in = |store: &mut Store, player, ticks, week, aside: i16| {
        // To and fro across the road all the time, or straight on.
        let mark = |i: i16| [(aside * (i % 16 - 8).abs()).to_le_bytes(), (i * 100).to_le_bytes()].concat();
        let proof = Proof { digest: digest_of(&[&u32::to_le_bytes(ticks)]), signed: vec![8; 900], trace: (0..300).flat_map(mark).collect() };
        let claim = Outcome { ticks, strokes: 0, style_strokes: 0 };
        let board = Board { density: sim::NO_TRAFFIC, ..board(true) };
        store.add(&Run { board, claim, proof: Some(proof), ..run(player, 0, week) }).unwrap()
    };
    hand_in(&mut store, 1, 9000, 500, 40);
    for better in 0..120 {
        assert_ne!(hand_in(&mut store, 2, 19000 - better, 500, 0), Added::Copy);
    }
    assert_eq!(hand_in(&mut store, 3, 9001, 500, 40), Added::Copy);
    store.clean(identity::boards::end_of(509)).unwrap();
    assert_eq!(hand_in(&mut store, 3, 9002, 509, 40), Added::Copy);
}

/// `layout-1.db` was written by the server as it was before there were friends. It has five
/// players, one of whom hides and one of whom was struck, and a round to watch. All of it is
/// by the rules of then, which can still be looked at.
#[test]
fn a_file_from_before_friends_keeps_everything_and_takes_letters() {
    let folder = Folder::new("layout-1");
    std::fs::write(folder.file(), include_bytes!("layout-1.db")).unwrap();
    let kept = |writer, at| Kept { writer: [writer; 16], reader: [9; 16], number: [1; 16], signed: vec![5; 5400], at };
    for _ in 0..2 {
        let mut store = Store::open(&folder.file(), PAGES).unwrap();
        let then = |solo| Query { board: Board { rules: 5, ..board(solo) }, when: When::Always, class: Class::Cars, me: None, friends: false };
        let rows = store.listing(&then(false), &[]).unwrap().rows;
        let seen: Vec<_> = rows.iter().map(|r| (r.tag[0], r.name.as_str(), r.ticks / sim::TICK_RATE)).collect();
        assert_eq!(seen, [(1, "Robin", 70), (2, "Robin", 80), (0, "", 85)]);
        assert_eq!(store.week(500, [4; 16]).unwrap().root, [3; 16]);
        assert_eq!(store.add(&run(4, 50, 500)).unwrap(), Added::Struck);
        let solo = store.listing(&then(true), &[]).unwrap();
        assert_eq!(store.replay(solo.rows[0].number).unwrap(), Some(vec![8; 900]));
        // Twice the same: one letter by each writer to each reader.
        store.change_letters(&[Change::Keep(kept(1, 100)), Change::Keep(kept(2, 100)), Change::Drop { writer: [2; 16], reader: [9; 16] }]).unwrap();
        assert_eq!(store.letters(200).unwrap(), [kept(1, 100)]);
    }
    let store = Store::open(&folder.file(), PAGES).unwrap();
    assert!(store.letters(101 + crate::friends::KEPT_FOR).unwrap().is_empty(), "nothing waits forever");
}

/// `layout-2.db` was written by the server of 0.2.0: five players with two rounds each, one of whom hides and one of whom
/// was struck, and a letter.
#[test]
fn a_file_of_0_2_0_keeps_everything() {
    let folder = Folder::new("layout-2");
    std::fs::write(folder.file(), include_bytes!("layout-2.db")).unwrap();
    for _ in 0..2 {
        let mut store = Store::open(&folder.file(), PAGES).unwrap();
        for solo in [false, true] {
            let then = |class| Query { board: Board { rules: 10, ..board(solo) }, when: When::Always, class, me: None, friends: false };
            let rows = |class| store.listing(&then(class), &[]).unwrap().rows;
            let seen = |class| rows(class).iter().map(|r| (r.name.clone(), r.ticks / sim::TICK_RATE, r.car)).collect::<Vec<_>>();
            let cars = [("Robin", 70, CarKind::Coupe), ("Zo\u{eb}", 80, CarKind::Bus), ("", 85, CarKind::Taxi)];
            assert_eq!(seen(Class::Cars), cars.map(|(name, seconds, car)| (name.to_owned(), seconds, car.index())));
            assert_eq!(seen(Class::Bikes), [("Alex".to_owned(), 60, CarKind::DirtBike.index())]);
            let kept = store.replay(rows(Class::Cars)[0].number).unwrap();
            assert_eq!(kept, solo.then(|| vec![8; 900]));
        }
        assert_eq!(store.week(500, [4; 16]).unwrap().root, [3; 16]);
        assert_eq!(store.add(&run(4, 50, 500)).unwrap(), Added::Struck);
        assert_eq!(store.letters(200).unwrap(), [Kept { writer: [1; 16], reader: [9; 16], number: [1; 16], signed: vec![5; 100], at: 100 }]);
        // This week goes on with boards of its own.
        assert!(matches!(store.add(&run(1, 75, 500)).unwrap(), Added::Counts { week: Some((1, 1)), .. }));
    }
}

/// Motorcycles are faster in traffic. They take no place from a car, on no page and not on the disk either.
#[test]
fn motorcycles_and_cars_are_ranked_apart() {
    let folder = Folder::new("bikes");
    let mut store = Store::open(&folder.file(), PAGES).unwrap().in_a_hurry();
    let rides = |player: u16, seconds, car: CarKind| {
        let mut run = run(1, seconds, 500);
        (run.player, run.car) = (Id([[1; 32], digest_of(&[&player.to_le_bytes()])][usize::from(player != 1)]), car.index());
        run.board.rules = sim::rules_of(car);
        run
    };
    let counts = |rank, of| Added::Counts { best: true, week: Some((rank, of)), always: Some((rank, of)) };
    assert_eq!(store.add(&rides(1, 200, CarKind::Bus)).unwrap(), counts(1, 1));
    // More than are kept of a week.
    for player in 2..=310 {
        store.add(&rides(player, 90, CarKind::Rocket)).unwrap();
    }
    assert_eq!(store.add(&rides(1, 80, CarKind::Scooter)).unwrap(), counts(1, 300));
    assert_eq!(store.add(&rides(2, 190, CarKind::Coupe)).unwrap(), counts(1, 2));
    for clean in [false, true] {
        if clean {
            store.clean(identity::boards::end_of(530)).unwrap();
        }
        let mine = |class: Class, friends| {
            let l = store.listing(&Query { board: Board { rules: class.rules(), ..board(false) }, when: When::Always, class, me: Some([1; 32]), friends }, &[]).unwrap();
            assert!(l.rows.iter().all(|r| class.has(r.car)));
            l.you.map(|you| (you.rank, l.total, you.car))
        };
        let (bus, scooter) = (CarKind::Bus.index(), CarKind::Scooter.index());
        assert_eq!((mine(Class::Cars, false), mine(Class::Bikes, false)), (Some((2, 2, bus)), Some((1, 300, scooter))));
        assert_eq!((mine(Class::Cars, true), mine(Class::Bikes, true)), (Some((1, 1, bus)), Some((1, 1, scooter))));
        assert_eq!((mine(Class::One(bus), false), mine(Class::One(CarKind::Rocket.index()), false)), (Some((1, 1, bus)), None));
    }
}

/// The friends of somebody on a board, without telling who of those that hide is among them.
#[test]
fn a_board_of_friends_gives_nobody_away() {
    let folder = Folder::new("friends");
    let mut store = Store::open(&folder.file(), PAGES).unwrap();
    for player in 1..6 {
        store.add(&run(player, 100 - u32::from(player), 500)).unwrap();
    }
    store.card(Id([4; 32]), &card("Robin", Shown::Hidden, 5)).unwrap();
    let query = Query { board: board(false), when: When::Always, class: Class::Cars, me: Some([1; 32]), friends: true };
    let listing = store.listing(&query, &[[2; 16], [4; 16], [77; 16]]).unwrap();
    assert_eq!(listing.rows.iter().map(|r| (r.rank, r.tag[0])).collect::<Vec<_>>(), [(1, 2), (2, 1)]);
    assert_eq!((listing.total, listing.you.unwrap().rank), (2, 2));
}

#[test]
fn a_full_disk_and_a_damaged_file_lose_nothing_else() {
    let folder = Folder::new("full");
    let mut store = Store::open(&folder.file(), 40).unwrap().in_a_hurry();
    let mut kept = 0;
    let full = loop {
        let mut run = run(1, 100, 500);
        let digest = digest_of(&[&u32::to_le_bytes(kept)]);
        (run.player, run.week) = (Id(digest), kept);
        // Large enough to fill it soon.
        run.proof = Some(Proof { digest, signed: vec![8; 1500], trace: vec![] });
        match store.add(&run) {
            Ok(_) => kept += 1,
            Err(e) => break e,
        }
    };
    assert!(matches!(full, Trouble::Later(_)) && kept > 10, "{full}");
    assert_eq!(all(&store, When::Always).total, kept);
    drop(store);
    // Somebody pulled the plug in the middle of writing: there is still a journal.
    let mut good = Store::open(&folder.file(), PAGES).unwrap();
    good.add(&run(1, 50, 500)).unwrap();
    drop(good);

    let mut bytes = std::fs::read(folder.file()).unwrap();
    let middle = bytes.len() / 2;
    bytes[4096..middle].fill(0x5a);
    std::fs::write(folder.file(), &bytes).unwrap();
    assert!(matches!(Store::open(&folder.file(), PAGES), Err(Trouble::Broken(_))));
    let boards = Boards::open(&folder.file(), None, vec![]);
    while boards.is_open() {
        std::thread::yield_now();
    }
    boards.close();
    assert_eq!(std::fs::read(folder.file()).unwrap(), bytes, "the damaged file is left for the owner");
}

/// A round that can't be kept waits at home, and isn't played again and again meanwhile.
#[test]
fn a_full_disk_keeps_the_judge_from_working_for_nothing() {
    let folder = Folder::new("full-judge");
    drop(Store::open(&folder.file(), PAGES).unwrap());
    let pages = std::fs::metadata(folder.file()).unwrap().len() / 4096;
    let boards = Boards::with_pages(&folder.file(), None, vec![], pages as u32);
    let (tell, note) = oneshot::channel();
    boards.ask(Job::Week(tell));
    let Ok(Reply::Week(note)) = note.blocking_recv() else { panic!("no layout") };
    let robin = Identity::new().unwrap();
    let round = robin.sign_recording(&by_bot(setup(&Week::open(&note).unwrap().1, CarKind::Coupe))).unwrap();
    let hand_in = || {
        let (tell, mut verdicts) = tokio::sync::mpsc::unbounded_channel();
        let card = card("Robin", Shown::Name, now()).sign(&robin).unwrap();
        boards.ask(Job::HandIn { from: IpAddr::from([127, 0, 0, 1]), round: round.clone(), card, tell });
        std::iter::from_fn(|| verdicts.blocking_recv()).collect::<Vec<_>>()
    };
    assert_eq!(hand_in(), [Verdict::Waiting(0), Verdict::Later]);
    assert_eq!(hand_in(), [Verdict::Later]);
    boards.close();
}

// ------------------------------------------------------------- Over the network

pub struct Table {
    address: SocketAddr,
    stop: Option<oneshot::Sender<()>>,
    server: tokio::task::JoinHandle<()>,
}

impl Table {
    pub async fn open(folder: &Folder) -> Self {
        Self::with(folder, crate::Config::default()).await
    }

    pub async fn with(folder: &Folder, config: crate::Config) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let config = crate::Config { boards: Some(folder.file()), address: Some("zoomer.example:443".into()), ..config };
        let (stop, stopped) = oneshot::channel::<()>();
        let server = tokio::spawn(async move {
            crate::run(listener, config, async { drop(stopped.await) }).await.unwrap();
        });
        Self { address, stop: Some(stop), server }
    }

    pub async fn close(mut self) {
        let _ = self.stop.take().unwrap().send(());
        self.server.await.unwrap();
    }

    pub async fn socket(&self, door: &str) -> WebSocketStream<TcpStream> {
        let stream = TcpStream::connect(self.address).await.unwrap();
        client_async(format!("ws://{}/{door}", self.address), stream).await.unwrap().0
    }

    async fn visit(&self) -> Visit {
        let mut socket = self.socket("boards").await;
        let Some(Ok(Message::Binary(desk))) = socket.next().await else { panic!("no greeting") };
        Visit { socket, desk: decode_desk(&desk).unwrap() }
    }
}

struct Visit {
    socket: WebSocketStream<TcpStream>,
    desk: Desk,
}

impl Visit {
    async fn hear(&mut self) -> Option<Reply> {
        loop {
            match tokio::time::timeout(Duration::from_secs(10), self.socket.next()).await {
                Ok(Some(Ok(Message::Binary(bytes)))) => return Some(decode_reply(&bytes).unwrap()),
                Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => {}
                // As the game does while the judge is at it.
                Err(_) => self.socket.send(Message::Ping(Vec::new().into())).await.ok()?,
                _ => return None,
            }
        }
    }

    async fn ask(&mut self, ask: Ask) -> Option<Reply> {
        self.socket.send(Message::Binary(encode_ask(&ask).into())).await.ok()?;
        self.hear().await
    }

    async fn week(&mut self) -> Week {
        let Some(Reply::Week(note)) = self.ask(Ask::Week).await else { panic!("no layout") };
        Week::open(&note).unwrap().1
    }

    /// Until it is decided.
    async fn hand_in(&mut self, round: Vec<u8>, card: Vec<u8>) -> Verdict {
        let mut reply = self.ask(Ask::HandIn { round, card }).await;
        loop {
            match reply {
                Some(Reply::HandedIn(Verdict::Waiting(_))) => reply = self.hear().await,
                Some(Reply::HandedIn(verdict)) => return verdict,
                other => panic!("{other:?}"),
            }
        }
    }

    async fn listing(&mut self, board: Board) -> Listing {
        let Some(Reply::Board(l)) = self.ask(Ask::Board(Query { board, when: When::Always, class: Class::Cars, me: None, friends: false }, vec![])).await else {
            panic!("no board")
        };
        l
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_true_round_counts_and_nothing_else_does() {
    let folder = Folder::new("solo");
    let table = Table::open(&folder).await;
    let mut visit = table.visit().await;
    let week = visit.week().await;
    let (robin, other, liar) = (Identity::new().unwrap(), Identity::new().unwrap(), Identity::new().unwrap());
    let named = |who: &Identity, name: &str| card(name, Shown::Name, now()).sign(who).unwrap();
    // One without a hit, which goes the same with every setting for damage, and with enough steering to know it again.
    let without_damage = |round: &Recording| {
        let mut round = round.clone();
        round.setup.harm = Harm::Off;
        round
    };
    let mut rounds = CarKind::GARAGE.into_iter().filter(|car| !car.is_bike()).map(|car| by_bot(setup(&week, car)));
    let round = rounds.find(|r| without_damage(r).replay() == Ok(r.claim) && is_known_again(&trace(r))).unwrap();
    let good = robin.sign_recording(&round).unwrap();

    // Nothing about these is played again, or even kept in mind.
    let no = Verdict::Refused;
    let changed = |change: &dyn Fn(&mut Recording)| {
        let mut round = round.clone();
        change(&mut round);
        round
    };
    let helped = changed(&|r| r.helped = true);
    let slicks = changed(&|r| r.setup.tires = sim::Tires::Slick);
    let elsewhere = changed(&|r| r.setup.seed = 4);
    let early = changed(&|r| r.go += 1);
    let older = changed(&|r| r.rules -= 1);
    let untrue = changed(&|r| r.claim.ticks += 1);
    for (bad, why) in [(helped, Unfit::Computer), (slicks, Unfit::Tires), (elsewhere, Unfit::Layout), (early, Unfit::Layout), (older, Unfit::Rules)] {
        assert_eq!(visit.hand_in(robin.sign_recording(&bad).unwrap(), named(&robin, "Robin")).await, no(why));
    }
    assert_eq!(visit.hand_in(good.clone(), named(&other, "Robin")).await, no(Unfit::Garbage), "somebody else's name");
    assert_eq!(visit.hand_in(good.clone(), card("Robin", Shown::Off, now()).sign(&robin).unwrap()).await, no(Unfit::Off));

    // The real one, twice, and after the server was closed in between.
    let Verdict::Counts { best: true, week: Some((1, 1)), always: Some((1, 1)) } = visit.hand_in(good.clone(), named(&robin, "Robin")).await else {
        panic!("it should count")
    };
    drop(visit);
    table.close().await;
    let table = Table::open(&folder).await;
    let mut visit = table.visit().await;
    assert_eq!(visit.week().await, week);
    let again = visit.hand_in(good, named(&robin, "Robin")).await;
    assert_eq!(again, Verdict::Counts { best: false, week: Some((1, 1)), always: Some((1, 1)) });
    let row = visit.listing(board(true)).await.rows.remove(0);
    assert_eq!((row.name.as_str(), row.tag, row.ticks, row.replay), ("Robin", robin.id().tag(), round.claim.ticks, true));

    // On an empty road two can drive the very same round. The first stays in front.
    let empty = by_bot(Setup { density: sim::NO_TRAFFIC, seed: week.seed(Road::LongDrive, sim::Mode::Race, sim::NO_TRAFFIC), ..round.setup });
    for (rank, (player, name)) in (1..).zip([(&robin, "Robin"), (&other, "Mallory")]) {
        let verdict = visit.hand_in(player.sign_recording(&empty).unwrap(), named(player, name)).await;
        assert_eq!(verdict, Verdict::Counts { best: true, week: Some((rank, rank)), always: Some((rank, rank)) });
    }
    let rows = visit.listing(Board { density: sim::NO_TRAFFIC, ..board(true) }).await.rows;
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Robin", "Mallory"]);

    // Everyone can watch it, and nobody can pass it off as theirs, not even with a change
    // that makes no difference.
    let Some(Reply::Round(_, Some(body))) = visit.ask(Ask::Watch(row.number)).await else { panic!("no round") };
    let mut inputs = Recording::decode(&body).unwrap().inputs();
    let mut fresh = 0;
    let stolen = play(round.setup, |_| {
        fresh += 1;
        // Somebody whose car broke down really runs, and would never arrive without it.
        let input = inputs.take();
        Input { run: input.run || fresh < COUNTDOWN_TICKS, ..input }
    });
    assert_eq!(stolen.claim, round.claim);
    assert!(stolen.encode() != body);
    let theirs = other.sign_recording(&stolen).unwrap();
    assert_eq!(visit.hand_in(theirs, named(&other, "Mallory")).await, no(Unfit::Copy));
    let theirs = other.sign_recording(&without_damage(&round)).unwrap();
    assert_eq!(visit.hand_in(theirs, named(&other, "Mallory")).await, no(Unfit::Copy));
    assert_eq!(visit.listing(Board { damage: Harm::Off.index(), ..board(true) }).await.total, 0);

    // Claiming what isn't true, which costs whoever does it their next hour.
    assert_eq!(visit.hand_in(liar.sign_recording(&untrue).unwrap(), named(&liar, "Liar")).await, no(Unfit::Untrue));
    assert_eq!(visit.hand_in(liar.sign_recording(&round).unwrap(), named(&liar, "Liar")).await, no(Unfit::TooMany));
    assert_eq!(visit.listing(board(true)).await.total, 1);
    table.close().await;
}

/// Also with a clock that is days fast, and with a round that changes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn how_somebody_is_shown_always_counts() {
    let folder = Folder::new("shown");
    let table = Table::open(&folder).await;
    let mut visit = table.visit().await;
    let robin = Identity::new().unwrap();
    let round = robin.sign_recording(&by_bot(setup(&visit.week().await, CarKind::Coupe))).unwrap();
    let days = now() + 2 * CLOCKS;
    let shown = |shown, later| card("Robin", shown, days + later).sign(&robin).unwrap();
    // Nobody knows them yet, so the game has to say it again: a round with an older card may follow.
    assert_eq!(visit.ask(Ask::Card(shown(Shown::Hidden, 1))).await, Some(Reply::Card(false)));
    assert!(matches!(visit.hand_in(round.clone(), shown(Shown::Name, 0)).await, Verdict::Counts { best: true, .. }));
    assert_eq!(visit.listing(board(true)).await.rows[0].name, "Robin");
    // For the server they are at least a second apart, as they are for the player.
    let a_second_later = || {
        let db = rusqlite::Connection::open(folder.file()).unwrap();
        db.pragma_update(None, "journal_mode", "TRUNCATE").unwrap();
        assert_eq!(db.execute("UPDATE players SET at = at - 1", []).unwrap(), 1);
    };
    a_second_later();
    assert!(matches!(visit.hand_in(round, shown(Shown::Hidden, 1)).await, Verdict::Counts { best: false, .. }));
    assert_eq!(visit.listing(board(true)).await.rows[0].name, "");
    a_second_later();
    // The clock is right again. What was signed before that doesn't count, and isn't said to.
    let right = |shown, at| Ask::Card(card("Robin", shown, at).sign(&robin).unwrap());
    assert_eq!(visit.ask(right(Shown::Name, now())).await, Some(Reply::Card(true)));
    assert_eq!(visit.ask(right(Shown::Hidden, now() - 60)).await, Some(Reply::Card(false)));
    assert_eq!(visit.listing(board(true)).await.rows[0].name, "Robin");
    table.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn strange_and_endless_visitors_are_shown_out() {
    let folder = Folder::new("strange");
    let table = Table::open(&folder).await;
    let mut visit = table.visit().await;
    let robin = Identity::new().unwrap();
    // Signed nonsense, too much of it, and bytes that mean nothing.
    let nonsense = robin.sign_whole(Purpose::Recording, &[7; 3000]).unwrap();
    let mine = card("Robin", Shown::Name, now()).sign(&robin).unwrap();
    assert_eq!(visit.hand_in(nonsense, mine).await, Verdict::Refused(Unfit::Garbage));
    let huge = Message::Binary(vec![0; protocol::MAX_ASK + 1].into());
    let _ = visit.socket.send(huge).await;
    assert_eq!(visit.hear().await, None);
    let mut visit = table.visit().await;
    visit.socket.send(Message::Binary(vec![1, 2, 3].into())).await.unwrap();
    assert_eq!(visit.hear().await, None);
    // Somebody who never stops asking.
    let mut visit = table.visit().await;
    let mut answers = 0;
    while visit.ask(Ask::Watch(1)).await.is_some() {
        answers += 1;
        assert!(answers < 100);
    }
    // One address only gets so many connections, and that takes none away from playing.
    let mut open = Vec::new();
    for _ in 0..20 {
        let stream = TcpStream::connect(table.address).await.unwrap();
        open.extend(client_async(format!("ws://{}/boards", table.address), stream).await.ok());
    }
    assert!(open.len() < 10);
    table.socket("play").await;
    table.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_server_shows_its_boards_only_with_the_password() {
    let folder = Folder::new("locked");
    let config = crate::Config { password: protocol::Password("hunter2".into()), ..Default::default() };
    let table = Table::with(&folder, config).await;
    let mut visit = table.visit().await;
    assert!(visit.desk.locked && visit.ask(Ask::Week).await.is_none());
    let mut visit = table.visit().await;
    assert_eq!(visit.ask(Ask::Knock(protocol::Password("beer".into()))).await, Some(Reply::Knocked(false)));
    assert_eq!(visit.ask(Ask::Knock(protocol::Password("hunter2".into()))).await, Some(Reply::Knocked(true)));
    visit.week().await;
    table.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_owner_of_a_key_can_say_who_sits_there() {
    use protocol::{Enter, Greeting, Hello, Look, Password};
    let folder = Folder::new("seat");
    let table = Table::open(&folder).await;
    let mut socket = table.socket("play").await;
    let enter = Enter::Create { name: String::new(), password: Password::default() };
    let hello = Hello { name: "Robin".into(), car: 0, look: Look::default(), password: Password::default(), enter };
    socket.send(Message::Binary(protocol::encode_hello(&hello).into())).await.unwrap();
    let Some(Ok(Message::Binary(greeting))) = socket.next().await else { panic!() };
    let Greeting::Welcome { token, room, .. } = protocol::decode_greeting(&greeting).unwrap() else { panic!() };

    let (robin, mallory) = (Identity::new().unwrap(), Identity::new().unwrap());
    let try_it = async |old: Option<[u8; 32]>, token, address: &str, signer: &Identity, owner: &Identity| {
        let mut visit = table.visit().await;
        let said = entry(&old.unwrap_or(visit.desk.challenge), &token, address);
        let (proof, card) = (signer.sign(Purpose::Enter, &said).unwrap(), card("Robin", Shown::Name, now()).sign(owner).unwrap());
        let ask = Ask::Prove { code: room.code.clone(), token, proof, card };
        let first = visit.ask(ask.clone()).await;
        // A challenge is only good for one answer.
        assert_eq!(visit.ask(ask).await, Some(Reply::Proven(false)));
        first == Some(Reply::Proven(true))
    };
    let here = "zoomer.example:443";
    assert!(!try_it(None, token, "evil.example:443", &robin, &robin).await, "meant for another server");
    assert!(!try_it(Some([5; 32]), token, here, &robin, &robin).await, "an old challenge");
    assert!(!try_it(None, [9; 16], here, &robin, &robin).await, "no such seat");
    assert!(!try_it(None, token, here, &mallory, &robin).await, "with somebody else's name");
    assert!(try_it(None, token, here, &robin, &robin).await);
    table.close().await;
}

/// The judge in the middle of a flood: bounded, fair, and quiet while a match needs the time.
#[test]
fn a_flood_is_held_back() {
    let judge = Judge::default();
    let start = Instant::now();
    let (tell, _verdicts) = tokio::sync::mpsc::unbounded_channel();
    let recording = by_bot(setup(&Week { number: 1, root: [0; 16] }, CarKind::Coupe));
    let case = |n: u32, from: IpAddr| Case {
        from,
        player: Id(digest_of(&[&n.to_le_bytes()])),
        card: card("Flood", Shown::Name, 1),
        board: board(true),
        week: 1,
        recording: recording.clone(),
        signed: vec![0; 20_000],
        digest: digest_of(&[b"round", &n.to_le_bytes()]),
        tell: tell.clone(),
    };
    let ip = |n: u32| IpAddr::from([10, (n >> 16) as u8, (n >> 8) as u8, n as u8]);
    assert_eq!((0..100).filter(|_| judge.admits(ip(1), start)).count(), 20);
    // A thousand from one address, then a thousand from everywhere.
    assert_eq!((0..1000).filter(|n| judge.take(case(*n, ip(1))).is_ok()).count(), 8);
    assert_eq!((1000..2000).filter(|n| judge.take(case(*n, ip(*n))).is_ok()).count(), 92);
    assert_eq!(judge.take(case(3000, ip(3000))), Err(Verdict::Later));
    for n in 0..20_000 {
        judge.admits(ip(n), start);
    }
}
