//! Renders the synths without a sound device and measures what comes out.
//! Set `ZOOMER_WAVS=<folder>` to keep the renders for listening.

use std::path::PathBuf;

use sim::CarKind;

use super::{
    dsp::{BLOCK, CEILING, Limiter},
    engine::{Engine, Gearbox},
    garage::tune,
    horn::{Horns, Siren},
    mixer::{Command, Drive, Mixer, State, Volumes},
    music::{Folder, Jukebox},
    output,
    players::Other,
    shots::{self, Shot},
    traffic::{Near, REACH},
    wav,
};

const RATE: f32 = 48_000.0;
/// Frames between updates from the game, at 60 per second.
const FRAME: usize = 800;

type Take = Vec<[f32; 2]>;

struct Report {
    peak: f32,
    rms: f32,
    dc: f32,
    /// Largest size of an abrupt corner, compared with its surroundings, and
    /// when it happened.
    click: (f32, f32),
}

fn measure(take: &Take) -> Report {
    assert!(take.iter().flatten().all(|x| x.is_finite()), "not a number");
    let n = take.len() as f32;
    let side = |i: usize| take.iter().map(move |f| f[i]);
    let rms = (0..2).map(|i| side(i).map(|x| x * x).sum::<f32>() / n).fold(0.0, f32::max).sqrt();
    let dc = (0..2).map(|i| (side(i).sum::<f32>() / n).abs()).fold(0.0, f32::max);
    Report {
        peak: take.iter().flatten().fold(0.0, |a, x| a.max(x.abs())),
        rms,
        dc,
        click: (0..2).map(|i| click(&side(i).collect::<Vec<_>>())).fold((0.0, 0.0), worst),
    }
}

/// Finds jumps. The second difference of smooth sound is about as big as its
/// neighbours' within a few milliseconds, but at a jump it stands far above.
fn click(x: &[f32]) -> (f32, f32) {
    let bend: Vec<f32> = x.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).collect();
    const HALF: usize = 240;
    let mut total: Vec<f64> = vec![0.0];
    for b in &bend {
        total.push(total[total.len() - 1] + (*b as f64) * (*b as f64));
    }
    (HALF..bend.len().saturating_sub(HALF))
        .map(|i| {
            // Leave out the jump itself, which spans three samples.
            let around = total[i + HALF] - total[i - HALF] - (total[i + 3] - total[i - 2]);
            let usual = (around.max(0.0) / (2 * HALF) as f64).sqrt() as f32;
            // Corners below about -66 dB are lost under everything else.
            (bend[i] / (usual + 0.0005), i as f32 / RATE)
        })
        .fold((0.0, 0.0), worst)
}

fn worst(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    if b.0 > a.0 { b } else { a }
}

fn show(name: &str, take: &Take) -> Report {
    let r = measure(take);
    println!(
        "{name:<22} peak {:.3}  rms {:6.1} dB  dc {:.6}  click {:4.1} at {:5.2} s  centroid {:5.0} Hz",
        r.peak,
        20.0 * r.rms.max(1e-9).log10(),
        r.dc,
        r.click.0,
        r.click.1,
        centroid(take),
    );
    if let Some(dir) = std::env::var_os("ZOOMER_WAVS") {
        let mut bytes = wav::header(RATE as u32, take.len() as u32).to_vec();
        bytes.extend(take.iter().flat_map(|f| wav::frame(*f)));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(PathBuf::from(dir).join(format!("{name}.wav")), bytes).unwrap();
    }
    r
}

/// Energy between two frequencies, from a bank of single-frequency probes.
fn energy(take: &Take, freqs: impl Iterator<Item = f32>) -> Vec<(f32, f32)> {
    let mono: Vec<f32> = take.iter().map(|f| f[0] + f[1]).collect();
    // Windows of 2048 frames, so probes 23 Hz apart miss nothing.
    freqs
        .map(|freq| {
            let w = 2.0 * (std::f32::consts::TAU * freq / RATE).cos();
            let power = mono
                .chunks(2048)
                .step_by(1 + mono.len() / 2048 / 40)
                .map(|chunk| {
                    let (mut a, mut b) = (0.0f32, 0.0f32);
                    for x in chunk {
                        (a, b) = (x + w * a - b, a);
                    }
                    a * a + b * b - w * a * b
                })
                .sum();
            (freq, power)
        })
        .collect()
}

fn centroid(take: &Take) -> f32 {
    // Evenly spaced in pitch, so weight each probe by the width it stands for.
    let bands = energy(take, (0..54).map(|i| 30.0 * 2f32.powf(i as f32 / 6.0)));
    let total: f32 = bands.iter().map(|(f, e)| f * e).sum();
    bands.iter().map(|(f, e)| f * f * e).sum::<f32>() / total.max(1e-12)
}

fn full() -> Volumes {
    Volumes { master: 1.0, music: 1.0, engine: 1.0, sfx: 1.0, voice: 1.0 }
}

fn driving(speed: f32) -> State {
    State {
        drive: Drive { speed, throttle: 1.0, ..Drive::default() },
        volumes: full(),
        world: true,
        sea: true,
        ..State::default()
    }
}

