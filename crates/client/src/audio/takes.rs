//! Renders Putt Palace for the ear, and for whoever can only measure it:
//!
//!     ZOOMER_WAVS=<folder> cargo test -p zoomer putt_palace_takes -- --ignored --nocapture

use sim::{
    BALL_RADIUS, Ball, Event, Input, Mode, Phase, Road, Vec3, World,
    putt::{self, CUP_DEPTH, CUP_RADIUS},
};

use super::{
    caddie::{Caddie, Scene},
    dsp::Noise,
    green::{Green, Rolling, Water, Work},
    mixer::{Command, Drive, Mixer, State, Volumes},
    putt::{self as sounds, Stuff},
    shots::{self, Shot},
    tests::{FRAME, RATE, Take, full, show},
};

fn still(green: Green) -> State {
    State { drive: Drive { crashed: true, away: true, ..Drive::default() }, volumes: full(), world: true, green, ..State::default() }
}

fn take(seconds: f32, shots: &[Shot], mut green: impl FnMut(f32) -> Green) -> Take {
    let mut mixer = Mixer::new(RATE);
    let mut out = Vec::new();
    for i in 0..((seconds + 0.3) * RATE) as usize {
        if i % FRAME == 0 {
            mixer.apply(&Command::State(still(green(i as f32 / RATE))));
        }
        if i == (0.1 * RATE) as usize {
            shots.iter().for_each(|s| mixer.apply(&Command::Shot(*s)));
        }
        out.push(mixer.tick(None));
    }
    out
}

/// Holds the button that puts the car behind the ball, and drives on until the ball is hit.
struct Player {
    fast: f32,
    waits: u32,
}

impl Player {
    fn press(&mut self, w: &World) -> Input {
        let Some(round) = w.putt.filter(|r| !r.done && w.phase == Phase::Playing) else { return Input { brake: 1.0, ..Input::default() } };
        let (b, c) = (w.ball, &w.car);
        let (dx, ds) = (b.pos.x - c.x, b.pos.s - c.s);
        let line = sim::wrap(dx.atan2(ds) - c.yaw);
        if b.vel.x.hypot(b.vel.s) > 0.05 {
            self.waits = 0;
            return Input { brake: if c.speed > 0.5 { 1.0 } else { 0.0 }, ..Input::default() };
        }
        self.waits += 1;
        if self.waits == 1 {
            let aim = round.map().aim((b.pos.x, b.pos.s));
            let far = (aim.0 - b.pos.x).hypot(aim.1 - b.pos.s);
            // A ball that starts at `v` rolls `v * v / 5` meters.
            self.fast = ((far * 5.0 * 1.15).sqrt() / 2.5).clamp(1.5, 8.0) * 1.08;
        }
        if !b.teed && self.waits < 240 {
            return Input { fix: self.waits > 20, ..Input::default() };
        }
        Input { steer: (line * 3.0).clamp(-1.0, 1.0), throttle: if c.speed < self.fast { 1.0 } else { 0.0 }, ..Input::default() }
    }
}

fn after_cup(rng: &mut Noise, tune: &[Shot]) -> Vec<Shot> {
    sounds::cup(rng).into_iter().chain(tune.iter().map(|s| s.later(sounds::AFTER))).collect()
}

/// Out of something along `n`, and back from it.
fn push(p: &mut Vec3, v: &mut Vec3, nx: f32, ny: f32, ns: f32, deep: f32, back: f32) {
    *p = Vec3 { x: p.x + nx * deep, y: p.y + ny * deep, s: p.s + ns * deep };
    let meet = v.x * nx + v.y * ny + v.s * ns;
    if meet < 0.0 {
        let k = meet * if meet < -0.4 { 1.0 + back } else { 1.0 };
        *v = Vec3 { x: v.x - nx * k, y: v.y - ny * k, s: v.s - ns * k };
    }
}

