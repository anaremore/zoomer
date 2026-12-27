//! The player's engine: an invented gearbox, and a synth that fires cylinder by
//! cylinder.

use sim::CarKind;

use super::{
    dsp::{BLOCK, Bands, Comb, DcBlock, Noise, Ramp, Sine, Smooth, Svf, lerp, smoothstep},
    garage::{LONGEST_PIPE, MAX_CYLINDERS, Tune, tune},
    mixer::Drive,
};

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
            rpm: 0.0,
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

    pub fn step(&mut self, d: &Drive, car: &Tune, dt: f32) {
        let Tune { gears, idle, redline, .. } = *car;
        let pedal = self.pedal.tick(d.throttle);
        self.cut = (self.cut - dt).max(0.0);
        self.hold = (self.hold - dt).max(0.0);
        let at = |gear: usize| d.speed / gears[gear] * redline;

        let target = if d.neutral {
            self.gear = 0;
            idle + d.throttle * 0.59 * redline
        } else {
            let last = gears.len() - 1;
            if (d.speed - self.last_speed).abs() > 12.0 {
                // Put back on the road at speed: be in a sensible gear already.
                self.gear = (0..last).find(|&g| at(g) < 0.74 * redline).unwrap_or(last);
                self.hold = 0.35;
            } else if self.hold <= 0.0 {
                let up = lerp(0.72, 0.93, pedal) * redline;
                let down = redline * if d.brake > 0.2 { 0.44 } else { lerp(0.28, 0.46, pedal) };
                let kick = d.boosting && !self.boosting;
                if self.gear < last && at(self.gear) > up {
                    self.shift(self.gear + 1, car.shift);
                } else if self.gear > 0
                    && ((at(self.gear) < down && at(self.gear - 1) < 0.846 * redline)
                        || (kick && at(self.gear - 1) < 0.86 * redline))
                {
                    self.shift(self.gear - 1, car.shift * 0.65);
                }
            }
            // The clutch slips while pulling away.
            let slip = if car.electric { 0.0 } else { lerp(idle, 0.46 * redline, pedal) }
                * (1.0 - smoothstep(4.0, 11.0, d.speed));
            let spin = at(self.gear);
            (spin * spin + slip * slip).sqrt().max(idle)
        };
        self.last_speed = d.speed;
        self.boosting = d.boosting;

        let omega = if d.neutral { 14.0 } else { 46.0 };
        let pull = (target.min(redline * 1.02) - self.rpm) * omega * omega;
        self.swing += (pull - self.swing * 2.0 * 0.6 * omega) * dt;
        self.swing = self.swing.clamp(-4.1 * redline, 4.1 * redline);
        self.rpm = (self.rpm + self.swing * dt).clamp(idle * 0.8, redline * 1.04);
    }
}

/// Small differences between cylinders are what keep it from sounding like an
/// organ. Timing is a fraction of the whole four-stroke cycle.
const STRENGTH: [f32; MAX_CYLINDERS] = [0.0, -0.18, 0.12, -0.1, 0.07, -0.24, 0.05, -0.13];
const TIMING: [f32; MAX_CYLINDERS] = [0.0, 0.007, -0.005, 0.008, -0.007, 0.004, 0.006, -0.004];

pub struct Engine {
    rate: f32,
    kind: CarKind,
    tune: Tune,
    pub gearbox: Gearbox,
    /// Doppler shift, for engines that are somewhere else.
    pub bend: f32,
    phase: f32,
    before: [f32; MAX_CYLINDERS],
    jitter: [f32; MAX_CYLINDERS],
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
    knock: f32,
    knock_level: Smooth,
    knock_band: Svf,
    knock_fade: f32,
    motor: [Sine; 4],
    /// How much a deep motor charges at the moment, and its five partials.
    charge: Smooth,
    charge_ramp: Ramp,
    drive: [Sine; 5],
    /// Silences everything here while the car is changed.
    hush: Ramp,
}