/// Runs the whole mixer, asking for new input 60 times a second.
fn render(seconds: f32, mut game: impl FnMut(f32, &mut Vec<Shot>) -> State) -> Take {
    let mut mixer = Mixer::new(RATE);
    let mut shots = Vec::new();
    let mut take = Vec::new();
    for i in 0..(seconds * RATE) as usize {
        if i % FRAME == 0 {
            mixer.apply(&Command::State(game(i as f32 / RATE, &mut shots)));
            for shot in shots.drain(..) {
                mixer.apply(&Command::Shot(shot));
            }
        }
        take.push(mixer.tick(None));
    }
    take
}

fn engine_alone(seconds: f32, mut drive: impl FnMut(f32) -> Drive) -> (Take, Vec<(usize, f32)>) {
    let mut engine = Engine::new(RATE);
    let mut gears = Vec::new();
    let take = (0..(seconds * RATE) as usize)
        .map(|i| {
            if i % BLOCK == 0 {
                engine.control(&drive(i as f32 / RATE));
                gears.push((engine.gearbox.gear, engine.gearbox.rpm));
            }
            engine.tick()
        })
        .collect();
    (take, gears)
}

fn check(name: &str, take: &Take) -> Report {
    let r = show(name, take);
    assert!(r.peak < 1.0, "{name} peaks at {}", r.peak);
    assert!(r.dc < 0.002, "{name} has an offset of {}", r.dc);
    assert!(r.click.0 < 9.0, "{name} clicks: {:?}", r.click);
    r
}

#[test]
fn click_detector_finds_clicks() {
    let smooth: Vec<f32> = (0..9600).map(|i| (i as f32 * 0.03).sin() * 0.3).collect();
    assert!(click(&smooth).0 < 4.0);
    let mut jump = smooth.clone();
    jump[5000..].iter_mut().for_each(|x| *x += 0.03);
    assert!(click(&jump).0 > 20.0, "{:?}", click(&jump));
}

#[test]
fn engine_sweeps_and_shifts_smoothly() {
    // Pull away flat out, lift off, brake to a stop.
    let (take, gears) = engine_alone(24.0, |t| {
        let speed = if t < 14.0 {
            68.0 * (1.0 - (-t / 3.9).exp())
        } else {
            (66.0 - (t - 14.0) * 5.0 - (t - 17.0).max(0.0) * 12.0).max(0.0)
        };
        let throttle = if t < 14.0 { 1.0 } else { 0.0 };
        let brake = if t > 17.0 { 1.0 } else { 0.0 };
        Drive { speed, throttle, brake, ..Drive::default() }
    });
    check("engine_run", &take);
    let shifts = |range: std::ops::Range<usize>| {
        gears[range].windows(2).filter(|w| w[0].0 != w[1].0).count()
    };
    let ticks = (RATE as usize) / BLOCK;
    println!(
        "upshifts {}, downshifts {}",
        shifts(0..14 * ticks),
        shifts(14 * ticks..24 * ticks - 1)
    );
    assert_eq!(shifts(0..14 * ticks), 5, "one shift for each gear, with no hunting");
    let top = gears.iter().map(|g| g.1).fold(0.0, f32::max);
    println!("highest rpm {top:.0}");
    assert!(top < 7900.0);
    let leap = gears.windows(2).map(|w| (w[1].1 - w[0].1).abs()).fold(0.0, f32::max);
    assert!(leap < 30.0, "rpm leaps by {leap} in one block");
}

#[test]
fn every_gearbox_holds_a_gear_at_any_steady_speed() {
    let dt = BLOCK as f32 / RATE;
    for car in CarKind::EVERY {
        for speed in 0..100 {
            for throttle in [0.0, 0.5, 1.0] {
                let drive = Drive { car, speed: speed as f32, throttle, ..Drive::default() };
                let mut gearbox = Gearbox::new(1.0 / dt);
                let mut last_change = 0.0;
                for i in 0..(5.0 / dt) as usize {
                    let before = gearbox.gear;
                    gearbox.step(&drive, &tune(car), dt);
                    if gearbox.gear != before {
                        last_change = i as f32 * dt;
                    }
                }
                assert!(last_change < 3.5, "{car:?} hunts at {speed} m/s, throttle {throttle}");
                let limit = tune(car).redline * 1.05;
                assert!(gearbox.rpm.is_finite() && gearbox.rpm < limit, "{car:?} over-revs");
            }
        }
    }
}

/// Pulls away as the rules would, holds top speed, boosts, then brakes.
fn test_drive(car: CarKind) -> (Take, Vec<(usize, f32)>) {
    let spec = car.spec();
    let mut speed = 0.0f32;
    let mut last = 0.0;
    engine_alone(22.0, |t| {
        let boosting = (13.0..17.0).contains(&t);
        let top = if boosting { spec.boost_top_speed } else { spec.top_speed };
        let push = if boosting { spec.push + 9.0 } else { spec.push };
        let accel = if t < 17.0 { push * (1.0 - speed / top) } else { -14.0 };
        speed = (speed + (accel - 0.4 - speed * 0.01) * (t - last)).max(0.0);
        last = t;
        let throttle = if t < 17.0 { 1.0 } else { 0.0 };
        Drive { car, speed, throttle, brake: 1.0 - throttle, boosting, ..Drive::default() }
    })
}