/// A ball that really falls into a pipe as the cup is one, as the caddie hears it. It comes in at `speed`, so far beside the
/// middle.
fn dropped(speed: f32, beside: f32) -> Take {
    let mut w = World::with_mode(5, 50.0, Mode::Golf).with_road(Road::PuttPalace);
    let hole = &putt::holes()[0];
    let edge = (hole.cup.0, hole.cup.1);
    let mut p = Vec3 { x: beside, y: BALL_RADIUS, s: -5.0 };
    let mut v = Vec3 { x: 0.0, y: 0.0, s: speed };
    let (mut caddie, mut rng, mut mixer, mut out) = (Caddie::default(), Noise::new(6), Mixer::new(RATE), Vec::new());
    let mut sunk = false;
    for i in 0..(4.0 * RATE) as usize {
        if i % FRAME == 0 {
            for _ in 0..4 {
                let dt = sim::DT;
                v.y -= sim::GRAVITY * dt;
                p = Vec3 { x: p.x + v.x * dt, y: p.y + v.y * dt, s: p.s + v.s * dt };
                let away = p.x.hypot(p.s).max(1e-4);
                let n = (p.x / away, p.s / away);
                // The rim is a ring, and the ball touches it with the nearest place on it.
                let low = p.y;
                if away >= CUP_RADIUS {
                    if p.y < BALL_RADIUS {
                        push(&mut p, &mut v, 0.0, 1.0, 0.0, BALL_RADIUS - low, 0.2);
                    }
                } else if p.y > 0.0 {
                    let (d, h) = (CUP_RADIUS - away, low);
                    let l = d.hypot(h);
                    if l < BALL_RADIUS {
                        push(&mut p, &mut v, -n.0 * d / l, h / l, -n.1 * d / l, BALL_RADIUS - l, 0.2);
                    }
                } else {
                    if away > CUP_RADIUS - BALL_RADIUS {
                        push(&mut p, &mut v, -n.0, 0.0, -n.1, away - CUP_RADIUS + BALL_RADIUS, 0.6);
                    }
                    if p.y < BALL_RADIUS - CUP_DEPTH {
                        push(&mut p, &mut v, 0.0, 1.0, 0.0, BALL_RADIUS - CUP_DEPTH - low, 0.45);
                        (v.x, v.s) = (v.x * 0.985, v.s * 0.985);
                    }
                }
            }
            let mut events = Vec::new();
            if !sunk && p.y < -0.5 {
                sunk = true;
                events.push(Event::Sunk(0, 2));
                let round = w.putt.as_mut().unwrap();
                (round.done, round.sunk) = (true, true);
            }
            w.ball = Ball { pos: Vec3 { x: edge.0 + p.x, y: p.y, s: edge.1 + p.s }, vel: v, teed: false, ..Ball::default() };
            let scene = Scene { world: &w, cars: &[], ear: (edge.0, edge.1 - 12.0), right: (1.0, 0.0), tide: None, card: false, won: None, dt: 1.0 / 60.0 };
            let mut shots = Vec::new();
            let green = caddie.listen(&scene, &events, &[], &mut rng, &mut shots);
            mixer.apply(&Command::State(still(Green { murmur: 0.0, ..green })));
            shots.iter().for_each(|s| mixer.apply(&Command::Shot(*s)));
        }
        out.push(mixer.tick(None));
    }
    out
}

/// Something as loud and as wide as a track, with a beat.
struct Band {
    noise: Noise,
    slow: [f32; 3],
}

impl Band {
    fn tick(&mut self, i: usize) -> [f32; 2] {
        let t = i as f32 / RATE;
        let n = self.noise.tick();
        for (s, share) in self.slow.iter_mut().zip([0.004, 0.03, 0.2]) {
            *s += (n - *s) * share;
        }
        let beat = (-(t * 1.9).fract() * 5.0).exp();
        let bar = [[220.0, 277.2, 329.6], [246.9, 311.1, 370.0]][(t / 2.1) as usize % 2];
        let chord: f32 = bar.iter().map(|f| (std::f32::consts::TAU * f * t).sin()).sum();
        let x = self.slow[0] * 1.6 + self.slow[1] * 0.8 + self.slow[2] * 0.25 * (0.4 + beat) + chord * 0.045
            + (std::f32::consts::TAU * 55.0 * t).sin() * 0.13 * beat;
        [x * 1.4, x * 1.4]
    }
}

/// Hole 8 as it is meant to be, until the rules have it: up, and off again.
fn tide(w: &World) -> Option<f32> {
    let round = w.putt.filter(|r| r.hole == 7)?;
    let t = (round.ticks(w.tick) as f32 / sim::TICK_RATE as f32 / 9.0).fract();
    Some(-4.6 + 1.3 * (t * std::f32::consts::PI).sin().powi(2))
}

