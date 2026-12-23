//! How the player's car drives: two axles on tires that slip, weight that moves about on
//! springs, rear-wheel drive through a gearbox and a differential, and brakes.
//!
//! Slides are not a special mode. A tire has so much grip, which it spends on pulling,
//! braking and cornering together, in proportion to how it slips each way. The back steps
//! out when that is asked too much of it, by power, the handbrake, lifting off, a gear
//! change or a flick of the wheel, and what happens then follows from the same few lines.
//!
//! What differs from car to car is in `garage.rs`, with what each number does. What all
//! cars share is right below.

use crate::{damage::Limp, *};
use std::f32::consts::PI;

pub const TOP_GEAR: i8 = 6;
/// Speed at the red line in each gear, as a share of the car's top speed.
pub(crate) const GEARS: [f32; 6] = [0.22, 0.36, 0.52, 0.69, 0.87, 1.12];
const REVERSE: f32 = 14.0;
/// Below the first speed the handbrake whips the car round, from the second on it is only a
/// brake (m/s).
const WHIP: (f32, f32) = (14.0, 24.0);
/// Seconds without drive while changing gear.
const SHIFT_SECONDS: f32 = 0.11;
/// The front wheels turn this far, in radians.
pub const LOCK: f32 = 0.66;
/// How much of that a steering wheel gives in proportion. The rest comes on towards the
/// end, so that it is calm around the middle and quick enough to catch a slide. Nothing
/// else ever changes the way from the wheel to the road.
const DIRECT: f32 = 0.42;
/// How much less than the best angle keys and thumbs can ask of the front tires at speed.
/// More is calmer, and costs a little grip.
const CAREFUL: f32 = 0.4;
pub(crate) const G: f32 = 9.81;

/// How far a tire slips where it grips best, sideways as well as spinning: the tangent of
/// 7 and 6.5 degrees. Lower is sharper. The back needs less, so the car runs straight by itself.
const FRONT_SLIP: f32 = 0.13;
const REAR_SLIP: f32 = 0.09;
/// Past the best, half of what a sliding tire loses is gone after this many times as much
/// slip again. Higher lets go more gently.
const LETS_GO: f32 = 2.0;
/// Of the front tires, once they slide: see `CarSpec::hold`.
const FRONT_HOLD: f32 = 0.88;
/// What a tire loses in grip for every share of extra weight on it. Two tires with
/// the same load hold more than one that carries it all, so leaning costs grip.
const LOAD: f32 = 0.09;
/// How high the weight sits, as a share of the car's height.
const MIDDLE: f32 = 0.32;
/// How the springs settle: 1 would be without swinging over.
const DAMPING: f32 = 0.65;
/// Weight of all that turns with the back wheels, as a share of the car's: with the engine,
/// and with the clutch pressed. More makes them spin up more slowly.
const TURNING: f32 = 0.16;
const LOOSE: f32 = 0.05;
/// How much of the difference in speed a gear change sends to the back wheels, when the
/// driver does it and when the gearbox does.
const KICK: [f32; 2] = [0.40, 0.12];

/// Share of its grip a tire gives, by its slip as a share of the best one.
fn tire(slip: f32, hold: f32) -> f32 {
    if slip < 1.0 {
        slip * (3.0 - 3.0 * slip + slip * slip)
    } else {
        hold + (1.0 - hold) / (1.0 + ((slip - 1.0) / LETS_GO).squared())
    }
}

/// The slip at which a tire gives this share of its grip, below the best one.
fn slip_for(share: f32) -> f32 {
    1.0 - (1.0 - share).max(0.0).cube_root()
}

/// How much a driver is helped in a slide. None of these steer or brake for anybody.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Help {
    /// A slide builds up a little more slowly than it would.
    #[default]
    Normal,
    /// Much more slowly, and the engine holds back when the wheels spin.
    Relaxed,
    /// Nothing but tires and weight.
    Sim,
}

