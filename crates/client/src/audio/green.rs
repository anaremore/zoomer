//! What goes on for longer at Putt Palace: balls that roll, whatever turns and slides, and the park around it.
//! `caddie.rs` says every frame how much of each there is. Nothing here runs on any other course.

use std::f32::consts::TAU;

use super::dsp::{BLOCK, Comb, Noise, Ramp, Sine, Smooth, Svf, finite, lerp, pan, smoothstep};

/// Our ball and those of the others.
pub const BALLS: usize = 1 + super::players::OTHERS;
/// No hole has more kinds of things that move.
pub const WORKS: usize = 2;

/// A ball on felt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rolling {
    /// In m/s. None in the air.
    pub speed: f32,
    /// In the tunnel, and round and round in a bowl, 0..1.
    pub hollow: f32,
    pub bowl: f32,
    /// Along the rim of the cup.
    pub rim: f32,
    pub pan: f32,
    pub gain: f32,
}

/// Something that moves by itself, 0..1 for each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Work {
    /// Heavy, along the ground.
    pub rumble: f32,
    /// A motor that turns it.
    pub hum: f32,
    /// Air that it moves, and how high that sounds, in Hz.
    pub whoosh: f32,
    pub color: f32,
    pub pan: f32,
    pub gain: f32,
}

/// Water that comes and goes, 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Water {
    /// How much of it there is to lap at the edges.
    pub lap: f32,
    /// How fast it runs off through the drain.
    pub drain: f32,
    pub pan: f32,
    pub gain: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Green {
    pub balls: [Rolling; BALLS],
    pub works: [Work; WORKS],
    pub water: Water,
    /// Guests who talk, and how glad they are.
    pub murmur: f32,
    pub cheer: f32,
    pub crickets: f32,
    /// How far on the left the sea is, -1..1. Everywhere else it is all around.
    pub sea: f32,
}

struct Roller {
    speed: Smooth,
    hollow: Smooth,
    bowl: Smooth,
    rim: Smooth,
    noise: Noise,
    low: Svf,
    grain: Svf,
    turn: f32,
    pipe: Comb,
    rings: [Svf; 3],
    edge: [Svf; 2],
    level: Ramp,
    pipe_level: Ramp,
    ring_level: Ramp,
    edge_level: Ramp,
    sides: [Ramp; 2],
    /// Worth running.
    on: bool,
}

struct Machine {
    noise: Noise,
    low: Svf,
    air: Svf,
    phase: f32,
    color: Smooth,
    smooth: [Smooth; 5],
    /// Rumble, hum and air, and then the two sides.
    levels: [Ramp; 5],
}

/// Somebody who talks, far enough away that nobody knows what about.
struct Talker {
    phase: f32,
    pitch: Smooth,
    level: Smooth,
    /// Of this syllable, and seconds until the next.
    now: (f32, f32),
    left: f32,
    mouth: [Svf; 2],
    vowel: f32,
    out: Ramp,
    voice: f32,
    sides: [f32; 2],
}

/// A bubble rings as it comes up, higher and higher.
#[derive(Default)]
struct Bubble {
    tone: Sine,
    freq: f32,
    level: f32,
    /// It begins softly.
    age: f32,
}

struct Pool {
    noise: Noise,
    lap: [Svf; 2],
    swell: [Smooth; 2],
    /// Seconds until the next little wave, on each side.
    left: [f32; 2],
    wave: [f32; 2],
    laps: [Ramp; 2],
    drain: Smooth,
    much: Smooth,
    bubbles: [Bubble; 5],
    next: usize,
    sides: [Ramp; 2],
    gain: [Smooth; 2],
}

struct Cricket {
    tone: Sine,
    freq: f32,
    /// Seconds into its chirp, and how long until the next one.
    age: f32,
    every: f32,
    sides: [f32; 2],
}

