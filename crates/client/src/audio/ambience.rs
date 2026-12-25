//! Sounds that are always there: wind, tires, rain, scraping and the sea.

use std::f32::consts::TAU;

use super::{
    dsp::{BLOCK, Noise, Ramp, Sine, Smooth, Svf, lerp, smoothstep},
    mixer::Drive,
};

/// Joints in the road surface, and the distance between axles, in meters.
const JOINT_SPACING: f32 = 24.0;
const WHEELBASE: f32 = 2.6;

struct Side {
    noise: Noise,
    wind: Svf,
    edge: Svf,
    road: Svf,
    grain: Svf,
    surf: Svf,
    foam: Svf,
    hiss: Svf,
    patter: Svf,
    drops: Noise,
    drop: f32,
    sizzle: Svf,
}

pub struct Ambience {
    rate: f32,
    sides: [Side; 2],
    noise: Noise,
    gust: Smooth,
    gust_target: f32,
    gust_left: f32,
    wind_level: Ramp,
    road_level: Ramp,
    distance: f32,
    knock: f32,
    knock_level: Smooth,
    knock_fade: f32,
    knock_tone: Sine,
    rain: Smooth,
    rain_level: Ramp,
    sizzle_level: Ramp,
    drop_fade: f32,
    scrape: Smooth,
    scrape_level: Ramp,
    metal: [Svf; 3],
    rough: Svf,
    scrub: Smooth,
    scrub_level: Ramp,
    scrub_band: Svf,
    sea: Smooth,
    time: f32,
    sea_level: [Ramp; 2],
}

/// The sea is separate because it stays on behind the menus.
pub struct Heard {
    pub world: [f32; 2],
    pub sea: [f32; 2],
}

impl Ambience {
    pub fn new(rate: f32) -> Self {
        let ticks = rate / BLOCK as f32;
        let side = |seed| Side {
            noise: Noise::new(seed),
            wind: Svf::new(300.0, 0.6, rate),
            edge: Svf::new(1500.0, 1.2, rate),
            road: Svf::new(170.0, 0.7, rate),
            grain: Svf::new(780.0, 0.7, rate),
            surf: Svf::new(420.0, 0.5, rate),
            foam: Svf::new(2600.0, 0.5, rate),
            hiss: Svf::new(4200.0, 0.5, rate),
            patter: Svf::new(1500.0, 1.1, rate),
            drops: Noise::new(seed + 40),
            drop: 0.0,
            sizzle: Svf::new(2400.0, 0.7, rate),
        };
        Self {
            rate,
            sides: [side(21), side(22)],
            noise: Noise::new(23),
            gust: Smooth::new(1.0, 0.45, ticks),
            gust_target: 1.0,
            gust_left: 0.0,
            wind_level: Ramp::default(),
            road_level: Ramp::default(),
            distance: 0.0,
            knock: 0.0,
            knock_level: Smooth::new(0.0, 0.002, rate),
            knock_fade: (-1.0 / (0.028 * rate)).exp(),
            knock_tone: Sine::default(),
            rain: Smooth::new(0.0, 0.25, ticks),
            rain_level: Ramp::default(),
            sizzle_level: Ramp::default(),
            drop_fade: (-1.0 / (0.004 * rate)).exp(),
            scrape: Smooth::new(0.0, 0.025, ticks),
            scrape_level: Ramp::default(),
            metal: [
                Svf::new(610.0, 3.5, rate),
                Svf::new(1370.0, 5.0, rate),
                Svf::new(2830.0, 4.0, rate),
            ],
            rough: Svf::new(34.0, 0.7, rate),
            scrub: Smooth::new(0.0, 0.08, ticks),
            scrub_level: Ramp::default(),
            scrub_band: Svf::new(950.0, 2.2, rate),
            sea: Smooth::new(1.0, 0.8, ticks),
            time: 0.0,
            sea_level: Default::default(),
        }
    }

