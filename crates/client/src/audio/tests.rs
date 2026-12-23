//! Renders the synths without a sound device and measures what comes out.
//! Set `ZOOMER_WAVS=<folder>` to keep the renders for listening.

use std::path::PathBuf;

use sim::CarKind;

use super::{
    dsp::{BLOCK, CEILING, Limiter},
    engine::Engine,
    mixer::{Command, Drive, Mixer, State, Volumes},
    music::{Folder, Jukebox},
    players::Other,
    shots::{self, Shot},
    wav,
};

pub(super) const RATE: f32 = 48_000.0;
/// Frames between updates from the game, at 60 per second.
pub(super) const FRAME: usize = 800;

pub(super) type Take = Vec<[f32; 2]>;

pub(super) struct Report {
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

pub(super) fn show(name: &str, take: &Take) -> Report {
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

pub(super) fn full() -> Volumes {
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

/// Level over a stretch of time, in seconds.
fn level(take: &Take, from: f32, to: f32) -> f32 {
    let part = &take[(from * RATE) as usize..(to * RATE) as usize];
    (part.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum::<f32>() / part.len() as f32).sqrt()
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
    // The putting course borrows from the beach until it has tracks of its own.
    write_track(root.join("beach/four.wav"), 220.0, 44_100, 3.0);
    jukebox.switch_to(Folder::Putt);
    play(&mut jukebox, 1.0);
    assert_eq!(jukebox.playing().1, Some(root.join("beach/four.wav").as_path()));
    jukebox.switch_to(Folder::City);
    write_track(root.join("putt/five.wav"), 330.0, 44_100, 3.0);
    jukebox.switch_to(Folder::Putt);
    assert_eq!(jukebox.playing().1, Some(root.join("putt/five.wav").as_path()));
    play(&mut jukebox, 2.5);
    jukebox.switch_to(Folder::PuttEvening);
    assert_eq!(jukebox.playing().0, 1, "without evening tracks nothing changes");
    jukebox.switch_to(Folder::City);
    write_track(root.join("putt-evening/six.wav"), 220.0, 44_100, 3.0);
    jukebox.switch_to(Folder::PuttEvening);
    assert_eq!(jukebox.playing().1, Some(root.join("putt-evening/six.wav").as_path()));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn other_players_join_and_leave_cleanly() {
    // People and cars coming and going, with bad numbers off the network.
    let busy = listen(5.0, |t| {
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
