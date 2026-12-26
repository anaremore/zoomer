//! To listen to and to measure. Nothing here is checked by itself.

use std::{fs::File, io::Write, path::PathBuf, time::{Duration, Instant}};

use super::*;
use crate::audio::wav;

const RATE: usize = 48_000;

struct Talker(opus::Encoder, Vec<f32>);

impl Talker {
    /// Says what is in the WAV that `ZOOMER_SAID` names, 48 kHz and one channel, or hums.
    fn new() -> Self {
        let said = std::env::var("ZOOMER_SAID").ok().and_then(|path| std::fs::read(path).ok());
        let sound = said.map_or_else(
            || (0..RATE * 2).map(|i| (i as f32 * 0.02).sin() * 0.2).collect(),
            |bytes| bytes[44..].chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect(),
        );
        Self(opus::Encoder::new(VOICE_RATE, Channels::Mono, opus::Application::Voip).unwrap(), sound)
    }

    fn say(&mut self, from: u8, number: usize) -> Packet {
        let frames = self.1.len() / VOICE_FRAME;
        let at = number % frames * VOICE_FRAME;
        let sound = self.0.encode_vec_float(&self.1[at..at + VOICE_FRAME], MAX_SPOKEN).unwrap();
        Packet::new(&Spoken { from, number: number as u16, last: false, sound: sound.into() })
    }
}

/// `cargo test -p zoomer voices_cost -- --ignored --nocapture`: how long a second of three talkers takes.
#[test]
#[ignore]
fn voices_cost() {
    let mut talker = Talker::new();
    let near = Place { right: 4.0, ahead: 60.0, moves: (0.0, -25.0), shut: 2.0, roof: 1.0, radio: true, secret: false, loud: false, crash: Some(0) };
    for (name, place, effects) in [
        ("everything at once", Some(near), VoiceEffects::Headphones),
        ("speakers", Some(near), VoiceEffects::Speakers),
        ("off", Some(near), VoiceEffects::Off),
        ("in the lobby", None, VoiceEffects::Headphones),
    ] {
        let mut voices = Voices::new(RATE as f32);
        let (mut best, mut slowest) = (f64::MAX, Duration::ZERO);
        for second in 0..8 {
            let mut spent = Duration::ZERO;
            for n in 0..50 {
                let packet = talker.say(0, second * 50 + n);
                (0..3).for_each(|from| voices.hear(Packet { from, ..packet }));
                let start = Instant::now();
                voices.follow(&std::array::from_fn(|i| Some(Speaker { id: i as u8, gain: 1.0, place })), effects);
                let mut sum = 0.0;
                for i in 0..VOICE_FRAME {
                    if i % BLOCK == 0 {
                        voices.control();
                    }
                    sum += voices.tick()[0];
                }
                let took = start.elapsed();
                (spent, slowest) = (spent + took, slowest.max(took));
                assert!(std::hint::black_box(sum).is_finite());
            }
            best = best.min(spent.as_secs_f64());
        }
        println!("{name}: {:.2} ms for a second of sound, at most {:.2} ms for 20 ms", best * 1000.0, slowest.as_secs_f64() * 1000.0);
    }
}

/// What it sounds like: `ZOOMER_WAVS=<folder> cargo test -p zoomer voices_takes -- --ignored`.
#[test]
#[ignore]
fn voices_takes() {
    let folder = PathBuf::from(std::env::var("ZOOMER_WAVS").expect("a folder"));
    let at = |right: f32, ahead: f32| Place { right, ahead, radio: true, ..Place::default() };
    let scenes: [(&str, usize, &dyn Fn(f32) -> Option<Place>); 11] = [
        // Two cars that meet at 30 m/s each.
        ("head-on", 6, &|t| Some(Place { moves: (0.0, -60.0), ..at(-4.0, 180.0 - 60.0 * t) })),
        // Somebody 10 m behind us, while the camera goes all the way round to the left.
        ("camera", 9, &|t| {
            let turn = (t / 8.0).min(1.0) * std::f32::consts::TAU;
            Some(at(-10.0 * turn.sin(), -10.0 * turn.cos()))
        }),
        ("far", 12, &|t| Some(Place { moves: (0.0, 15.0), ..at(3.0, 4.0 + 15.0 * t) })),
        ("nearby-only", 12, &|t| Some(Place { moves: (0.0, 20.0), radio: false, ..at(3.0, 4.0 + 20.0 * t) })),
        ("tunnel", 10, &|t| Some(Place { roof: smoothstep(2.0, 2.6, t) - smoothstep(6.5, 7.1, t), ..at(4.0, 6.0) })),
        // Both in closed cars, then in slow ones, then on bikes.
        ("closed", 9, &|t| Some(Place { shut: if t < 3.0 { 2.0 } else if t < 6.0 { 1.0 } else { 0.0 }, ..at(3.0, 5.0) })),
        // They drive, and then the results are up.
        ("results", 8, &|t| (t < 4.0).then(|| Place { roof: 1.0, ..at(9.0, -3.0) })),
        // Nine crashes in a row, of which only every eighth second counts.
        ("crash", 12, &|t| Some(Place { crash: Some(if t < 2.0 { 0 } else { (t - 1.0) as u32 }), ..at(3.0, 5.0) })),
        // A robber who drives by the police in Getaway, and another of the police.
        ("robber", 6, &|t| Some(Place { secret: true, moves: (0.0, -40.0), ..at(-4.0, 120.0 - 40.0 * t) })),
        ("police", 6, &|_| Some(at(3.0, 1500.0))),
        ("lobby", 21, &|_| None),
    ];
    for (name, seconds, place) in scenes {
        for effects in VoiceEffects::ALL {
            // The same words at the same time in each of them.
            let (mut talker, mut voices) = (Talker::new(), Voices::new(RATE as f32));
            let mut file = std::io::BufWriter::new(File::create(folder.join(format!("{name}-{}.wav", effects.name().to_lowercase()))).unwrap());
            file.write_all(&wav::header(RATE as u32, (seconds * RATE) as u32)).unwrap();
            for i in 0..seconds * RATE {
                if i % 800 == 0 {
                    let speaker = Speaker { id: 0, gain: 1.0, place: place(i as f32 / RATE as f32) };
                    voices.follow(&[Some(speaker), None, None, None, None], effects);
                }
                if i % VOICE_FRAME == 0 {
                    voices.hear(talker.say(0, i / VOICE_FRAME));
                }
                if i % BLOCK == 0 {
                    voices.control();
                }
                file.write_all(&wav::frame(voices.tick())).unwrap();
            }
        }
    }
}
