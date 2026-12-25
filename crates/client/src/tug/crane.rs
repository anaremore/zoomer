//! Keeps the camera out of the giant ball. It goes up and back near it, to look over it, and further up when the ball is
//! between it and the car.

use bevy::prelude::*;
use sim::{World, tug::RADIUS};

use crate::track::at;

/// How high the camera goes to look over a ball right in front of the car (radians), and how far back.
const OVER: (f32, f32) = (0.6, 13.0);
/// Meters from the car to the middle of the ball at which it is all the way up, and where that begins.
const NEAR: (f32, f32) = (14.0, 22.0);
/// Never quite from above, where nobody knows ahead from behind.
const STEEPEST: f32 = 1.2;
/// Room between the ball and the camera, behind the car and on board.
const ROOM: (f32, f32) = (0.6, 0.25);
/// How fast it moves there, per second.
const QUICK: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Crane {
    /// How much of looking over it, and how much further up than that.
    over: f32,
    more: f32,
}

/// The middle of the ball as it is drawn.
pub fn middle(w: &World) -> Option<Vec3> {
    let (tug, ball) = w.tug.as_ref().map(|t| (t, t.shown()))?;
    Some(at(w.road, ball.x, RADIUS + tug.height(w.tick as f32), ball.s))
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much further up from `rise` a camera has to be, `reach` away from `pivot` in the direction `back`, to see past the ball.
fn past(ball: Vec3, back: Vec3, rise: f32, reach: f32) -> f32 {
    let far = ball.length().max(0.01);
    // Between these two angles the ball is in the way.
    let (a, b) = (ball.dot(back) / far, ball.y / far);
    let share = (1.0 - ((RADIUS + 0.3) / far).min(0.98).powi(2)).sqrt() / a.hypot(b).max(0.01);
    if share >= 1.0 {
        return 0.0;
    }
    let (middle, half) = (b.atan2(a), share.acos());
    // It begins a little before, and doesn't matter for a ball behind the camera.
    let blocks = smooth((rise - (middle - half) + 0.25) / 0.25) * ((reach + RADIUS + 1.0 - far) / 3.0).clamp(0.0, 1.0);
    ((middle + half).min(STEEPEST) - rise).max(0.0) * blocks
}

impl Crane {
    /// The camera and what it looks at, for one that would be at `eye` and circles around `pivot`. Only whoever pushes has to
    /// look over it.
    pub fn lift(&mut self, ball: Vec3, pivot: Vec3, (eye, aim): (Vec3, Vec3), drives: bool, dt: f32) -> (Vec3, Vec3) {
        let (off, ball) = (eye - pivot, ball - pivot);
        let back = off.with_y(0.0).normalize_or(Vec3::Z);
        let (rise, reach) = (off.y.atan2(off.with_y(0.0).length()), off.length());
        let step = 1.0 - (-QUICK * dt).exp();
        let near = if drives { smooth((NEAR.1 - ball.length()) / (NEAR.1 - NEAR.0)) } else { 0.0 };
        self.over += (near - self.over) * step;
        let (rise, reach) = (rise + (OVER.0 - rise).max(0.0) * self.over, reach + (OVER.1 - reach).max(0.0) * self.over);
        self.more += (past(ball, back, rise, reach) - self.more) * step;
        let up = (rise + self.more).min(STEEPEST.max(rise));
        let eye = pivot + (back * up.cos() + Vec3::Y * up.sin()) * reach;
        // From up there the car would be below the picture.
        let down = (self.over * 0.2 + self.more * 1.4).min(0.85);
        (eye, aim.lerp(pivot, down))
    }
}

/// The nearest place to `eye` that isn't in the ball. Whoever is low goes aside, and not into the road.
pub fn outside(ball: Vec3, eye: Vec3, on_board: bool) -> Vec3 {
    let room = RADIUS + if on_board { ROOM.1 } else { ROOM.0 };
    let off = eye - ball;
    if off.length_squared() >= room * room {
        eye
    } else if off.y > 0.0 {
        ball + off.normalize_or(Vec3::Y) * room
    } else {
        eye.with_x(ball.x).with_z(ball.z) + off.with_y(0.0).normalize_or(Vec3::X) * (room * room - off.y * off.y).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ball rolls over and past the car from every side: the camera has to stay out of it, see the car and not jump.
    #[test]
    fn the_camera_stays_out_of_the_ball_and_sees_the_car() {
        let (pivot, dt) = (Vec3::Y * 0.9, 1.0 / 60.0);
        let usual = (Vec3::new(0.0, 2.35, 5.6), Vec3::new(0.0, 1.45, -14.0));
        let (mut nearest, mut fastest) = (f32::MAX, 0.0_f32);
        for turn in 0..12 {
            for aside in [0.0, 0.6, 1.5, 3.0, 4.5] {
                let way = Quat::from_rotation_y(turn as f32 / 12.0 * std::f32::consts::TAU);
                let (mut crane, mut last) = (Crane::default(), None::<Vec3>);
                for i in 0..500 {
                    // 8 m/s, and no nearer than a car lets it come.
                    let along = -33.0 + i as f32 * 8.0 * dt;
                    let ball = way * Vec3::new(aside + (4.6 - along.abs()).max(0.0), RADIUS, along);
                    let (eye, _) = crane.lift(ball, pivot, usual, true, dt);
                    let eye = outside(ball, eye, false);
                    nearest = nearest.min(eye.distance(ball) - RADIUS);
                    fastest = fastest.max(last.map_or(0.0, |l| l.distance(eye) / dt));
                    last = Some(eye);
                }
            }
            // Lying still right against the car: there is a clear view of it from wherever the camera came to rest.
            let ball = Quat::from_rotation_y(turn as f32 / 12.0 * std::f32::consts::TAU) * Vec3::new(0.0, RADIUS, 4.6);
            let mut crane = Crane::default();
            let (eye, aim) = (0..300).map(|_| crane.lift(ball, pivot, usual, true, dt)).last().unwrap();
            let line = (pivot - eye).normalize();
            let along = (ball - eye).dot(line).clamp(0.0, eye.distance(pivot));
            assert!((eye + line * along).distance(ball) > RADIUS, "the ball hides the car at {turn}, eye {eye}");
            let low = line.angle_between((aim - eye).normalize()).to_degrees();
            assert!(low < 24.0, "the car is {low:.0} degrees below the middle of the picture at {turn}");
        }
        println!("nearest {nearest:.2} m, fastest {fastest:.1} m/s");
        assert!(nearest > 0.55 && fastest < 30.0, "nearest {nearest:.2} m, fastest {fastest:.1} m/s");
    }
}