pub struct Greens {
    rate: f32,
    state: Green,
    balls: [Roller; BALLS],
    works: [Machine; WORKS],
    pool: Pool,
    talkers: [Talker; 6],
    crickets: [Cricket; 3],
    noise: Noise,
    murmur: Smooth,
    cheer: Smooth,
    song: Smooth,
    song_level: Ramp,
    sea: Smooth,
    crowd: [(Noise, Svf, Svf, Svf, f32); 2],
    crowd_level: Ramp,
    clap_fade: f32,
    /// Seconds left before it may stop running.
    awake: f32,
}

impl Greens {
    pub fn new(rate: f32) -> Self {
        let ticks = rate / BLOCK as f32;
        let mut dice = Noise::new(909);
        Self {
            rate,
            state: Green::default(),
            balls: std::array::from_fn(|i| Roller {
                speed: Smooth::new(0.0, 0.035, ticks),
                hollow: Smooth::new(0.0, 0.05, ticks),
                bowl: Smooth::new(0.0, 0.12, ticks),
                rim: Smooth::new(0.0, 0.012, ticks),
                noise: Noise::new(310 + i as u32),
                low: Svf::new(200.0, 0.7, rate),
                grain: Svf::new(800.0, 0.8, rate),
                turn: 0.0,
                // A pipe 1.3 m across and open at both ends.
                pipe: Comb::new(1.0 / 104.0, 0.80, 900.0, rate),
                rings: [Svf::new(318.0, 9.0, rate), Svf::new(547.0, 11.0, rate), Svf::new(871.0, 12.0, rate)],
                edge: [Svf::new(640.0, 7.0, rate), Svf::new(1290.0, 9.0, rate)],
                level: Ramp::default(),
                pipe_level: Ramp::default(),
                ring_level: Ramp::default(),
                edge_level: Ramp::default(),
                sides: Default::default(),
                on: false,
            }),
            works: std::array::from_fn(|i| Machine {
                noise: Noise::new(330 + i as u32),
                low: Svf::new(130.0, 0.8, rate),
                air: Svf::new(400.0, 1.1, rate),
                phase: 0.0,
                color: Smooth::new(400.0, 0.05, ticks),
                smooth: std::array::from_fn(|_| Smooth::new(0.0, 0.05, ticks)),
                levels: Default::default(),
            }),
            pool: Pool {
                noise: Noise::new(345),
                lap: std::array::from_fn(|_| Svf::new(600.0, 0.8, rate)),
                swell: std::array::from_fn(|_| Smooth::new(0.0, 0.16, ticks)),
                left: [0.0, 0.6],
                wave: [0.0; 2],
                laps: Default::default(),
                drain: Smooth::new(0.0, 0.25, ticks),
                much: Smooth::new(0.0, 0.25, ticks),
                bubbles: Default::default(),
                next: 0,
                sides: Default::default(),
                gain: std::array::from_fn(|_| Smooth::new(0.0, 0.05, ticks)),
            },
            talkers: std::array::from_fn(|i| {
                let voice = [104.0, 196.0, 122.0, 228.0, 141.0, 251.0][i];
                Talker {
                    phase: 0.0,
                    pitch: Smooth::new(voice, 0.06, ticks),
                    level: Smooth::new(0.0, 0.030, ticks),
                    now: (0.0, 1.0),
                    left: i as f32 * 0.37,
                    mouth: std::array::from_fn(|_| Svf::new(500.0, 4.0, rate)),
                    vowel: 0.5,
                    out: Ramp::default(),
                    voice,
                    sides: pan([-0.65, 0.5, 0.15, -0.35, 0.75, -0.1][i]),
                }
            }),
            crickets: std::array::from_fn(|i| Cricket {
                tone: Sine::default(),
                freq: [3920.0, 4310.0, 4640.0][i],
                age: dice.range(0.0, 0.6),
                every: 0.7,
                sides: pan([-0.7, 0.8, 0.2][i]),
            }),
            noise: Noise::new(350),
            murmur: Smooth::new(0.0, 0.5, ticks),
            cheer: Smooth::new(0.0, 0.09, ticks),
            song: Smooth::new(0.0, 1.5, ticks),
            song_level: Ramp::default(),
            sea: Smooth::new(0.0, 0.4, ticks),
            crowd: std::array::from_fn(|i| {
                (Noise::new(360 + i as u32), Svf::new(860.0, 1.4, rate), Svf::new(2100.0, 1.3, rate), Svf::new(1350.0, 1.5, rate), 0.0)
            }),
            crowd_level: Ramp::default(),
            clap_fade: (-1.0 / (0.0045 * rate)).exp(),
            awake: 0.0,
        }
    }

