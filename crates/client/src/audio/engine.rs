//! The player's engine: an invented gearbox, and a six-cylinder synth.

use super::{
    Drive,
    dsp::{BLOCK, Bands, Comb, DcBlock, Noise, Ramp, Sine, Smooth, Svf, lerp, smoothstep},
};

const IDLE: f32 = 950.0;
const REDLINE: f32 = 7800.0;
/// Speed of each gear at the redline, in m/s. Flat out without boost is about
/// 67 m/s, which leaves top gear relaxed until the boost pulls it up.
const GEARS: [f32; 6] = [17.0, 28.0, 40.0, 53.0, 66.0, 98.0];

/// The rules have no gears, so this makes them up from speed and pedals.
pub struct Gearbox {
    pub gear: usize,
    pub rpm: f32,
    /// How fast rpm is changing. The needle swings like a spring, which gives
    /// the driveline a little wobble after each shift.
    swing: f32,
    /// Seconds left with the drive cut for a shift.
    cut: f32,
    hold: f32,
    pedal: Smooth,
    last_speed: f32,
    boosting: bool,
}

impl Gearbox {
    pub fn new(ticks: f32) -> Self {
        Self {
            gear: 0,
            rpm: IDLE,
            swing: 0.0,
            cut: 0.0,
            hold: 0.0,
            pedal: Smooth::new(0.0, 0.25, ticks),
            last_speed: 0.0,
            boosting: false,
        }
    }

    pub fn shifting(&self) -> bool {
        self.cut > 0.0
    }

    fn shift(&mut self, gear: usize, cut: f32) {
        self.gear = gear;
        self.cut = cut;
        self.hold = 0.35;
    }

    pub fn step(&mut self, d: &Drive, dt: f32) {
        let pedal = self.pedal.tick(d.throttle);
        self.cut = (self.cut - dt).max(0.0);
        self.hold = (self.hold - dt).max(0.0);
        let at = |gear: usize| d.speed / GEARS[gear] * REDLINE;

        let target = if d.neutral {
            self.gear = 0;
            IDLE + d.throttle * 4600.0
        } else {
            let last = GEARS.len() - 1;
            if (d.speed - self.last_speed).abs() > 12.0 {
                // Put back on the road at speed: be in a sensible gear already.
                self.gear = (0..last).find(|&g| at(g) < 5800.0).unwrap_or(last);
                self.hold = 0.35;
            } else if self.hold <= 0.0 {
                let up = lerp(5600.0, 7250.0, pedal);
                let down = if d.brake > 0.2 { 3400.0 } else { lerp(2200.0, 3600.0, pedal) };
                let kick = d.boosting && !self.boosting;
                if self.gear < last && at(self.gear) > up {
                    self.shift(self.gear + 1, 0.11);
                } else if self.gear > 0
                    && ((at(self.gear) < down && at(self.gear - 1) < 6600.0)
                        || (kick && at(self.gear - 1) < 6700.0))
                {
                    self.shift(self.gear - 1, 0.07);
                }
            }
            // The clutch slips while pulling away.
            let slip = lerp(IDLE, 3600.0, pedal) * (1.0 - smoothstep(4.0, 11.0, d.speed));
            let spin = at(self.gear);
            (spin * spin + slip * slip).sqrt().max(IDLE)
        };
        self.last_speed = d.speed;
        self.boosting = d.boosting;

        let omega = if d.neutral { 14.0 } else { 46.0 };
        let pull = (target.min(REDLINE + 150.0) - self.rpm) * omega * omega;
        self.swing += (pull - self.swing * 2.0 * 0.6 * omega) * dt;
        self.swing = self.swing.clamp(-32_000.0, 32_000.0);
        self.rpm = (self.rpm + self.swing * dt).clamp(IDLE * 0.8, REDLINE + 300.0);
    }
}

const CYLINDERS: usize = 6;
/// Small differences between cylinders are what keep it from sounding like an
/// organ. Timing is a fraction of the whole four-stroke cycle.
const STRENGTH: [f32; CYLINDERS] = [1.0, 0.82, 1.12, 0.9, 1.07, 0.76];
const TIMING: [f32; CYLINDERS] = [0.0, 0.007, -0.005, 0.008, -0.007, 0.004];