#[test]
fn every_car_has_its_own_clean_voice() {
    let mut voices = Vec::new();
    for car in CarKind::EVERY {
        let (take, gears) = test_drive(car);
        let r = check(&format!("car_{car:?}"), &take);
        let second = RATE as usize;
        let cruise = take[10 * second..12 * second].to_vec();
        let color = centroid(&cruise);
        let (gear, rpm) = gears[11 * second / BLOCK];
        println!(
            "    cruising: gear {}, {rpm:.0} rpm, {:.1} dB, centroid {color:.0} Hz",
            gear + 1,
            20.0 * measure(&cruise).rms.log10(),
        );
        assert!((0.02..0.2).contains(&r.rms), "{car:?} level {}", r.rms);
        voices.push((car, color));
    }
    let color = |car| voices.iter().find(|v| v.0 == car).unwrap().1;
    for car in [CarKind::Coupe, CarKind::Pickup, CarKind::IceCream, CarKind::GolfCart] {
        assert!(color(CarKind::Muscle) < color(car), "the V8 is deeper than {car:?}");
    }
}

/// One press from 0.3 s, held for `held` seconds.
fn honk(car: (CarKind, u8), held: f32, seconds: f32) -> Take {
    let mut horn = Horns::new(RATE);
    (0..(seconds * RATE) as usize)
        .map(|i| {
            if i % BLOCK == 0 {
                let t = i as f32 / RATE;
                horn.control(car, (0.3..0.3 + held).contains(&t), 1.0);
            }
            [horn.tick(); 2]
        })
        .collect()
}

#[test]
fn bought_horns_speak_cleanly_and_play_to_the_end() {
    for item in crate::shop::Shelf::Horn.items() {
        let mut outfit = crate::settings::Settings::default().outfit();
        outfit.put_on(item);
        let which = outfit.wear.horn();
        assert!(which > 0, "{}", item.key);
        let own = honk((CarKind::Coupe, 0), 0.6, 1.0);
        let take = honk((CarKind::Coupe, which), 0.6, 5.0);
        assert!(take[..own.len()] != own[..], "{} is the car's own horn", item.key);
        let r = check(item.key, &take);
        assert!((0.1..0.8).contains(&r.peak), "{} peaks at {}", item.key, r.peak);
        assert!(level(&take, 0.0, 0.29) == 0.0 && level(&take, 4.8, 5.0) < 1e-4, "{} lingers", item.key);
        // A tap plays a whole tune, and that takes a while.
        let tap = honk((CarKind::Coupe, which), 0.02, 5.0);
        let long = level(&tap, 0.55, 0.75) > 0.005;
        assert_eq!(long, item.key != "horn_train", "{}", item.key);
        assert!(level(&tap, 4.0, 5.0) < 1e-4);
    }
    // Numbers from a newer game sound like the car.
    assert_eq!(honk((CarKind::Bus, 200), 0.5, 1.0), honk((CarKind::Bus, 0), 0.5, 1.0));
}

/// Level over a stretch of time, in seconds.
fn level(take: &Take, from: f32, to: f32) -> f32 {
    let part = &take[(from * RATE) as usize..(to * RATE) as usize];
    (part.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum::<f32>() / part.len() as f32).sqrt()
}

#[test]
fn every_horn_speaks_cleanly_and_differs() {
    let mut colors: Vec<(CarKind, f32)> = Vec::new();
    for car in CarKind::ALL {
        let take = honk((car, 0), 0.6, 1.8);
        let r = check(&format!("horn_{car:?}"), &take);
        assert!((0.1..0.8).contains(&r.peak), "{car:?} peaks at {}", r.peak);
        assert!(level(&take, 0.0, 0.29) == 0.0 && level(&take, 1.7, 1.8) < 1e-4, "{car:?} lingers");
        // A quick tap is still heard.
        let tap = check(&format!("horn_tap_{car:?}"), &honk((car, 0), 0.02, 1.0));
        assert!(tap.peak > 0.08, "{car:?} tap {}", tap.peak);
        colors.push((car, centroid(&take)));
    }
    colors.sort_by(|a, b| a.1.total_cmp(&b.1));
    println!("{colors:?}");
    assert!(colors.windows(2).all(|w| w[1].1 > w[0].1 * 1.03), "two horns are alike: {colors:?}");
    assert_eq!(colors[0].0, CarKind::Bus);
    assert_eq!(colors[6].0, CarKind::GolfCart);

    // Hammering the button while changing cars.
    let mut horn = Horns::new(RATE);
    let mash = (0..(6.0 * RATE) as usize)
        .map(|i| {
            let t = i as f32 / RATE;
            if i % BLOCK == 0 {
                horn.control((CarKind::ALL[(t / 0.7) as usize % 7], (t / 1.1) as u8 % 7), (t * 5.3).fract() < 0.6, 1.0);
            }
            [horn.tick(); 2]
        })
        .collect();
    check("horn_mash", &mash);
}

