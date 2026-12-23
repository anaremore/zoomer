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
const LENGTH: f32 = 4.8;
/// The cut from the line to the car, on a beat of the music.
const CUT: f32 = 1.8;
/// This much later if something goes off first.
const SHOW: f32 = 1.8;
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
    pub cut: f32,
    pub drift: f32,
}

/// What the run of tricks in `World::combo` is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chain {
    pub near: bool,
    pub cut: bool,
    pub drift: bool,
}

impl Chain {
    pub fn name(self) -> &'static str {
        match (self.near, self.cut, self.drift) {
            (true, false, false) => "near miss",
            (false, true, false) => "cut up",
            (false, false, true) => "drift",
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
    /// There is a hole explosion to look at. See `epic`.
    show: bool,
    /// Nobody sits in the car any more, so there is only the ball to look at.
    short: bool,
}

impl Finale {
    pub fn new(w: &World, tally: Tally, before: Option<u32>, show: bool) -> Self {
        let from = (w.car.x, w.car.s, w.car.speed.abs());
        Self { age: 0.0, from, style: w.style, tally, before, show, short: w.putt.is_some() && w.is_guided() }
    }

    fn wait(&self) -> f32 {
        if self.show { SHOW } else { 0.0 }
    }

    /// When the picture changes from the line to the driver.
    pub fn cut(&self) -> f32 {
        CUT + self.wait()
    }

    pub fn length(&self) -> f32 {
        if self.short { self.cut() } else { LENGTH + self.wait() }
    }

    pub fn is_over(&self) -> bool {
        self.age >= self.length()
    }

    /// Seconds into it as if there were nothing to look at first.
    fn clock(&self) -> f32 {
        self.age - self.wait()
    }

    /// How fast time goes by. It ends in a frozen picture.
    pub fn pace(&self, mode: Mode) -> f32 {
        let line = if mode == Mode::Golf { 0.4 } else { 0.14 };
        if self.age < self.cut() { line } else { 0.22 * (1.0 - ease(part(self.clock(), (CUT, LENGTH)))) }
    }

    /// Whether the clock passes the moment of paying in the next `dt` seconds.
    pub fn pays(&self, dt: f32) -> bool {
        self.style >= 1.0 && self.before.is_some() && self.clock() < PAY.0 && self.clock() + dt >= PAY.0
    }

    /// Seconds into the part with the driver.
    pub fn applause(&self) -> Option<f32> {
        (self.age >= self.cut()).then_some(self.age - self.cut())
    }

    /// All the style points of the round.
    pub fn total(&self) -> u32 {
        self.style as u32
    }

    /// Whether they are the player's.
    pub fn is_saved(&self) -> bool {
        self.before.is_some()
    }

    /// As many of them as have been counted by now.
    pub fn counted(&self) -> u32 {
        (self.style * ease(part(self.clock(), COUNT))) as u32
    }

    /// What earned them.
    pub fn parts(&self) -> Vec<(&'static str, u32)> {
        let Tally { near, cut, drift } = self.tally;
        let all = [("near misses", near), ("cutting up", cut), ("drifts", drift), ("other", self.style - near - cut - drift)];
        all.into_iter().filter(|(_, points)| *points >= 1.0).map(|(name, points)| (name, points as u32)).collect()
    }

    /// What the player has saved up, once these drop into it.
    pub fn banked(&self) -> Option<u32> {
        let before = self.before.filter(|_| self.clock() >= PAY.0)?;
        Some(before.saturating_add((self.style * ease(part(self.clock(), PAY))) as u32))
    }

    /// The same for the middle of the screen, where the others are watched: the big line, what they are made of, and the total.
    pub fn payout(&self) -> Option<[String; 3]> {
        if self.clock() < COUNT.0 || self.style < 1.0 {
            return None;
        }
        let big = format!("+{} style", thousands(self.counted()));
        let split: Vec<String> = self.parts().into_iter().map(|(name, p)| format!("{name} {}", thousands(p))).collect();
        let total = self.banked().map_or(String::new(), |n| format!("{} style points saved", thousands(n)));
        Some([big, split.join("    "), total])
    }

