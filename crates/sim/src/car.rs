//! How the player's car drives: two axles on tires that slip, weight that shifts
//! between them, rear-wheel drive through a gearbox, and brakes.
//!
//! Slides are not a special mode. The back steps out when the rear tires are asked
//! for more than they can give, whether by power, the handbrake, lifting off or a
//! flick of the wheel, and it comes back when they get their grip back.

use crate::{damage::Limp, *};
use std::f32::consts::PI;

pub const TOP_GEAR: i8 = 6;
/// Speed at the red line in each gear, as a share of the car's top speed.
pub(crate) const GEARS: [f32; 6] = [0.22, 0.36, 0.52, 0.69, 0.87, 1.12];
const REVERSE: f32 = 14.0;
/// Seconds without drive while changing gear.
const SHIFT_SECONDS: f32 = 0.11;
/// The front wheels turn this far, in radians.
pub const LOCK: f32 = 0.62;
const G: f32 = 9.81;

/// Share of its grip a tire gives at a slip angle: a steep rise, a peak, then a
/// gentle fall, which is what makes slides catchable.
fn tire(slip: f32, stiffness: f32) -> f32 {
    (1.45 * (stiffness * slip).arctangent()).sine()
}
/// The back tires are stiffer, so the car runs straight by itself at speed.
const FRONT: f32 = 12.0;
const REAR: f32 = 19.0;
/// Slip angles where they grip best: 9 and 6 degrees.
const FRONT_PEAK: f32 = 0.157;
const REAR_PEAK: f32 = 0.099;

#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub kind: CarKind,
    pub x: f32,
    pub s: f32,
    /// Negative when rolling backwards.
    pub speed: f32,
    /// Direction of travel in radians: 0 is straight down the road, positive is
    /// right, and pi is back the way you came.
    pub yaw: f32,
    /// How far the body points away from the way it is moving, in radians.
    /// Positive when the nose points right.
    pub drift: f32,
    /// How fast the body is turning, rad/s.
    pub spin: f32,
    /// -1 is reverse, 0 neutral.
    pub gear: i8,
    /// Engine speed as a share of the red line.
    pub revs: f32,
    /// Seconds left of a gear change.
    pub(crate) shifting: f32,
    /// The driver put it in reverse, instead of the gearbox doing so on the brake.
    pub(crate) chosen: bool,
    /// Angle of the front wheels, positive to the right.
    pub steered: f32,
    /// 0..1, how much of the front tires' grip is in use.
    pub grip_used: f32,
    /// 0..1, how much the rear tires are sliding or spinning.
    pub wheelspin: f32,
    /// Acceleration of the body, forward and to the right, m/s^2.
    pub pull: (f32, f32),
    pub boosting: bool,
    /// Launch control, 0..1. Builds while holding the handbrake on the gas at a
    /// standstill, and gives perfect traction for a moment when it is let go.
    pub launch: f32,
    /// Its way down into the hole.
    pub fall: Fall,
    /// What is broken on it.
    pub damage: Damage,
    /// Seconds it has been going with something broken. See `Damage::limp`.
    pub(crate) ailing: f32,
    /// The engine misses a beat, or the drivetrain slips, right now.
    pub misfiring: bool,
    pub slipping: bool,
}

impl Car {
    pub fn new(kind: CarKind) -> Self {
        Self {
            kind,
            fall: Fall::default(),
            x: TEE_X,
            s: GRID,
            speed: 0.0,
            yaw: 0.0,
            drift: 0.0,
            spin: 0.0,
            gear: 1,
            revs: 0.0,
            shifting: 0.0,
            chosen: false,
            steered: 0.0,
            grip_used: 0.0,
            wheelspin: 0.0,
            pull: (0.0, 0.0),
            boosting: false,
            launch: 0.0,
            damage: Damage::default(),
            ailing: 0.0,
            misfiring: false,
            slipping: false,
        }
    }

    pub fn velocity_x(&self) -> f32 {
        self.speed * self.yaw.sine()
    }

    /// Speed down the road, negative when coming back.
    pub fn velocity_s(&self) -> f32 {
        self.speed * self.yaw.cosine()
    }

    /// Which way the body points.
    pub fn heading(&self) -> f32 {
        self.yaw + self.drift
    }

    /// Off the asphalt: gravel, sand, or the planks of the boardwalk.
    pub fn on_rough(&self, road: Road) -> bool {
        road.under(self.x, self.s, self.kind.spec().half_width) != Ground::Road
    }

