//! Other players' cars: a real engine each, plus horn and siren, placed where
//! they are on the road.

use sim::CarKind;

use super::{
    dsp::{BLOCK, Ramp, Smooth, Svf, finite, lerp, pan, smoothstep},
    engine::Engine,
    horn::{Horns, Siren},
    mixer::Drive,
    traffic::{EXAGGERATE, doppler},
};

pub const OTHERS: usize = protocol::MAX_PLAYERS - 1;

/// Another player, relative to this one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Other {
    pub id: u8,
    pub car: CarKind,
    /// A horn from the shop, see `horn::pick`.
    pub bought: u8,
    pub speed: f32,
    pub boosting: bool,
    pub crashed: bool,
    pub horn: bool,
    pub siren: bool,
    /// Meters to the right and ahead, and how fast those grow.
    pub dx: f32,
    pub ds: f32,
    pub moves: (f32, f32),
}

struct Voice {
    now: Option<Other>,
    wanted: bool,
    fade: Smooth,
    speed: Smooth,
    /// Their pedal has to be guessed from how the speed changes.
    accel: Smooth,
    bend: Smooth,
    engine: Engine,
    horn: Horns,
    siren: Siren,
    /// Distance takes the top off a sound.
    far: [Svf; 2],
    engine_gain: [Ramp; 2],
    horn_gain: [Ramp; 2],
    siren_gain: [Ramp; 2],
    /// Close enough for the engine to be worth running.
    near: bool,
}

pub struct Players {
    rate: f32,
    voices: [Voice; OTHERS],
}

/// Their engines, then their horns and sirens.
pub struct Heard {
    pub engines: [f32; 2],
    pub signals: [f32; 2],
}

impl Players {
    pub fn new(rate: f32) -> Self {
        let ticks = rate / BLOCK as f32;
        Self {
            rate,
            voices: std::array::from_fn(|_| Voice {
                now: None,
                wanted: false,
                fade: Smooth::new(0.0, 0.09, ticks),
                speed: Smooth::new(0.0, 0.05, ticks),
                accel: Smooth::new(0.0, 0.2, ticks),
                bend: Smooth::new(1.0, 0.05, ticks),
                engine: Engine::new(rate),
                horn: Horns::new(rate),
                siren: Siren::new(rate),
                far: std::array::from_fn(|_| Svf::new(4000.0, 0.7, rate)),
                engine_gain: Default::default(),
                horn_gain: Default::default(),
                siren_gain: Default::default(),
                near: false,
            }),
        }
    }

    /// Matches players to voices, as `Traffic::follow` does.
    pub fn follow(&mut self, others: &[Option<Other>; OTHERS]) {
        for voice in &mut self.voices {
            voice.wanted = false;
        }
        for other in others.iter().flatten() {
            // These numbers came over the network.
            let o = Other {
                speed: finite(other.speed).clamp(0.0, 150.0),
                dx: finite(other.dx).clamp(-20_000.0, 20_000.0),
                ds: finite(other.ds).clamp(-20_000.0, 20_000.0),
                moves: (finite(other.moves.0).clamp(-150.0, 150.0), finite(other.moves.1).clamp(-150.0, 150.0)),
                ..*other
            };
            if let Some(voice) =
                self.voices.iter_mut().find(|v| v.now.is_some_and(|n| n.id == o.id))
            {
                let glide = |was: f32, is: f32| if (was - is).abs() > 8.0 { is } else { lerp(was, is, 0.35) };
                let (dx, ds) = voice.now.map_or((o.dx, o.ds), |n| (glide(n.dx, o.dx), glide(n.ds, o.ds)));
                voice.now = Some(Other { dx, ds, ..o });
                voice.wanted = true;
            } else if let Some(voice) = self.voices.iter_mut().find(|v| v.now.is_none()) {
                voice.now = Some(o);
                voice.wanted = true;
                voice.speed.value = o.speed;
                voice.accel.value = 0.0;
            }
        }
    }

    pub fn control(&mut self) {
        let dt = BLOCK as f32 / self.rate;
        for voice in &mut self.voices {
            let Some(o) = &mut voice.now else { continue };
            let fade = voice.fade.tick(f32::from(voice.wanted));
            (o.dx, o.ds) = (o.dx + o.moves.0 * dt, o.ds + o.moves.1 * dt);
            let distance = (o.dx * o.dx + o.ds * o.ds + 1.0).sqrt();
            let bend = voice.bend.tick(doppler(-(o.dx * o.moves.0 + o.ds * o.moves.1) / distance, EXAGGERATE));

            let before = voice.speed.value;
            if (o.speed - before).abs() > 15.0 {
                voice.speed.value = o.speed;
            }
            let speed = voice.speed.tick(o.speed);
            let change = if (o.speed - before).abs() > 15.0 { 0.0 } else { (speed - before) / dt };
            let accel = voice.accel.tick(change);

            let reach = |scale: f32, power: i32, limit: f32| {
                (1.0 / (1.0 + (distance / scale).powi(power)))
                    * (1.0 - smoothstep(limit * 0.6, limit, distance))
                    * fade
            };
            let sides = pan(o.dx / distance * 0.9);
            let engine = reach(11.0, 2, 180.0);
            let horn = reach(28.0, 1, 450.0);
            let siren = reach(34.0, 1, 600.0);
            for (i, side) in sides.into_iter().enumerate() {
                voice.engine_gain[i].aim(engine * side * 0.85);
                voice.horn_gain[i].aim(horn * side);
                voice.siren_gain[i].aim(siren * side * 1.25);
                voice.far[i].set(700.0 + 6500.0 / (1.0 + distance / 45.0), 0.6, self.rate);
            }
            let near = engine > 0.0;
            if near || voice.near {
                voice.engine.bend = bend;
                voice.engine.control(&Drive {
                    car: o.car,
                    speed,
                    throttle: if o.boosting { 1.0 } else { smoothstep(-4.0, 1.0, accel) },
                    brake: f32::from(accel < -8.0),
                    boosting: o.boosting,
                    crashed: o.crashed,
                    ..Drive::default()
                });
            }
            voice.near = near;
            let yelp = o.siren && o.horn;
            voice.horn.control((o.car, o.bought), o.horn && !yelp, bend);
            voice.siren.control(o.siren, yelp, bend);
            if !voice.wanted && fade < 0.0003 {
                voice.now = None;
                voice.near = false;
            }
        }
    }

    pub fn tick(&mut self) -> Heard {
        let mut heard = Heard { engines: [0.0; 2], signals: [0.0; 2] };
        for voice in &mut self.voices {
            if voice.now.is_none() {
                continue;
            }
            let engine = if voice.near {
                let [l, r] = voice.engine.tick();
                (l + r) * 0.5
            } else {
                0.0
            };
            let horn = voice.horn.tick();
            let siren = voice.siren.tick();
            for i in 0..2 {
                heard.engines[i] += engine * voice.engine_gain[i].tick();
                let signal = horn * voice.horn_gain[i].tick() + siren * voice.siren_gain[i].tick();
                heard.signals[i] += voice.far[i].tick(signal).low;
            }
        }
        heard
    }
}
