//! How a bike rides. A car is told where to point and leans because of it; a bike is told
//! how far to lean and turns because of it. That one difference is what this file is about.
//!
//! The rider asks for a lean, by keys, thumb or handlebars, and the bike tips over to it
//! quickly at walking pace and slowly at speed. How far it leans says how sharply it turns.
//! The tires hold only so much of that, less while braking, and beyond it they slide and
//! then the bike lies down. Braking hard lifts the back wheel, and power the front one.
//!
//! What differs from bike to bike is in `Cycle`, next to the rest of its `CarSpec`.

use crate::{bodies::Contact, car::LOCK, exact::Exact, foot::Walker, tricks::Stunt, *};

/// What only bikes have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cycle {
    /// Meters between the axles.
    pub base: f32,
    /// How quickly it tips from side to side standing still, rad/s, and the speed at which
    /// that has halved (m/s). The spinning wheels hold it up.
    pub nimble: f32,
    pub steady: f32,
    /// The back tire alone does the pulling. How much of its grip that takes, with the weight
    /// that it gets for it: less for a fat one.
    pub pulls: f32,
    /// Braking and pulling harder than these lifts the back or the front wheel, m/s^2.
    pub stoppie: f32,
    pub wheelie: f32,
    /// Losing more speed than this in one hit throws the rider off, m/s. It dents any car.
    pub clings: f32,
    /// Teeth on its tires: the share of what gravel and sand take from others that this one keeps.
    pub knobs: f32,
    /// How far its springs go, 0..1. They throw it off a ramp, and swallow the landing.
    pub springy: f32,
    /// What it does for whoever wants to show off.
    pub stunt: Stunt,
}

/// How a bike is balanced.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Balance {
    /// How far it leans to the right, in radians, and how fast that changes.
    pub lean: f32,
    pub(crate) tipping: f32,
    /// The front wheel in the air, or the back one below zero, in radians. With both of them in the air it is
    /// measured from the road's own surface instead, all the way round.
    pub pitch: f32,
    pub pitching: f32,
    /// 0..1, how far the tires are from giving up for good.
    pub slide: f32,
    /// The rider has lost it in this step.
    pub(crate) lost: bool,
    /// The rider lifted that wheel, and balances on the other one.
    pub stunt: bool,
    /// Neither wheel is on the ground.
    pub flying: bool,
    /// How steep the ground was below it, the last time it was on any.
    pub(crate) steep: f32,
    /// How far it has turned over in the air since then, and whether the rider wanted that.
    pub turned: f32,
    pub(crate) thrown: bool,
    /// It came down in this step, after turning this far.
    pub(crate) landed: Option<f32>,
    /// How fast the wheel came down that was up, in this step, rad/s.
    pub(crate) slam: Option<f32>,
}

/// What a lean is worth: the pull that it holds up against, m/s^2. More than there is, or it
/// would take a lean with the mirrors on the road to keep up with the cars.
const HOLDS: f32 = 12.5;
/// How the lean settles: 1 would be without swinging over.
const SETTLES: f32 = 0.88;
/// A slide lays it down this much further.
const LOW: f32 = 0.22;
/// Feet do this in reverse, m/s.
const PADDLE: f32 = 3.5;
/// Slower than the first speed the handlebars turn it, and from the second on only leaning.
const BARS: (f32, f32) = (3.0, 7.0);
/// Below the first speed it comes round on the locked back wheel and a foot, and from the
/// second on that is only a slide.
const PIVOT: (f32, f32) = (10.0, 17.0);
/// Of the grip, what keys and thumbs leave alone at speed.
const CAREFUL: f32 = 0.18;
/// How a bike lies on its side, in radians.
pub const LYING: f32 = 1.38;

/// What the help does for a rider.
struct Aid {
    /// Share of the grip that a full lean asks for.
    asks: f32,
    /// How quickly too much of it ends on the ground.
    harsh: f32,
    /// The brakes and the gas let the tires have this much at most, by themselves.
    front: f32,
    rear: f32,
    /// The rider lets go before a wheel is up this far. Beyond `OVER` there is no way back.
    lift: f32,
    /// How far it slides sideways before it goes down.
    sideways: f32,
}
pub(crate) const OVER: f32 = 0.95;

impl Help {
    fn aid(self) -> Aid {
        match self {
            Help::Normal => Aid { asks: 0.95, harsh: 6.0, front: 1.22, rear: 1.15, lift: 0.60, sideways: 1.15 },
            Help::Relaxed => Aid { asks: 0.88, harsh: 0.0, front: 0.96, rear: 0.95, lift: 0.10, sideways: f32::MAX },
            Help::Sim => Aid { asks: 1.05, harsh: 9.0, front: f32::MAX, rear: f32::MAX, lift: f32::MAX, sideways: 0.75 },
        }
    }
}

