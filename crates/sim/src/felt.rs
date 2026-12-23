//! How a car drives on the putting course: up and down its heights, against its walls and movers, into its
//! pits, and how it hits a ball there. The course itself, and how the ball rolls, is in `putt.rs`.
//!
//! The car of `car.rs` knows nothing of this. It takes its step as on a flat road, and afterwards `World::feel`
//! puts right what the course has to say about it. `Car::fall` is how high it is above level here.

use crate::{
    exact::Exact,
    putt::{Hole, Motion, Mover, PIT_DEPTH, Spot, WALL_HALF},
    *,
};

/// The way to the ball decides how hard it is hit, so it has to take some way to get going: of the gas gets through
/// what gives about this push (see `CarSpec::push`). That is half for a golf cart and all of it for a truck, so that
/// they all come up the slopes and hit about alike. Boost gives all of it, for whoever wants to.
const GAS: f32 = 10.0;
/// Beyond this (m/s) the car won't go by itself, nor with boost, nor backwards.
const FASTEST: f32 = 18.0;
const FASTEST_BOOST: f32 = 28.0;
const FASTEST_BACK: f32 = 8.0;
/// The gas eases off over this much before that.
const EASE_OFF: f32 = 4.0;
/// Nothing turns as if its axles were further apart than this (m), or a bus would never get behind its ball: long ones
/// steer with the back wheels too. All of it up to the first speed (m/s), and none from the second on.
pub const AXLES: f32 = 2.9;
const ALL_STEER: (f32, f32) = (5.0, 11.0);
/// A wheel climbs an edge up to this high.
const KERB: f32 = 0.5;
/// Overlaps are undone no faster than this many meters a step, so that nothing jumps.
const AWAY: f32 = 0.08;
/// Seconds in a pit.
const IN_PIT: f32 = 1.2;
/// Seconds to hold the button that puts the car behind the ball.
const ASK: f32 = 0.8;
/// As good as never moved by a car.
const FIRM: f32 = 1.0e6;

/// Speed of the ball for the speed of the car, for a gentle touch.
const PUTT: f32 = 2.5;
/// At this speed (m/s) a hit gives half of that, and so on: a car at 10 km/h rolls the ball 8 m,
/// one at 30 km/h 53 m and one at 60 km/h 140 m.
const SOFT: f32 = 30.0;
/// What the ball keeps when it rolls against a car.
const OFF_CAR: f32 = 0.4;
/// Slower than this (m/s) nobody meant to hit it, and it costs no stroke.
const MEANT: f32 = 0.3;

/// The part of a mover between two heights, as a body that moves and can't be stopped.
fn solid(mover: &Mover, ticks: u32, low: f32, high: f32) -> Option<Body> {
    let (now, next, half) = (mover.pose(ticks), mover.pose(ticks + 1), mover.half);
    let body = Body {
        x: now.at.x, y: low, s: now.at.s, yaw: now.yaw, vx: (next.at.x - now.at.x) / DT, vs: (next.at.s - now.at.s) / DT,
        spin: wrap(next.yaw - now.yaw) / DT, half_width: half.x, half_length: half.s, mass: FIRM,
    };
    if !matches!(mover.motion, Motion::Mill { .. }) {
        return (now.at.y + half.y > low && now.at.y - half.y < high).then_some(body);
    }
    // A blade leans, so only what is left of it between the two heights counts.
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, y)| now.place(Vec3 { x: half.x * x, y: half.y * y, s: 0.0 }));
    let (mut left, mut right) = (f32::MAX, f32::MIN);
    let mut reach = |x: f32| (left, right) = (left.min(x), right.max(x));
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        if (low..=high).contains(&a.y) {
            reach(a.x);
        }
        for level in [low, high] {
            if (a.y > level) != (b.y > level) {
                reach(a.x + (b.x - a.x) * (level - a.y) / (b.y - a.y));
            }
        }
    }
    if left > right {
        return None;
    }
    let middle = Vec3 { x: (left + right) / 2.0, y: (low + high) / 2.0, s: now.at.s };
    let moved = next.place(now.local(middle));
    Some(Body { x: middle.x, vx: (moved.x - middle.x) / DT, half_width: (right - left) / 2.0, ..body })
}

/// A line of wall as a body.
fn slab(a: Spot, b: Spot, y: f32) -> Body {
    let (dx, ds) = (b.0 - a.0, b.1 - a.1);
    Body {
        x: (a.0 + b.0) / 2.0, y, s: (a.1 + b.1) / 2.0, yaw: dx.angle_over(ds), vx: 0.0, vs: 0.0, spin: 0.0,
        half_width: WALL_HALF, half_length: dx.long_side(ds) / 2.0 + WALL_HALF * 0.5, mass: FIRM,
    }
}