/// At the tee of a hole.
fn tee(number: usize) -> (World, Vec<Event>) {
    let mut w = World::with_mode(5, 50.0, Mode::Golf).with_road(Road::PuttPalace);
    let mut events = Vec::new();
    while w.phase != Phase::Playing {
        w.step(Input::default(), &mut events);
    }
    if number > 0 {
        w.go_to_hole(number, w.tick + 1);
        w.step(Input::default(), &mut events);
        events.retain(|e| matches!(e, Event::NextHole(_)));
    }
    (w, events)
}

/// The last putt of a hole, from nine meters away and as good as in.
fn last_putt(w: &mut World, events: &mut Vec<Event>) {
    let hole = w.putt.unwrap().map();
    let (x, s) = (hole.cup.0, hole.cup.1 - 9.0);
    w.ball = Ball { pos: Vec3 { x, y: hole.floor(x, s) + BALL_RADIUS, s }, vel: Vec3 { x: 0.0, y: 0.0, s: 7.6 }, teed: false, ..Ball::default() };
    events.push(Event::Hit(3.0));
}

fn hole(number: usize, seconds: f32, music: bool) -> Take {
    let (mut w, mut events) = tee(number);
    let (mut caddie, mut rng, mut player) = (Caddie::default(), Noise::new(4), Player { fast: 3.0, waits: 0 });
    let (mut mixer, mut band) = (Mixer::new(RATE), Band { noise: Noise::new(8), slow: [0.0; 3] });
    let (mut feed, mut song) = rtrb::RingBuffer::new(64);
    let mut out = Vec::new();
    let mut said = Vec::new();
    for i in 0..(seconds * RATE) as usize {
        if i % FRAME == 0 {
            if i == ((seconds - 9.0) * 60.0) as usize * FRAME && w.putt.is_some_and(|r| !r.done) {
                last_putt(&mut w, &mut events);
            }
            for _ in 0..4 {
                let input = player.press(&w);
                w.step(input, &mut events);
            }
            let (sin, cos) = w.car.yaw.sin_cos();
            let scene = Scene { world: &w, cars: &[], ear: (w.car.x, w.car.s), right: (cos, -sin), tide: tide(&w), card: false, won: None, dt: 1.0 / 60.0 };
            let mut shots = Vec::new();
            let green = caddie.listen(&scene, &events, &[], &mut rng, &mut shots);
            for e in events.drain(..).filter(|e| !matches!(e, Event::Scrape | Event::Struck(_))) {
                said.push(format!("{:.1} {e:?}", i as f32 / RATE));
                if let Event::Bump(hard) = e {
                    shots.push(shots::bump(hard, 0.1));
                }
            }
            let throttle = player.press(&w).throttle;
            let drive = Drive { car: sim::CarKind::GolfCart, speed: w.car.speed.abs(), throttle, ..Drive::default() };
            // As everybody has them who never touched them.
            let volumes = Volumes { master: 0.8, music: if music { 0.6 } else { 0.0 }, engine: 0.7, sfx: 0.9, voice: 1.0 };
            mixer.apply(&Command::State(State { drive, volumes, world: true, sea: true, green, ..State::default() }));
            shots.iter().for_each(|s| mixer.apply(&Command::Shot(*s)));
        }
        let _ = feed.push(band.tick(i));
        out.push(mixer.tick(Some(&mut song)));
    }
    println!("hole {}: {}", number + 1, said.join(", "));
    out
}