    pub fn follow(&mut self, green: &Green) {
        // Some of it came over the network.
        let ok = |x: f32| finite(x).clamp(0.0, 1.0);
        let side = |x: f32| finite(x).clamp(-1.0, 1.0);
        self.state = Green {
            balls: green.balls.map(|b| Rolling {
                speed: finite(b.speed).clamp(0.0, 40.0), hollow: ok(b.hollow), bowl: ok(b.bowl), rim: ok(b.rim), pan: side(b.pan), gain: ok(b.gain),
            }),
            works: green.works.map(|w| Work {
                rumble: ok(w.rumble), hum: ok(w.hum), whoosh: ok(w.whoosh), color: finite(w.color).clamp(60.0, 4000.0), pan: side(w.pan), gain: ok(w.gain),
            }),
            water: Water { lap: ok(green.water.lap), drain: ok(green.water.drain), pan: side(green.water.pan), gain: ok(green.water.gain) },
            murmur: ok(green.murmur),
            cheer: ok(green.cheer),
            crickets: ok(green.crickets),
            sea: side(green.sea),
        };
        if *green != Green::default() {
            self.awake = 10.0;
        }
    }

    /// How loud the sea is on each side.
    pub fn sea(&self) -> [f32; 2] {
        [1.0 + 0.5 * self.sea.value, 1.0 - 0.6 * self.sea.value]
    }