impl Hole {
    /// Everything that a car of this height at this place runs into, whether it is near or not. Walls come
    /// last, so that nothing is pushed through them. Without `ticks` it leaves out the movers.
    fn solids(&self, car: &Body, height: f32, ticks: Option<u32>) -> impl Iterator<Item = Body> {
        let (x, y, s) = (car.x, car.y, car.s);
        let near = move |a: Spot, b: Spot| {
            let room = car.half_length + car.half_width + 1.0;
            x > a.0.min(b.0) - room && x < a.0.max(b.0) + room && s > a.1.min(b.1) - room && s < a.1.max(b.1) + room
        };
        let cliffs = self.cliffs.iter().filter(move |c| near(c.a, c.b) && y < c.height - KERB && self.floor(x, s) < c.height - KERB);
        let roofs = self.roofs.iter().filter(move |r| y + height > r.under && y < r.top - KERB).map(move |r| {
            let ((x0, x1), (s0, s1)) = (r.area.x, r.area.s);
            Body { half_width: (x1 - x0) / 2.0, half_length: (s1 - s0) / 2.0, yaw: 0.0, ..slab((x0, s0), (x1, s1), y) }
        });
        let movers = self.movers.iter().filter_map(move |m| solid(m, ticks?, y + 0.2, y + height)).map(move |b| Body { y, ..b });
        let walls = self.walls.iter().enumerate().filter(move |(i, w)| {
            // The nearest place on it says how high it stands there.
            near(w.a, w.b) && (*i < self.outline || y < self.top_of(w, x, s) - KERB / 2.0)
        });
        cliffs.map(move |c| slab(c.a, c.b, y)).chain(roofs).chain(movers).chain(walls.map(move |(_, w)| slab(w.a, w.b, y)))
    }

    /// Whether nothing stands or gapes between two places on the ground.
    pub fn is_clear(&self, from: Spot, to: Spot) -> bool {
        let side = |a: Spot, b: Spot, p: Spot| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        let crosses = |a: Spot, b: Spot| {
            side(a, b, from) * side(a, b, to) < 0.0 && side(from, to, a) * side(from, to, b) < 0.0
        };
        let steps = ((to.0 - from.0).long_side(to.1 - from.1) as usize).max(1);
        let pit = |i: usize| {
            let t = i as f32 / steps as f32;
            let (x, s) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            self.pits.iter().any(|p| p.has(x, s))
        };
        !self.walls.iter().any(|w| crosses(w.a, w.b)) && !(0..=steps).any(pit)
    }

    /// Where to play to from here, the safe way: the cup, or else the furthest point of the `route` that is
    /// in sight.
    pub fn aim(&self, from: Spot) -> Spot {
        self.route.iter().rev().copied().find(|&p| self.is_clear(from, p)).unwrap_or(self.cup)
    }
}

/// What a car does to a ball on felt, and how fast it met the ball by its own doing: `None` where they don't touch.
/// Small speeds count for more than on the road, and big ones for less.
pub(crate) fn hit(car: &Car, ball: &Ball, lob: bool) -> Option<(Ball, f32)> {
    // `touch` takes the car to be on the ground.
    let low = Ball { pos: Vec3 { y: ball.pos.y - car.fall.y, ..ball.pos }, ..*ball };
    let (mut after, _) = touch(&Car { fall: Fall::default(), ..*car }, &low, lob)?;
    after.pos.y = ball.pos.y;
    after.curl = 0.0;
    let (dx, ds) = (after.vel.x - ball.vel.x, after.vel.s - ball.vel.s);
    let size = dx.long_side(ds);
    after.vel = ball.vel;
    if size < 1e-3 {
        return Some((after, 0.0));
    }
    // The way it is sent, and how fast each of the two goes that way.
    let n = (dx / size, ds / size);
    let theirs = ball.vel.x * n.0 + ball.vel.s * n.1;
    let body = car.body();
    let ours = (body.vx + body.spin * (ball.pos.s - body.s)) * n.0 + (body.vs - body.spin * (ball.pos.x - body.x)) * n.1;
    let meant = (ours - theirs.max(0.0)).max(0.0);
    let mut gain = PUTT * meant / (1.0 + meant / SOFT) * car.kind.spec().power;
    if lob && meant > MEANT {
        // Up and over a low wall, and not as far.
        after.vel.y = (gain * 0.45).min(8.0);
        gain *= 0.75;
    }
    let gain = gain + (-theirs).max(0.0) * (1.0 + OFF_CAR);
    after.vel.x += n.0 * gain;
    after.vel.s += n.1 * gain;
    Some((after, if meant > MEANT { meant } else { 0.0 }))
}

impl World {
    /// The pedals as this course takes them.
    fn ease(&self, input: Input) -> Input {
        let speed = self.car.speed * self.car.drift.cosine();
        let boost = input.boost && self.boost > 0.0;
        let most = if boost { FASTEST_BOOST } else { FASTEST };
        let share = |left: f32| (left / EASE_OFF).clamp(0.0, 1.0);
        let gas = (GAS / self.car.kind.spec().push).min(1.0);
        let (on, back) = (if boost { 1.0 } else { gas } * share(most - speed), gas * share(FASTEST_BACK + speed));
        let mut input = input;
        // Backing up on the brake swaps the pedals.
        if self.car.gear < 0 {
            input.throttle *= back;
            if !input.manual && speed < 0.3 {
                input.brake *= back;
            }
        } else {
            input.throttle *= on;
        }
        input
    }