impl Cycle {
    /// The most sideways pull that can be asked for at a speed: by the tires, or by how far
    /// the handlebars turn.
    pub(crate) fn most(&self, spec: &CarSpec, speed: f32, input: &Input) -> f32 {
        let careful = if input.raw_steering || input.help == Help::Sim { 0.0 } else { CAREFUL };
        let share = input.help.aid().asks * (1.0 - careful * ((speed.abs() - 15.0) / 35.0).clamp(0.0, 1.0));
        (spec.grip * share).min(speed * speed * LOCK.tangent() / self.base)
    }

    /// How quickly it tips at a speed, rad/s.
    fn quick(&self, pace: f32) -> f32 {
        self.nimble / (1.0 + pace / self.steady)
    }

    /// The share of the way to another lean that is behind it after this long, roughly.
    pub(crate) fn leant(&self, pace: f32, seconds: f32) -> f32 {
        (self.quick(pace) / (2.0 * SETTLES) * seconds).min(1.0)
    }

    /// Landing harder than this throws the rider off, who stands on the pegs for it. After what
    /// the springs have swallowed, m/s.
    pub(crate) fn lands(&self) -> f32 {
        quarry::HARD + 0.7 * self.clings
    }

    /// How far over it goes for a sideways pull.
    fn lean_for(pull: f32) -> f32 {
        (pull / HOLDS).arctangent()
    }

    /// And the other way round.
    pub(crate) fn pull_of(lean: f32) -> f32 {
        HOLDS * lean.clamp(-1.25, 1.25).tangent()
    }
}

impl CarSpec {
    /// `Ground::grip` with these tires.
    pub fn grip_on(&self, ground: Ground) -> f32 {
        let grip = ground.grip();
        self.cycle.map_or(grip, |c| grip + (1.0 - grip) * c.knobs)
    }

    /// `Ground::drag` with these tires.
    pub fn drag_on(&self, ground: Ground, speed: f32) -> f32 {
        let drag = ground.drag(speed);
        self.cycle.map_or(drag, |c| drag * (1.0 - c.knobs))
    }

    /// 0..1, how much its springs do for it on jumps.
    pub fn springy(&self) -> f32 {
        self.cycle.map_or(0.0, |c| c.springy)
    }
}

/// How far the handlebars are turned. A steering wheel turns much further than those, so
/// less than half of it is all there is.
fn bars(input: &Input) -> f32 {
    let steer = input.steer.clamp(-1.0, 1.0);
    if !input.raw_steering {
        return steer;
    }
    let steer = (steer * 2.2).clamp(-1.0, 1.0);
    steer * (0.6 + 0.4 * steer.abs())
}

impl Car {
    /// How it leans and tips, for whoever draws it. Upright for anything on four wheels.
    pub fn balance(&self) -> Balance {
        self.bike.unwrap_or_default()
    }

    /// A bike of somebody else, of which nothing more is known than how it stands.
    pub fn leaning(mut self, lean: f32, pitch: f32) -> Self {
        self.bike = self.kind.is_bike().then_some(Balance { lean, pitch, ..Balance::default() });
        self
    }

    /// The `steer` of keys or a thumb that settles into turning at `rate` rad/s.
    pub(crate) fn lean_for(&self, cycle: &Cycle, spec: &CarSpec, rate: f32) -> f32 {
        let speed = self.speed.max(3.0);
        let most = cycle.most(spec, speed, &Input::default());
        ((rate * speed + (rate - self.spin) * speed * 0.8) / most).clamp(-1.0, 1.0)
    }

    /// The `steer` that keeps it going straight with bent handlebars.
    pub(crate) fn unbent(&self, harm: Harm, weather: Weather) -> f32 {
        let spec = weather.on(self.kind.spec());
        let bend = self.damage.bend(harm) * (self.speed.abs() / 12.0).min(1.0);
        spec.cycle.map_or(0.0, |c| -bend / c.most(&spec, self.speed.max(3.0), &Input::default()))
    }

