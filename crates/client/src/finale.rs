//! The finish in slow motion: a low camera at the line or the hole, then a pass around
//! the car and its driver while the style points of the round are paid out.

use bevy::prelude::*;
use sim::{COURSE_LENGTH, Mode, World};

use crate::{
    garage,
    scene::pose,
    track::at,
};

/// Seconds until the result is all there and the next round can start.
pub const LENGTH: f32 = 4.8;
/// The cut from the line to the car, on a beat of the music.
pub const CUT: f32 = 1.8;
/// The points count up, then drop into the player's total.
const COUNT: (f32, f32) = (2.0, 3.4);
const PAY: (f32, f32) = (3.7, 4.6);

fn part(t: f32, (from, to): (f32, f32)) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Style points by what earned them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub near: f32,
    pub drift: f32,
}

/// What the run of tricks in `World::combo` is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chain {
    pub near: bool,
    pub drift: bool,
}

impl Chain {
    pub fn name(self) -> &'static str {
        match (self.near, self.drift) {
            (true, false) => "near miss",
            (false, true) => "drift",
            _ => "combo",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finale {
    /// Real seconds since the end.
    pub age: f32,
    /// Where the car was when it ended.
    from: (f32, f32, f32),
    style: f32,
    tally: Tally,
    /// What the player had saved up before this round, or nothing when it doesn't count.
    before: Option<u32>,
}

impl Finale {
    pub fn new(w: &World, tally: Tally, before: Option<u32>) -> Self {
        let from = (w.car.x, w.car.s, w.car.speed.abs());
        Self { age: 0.0, from, style: w.style, tally, before }
    }

    /// How fast time goes by. It ends in a frozen picture.
    pub fn pace(&self, mode: Mode) -> f32 {
        let line = if mode == Mode::Golf { 0.4 } else { 0.14 };
        if self.age < CUT { line } else { 0.22 * (1.0 - ease(part(self.age, (CUT, LENGTH)))) }
    }

    /// Whether the clock passes the moment of paying in the next `dt` seconds.
    pub fn pays(&self, dt: f32) -> bool {
        self.style >= 1.0 && self.before.is_some() && self.age < PAY.0 && self.age + dt >= PAY.0
    }

    /// Seconds into the part with the driver.
    pub fn applause(&self) -> Option<f32> {
        (self.age >= CUT).then_some(self.age - CUT)
    }

    /// The points on screen: the big line, what they are made of, and the total.
    pub fn payout(&self) -> Option<[String; 3]> {
        if self.age < COUNT.0 || self.style < 1.0 {
            return None;
        }
        let up = ease(part(self.age, COUNT));
        let big = format!("+{} style", thousands((self.style * up) as u32));
        let kinds = [
            ("near misses", self.tally.near),
            ("drifts", self.tally.drift),
            ("other", self.style - self.tally.near - self.tally.drift),
        ];
        let kinds = kinds.into_iter().filter(|(_, points)| *points >= 1.0);
        let split: Vec<String> =
            kinds.map(|(name, p)| format!("{name} {}", thousands((p * up) as u32))).collect();
        let total = self.before.filter(|_| self.age >= PAY.0).map_or(String::new(), |before| {
            let paid = self.style * ease(part(self.age, PAY));
            format!("{} style points banked", thousands(before.saturating_add(paid as u32)))
        });
        Some([big, split.join("    "), total])
    }

    /// Where the camera is, what it looks at and how wide it sees.
    pub fn shot(&self, w: &World) -> (Vec3, Vec3, f32) {
        let car = &w.car;
        if self.age < CUT {
            let t = part(self.age, (0.0, CUT));
            if w.mode == Mode::Golf {
                // Low over the green, as the ball drops.
                let ball = at(w.road, w.ball.pos.x, w.ball.pos.y.max(0.0), w.ball.pos.s);
                let hole = at(w.road, 0.0, 0.4, COURSE_LENGTH);
                let eye = at(w.road, 6.5 - 1.5 * t, 2.3 - 0.5 * t, COURSE_LENGTH - 9.0 + 2.0 * t);
                return (eye, ball.lerp(hole, 0.5), 42.0);
            }
            // Beside the line, turning after the car as it comes past.
            let (x, s, speed) = self.from;
            let fit = garage::fit(car.kind);
            let side = if x > 0.0 { -1.0 } else { 1.0 };
            let out = side * (car.kind.spec().half_width + 2.6);
            let ahead = car.kind.spec().half_length + 1.5 + speed * CUT * 0.14 * 0.55;
            let eye = at(w.road, x + out, 0.55, s + ahead);
            return (eye, at(w.road, car.x, fit.eye.y * 0.7, car.s), 50.0);
        }
        if car.fall.caught() {
            // Down there with the ball. Nobody sees the driver, but everyone sees that.
            let t = ease(part(self.age, (CUT, LENGTH)));
            let eye = at(w.road, 5.5 - 2.0 * t, 5.5, COURSE_LENGTH - 7.5 + 2.0 * t);
            return (eye, at(w.road, 0.8, -1.2, COURSE_LENGTH), 46.0);
        }
        // From the front, through the windshield, round to the driver's window.
        let round = 1.0 - (-(self.age - CUT) * 1.1).exp();
        let (spec, eye) = (car.kind.spec(), garage::fit(car.kind).eye);
        let (sin, cos) = (0.05 - 1.2 * round).sin_cos();
        let way = Vec3::new(sin, 0.0, -cos);
        // Past the nose first. At the side there is only the door in between.
        let nose = spec.half_length + eye.z + 2.0;
        let gap = nose + (spec.half_width + 2.5 - nose) * ease(round);
        let from = eye + way * gap + Vec3::Y * (0.55 - 0.45 * round);
        // The result is written on the right, so the driver sits left of the middle.
        let aim = eye + way.cross(Vec3::NEG_Y) * gap * 0.3 - Vec3::Y * 0.12;
        let place = pose(w);
        (place * from, place * aim, 46.0)
    }
}

/// What the car does by itself after the end: keeps to the road, and off the car ahead.
pub fn coast(w: &World) -> sim::Input {
    let off = sim::wrap(w.car.heading());
    let near = |b: sim::Body| (b.x - w.car.x).abs() < 2.6 && (0.0..22.0).contains(&(b.s - w.car.s));
    let blocked = (0..w.traffic.vehicles.len()).filter_map(|i| w.vehicle(i)).any(near);
    // Any longer on the brake, and it would back up.
    let brake = if w.car.speed < 1.0 { 0.0 } else if blocked { 1.0 } else { 0.15 };
    sim::Input {
        steer: (-off * 1.5).clamp(-0.4, 0.4),
        brake,
        ..default()
    }
}

pub fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut text = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            text.push(',');
        }
        text.push(c);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_named_after_what_is_in_it() {
        let name = |near, drift| Chain { near, drift }.name();
        assert_eq!([name(true, false), name(false, true), name(true, true)], ["near miss", "drift", "combo"]);
    }
    use sim::Phase;