#[test]
fn siren_wails_yelps_and_settles() {
    let mut siren = Siren::new(RATE);
    let take: Take = (0..(30.0 * RATE) as usize)
        .map(|i| {
            let t = i as f32 / RATE;
            if i % BLOCK == 0 {
                siren.control(t < 28.0, (22.0..24.0).contains(&t), 1.0);
            }
            [siren.tick(); 2]
        })
        .collect();
    check("siren", &take);
    let (start, later) = (level(&take, 0.5, 5.7), level(&take, 15.0, 20.2));
    println!("siren {start:.4} at first, {later:.4} once it is familiar");
    assert!(later < start * 0.75 && later > start * 0.3);
    assert!(level(&take, 29.5, 30.0) < 1e-4);

    // Pitch, from upward crossings, turns round far more often in the yelp.
    let turns = |from: f32, to: f32| {
        let part = &take[(from * RATE) as usize..(to * RATE) as usize];
        let pitch: Vec<usize> = part
            .chunks(1200)
            .map(|c| c.windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count())
            .collect();
        let middle = 19;
        pitch.windows(2).filter(|w| (w[0] < middle) != (w[1] < middle)).count()
    };
    let (wail, yelp) = (turns(10.0, 12.0), turns(22.0, 24.0));
    println!("crossings of the middle in 2 s: wail {wail}, yelp {yelp}");
    assert!(wail <= 3 && yelp >= 8);
}

/// Only other players can be heard: this car is parked with its engine off.
fn listen(seconds: f32, mut others: impl FnMut(f32) -> [Option<Other>; 3]) -> Take {
    render(seconds, |t, _| {
        let mut s = driving(0.0);
        s.drive.crashed = true;
        s.sea = false;
        s.others = others(t);
        s
    })
}

#[test]
fn other_players_pass_join_and_leave_cleanly() {
    // A police car overtakes on the right with everything on.
    let pass = listen(8.0, |t| {
        let (speed, ds) = (45.0, (t - 4.0) * 45.0);
        let other = Other {
            id: 2,
            car: CarKind::Police,
            speed,
            siren: true,
            dx: 3.7,
            ds,
            closing: -speed,
            ..Other::default()
        };
        [Some(other), None, None]
    });
    check("other_pass", &pass);
    let near = level(&pass, 3.8, 4.3);
    assert!(near > level(&pass, 0.5, 1.5) * 2.0 && near > level(&pass, 6.5, 7.5) * 2.0);
    let side = |i: usize| pass[182_000..206_000].iter().map(|f| f[i] * f[i]).sum::<f32>();
    assert!(side(1) > side(0) * 1.5, "it passed on the right");

    // Doppler: a horn is higher on the way in than on the way out.
    let horn = |ds: f32, closing: f32| {
        let take = listen(1.5, |t| {
            let ds = ds - closing * t;
            let o =
                Other { car: CarKind::GolfCart, horn: t > 0.5, ds, closing, ..Other::default() };
            [Some(o), None, None]
        });
        let bands = energy(&take, (0..80).map(|i| 700.0 + i as f32 * 12.0));
        bands.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
    };
    let (coming, going) = (horn(60.0, 30.0), horn(-20.0, 30.0));
    println!("horn {coming:.0} Hz coming, {going:.0} Hz going");
    assert!(coming > 1100.0 && going < 1000.0);

    // People and cars coming and going, with bad numbers off the network.
    let busy = listen(14.0, |t| {
        std::array::from_fn(|i| {
            let slot = t * 1.3 + i as f32 * 0.37;
            (slot.fract() < 0.75).then(|| Other {
                id: (slot as u8).wrapping_mul(3) + i as u8,
                car: CarKind::ALL[(slot as usize + i) % 7],
                speed: if (slot * 60.0) as u32 % 41 == 0 { f32::NAN } else { 50.0 },
                horn: (slot * 3.0).fract() < 0.4,
                siren: i == 1,
                boosting: i == 2,
                dx: i as f32 * 4.0 - 4.0,
                ds: 12.0 - slot.fract() * 30.0,
                closing: if (slot * 60.0) as u32 % 53 == 0 { f32::INFINITY } else { 20.0 },
                ..Other::default()
            })
        })
    });
    check("other_busy", &busy);

    let left = listen(4.0, |t| {
        let o = Other { speed: 50.0, ds: 5.0, siren: true, horn: true, ..Other::default() };
        [(t < 2.0).then_some(o), None, None]
    });
    check("other_leaves", &left);
    assert!(level(&left, 1.0, 2.0) > 0.01 && level(&left, 3.5, 4.0) < 1e-4);
}

#[test]
fn ramming_scales_with_speed() {
    let mut last = 0.0;
    for speed in [0.0, 10.0, 25.0, 45.0] {
        let r = measure(&alone(&[shots::rammed(speed, 1.0)], 1.6));
        println!("rammed at {speed:2} m/s: peak {:.3}, {:.1} dB", r.peak, 20.0 * r.rms.log10());
        assert!(r.rms > last);
        last = r.rms;
    }
}