    /// `Car::step` for bikes.
    pub(crate) fn ride(&mut self, cycle: Cycle, input: Input, road: Road, harm: Harm, weather: Weather, dt: f32) -> Option<Blow> {
        let mut b = Balance { lost: false, landed: None, slam: None, ..self.balance() };
        let spec = weather.on(self.kind.spec());
        let aid = input.help.aid();
        let (forward, side) = self.split();
        let pace = forward.abs();
        let toward = |v: f32| (v / 0.5).clamp(-1.0, 1.0);
        let held = self.launch_control(input, dt);
        let limp = self.damage.limp(self.ailing, harm);
        self.ailing = if limp == damage::Limp::NONE { 0.0 } else { (self.ailing + dt).wrapped(600.0) };
        (self.misfiring, self.slipping) = (limp.misfire, limp.slip);
        let (gas, brake) = if road.coasts() { (0.0, input.brake.clamp(0.0, 1.0)) } else { self.twist(input, forward, dt) };
        let ground = road.under(self.x, self.s, spec.half_width);
        // One flat tire of two is worse than one of four.
        let hold = spec.grip * spec.grip_on(ground);
        let (front, rear) = (hold * limp.front.squared(), hold * limp.rear.squared() * spec.balance);

        // ------------------------------------------------------------ Lean
        let bars = bars(&input);
        // Nobody shows off on the putting course.
        let (lifts, leans) = if road == Road::PuttPalace { (false, 0.0) } else { (input.trick, input.leans()) };
        b.stunt = lifts || leans != 0.0 || b.stunt && b.pitch != 0.0;
        // On `Relaxed` they feel what is under the wheels, and everybody else has to look.
        let feels = if input.help == Help::Relaxed { spec.grip_on(ground) * limp.front.squared() } else { 1.0 };
        let most = cycle.most(&spec, forward, &input) * feels;
        let asked = bars * most * f32::from(forward > 0.0) + self.damage.bend(harm) * (pace / 12.0).min(1.0);
        let to = Cycle::lean_for(asked);
        // A wheel in the air does nothing to hold it up or to turn it.
        let quick = cycle.quick(pace) * (1.0 - b.pitch.abs().min(0.6));
        b.tipping += ((to + LOW * b.slide * b.lean.sign() - b.lean) * quick - b.tipping * 2.0 * SETTLES) * quick * dt;
        b.lean = (b.lean + b.tipping * dt).clamp(-1.25, 1.25);
        // Lying lower in a slide turns nobody any sharper.
        let pull = Cycle::pull_of(b.lean - LOW * b.slide * b.lean.sign());
        // Slowly the front wheel does it, and quickly the lean.
        let slowly = 1.0 - ((pace - BARS.0) / (BARS.1 - BARS.0)).clamp(0.0, 1.0);
        let points = bars * (cycle.base * hold / forward.squared().max(1.0)).arctangent().min(LOCK) * limp.lock;
        let leaning = pull / pace.max(BARS.0);
        // To tip it to one side the handlebars go to the other first.
        let shown = points * slowly + (cycle.base * leaning / pace.max(BARS.0) - b.tipping * 0.045) * (1.0 - slowly);
        self.steered += (shown.clamp(-LOCK, LOCK) - self.steered) * (14.0 * dt).min(1.0);
        let turns = forward * self.steered.tangent() / cycle.base * slowly + leaning * (1.0 - slowly);

        // ------------------------------------------------- What the tires have to do
        let sideways = (turns * forward).abs();
        let spare = |all: f32| ((all * hold).squared() - sideways.squared()).max(0.0).sqrt();
        // The back wheel hardly brakes: the weight is on the front one by then.
        let mut stop = (brake * spec.grip * 0.98).min(if aid.front < 9.0 { spare(aid.front).max(hold * 0.25) } else { f32::MAX });
        let eases = |up: f32| (1.0 - up / aid.lift).clamp(0.0, 1.0);
        if !b.stunt {
            stop *= eases(-b.pitch);
        } else {
            // On the back wheel only that one brakes, and on the front one nobody dares to use all of it.
            stop *= if b.pitch > 0.0 { 0.35 } else { 0.80 };
        }
        let locked = input.handbrake && !held;
        let full = spec.push * spec.top_speed * 0.27 * if self.boosting { 1.45 } else { 1.0 };
        let punch = spec.punch * if self.boosting { 1.15 } else { 1.0 };
        let mut drive = 0.0;
        if !held && !locked && !limp.misfire {
            let through = if limp.slip { 0.3 } else { 1.0 };
            drive = if self.gear < 0 {
                // Both feet on the ground.
                -gas * 6.0 * ((PADDLE + forward) / 1.0).clamp(0.0, 1.0)
            } else {
                gas * limp.power * through * (0.9 * full / pace.max(1.0)).min(punch * spec.grip * 0.5)
            };
            if self.gear > 0 {
                drive = drive.min(if aid.rear < 9.0 { spare(aid.rear) / cycle.pulls } else { f32::MAX })
                    * if !b.stunt { eases(b.pitch) } else if b.pitch < 0.0 { 0.0 } else { 1.0 };
            }
        }
        let asks_front = sideways.long_side(stop) / front;
        let asks_rear = sideways.long_side(drive * cycle.pulls) / rear;
        let rolls = (pace / 4.0).min(1.0);
        self.grip_used = asks_front.min(1.0) * rolls;

        if road.coasts() {
            drive = downhill::push(self.boosting);
        }

        // Asked for more than there is, they give way a little at a time.
        let over = (asks_front - 1.0).clamp(0.0, 0.8);
        b.slide += if over > 0.0 && pace > 5.0 { over * aid.harsh } else { -2.5 } * dt;
        b.slide = b.slide.clamp(0.0, 1.0);
        let loose = if locked { ((pace - 2.0) / 6.0).clamp(0.0, 1.0) } else { ((asks_rear - 1.0) * 1.6).clamp(0.0, 0.8) };
        self.wheelspin += (loose - self.wheelspin) * (18.0 * dt).min(1.0);
        self.spun = if locked { -forward } else { loose * 5.0 };

        // ------------------------------------------------- Both wheels on the ground
        if b.stunt {
            let boost = if self.boosting { 1.25 } else { 1.0 };
            let gas = if drive > 0.0 || b.pitch < 0.0 { gas * boost } else { 0.0 };
            // The front tire needs something to dig into, and a bike that stands has nothing to stop.
            let digs = brake * (spec.grip_on(ground) * hold / spec.grip).min(1.0) * ((forward - 1.0) / 3.0).clamp(0.0, 1.0);
            cycle.stunt.balance(&mut b, (gas, digs), (lifts, leans), (forward / spec.top_speed).max(0.0), input.help, dt);
        } else {
        // The higher it is, the less it takes to go on.
        let tips = |force: f32, from: f32, up: f32| force - from * (1.0 - 0.45 * up);
        let up = tips(drive, cycle.wheelie, b.pitch.max(0.0));
        let down = tips(stop * toward(forward).max(0.0), cycle.stoppie, (-b.pitch).max(0.0));
        let lift = if b.pitch > 0.0 || up > 0.0 { up } else if b.pitch < 0.0 || down > 0.0 { -down } else { 0.0 };
        b.pitching += (lift.clamp(-6.0, 6.0) * 1.1 - b.pitching * 2.2) * dt;
        let before = b.pitch;
        b.pitch += b.pitching * dt;
        if before * b.pitch < 0.0 || lift == 0.0 {
            // Back down.
            (b.pitch, b.pitching) = (0.0, 0.0);
        }
        }

        // ------------------------------------------------------------ Motion
        let top = if self.boosting { spec.boost_top_speed } else { spec.top_speed };
        let hill = car::G * road.climb(self.s);
        let (across_hill, up_hill) = self.heading().sine_cosine();
        let helps = hill * up_hill * self.speed < 0.0;
        let hill = if helps && self.speed.abs() > spec.boost_top_speed { 0.0 } else { hill };
        let (wind, grass, slows) = if road.coasts() {
            (downhill::wind(spec.mass, forward), downhill::GRASS, 0.0)
        } else {
            (full / top.cubed() * forward * pace, 1.0, 1.1)
        };
        let mut push = drive - wind - toward(forward) * (0.15 + limp.drag * 2.0 + spec.drag_on(ground, pace) * grass);
        push -= toward(forward) * (stop + if locked { rear * 0.42 } else { (1.0 - gas) * slows * f32::from(self.gear > 0) });
        push -= hill * up_hill;
        // What is left of the grip, sliding.
        let holds = hold * (1.0 - 0.3 * b.slide) * (1.0 - 0.35 * loose);
        let across = (forward * turns - side * 9.0).clamp(-holds, holds) + hill * across_hill * (1.0 - rolls);

        // With the back wheel sliding, the back comes round to the outside.
        let out = (b.lean * 2.2 + bars * 0.4).clamp(-1.0, 1.0);
        let mut spin = turns + (out * loose * 2.7 - self.drift.clamp(-1.2, 1.2) * 4.0) * rolls;
        let mut quickly = 9.0;
        if locked && pace < PIVOT.1 {
            let share = ((PIVOT.1 - pace) / (PIVOT.1 - PIVOT.0)).clamp(0.0, 1.0) * (self.speed.abs() / 1.5).min(1.0) * bars.abs();
            spin += (bars * 5.2 - spin) * share;
            quickly = 12.0;
        }
        let spin = self.spin + (spin - self.spin) * (quickly * dt).min(1.0);
        let mut next = forward + (push + side * self.spin) * dt;
        let slid = side + (across - forward * self.spin) * dt;
        // As with cars, brakes hold it on a hill.
        let rests = road.coasts() && pace < 0.5 && stop > (hill * up_hill).abs();
        if next * forward < 0.0 && drive * next <= 0.0 || held || rests {
            next = 0.0;
        }
        // The bike dives on its brakes. The rest of `pull` is for bodies on four springs.
        self.sway.0 += ((push - self.pull.0) * spec.springs - self.sway.0 * 1.3) * spec.springs * dt;
        self.pull.0 += self.sway.0 * dt;

        // Against the hands: it wants to go straight, the faster the more, and goes light
        // just before it slides. Standing still the wheel would rather fall to one side.
        let limit = Cycle::lean_for(spec.grip);
        self.align = -(b.lean / limit).clamp(-1.0, 1.0) * 0.42 * (pace / 22.0).min(1.0) * (1.0 - 0.8 * b.slide)
            * (1.0 - 0.45 * ((asks_front - 0.75) / 0.25).clamp(0.0, 1.0)) + 0.07 * self.steered / LOCK * (1.0 - rolls);

        // -------------------------------------------------------- Off it goes
        // Turning round on the spot is no slide, however far round it is.
        let sideways = pace > PIVOT.1 && self.drift.abs() > aid.sideways && self.drift.abs() < 2.2;
        b.lost = aid.harsh > 0.0 && (b.slide >= 1.0 || b.pitch.abs() > if b.stunt { tricks::too_far(b.pitch) } else { OVER } || sideways);
        self.bike = Some(b);
        self.roll_along(road, next, slid, spin, dt)
    }