pub struct Engine {
    rate: f32,
    pub gearbox: Gearbox,
    phase: f32,
    before: [f32; CYLINDERS],
    jitter: [f32; CYLINDERS],
    noise: Noise,
    rpm: Ramp,
    load: Smooth,
    load_now: f32,
    load_ramp: Ramp,
    effort: Smooth,
    last_speed: f32,
    alive: Smooth,
    level: Ramp,
    width: Ramp,
    pipes: [Comb; 2],
    tone: [Svf; 2],
    body: [Svf; 2],
    block: [DcBlock; 2],
    held: [f32; 2],
    intake: Svf,
    /// How long the exhaust keeps popping, 0..1.
    crackle: f32,
    pop: f32,
    pop_level: Smooth,
    pop_band: Svf,
    pop_fade: f32,
    spool: f32,
    spool_ramp: Ramp,
    whistle: [Sine; 2],
    rush: Svf,
    vent: f32,
    vent_level: Smooth,
    vent_band: Svf,
    vent_fade: f32,
    flutter: Sine,
    was_boosting: bool,
    whine: Sine,
    whine_freq: Ramp,
}

impl Engine {
    pub fn new(rate: f32) -> Self {
        let ticks = rate / BLOCK as f32;
        Self {
            rate,
            gearbox: Gearbox::new(ticks),
            phase: 0.0,
            before: [0.0; CYLINDERS],
            jitter: [1.0; CYLINDERS],
            noise: Noise::new(11),
            rpm: Ramp::default(),
            load: Smooth::new(0.0, 0.03, ticks),
            load_now: 0.0,
            load_ramp: Ramp::default(),
            effort: Smooth::new(0.0, 0.15, ticks),
            last_speed: 0.0,
            alive: Smooth::new(1.0, 0.06, ticks),
            level: Ramp::default(),
            width: Ramp::default(),
            pipes: [
                Comb::new(0.0031, -0.42, 2400.0, rate),
                Comb::new(0.0042, -0.45, 1900.0, rate),
            ],
            tone: [Svf::new(1000.0, 0.7, rate), Svf::new(1000.0, 0.7, rate)],
            body: [Svf::new(115.0, 1.1, rate), Svf::new(420.0, 1.4, rate)],
            block: [DcBlock::new(28.0, rate), DcBlock::new(28.0, rate)],
            held: [0.0; 2],
            intake: Svf::new(900.0, 0.8, rate),
            crackle: 0.0,
            pop: 0.0,
            pop_level: Smooth::new(0.0, 0.0006, rate),
            pop_band: Svf::new(620.0, 0.8, rate),
            pop_fade: (-1.0 / (0.011 * rate)).exp(),
            spool: 0.0,
            spool_ramp: Ramp::default(),
            whistle: Default::default(),
            rush: Svf::new(900.0, 0.9, rate),
            vent: 0.0,
            vent_level: Smooth::new(0.0, 0.005, rate),
            vent_band: Svf::new(2300.0, 0.9, rate),
            vent_fade: (-1.0 / (0.16 * rate)).exp(),
            flutter: Sine::default(),
            was_boosting: false,
            whine: Sine::default(),
            whine_freq: Ramp::default(),
        }
    }

    /// Once per block.
    pub fn control(&mut self, d: &Drive) {
        let dt = BLOCK as f32 / self.rate;
        self.gearbox.step(d, dt);
        let rpm = self.gearbox.rpm;
        let revs = ((rpm - IDLE) / (REDLINE - IDLE)).clamp(0.0, 1.0);

        // Holding top speed takes less out of the engine than pulling hard.
        let change = d.speed - self.last_speed;
        self.last_speed = d.speed;
        let accel = if change.abs() > 5.0 { 0.0 } else { change / dt };
        let effort = self.effort.tick(accel.clamp(-60.0, 200.0));
        let push = if d.boosting { 1.0 } else { smoothstep(-1.0, 9.0, effort) };
        let mut wanted = d.throttle * lerp(0.5, 1.0, push);
        if d.neutral {
            wanted = d.throttle * 0.5;
        }
        if self.gearbox.shifting() {
            wanted *= 0.12;
        }
        let before = self.load_now;
        self.load_now = self.load.tick(wanted);
        self.load_ramp.aim(self.load_now);

        // Fuel left over when the throttle snaps shut pops in the exhaust.
        if before > 0.4 && self.load_now <= 0.4 && rpm > 3800.0 {
            self.crackle = if self.gearbox.shifting() { 0.35 } else { 1.0 };
        }
        self.crackle = if self.load_now > 0.55 { 0.0 } else { (self.crackle - dt * 0.9).max(0.0) };

        let alive = self.alive.tick(if d.crashed { 0.0 } else { 1.0 });
        self.rpm.aim(rpm);
        self.width.aim(lerp(0.32, 0.105, self.load_now));
        self.level.aim(
            lerp(0.3, 1.0, self.load_now) * lerp(0.55, 1.0, revs) * alive,
        );
        let cutoff = 420.0 + 900.0 * revs + 3800.0 * self.load_now * lerp(0.25, 1.0, revs);
        for tone in &mut self.tone {
            tone.set(cutoff, 0.75, self.rate);
        }
        self.intake.set(500.0 + 1500.0 * revs, 0.8, self.rate);

        let boost = if d.boosting { 1.0 } else { 0.0 };
        let seconds = if d.boosting { 0.3 } else { 0.12 };
        self.spool += (boost - self.spool) * (dt / seconds).min(1.0);
        self.spool_ramp.aim(self.spool);
        self.rush.set(500.0 + 1700.0 * self.spool, 0.8, self.rate);
        if self.was_boosting && !d.boosting && self.spool > 0.3 {
            self.vent = self.spool;
        }
        self.was_boosting = d.boosting;
        self.whine_freq.aim(60.0 + d.speed * 21.0);
    }