    pub fn control(&mut self, d: &Drive, speed: f32) {
        let dt = BLOCK as f32 / self.rate;
        let fast = (speed / 92.0).clamp(0.0, 1.1);

        self.gust_left -= dt;
        if self.gust_left <= 0.0 {
            self.gust_left = self.noise.range(0.25, 0.9);
            self.gust_target = self.noise.range(0.78, 1.18);
        }
        let gust = self.gust.tick(self.gust_target);
        self.wind_level.aim(fast.powf(1.8) * gust);
        self.road_level.aim(smoothstep(0.0, 1.0, speed / 80.0) * smoothstep(0.0, 4.0, speed));
        let rain = self.rain.tick(d.rain.clamp(0.0, 1.0));
        self.rain_level.aim(rain);
        // Tires that tear water off the road, louder and brighter with speed.
        self.sizzle_level.aim(self.rain.value.sqrt() * smoothstep(2.0, 55.0, speed));
        for side in &mut self.sides {
            side.sizzle.set(1700.0 + 1700.0 * fast, 0.7, self.rate);
            side.wind.set((260.0 + 1500.0 * fast * fast) * gust, 0.6, self.rate);
            side.edge.set((900.0 + 1700.0 * fast) * gust, 1.1, self.rate);
            side.grain.set(420.0 + 640.0 * fast, 0.7, self.rate);
        }

        let moving = smoothstep(2.0, 30.0, speed);
        let scrape = self.scrape.tick(d.scrape.clamp(0.0, 1.0));
        self.scrape_level.aim(scrape * lerp(0.0, 1.0, moving));
        let scrub = self.scrub.tick(smoothstep(0.6, 1.0, d.grip_used));
        self.scrub_level.aim(scrub * moving);
        self.scrub_band.set(760.0 + 420.0 * fast, 2.2, self.rate);

        // Both waves below are back at their start by then. Without an end the steps get too small to add after some hours.
        self.time = (self.time + dt) % (100.0 * TAU);
        let sea = self.sea.tick(1.0 - 0.9 * smoothstep(4.0, 38.0, speed));
        for (i, level) in self.sea_level.iter_mut().enumerate() {
            // Two slow waves that never line up the same way twice.
            let a = (self.time * 0.62 + i as f32 * 0.9).sin();
            let b = (self.time * 0.37 + i as f32 * 0.4).sin();
            level.aim(sea * (0.5 + 0.28 * a + 0.2 * b).max(0.05));
        }
    }

    pub fn tick(&mut self, speed: f32) -> Heard {
        let wind = self.wind_level.tick();
        let road = self.road_level.tick();
        let (rain, sizzle) = (self.rain_level.tick(), self.sizzle_level.tick());
        let mut world = [0.0; 2];
        let mut sea = [0.0; 2];
        for i in 0..2 {
            let side = &mut self.sides[i];
            let n = side.noise.tick();
            let air = side.wind.tick(n).low * 0.55 + side.edge.tick(n).band * 0.16;
            let tire = side.road.tick(n).band * 0.55 + side.grain.tick(n).band * 0.2;
            // A drop on the roof now and then, among all those on the road.
            side.drop *= self.drop_fade;
            if side.drops.tick() > 0.9965 {
                side.drop = 1.0;
            }
            let patter = side.patter.tick(n * side.drop).band;
            let falling = side.hiss.tick(n).band * 0.050 + patter * 0.16;
            world[i] = air * wind * 0.52 + tire * road * 0.36
                + falling * rain + side.sizzle.tick(n).band * sizzle * 0.085;
            let swell = self.sea_level[i].tick();
            let foam = side.foam.tick(n).band * swell * swell * 0.07;
            sea[i] = (side.surf.tick(n).low * swell * 0.62 + foam) * 0.55;
        }

        // Expansion joints: front wheels, then rear.
        let before = self.distance;
        self.distance += speed / self.rate;
        if (before < WHEELBASE && self.distance >= WHEELBASE) || self.distance >= JOINT_SPACING {
            self.knock = smoothstep(3.0, 50.0, speed);
        }
        if self.distance >= JOINT_SPACING {
            self.distance -= JOINT_SPACING;
        }
        self.knock *= self.knock_fade;
        let knock = self.knock_level.tick(self.knock) * self.knock_tone.tick(68.0, self.rate);

        let n = self.noise.tick();
        let scrape = self.scrape_level.tick();
        let rough = (0.35 + self.rough.tick(n).low.abs() * 22.0).min(1.5);
        let metal = self.metal[0].tick(n).band * 0.9
            + self.metal[1].tick(n).band * 0.8
            + self.metal[2].tick(n).band * 0.4;
        let scrub = self.scrub_band.tick(n).band * self.scrub_level.tick();
        let shared = knock * 0.15 + metal * rough * scrape * 0.30 + scrub * 0.16;
        world[0] += shared;
        world[1] += shared;
        Heard { world, sea }
    }
}