    /// How a bike that was balanced like this leans a moment later with both wheels in the air. Nothing slides up
    /// there, and the rider lays it over a little with the handlebars. How it turns over is up to `Car::soar`.
    pub(crate) fn glide(was: Balance, steer: f32, dt: f32) -> Balance {
        let mut b = Balance { lost: false, landed: None, slam: None, slide: (was.slide - 2.5 * dt).max(0.0), ..was };
        let to = steer.clamp(-1.0, 1.0) * 0.42;
        b.tipping += ((to - b.lean) * 5.0 - b.tipping * 2.0 * SETTLES) * 5.0 * dt;
        b.lean = (b.lean + b.tipping * dt).clamp(-1.25, 1.25);
        b
    }

    /// The throttle of a bike without gears: gas and brake, and the feet in reverse.
    fn twist(&mut self, input: Input, forward: f32, dt: f32) -> (f32, f32) {
        let (gas, brake) = (input.throttle.clamp(0.0, 1.0), input.brake.clamp(0.0, 1.0));
        let slow = forward.abs() < PADDLE;
        if input.shift_down && slow {
            (self.gear, self.chosen) = (-1, true);
        } else if input.shift_up || self.gear == 0 {
            (self.gear, self.chosen) = (1, false);
        }
        if !self.chosen {
            if self.gear < 0 && gas > 0.1 {
                self.gear = 1;
            } else if self.gear > 0 && brake > 0.1 && gas < 0.1 && (-PADDLE..0.3).contains(&forward) && !input.handbrake {
                self.gear = -1;
            }
        }
        let backwards = self.gear < 0;
        // The belt keeps the engine where it pulls best, and only then lets it run on.
        let top = self.kind.spec().top_speed;
        let to = if backwards { 0.13 } else { (gas * (0.62 + 0.2 * (forward / top).max(0.0))).max(0.13).max(0.7 * forward / top) };
        if self.launch <= 0.0 || !input.handbrake {
            self.revs += (to - self.revs) * (6.0 * dt);
        }
        if backwards && !self.chosen { (brake, gas) } else { (gas, brake) }
    }
}