#[test]
fn changing_cars_is_silent() {
    let (take, _) = engine_alone(12.0, |t| Drive {
        car: CarKind::ALL[(t / 0.9) as usize % CarKind::ALL.len()],
        speed: 50.0,
        throttle: 1.0,
        ..Drive::default()
    });
    check("car_changes", &take);
}

#[test]
fn heavier_cars_hit_lower() {
    let mut last = f32::MAX;
    for car in [CarKind::GolfCart, CarKind::Coupe, CarKind::Pickup, CarKind::Bus] {
        let hit = alone(&[shots::ball_hit(60.0, tune(car).heft)], 1.6);
        check(&format!("hit_by_{car:?}"), &hit);
        let bump = alone(&[shots::bump(15.0, tune(car).heft)], 1.2);
        check(&format!("bump_by_{car:?}"), &bump);
        let now = centroid(&hit) + centroid(&bump);
        assert!(now < last, "{car:?}");
        last = now;
    }
}

#[test]
fn engine_survives_awkward_moments() {
    // Free revving, boost, a crash, a respawn at speed, then nervous pedals.
    let (take, _) = engine_alone(16.0, |t| match t {
        t if t < 3.0 => Drive {
            throttle: if t % 1.0 < 0.5 { 1.0 } else { 0.0 },
            neutral: true,
            ..Drive::default()
        },
        t if t < 8.0 => Drive {
            speed: 60.0 + (t - 3.0) * 5.0,
            throttle: 1.0,
            boosting: t < 7.0,
            ..Drive::default()
        },
        t if t < 9.0 => Drive { crashed: true, neutral: true, throttle: 1.0, ..Drive::default() },
        t => Drive {
            speed: 48.0 + (t - 9.0) * 2.0,
            throttle: if t % 0.3 < 0.15 { 1.0 } else { 0.0 },
            ..Drive::default()
        },
    });
    check("engine_awkward", &take);
}

#[test]
fn layers_are_clean_and_grow_with_speed() {
    let steady = |speed: f32| {
        // Sound effects only, to hear the wind and road without the engine.
        let take = render(4.0, |_, _| State {
            volumes: Volumes { engine: 0.0, ..full() },
            sea: false,
            ..driving(speed)
        });
        check(&format!("wind_{speed:.0}"), &take).rms
    };
    let levels: Vec<f32> = [10.0, 30.0, 50.0, 70.0, 90.0].map(steady).to_vec();
    assert!(levels.windows(2).all(|w| w[1] > w[0] * 1.15), "{levels:?}");

    let sea = render(8.0, |_, _| State { world: false, ..driving(0.0) });
    assert!(check("sea", &sea).rms > 0.003);

    let scrape = render(4.0, |t, _| {
        let mut s = driving(60.0);
        s.volumes.engine = 0.0;
        s.drive.scrape = if t % 1.0 < 0.4 { 1.0 } else { 0.0 };
        s.drive.grip_used = if t % 1.0 > 0.6 { 1.0 } else { 0.0 };
        s
    });
    check("scrape", &scrape);
}

#[test]
fn passing_traffic_swells_moves_and_never_clicks() {
    let pass = |closing: f32, size: f32, dx: f32| {
        render(4.0, |t, _| {
            let mut s = driving(0.0);
            // Only traffic: no engine, and a road that is standing still.
            s.volumes.engine = 0.0;
            s.sea = false;
            let ds = (2.0 - t) * closing;
            s.near[0] = (ds.abs() < REACH).then_some(Near { id: 3, size, dx, ds, closing });
            s
        })
    };
    let slow = check("pass_car_slow", &pass(12.0, 0.0, 3.0));
    let fast = check("pass_car_fast", &pass(45.0, 0.0, 3.0));
    let truck = pass(45.0, 1.0, 3.0);
    let big = check("pass_truck_fast", &truck);
    assert!(fast.peak > slow.peak * 1.3 && big.peak > fast.peak);
    // It is on the right, and loudest as it goes by.
    let level = |range: std::ops::Range<usize>, i: usize| {
        truck[range].iter().map(|f| f[i] * f[i]).sum::<f32>()
    };
    let near = 90_000..102_000;
    assert!(level(near.clone(), 1) > level(near.clone(), 0) * 1.5);
    assert!(level(near.clone(), 1) > level(24_000..36_000, 1) * 50.0);

    // Far more vehicles than voices, coming and going at random.
    let mut rng = super::dsp::Noise::new(5);
    let crowd = render(8.0, |t, _| {
        let mut s = driving(0.0);
        s.volumes.engine = 0.0;
        for (i, slot) in s.near.iter_mut().enumerate() {
            let id = (t * 5.0) as u32 * 3 + i as u32;
            let ds = rng.range(-1.0, 1.0) + 20.0 - (t * 5.0).fract() * 40.0;
            *slot = Some(Near { id, size: (i % 2) as f32, dx: 3.0 - i as f32, ds, closing: 40.0 });
        }
        s
    });
    check("pass_crowd", &crowd);
}

fn alone(shots: &[Shot], seconds: f32) -> Take {
    let mut all = Some(shots.to_vec());
    // The world is audible but has nothing in it.
    render(seconds, |t, out| {
        if t > 0.3 {
            out.extend(all.take().into_iter().flatten());
        }
        let mut s = driving(0.0);
        s.volumes.engine = 0.0;
        s.sea = false;
        s
    })
}

