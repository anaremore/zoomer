//! How two hands turn a steering wheel, and two feet press pedals. The same for every view of the same driver.
//!
//! A hand stays where it holds the rim for as long as that is comfortable. Then it lets go, goes back over the wheel and
//! takes it again, but only while the other one holds on. If the wheel is too quick for that, the rim slips through.
//!
//! Angles are clockwise from the top of the wheel, as the driver sees it.

use std::f32::consts::PI;

/// Where hands belong, to the left and to the right of the top: well above the middle.
pub const HOME: f32 = 1.125;
/// How far a hand goes along before it lets go: the one that the wheel turns towards first, as it would end up below.
const FAR: (f32, f32) = (1.05, 1.57);
/// No arm goes along any further than this.
const MOST: f32 = 1.83;
/// Where it takes the wheel again: that far back from where it let go.
const BACK: f32 = 1.60;
/// Hands never come any closer than this.
const APART: f32 = 0.66;
/// Seconds for the way back, at leisure and in a hurry.
const SWING: (f32, f32) = (0.24, 0.13);
/// The wheel counts as straight up to here, and as calm below this many radians per second.
const STRAIGHT: (f32, f32) = (0.30, 0.8);
/// Seconds of that until the hands go back to where they belong.
const CALM: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Swing {
    /// Where on the wheel it let go, and where in space it is going.
    from: f32,
    to: f32,
    t: f32,
    lasts: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hand {
    at: f32,
    swing: Option<Swing>,
    /// It does something else.
    busy: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    /// How far the wheel is turned to the right, as it was told last.
    pub turned: f32,
    speed: f32,
    calm: f32,
    hands: [Hand; 2],
}

impl Default for Grip {
    fn default() -> Self {
        Self { turned: 0.0, speed: 0.0, calm: 0.0, hands: [-HOME, HOME].map(|at| Hand { at, swing: None, busy: false }) }
    }
}

const SIDES: [f32; 2] = [-1.0, 1.0];

impl Grip {
    /// Where on the rim a hand is, and how far it has let go of it, 0..1.
    pub fn hand(&self, side: f32) -> (f32, f32) {
        let hand = &self.hands[usize::from(side > 0.0)];
        (hand.at, hand.swing.map_or(0.0, |s| (s.t * PI).sin()))
    }

    /// The wheel is at `turned` now, `dt` seconds later. The hands that are `busy` do something else.
    pub fn step(&mut self, turned: f32, busy: [bool; 2], dt: f32) {
        if dt <= 0.0 {
            return;
        }
        // The same at any frame rate.
        let steps = (dt.min(0.25) * 240.0).ceil().max(1.0);
        let (by, dt) = ((turned - self.turned) / steps, dt.min(0.25) / steps);
        for _ in 0..steps as usize {
            self.moves(by, busy, dt);
        }
        self.turned = turned;
    }

    fn moves(&mut self, by: f32, busy: [bool; 2], dt: f32) {
        self.turned += by;
        self.speed += (by / dt - self.speed) * (dt * 30.0).min(1.0);
        let straight = self.turned.abs() < STRAIGHT.0 && self.speed.abs() < STRAIGHT.1;
        self.calm = if straight { self.calm + dt } else { 0.0 };
        // First those that hold on: they go where the wheel goes.
        for i in 0..2 {
            let hand = &mut self.hands[i];
            let home = SIDES[i] * HOME;
            if busy[i] {
                // It comes back to where it belongs.
                (hand.busy, hand.swing) = (true, None);
                hand.at += (home - hand.at) * (dt * 8.0).min(1.0);
            } else {
                hand.busy = false;
                if hand.swing.is_none() {
                    hand.at = (hand.at + by).clamp(home - MOST, home + MOST);
                }
            }
        }
        for i in 0..2 {
            let (side, other) = (SIDES[i], self.hands[1 - i].at);
            let clear = |at: f32| side * (side * at).max(side * other + APART);
            let hand = &mut self.hands[i];
            if hand.busy {
                hand.at = clear(hand.at);
                continue;
            }
            let Some(swing) = &mut hand.swing else { continue };
            swing.t += dt / swing.lasts;
            swing.from += by;
            let t = swing.t.min(1.0);
            let share = t * t * (3.0 - 2.0 * t);
            let home = side * HOME;
            hand.at = clear(swing.from.clamp(home - MOST, home + MOST) * (1.0 - share) + swing.to * share);
            if swing.t >= 1.0 {
                hand.swing = None;
            }
        }
        // One at a time.
        if self.hands.iter().any(|h| h.busy || h.swing.is_some()) {
            return;
        }
        let way = self.speed.signum();
        let off = |i: usize| self.hands[i].at - SIDES[i] * HOME;
        let mut goes: Option<(f32, usize, f32)> = None;
        for i in 0..2 {
            let far = if SIDES[i] == way { FAR.0 } else { FAR.1 };
            let over = off(i) * way - far;
            if self.speed.abs() > 0.25 && over > 0.0 && goes.is_none_or(|g| over > g.0) {
                goes = Some((over, i, self.hands[i].at - way * BACK));
            }
        }
        if goes.is_none() && self.calm > CALM {
            goes = (0..2).map(|i| (off(i).abs(), i, SIDES[i] * HOME)).filter(|g| g.0 > 0.16).max_by(|a, b| a.0.total_cmp(&b.0));
        }
        let Some((_, i, to)) = goes else { return };
        let (hand, other) = (self.hands[i], self.hands[1 - i].at);
        let lasts = (SWING.0 - self.speed.abs() * 0.012).max(SWING.1);
        // The other one goes on with the wheel meanwhile.
        let there = SIDES[1 - i] * HOME;
        let other = (other + self.speed * lasts).clamp(there - MOST, there + MOST);
        let to = SIDES[i] * (SIDES[i] * to).max(SIDES[i] * other + APART);
        // Not worth it: there is no room there.
        if (to - hand.at).abs() < 0.12 {
            return;
        }
        self.hands[i].swing = Some(Swing { from: hand.at, to, t: 0.0, lasts });
    }
}

/// Seconds that a foot takes from one pedal to the other.
const ACROSS: f32 = 0.12;

/// The right foot is on the gas and goes over to the brake. The left one rests, unless somebody really presses both.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Feet {
    /// How far down the gas and the brake are, 0..1.
    pub down: [f32; 2],
    /// Where the right foot is: 0 is the gas and 1 the brake.
    pub right: f32,
    /// And the left one: 0 is where it rests and 1 the brake.
    pub left: f32,
    both: f32,
}