    /// One step of the player's car. Takes the place of all that happens to it elsewhere.
    pub(crate) fn drive_on_felt(&mut self, input: Input, events: &mut Vec<Event>) {
        // In a match whoever is done is about to be on foot anyway.
        let waits = self.role == Role::Guided && self.putt.is_some_and(|round| round.done);
        if input.door && !waits && self.crashed <= 0.0 {
            self.get_out(events);
            return;
        }
        self.ask_for_help(input);
        let input = if self.disabled() { Input { throttle: 0.0, boost: false, ..input } } else { input };
        let input = if self.crashed > 0.0 { Input { handbrake: true, ..Input::default() } } else { self.ease(input) };
        let boosting = input.boost && self.boost > 0.0 && input.throttle > 0.1;
        if boosting {
            self.boost = (self.boost - 0.22 * DT).max(0.0);
        }
        self.feel(input, boosting, events);
        if self.crashed <= 0.0 {
            // Those that somebody got out of.
            self.car_against_traffic(events);
        } else {
            self.crashed -= DT;
            if self.crashed <= 0.0 {
                self.crashed = 0.0;
                self.respawn();
            }
        }
    }

    /// The car on the course: heights, walls, movers and pits.
    pub(crate) fn feel(&mut self, input: Input, boosting: bool, events: &mut Vec<Event>) {
        let Some(round) = self.putt else { return };
        let (hole, ticks) = (round.map(), round.ticks(self.tick));
        let was = self.car.body();
        self.car.step(input, boosting, self.road, self.harm, self.weather, DT);
        let (forward, long) = (self.car.speed * self.car.drift.cosine(), self.car.kind.spec().half_length * 1.24);
        if long > AXLES && self.car.fall.y <= hole.floor(was.x, was.s) + 0.1 {
            let share = ((ALL_STEER.1 - forward.abs()) / (ALL_STEER.1 - ALL_STEER.0)).clamp(0.0, 1.0);
            let (sin, cos) = self.car.steered.sine_cosine();
            self.car.yaw = wrap(self.car.yaw + forward * sin / cos * (1.0 / AXLES - 1.0 / long) * share * DT);
        }
        let mut b = self.car.body();
        let mut fall = self.car.fall;

        if fall.y > hole.floor(was.x, was.s) + 0.1 {
            // Tires do nothing in the air.
            (b.vx, b.vs) = (was.vx, was.vs);
            b.spin = was.spin;
        } else if self.car.speed.abs() > 0.3 || input.throttle.max(input.brake) > 0.02 && !input.handbrake {
            // A parked car stays where it is.
            let (across, along) = hole.slope(b.x, b.s);
            b.vx -= GRAVITY * across * DT;
            b.vs -= GRAVITY * along * DT;
        }
        if hole.floor(b.x, b.s) > fall.y + KERB {
            // The side of a pit, from down there.
            (b.x, b.s, b.vx, b.vs) = (was.x, was.s, 0.0, 0.0);
        }
        fall.rise -= GRAVITY * DT;
        fall.y += fall.rise * DT;
        let floor = hole.floor(b.x, b.s);
        if fall.y <= floor {
            let (across, along) = hole.slope(b.x, b.s);
            let climb = across * b.vx + along * b.vs;
            let drop = fall.rise - climb;
            fall = Fall { y: floor, rise: if drop < -4.0 { climb - drop * 0.2 } else { climb } };
        }
        b.y = fall.y;

        let (mut hardest, mut touched, mut shoved) = (Blow::default(), false, false);
        for mut other in hole.solids(&b.clone(), self.car.kind.spec().height, Some(ticks)) {
            let Some(contact) = b.touches(&other) else { continue };
            shoved |= other.vx != 0.0 || other.vs != 0.0;
            let push = b.collide(&mut other, contact.eased(AWAY));
            let lost = push / b.mass;
            if lost > hardest.lost {
                hardest = Blow::on(&b, lost, contact.at, contact.normal);
            }
            touched = true;
        }
        self.car.take(&b);
        self.car.fall = fall;
        if touched {
            // What moves by itself is there for fun, and only shoves. It may do so many times in a row.
            let again = shoved && self.touched > 0.0;
            if shoved {
                self.touched = 0.5;
            } else {
                self.wear(hardest, events);
            }
            events.push(if hardest.lost > 1.5 && !again { Event::Bump(hardest.lost) } else { Event::Scrape });
        }
        if self.crashed <= 0.0 && fall.y < -PIT_DEPTH / 2.0 && hole.pits.iter().any(|p| p.has(b.x, b.s)) {
            self.crashed = IN_PIT;
            events.push(Event::FellIn);
        }
    }