/// Anything on wheels as others run into it. A car is its box. A bike is a narrow one with a
/// wider one for whoever sits on it, and both of them lean.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Solid {
    body: Body,
    bike: bool,
    /// Whoever sits on it.
    rider: Option<Body>,
}

/// How far a bike and its rider reach to the side they lean to and to the other one, as others run
/// into them. In meters from the line on which its tires stand.
pub fn reach(kind: CarKind, lean: f32) -> (f32, f32) {
    let still = Body { x: 0.0, s: 0.0, yaw: 0.0, ..Car::new(kind).body() };
    let it = Solid::of(kind, &still, lean.abs(), true);
    let far = |way: f32| [Some(it.body), it.rider].into_iter().flatten().map(|b| b.half_width + b.x * way).fold(0.0, f32::max);
    (far(1.0), far(-1.0))
}

/// Mirrors and elbows give way: overlapping no more than this only brushes past, in meters.
const ELBOW: f32 = 0.14;
/// Whoever brushes along something is pushed away from it this fast, m/s.
const SHOOED: f32 = 1.1;

impl Solid {
    /// `lean` is to the right, or how far it has tipped over.
    pub(crate) fn of(kind: CarKind, b: &Body, lean: f32, ridden: bool) -> Self {
        if !kind.is_bike() {
            return Self { body: *b, bike: false, rider: None };
        }
        let (sin, cos) = lean.clamp(-LYING, LYING).sine_cosine();
        let (ahead, right) = (b.yaw.sine_cosine(), sin.sign());
        // From the side that is up to the one it leans to.
        let slab = |up: f32, down: f32, half_length: f32| {
            let middle = (down - up) / 2.0 * right;
            Body { x: b.x + middle * ahead.1, s: b.s - middle * ahead.0, half_width: (up + down) / 2.0, half_length, ..*b }
        };
        let (wide, high) = (b.half_width, sin.abs());
        let handlebars = if ridden { 0.75 } else { 1.10 };
        let body = slab(0.72 * wide * cos, 0.72 * wide * cos + handlebars * high, b.half_length);
        let shoulders = kind.spec().height - 0.30;
        let rider = ridden.then(|| slab(0.89 * wide * cos - 0.45 * high, 0.89 * wide * cos + shoulders * high, 0.40));
        Self { body, bike: true, rider }
    }