#[test]
fn ball_hits_get_louder_and_deeper_with_speed() {
    let mut last: Option<(f32, f32, f32)> = None;
    for speed in [5.0, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0] {
        let take = alone(&[shots::ball_hit(speed, 0.35)], 1.6);
        let r = check(&format!("hit_{speed:.0}"), &take);
        let low: f32 = energy(&take, (1..5).map(|i| i as f32 * 25.0)).iter().map(|e| e.1).sum();
        let all: f32 = energy(&take, (1..160).map(|i| i as f32 * 25.0)).iter().map(|e| e.1).sum();
        let now = (r.rms, centroid(&take), low / all);
        println!("    share of energy below 110 Hz: {:.0}%", now.2 * 100.0);
        if let Some(last) = last {
            assert!(now.0 > last.0, "louder: {last:?} {now:?}");
            assert!(now.2 > last.2, "deeper: {last:?} {now:?}");
        }
        last = Some(now);
    }
}

#[test]
fn every_one_shot_is_clean() {
    let one = |shot| vec![shot];
    let all: Vec<(&str, Vec<Shot>)> = vec![
        ("ball_traffic", one(shots::ball_traffic(40.0))),
        ("ball_barrier", one(shots::ball_barrier())),
        ("bump", one(shots::bump(15.0, 0.35))),
        ("rammed_slow", one(shots::rammed(5.0, 1.0))),
        ("rammed_fast", one(shots::rammed(40.0, 1.0))),
        ("tumble", one(shots::tumble(0.9, 0.0))),
        ("tumble_van", one(shots::tumble(0.7, 0.7))),
        ("crash", one(shots::crash())),
        ("near_miss_1", one(shots::near_miss(1, 0.3))),
        ("near_miss_8", one(shots::near_miss(8, 0.3))),
        ("style_stroke", one(shots::style_stroke())),
        ("passed", one(shots::passed())),
        ("too_fast", one(shots::too_fast())),
        ("holed", shots::holed().to_vec()),
        ("finished", shots::finished().to_vec()),
        ("chime", shots::chime().to_vec()),
        ("count", one(shots::countdown(false))),
        ("go", one(shots::countdown(true))),
        ("honk", one(shots::honk(0.0, true))),
        ("honk_truck", one(shots::honk(1.0, false))),
        ("door_open", one(shots::door(false))),
        ("door_shut", one(shots::door(true))),
        ("thrown", one(shots::thrown(25.0))),
        ("step", one(shots::step(true))),
        ("hop", one(shots::hop())),
        ("broken", one(shots::broken())),
        ("spanner", one(shots::spanner())),
        ("repaired", one(shots::repaired())),
        ("ui_move", one(shots::ui_move())),
        ("ui_confirm", one(shots::ui_confirm())),
        ("ui_back", one(shots::ui_back())),
    ];
    for (name, shots) in all {
        let r = check(name, &alone(&shots, 2.5));
        assert!(r.peak > 0.03, "{name} cannot be heard: {}", r.peak);
    }
}

#[test]
fn a_pile_up_never_clips() {
    let mut mixer = Mixer::new(RATE);
    let mut state = driving(90.0);
    state.drive.boosting = true;
    state.drive.scrape = 1.0;
    let mut take = Vec::new();
    for i in 0..(5.0 * RATE) as usize {
        if i % FRAME == 0 {
            mixer.apply(&Command::State(state));
            for shot in [
                shots::crash(),
                shots::ball_hit(95.0, 1.0),
                shots::holed()[0],
                shots::bump(30.0, 1.0),
            ] {
                mixer.apply(&Command::Shot(shot));
            }
        }
        take.push(mixer.tick(None));
    }
    let r = show("pile_up", &take);
    assert!(r.peak <= CEILING);

    // Even input far beyond full scale stays under the ceiling.
    let mut limiter = Limiter::new(RATE);
    let mut rng = super::dsp::Noise::new(3);
    let peak = (0..200_000)
        .map(|i| {
            let size = if i % 5000 < 40 { 30.0 } else { 0.4 };
            let [l, r] = limiter.tick([rng.tick() * size, f32::NAN]);
            assert!(r == 0.0);
            l.abs()
        })
        .fold(0.0, f32::max);
    assert!(peak <= CEILING && peak > 0.3);
}

#[test]
fn pause_silences_the_game_but_not_the_menu() {
    let take = render(4.0, |t, out| {
        let mut s = driving(70.0);
        s.world = t < 1.0;
        s.sea = t < 1.0;
        if (3.0..3.0 + 1.0 / 60.0).contains(&t) {
            out.push(shots::ui_confirm());
        }
        s
    });
    check("pause", &take);
    let peak = |a: f32, b: f32| {
        take[(a * RATE) as usize..(b * RATE) as usize]
            .iter()
            .flatten()
            .fold(0.0f32, |m, x| m.max(x.abs()))
    };
    println!(
        "playing {:.4}  paused {:.6}  menu {:.4}",
        peak(0.5, 1.0),
        peak(2.8, 3.0),
        peak(3.0, 3.5)
    );
    assert!(peak(0.5, 1.0) > 0.05 && peak(2.8, 3.0) < 0.0005 && peak(3.0, 3.5) > 0.03);
}