    /// Whoever is stuck, or tired of turning round, holds the button for repairs, and is put behind the ball. It costs no
    /// more than the time it takes.
    fn ask_for_help(&mut self, input: Input) {
        let waits = self.putt.is_none_or(|round| round.done) || self.crashed > 0.0;
        if waits || !input.fix {
            self.fixing = 0.0;
            return;
        }
        let before = self.fixing;
        // Once for each time it is pressed.
        self.fixing = (before + DT / ASK).min(1.0);
        if before < 1.0 && self.fixing >= 1.0 {
            self.stand_behind_ball();
        }
    }

    /// Puts the car where it only has to drive straight on, or as near to that as there is room.
    fn stand_behind_ball(&mut self) {
        let Some(round) = self.putt else { return };
        let (hole, ball, spec) = (round.map(), self.ball.pos, self.car.kind.spec());
        let target = hole.aim((ball.x, ball.s));
        let way = (target.0 - ball.x).angle_over(target.1 - ball.s);
        for turn in [0.0_f32, 0.3, -0.3, 0.6, -0.6, 1.0, -1.0, 1.5, -1.5, 2.1, -2.1, 2.8, -2.8] {
            for room in [9.0, 6.0, 3.5] {
                let yaw = wrap(way + turn);
                let (sin, cos) = yaw.sine_cosine();
                let away = spec.half_length + BALL_RADIUS + room;
                let (x, s) = (ball.x - sin * away, ball.s - cos * away);
                let mut car = Car { x, s, yaw, damage: self.car.damage, ailing: self.car.ailing, ..Car::new(self.car.kind) };
                car.fall.y = hole.floor(x, s);
                let body = car.body();
                let free = |mut b: Body| {
                    b.half_width += 0.2;
                    b.half_length += 0.2;
                    !hole.solids(&b, spec.height, Some(round.ticks(self.tick))).any(|other| b.touches(&other).is_some())
                };
                if hole.inside(x, s) && hole.is_clear((x, s), (ball.x, ball.s)) && free(body) {
                    self.car = car;
                    return;
                }
            }
        }
        self.respawn();
    }
}

// ------------------------------------------------------------------- On foot

/// How high people step up without jumping, and how much room they need under a roof.
const STEP_UP: f32 = 0.6;
const HEAD: f32 = 1.8;

impl Hole {
    /// Whether somebody has room to stand there.
    fn has_room(&self, x: f32, s: f32) -> bool {
        let clear = |w: &putt::Wall| {
            let at = Self::nearest(w, x, s);
            (x - at.0).long_side(s - at.1) > WALL_HALF + foot::GIRTH
        };
        self.inside(x, s) && self.walls.iter().chain(&self.cliffs).all(clear) && !self.pits.iter().any(|p| p.has(x, s))
    }
}

impl Walker {
    /// Moves for one step on the course, as `go` does on a road. Returns how fast a mover came at them, if that
    /// knocked them over.
    pub(crate) fn go_on_felt(&mut self, hole: &Hole, ticks: u32) -> Option<f32> {
        let was = (self.x, self.s);
        self.vy -= GRAVITY * DT;
        self.x += self.vx * DT;
        self.y += self.vy * DT;
        self.s += self.vs * DT;
        if hole.floor(self.x, self.s) > self.y + STEP_UP {
            // The side of something higher.
            (self.x, self.s, self.vx, self.vs) = (was.0, was.1, 0.0, 0.0);
        }
        let mut hit = None;
        for mover in &hole.movers {
            if let Some(b) = solid(mover, ticks, self.y + 0.2, self.y + HEAD) {
                let safe = self.safe > 0.0;
                let mut after = *self;
                match after.meet(&Body { y: self.y, ..b }, HEAD) {
                    Some(_) if safe => {}
                    knocked => {
                        *self = after;
                        hit = hit.or(knocked);
                    }
                }
            }
        }
        for (i, w) in hole.walls.iter().chain(&hole.cliffs).enumerate() {
            let at = Hole::nearest(w, self.x, self.s);
            let (dx, ds) = (self.x - at.0, self.s - at.1);
            let (away, reach) = (dx.long_side(ds), WALL_HALF + foot::GIRTH);
            let top = if i < hole.walls.len() { hole.top_of(w, self.x, self.s) } else { w.height };
            if away >= reach || i >= hole.outline && self.y > top - 0.1 {
                continue;
            }
            let n = if away > 1e-4 { (dx / away, ds / away) } else { (0.0, -1.0) };
            self.x += n.0 * (reach - away);
            self.s += n.1 * (reach - away);
            let into = (self.vx * n.0 + self.vs * n.1).min(0.0);
            self.vx -= n.0 * into * 1.3;
            self.vs -= n.1 * into * 1.3;
        }
        let floor = hole.floor(self.x, self.s);
        // Down a slope they keep their feet on the ground.
        let walks = matches!(self.act, Act::Free | Act::Leaving(_)) && self.vy <= 0.0 && self.y < floor + 0.1;
        if self.y <= floor || walks {
            self.y = floor;
            let bounces = matches!(self.act, Act::Tumbling(_)) && self.vy < -3.0;
            self.vy = if bounces { -self.vy * 0.4 } else { 0.0 };
        }
        hit
    }
}