    /// Where and how these two touch. Next to a bike that can't be told from how deep they are
    /// in each other, because it is hardly wider than a glancing blow: it is told from which side
    /// they came.
    pub(crate) fn meets(&self, other: &Self) -> Option<Contact> {
        self.meets_beside(other, |_| false)
    }

    /// The same, but nobody gets out of it towards where it is `shut`, unless it is shut all around. It is asked with
    /// the way from this one into the other, so the way out is the opposite one.
    pub(crate) fn meets_beside(&self, other: &Self, shut: impl Fn((f32, f32)) -> bool) -> Option<Contact> {
        let dear = |n: (f32, f32)| if shut(n) { 1000.0 } else { 0.0 };
        if !self.bike && !other.bike {
            return self.body.touches_by(&other.body, |long, n, depth| Body::glance(long, n, depth) + dear(n));
        }
        let mut deepest: Option<Contact> = None;
        for one in [Some(self.body), self.rider].into_iter().flatten() {
            for two in [Some(other.body), other.rider].into_iter().flatten() {
                let coming = (one.vx - two.vx, one.vs - two.vs);
                let contact = one.touches_by(&two, |long, n, depth| {
                    let apart_before = depth <= (coming.0 * n.0 + coming.1 * n.1) * DT * 1.5;
                    let cost = if !long && depth < ELBOW { depth - 20.0 } else if apart_before { depth - 10.0 } else { depth };
                    cost + dear(n)
                });
                deepest = [deepest, contact].into_iter().flatten().reduce(|a, b| if b.depth > a.depth { b } else { a });
            }
        }
        deepest
    }
}

impl World {
    /// When the front wheel is out of something the rider's shoulder may not be, or the other way
    /// round.
    pub(crate) fn pull_clear(&self, vehicle: usize, mine: &mut Body, theirs: &Body) {
        let theirs = self.solid(vehicle, theirs);
        for _ in 0..3 {
            let Some(c) = Solid::of(self.car.kind, mine, self.car.balance().lean, true).meets(&theirs) else { return };
            (mine.x, mine.s) = (mine.x - c.normal.0 * c.depth, mine.s - c.normal.1 * c.depth);
        }
    }

    /// The bike brushes along something, as `mine` after a hit with this `push`: it scrapes and is
    /// pushed away and upright, so that nobody sticks to a truck or slides into it bit by bit.
    /// Returns how hard it was in all.
    pub(crate) fn brush(&mut self, mine: &mut Body, theirs: &Body, c: Contact, before: (f32, f32), push: f32) -> f32 {
        let (sin, cos) = mine.yaw.sine_cosine();
        let n = c.normal;
        let across = n.0 * cos - n.1 * sin;
        if across.abs() < 0.7 {
            // It stops, but doesn't whirl round: the rider has both ends of the handlebars.
            mine.spin = mine.spin.clamp(self.car.spin - 1.0, self.car.spin + 1.0);
            return push;
        }
        mine.spin = mine.spin.clamp(self.car.spin - 0.5, self.car.spin + 0.5);
        let away = (theirs.vx - mine.vx) * n.0 + (theirs.vs - mine.vs) * n.1;
        let more = (SHOOED - away).max(0.0);
        (mine.vx, mine.vs) = (mine.vx - n.0 * more, mine.vs - n.1 * more);
        if let Some(b) = &mut self.car.bike {
            // Off the elbow, and out of the lean that brought it here.
            let to = -across.sign();
            b.tipping = b.tipping * 0.5 + to * 1.2;
            if b.lean * to < 0.0 {
                b.lean *= 0.97;
            }
        }
        if self.touched > 0.0 {
            return push;
        }
        // Metal on metal costs some speed.
        let along = (before.0 - theirs.vx) * -n.1 + (before.1 - theirs.vs) * n.0;
        let rubs = (0.8 + along.abs() * 0.035).min(3.5);
        let lost = rubs.min(along.abs()) * along.sign();
        (mine.vx, mine.vs) = (mine.vx + n.1 * lost, mine.vs - n.0 * lost);
        push + rubs * mine.mass
    }
}