    /// Half the space it takes up across and along the road. A little less than
    /// the true corners when turned, in the player's favor.
    pub(crate) fn extent(&self, spec: &CarSpec) -> (f32, f32) {
        let (sin, cos) = (self.heading().sine().abs() * 0.8, self.heading().cosine().abs());
        (spec.half_width * cos + spec.half_length * sin, spec.half_length * cos + spec.half_width * sin)
    }

    pub fn is_drifting(&self) -> bool {
        self.speed > 8.0 && self.drift.abs() > 0.14
    }

    /// The most the steering help turns the front wheels at this speed.
    fn useful_lock(&self, spec: &CarSpec) -> f32 {
        let base = spec.half_length * 1.24;
        let speed = self.speed.abs();
        ((base * spec.grip / (speed * speed).max(1.0)).arctangent() + FRONT_PEAK * 1.05).min(LOCK)
    }

    /// Steering input that settles into turning at `rate` rad/s.
    pub(crate) fn steer_for(&self, rate: f32, weather: Weather) -> f32 {
        let spec = weather.on(self.kind.spec());
        let speed = self.speed.max(3.0);
        let share = (rate * speed / spec.grip).clamp(-0.93, 0.93);
        let slip = (share.arcsine() / 1.45).tangent() / FRONT;
        let angle = (rate * spec.half_length * 1.24 / speed).arctangent() + slip * 0.6;
        ((angle + (rate - self.spin) * 0.03) / self.useful_lock(&spec)).clamp(-1.0, 1.0)
    }

    /// Forward and sideways speed of the body.
    fn split(&self) -> (f32, f32) {
        let (sin, cos) = self.drift.sine_cosine();
        (self.speed * cos, -self.speed * sin)
    }

    /// Sets the motion from which way the body points and its forward and sideways speed.
    fn set_motion(&mut self, heading: f32, forward: f32, side: f32) {
        let way = if forward < 0.0 { -1.0 } else { 1.0 };
        self.speed = forward.long_side(side) * way;
        // Barely moving, there is no telling a direction of travel.
        let angle = (side * way).angle_over(forward.abs().max(0.3));
        self.yaw = wrap(heading + angle);
        self.drift = wrap(heading - self.yaw);
    }

    pub fn body(&self) -> Body {
        let spec = self.kind.spec();
        Body {
            x: self.x,
            y: self.fall.y,
            s: self.s,
            yaw: self.heading(),
            vx: self.velocity_x(),
            vs: self.velocity_s(),
            spin: self.spin,
            half_width: spec.half_width,
            half_length: spec.half_length,
            mass: spec.mass * PLAYER_WEIGHT,
        }
    }

    /// Carries on from how a collision left the body.
    pub(crate) fn take(&mut self, b: &Body) {
        let (sin, cos) = self.heading().sine_cosine();
        (self.x, self.s) = (b.x, b.s);
        // Only part of the spin, so a knock can still be caught.
        self.spin = (self.spin + (b.spin - self.spin) * 0.6).clamp(-7.0, 7.0);
        self.set_motion(self.heading(), b.vx * sin + b.vs * cos, b.vx * cos - b.vs * sin);
    }

    /// Revs in a gear at a forward speed.
    fn revs_in(&self, gear: i8, forward: f32, top: f32) -> f32 {
        match gear {
            0 => 0.0,
            -1 => -forward / REVERSE,
            g => forward / (GEARS[g as usize - 1] * top),
        }
    }