/// One step of a car that nobody sits in. The movers come on top of this, in `World::shove_empty`.
pub(crate) fn rest(l: &mut Loose, hole: &Hole, dt: f32) {
    let was = l.body;
    let b = &mut l.body;
    l.rise -= GRAVITY * dt;
    b.y += l.rise * dt;
    let ground = hole.floor(b.x, b.s);
    if b.y <= ground + 0.02 {
        let (sin, cos) = b.yaw.sine_cosine();
        let (mut forward, mut side) = (b.vx * sin + b.vs * cos, b.vx * cos - b.vs * sin);
        // Out of gear, but it stays where it was parked.
        if forward.long_side(side) > 0.3 {
            let (across, along) = hole.slope(b.x, b.s);
            forward -= GRAVITY * (across * sin + along * cos) * dt;
            side -= GRAVITY * (across * cos - along * sin) * dt;
        }
        side -= side.clamp(-9.0 * dt, 9.0 * dt);
        forward -= forward.clamp(-3.0 * dt, 3.0 * dt);
        b.spin -= b.spin.clamp(-3.5 * dt, 3.5 * dt);
        (b.vx, b.vs) = (forward * sin + side * cos, forward * cos - side * sin);
    }
    b.yaw = wrap(b.yaw + b.spin * dt);
    b.x += b.vx * dt;
    b.s += b.vs * dt;
    if hole.floor(b.x, b.s) > b.y + KERB {
        (b.x, b.s, b.vx, b.vs) = (was.x, was.s, 0.0, 0.0);
    }
    let ground = hole.floor(b.x, b.s);
    if b.y <= ground {
        let (across, along) = hole.slope(b.x, b.s);
        (b.y, l.rise) = (ground, across * b.vx + along * b.vs);
    }
    for mut other in hole.solids(&was, 1.5, None) {
        if let Some(contact) = b.touches(&other) {
            b.collide(&mut other, contact.eased(AWAY));
        }
    }
}

impl World {
    /// How high the ground is under somebody: 0 on every road.
    pub fn ground(&self, x: f32, s: f32) -> f32 {
        self.putt.map_or(0.0, |round| round.map().floor(x, s))
    }

    /// Whether somebody can stand there who gets out of a car.
    pub(crate) fn can_stand(&self, x: f32, s: f32) -> bool {
        match self.putt {
            Some(round) => round.map().has_room(x, s),
            None => self.road.keep_in(x, s, foot::GIRTH) == x,
        }
    }

    /// The player on foot, for one step.
    pub(crate) fn walk_on_felt(&mut self, w: &mut Walker, events: &mut Vec<Event>) {
        let Some(round) = self.putt else { return };
        let hole = round.map();
        if let Some(hit) = w.go_on_felt(hole, round.ticks(self.tick)) {
            w.safe = 0.6;
            events.push(Event::Thrown(hit));
        }
        if w.y < -PIT_DEPTH / 2.0 && hole.pits.iter().any(|p| p.has(w.x, w.s)) {
            let (x, s) = hole.places[usize::from(self.me) % PLAYERS];
            *w = Walker { y: hole.floor(x, s), ..Walker::at(x, s, 0.0) };
        }
    }

    /// Movers push the cars that nobody sits in, and those in a pit go back to their places.
    pub(crate) fn shove_empty(&mut self) {
        let Some(round) = self.putt else { return };
        let (hole, ticks) = (round.map(), round.ticks(self.tick));
        let first = self.own(0);
        for l in &mut self.loose {
            let b = &mut l.body;
            for mover in &hole.movers {
                let Some(other) = solid(mover, ticks, b.y + 0.2, b.y + 1.5) else { continue };
                let mut other = Body { y: b.y, ..other };
                if let Some(contact) = b.touches(&other) {
                    b.collide(&mut other, contact.eased(AWAY));
                }
            }
            if b.y < -PIT_DEPTH / 2.0 && hole.pits.iter().any(|p| p.has(b.x, b.s)) {
                let (x, s) = hole.places[l.vehicle.saturating_sub(first) as usize % PLAYERS];
                *b = Body { x, y: hole.floor(x, s), s, yaw: 0.0, vx: 0.0, vs: 0.0, spin: 0.0, ..*b };
                l.rise = 0.0;
            }
        }
    }