    pub fn tick(&mut self) -> [f32; 2] {
        let rpm = self.rpm.tick();
        let load = self.load_ramp.tick();
        let width = self.width.tick().max(0.1);
        let level = self.level.tick();
        let hiss = self.noise.tick();

        // One cycle is two turns of the crank, and every cylinder fires once.
        self.phase += rpm / 120.0 / self.rate;
        self.phase -= self.phase.floor();
        let mut banks = [0.0; 2];
        let mut fired = false;
        for i in 0..CYLINDERS {
            let x = self.phase - i as f32 / CYLINDERS as f32 + TIMING[i] + 1.0;
            let x = x - x.floor();
            if x < self.before[i] {
                // Its pulse is over, so the strength can change unheard.
                self.jitter[i] = 1.0 + self.noise.tick() * 0.09;
                fired = true;
            }
            self.before[i] = x;
            let t = x / width;
            if t < 1.0 {
                // Starts and ends with no corner, so there is nothing to buzz.
                let u = 1.0 - t;
                banks[i % 2] += 28.9 * t * t * u * u * u * STRENGTH[i] * self.jitter[i];
            }
        }

        if fired && self.crackle > 0.0 && self.noise.range(0.0, 1.0) < 0.30 * self.crackle {
            self.pop = self.noise.range(0.35, 1.0) * lerp(0.5, 1.0, self.crackle);
        }
        self.pop *= self.pop_fade;
        let pop = self.pop_level.tick(self.pop);
        let bang = self.pop_band.tick(hiss).band * pop * 3.4;

        let pulse = banks[0] + banks[1];
        let breath = self.intake.tick(hiss).band * pulse * (0.05 + 0.13 * load);
        let mut out = [0.0; 2];
        let drive = 0.8 + 0.9 * load;
        for side in 0..2 {
            let raw = self.block[side].tick(banks[side] + banks[1 - side] * 0.4);
            // Pressure changes carry farther than pressure, which is the rasp.
            let edge = (raw - self.held[side]) * self.rate / 7000.0;
            self.held[side] = raw;
            let piped = self.pipes[side].tick(raw * 0.35 + edge * (0.35 + 0.5 * load) + bang);
            out[side] = self.tone[side].tick((piped * drive).tanh()).low;
        }
        let mid = (out[0] + out[1]) * 0.5;
        let Bands { band: chest, .. } = self.body[0].tick(mid);
        let Bands { band: throat, .. } = self.body[1].tick(mid);
        let shared = chest * 0.9 + throat * 0.35 + breath;

        let spool = self.spool_ramp.tick();
        let pitch = 1900.0 + 2700.0 * spool;
        let whistle = self.whistle[0].tick(pitch, self.rate)
            + 0.5 * self.whistle[1].tick(pitch * 1.503, self.rate);
        let rush = self.rush.tick(hiss).band;
        self.vent *= self.vent_fade;
        let vent = self.vent_level.tick(self.vent)
            * self.vent_band.tick(hiss).band
            * (0.7 + 0.3 * self.flutter.tick(26.0, self.rate));
        let whine_freq = self.whine_freq.tick();
        let whine = self.whine.tick(whine_freq, self.rate) * whine_freq / 1500.0;
        let extra = spool * (whistle * 0.012 + rush * 0.2) + vent * 0.55
            + whine * 0.008 * (0.3 + load) * level;

        out.map(|side| (side * 0.75 + shared) * level * (1.0 + 0.25 * spool) * 0.7 + extra * 0.5)
    }
}