    fn done(mode: Mode, before: Option<u32>) -> (World, Finale) {
        let mut w = World::with_mode(3, 50.0, mode);
        w.phase = Phase::Done;
        w.style = 1261.0;
        (w.car.s, w.car.speed) = (COURSE_LENGTH, 60.0);
        let finale = Finale::new(&w, Tally { near: 900.0, drift: 361.0 }, before);
        (w, finale)
    }

    #[test]
    fn the_points_add_up() {
        let (_, mut f) = done(Mode::Race, Some(11_169));
        assert_eq!(f.payout(), None);
        f.age = LENGTH;
        let [big, split, total] = f.payout().unwrap();
        assert_eq!(big, "+1,261 style");
        assert_eq!(split, "near misses 900    drifts 361");
        assert_eq!(total, "12,430 style points banked");
        // Nothing is promised when it does not count.
        f.before = None;
        assert_eq!(f.payout().unwrap()[2], "");
        f.style = 0.0;
        assert_eq!(f.payout(), None);
    }

    #[test]
    fn it_pays_once_and_ends_in_a_still_picture() {
        let (_, mut f) = done(Mode::Race, Some(0));
        let mut paid = 0;
        while f.age < LENGTH + 2.0 {
            paid += u32::from(f.pays(0.016));
            f.age += 0.016;
        }
        assert_eq!(paid, 1);
        assert_eq!(f.pace(Mode::Race), 0.0);
    }

    #[test]
    fn a_car_that_has_to_stop_does_not_back_up() {
        for speed in [60.0, 8.0, 0.0] {
            let (mut w, _) = done(Mode::Race, None);
            w.car.speed = speed;
            for _ in 0..(20.0 / sim::DT) as usize {
                // Somebody is always in the way.
                let input = sim::Input { brake: coast(&w).brake.ceil(), ..coast(&w) };
                w.roll_on(input, &mut Vec::new());
                assert!(w.car.speed > -0.1 && w.car.gear >= 0, "{:?}", w.car);
            }
            assert!(w.car.speed < 1.0);
        }
    }

    #[test]
    fn everything_rolls_on_and_the_result_stands() {
        for mode in [Mode::Race, Mode::Golf] {
            let (mut w, mut f) = done(mode, None);
            if mode == Mode::Golf {
                w.ball.pos = sim::Vec3 { x: 1.0, y: sim::BALL_RADIUS, s: COURSE_LENGTH - 3.0 };
                w.ball.vel.s = 20.0;
            }
            let (score, s) = (w.score(), w.car.s);
            let mut left = 0.0;
            while f.age < LENGTH {
                f.age += 0.016;
                left += 0.016 * f.pace(mode);
                while left >= sim::DT {
                    left -= sim::DT;
                    let input = coast(&w);
                    w.roll_on(input, &mut Vec::new());
                }
                let (eye, aim, _) = f.shot(&w);
                assert!(eye.is_finite() && eye.y > 0.3 && eye.distance(aim) > 1.0);
            }
            assert_eq!((w.score(), w.phase), (score, Phase::Done));
            assert!(w.car.s > s + 5.0);
            if mode == Mode::Golf {
                let ball = w.ball.pos;
                assert!(ball.y < -sim::BALL_RADIUS && ball.y > -sim::HOLE_DEPTH, "still in sight at {}", ball.y);
                assert!((ball.s - COURSE_LENGTH).abs() < sim::HOLE_HALF_SIZE);
            }
        }
    }
}