impl Engine {
    pub fn new(rate: f32) -> Self {
        let ticks = rate / BLOCK as f32;
        let mut engine = Self {
            rate,
            kind: CarKind::default(),
            tune: tune(CarKind::default()),
            gearbox: Gearbox::new(ticks),
            bend: 1.0,
            phase: 0.0,
            before: [0.0; MAX_CYLINDERS],
            jitter: [1.0; MAX_CYLINDERS],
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
                Comb::new(LONGEST_PIPE, -0.42, 2400.0, rate),
                Comb::new(LONGEST_PIPE, -0.45, 1900.0, rate),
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
            knock: 0.0,
            knock_level: Smooth::new(0.0, 0.0004, rate),
            knock_band: Svf::new(1750.0, 1.3, rate),
            knock_fade: (-1.0 / (0.0035 * rate)).exp(),
            motor: Default::default(),
            charge: Smooth::new(0.0, 0.07, ticks),
            charge_ramp: Ramp::default(),
            drive: Default::default(),
            hush: Ramp::default(),
        };
        engine.fit(CarKind::default());
        engine
    }

    /// Swaps the car. Only called while the engine is silent.
    fn fit(&mut self, kind: CarKind) {
        self.kind = kind;
        self.tune = tune(kind);
        self.gearbox = Gearbox::new(self.rate / BLOCK as f32);
        self.gearbox.rpm = self.tune.idle;
        for (pipe, seconds) in self.pipes.iter_mut().zip(self.tune.pipes) {
            pipe.set_length(seconds, self.rate);
        }
        self.body[0].set(self.tune.chest.0, 1.1, self.rate);
        self.body[1].set(self.tune.throat.0, 1.4, self.rate);
        self.crackle = 0.0;
        self.vent = 0.0;
    }

    /// Once per block.
    pub fn control(&mut self, d: &Drive) {
        let dt = BLOCK as f32 / self.rate;
        let same = d.car == self.kind;
        let alive = self.alive.tick(if d.crashed || !same { 0.0 } else { 1.0 });
        self.hush.aim(if same { 1.0 } else { 0.0 });
        if !same && alive < 0.001 {
            self.fit(d.car);
        }
        let car = self.tune;
        let was_shifting = self.gearbox.shifting();
        self.gearbox.step(d, &car, dt);
        let rpm = self.gearbox.rpm;
        let revs = ((rpm - car.idle) / (car.redline - car.idle)).clamp(0.0, 1.0);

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
        if before > 0.4 && self.load_now <= 0.4 && revs > 0.42 {
            self.crackle = if self.gearbox.shifting() { 0.35 } else { 1.0 } * car.crackle;
        }
        self.crackle = if self.load_now > 0.55 { 0.0 } else { (self.crackle - dt * 0.9).max(0.0) };

        // A deep motor hums before it turns: 846 of these are its 44 Hz at a stop.
        self.rpm.aim((rpm + if car.deep { 846.0 } else { 0.0 }) * self.bend);
        // Braking turns its motors into dynamos, as long as there is speed to take.
        let charges = car.deep && !d.neutral && d.brake > 0.1 && d.throttle < 0.1;
        self.charge_ramp.aim(self.charge.tick(if charges { smoothstep(3.0, 14.0, d.speed) * alive } else { 0.0 }));
        self.width.aim(lerp(0.32, 0.105, self.load_now) / car.bite * 6.0 / car.banks.len() as f32);
        self.level.aim(lerp(0.3, 1.0, self.load_now) * lerp(0.55, 1.0, revs) * alive * car.level);
        let cutoff = 420.0 + 900.0 * revs + 3800.0 * self.load_now * lerp(0.25, 1.0, revs);
        for tone in &mut self.tone {
            tone.set(cutoff * car.bright, 0.75, self.rate);
        }
        self.intake.set(500.0 + 1500.0 * revs, 0.8, self.rate);

        let boost = if d.boosting { 1.0 } else { 0.0 };
        let seconds = if d.boosting { 0.3 } else { 0.12 };
        self.spool += (boost - self.spool) * (dt / seconds).min(1.0);
        self.spool_ramp.aim(self.spool.max(car.turbo * self.load_now * revs));
        self.rush.set(500.0 + 1700.0 * self.spool, 0.8, self.rate);
        if self.was_boosting && !d.boosting && self.spool > 0.3 {
            self.vent = self.spool;
        }
        if car.air_brakes > 0.0 && self.gearbox.shifting() && !was_shifting {
            self.vent = car.air_brakes;
        }
        self.was_boosting = d.boosting;
        self.whine_freq.aim((60.0 + d.speed * 21.0) * self.bend);
    }