    /// Done with a hole in a match: out of the car, which is gone until the next one, and beside the cup or where the
    /// car was.
    pub(crate) fn step_aside(&mut self) {
        let Some(round) = &mut self.putt else { return };
        round.watching = true;
        let (hole, sunk) = (round.map(), round.sunk);
        if self.foot.is_none() {
            let (body, damage) = (self.car.body(), self.car.damage);
            let from = if sunk { hole.cup } else { (body.x, body.s) };
            let away = if sunk { putt::CUP_RADIUS + 1.2 } else { 0.0 };
            // On the side of the cup that they came from, or the next one round where there is room.
            let way = (body.x - from.0).angle_over(body.s - from.1);
            let spot = |turn: usize| {
                let (sin, cos) = (way + turn as f32 * 0.8).sine_cosine();
                (from.0 + sin * away, from.1 + cos * away)
            };
            let (x, s) = (0..8).map(spot).find(|p| hole.has_room(p.0, p.1)).unwrap_or(from);
            let yaw = if sunk { (from.0 - x).angle_over(from.1 - s) } else { body.yaw };
            let walker = Walker { y: hole.floor(x, s), ..Walker::at(x, s, wrap(yaw)) };
            self.car = Car { damage, ..Car::new(self.car.kind) };
            self.foot = Some(walker);
            self.follow(&walker);
        }
        if let Some(Walker { act: act @ Act::Entering(..), .. }) = &mut self.foot {
            *act = Act::Free;
        }
        (self.crashed, self.fixing, self.mending) = (0.0, 0.0, None);
        self.put_away(self.ride);
    }

    /// Takes a player's own car off the course until the next hole.
    pub fn put_away(&mut self, vehicle: u32) {
        self.loose.retain(|l| l.vehicle != vehicle);
        self.renumber();
        self.near.retain(|&i| i != vehicle);
        if let Some(taken) = self.taken.get_mut(vehicle as usize) {
            *taken = true;
        }
    }

    /// Another player is done with this hole and on foot, as we do it with ourselves: see `Guest::watching`. Their car,
    /// by its number, is gone, and nobody touches their ball any more. Lasts until the next hole.
    pub fn guest_done(&mut self, id: u8, vehicle: u32) {
        if self.putt.is_none() {
            return;
        }
        if let Some(guest) = self.guests.iter_mut().find(|g| g.id == id) {
            guest.watching = true;
        }
        if !self.drives(vehicle) {
            self.put_away(vehicle);
        }
    }
}

// ------------------------------------------------------------ Balls of others

/// What two balls keep of the speed they meet at. Slower than `GENTLY` they don't bounce apart at all, so
/// that balls come to rest against each other.
const CLACK: f32 = 0.9;
const GENTLY: f32 = 1.0;
/// Balls that touch slower than this (m/s) only lie there.
const LIES: f32 = 0.15;
/// Balls and cars count as apart with this much room between them (m).
const APART: f32 = 0.4;
/// Closer in speed than this (m/s), the player with the lower number settles it.
const TIE: f32 = 0.2;

/// Two balls of the same weight after meeting, and how fast they met. `None` if they don't.
fn bump(one: &Ball, two: &Ball) -> Option<(Ball, Ball, f32)> {
    let d = Vec3 { x: two.pos.x - one.pos.x, y: two.pos.y - one.pos.y, s: two.pos.s - one.pos.s };
    let (away, flat) = ((d.x * d.x + d.y * d.y + d.s * d.s).sqrt(), d.x.long_side(d.s));
    if away >= 2.0 * BALL_RADIUS || flat < 1e-3 {
        return None;
    }
    let n = (d.x / flat, d.s / flat);
    let meeting = (one.vel.x - two.vel.x) * n.0 + (one.vel.s - two.vel.s) * n.1;
    if meeting < LIES {
        return None;
    }
    let j = meeting * if meeting > GENTLY { (1.0 + CLACK) / 2.0 } else { 0.5 };
    let (mut a, mut b) = (*one, *two);
    (a.vel.x, a.vel.s) = (a.vel.x - n.0 * j, a.vel.s - n.1 * j);
    (b.vel.x, b.vel.s) = (b.vel.x + n.0 * j, b.vel.s + n.1 * j);
    Some((a, b, meeting))
}

impl World {
    /// Whether our car and our ball can touch another player's ball. **This is the switch** for the option of a lobby and
    /// for a connection that is too slow: call it whenever either changes, or all the time. On unless told otherwise, on every
    /// course. It takes effect once car and ball are clear of that ball, so nothing jumps, and lasts for the match.
    /// Both players of a pair should be told the same.
    pub fn set_hits(&mut self, id: u8, on: bool) {
        if let Some(guest) = self.guests.iter_mut().find(|g| g.id == id) {
            guest.wants_hits = on;
        }
    }

    /// Before our car and ball meet the others' balls in a step.
    pub(crate) fn mind_guests(&mut self) {
        let spec = self.car.kind.spec();
        let reach = spec.half_length + spec.half_width + BALL_RADIUS + APART;
        let far = |a: Spot, b: Vec3, room: f32| (a.0 - b.x).long_side(a.1 - b.s) > room;
        let ours = self.ball.pos;
        let played = self.putt.is_some_and(|round| !round.done) && !self.ball.teed;
        for g in &mut self.guests {
            let clear = far((ours.x, ours.s), g.ball.pos, 2.0 * BALL_RADIUS + APART);
            if g.hits != g.wants_hits && far((self.car.x, self.car.s), g.ball.pos, reach) && (clear || !g.solid) {
                g.hits = g.wants_hits;
            }
            // All start on the same tee, so they are solid for each other only once they have been apart.
            g.solid = g.hits && played && !g.ball.teed && !g.holed && !g.watching && (g.solid || clear);
        }
    }