#[test]
#[ignore = "for listening and measuring"]
fn putt_palace_takes_of_sounds() {
    let mut rng = Noise::new(3);
    let none = |_: f32| Green::default();
    let mut all: Vec<(&str, f32, Vec<Shot>)> = vec![
        ("old_ball_hit_10ms", 1.0, vec![shots::ball_hit(10.0, 0.1)]),
        ("old_ball_hit_60ms", 1.5, vec![shots::ball_hit(60.0, 0.5)]),
        ("old_ball_barrier", 0.6, vec![shots::ball_barrier()]),
        ("old_bump", 0.8, vec![shots::bump(10.0, 0.1)]),
        ("old_holed", 3.0, shots::holed().into()),
        ("old_style_stroke", 1.5, vec![shots::style_stroke()]),
        ("old_countdown", 0.6, vec![shots::countdown(false)]),
        ("ball_1_tap", 0.6, vec![sounds::stroke(1.5)]),
        ("ball_2_hit", 0.8, vec![sounds::stroke(5.0)]),
        ("ball_3_hard", 1.2, vec![sounds::stroke(13.0)]),
        ("ball_clack_soft", 0.5, vec![sounds::clack(2.0)]),
        ("ball_clack", 0.5, vec![sounds::clack(9.0)]),
        ("ball_launch", 0.8, vec![sounds::launch(12.0)]),
        ("ball_land", 0.6, vec![sounds::land(6.0)]),
        ("cup", 1.5, sounds::cup(&mut rng).into()),
        ("cup_again", 1.5, sounds::cup(&mut rng).into()),
        ("cup_of_others_20m", 1.5, sounds::cup(&mut rng).map(|s| s.placed(-0.4, 0.30)).into()),
        ("result_birdie", 2.6, after_cup(&mut rng, &sounds::under(1))),
        ("result_eagle", 2.8, after_cup(&mut rng, &sounds::under(2))),
        ("result_par", 2.6, after_cup(&mut rng, &[sounds::par()])),
        ("result_over", 2.6, after_cup(&mut rng, &[sounds::over()])),
        ("result_sad_trombone", 2.6, sounds::sad().into()),
        ("pit_falling", 1.0, vec![sounds::falling(false)]),
        ("pit_splash_ball", 1.3, vec![sounds::splash(false)]),
        ("pit_falling_car", 1.0, vec![sounds::falling(true)]),
        ("pit_splash_car", 1.5, vec![sounds::splash(true)]),
        ("ball_back_again", 0.6, vec![sounds::back_again()]),
        ("water_plash_ball", 0.8, vec![sounds::plash(false, 6.0)]),
        ("water_plash_car", 0.8, vec![sounds::plash(true, 7.0)]),
        ("mill_creak", 0.7, vec![sounds::creak(&mut rng)]),
        ("die_tock", 0.5, vec![sounds::tock()]),
        ("gate_ratchet", 0.3, vec![sounds::ratchet()]),
        ("gate_warn", 0.5, vec![sounds::warn()]),
        ("gate_latch", 0.9, vec![sounds::latch(true)]),
        ("round_bell", 1.6, vec![sounds::bell()]),
        ("round_hurry", 0.4, vec![sounds::hurry(8)]),
        ("round_hurry_last", 0.4, vec![sounds::hurry(2)]),
        ("card_paper", 0.6, vec![sounds::paper()]),
        ("card_scribble", 0.5, vec![sounds::scribble(3)]),
        ("end_well_played", 2.4, vec![sounds::well_played()]),
        ("park_gull", 2.2, sounds::gull(&mut rng).into()),
        ("prop_coin", 1.2, vec![sounds::coin()]),
        ("prop_mouse", 0.6, vec![sounds::mouse()]),
        ("prop_judges", 1.3, vec![sounds::judges()]),
        ("prop_brows", 0.8, vec![sounds::brows()]),
        ("prop_drums", 1.4, vec![sounds::drums(&mut rng)]),
        ("prop_reels", 2.2, sounds::reels().into()),
        ("slot_1_lever", 0.9, vec![sounds::lever()]),
        ("slot_2_stops", 2.2, (0..3).map(|k| sounds::stop(k).later(k as f32 * 0.6)).collect()),
        ("slot_3_near_miss", 1.6, vec![sounds::near_miss()]),
        ("slot_4_win", 3.0, sounds::jackpot(&mut rng).into()),
        ("prop_duck", 0.7, vec![sounds::duck(&mut rng)]),
        ("prop_lances", 1.2, vec![sounds::lances()]),
        ("prop_burp", 0.7, vec![sounds::burp(&mut rng)]),
        ("prop_eruption", 1.6, vec![sounds::eruption()]),
        ("prop_rocket", 1.4, vec![sounds::rocket(&mut rng).placed(0.0, 0.25)]),
    ];
    let knocks = [
        ("knock_board", Stuff::Board), ("knock_brick", Stuff::Brick), ("knock_tunnel", Stuff::Tunnel), ("knock_blade", Stuff::Blade),
        ("knock_die", Stuff::Die), ("knock_gate", Stuff::Gate), ("knock_pencil", Stuff::Pencil), ("knock_car", Stuff::Car),
    ];
    all.extend([
        ("cup_1_lip", 0.5, vec![sounds::lip(4.0)]),
        ("cup_2_bottom", 0.9, vec![sounds::bottom(6.5)]),
        ("cup_3_side", 0.5, vec![sounds::side(3.0, false)]),
        ("cup_so_close", 1.2, vec![sounds::so_close()]),
        ("cart_stuck_in_cup", 1.5, sounds::stuck(6.0).into()),
        ("cart_lifted_out", 1.0, sounds::lifted(&mut rng).into()),
    ]);
    all.extend(knocks.map(|(name, stuff)| (name, 0.8, vec![sounds::knock(stuff, 7.0)])));
    for (name, seconds, shots) in &all {
        show(name, &take(*seconds, shots, none));
    }

    let glad = |much: f32, from: f32| move |t: f32| Green { cheer: if t < from { 0.0 } else { much * (-(t - from) / 1.5).exp() }, ..Green::default() };
    show("result_hole_in_one", &take(5.5, &after_cup(&mut rng, &sounds::ace()), glad(1.0, 0.76)));
    show("end_winner", &take(4.0, &sounds::winner(), glad(0.55, 0.1)));
    let ball = |b: Rolling| Green { balls: [Rolling { gain: 1.0, ..b }, Rolling::default(), Rolling::default(), Rolling::default()], ..Green::default() };
    show("roll_16_to_0", &take(6.0, &[], |t| ball(Rolling { speed: (16.0 - t * 2.7).max(0.0), ..Rolling::default() })));
    show("roll_tunnel", &take(3.0, &[], |t| ball(Rolling { speed: 9.0 - t * 2.0, hollow: f32::from((0.6..2.4).contains(&t)), ..Rolling::default() })));
    show("roll_bowl", &take(5.0, &[], |t| ball(Rolling { speed: 11.0 - t * 1.6, bowl: 1.0, pan: (t * 2.4).sin() * 0.5, ..Rolling::default() })));
    let work = |w: Work| Green { works: [Work { gain: 1.0, ..w }, Work::default()], ..Green::default() };
    show("volcano_rumble", &take(4.0, &[], |_| work(Work { rumble: 0.6, ..Work::default() })));
    show("arm_motor", &take(4.0, &[], |_| work(Work { hum: 0.55, whoosh: 0.12, color: 330.0, ..Work::default() })));
    show("park_guests", &take(6.0, &[], |_| Green { murmur: 1.0, ..Green::default() }));
    show("park_crickets", &take(6.0, &[], |_| Green { crickets: 1.0, ..Green::default() }));
    let water = |lap, drain| Green { water: Water { lap, drain, pan: 0.0, gain: 1.0 }, ..Green::default() };
    show("water_laps", &take(6.0, &[], |_| water(1.0, 0.0)));
    show("water_drains", &take(4.0, &[], |t| water(1.0 - t / 4.0, (t / 1.5).min(1.0))));
}

#[test]
#[ignore = "for listening and measuring"]
fn putt_palace_takes_of_the_cup() {
    show("cup_physical_middle", &dropped(4.0, 0.1));
    show("cup_physical_edge", &dropped(4.5, 1.05));
    show("cup_physical_lip_out", &dropped(9.0, 1.35));

}

fn mix(number: usize, seconds: f32) {
    std::thread::scope(|s| {
        for (music, name) in [(false, ""), (true, "_with_music")] {
            s.spawn(move || show(&format!("mix_hole_{}{name}", number + 1), &hole(number, seconds, music)));
        }
    });
}

#[test]
#[ignore = "for listening and measuring"]
fn putt_palace_takes_of_holes() {
    std::thread::scope(|s| {
        for (number, seconds) in [(0, 30.0), (2, 30.0), (4, 30.0), (7, 30.0), (8, 40.0)] {
            s.spawn(move || mix(number, seconds));
        }
    });
}