    /// Picks the gear, and says what the gas and brake pedals mean in it.
    fn gearbox(&mut self, input: Input, forward: f32, top: f32, limp: &Limp, dt: f32) -> (f32, f32) {
        self.shifting = (self.shifting - dt).max(0.0);
        let before = self.gear;
        let (gas, brake) = (input.throttle.clamp(0.0, 1.0), input.brake.clamp(0.0, 1.0));
        let slow = forward.abs() < 4.0;
        let mut pedals = (gas, brake);
        if input.manual {
            if input.shift_up {
                self.gear = match self.gear {
                    -1 if !slow => -1,
                    g => (g + 1).min(limp.top_gear),
                };
            } else if input.shift_down {
                // Refuse gears that would wreck the engine, and reverse at speed.
                let next = self.gear - 1;
                if next >= -1 && (next > 0 || slow) && self.revs_in(next, forward, top) < 1.15 {
                    self.gear = next;
                }
            }
            self.chosen = self.gear < 0;
        } else {
            if input.shift_down && slow {
                (self.gear, self.chosen) = (-1, true);
            } else if input.shift_up && self.gear < 0 {
                (self.gear, self.chosen) = (1, false);
            }
            if self.gear < 0 && !self.chosen {
                // Backing up on the brake: the pedals swap over.
                pedals = (brake, gas);
                if gas > 0.1 && forward > -0.8 {
                    self.gear = 1;
                    pedals = (gas, brake);
                }
            } else if self.gear >= 0 {
                self.gear = self.gear.max(1);
                // Not while sliding backwards at speed: then the brake is a brake.
                if brake > 0.1 && gas < 0.1 && (-4.0..0.3).contains(&forward) && !input.handbrake {
                    (self.gear, self.chosen) = (-1, false);
                    pedals = (brake, gas);
                } else if self.shifting <= 0.0 {
                    // Sideways, the wheels keep turning at road speed.
                    let forward = if self.drift.abs() > 0.3 { self.speed } else { forward };
                    let g = self.gear;
                    let lazy = if gas > 0.7 { 0.98 } else { 0.7 };
                    if g < limp.top_gear && self.revs_in(g, forward, top) > lazy {
                        self.gear += 1;
                    } else if g > 1 && self.revs_in(g - 1, forward, top) < lazy - 0.18 {
                        self.gear -= 1;
                    }
                }
            }
        }
        self.gear = self.gear.min(limp.top_gear);
        if self.gear != before {
            self.shifting = SHIFT_SECONDS * limp.shift;
        }
        pedals
    }

    /// Returns true while the car is held on the line.
    pub(crate) fn launch_control(&mut self, input: Input, dt: f32) -> bool {
        let held = input.handbrake && self.speed.abs() < 1.0;
        if held && input.throttle > 0.5 {
            self.launch = (self.launch + dt / 1.2).min(1.0);
            self.revs = 0.4 + 0.45 * self.launch;
        } else if held || input.throttle < 0.5 {
            self.launch = 0.0;
        } else {
            self.launch = (self.launch - dt / 1.6).max(0.0);
        }
        held
    }

