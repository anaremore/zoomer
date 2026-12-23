//! The computer at the wheel in mini golf: behind the menus, for whoever lets it drive, and in tests.
//! It plays like somebody who holds the button that puts the car behind the ball, and drives on. The
//! bots of matches are much better at this, see `server/src/bots/putt`.

use sim::{Input, Phase, World};

#[derive(Default)]
pub struct Caddie {
    /// The ball lay here when it last asked to be put behind it.
    asked: Option<(f32, f32)>,
}

impl Caddie {
    pub fn press(&mut self, w: &World) -> Input {
        let stop = Input { brake: if w.car.speed > 0.5 { 1.0 } else { 0.0 }, ..Input::default() };
        let Some(round) = w.putt.filter(|r| !r.done && w.phase == Phase::Playing) else {
            self.asked = None;
            return Input::default();
        };
        if let Some(walker) = &w.foot {
            // Somebody left it standing on the course.
            let (dx, ds) = (w.car.x - walker.x, w.car.s - walker.s);
            let away = dx.hypot(ds).max(1.0);
            return Input { walk: (dx / away, ds / away), run: true, door: w.tick.is_multiple_of(60), ..Input::default() };
        }
        let ball = w.ball;
        let at = (ball.pos.x, ball.pos.s);
        let (dx, ds) = (at.0 - w.car.x, at.1 - w.car.s);
        let (away, line) = (dx.hypot(ds), sim::wrap(dx.atan2(ds) - w.car.yaw));
        if ball.vel.x.hypot(ball.vel.s) > 0.2 || w.crashed > 0.0 {
            self.asked = None;
            return stop;
        }
        let aim = round.map().aim(at);
        let (tx, ts) = (aim.0 - at.0, aim.1 - at.1);
        let off = sim::wrap(tx.atan2(ts) - w.car.yaw);
        let asked = self.asked.is_some_and(|a| (a.0 - at.0).hypot(a.1 - at.1) < 0.5);
        if line.abs() > 0.5 || away > 25.0 || !asked && off.abs() > 0.2 {
            if w.fixing >= 1.0 {
                self.asked = Some(at);
            }
            return Input { fix: w.fixing < 1.0, ..stop };
        }
        // As fast as takes the ball there and a little further, and a little harder every time.
        let far = tx.hypot(ts) + 4.0 + (round.card[round.hole] % 4) as f32 * 4.0;
        let wanted = (far / 2.0).powf(2.0 / 3.0).min(18.0);
        let lead = if away > 6.0 { off * 0.5 } else { 0.0 };
        let steer = ((line - lead) * 3.0).clamp(-1.0, 1.0);
        let pedal = (wanted - w.car.speed) * 0.8;
        Input { steer, throttle: pedal.clamp(0.0, 1.0), brake: (-pedal - 1.0).clamp(0.0, 1.0), boost: wanted - w.car.speed > 4.0, ..Input::default() }
    }
}