    pub fn tick(&mut self) -> [f32; 2] {
        let rpm = self.rpm.tick();
        let load = self.load_ramp.tick();
        let width = self.width.tick().max(0.05);
        let level = self.level.tick();
        let hiss = self.noise.tick();

        let hush = self.hush.tick();
        let car = &self.tune;
        let count = car.banks.len();

        // One cycle is two turns of the crank, and every cylinder fires once.
        self.phase += rpm / 120.0 / self.rate;
        self.phase -= self.phase.floor();
        let mut banks = [0.0; 2];
        let mut fired = false;
        for (i, &bank) in car.banks.iter().enumerate() {
            let x = self.phase - i as f32 / count as f32 + TIMING[i] + 1.0;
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
                let strength = (1.0 + STRENGTH[i] * car.uneven) * self.jitter[i];
                banks[bank] += 28.9 * t * t * u * u * u * strength;
            }
        }

        if fired && self.crackle > 0.0 && self.noise.range(0.0, 1.0) < 0.30 * self.crackle {
            self.pop = self.noise.range(0.35, 1.0) * lerp(0.5, 1.0, self.crackle);
        }
        self.pop *= self.pop_fade;
        let pop = self.pop_level.tick(self.pop);
        let bang = self.pop_band.tick(hiss).band * pop * 3.4;

        let pulse = banks[0] + banks[1];
        let breath = self.intake.tick(hiss).band * pulse * (0.05 + 0.13 * load) * car.breath;
        if fired && car.knock > 0.0 {
            self.knock = self.noise.range(0.6, 1.0);
        }
        self.knock *= self.knock_fade;
        let clatter = self.knock_band.tick(hiss).band
            * self.knock_level.tick(self.knock)
            * car.knock
            * (0.28 + 0.2 * load);
        let mut out = [0.0; 2];
        let drive = 0.8 + 0.9 * load;
        for side in 0..2 {
            let raw = self.block[side].tick(banks[side] + banks[1 - side] * 0.4);
            // Pressure changes carry farther than pressure, which is the rasp.
            let edge = (raw - self.held[side]) * self.rate / 7000.0 * (7800.0 / car.redline);
            self.held[side] = raw;
            let piped = self.pipes[side].tick(raw * 0.35 + edge * (0.35 + 0.5 * load) + bang);
            out[side] = self.tone[side].tick((piped * drive).tanh()).low;
        }
        let mid = (out[0] + out[1]) * 0.5;
        let Bands { band: chest, .. } = self.body[0].tick(mid);
        let Bands { band: throat, .. } = self.body[1].tick(mid);
        let shared = chest * car.chest.1 + throat * car.throat.1 + breath + clatter;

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
        let extra = spool * (whistle * 0.012 + rush * 0.2)
            + vent * 0.55
            + whine * 0.008 * car.gear_whine * (0.3 + load) * level;

        if car.deep {
            return [self.drive(rpm, load, level, spool, rush) * hush; 2];
        }
        if car.electric {
            // Motor, its overtones, and a low hum from the frame.
            let f = rpm * 0.13;
            let hum = 0.15 * self.motor[0].tick(f * 0.25, self.rate)
                + 0.40 * self.motor[1].tick(f, self.rate)
                + 0.15 * self.motor[2].tick(f * 2.02, self.rate)
                + 0.05 * self.motor[3].tick(f * 5.03, self.rate);
            let motor = hum * (0.35 + 0.65 * load) * level * 0.34;
            return [(motor + extra * 0.5) * hush; 2];
        }