    /// Returns how it hit a barrier while touching one.
    pub(crate) fn step(&mut self, input: Input, boosting: bool, road: Road, harm: Harm, weather: Weather, dt: f32) -> Option<Blow> {
        self.boosting = boosting;
        let spec = weather.on(self.kind.spec());
        let (forward, side) = self.split();
        let held = self.launch_control(input, dt);
        let limp = self.damage.limp(self.ailing, harm);
        self.ailing = if limp == Limp::NONE { 0.0 } else { (self.ailing + dt).wrapped(600.0) };
        (self.misfiring, self.slipping) = (limp.misfire, limp.slip);
        let (gas, brake) = self.gearbox(input, forward, spec.top_speed, &limp, dt);
        let ground = road.under(self.x, self.s, spec.half_width);

        // Where the axles are, and how hard the body is to turn.
        let base = spec.half_length * 1.24;
        let (front, rear) = (base * 0.48, base * 0.52);
        let inertia = (spec.half_length.squared() + spec.half_width.squared()) * 0.36;
        // Speed presses the car down a little, and hard braking or power moves
        // weight from one end to the other.
        let grip = spec.grip * (1.0 + 0.25 * (forward / 80.0).squared()) * ground.grip();
        let shift = (self.pull.0 * spec.height * 0.36 / (base * G)).clamp(-0.22, 0.22);
        let (load_front, load_rear) = (grip * (0.5 - shift) * limp.front, grip * (0.5 + shift) * limp.rear);

        // ------------------------------------------------------- Steering
        let steer = input.steer.clamp(-1.0, 1.0);
        let rolling = forward.abs().max(3.0);
        // Where the front wheels would point if nobody held them.
        let natural = ((side + front * self.spin) / rolling).arctangent() * forward.sign();
        self.steered = if input.raw_steering {
            steer * LOCK * limp.lock
        } else {
            // Turns the wheels as far as the tires can use, measured from the way the
            // car is really going, so countersteer comes in by itself in a slide.
            let slide = if forward > 4.0 {
                natural.sign() * (natural.abs() - 0.05).max(0.0) * 0.95
            } else {
                0.0
            };
            slide + steer * self.useful_lock(&spec) * limp.lock
        };
        if limp.tug != 0.0 {
            // As far as it takes to pull the car that way at this speed.
            let speed = forward.abs().max(8.0);
            self.steered += (limp.tug * (base / (speed * speed) + 0.0018)).clamp(-0.05, 0.05);
        }
        self.steered = self.steered        .clamp(-LOCK, LOCK);

        // ----------------------------------------------------------- Drive
        let top = if boosting { spec.boost_top_speed } else { spec.top_speed };
        let power = spec.push * spec.top_speed * 0.27 * if boosting { 1.45 } else { 1.0 };
        let full = power;
        let power = power * limp.power;
        let revs = self.revs_in(self.gear, forward, spec.top_speed).max(0.0);
        if !held {
            let idle = 0.13 + 0.2 * gas * f32::from(revs < 0.3);
            self.revs += (revs.max(idle) + self.wheelspin * 0.12 + f32::from(limp.slip) * gas * 0.3 - self.revs) * (20.0 * dt).min(1.0);
        }
        let limit = if boosting && self.gear == TOP_GEAR { 1.5 } else { 1.02 };
        let mut drive = 0.0;
        if self.gear != 0 && self.shifting <= 0.0 && !held {
            let reach = if self.gear < 0 { REVERSE } else { GEARS[self.gear as usize - 1] * spec.top_speed };
            let torque = if revs < limit { 1.5 - 0.5 * revs } else { 0.0 };
            let way = f32::from(self.gear.signum());
            let through = if limp.misfire { 0.0 } else if limp.slip { 0.3 } else { 1.0 };
            drive = way * gas * power / reach * torque * through;
            // The engine holds the car back when you lift off.
            drive -= way * (1.0 - gas) * (0.5 + 1.6 * revs) * (3.0 / f32::from(self.gear.abs() + 2))
                * f32::from(forward * way > 0.5);
        }

        // --------------------------------------------------- Tires, per axle
        let settle = (self.speed.abs() / 4.0).min(1.0);
        let toward = |v: f32| (v / 0.5).clamp(-1.0, 1.0);
        let stop = brake * grip * 0.97;
        // How the front contact patch moves, seen along and across the wheel.
        let (sin, cos) = self.steered.sine_cosine();
        let over = side + front * self.spin;
        let slip_front = ((over * cos - forward * sin) / (forward * cos + over * sin).abs().max(3.0)).arctangent();
        let slip_rear = ((side - rear * self.spin) / rolling).arctangent();
        // Brakes are strongest at the front, and never quite lock.
        let along_front = -toward(forward) * (stop * 0.62).min(load_front * 0.92);
        let across_front =
            -tire(slip_front, FRONT) * (load_front.squared() - along_front.squared()).max(0.0).sqrt();

        // The back is a touch grippier, less so on cars built to slide.
        let hold = load_rear * (1.17 - 0.09 * spec.slide) * (1.0 + 0.5 * self.launch);
        let asked = drive - toward(forward) * (stop * 0.38).min(load_rear * 0.9);
        let (along_rear, across_rear, spinning) = if input.handbrake && !held {
            // Locked: it drags straight back against wherever it is sliding.
            let across = side - rear * self.spin;
            let size = forward.long_side(across).max(1.0);
            // Whipped round, they skid more easily, or grippy cars would stop halfway.
            let whip = steer.abs() * ((20.0 - self.speed.abs()) / 10.0).clamp(0.0, 1.0);
            let drag = hold * 0.6 * (1.0 - 0.6 * whip);
            (-forward / size * drag, -across / size * drag, 1.0)
        } else if asked.abs() > hold {
            // Spinning up: less push, and little left to hold it sideways.
            let over = ((asked.abs() - hold) / hold).min(1.0);
            let left = 0.74 - 0.2 * over;
            (asked.sign() * hold * (0.92 - 0.12 * over), -tire(slip_rear, REAR) * hold * left, over)
        } else {
            let spare = (1.0 - (asked / hold).squared()).sqrt().max(0.5);
            (asked, -tire(slip_rear, REAR) * hold * spare, 0.0)
        };
        let sliding = ((slip_rear.abs() - REAR_PEAK) / 0.3).clamp(0.0, 1.0) * settle;
        let want = f32::max(spinning, sliding);
        self.wheelspin += (want - self.wheelspin) * (18.0 * dt).min(1.0);
        self.grip_used = (slip_front.abs() / FRONT_PEAK * settle).min(1.0);

        // ------------------------------------------------------------ Body
        let drag = full * 0.93 / top.cubed() * forward * forward.abs() + toward(forward) * (0.15 + limp.drag);
        // Going downhill helps up to the top speed, and the wind takes the rest.
        let hill = G * road.climb(self.s);
        let (across_hill, up_hill) = self.heading().sine_cosine();
        let helps = hill * up_hill * self.speed < 0.0;
        let hill = if helps && self.speed.abs() > spec.boost_top_speed { 0.0 } else { hill };
        let mut push = along_rear + along_front * cos - across_front * sin - drag - hill * up_hill;
        push -= toward(forward) * ground.drag(forward.abs());
        let sideways = across_rear + across_front * cos + along_front * sin + hill * across_hill;
        let mut turn = (front * (across_front * cos + along_front * sin) - rear * across_rear) / inertia;
        // Speed is negative once the car has come more than halfway round.
        let pace = self.speed.abs();
        if input.handbrake && pace > 2.0 {
            // Whips the car round in the width of a road, all the way for as long as the
            // wheel is held over. Long cars take longer, and at speed it only starts a slide.
            let share = ((42.0 - pace) / 18.0).clamp(0.0, 1.0);
            let rate = steer * 4.6 * (2.2 / spec.half_length).sqrt().min(1.0);
            turn += (rate - self.spin) * 6.0 * share * steer.abs();
        } else if !input.raw_steering && forward > 4.0 {
            // The same help keeps a slide from turning into a spin: the further round
            // it is, the harder it is to turn further. Past the point of no return it
            // lets the car come round instead of leaving it hanging sideways.
            let more = (self.drift.abs() - 0.35).max(0.0);
            let caught = ((1.15 - self.drift.abs()) / 0.3).clamp(0.0, 1.0);
            if self.spin * self.drift > 0.0 {
                turn -= self.spin * more * 22.0 * caught;
            }
        } else if !input.raw_steering && self.gear > 0 {
            // Slow, or facing back the way it came: stops turning when the wheel is
            // let go, so the gas pulls it straight away.
            turn -= self.spin * 9.0 * (1.0 - steer.abs());
        }
        self.pull.0 += (push - self.pull.0) * (12.0 * dt).min(1.0);
        self.pull.1 += (sideways - self.pull.1) * (12.0 * dt).min(1.0);

        let mut spin = self.spin + turn * dt;
        let mut next = forward + (push + side * self.spin) * dt;
        let mut slide = side + (sideways - forward * self.spin) * dt;
        // Brakes and drag stop a car; they never push it backwards.
        if next * forward < 0.0 && drive * next <= 0.0 {
            next = 0.0;
        }
        if held {
            next = 0.0;
        }
        // At walking pace the wheels simply roll where they point.
        let pace = self.speed.abs() / if input.handbrake && !held { 2.0 } else { 4.0 };
        let walking = 1.0 - pace.min(1.0);
        let rolled = forward * self.steered.tangent() / base;
        let ease = walking * (12.0 * dt).min(1.0);
        spin += (rolled - spin) * ease;
        slide += (rolled * rear - slide) * ease;

        // Headings are measured from the road, so its own turning counts against them.
        let bend = road.curvature(self.s);
        let heading = self.heading();
        let along = self.velocity_s() / (1.0 - bend * self.x);
        self.set_motion(wrap(heading + (spin - bend * along) * dt), next, slide);
        self.spin = spin.clamp(-7.0, 7.0);

        self.x += self.velocity_x() * dt;
        self.s += self.velocity_s() / (1.0 - bend * self.x) * dt;
        self.s = self.s.clamp(ROAD_START, COURSE_LENGTH + 500.0);
        let mut body = self.body();
        let (lost, at) = body.off_walls(road)?;
        self.take(&body);
        // Bodywork drags along a barrier, which also straightens the car out.
        let way = if self.heading().cosine() < 0.0 { PI } else { 0.0 };
        let wall = road.wall(self.x, self.s).1;
        let off = wrap(self.heading() - wall - way);
        if self.speed > 6.0 && off.abs() < 0.5 && off * way.cosine() * self.x > 0.0 {
            self.spin -= (off * 9.0 + self.spin * 4.0) * dt;
        }
        let (sin, cos) = wall.sine_cosine();
        Some(Blow::on(&body, lost, at, (self.x.sign() * cos, -self.x.sign() * sin)))
    }
}
