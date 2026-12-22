//! Things on a course that do something to the ball besides the road and its walls.
//! Pure functions of where the ball is, so every player sees the same shot.

use crate::{BALL_RADIUS, Ball, Road, exact::Exact};

/// A steel plate laid over a hole in the road. A ball that rolls over one is thrown up
/// and over the traffic, like a lowrider on its switches. Cars only rattle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    /// The middle, across and along the road.
    pub x: f32,
    pub s: f32,
}

impl Plate {
    pub const HALF_WIDTH: f32 = 1.5;
    pub const HALF_LENGTH: f32 = 2.6;
}

/// A bridge over the road. The ball bounces off its underside, its edge and its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deck {
    pub from: f32,
    pub to: f32,
    /// Heights of the underside and of the top.
    pub under: f32,
    pub top: f32,
}

/// Slower balls just roll over a plate.
const HOP_FROM: f32 = 11.0;
/// The slowest a ball rolls along on top of a deck, so it always comes down again.
const DECK_SPEED: f32 = 14.0;

const fn plate(x: f32, s: f32) -> Plate {
    Plate { x, s }
}

/// One lane each, so a good line is rewarded: fast lane, middle, then a choice.
const ROUGH_SIDE_PLATES: [Plate; 8] = [
    plate(1.85, 880.0),
    plate(5.55, 1010.0),
    plate(1.85, 1140.0),
    plate(1.85, 1480.0),
    plate(5.55, 2190.0),
    plate(1.85, 2240.0),
    plate(1.85, 2620.0),
    plate(5.55, 2690.0),
];
const ROUGH_SIDE_DECKS: [Deck; 1] = [Deck { from: 1560.0, to: 1594.0, under: 7.4, top: 9.0 }];

impl Road {
    pub fn plates(self) -> &'static [Plate] {
        match self {
            Road::RoughSide => &ROUGH_SIDE_PLATES,
            _ => &[],
        }
    }

    pub fn decks(self) -> &'static [Deck] {
        match self {
            Road::RoughSide => &ROUGH_SIDE_DECKS,
            _ => &[],
        }
    }
}

/// Plates under and decks above a ball that has just moved from `before` (up, along).
pub(crate) fn step(road: Road, ball: &mut Ball, before: (f32, f32)) {
    if ball.on_ground() && ball.vel.y.abs() < 0.5 {
        let speed = ball.vel.s.abs();
        let over = |p: &Plate| {
            (ball.pos.x - p.x).abs() < Plate::HALF_WIDTH && (ball.pos.s - p.s).abs() < Plate::HALF_LENGTH
        };
        if speed > HOP_FROM && road.plates().iter().any(over) {
            // High enough for a truck from about 45 m/s.
            ball.vel.y = (speed * 0.27).clamp(5.0, 13.0);
        }
    }
    for deck in road.decks() {
        if !(deck.from - BALL_RADIUS..deck.to + BALL_RADIUS).contains(&ball.pos.s) {
            continue;
        }
        let (low, high) = (deck.under - BALL_RADIUS, deck.top + BALL_RADIUS);
        if ball.pos.y <= low || ball.pos.y >= high {
            continue;
        }
        if before.0 >= high {
            // Down on the freeway: rolls across it and drops off the far side.
            ball.pos.y = high;
            ball.vel.y = if ball.vel.y < -3.0 { -ball.vel.y * 0.45 } else { 0.0 };
            if ball.vel.s.abs() < DECK_SPEED {
                ball.vel.s = DECK_SPEED.signed_like(ball.vel.s);
            }
        } else if before.0 <= low {
            ball.pos.y = low;
            ball.vel.y = -ball.vel.y.abs() * 0.6;
        } else {
            // Into the edge: it drops down right in front.
            let side = if before.1 < (deck.from + deck.to) / 2.0 { -1.0 } else { 1.0 };
            ball.pos.s = if side < 0.0 { deck.from - BALL_RADIUS } else { deck.to + BALL_RADIUS };
            ball.vel.s = side * ball.vel.s.abs() * 0.2;
            ball.vel.y = ball.vel.y.min(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BallEvent, COURSE_LENGTH, DT, HALF_ROAD, TICK_RATE};

    fn rolling(x: f32, s: f32, speed: f32) -> Ball {
        let mut ball = Ball { teed: false, ..Ball::resting_at(x, s) };
        ball.vel.s = speed;
        ball
    }

    #[test]
    fn plates_throw_a_fast_ball_over_a_truck_and_leave_a_slow_one_alone() {
        for plate in Road::RoughSide.plates() {
            let highest = |speed: f32, x: f32| {
                let mut ball = rolling(x, plate.s - 12.0, speed);
                let mut most = 0.0_f32;
                for _ in 0..TICK_RATE {
                    ball.step(Road::RoughSide, DT);
                    most = most.max(ball.pos.y);
                }
                most
            };
            assert!(highest(50.0, plate.x) > 3.8 + BALL_RADIUS, "{plate:?}");
            assert!(highest(9.0, plate.x) < 1.0 && highest(50.0, -8.0) < 1.0, "{plate:?}");
            // Clear of the bends, where nobody could aim for them.
            assert_eq!(Road::RoughSide.curvature(plate.s), 0.0, "{plate:?}");
        }
    }

    #[test]
    fn decks_are_solid_and_no_ball_stays_up_there() {
        for road in Road::ALL {
            for deck in road.decks() {
                for i in 0..4000 {
                    let r = |k: i32| ((i * 37 + k * 101) as f32 * 0.618_034).fract();
                    let mut ball = rolling(r(1) * 20.0 - 10.0, deck.from - r(2) * 160.0, 20.0 + r(3) * 90.0);
                    if i % 4 == 0 {
                        (ball.pos.s, ball.vel.s) = (deck.to + r(2) * 100.0, -40.0);
                    }
                    ball.vel.y = r(4) * 30.0;
                    for _ in 0..TICK_RATE * 20 {
                        ball.step(road, DT);
                        let inside = (deck.under..deck.top).contains(&ball.pos.y)
                            && (deck.from..deck.to).contains(&ball.pos.s);
                        assert!(!inside, "{ball:?}");
                    }
                    assert!(ball.pos.y < 2.0 && ball.pos.x.abs() < HALF_ROAD, "{ball:?}");
                }
            }
        }
    }

    #[test]
    fn a_ball_rolled_down_any_road_can_still_be_holed() {
        for road in Road::ALL {
            let mut ball = rolling(1.0, COURSE_LENGTH - 80.0, 36.0);
            let holed = (0..TICK_RATE * 12).any(|_| ball.step(road, DT) == BallEvent::Holed);
            assert!(holed, "{road:?} {ball:?}");
        }
    }
}