impl Damage {
    /// A bike has one tire at each end. Whatever happened to the other one happened to it.
    pub fn on_two_wheels(self) -> Self {
        let mut d = self;
        for (left, right) in [(Part::FrontLeft, Part::FrontRight), (Part::RearLeft, Part::RearRight)] {
            d.set(left, self.level(left).max(self.level(right)));
            d.set(right, 0);
        }
        d
    }
}

impl World {
    /// Whether a hit throws the rider off, who has nothing to hold on to but the handlebars.
    /// Nobody is fast enough for that on the putting course.
    pub(crate) fn throws_off(&self, lost: f32) -> bool {
        self.putt.is_none() && self.car.kind.spec().cycle.is_some_and(|c| lost > c.clings)
    }

    /// The rider has lost it without any help from others.
    pub(crate) fn lose_it(&mut self, events: &mut Vec<Event>) {
        let b = self.car.balance();
        // Down on the inside of the bend, or over the handlebars.
        let down = if b.pitch.abs() > OVER || b.landed.is_some() { 0.0 } else { b.lean.sign() };
        // Whoever goes over backwards lands on the tail.
        let end = if b.pitch > OVER { -1.0 } else { 1.0 };
        let scrape = Blow { lost: 4.0 + self.car.speed.abs() * 0.1, at: (down, 0.0), from: (down, 0.0) };
        let scrape = if down == 0.0 { Blow { at: (0.0, end), from: (0.0, end), ..scrape } } else { scrape };
        self.wear(scrape, events);
        self.throw_off(Blow::default(), events);
    }

