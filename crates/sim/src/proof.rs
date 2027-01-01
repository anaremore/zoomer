//! Proves that rounds go the same way on every computer: plays many of them, and
//! compares all there is to know about the world with what is in `proof.txt`.
//!
//!     cargo test --release -p sim same_on_every_computer -- --nocapture
//!
//! When it fails on one system only, the systems differ. It says between which two steps
//! that started. To find the exact step, run this on both and compare the output:
//!
//!     ROUND=<number> FROM=<step> cargo test --release -p sim trace -- --ignored --nocapture
//!
//! When the rules or a course were changed on purpose, it fails everywhere. Then raise
//! `RULES` in `record.rs`, which starts new leaderboards, and write a new file with the line
//! below. Motorcycles have `BIKE_RULES`. If only those were raised, no round of a car may change.
//!
//!     BLESS=1 cargo test --release -p sim same_on_every_computer

use crate::{
    exact::Exact,
    record::tests::{Dice, setup},
    *,
};
use std::fmt::Write;

/// Steps between looks. Together they make a few kilobytes.
const EVERY: u32 = 60;
/// Seconds of play before a round is cut short.
const LONGEST: u32 = 100;
/// Courses that no release has a leaderboard for yet, so that their rounds may still change.
const NEW: [Road; 8] = [Road::PuttPalace, Road::CutUp, Road::QuarryDrop, Road::MovieStudio, Road::Downhill, Road::CarMeet, Road::Casino, Road::FinalApproach];
const EXPECTED: &str = include_str!("proof.txt");