    /// Our ball against those of the others, on the putting course. Whoever's ball is faster settles it for both, and reports
    /// the other ball in `struck`, just as if a car had hit it. The slower one waits for that word.
    pub(crate) fn bump_balls(&mut self, events: &mut Vec<Event>) {
        let Some(round) = self.putt else { return };
        for i in 0..self.guests.len() {
            let g = &self.guests[i];
            if !g.solid {
                continue;
            }
            let speed = |b: &Ball| b.vel.x.long_side(b.vel.s);
            let faster = speed(&self.ball) - speed(&g.ball);
            if faster < -TIE || faster < TIE && round.id > g.id {
                continue;
            }
            let Some((ours, theirs, meeting)) = bump(&self.ball, &g.ball) else { continue };
            let id = g.id;
            self.ball = ours;
            self.guests[i].ball = theirs;
            if !self.struck.contains(&id) {
                self.struck.push(id);
            }
            // Which also has the game send our own ball at once.
            events.push(Event::BallTraffic(meeting));
        }
    }

    /// Where the ball goes if the car carries on as it is now and touches it within `seconds`: its way for some seconds from
    /// there, and whether that ends in the hole. On the putting course the movers are where they will be by then, and the way
    /// ends at another ball that is in the way.
    pub fn aim(&self, lob: bool, seconds: f32, ahead: f32) -> Option<(Vec<Vec3>, BallEvent)> {
        let Some(round) = self.putt.filter(|round| !round.done) else {
            let after = upcoming_hit(&self.car, &self.ball, self.road, lob, seconds)?;
            return self.putt.is_none().then(|| predict(after, self.road, ahead));
        };
        let (hole, from) = (round.map(), round.ticks(self.tick));
        let (mut car, mut ball) = (self.car, self.ball);
        let steps = (seconds / DT) as u32;
        let at = (1..=steps).find(|&n| {
            car.x += car.velocity_x() * DT;
            car.s += car.velocity_s() * DT;
            car.fall.y = hole.floor(car.x, car.s);
            hole.roll(&mut ball, Some(from + n), DT);
            match hit(&car, &ball, lob) {
                Some((after, meant)) if meant > 0.0 => {
                    ball = after;
                    true
                }
                _ => false,
            }
        })?;
        let mut path = vec![ball.pos];
        for n in 1..=(ahead / DT) as u32 {
            let event = hole.roll(&mut ball, Some(from + at + n), DT);
            let others = self.guests.iter().filter(|g| g.hits && !g.ball.teed && !g.holed && !g.watching);
            let blocked = others.into_iter().any(|g| bump(&ball, &g.ball).is_some());
            let over = matches!(event, BallEvent::Holed | BallEvent::Lost) || blocked;
            if n % 12 == 0 || over {
                path.push(ball.pos);
            }
            if over {
                return Some((path, event));
            }
            if ball.vel.x.long_side(ball.vel.s) < 0.1 {
                break;
            }
        }
        Some((path, BallEvent::None))
    }