    pub fn control(&mut self) {
        if self.awake <= 0.0 {
            return;
        }
        let dt = BLOCK as f32 / self.rate;
        self.awake -= dt;
        let s = self.state;
        self.sea.tick(s.sea);

        for (b, now) in self.balls.iter_mut().zip(&s.balls) {
            let speed = b.speed.tick(now.speed);
            let (hollow, bowl) = (b.hollow.tick(now.hollow), b.bowl.tick(now.bowl));
            // Never loud. It grows quickly at first, so that a ball that dies just before the cup is heard to do so.
            let much = smoothstep(0.05, 1.2, speed) * (0.28 + 0.72 * smoothstep(0.5, 16.0, speed));
            b.on = much > 0.0005 || b.on && b.level_left() > 1e-5;
            b.level.aim(much * lerp(0.31, 0.20, hollow));
            b.pipe_level.aim(much.sqrt() * hollow * 0.115);
            b.ring_level.aim(much.sqrt() * bowl * 0.42);
            b.edge_level.aim(much.sqrt() * b.rim.tick(now.rim) * 0.95);
            b.low.set(150.0 + 17.0 * speed, 0.7, self.rate);
            b.grain.set(560.0 + 62.0 * speed, 0.8, self.rate);
            let sides = pan(now.pan);
            for (ramp, side) in b.sides.iter_mut().zip(sides) {
                ramp.aim(side * now.gain * std::f32::consts::SQRT_2);
            }
            // Once round for five meters.
            b.turn = (b.turn + speed / (TAU * sim::BALL_RADIUS) * dt).fract();
        }

        for (m, now) in self.works.iter_mut().zip(&s.works) {
            let color = m.color.tick(if now.color > 60.0 { now.color } else { 400.0 });
            m.air.set(color, 1.1, self.rate);
            let sides = pan(now.pan);
            let wanted = [now.rumble * 0.60, now.hum * 0.075, now.whoosh * 0.42, sides[0] * now.gain, sides[1] * now.gain];
            for ((ramp, smooth), wanted) in m.levels.iter_mut().zip(&mut m.smooth).zip(wanted) {
                ramp.aim(smooth.tick(wanted));
            }
        }

        let p = &mut self.pool;
        let (lap, drain) = (p.much.tick(s.water.lap), p.drain.tick(s.water.drain));
        for (k, side) in pan(s.water.pan).into_iter().enumerate() {
            p.left[k] -= dt;
            if p.left[k] <= 0.0 {
                // One little wave, and the next one is another.
                p.left[k] = self.noise.range(0.45, 1.15);
                p.wave[k] = self.noise.range(0.35, 1.0);
            }
            p.wave[k] *= 1.0 - dt / 0.22;
            let swell = p.swell[k].tick(p.wave[k]);
            p.laps[k].aim((lap * (0.10 + swell) + drain * 0.10) * 0.24);
            p.lap[k].set(430.0 + 750.0 * swell + 260.0 * drain, 0.8, self.rate);
            p.sides[k].aim(p.gain[k].tick(side * s.water.gain) * std::f32::consts::SQRT_2);
        }
        // Some for the waves, and a throat full of them for the drain.
        if self.noise.range(0.0, 1.0) < (lap * 1.2 + drain * 17.0) * dt {
            let deep = self.noise.range(0.0, 1.0) < drain * 1.5;
            let freq = if deep { self.noise.range(170.0, 390.0) } else { self.noise.range(520.0, 1050.0) };
            let level = self.noise.range(0.4, 1.0) * if deep { 0.060 * drain.sqrt() } else { 0.026 * lap };
            p.bubbles[p.next] = Bubble { tone: Sine::default(), freq, level, age: 0.0 };
            p.next = (p.next + 1) % p.bubbles.len();
        }

        let (murmur, cheer) = (self.murmur.tick(s.murmur), self.cheer.tick(s.cheer));
        for t in &mut self.talkers {
            t.left -= dt;
            if t.left <= 0.0 {
                // A syllable, or a pause to listen. Nobody who cheers listens.
                let talks = self.noise.range(0.0, 1.0) < 0.72 + 0.28 * cheer;
                t.left = self.noise.range(0.09, 0.24) * if talks { 1.0 + 2.0 * cheer } else { 3.0 };
                t.now = (if talks { self.noise.range(0.35, 1.0) } else { 0.0 }, self.noise.range(0.88, 1.24));
                t.vowel = self.noise.range(0.0, 1.0);
            }
            let up = 1.0 + 1.1 * cheer;
            t.pitch.tick(t.voice * t.now.1 * up);
            let level = t.level.tick(t.now.0);
            t.out.aim(level * (murmur * 0.048 + cheer * 0.085));
            t.mouth[0].set(lerp(330.0, 720.0, t.vowel) * (1.0 + 0.35 * cheer), 4.0, self.rate);
            t.mouth[1].set(lerp(1750.0, 980.0, t.vowel), 5.0, self.rate);
        }
        self.crowd_level.aim(cheer);
        self.song_level.aim(self.song.tick(s.crickets) * 0.0130);
        for c in &mut self.crickets {
            if c.age > c.every {
                c.age = 0.0;
                // One of them stops to think now and then.
                c.every = self.noise.range(0.52, 0.86) * if self.noise.range(0.0, 1.0) < 0.12 { 3.5 } else { 1.0 };
            }
        }
    }

