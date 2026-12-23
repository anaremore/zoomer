//! Other vehicles going by. A few voices follow the nearest ones.

use super::dsp::{BLOCK, Bands, Noise, Ramp, Smooth, Svf, lerp, pan, smoothstep};

pub const VOICES: usize = 6;
/// Farther than this along the road there is nothing to hear.
pub const REACH: f32 = 70.0;

const SOUND_SPEED: f32 = 343.0;
/// The pitch of engines bends more than in life, because it sells the speed.
pub const EXAGGERATE: f32 = 1.8;

/// How much higher something sounds while it comes closer by so many m/s. 1 is as strong as in life.
pub fn doppler(approach: f32, strength: f32) -> f32 {
    (SOUND_SPEED / (SOUND_SPEED - strength * approach)).clamp(0.6, 1.7)
}

/// A nearby vehicle, relative to the player's car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    pub id: u32,
    /// 0 for a car, 1 for a truck.
    pub size: f32,
    pub dx: f32,
    /// Distance ahead, in meters.
    pub ds: f32,
    /// How fast the gap is shrinking, in m/s.
    pub closing: f32,
}

struct Voice {
    now: Option<Near>,
    wanted: bool,
    fade: Smooth,
    noise: Noise,
    air: Svf,
    low: Svf,
    phase: f32,
    pitch: Ramp,
    air_level: [Ramp; 2],
    hum_level: [Ramp; 2],
    push_level: Ramp,
}

pub struct Traffic {
    rate: f32,
    voices: [Voice; VOICES],
}

impl Traffic {
    pub fn new(rate: f32) -> Self {
        let ticks = rate / BLOCK as f32;
        Self {
            rate,
            voices: std::array::from_fn(|i| Voice {
                now: None,
                wanted: false,
                fade: Smooth::new(0.0, 0.03, ticks),
                noise: Noise::new(40 + i as u32),
                air: Svf::new(700.0, 0.7, rate),
                low: Svf::new(90.0, 0.7, rate),
                phase: 0.0,
                pitch: Ramp::default(),
                air_level: Default::default(),
                hum_level: Default::default(),
                push_level: Ramp::default(),
            }),
        }
    }

    /// Matches vehicles to voices. One already followed keeps its voice.
    pub fn follow(&mut self, near: &[Option<Near>; VOICES]) {
        for voice in &mut self.voices {
            voice.wanted = false;
        }
        let mut fresh = [None; VOICES];
        for (slot, vehicle) in fresh.iter_mut().zip(near) {
            let Some(v) = vehicle else { continue };
            let known = self.voices.iter_mut().find(|o| o.now.is_some_and(|n| n.id == v.id));
            if let Some(voice) = known {
                // Glide onto the reported position instead of jumping to it.
                let ds = voice.now.map_or(v.ds, |n| n.ds);
                let ds = if (ds - v.ds).abs() > 8.0 { v.ds } else { lerp(ds, v.ds, 0.35) };
                voice.now = Some(Near { ds, ..*v });
                voice.wanted = true;
            } else {
                *slot = Some(*v);
            }
        }
        for v in fresh.into_iter().flatten() {
            // Only a silent voice may move, so the change cannot be heard.
            if let Some(voice) = self.voices.iter_mut().find(|o| o.now.is_none()) {
                voice.now = Some(v);
                voice.wanted = true;
            }
        }
    }

    pub fn control(&mut self) {
        let dt = BLOCK as f32 / self.rate;
        for voice in &mut self.voices {
            let Some(v) = &mut voice.now else { continue };
            let fade = voice.fade.tick(if voice.wanted { 1.0 } else { 0.0 });
            v.ds -= v.closing * dt;
            let distance = (v.dx * v.dx + v.ds * v.ds + 1.0).sqrt();
            let doppler = doppler(v.closing * v.ds / distance, EXAGGERATE);

            let reach = lerp(3.4, 6.5, v.size);
            let ratio = distance / reach;
            let edge = 1.0 - smoothstep(REACH * 0.6, REACH, v.ds.abs());
            let near = fade * edge / (1.0 + ratio * ratio);
            let rush = smoothstep(4.0, 50.0, v.closing.abs()) * lerp(0.9, 1.5, v.size);
            let sides = pan(v.dx / distance * 0.9);
            for i in 0..2 {
                voice.air_level[i].aim(near * rush * sides[i]);
                voice.hum_level[i].aim(near * lerp(0.10, 0.20, v.size) * sides[i]);
            }
            voice.push_level.aim(near * near * rush);
            let behind = if v.ds < 0.0 { 1.0 - 0.25 * smoothstep(0.0, 8.0, -v.ds) } else { 1.0 };
            let color = lerp(760.0, 430.0, v.size) * doppler * doppler * behind;
            voice.air.set(color, 0.6, self.rate);
            voice.pitch.aim(lerp(104.0, 58.0, v.size) * doppler * (1.0 + (v.id % 7) as f32 * 0.02));
            if !voice.wanted && fade < 0.0003 {
                voice.now = None;
            }
        }
    }

    pub fn tick(&mut self) -> [f32; 2] {
        let mut out = [0.0; 2];
        for voice in &mut self.voices {
            if voice.now.is_none() {
                continue;
            }
            let n = voice.noise.tick();
            let Bands { low, band, .. } = voice.air.tick(n);
            let air = low * 1.3 + band * 0.4;
            let push = voice.low.tick(n).low * voice.push_level.tick() * 1.6;
            voice.phase += voice.pitch.tick() / self.rate;
            voice.phase -= voice.phase.floor();
            let (t, u) = (voice.phase, 1.0 - voice.phase);
            // A soft pulse with its average removed.
            let hum = 28.9 * t * t * u * u * u - 0.4817;
            for i in 0..2 {
                out[i] +=
                    air * voice.air_level[i].tick() * 0.85 + hum * voice.hum_level[i].tick() + push;
            }
        }
        out
    }
}