    /// The ball against the cars that nobody sits in.
    pub(crate) fn off_empty(&self, ball: &mut Ball) {
        for &i in &self.near {
            let Some(l) = self.loose_at(i as usize) else { continue };
            let (b, height) = (l.body, self.traffic.vehicles[i as usize].kind.size().1);
            let (sin, cos) = b.yaw.sine_cosine();
            let (dx, ds) = (ball.pos.x - b.x, ball.pos.s - b.s);
            let (right, forward) = (dx * cos - ds * sin, dx * sin + ds * cos);
            let on = (right.clamp(-b.half_width, b.half_width), forward.clamp(-b.half_length, b.half_length));
            let (across, along) = (right - on.0, forward - on.1);
            let away = across.long_side(along);
            if away >= BALL_RADIUS || away < 1e-3 || ball.pos.y - BALL_RADIUS > b.y + height {
                continue;
            }
            let (across, along) = (across / away, along / away);
            let n = (across * cos + along * sin, along * cos - across * sin);
            ball.pos.x += n.0 * (BALL_RADIUS - away);
            ball.pos.s += n.1 * (BALL_RADIUS - away);
            let meeting = (b.vx - ball.vel.x) * n.0 + (b.vs - ball.vel.s) * n.1;
            if meeting > 0.0 {
                ball.vel.x += n.0 * meeting * (1.0 + OFF_CAR);
                ball.vel.s += n.1 * meeting * (1.0 + OFF_CAR);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::tests::Dice;

    /// Whatever anybody does, in any car and out of it, alone or in a match: nothing leaves the hole or falls through it,
    /// and the button gets every car behind its ball.
    #[test]
    fn nothing_ever_gets_out_of_a_hole() {
        let kinds = [CarKind::GolfCart, CarKind::Bus, CarKind::Bogetta, CarKind::Truck];
        let runs: Vec<_> = (0..putt::HOLES).flat_map(|hole| kinds.map(|kind| (hole, kind))).collect();
        bot::in_parallel(&runs, |&(hole, kind)| {
            let mut dice = Dice(hole as u64 * 16 + kind.index() as u64);
            let mut w = World::with_mode(3, 50.0, Mode::Golf).with_road(Road::PuttPalace).with_car(kind);
            if hole % 2 == 1 {
                w.guide(&[7]);
            }
            let (mut input, mut events, mut out) = (Input::default(), Vec::new(), false);
            for tick in 0..100 * TICK_RATE {
                w.go_to_hole(hole, w.tick + 1);
                let began = w.putt.is_some_and(|round| round.hole == hole) && w.phase == Phase::Playing;
                if tick % 2400 == 0 && began {
                    // Somewhere else, so that all of the hole gets its turn. One time in three on foot.
                    let map = putt::holes()[hole].clone();
                    let mut spot = || loop {
                        let (x, s) = ((dice.spread() + 1.0) / 2.0, (dice.spread() + 1.0) / 2.0);
                        let (x, s) = (map.across.0 + x * (map.across.1 - map.across.0), map.from + s * (map.to - map.from));
                        let body = Body { x, y: map.floor(x, s), s, yaw: 0.0, ..w.car.body() };
                        let hits = map.solids(&body, kind.spec().height, None).any(|other| body.touches(&other).is_some());
                        if map.has_room(x, s) && !hits && !map.roofs.iter().any(|r| r.area.has(x, s)) {
                            return (x, map.floor(x, s), s);
                        }
                    };
                    let (car, ball) = (spot(), spot());
                    let speed = Vec3 { x: dice.spread() * 25.0, y: 0.0, s: dice.spread() * 25.0 };
                    w.loose.clear();
                    w.renumber();
                    (w.foot, w.crashed, w.mending) = (None, 0.0, None);
                    w.car = Car { x: car.0, s: car.2, fall: Fall { y: car.1, rise: 0.0 }, ..Car::new(kind) };
                    w.ball = Ball { vel: speed, teed: false, ..Ball::resting_at(ball.0, ball.2) };
                    w.ball.pos.y += ball.1;
                    out = tick % 7200 == 0;
                    if let Some(round) = &mut w.putt {
                        round.card[hole] = 0;
                    }
                }
                let mut on = |n: u64| dice.roll() % n == 0;
                if tick % 48 == 0 {
                    let way = [-1.0, 0.0, 1.0][usize::from(on(2)) + usize::from(on(2))];
                    let back = on(5);
                    input = Input {
                        steer: way, throttle: f32::from(!back), brake: f32::from(back), boost: on(3), lob: on(4),
                        door: std::mem::take(&mut out) || w.foot.is_some() && on(3),
                        walk: (way, if back { -1.0 } else { 1.0 }), run: true, jump: on(6), ..Input::default()
                    };
                }
                w.step(input, &mut events);
                input.door = false;
                let round = w.putt.unwrap();
                if w.phase != Phase::Playing || round.hole != hole || round.done {
                    continue;
                }
                let map = round.map();
                let low = |x: f32, s: f32| if map.pits.iter().any(|p| p.has(x, s)) { -PIT_DEPTH - 0.1 } else { map.floor(x, s) - 0.7 };
                let fine = |x: f32, y: f32, s: f32| map.inside(x, s) && y >= low(x, s) && y < 40.0;
                assert!(fine(w.ball.pos.x, w.ball.pos.y, w.ball.pos.s), "hole {} {kind:?} step {tick}: {:?}", hole + 1, w.ball);
                match &w.foot {
                    Some(p) => assert!(fine(p.x, p.y, p.s), "hole {} step {tick}: {p:?}", hole + 1),
                    None => assert!(fine(w.car.x, w.car.fall.y, w.car.s), "hole {} step {tick}: {:?}", hole + 1, w.car),
                }
                for l in &w.loose {
                    assert!(fine(l.body.x, l.body.y, l.body.s), "hole {} {kind:?} step {tick}: {l:?}", hole + 1);
                }
                if tick % 480 == 470 && w.foot.is_none() && w.crashed <= 0.0 && !w.ball.teed {
                    let mut asked = w.clone();
                    asked.ball.vel = Vec3::default();
                    asked.fixing = 0.0;
                    asked.stand_behind_ball();
                    let body = asked.car.body();
                    let blocked = map.solids(&body, kind.spec().height, None).any(|other| body.touches(&other).is_some());
                    assert!(!blocked && map.inside(asked.car.x, asked.car.s), "hole {} {kind:?} {:?} {body:?}", hole + 1, w.ball.pos);
                }
            }
        });
    }
}