impl Help {
    pub const ALL: [Self; 3] = [Self::Normal, Self::Relaxed, Self::Sim];

    /// How hard it slows down the swing of a slide, 1/s.
    fn calm(self) -> f32 {
        [3.0, 8.0, 0.0][self as usize]
    }

    /// The front wheels of a real car turn to where it is going by themselves, and the driver
    /// lets the steering wheel slip through the hands. That is what makes a slide possible to
    /// hold. This much of it happens here: with thumbs and keys, which feel nothing of it,
    /// and with a steering wheel, which can only pull a little.
    fn follow(self, wheel: bool) -> f32 {
        if wheel { [0.35, 0.70, 0.0][self as usize] } else { [0.70, 0.92, 0.60][self as usize] }
    }
}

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
    /// 0..1, how far the front tires slip, where 1 is as far as does any good.
    pub grip_used: f32,
    /// 0..1, how much the rear tires are sliding or spinning. Starts just before they let go.
    pub wheelspin: f32,
    /// How much faster the back tires turn than the road goes by, m/s.
    pub spun: f32,
    /// How the body leans on its springs, as the acceleration it leans for: forward and to
    /// the right, m/s^2. The weight on the tires goes by this, and so does what one sees.
    pub pull: (f32, f32),
    /// How fast that changes.
    pub(crate) sway: (f32, f32),
    /// What the front tires do to a steering wheel, positive to the right. About 0.55 at
    /// most: it goes light just before they let go.
    pub align: f32,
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
    /// How a bike is balanced. Nothing on four wheels has one: see `bike.rs`.
    pub(crate) bike: Option<Balance>,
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
            spun: 0.0,
            pull: (0.0, 0.0),
            sway: (0.0, 0.0),
            align: 0.0,
            boosting: false,
            launch: 0.0,
            damage: Damage::default(),
            ailing: 0.0,
            misfiring: false,
            slipping: false,
            bike: None,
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

    /// Meters between the axles, and from the middle of the weight to each of them.
    fn axles(spec: &CarSpec) -> (f32, f32, f32) {
        let base = spec.half_length * 1.24;
        (base, base * (1.0 - spec.front), base * spec.front)
    }

    /// Where the front wheels would point if nobody held them: the way they are going.
    pub fn natural(&self) -> f32 {
        let (forward, side) = self.split();
        let front = Self::axles(&self.kind.spec()).1;
        ((side + front * self.spin) / forward.abs().max(3.0)).arctangent() * forward.sign()
    }

    /// How far the front wheels go by themselves in a slide. Nothing at all before one: a
    /// steering wheel only gets help once the car is well sideways.
    fn follows(&self, input: &Input) -> f32 {
        if self.speed * self.drift.cosine() < 4.0 {
            return 0.0;
        }
        let natural = self.natural();
        let from = if input.raw_steering { 0.09 } else { 0.04 };
        natural.sign() * (natural.abs() - from).max(0.0) * input.help.follow(input.raw_steering)
    }

    /// Without a steering wheel, how far the player can turn the front wheels: as far as the
    /// tires can use at this speed, and against a slide all the way.
    fn useful(&self, spec: &CarSpec, own: f32, steer: f32) -> f32 {
        let base = spec.half_length * 1.24;
        let speed = self.speed.abs();
        // The last of the grip takes a lot of angle, and upsets the car at speed.
        let slip = FRONT_SLIP * (1.0 - CAREFUL * ((speed - 12.0) / 25.0).clamp(0.0, 1.0));
        let useful = (base * spec.grip / (speed * speed).max(1.0)).arctangent() + slip;
        let against = if own * steer > 0.0 { (self.natural() - own).abs() } else { 0.0 };
        (useful + against).min(LOCK)
    }

    /// The angle of the front wheels for this input.
    fn steering(&self, input: &Input, spec: &CarSpec, lock: f32) -> f32 {
        let steer = input.steer.clamp(-1.0, 1.0);
        let own = self.follows(input);
        if input.raw_steering {
            return own + LOCK * lock * steer * (DIRECT + (1.0 - DIRECT) * steer * steer);
        }
        own + steer * self.useful(spec, own, steer) * lock
    }

    /// Turns the front wheels while waiting on the grid.
    pub(crate) fn point(&mut self, input: &Input) {
        if self.kind.is_bike() {
            self.steered = input.steer.clamp(-1.0, 1.0) * LOCK;
            return;
        }
        self.steered = self.steering(input, &self.kind.spec(), 1.0);
    }

    /// The `steer` that points the front wheels at an angle, with the rest of this input.
    pub fn steer_to(&self, angle: f32, input: &Input, weather: Weather) -> f32 {
        let own = self.follows(input);
        let angle = angle - own;
        if !input.raw_steering {
            let spec = weather.on(self.kind.spec());
            return (angle / self.useful(&spec, own, angle)).clamp(-1.0, 1.0);
        }
        let share = (angle / LOCK).clamp(-1.0, 1.0);
        // Newton's method. The curve only ever gets steeper, so it always arrives.
        let mut steer = share.sign();
        for _ in 0..6 {
            let square = steer * steer;
            let off = steer * (DIRECT + (1.0 - DIRECT) * square) - share;
            steer -= off / (DIRECT + 3.0 * (1.0 - DIRECT) * square);
        }
        steer.clamp(-1.0, 1.0)
    }

    /// Steering input that settles into turning at `rate` rad/s.
    pub(crate) fn steer_for(&self, rate: f32, weather: Weather) -> f32 {
        let spec = weather.on(self.kind.spec());
        if let Some(cycle) = spec.cycle {
            return self.lean_for(&cycle, &spec, rate);
        }
        let speed = self.speed.max(3.0);
        let share = (rate * speed / spec.grip).clamp(-0.93, 0.93);
        let front = slip_for(share.abs()) * FRONT_SLIP * share.sign();
        let angle = (rate * spec.half_length * 1.24 / speed).arctangent() + front * 0.7 + (rate - self.spin) * 0.03;
        let most = self.useful(&spec, 0.0, 0.0);
        (angle / most).clamp(-1.0, 1.0)
    }

    /// Forward and sideways speed of the body.
    pub(crate) fn split(&self) -> (f32, f32) {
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
                    // In a slide the wheels turn faster than the car goes. It changes up when they
                    // run out of revs, but not on wheelspin alone, and is slow to change back.
                    let slides = self.speed > 8.0 && self.drift.abs() > 0.2;
                    let g = self.gear;
                    let (up, down) = if slides { (0.98, 0.66) } else if gas > 0.7 { (0.98, 0.80) } else { (0.7, 0.52) };
                    let wheels = forward + self.spun;
                    let (high, low) = if slides { (wheels, self.speed.max(wheels * 0.8)) } else { (forward, forward) };
                    let enough = !slides || self.revs_in(g, self.speed, top) > 0.62;
                    if g < limp.top_gear && enough && self.revs_in(g, high, top) > up {
                        self.gear += 1;
                    } else if g > 1 && self.revs_in(g - 1, low, top) < down {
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
        if let Some(cycle) = spec.cycle {
            return self.ride(cycle, input, road, harm, weather, dt);
        }
        let (forward, side) = self.split();
        let held = self.launch_control(input, dt);
        let limp = self.damage.limp(self.ailing, harm);
        self.ailing = if limp == Limp::NONE { 0.0 } else { (self.ailing + dt).wrapped(600.0) };
        (self.misfiring, self.slipping) = (limp.misfire, limp.slip);
        let was_shifting = self.shifting > 0.0;
        let (gas, brake) = self.gearbox(input, forward, spec.top_speed, &limp, dt);
        let ground = road.under(self.x, self.s, spec.half_width);

        // Where the axles are, and how hard the body is to turn.
        let (base, front, rear) = Self::axles(&spec);
        let inertia = (spec.half_length.squared() + spec.half_width.squared()) * 0.33;
        // What each axle carries, as a share of the car: braking moves weight to the front,
        // power to the back, and leaning from the inner tires to the outer ones.
        // The front and back trade no more than an eighth, or braking in a bend would leave
        // short, tall cars nothing to hold the back with.
        let high = spec.height * MIDDLE;
        let shift = (self.pull.0 * high / (base * G)).clamp(-0.13, 0.13);
        let leaning = (self.pull.1.abs() * high / (spec.half_width * 0.85 * G)).min(0.95);
        // Speed presses the car down a little, mostly at the back.
        let fast = (forward / 80.0).squared();
        let carries = |own: f32, load: f32, wing: f32| {
            let share = (load / own) * (1.0 + leaning * leaning);
            spec.grip * ground.grip() * load * (1.0 + LOAD - LOAD * share) * (1.0 + wing * fast)
        };
        let grip_front = carries(spec.front, spec.front - shift, 0.22) * limp.front;
        let grip_rear = carries(1.0 - spec.front, 1.0 - spec.front + shift, 0.50) * limp.rear * spec.balance
            * (1.0 + 0.5 * self.launch);

        // ------------------------------------------------------- Steering
        self.steered = self.steering(&input, &spec, limp.lock);
        if limp.tug != 0.0 {
            // As far as it takes to pull the car that way at this speed.
            let speed = forward.abs().max(8.0);
            self.steered += (limp.tug * (base / (speed * speed) + 0.0018)).clamp(-0.05, 0.05);
        }
        self.steered = self.steered.clamp(-LOCK, LOCK);

        // ----------------------------------------------------------- Drive
        let top = if boosting { spec.boost_top_speed } else { spec.top_speed };
        let full = spec.push * spec.top_speed * 0.27 * if boosting { 1.45 } else { 1.0 };
        let reach = if self.gear <= 0 { REVERSE } else { GEARS[self.gear as usize - 1] * spec.top_speed };
        let way = f32::from(self.gear.signum());
        // How fast the back tires go, and the engine with them.
        let mut wheel = forward + self.spun;
        let engaged = self.gear != 0 && self.shifting <= 0.0 && !held && !input.handbrake;
        if engaged && was_shifting {
            // The clutch comes in, and pulls the wheels to the speed of the engine.
            let kick = (way * self.revs * reach - wheel) * KICK[usize::from(!input.manual)];
            wheel += kick.clamp(-7.0, 7.0);
        }
        let revs = if self.gear == 0 { 0.0 } else { (way * wheel / reach).max(0.0) };
        if !held {
            let idle = 0.13 + 0.2 * gas * f32::from(revs < 0.3);
            // It takes a moment to slow down for the next gear.
            let quick = if self.shifting > 0.0 { 5.0 } else { 20.0 };
            self.revs += (revs.max(idle) + f32::from(limp.slip) * gas * 0.3 - self.revs) * (quick * dt).min(1.0);
        }
        let limit = if boosting && self.gear == TOP_GEAR { 1.5 } else { 1.02 };
        let mut drive = 0.0;
        if self.gear != 0 && self.shifting <= 0.0 && !held {
            // Strongest low down, and past the red line, on boost, no more power than there is.
            let torque = (1.5 - 0.5 * revs).min(1.0 / revs.max(1.0)) * ((limit + 0.03 - revs) / 0.03).clamp(0.0, 1.0);
            let through = if limp.misfire { 0.0 } else if limp.slip { 0.3 } else { 1.0 };
            // In the low gears it could always spin the wheels. How badly is up to the car.
            // Pulling away the clutch slips instead, or full gas would only burn rubber.
            let punch = spec.punch.min(1.0 + forward.abs() * 0.05) * if boosting { 1.15 } else { 1.0 };
            let most = punch * self.kind.spec().grip * (1.0 - spec.front);
            drive = way * gas * (full * limp.power / reach * torque).min(most) * through;
            // The engine holds the car back when you lift off.
            drive -= way * (1.0 - gas) * (0.5 + 1.8 * revs) * (3.0 / f32::from(self.gear.abs() + 2))
                * f32::from(forward * way > 0.5);
        }
        // Without a lock, the engine only turns the tire with less weight on it once that
        // one lets go, and the car can't be pushed sideways with the gas.
        let open = grip_rear * (1.0 - leaning);
        let wasted = (drive.abs() - open).max(0.0) * (1.0 - spec.diff);
        drive -= wasted * drive.sign();
        if self.launch > 0.0 {
            drive = drive.min(grip_rear * 0.95);
        }
        if input.help == Help::Relaxed && drive * self.spun > 0.0 {
            let much = 1.5 + 0.10 * forward.abs();
            drive *= (2.0 - self.spun.abs() / much).clamp(0.0, 1.0);
        }

        // --------------------------------------------------- Tires, per axle
        let settle = (self.speed.abs() / 4.0).min(1.0);
        let toward = |v: f32| (v / 0.5).clamp(-1.0, 1.0);
        let stop = brake * spec.grip * ground.grip() * (1.0 + 0.25 * fast);
        // How the front contact patch moves, seen along and across the wheel.
        let (sin, cos) = self.steered.sine_cosine();
        let over = side + front * self.spin;
        let (rolls, slips) = (forward * cos + over * sin, over * cos - forward * sin);
        let slip = slips / (rolls.abs().max(5.0) * FRONT_SLIP);
        // Brakes are strongest at the front, and never quite lock. What they take is
        // missing for the corner, and comes back as the driver eases off.
        let along_front = -toward(forward) * (stop * 0.76).min(grip_front * 0.94);
        let spare = (grip_front.squared() - along_front.squared()).max(0.0).sqrt();
        let across_front = -spare * tire(slip.abs(), FRONT_HOLD) * slip.sign();
        self.grip_used = slip.abs().min(1.0) * settle;
        // The tires push behind the point that they turn about, less so the more they
        // slip, and the wheels lean back a little like those of a shopping cart.
        let grips = (1.0 - slip.abs()).max(0.0).cubed();
        let trail = 3.0 * slip.abs() * grips + 0.4 * tire(slip.abs(), FRONT_HOLD);
        self.align = slip.sign() * trail * spare / (spec.grip * spec.front) * settle;

        // The back tires slip along as well as across, and push against both together.
        let across = side - rear * self.spin;
        let locked = input.handbrake && !held;
        if locked {
            wheel -= wheel * (35.0 * dt).min(1.0);
        }
        let pace = forward.abs().max(5.0) * REAR_SLIP;
        let size = (wheel - forward).long_side(across) / pace;
        // Meters a second of slip to force, right now.
        let stiff = grip_rear * if size > 1e-3 { tire(size, spec.hold) / size } else { 3.0 } / pace;
        if !locked {
            // With the brakes on, or slower than the road, the clutch is in.
            let free = self.shifting > 0.0 || self.gear == 0 || wheel.abs() < forward.abs();
            let heavy = if free { LOOSE } else { TURNING };
            let brakes = toward(wheel) * (stop * 0.24).min(grip_rear * 0.75);
            // As if the engine had to turn only the car, or low power would feel lame.
            let turns = drive * (1.0 + heavy) - brakes;
            let before = wheel;
            wheel = (wheel + dt / heavy * (turns + stiff * forward)) / (1.0 + dt / heavy * stiff);
            if before * wheel < 0.0 && drive * wheel <= 0.0 {
                wheel = 0.0;
            }
        }
        let (along_rear, across_rear) = (stiff * (wheel - forward), -stiff * across);
        let sliding = ((size - 0.75) / 2.5).clamp(0.0, 1.0) * settle.max((self.spun.abs() / 4.0).min(1.0));
        let want = if locked { settle } else { sliding.max((wasted / grip_rear).min(0.6)) };
        self.wheelspin += (want - self.wheelspin) * (18.0 * dt).min(1.0);

        // ------------------------------------------------------------ Body
        let drag = full * 1.07 / top.cubed() * forward * forward.abs() + toward(forward) * (0.15 + limp.drag);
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
        if input.handbrake && pace > 2.0 && pace < WHIP.1 {
            // At town speed it whips the car round in the width of a road, for as long as the
            // wheel is held over. Long cars take longer. Any faster it is up to the tires.
            let share = ((WHIP.1 - pace) / (WHIP.1 - WHIP.0)).clamp(0.0, 1.0);
            let steer = input.steer.clamp(-1.0, 1.0);
            let rate = steer * 4.6 * (2.2 / spec.half_length).sqrt().min(1.0);
            turn += (rate - self.spin) * 6.0 * share * steer.abs();
        } else if !input.raw_steering && self.gear > 0 && forward <= 4.0 {
            // Slow, or facing back the way it came: stops turning when the wheel is
            // let go, so the gas pulls it straight away.
            turn -= self.spin * 9.0 * (1.0 - input.steer.abs().min(1.0));
        }
        if forward > 4.0 && !input.handbrake {
            // Slows down how the slide changes, whichever way, and never says how far it goes.
            // Past the point of no return it lets the car come round.
            let much = ((self.drift.abs() - 0.10) / 0.25).clamp(0.0, 1.0) * ((0.95 - self.drift.abs()) / 0.35).clamp(0.0, 1.0);
            turn -= (self.spin - sideways / pace.max(8.0)) * input.help.calm() * much;
        }
        // The body leans on its springs, swings over a little, and comes to rest.
        let springs = |lean: &mut f32, rate: &mut f32, to: f32| {
            *rate += ((to - *lean) * spec.springs - *rate * 2.0 * DAMPING) * spec.springs * dt;
            *lean += *rate * dt;
        };
        springs(&mut self.pull.0, &mut self.sway.0, push);
        springs(&mut self.pull.1, &mut self.sway.1, sideways);

        let mut spin = self.spin + turn * dt;
        let mut next = forward + (push + side * self.spin) * dt;
        let mut slide = side + (sideways - forward * self.spin) * dt;
        // Brakes and drag stop a car; they never push it backwards.
        if next * forward < 0.0 && wheel * next <= 0.0 {
            next = 0.0;
        }
        if held {
            (next, wheel) = (0.0, 0.0);
        }
        self.spun = (wheel - next).clamp(-60.0, 60.0);
        // At walking pace the wheels simply roll where they point.
        let pace = (self.speed.abs() + self.spun.abs() * 0.5) / if locked { 2.0 } else { 4.0 };
        let walking = 1.0 - pace.min(1.0);
        let rolled = forward * self.steered.tangent() / base;
        let ease = walking * (12.0 * dt).min(1.0);
        spin += (rolled - spin) * ease;
        slide += (rolled * rear - slide) * ease;

        self.roll_along(road, next, slide, spin, dt)
    }

    /// Goes where a step has brought it to, forward and sideways, and off any wall there.
    pub(crate) fn roll_along(&mut self, road: Road, next: f32, slide: f32, spin: f32, dt: f32) -> Option<Blow> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody who holds a slide on Midnight Spiral with a steering wheel. They see all of it
    /// a fifth of a second late and turn the wheel no faster than people do. From 300 m on,
    /// `then` may change what they do. Gives how far it went sideways without a break, and
    /// the largest angle.
    fn drifts(kind: CarKind, then: impl Fn(&mut Input)) -> (f32, f32) {
        let road = Road::MidnightSpiral;
        let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_road(road).with_car(kind);
        w.phase = Phase::Playing;
        let pace = (kind.spec().grip * 58.0).sqrt() * 0.94;
        // Thrown in already.
        (w.car.s, w.car.x, w.car.speed, w.boost, w.car.gear) = (740.0, 0.0, pace, 0.0, 3);
        (w.car.drift, w.car.spin, w.car.spun, w.car.steered) = (-0.45, -pace / 58.0, 8.0, 0.33);
        let mut seen = Vec::new();
        let (mut input, mut most, mut far) = (Input { raw_steering: true, ..Input::default() }, 0.0_f32, 0.0_f32);
        let mut hand = w.car.steer_to(0.33, &input, w.weather);
        while w.car.s < 1430.0 && seen.len() < 240 * 60 {
            seen.push(w.car);
            let old = |steps: usize| seen[seen.len().saturating_sub(steps)];
            let (late, before) = (old(48), old(56));
            // The spiral goes to the left, so everything is negative here.
            let (angle, rate) = (-late.drift, -(late.drift - before.drift) * 30.0);
            let off = 0.55 + late.x * 0.012 - (angle + rate * 0.2);
            let lead = (0.1 + off * 0.4 - rate * 0.15).clamp(-0.3, 0.17);
            let to = late.natural() - lead;
            let step = 650.0 / 180.0 * DT;
            hand += (late.steer_to(to, &input, w.weather) - hand).clamp(-step, step);
            input.steer = hand;
            input.throttle = (0.6 + off * 0.8 + (pace - late.speed) * 0.05).clamp(0.0, 1.0);
            if w.car.s > 990.0 {
                then(&mut input);
            }
            let mut events = Vec::new();
            w.step(input, &mut events);
            if events.iter().any(|e| matches!(e, Event::Bump(_) | Event::Scrape)) {
                break;
            }
            most = most.max(w.car.drift.abs());
            if w.car.s > 745.0 && (w.car.drift > -0.17 || w.car.speed < 8.0) {
                break;
            }
            far = w.car.s - 740.0;
        }
        (far, most)
    }

    #[test]
    fn a_person_holds_a_slide_all_the_way_up_the_spiral() {
        for kind in [CarKind::Coupe, CarKind::Muscle, CarKind::Dogleg] {
            let (far, most) = drifts(kind, |_| ());
            println!("{kind:?}: {far:.0} m, {:.0} degrees", most.to_degrees());
            assert!(far > 600.0 && most < 1.2, "{kind:?}: {far} m, {most}");
        }
    }

    #[test]
    fn flooring_it_and_letting_go_of_the_wheel_spins_the_car() {
        let (far, most) = drifts(CarKind::Coupe, |i| (i.throttle, i.steer) = (1.0, 0.0));
        println!("{far:.0} m, {:.0} degrees", most.to_degrees());
        assert!(most > 1.4, "{most}");
    }

    /// Full lock with keys is as much as the tires can use, at any speed.
    #[test]
    fn every_car_goes_where_it_is_pointed() {
        // The golf cart is not made for the last of these speeds.
        for kind in CarKind::EVERY.into_iter().filter(|k| *k != CarKind::GolfCart) {
            for speed in [15.0, 25.0, 45.0] {
                let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_car(kind);
                w.phase = Phase::Playing;
                w.car.speed = speed;
                let mut turning = 0.0;
                for i in 0..480 {
                    (w.car.x, w.car.s, w.boost) = (0.0, 500.0, 0.0);
                    w.step(Input { steer: (i as f32 / 48.0).min(1.0), throttle: if w.car.speed < speed { 0.4 } else { 0.0 }, ..Input::default() }, &mut Vec::new());
                    if i >= 240 {
                        turning += w.car.spin * w.car.speed / 240.0;
                    }
                }
                let share = turning / kind.spec().grip;
                assert!(share > 0.62 && w.car.drift.abs() < 0.15, "{kind:?} at {speed}: {share} of its grip, {} sideways", w.car.drift);
            }
        }
    }
}