    pub fn tick(&mut self) -> [f32; 2] {
        let mut out = [0.0; 2];
        if self.awake <= 0.0 {
            return out;
        }
        for b in self.balls.iter_mut().filter(|b| b.on) {
            let n = b.noise.tick();
            let low = b.low.tick(n).low;
            let felt = low * 1.25 + b.grain.tick(n).band * 0.30;
            let (level, pipe, ring, rim) = (b.level.tick(), b.pipe_level.tick(), b.ring_level.tick(), b.edge_level.tick());
            // It isn't quite round.
            let round = 0.86 + 0.14 * (b.turn * TAU).sin();
            let hollow = if pipe > 1e-6 { b.pipe.tick(low * 2.2) } else { 0.0 };
            let ringing = if ring > 1e-6 { b.rings.iter_mut().map(|r| r.tick(n).band).sum::<f32>() } else { 0.0 };
            let edge = if rim > 1e-6 { b.edge.iter_mut().map(|r| r.tick(n).band).sum::<f32>() } else { 0.0 };
            let sound = (felt * level + hollow * pipe + ringing * ring + edge * rim) * round;
            for (out, side) in out.iter_mut().zip(&mut b.sides) {
                *out += sound * side.tick();
            }
        }
        for m in &mut self.works {
            let [rumble, hum, air, left, right] = m.levels.each_mut().map(Ramp::tick);
            if left + right < 1e-6 {
                continue;
            }
            let n = m.noise.tick();
            m.phase = (m.phase + 73.4 / self.rate).fract();
            let (t, u) = (m.phase, 1.0 - m.phase);
            // The same soft pulse as an engine far away.
            let motor = 28.9 * t * t * u * u * u - 0.4817;
            let sound = m.low.tick(n).low * rumble + motor * hum + m.air.tick(n).band * air;
            out[0] += sound * left;
            out[1] += sound * right;
        }
        let p = &mut self.pool;
        let near = p.sides.each_mut().map(Ramp::tick);
        if near[0] + near[1] > 1e-6 {
            let mut plop = 0.0;
            for b in p.bubbles.iter_mut().filter(|b| b.level > 1e-6) {
                b.age += 1.0 / self.rate;
                plop += b.tone.tick(b.freq, self.rate) * b.level * (b.age / 0.006).min(1.0);
                b.freq *= 1.0 + 7.0 / self.rate;
                b.level *= 1.0 - 1.0 / (0.045 * self.rate);
            }
            for k in 0..2 {
                let n = p.noise.tick();
                out[k] += (p.lap[k].tick(n).band * p.laps[k].tick() + plop) * near[k];
            }
        }
        for t in &mut self.talkers {
            let level = t.out.tick();
            t.phase = (t.phase + t.pitch.value / self.rate).fract();
            let (a, b) = (t.phase, 1.0 - t.phase);
            let throat = 28.9 * a * a * b * b * b - 0.4817;
            let voice = t.mouth[0].tick(throat).band + t.mouth[1].tick(throat).band * 0.5;
            out[0] += voice * level * t.sides[0] * 2.0;
            out[1] += voice * level * t.sides[1] * 2.0;
        }
        let cheer = self.crowd_level.tick();
        if cheer > 1e-4 {
            for (out, (noise, low, high, hands, clap)) in out.iter_mut().zip(&mut self.crowd) {
                let n = noise.tick();
                *clap *= self.clap_fade;
                // Some dozens a second, and more the gladder they are.
                if self.noise.tick() > 1.0 - 0.0026 * cheer {
                    *clap = 0.55 + 0.45 * self.noise.tick().abs();
                }
                let roar = low.tick(n).band * 0.060 + high.tick(n).band * 0.030;
                *out += roar * cheer * cheer + hands.tick(n * *clap).band * 0.42 * cheer.sqrt();
            }
        }
        let song = self.song_level.tick();
        if song > 1e-6 {
            for c in &mut self.crickets {
                c.age += 1.0 / self.rate;
                let tone = c.tone.tick(c.freq, self.rate);
                // Four strokes to a chirp.
                const STROKE: f32 = 0.030;
                if c.age < 4.0 * STROKE {
                    let k = (c.age / STROKE).fract();
                    let bow = (k * std::f32::consts::PI).sin().powi(2) * song;
                    out[0] += tone * bow * c.sides[0];
                    out[1] += tone * bow * c.sides[1];
                }
            }
        }
        out
    }
}

impl Roller {
    /// Whether there is still something to fade out.
    fn level_left(&self) -> f32 {
        self.level.now() + self.pipe_level.now() + self.ring_level.now() + self.edge_level.now()
    }
}