impl Feet {
    pub fn step(&mut self, gas: f32, brake: f32, dt: f32) {
        let goes = |at: &mut f32, to: bool| *at = (*at + (if to { dt } else { -dt }) / ACROSS).clamp(0.0, 1.0);
        self.both = if gas > 0.2 && brake > 0.05 { self.both + dt } else { 0.0 };
        let left = self.both > 0.15 || self.left > 0.0 && gas > 0.2 && brake > 0.02;
        goes(&mut self.left, left);
        goes(&mut self.right, brake > 0.02 && !left);
        // A pedal goes down once a foot is there, and never at once.
        let on = [gas * (1.0 - self.right * 4.0).max(0.0), brake * (self.right.max(self.left) * 4.0 - 3.0).max(0.0)];
        for (down, to) in self.down.iter_mut().zip(on) {
            *down += (to.clamp(0.0, 1.0) - *down) * (dt * 28.0).min(1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever somebody does with the wheel: no hand jumps, one of them always holds on, they never get into each other's
    /// way, and they come back.
    #[test]
    fn hands_hold_on_to_any_wheel() {
        let deg = |d: f32| d.to_radians();
        type Drive = (&'static str, fn(f32) -> f32);
        let drives: [Drive; 7] = [
            ("small", |t| 40.0 * (t * 2.0).sin()),
            ("slow", |t| 450.0 * (t * 0.6).sin()),
            ("lock to lock", |t| 450.0 * (t * 3.0).sin()),
            ("quick corrections", |t| 70.0 * (t * 9.0).sin() + 30.0 * (t * 23.0).sin()),
            ("1500 a second", |t| (t.rem_euclid(1.2) - 0.6).abs() * 3000.0 - 900.0),
            ("keys", |t| 109.0 * (4.0 * ((t * 0.7).fract() - 0.5)).clamp(-1.0, 1.0) * if (t * 0.35).fract() < 0.5 { 1.0 } else { -1.0 }),
            ("jumps", |t| if t.fract() < 0.5 { 300.0 } else { -200.0 }),
        ];
        for (name, drive) in drives {
            for fps in [30.0, 60.0, 144.0] {
                let dt = 1.0 / fps;
                let mut it = Grip::default();
                it.step(deg(drive(0.0)), [false; 2], dt);
                for i in 1..(12.0 * fps) as usize {
                    let (before, turned) = (it, deg(drive(i as f32 * dt)));
                    it.step(turned, [false; 2], dt);
                    let what = format!("{name} at {fps}, {:.2} s: {before:?} {it:?}", i as f32 * dt);
                    assert!(it.hands.iter().any(|h| h.swing.is_none()), "{what}");
                    assert!(it.hands[1].at - it.hands[0].at > APART - 0.01, "too close, {what}");
                    let by = (turned - before.turned).abs();
                    for k in 0..2 {
                        let moved = (it.hands[k].at - before.hands[k].at).abs();
                        assert!(moved < by * 1.05 + 26.0 * dt, "{k} jumps {moved}, {what}");
                        assert!((it.hands[k].at - SIDES[k] * HOME).abs() < MOST + 0.35, "{k} too far, {what}");
                        // Only the wheel itself moves a hand that holds it.
                        let holds = it.hands[k].swing.is_none() && before.hands[k].swing.is_none();
                        assert!(!holds || moved < by + 1e-3 + 26.0 * dt * f32::from(u8::from(by > 0.05)), "{k} slides, {what}");
                    }
                    assert!(name != "small" || it.hands.iter().all(|h| h.swing.is_none()), "{what}");
                }
                for _ in 0..(3.0 * fps) as usize {
                    let next = it.turned * (1.0 - 8.0 * dt);
                    it.step(next, [false; 2], dt);
                }
                for k in 0..2 {
                    assert!((it.hands[k].at - SIDES[k] * HOME).abs() < 0.17, "{name} at {fps}: {it:?}");
                }
            }
        }
    }

    #[test]
    fn no_pedal_goes_down_without_a_foot() {
        let mut it = Feet::default();
        for i in 0..2400 {
            let t = i as f32 / 120.0;
            let (gas, brake) = ((t * 1.7).sin().max(0.0), (t * 2.9 + 1.0).sin().max(0.0));
            it.step(gas, brake, 1.0 / 120.0);
            assert!(it.down[1] < 0.05 || it.right.max(it.left) > 0.0, "{t} {it:?}");
            assert!(it.down[0] < 0.6 || it.right < 0.9, "{t} {it:?}");
        }
        for _ in 0..60 {
            it.step(0.0, 0.8, 1.0 / 60.0);
        }
        assert!((it.down[1] - 0.8).abs() < 0.01 && it.right == 1.0 && it.left == 0.0, "{it:?}");
    }
}