    /// Where the camera is, what it looks at and how wide it sees.
    pub fn shot(&self, w: &World) -> (Vec3, Vec3, f32) {
        let car = &w.car;
        if self.age < self.cut() && self.show {
            return self.from_the_stands(w);
        }
        if self.age < self.cut() {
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
            let t = ease(part(self.clock(), (CUT, LENGTH)));
            let eye = at(w.road, 5.5 - 2.0 * t, 5.5, COURSE_LENGTH - 7.5 + 2.0 * t);
            return (eye, at(w.road, 0.8, -1.2, COURSE_LENGTH), 46.0);
        }
        // From the front, through the windshield, round to the driver's window.
        let round = 1.0 - (-(self.age - self.cut()) * 1.1).exp();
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

impl Finale {
    /// Far enough away for something as tall as a house, with the car in front of it.
    fn from_the_stands(&self, w: &World) -> (Vec3, Vec3, f32) {
        let t = part(self.age, (0.0, self.cut()));
        let (x, ..) = self.from;
        let side = if x > 0.0 { -1.0 } else { 1.0 };
        if w.mode == Mode::Golf {
            // First the ball as it drops, then back and up.
            let back = ease((t * 4.0).min(1.0));
            let eye = at(w.road, side * (6.0 + 2.4 * back), 2.1 + 0.5 * back, COURSE_LENGTH - 9.5 - 7.0 * back - 1.2 * t);
            let aim = at(w.road, 0.0, 0.6 + 3.7 * back, COURSE_LENGTH);
            return beside_the_result(eye, aim, 42.0 + 5.0 * back);
        }
        // Rolls along ahead of the car, looking back at it and at what it set off.
        let eye = at(w.road, w.car.x + side * (3.4 + 0.8 * t), 1.15 + 0.5 * t, w.car.s + 9.5 + 1.5 * t);
        let line = at(w.road, 0.0, 7.5, COURSE_LENGTH);
        let car = at(w.road, w.car.x, 1.6, w.car.s);
        beside_the_result(eye, car.lerp(line, 0.62), 64.0)
    }
}

/// Seconds that somebody who is done looks at what another one set off.
pub const GUEST: f32 = 5.0;

/// The hole or the line for whoever waits there for the others.
pub fn from_afar(w: &World, t: f32) -> (Vec3, Vec3, f32) {
    let near = part(t, (0.0, GUEST));
    let there = |x: f32, y: f32, s: f32| at(w.road, x, y, COURSE_LENGTH + s);
    if w.mode == Mode::Golf {
        return (there(-8.4 + near, 2.8, -17.5 + near), there(0.0, 5.0, 0.0), 50.0);
    }
    // Looks back at who comes through.
    (there(-3.0, 1.5 + 0.5 * near, 25.0 + 2.0 * near), there(0.0, 6.5, 0.0), 58.0)
}

/// The same view with its middle in the left half of the screen, because the result covers
/// the right one.
fn beside_the_result(eye: Vec3, aim: Vec3, fov: f32) -> (Vec3, Vec3, f32) {
    let way = aim - eye;
    let right = way.cross(Vec3::Y).normalize_or_zero();
    (eye, aim + right * way.length() * (fov.to_radians() / 2.0).tan() * 0.40, fov)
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

    use sim::Phase;

    fn done(mode: Mode, before: Option<u32>) -> (World, Finale) {
        let mut w = World::with_mode(3, 50.0, mode);
        w.phase = Phase::Done;
        w.style = 1261.0;
        (w.car.s, w.car.speed) = (COURSE_LENGTH, 60.0);
        let finale = Finale::new(&w, Tally { near: 900.0, cut: 0.0, drift: 361.0 }, before, false);
        (w, finale)
    }

    #[test]
    fn it_pays_once_and_ends_in_a_still_picture() {
        let (_, mut f) = done(Mode::Race, Some(0));
        let mut paid = 0;
        while f.age < f.length() + 2.0 {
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