        out.map(|side| (side * 0.75 + shared) * level * (1.0 + 0.25 * spool) * 0.7 + extra * 0.5)
            .map(|x| x * hush)
    }

    /// The Chip Shot: one low note and its whole multiples, so nothing in it beats or whines. Holding a speed leaves
    /// little more than the note itself. Power brings in the upper ones and drives them into each other, which is
    /// the pull. A boost lifts all of it by a tone, with current in the air and no whistle. Under the brakes it sinks
    /// a third and goes soft: that is the charge.
    fn drive(&mut self, rpm: f32, load: f32, level: f32, spool: f32, rush: f32) -> f32 {
        let charge = self.charge_ramp.tick();
        let f = rpm * 0.052 * (1.0 + 0.05 * load + 0.12 * spool) * (1.0 - 0.2 * charge);
        let rate = self.rate;
        let mut part = |i: usize, times: f32| self.drive[i].tick(f * times, rate);
        let low = 0.20 * part(0, 0.5) + 0.42 * part(1, 1.0);
        let upper = 0.17 * part(2, 2.0) + 0.10 * part(3, 3.0);
        // The inverter, which only sings while it works.
        let high = 0.09 * part(4, 6.0) * load * load;
        let pull = load.max(spool);
        let work = pull * pull;
        let hum = ((low + upper * (0.15 + 0.85 * work) + high) * (1.0 + 1.3 * pull)).tanh();
        // Standing, it is all but silent.
        let turns = 0.2 + 0.8 * smoothstep(900.0, 1150.0, rpm);
        (hum * level * (0.5 + 0.5 * work) + low * charge * 0.12) * turns * DEEP + rush * spool * 0.05
    }
}

/// How loud a deep motor is beside the engines that fire.
const DEEP: f32 = 0.52;


#[cfg(test)]
mod takes {
    //! To listen to and to measure. Nothing here is checked by itself.

    use std::{fs::File, io::Write, path::PathBuf};

    use super::*;
    use crate::audio::{horn::Horns, wav};

    const RATE: usize = 48_000;

    /// `ZOOMER_WAVS=<folder> cargo test -p zoomer engines_takes -- --ignored`: every car on the same drive of half a
    /// minute, as its driver hears it. It stands, pulls away flat out, holds its top speed, brakes hard, cruises at
    /// 30 m/s, boosts and stops. Then its horn, tapped and held.
    #[test]
    #[ignore]
    fn engines_takes() {
        let folder = PathBuf::from(std::env::var("ZOOMER_WAVS").expect("a folder"));
        for kind in CarKind::EVERY {
            let spec = kind.spec();
            let (mut engine, mut horn) = (Engine::new(RATE as f32), Horns::new(RATE as f32));
            let (mut speed, dt) = (0.0_f32, BLOCK as f32 / RATE as f32);
            let seconds = 34;
            let mut file = std::io::BufWriter::new(File::create(folder.join(format!("{:02}-{kind:?}.wav", kind as u8))).unwrap());
            file.write_all(&wav::header(RATE as u32, (seconds * RATE) as u32)).unwrap();
            for i in 0..seconds * RATE {
                let t = i as f32 / RATE as f32;
                if i % BLOCK == 0 {
                    // About how the rules pull and brake, which is all that the sound needs.
                    let (throttle, brake, boosting) = match t {
                        _ if t < 1.0 => (0.0, 0.0, false),
                        _ if t < 12.0 => (1.0, 0.0, false),
                        _ if t < 15.0 => (0.0, 1.0, false),
                        _ if t < 20.0 => (if speed < 30.0 { 0.6 } else { 0.25 }, 0.0, false),
                        _ if t < 23.0 => (1.0, 0.0, true),
                        _ => (0.0, 1.0, false),
                    };
                    let top = if boosting { spec.boost_top_speed } else { spec.top_speed };
                    let pulls = if t >= 15.0 && t < 20.0 { (30.0 - speed).clamp(-2.0, 6.0) } else { spec.push * throttle * (1.0 - speed / top) };
                    speed = (speed + (pulls - brake * 17.0 - 0.4) * dt).max(0.0);
                    engine.control(&Drive { car: kind, speed, throttle, brake, boosting, ..Drive::default() });
                    horn.control((kind, 0), (31.0..31.05).contains(&t) || (32.0..33.0).contains(&t), 1.0);
                }
                let [l, r] = engine.tick();
                let honk = horn.tick();
                file.write_all(&wav::frame([l + honk, r + honk])).unwrap();
            }
        }
    }
}