    /// Off the bike and along the road, while it slides on by itself. Nobody dies of it, and
    /// the bike can be picked up and ridden on.
    pub(crate) fn throw_off(&mut self, blow: Blow, events: &mut Vec<Event>) {
        // On the endless road nobody is ever on foot. A fall ends the run like any bad crash.
        // Without an engine they are put back on the road with it, or it would take forever.
        if self.is_cut_up() || self.is_downhill() {
            return self.crash(events);
        }
        let (body, balance) = (self.car.body(), self.car.balance());
        let (sin, cos) = body.yaw.sine_cosine();
        // The bike lost its speed, but not whoever was sitting on it.
        let (x, s) = blow.from;
        let vx = body.vx + (x * cos + s * sin) * blow.lost;
        let vs = body.vs + (s * cos - x * sin) * blow.lost;
        let pace = vx.long_side(vs).max(1.0);
        // Not too far from the bike, or it would be a long way back.
        let share = 0.6_f32.min(14.0 / pace);
        let mut walker = Walker::at(body.x, body.s, wrap(vx.angle_over(vs)));
        walker.y = body.y.max(0.0) + 0.5;
        let flips = balance.pitch < -0.5;
        walker.knock(vx * share, vs * share, if flips { 5.0 } else { 1.5 + (blow.lost * 0.22).min(4.5) });
        walker.safe = 1.5;
        self.crashes += 1;
        self.boost *= 0.5;
        self.step_out(walker);
        let side = if balance.lean.abs() > 0.05 { balance.lean } else { x + 0.01 }.sign();
        // Beside the barrier it falls into the road, because there is no room to lie down in the wall.
        let (edge, _) = self.road.wall(body.x.sign(), body.s);
        let side = if edge - body.x.abs() < 2.5 { -body.x.sign() * cos.sign() } else { side };
        let slot = self.slots.get(self.ride as usize).copied().unwrap_or(0) as usize;
        if let Some(l) = slot.checked_sub(1).and_then(|s| self.loose.get_mut(s)) {
            l.roll = side * LYING;
        }
        events.push(Event::Thrown(pace * share));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn riding(speed: f32) -> World {
        let mut w = World::with_mode(1, 100_000.0, Mode::Race).with_car(CarKind::Scooter);
        w.phase = Phase::Playing;
        (w.car.x, w.car.s, w.car.speed) = (0.0, 500.0, speed);
        w
    }

    /// What the pictures show of the bike without its mirrors, and of whoever sits on it. The
    /// game has a test that they do.
    fn drawn(car: &Car) -> [Body; 2] {
        let (lean, b) = (car.balance().lean, car.body());
        let (sin, cos) = b.yaw.sine_cosine();
        let (over, up) = (lean.sine(), lean.cosine());
        [(0.75, 0.25, 0.93), (1.75, 0.27 + 0.43 * over.abs(), 0.40)].map(|(high, half, half_length)| {
            let middle = over * high / 2.0;
            Body { x: b.x + middle * cos, s: b.s - middle * sin, half_width: half * up + 0.1 * over.abs(), half_length, ..b }
        })
    }

    /// What a ride at something comes to.
    #[derive(Debug, Default)]
    struct Pass {
        /// How deep the bike was shown inside of it.
        deepest: f32,
        noticed: bool,
        fell: bool,
    }

    /// Rides for so long next to or into a vehicle that is 100 m up the road and points along `yaw`.
    fn pass(kind: Kind, (yaw, theirs): (f32, f32), (x, s, speed): (f32, f32, f32), lean: f32, steer: f32, seconds: f32) -> Pass {
        let (half_width, _, half_length) = kind.size();
        let mut w = riding(speed);
        w.invulnerable = 0.0;
        let (sin, cos) = yaw.sine_cosine();
        let v = w.traffic.change(0);
        (v.kind, v.speed) = (kind, theirs * cos);
        let body = Body { x: 0.0, y: 0.0, s: 600.0, yaw, vx: theirs * sin, vs: theirs * cos, spin: 0.0, half_width, half_length, mass: kind.mass() };
        // Nobody steers what comes from the side.
        let wrecked = (cos.abs() < 0.5 || theirs == 0.0).then_some(1.0);
        w.put(Loose { vehicle: 0, body, rise: 0.0, roll: 0.0, roll_speed: 0.0, wrecked, accel: 0.0, aim: 0.0, empty: None });
        (w.car.x, w.car.s) = (x, 600.0 + s);
        w.car.bike = Some(Balance { lean, ..Balance::default() });
        let mut it = Pass::default();
        let mut events = Vec::new();
        for _ in 0..(seconds / DT) as usize {
            if let Some(b) = w.car.bike.as_mut().filter(|_| lean != 0.0 && !it.noticed) {
                (b.lean, b.tipping, w.car.yaw, w.car.spin) = (lean, 0.0, 0.0, 0.0);
            }
            w.step(Input { throttle: 0.5, steer, ..Input::default() }, &mut events);
            it.noticed |= events.iter().any(|e| matches!(e, Event::Bump(_) | Event::Thrown(_)));
            it.fell |= w.foot.is_some();
            let Some(b) = w.vehicle(0).filter(|_| !it.fell) else { break };
            for shown in drawn(&w.car) {
                it.deepest = shown.touches_by(&b, |_, _, depth| depth).map_or(it.deepest, |c| it.deepest.max(c.depth));
            }
        }
        it
    }

    /// Whatever the pictures show touching does touch. A bike is narrower than what is a glancing
    /// blow for a car, so once it slid right through anything that it didn't hit in the middle.
    #[test]
    fn nobody_rides_through_anything() {
        let mut kinds = vec![Kind::Car, Kind::Van, Kind::Truck, Kind::Taxi];
        kinds.extend(CarKind::ALL.into_iter().map(Kind::Own));
        let ways = [(0.0, 0.0), (0.0, 22.0), (PI, 0.0), (PI, 25.0), (1.57, 0.0), (1.57, 9.0), (0.6, 0.0)];
        for kind in kinds {
            let (wide, _, long) = kind.size();
            for (way, speed, lean) in ways.into_iter().flat_map(|w| [9.0, 30.0, 58.0].map(|v| (w, v))).flat_map(|(w, v)| [0.0, 0.7, -0.7].map(|l| (w, v, l))) {
                let (sin, cos) = way.0.sine_cosine();
                let closing = speed - way.1 * cos;
                if closing < 3.0 {
                    continue;
                }
                let (across, along) = (wide * cos.abs() + long * sin.abs(), long * cos.abs() + wide * sin.abs());
                for i in -30..=30 {
                    // Where it is when they meet, and `off` is how far the bike is to the right of it.
                    let off = i as f32 / 30.0 * (across + 1.7);
                    let far = along + 1.2 + closing * 0.04;
                    let when = (far - along - 0.95) / closing;
                    let end = (far + along + 1.0) / closing;
                    let it = pass(kind, way, (off + way.1 * sin * when, -far, speed), lean, 0.0, end.min(1.2));
                    let what = format!("{kind:?} {way:?} at {speed} m/s, leaning {lean}, {off:.2} m aside: {it:?}");
                    // The mirrors of two bikes may pass over each other.
                    let mirrors = if kind.car().is_bike() { 0.08 } else { 0.0 };
                    assert!(it.deepest < 0.12 && (it.noticed || it.deepest <= mirrors), "{what}");
                }
            }
            for speed in [9.0, 30.0, 55.0] {
                for (steer, side) in [(0.3, -1.0), (1.0, -1.0), (-1.0, 1.0)] {
                    let it = pass(kind, (0.0, speed), (side * (wide + 1.0), -long * 0.3, speed), 0.0, steer, 2.0);
                    assert!(it.deepest < 0.12 && (it.noticed || it.deepest == 0.0), "{kind:?} at {speed} m/s, {steer}: {it:?}");
                }
            }
        }
    }
}