/// FNV-1a, 64 bits.
fn hash(text: &str, from: u64) -> u64 {
    text.bytes().fold(from, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}
const START: u64 = 0xcbf2_9ce4_8422_2325;

/// Every number in the world, exactly: numbers are printed with as many digits as it
/// takes to tell them from their neighbors. New fields join in by themselves.
fn everything(w: &World) -> String {
    let mut text = String::with_capacity(64 * 1024);
    write!(text, "{w:?}").unwrap();
    // Only the putting course, the quarry, bikes, the endless road, chases and silly rules have any of these, and the others were written down before there was one.
    let text = text.replace(", putt: None", "").replace(", bike: None", "").replace(", cut: None", "").replace(", chase: None", "").replace(", stream: None", "").replace(", quarry: None", "").replace(", twist: None", "").replace(", tumble: None", "").replace(", heavers: []", "").replace(", met: 0.0", "").replace(", moon: false", "").replace(", strewn: None", "").replace(", tricks: None", "").replace(", riding: None", "").replace(", tires: Street", "");
    // The other players' cars are for matches only. As long as they really stay out of a round
    // alone, it is the same as before there were any.
    let text = text.replacen(&format!("rivals: {:?}, ", Rivals::default()), "", 1);
    // Nor did chases know of any moves made together, before there were some in Cut Up.
    let text = text.replace(", together: Together { mine: [], theirs: [], ahead: [] }", "");
    // So are the places on the tees.
    let text = text.replacen(&format!("row: {:?}, ", putt::Row::default()), "", 1);
    // Processors may disagree about the sign of a zero, and the rules never look at it.
    // See `exact.rs`.
    let mut clean = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("-0.0") {
        let end = at + 4;
        let is_zero = !rest[end..].starts_with(|c: char| c.is_ascii_digit());
        clean.push_str(&rest[..if is_zero { at } else { end }]);
        clean.push_str(if is_zero { "0.0" } else { "" });
        rest = &rest[end..];
    }
    clean + rest
}

#[derive(Clone, Copy, Debug)]
struct Round {
    setup: Setup,
    /// Random input instead of the bot, for all that the bot never does.
    wild: bool,
    /// Where it begins on the putting course. On the endless road, 1 is practice.
    hole: usize,
}

/// Every setting for damage gets its turn, at every density.
fn harm(n: usize) -> Harm {
    Harm::ALL[(n + n / 3 + n / 9) % 3]
}

/// Half of the rounds are wet, with each setting for damage.
fn weather(n: usize) -> Weather {
    Weather::ALL[(n + n / 9) % 2]
}

/// The garage as it was when the rounds were written down. Later ones get rounds of their own.
const CARS: [CarKind; 13] = [
    CarKind::Coupe, CarKind::Muscle, CarKind::Pickup, CarKind::GolfCart, CarKind::IceCream, CarKind::Bus, CarKind::Police,
    CarKind::Taxi, CarKind::Dogleg, CarKind::Woodie, CarKind::Albatross, CarKind::Bogetta, CarKind::ShotCaller,
];
const BIKES: [CarKind; 4] = [CarKind::Scooter, CarKind::Cruiser, CarKind::Rocket, CarKind::DirtBike];

fn rounds() -> Vec<Round> {
    let mut all = Vec::new();
    for road in Road::LEGENDARY {
        for mode in [Mode::Golf, Mode::Race] {
            for density in 0..3 {
                let n = all.len();
                let car = CARS[n % CARS.len()];
                all.push(Round { setup: Setup { harm: harm(n), weather: weather(n), ..setup(road, mode, density, car, n as u64 + 1) }, wild: false, hole: 0 });
            }
        }
        for density in 0..3 {
            let n = all.len();
            let car = CARS[n % CARS.len()];
            all.push(Round { setup: Setup { harm: harm(n), weather: weather(n), ..setup(road, Mode::Golf, density, car, n as u64 + 1) }, wild: true, hole: 0 });
        }
    }
    // The putting course came later, and goes last so that the others stay where they were.
    for hole in 0..putt::HOLES {
        let car = CARS[(hole * 3 + 3) % CARS.len()];
        let setup = setup(Road::PuttPalace, Mode::Golf, NO_TRAFFIC, car, hole as u64 + 1);
        all.push(Round { setup: Setup { harm: harm(hole), weather: weather(hole), ..setup }, wild: true, hole });
    }
    // So did the endless road. Crashes don't end practice, so that it gets round to the start again.
    for n in 0..6 {
        let car = CARS[(n * 5 + 1) % CARS.len()];
        let setup = Setup { harm: Harm::Off, ..setup(Road::CutUp, Mode::Race, 2, car, n as u64 + 1) };
        all.push(Round { setup, wild: n == 5, hole: usize::from(n > 1) });
    }
    for car in BIKES {
        for (i, road) in Road::ALL.into_iter().filter(|r| !NEW.contains(r)).enumerate() {
            for (j, (mode, wild)) in [(Mode::Golf, false), (Mode::Race, false), (Mode::Golf, true)].into_iter().enumerate() {
                let (n, seed) = (i * 3 + j, all.len() as u64 + 1);
                let setup = Setup { harm: harm(n), weather: weather(n), ..setup(road, mode, (n % 3) as u8, car, seed) };
                all.push(Round { setup, wild, hole: 0 });
            }
        }
        let setup = setup(Road::PuttPalace, Mode::Golf, NO_TRAFFIC, car, 1);
        all.push(Round { setup, wild: true, hole: 3 });
        // With and without practice, where a fall isn't the end.
        for hole in 0..2 {
            let setup = Setup { harm: Harm::Off, ..self::setup(Road::CutUp, Mode::Race, 2, car, all.len() as u64 + 1) };
            all.push(Round { setup, wild: false, hole });
        }
    }
    // And the quarry.
    for n in 0..9 {
        let car = CARS[(n * 4 + 2) % CARS.len()];
        let mode = if n % 3 == 1 { Mode::Race } else { Mode::Golf };
        let setup = Setup { harm: harm(n), weather: weather(n), ..setup(Road::QuarryDrop, mode, n as u8 / 3, car, n as u64 + 1) };
        all.push(Round { setup, wild: n % 3 == 2, hole: 0 });
    }
    // On bikes too, down to the green.
    for (i, car) in BIKES.into_iter().enumerate() {
        for (j, (mode, wild)) in [(Mode::Golf, false), (Mode::Race, false), (Mode::Golf, true)].into_iter().enumerate() {
            let (n, seed) = (i * 3 + j, all.len() as u64 + 1);
            let setup = Setup { harm: harm(n), weather: weather(n), ..setup(Road::QuarryDrop, mode, (n % 3) as u8, car, seed) };
            all.push(Round { setup, wild, hole: 0 });
        }
    }
    // Through the film studio: falling fronts, less weight on the moon, stamping feet, a pool to jump, paper stars.
    for n in 0..9 {
        let car = CARS[(n * 4 + 3) % CARS.len()];
        let mode = if n % 3 == 1 { Mode::Race } else { Mode::Golf };
        let setup = Setup { harm: harm(n), weather: weather(n), ..setup(Road::MovieStudio, mode, n as u8 / 3, car, n as u64 + 1) };
        all.push(Round { setup, wild: n % 3 == 2, hole: 0 });
    }
    for (i, car) in BIKES.into_iter().enumerate() {
        for (j, (mode, wild)) in [(Mode::Golf, false), (Mode::Race, false), (Mode::Golf, true)].into_iter().enumerate() {
            let (n, seed) = (i * 3 + j, all.len() as u64 + 1);
            let setup = Setup { harm: harm(n), weather: weather(n), ..setup(Road::MovieStudio, mode, (n % 3) as u8, car, seed) };
            all.push(Round { setup, wild, hole: 0 });
        }
    }
    // And down the hill without an engine, where traffic comes the other way or not at all.
    for (n, car) in CARS.into_iter().step_by(2).chain(BIKES).enumerate() {
        let mode = if n % 2 == 1 { Mode::Race } else { Mode::Golf };
        let density = if n % 3 == 2 { 1 } else { NO_TRAFFIC };
        let setup = Setup { harm: Harm::Off, weather: weather(n), ..setup(Road::Downhill, mode, density, car, n as u64 + 1) };
        all.push(Round { setup, wild: n % 4 == 3, hole: 0 });
    }
    // The places to meet have nothing to win, but walls, gates and hedges to run into.
    for (n, road) in Road::MEETS.into_iter().enumerate() {
        for (i, car) in [CARS[n * 3 % CARS.len()], CarKind::GolfCart, BIKES[n]].into_iter().enumerate() {
            let setup = Setup { harm: Harm::Normal, ..setup(road, Mode::Race, NO_TRAFFIC, car, (n * 3 + i) as u64 + 1) };
            all.push(Round { setup, wild: true, hole: 0 });
        }
    }
    // Over the airport: suitcases on a belt, a jet's blast, and the wheels of another that lands.
    for n in 0..9 {
        let car = CARS[(n * 4 + 1) % CARS.len()];
        let mode = if n % 3 == 1 { Mode::Race } else { Mode::Golf };
        let setup = Setup { harm: harm(n), weather: weather(n), ..setup(Road::FinalApproach, mode, n as u8 / 3, car, n as u64 + 1) };
        all.push(Round { setup, wild: n % 3 == 2, hole: 0 });
    }
    for (i, car) in BIKES.into_iter().enumerate() {
        for (j, (mode, wild)) in [(Mode::Golf, false), (Mode::Race, false), (Mode::Golf, true)].into_iter().enumerate() {
            // Six rounds went when two places to meet did, and these keep the seeds they had.
            let (n, seed) = (i * 3 + j, all.len() as u64 + 7);
            let setup = Setup { harm: harm(n), weather: weather(n), ..setup(Road::FinalApproach, mode, (n % 3) as u8, car, seed) };
            all.push(Round { setup, wild, hole: 0 });
        }
    }
    all
}

/// Plays a round and calls `look` after every step.
fn play(round: Round, mut look: impl FnMut(&World)) {
    let mut w = round.setup.world();
    if let Some(run) = &mut w.cut {
        run.practice = round.hole == 1;
    }
    let (mut input, mut events) = (Input::default(), Vec::new());
    let mut dice = Dice(round.setup.seed);
    while w.played < LONGEST * TICK_RATE && w.phase != Phase::Done {
        (input.shift_up, input.shift_down, input.door, input.jump) = (false, false, false, false);
        if round.wild && w.tick % 24 == 0 {
            let on = |n: u64, dice: &mut Dice| dice.roll() % n == 0;
            input = Input {
                steer: dice.spread().cubed(),
                throttle: (dice.spread() + 0.8).clamp(0.0, 1.0),
                brake: (dice.spread() - 0.6).max(0.0),
                boost: on(2, &mut dice),
                lob: on(3, &mut dice),
                handbrake: on(9, &mut dice),
                manual: w.tick / 4800 % 2 == 1,
                raw_steering: w.tick / 7200 % 2 == 1,
                help: Help::ALL[w.tick as usize / 2400 % 3],
                shift_up: on(5, &mut dice),
                shift_down: on(12, &mut dice),
                door: on(if w.foot.is_some() { 6 } else { 60 }, &mut dice),
                walk: (dice.spread(), dice.spread()),
                run: on(2, &mut dice),
                jump: on(8, &mut dice),
                fix: on(3, &mut dice),
                trick: false,
                punch: on(20, &mut dice),
            };
            if w.car.kind.is_bike() {
                input.trick = on(3, &mut dice);
            }
        } else if !round.wild && w.tick % 8 == 0 {
            input = bot::drive(&w);
        }
        if w.putt.is_some() {
            w.go_to_hole(round.hole, w.tick + 1);
            if w.tick % 960 == 0 && w.phase == Phase::Playing {
                // Nobody who drives like that hits it often enough.
                let speed = 14.0 + 10.0 * dice.spread();
                w.ball = Ball { teed: false, vel: Vec3 { x: dice.spread() * 6.0, y: 0.0, s: speed }, ..w.ball };
            }
        }
        w.step(input, &mut events);
        look(&w);
        events.clear();
    }
}

/// A round of Getaway, with everybody in a world of their own as in a match. Calls `look` after every step.
pub(crate) fn play_chase(setup: Setup, cars: [CarKind; 4], mut look: impl FnMut(&[World], &chase::Case)) {
    let mut worlds: Vec<World> = (0..cars.len()).map(|slot| {
        let mut w = match setup.road {
            Road::CutUp => World::with_mode(setup.seed, SPACINGS[usize::from(setup.density)], setup.mode).with_chase_on(setup.road, 0).with_car(cars[slot]),
            _ => Setup { car: cars[slot], ..setup }.world().with_chase(0),
        }.with_slot(slot);
        w.guide(&[]);
        w.patience = u32::MAX / 2;
        w
    }).collect();
    let mut case = chase::Case::new(setup.seed as u32);
    let mut inputs = [Input::default(); PLAYERS];
    for tick in 1..=GO_TICK + chase::ROUND {
        let rivals: Vec<Rival> = worlds.iter().map(|w| {
            let solid = w.foot.is_none() && w.crashed <= 0.0 && w.invulnerable <= 0.0;
            Rival { id: w.me, body: w.car.body(), kind: w.car.kind, lean: w.car.balance().lean, late: 0.05, solid }
        }).collect();
        for w in &mut worlds {
            let me = w.me;
            if tick % 8 == u32::from(me) {
                inputs[me as usize] = bot::drive(w);
            }
            let others: Vec<Rival> = rivals.iter().filter(|r| r.id != me).copied().collect();
            w.see_rivals(w.tick.into(), &others);
            w.step(inputs[me as usize], &mut Vec::new());
            inputs[me as usize].door = false;
            // The first to ask gets it. Here nobody else does.
            if let Some(walker) = w.foot && let Act::Entering(vehicle, _) = walker.act && w.keeper(vehicle).is_none() {
                w.grab(vehicle, me, &walker);
            }
            for knock in std::mem::take(&mut w.rivals.knocks) {
                if knock.on == 0 {
                    case.knocked(tick, me, knock.push.0.long_side(knock.push.1) / rivals[0].body.mass);
                }
            }
        }
        if tick % 12 == 0 {
            let all: Vec<chase::Someone> = worlds.iter().map(|w| chase::Someone {
                slot: w.me,
                body: w.car.body(),
                on_foot: w.foot.is_some(),
                ride: w.ride,
                crashed: w.crashed > 0.0,
                silent: false,
            }).collect();
            case.look(tick, Some(all[0]), &all[1..]);
            if inputs[1..].iter().any(|i| i.lob) {
                case.spike(tick);
            }
            for w in &mut worlds {
                w.hear_of_chase(case.chase);
            }
        }
        look(&worlds, &case);
        if case.chase.ending.is_some() {
            return;
        }
    }
}

/// The functions on their own, so that a difference in one of them is named.
fn functions() -> String {
    type Function = fn(f32) -> f32;
    let all: [(&str, Function); 9] = [
        ("sine", |x| x.sine()),
        ("cosine", |x| x.cosine()),
        ("tangent", |x| x.tangent()),
        ("arcsine", |x| x.wrapped(1.0).arcsine()),
        ("arctangent", |x| x.arctangent()),
        ("angle_over", |x| x.angle_over(0.7 - x)),
        ("exponential", |x| (x * 0.1).exponential()),
        ("cube_root", |x| x.cube_root()),
        ("long_side", |x| x.long_side(0.3)),
    ];
    let mut text = String::new();
    for (name, f) in all {
        let mut h = START;
        for i in 0..400_000_u32 {
            // Of every size, from tiny to a few hundred.
            let x = (i as f32 * 0.61 + 0.3).wrapped(1.0) * [0.001, 0.1, 1.0, 4.0, 300.0][i as usize % 5];
            for x in [x, -x] {
                h = (h ^ u64::from((f(x) + 0.0).to_bits())).wrapping_mul(0x100_0000_01b3);
            }
        }
        writeln!(text, "{name} {h:016x}").unwrap();
    }
    text
}

/// One line for each round: what it was, how it ended, all of it as one number, and a
/// short piece of the hash at every look.
fn line(round: Round) -> String {
    let (mut whole, mut looks, mut end) = (START, String::new(), String::new());
    play(round, |w| {
        if w.tick % EVERY == 0 || w.phase == Phase::Done {
            let h = hash(&everything(w), START);
            whole = (whole ^ h).wrapping_mul(0x100_0000_01b3);
            write!(looks, "{:04x}", h >> 48).unwrap();
        }
        end = format!("{} {}", w.tick, w.strokes);
    });
    let Setup { road, mode, density, car, harm, weather, .. } = round.setup;
    let who = if road == Road::PuttPalace { ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine"][round.hole] } else if round.wild { "wild" } else { "bot" };
    format!("{road:?}-{mode:?}-{density}-{car:?}-{harm:?}-{weather:?}-{who} {end} {whole:016x} {looks}")
}

/// The same for a round of Getaway, with all four worlds and the referee.
fn chase_line(n: usize) -> String {
    let cars = [CarKind::Coupe, CarKind::Pickup, CarKind::Rocket, CarKind::IceCream, CarKind::Muscle];
    let (road, car, weather) = (Road::ALL[n], cars[n], weather(n));
    let setup = Setup { harm: Harm::Normal, weather, ..setup(road, Mode::Race, (n % 3) as u8, car, n as u64 + 1) };
    let (mut whole, mut looks, mut end) = (START, String::new(), String::new());
    play_chase(setup, [car, CarKind::Police, CarKind::Police, CarKind::Police], |all, case| {
        let tick = all[0].tick;
        if tick % EVERY == 0 || case.chase.ending.is_some() {
            let h = all.iter().fold(hash(&format!("{case:?}"), START), |h, w| hash(&everything(w), h));
            whole = (whole ^ h).wrapping_mul(0x100_0000_01b3);
            write!(looks, "{:04x}", h >> 48).unwrap();
        }
        end = format!("{tick} {}", case.points()[0]);
    });
    format!("{road:?}-Getaway-{}-{car:?}-Normal-{weather:?}-bots {end} {whole:016x} {looks}", n % 3)
}

#[test]
fn same_on_every_computer() {
    let system = format!("{} {}", std::env::consts::ARCH, std::env::consts::OS);
    let rounds = rounds();
    let mut lines = bot::in_parallel(&rounds, |r| line(*r));
    lines.extend(bot::in_parallel(&(0..5).collect::<Vec<usize>>(), |n| chase_line(*n)));
    let text = format!("rules {RULES} {BIKE_RULES}\n{}{}\n", functions(), lines.join("\n"));
    let expected = EXPECTED.replace('\r', "");
    if std::env::var_os("BLESS").is_some() {
        let rules = |text: &str| text.lines().next().unwrap_or_default().split(' ').skip(1).map(str::to_owned).collect::<Vec<_>>();
        let (ours, theirs) = (rules(&text), rules(&expected));
        let new = ours[0] != theirs[0];
        let bikes = ours.get(1) != theirs.get(1);
        // Another course at the end changes no round there was.
        let hidden = |l: &&str| {
            NEW.iter().any(|r| l.starts_with(&format!("{r:?}"))) || l.starts_with("rules ")
                || bikes && CarKind::GARAGE.iter().any(|c| c.is_bike() && l.contains(&format!("-{c:?}-")))
        };
        // Neither does another car, with rounds of its own at the end.
        let new = new || text.starts_with(expected.trim_end());
        let new = new || text.lines().filter(|l| !hidden(l)).eq(expected.lines().filter(|l| !hidden(l)));
        assert!(new || expected == text, "the rules changed: raise RULES or BIKE_RULES in record.rs first");
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/proof.txt"), &text).unwrap();
        return;
    }
    let mut wrong = 0;
    for (i, (ours, theirs)) in text.lines().zip(expected.lines()).enumerate() {
        if ours == theirs {
            continue;
        }
        wrong += 1;
        let name = ours.split(' ').next().unwrap();
        let looks = |line: &str| line.rsplit(' ').next().unwrap_or_default().as_bytes().chunks(4).map(<[u8]>::to_vec).collect::<Vec<_>>();
        let (a, b) = (looks(ours), looks(theirs));
        // The rules and the functions come before the rounds.
        match i.checked_sub(10) {
            Some(round) => {
                let same = a.iter().zip(&b).take_while(|(a, b)| a == b).count() as u32;
                println!(
                    "round {round}, {name}: the same up to step {}, different by step {}",
                    same * EVERY, (same + 1) * EVERY,
                );
            }
            None => println!("{name} gives other numbers: {ours}, expected {theirs}"),
        }
    }
    let steps: u32 = lines.iter().map(|l| l.split(' ').nth(1).unwrap().parse::<u32>().unwrap()).sum();
    assert!(
        wrong == 0 && text.lines().count() == expected.lines().count(),
        "{wrong} lines differ on {system}, see above and the top of proof.rs"
    );
    println!("{} rounds and {steps} steps are the same on {system}, to the last bit", lines.len());
}

/// The silly rules of Party Night, each for a minute and a half of play. They have no lines in the list,
/// where everything is a round somebody could put on a leaderboard.
#[test]
fn silly_rules_are_the_same_on_every_computer_too() {
    const EXPECTED: [u64; 6] = [0xeea9_30df_e51b_9855, 0xe372_4aa9_f306_9924, 0xab48_23b2_51e7_2ed5, 0xf0b8_8fd8_29d5_1964, 0xc754_6883_3df3_3910, 0xd8f4_b34b_292f_b43b];
    let clear = Weather::Clear;
    let all = [
        (Some(Twist::Moon), clear, Mode::Golf),
        (Some(Twist::FullTank), clear, Mode::Race),
        (Some(Twist::NoBrakes), clear, Mode::Race),
        (Some(Twist::Mirror), clear, Mode::Golf),
        (None, Weather::Ice, Mode::Golf),
        // This one only makes sense on the hill.
        (Some(Twist::Fore), clear, Mode::Golf),
    ];
    let play = |(twist, weather, mode): (Option<Twist>, Weather, Mode)| {
        let road = if twist == Some(Twist::Fore) { Road::Downhill } else { Road::CoastBends };
        let mut w = Setup { weather, ..setup(road, mode, 1, CarKind::Coupe, 7) }.world().with_twist(twist);
        let (mut input, mut hash_of_all) = (Input::default(), START);
        while w.played < 90 * TICK_RATE && w.phase != Phase::Done {
            if w.tick % 8 == 0 {
                input = bot::drive(&w);
            }
            w.step(input, &mut Vec::new());
            if w.tick % EVERY == 0 {
                hash_of_all = (hash_of_all ^ hash(&everything(&w), START)).wrapping_mul(0x100_0000_01b3);
            }
        }
        println!("{twist:?} {weather:?}: {:.0} m, {} strokes, {} crashes", w.car.s, w.strokes, w.crashes);
        hash_of_all
    };
    let ours: Vec<u64> = bot::in_parallel(&all, |a| play(*a));
    assert_eq!(ours, EXPECTED, "{ours:#x?}");
}

/// Nor do the other kinds of tires, on asphalt, beside it, and in the rain. These may still change, as no leaderboard takes
/// them: write down the new numbers here then.
#[test]
fn other_tires_are_the_same_on_every_computer_too() {
    const EXPECTED: [u64; 6] = [0x7782_4a9c_a83c_605f, 0x1767_80fe_a1f2_2302, 0x52cd_bd86_b7b2_67a4, 0x2495_f102_9787_3262, 0x3b7d_6eff_a3dd_7ca6, 0x5d12_4310_d320_a3c1];
    let all: Vec<(Tires, Weather)> = [Tires::Slick, Tires::Drift, Tires::OffRoad].into_iter().flat_map(|t| Weather::ALL.map(|w| (t, w))).collect();
    let play = |&(tires, weather): &(Tires, Weather)| {
        let mut w = Setup { weather, tires, ..setup(Road::CoastBends, Mode::Race, 1, CarKind::Coupe, 7) }.world();
        let (mut input, mut hash_of_all) = (Input::default(), START);
        while w.played < 90 * TICK_RATE && w.phase != Phase::Done {
            if w.tick % 8 == 0 {
                input = bot::drive(&w);
                // Off the road for a while, and sideways.
                if w.played % (12 * TICK_RATE) > 9 * TICK_RATE {
                    input = Input { steer: 0.5, handbrake: w.played % TICK_RATE < 60, ..input };
                }
            }
            w.step(input, &mut Vec::new());
            if w.tick % EVERY == 0 {
                hash_of_all = (hash_of_all ^ hash(&everything(&w), START)).wrapping_mul(0x100_0000_01b3);
            }
        }
        println!("{tires:?} {weather:?}: {:.0} m, {} crashes", w.car.s, w.crashes);
        hash_of_all
    };
    let ours: Vec<u64> = bot::in_parallel(&all, play);
    assert_eq!(ours, EXPECTED, "{ours:#x?}");
}

#[test]
#[ignore = "prints one round step by step, for comparing two computers"]
fn trace() {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let (round, from) = (rounds()[number("ROUND") as usize], number("FROM"));
    play(round, |w| {
        if (from..=from + EVERY).contains(&w.tick) {
            println!("{} {:016x} {:?} {:?}", w.tick, hash(&everything(w), START), w.car, w.ball);
            if w.tick == from + EVERY {
                println!("{}", everything(w));
            }
        }
    });
}


/// What bots make of it, one line for every moment something happens.
#[test]
#[ignore = "to look at"]
fn chase() {
    let get = |name: &str, or: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let road = Road::from_index(get("ROAD", 0) as u8);
    let car = CarKind::EVERY[get("CAR", 0) as usize];
    let setup = Setup { harm: Harm::Normal, ..setup(road, Mode::Race, get("DENSITY", 1) as u8, car, get("SEED", 1)) };
    play_chase(setup, [car, CarKind::Police, CarKind::Police, CarKind::Police], |w, case| {
        if w[0].tick % 240 == 0 && w[0].tick >= GO_TICK || case.chase.ending.is_some() {
            let c = &case.chase;
            print!("{:5.1} bar {:.2} bags {} van {:?} unk {} {:?}", w[0].tick as f32 / 240.0 - 10.0, c.bar, c.bags, c.van.map(|v| v as i32), c.unknown > w[0].tick, c.ending);
            for w in w {
                print!(" | {:4.0} {:5.1} {:4.0}{}{}{}", w.car.s, w.car.x, w.car.velocity_s(), if w.foot.is_some() { "F" } else { "" }, if w.crashed > 0.0 { "X" } else { "" }, if w.disabled() { "D" } else { "" });
            }
            println!(" {:?}", case.points());
        }
    });
}