#[test]
fn volumes_apply_live() {
    let loudness = |volumes: Volumes| {
        let take = render(2.0, |_, _| State { volumes, sea: false, ..driving(65.0) });
        measure(&take[RATE as usize..].to_vec()).rms
    };
    let all = loudness(full());
    assert!(loudness(Volumes { master: 0.0, ..full() }) < 1e-6);
    assert!(loudness(Volumes { master: 0.5, ..full() }) < all * 0.3);
    assert!(loudness(Volumes { engine: 0.0, ..full() }) < all * 0.9);
    assert!(loudness(Volumes { sfx: 0.0, ..full() }) < all * 0.98);
}

#[test]
fn mixing_leaves_plenty_of_time_to_spare() {
    let start = std::time::Instant::now();
    let take = render(5.0, |t, out| {
        if t % 0.5 < 0.01 {
            out.push(shots::ball_hit(80.0, 0.35));
        }
        let mut s = driving(70.0);
        for (i, slot) in s.near.iter_mut().enumerate() {
            *slot = Some(Near { id: i as u32, size: 1.0, dx: 3.0, ds: 5.0, closing: 0.0 });
        }
        s.drive.siren = true;
        s.others = std::array::from_fn(|i| {
            let car = CarKind::Police;
            let id = i as u8;
            Some(Other { id, car, speed: 70.0, siren: true, ds: 9.0, ..Other::default() })
        });
        s
    });
    let share = start.elapsed().as_secs_f32() / 5.0;
    show("busy_mix", &take);
    println!("busy mix takes {:.1}% of real time in this build", share * 100.0);
}

// ----------------------------------------------------------------- Music

fn music_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("zoomer-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// Writes a sine as a track, at whatever sample rate.
fn write_track(path: PathBuf, freq: f32, rate: u32, seconds: f32) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let frames = (seconds * rate as f32) as u32;
    let mut bytes = wav::header(rate, frames).to_vec();
    for i in 0..frames {
        let x = (std::f64::consts::TAU * freq as f64 * i as f64 / rate as f64).sin() as f32 * 0.5;
        bytes.extend(wav::frame([x, x]));
    }
    std::fs::write(path, bytes).unwrap();
}

fn play(jukebox: &mut Jukebox, seconds: f32) -> Take {
    let mut take = vec![[0.0; 2]; (seconds * RATE) as usize / 512 * 512];
    for chunk in take.chunks_mut(512) {
        jukebox.fill(chunk, RATE);
    }
    take
}

