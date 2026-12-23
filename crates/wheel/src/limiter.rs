//! Last line of defence between game code and the motor. Pure, so it can be tested.

/// The most that can be asked for, as a fraction of the motor's full strength. Only the wheels we know
/// go this far: Logitech's G29, G920 and G923 are made to run at full strength, about 2 Nm.
pub const MAX_FORCE: f32 = 1.0;
/// The limit for every other wheel. Some have motors ten times as strong, which can hurt.
pub const UNKNOWN_FORCE: f32 = 0.4;
/// Seconds from nothing to the limit, at the least.
const RISE: f32 = 0.1;
/// Force fades out between these wheel speeds, so it can't whip round hands-free.
pub const FADE_START_DEG_PER_SEC: f32 = 500.0;
pub const FADE_END_DEG_PER_SEC: f32 = 1000.0;

pub struct Limiter {
    last: f32,
    limit: f32,
}

impl Limiter {
    /// `known`: whether it is one of the wheels that may use all of `MAX_FORCE`.
    pub fn new(known: bool) -> Self {
        Limiter { last: 0.0, limit: if known { MAX_FORCE } else { UNKNOWN_FORCE } }
    }

    /// `request` is -1..1, or `None` when force must be off right now.
    pub fn step(&mut self, request: Option<f32>, wheel_speed: f32, dt: f32) -> f32 {
        let Some(request) = request.filter(|r| r.is_finite() && wheel_speed.is_finite()) else {
            self.last = 0.0;
            return 0.0;
        };
        let fade = 1.0
            - ((wheel_speed.abs() - FADE_START_DEG_PER_SEC)
                / (FADE_END_DEG_PER_SEC - FADE_START_DEG_PER_SEC))
                .clamp(0.0, 1.0);
        let target = request.clamp(-self.limit, self.limit) * fade;
        // Cap dt so a stall can't turn into one big jump.
        let step = self.limit / RISE * dt.clamp(0.0, 0.02);
        // Reducing force is always safe, so only growth is rate limited.
        let from = if target * self.last < 0.0 { 0.0 } else { self.last };
        self.last = if target.abs() <= from.abs() {
            target
        } else {
            from + (target - from).clamp(-step, step)
        };
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(l: &mut Limiter, request: f32, speed: f32) -> f32 {
        (0..1000).map(|_| l.step(Some(request), speed, 0.002)).last().unwrap()
    }

    #[test]
    fn never_exceeds_hard_limit() {
        for (known, limit) in [(true, MAX_FORCE), (false, UNKNOWN_FORCE)] {
            let mut l = Limiter::new(known);
            assert_eq!(settle(&mut l, 50.0, 0.0), limit);
            assert_eq!(settle(&mut l, -50.0, 0.0), -limit);
        }
    }

    #[test]
    fn rises_gradually_even_after_a_stall_or_reversal() {
        let mut l = Limiter::new(false);
        assert!(l.step(Some(1.0), 0.0, 0.002) <= 0.0081);
        let mut l = Limiter::new(false);
        assert!(l.step(Some(1.0), 0.0, 10.0) <= 0.081);
        settle(&mut l, 1.0, 0.0);
        let reversed = l.step(Some(-1.0), 0.0, 0.002);
        assert!((-0.0081..=0.0).contains(&reversed));
    }

    #[test]
    fn cuts_immediately_and_ramps_again() {
        let mut l = Limiter::new(false);
        settle(&mut l, 1.0, 0.0);
        assert_eq!(l.step(None, 0.0, 0.002), 0.0);
        assert!(l.step(Some(1.0), 0.0, 0.002) <= 0.0081);
    }

    #[test]
    fn rejects_nan_and_infinity() {
        let mut l = Limiter::new(false);
        settle(&mut l, 1.0, 0.0);
        assert_eq!(l.step(Some(f32::NAN), 0.0, 0.002), 0.0);
        assert_eq!(l.step(Some(f32::INFINITY), 0.0, 0.002), 0.0);
        assert_eq!(l.step(Some(0.1), f32::NAN, 0.002), 0.0);
    }

    #[test]
    fn fades_out_when_wheel_spins_fast() {
        let mut l = Limiter::new(false);
        assert_eq!(settle(&mut l, 1.0, FADE_END_DEG_PER_SEC), 0.0);
        assert_eq!(settle(&mut l, 1.0, -FADE_END_DEG_PER_SEC), 0.0);
    }
}