#[test]
fn missing_and_broken_music_is_silent() {
    let root = music_root("broken");
    let mut jukebox = Jukebox::new(vec![root.clone(), root.join("nowhere")], 1);
    for folder in [Folder::Menu, Folder::Coast, Folder::City, Folder::Results] {
        jukebox.switch_to(folder);
        assert!(!jukebox.fill(&mut [[0.0; 2]; 64], RATE));
    }
    std::fs::create_dir_all(root.join("menu")).unwrap();
    for name in ["a.ogg", "b.mp3", "c.flac", "d.wav", "e.txt"] {
        std::fs::write(root.join("menu").join(name), b"this is not music").unwrap();
    }
    std::fs::write(root.join("menu/empty.wav"), wav::header(44_100, 0)).unwrap();
    jukebox.switch_to(Folder::Menu);
    assert_eq!(jukebox.playing().0, 0);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn music_resamples_crossfades_and_moves_on() {
    let root = music_root("fade");
    write_track(root.join("menu/one.wav"), 220.0, 44_100, 12.0);
    write_track(root.join("coast/two.WAV"), 330.0, 96_000, 3.0);
    write_track(root.join("coast/three.wav"), 330.0, 22_050, 3.0);
    let mut jukebox = Jukebox::new(vec![root.clone()], 9);
    jukebox.switch_to(Folder::Menu);
    let mut take = play(&mut jukebox, 2.0);
    // Still 220 Hz after changing the sample rate.
    let crossings = take.windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count();
    assert!((437..=441).contains(&crossings), "{crossings}");

    jukebox.switch_to(Folder::Coast);
    assert_eq!(jukebox.playing().0, 2);
    take.extend(play(&mut jukebox, 2.5));
    assert_eq!(jukebox.playing().0, 1, "the old track is gone after the fade");
    let first = jukebox.playing().1.map(|p| p.to_owned());
    check("music_crossfade", &take);

    // No results music here, so the course keeps playing.
    jukebox.switch_to(Folder::Results);
    play(&mut jukebox, 1.0);
    assert_eq!(jukebox.playing().0, 1);
    assert_ne!(jukebox.playing().1, first.as_deref(), "the other track follows");

    jukebox.switch_to(Folder::City);
    play(&mut jukebox, 2.5);
    assert_eq!(jukebox.playing().0, 0, "an empty folder fades to silence");
    let _ = std::fs::remove_dir_all(root);
}

/// Checks the real tracks, which are not in the repository:
/// `ZOOMER_MUSIC=<music folder> cargo test -p zoomer real_music -- --ignored`
#[test]
#[ignore = "needs the owner's tracks"]
fn real_music_decodes_and_leaves_room() {
    let root = PathBuf::from(std::env::var_os("ZOOMER_MUSIC").expect("ZOOMER_MUSIC"));
    let mut tracks = Vec::new();
    for folder in ["menu", "coast", "city", "results"] {
        for entry in std::fs::read_dir(root.join(folder)).into_iter().flatten().flatten() {
            if entry.path().extension().is_some_and(|e| e == "ogg") {
                tracks.push(entry.path());
            }
        }
    }
    assert!(!tracks.is_empty());
    std::thread::scope(|scope| {
        for path in &tracks {
            scope.spawn(move || {
                let (take, failures) = super::music::decode_all(path, RATE).unwrap();
                let r = measure(&take);
                println!(
                    "{:<14} {:6.2} s  bad packets {failures}  peak {:.3}  rms {:.1} dB  click {:.1} at {:.2} s",
                    path.file_name().unwrap().to_string_lossy(),
                    take.len() as f32 / RATE,
                    r.peak,
                    20.0 * r.rms.log10(),
                    r.click.0,
                    r.click.1,
                );
                assert!(failures == 0 && take.len() > 48_000 * 10);
            });
        }
    });

    // Walk through the screens, crossfading every time.
    let mut jukebox = Jukebox::new(vec![root], 4);
    let mut take = Vec::new();
    for folder in [Folder::Menu, Folder::Coast, Folder::Results, Folder::City, Folder::Menu] {
        jukebox.switch_to(folder);
        take.extend(play(&mut jukebox, 4.0));
        assert_eq!(jukebox.playing().0, 1);
    }
    show("real_crossfades", &take);

    // How far the effects stand above the music, at the default volumes.
    let volumes = Volumes { master: 0.8, music: 0.6, engine: 0.7, sfx: 0.9, voice: 0.9 };
    let mix = |music: bool, shot: Option<Shot>, driving_on: bool| {
        let mut jukebox =
            Jukebox::new(vec![PathBuf::from(std::env::var_os("ZOOMER_MUSIC").unwrap())], 4);
        jukebox.switch_to(Folder::Coast);
        play(&mut jukebox, 20.0);
        let song = play(&mut jukebox, 3.0);
        let (mut feed, mut stream) = rtrb::RingBuffer::new(song.len());
        for frame in song {
            feed.push(if music { frame } else { [0.0; 2] }).unwrap();
        }
        let mut mixer = Mixer::new(RATE);
        let mut state = State { volumes, ..driving(65.0) };
        if !driving_on {
            state.drive = Drive::default();
            state.volumes.engine = 0.0;
        }
        let mut take = Vec::new();
        for i in 0..stream.slots() {
            if i % FRAME == 0 {
                mixer.apply(&Command::State(state));
            }
            if i == 96_000 {
                shot.iter().for_each(|s| mixer.apply(&Command::Shot(*s)));
            }
            take.push(mixer.tick(Some(&mut stream)));
        }
        take
    };
    let level = |take: &Take| 20.0 * measure(&take[96_000..102_000].to_vec()).rms.log10();
    println!("music alone {:.1} dB", level(&mix(true, None, false)));
    println!("engine and wind alone {:.1} dB", level(&mix(false, None, true)));
    for (name, shot) in [
        ("hit at 20 m/s", shots::ball_hit(20.0, 0.35)),
        ("hit at 65 m/s", shots::ball_hit(65.0, 0.35)),
        ("near miss", shots::near_miss(1, 0.6)),
        ("bump", shots::bump(12.0, 0.35)),
        ("crash", shots::crash()),
        ("countdown", shots::countdown(false)),
    ] {
        println!("{name:<14} {:.1} dB", level(&mix(false, Some(shot), false)));
    }
    // This car's own siren, which may be on for a whole round.
    let siren = {
        let mut mixer = Mixer::new(RATE);
        let mut state = State { volumes, world: true, ..State::default() };
        state.drive =
            Drive { car: CarKind::Police, siren: true, crashed: true, ..Drive::default() };
        mixer.apply(&Command::State(state));
        (0..(25.0 * RATE) as usize).map(|_| mixer.tick(None)).collect::<Take>()
    };
    println!(
        "siren          {:.1} dB at first",
        20.0 * super::tests::level(&siren, 0.5, 5.7).log10()
    );
    println!(
        "siren          {:.1} dB settled",
        20.0 * super::tests::level(&siren, 19.0, 24.2).log10()
    );
    let r = show("real_drive", &mix(true, Some(shots::ball_hit(65.0, 0.35)), true));
    assert!(r.peak < 1.0);
}

/// Opens the real sound device, but plays only silence.
#[test]
#[ignore = "needs a sound device"]
fn speakers_open_and_pull_sound() {
    let (mut link, _) = output::start(output::Mode::Speakers).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    for _ in 0..50 {
        link.send(Command::State(State::default()));
    }
    assert!(link.waiting() > 0);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(link.waiting(), 0, "nothing is reading the queue");
}
