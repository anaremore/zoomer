//! A finished round played alone, small enough to send: which course it was, and all
//! that the player did. `replay` plays it again and gets the same result, on any
//! computer, so nobody has to believe what the record claims.
//!
//! Bytes from strangers are safe to `decode`: nothing in them can make it crash, or use
//! more memory or time than a record of the longest round allowed.

use crate::{
    input::{BUTTONS, Pressed},
    squeeze::{Coder, Guess, Number, Reader, Writer},
    *,
};

/// Goes up with every change that makes any round go differently, on any course. The
/// test in `proof.rs` notices those. Rounds only compare within one version.
///
/// This one is for cars, and motorcycles have their own, so that a change to one of them leaves the leaderboards of the
/// other alone. Both take the next number that neither ever had: after these, 17.
pub const RULES: u16 = 15;
pub const BIKE_RULES: u16 = 16;

/// The version that counts for whoever begins a round with this.
pub fn rules_of(car: CarKind) -> u16 {
    if car.is_bike() { BIKE_RULES } else { RULES }
}

/// Distances between vehicles, by traffic density. The last is an empty road.
pub const SPACINGS: [f32; 4] = [130.0, 80.0, 50.0, 100_000.0];
/// Index of the empty road.
pub const NO_TRAFFIC: u8 = 3;
/// Longest round that can be recorded, from the first light: 15 minutes.
pub const MOST_TICKS: u32 = 15 * 60 * TICK_RATE;
/// Nothing longer is even looked at.
pub const MOST_BYTES: usize = 128 * 1024;
/// The wheel, the pedals and walking count anew at most 60 times a second.
pub const INPUT_EVERY: u32 = TICK_RATE / 60;

const MAGIC: [u8; 3] = *b"ZRR";
const FORMAT: u8 = 1;
const HEAD: usize = 35;

/// What was played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    pub road: Road,
    pub mode: Mode,
    /// Place in `SPACINGS`.
    pub density: u8,
    pub car: CarKind,
    pub harm: Harm,
    /// What it turned out to be, so that a surprise counts among its like.
    pub weather: Weather,
    /// What their own car was on. Only the usual ones count for the leaderboards.
    pub tires: Tires,
    pub seed: u64,
}

impl Setup {
    pub fn world(&self) -> World {
        let spacing = SPACINGS[usize::from(self.density).min(SPACINGS.len() - 1)];
        World::with_mode(self.seed, spacing, self.mode)
            .with_road(self.road)
            .with_harm(self.harm)
            .with_weather(self.weather)
            .with_car(self.car)
            .with_tires(self.tires)
    }

    /// Longest round of this that can be recorded. Nine holes to the last second take longer than any road, and are
    /// played again much faster.
    fn most_ticks(&self) -> u32 {
        if matches!(self.road, Road::PuttPalace | Road::CutUp) { 20 * 60 * TICK_RATE } else { MOST_TICKS }
    }

    /// The step at which play starts for everybody on the leaderboards. An endless run starts rolling.
    pub fn starts(&self) -> u32 {
        if self.road == Road::CutUp { 1 } else { COUNTDOWN_TICKS }
    }

    /// As it is written down. The putting course only knows golf without traffic, whatever was asked for, and bikes only
    /// one kind of tires.
    pub fn plain(self) -> Self {
        let it = Self { tires: if self.car.is_bike() { Tires::Street } else { self.tires }, ..self };
        match self.road {
            Road::PuttPalace => Self { mode: Mode::Golf, density: NO_TRAFFIC, ..it },
            // The density only stirs the seed there. The traffic is that of the endless road.
            Road::CutUp => Self { mode: Mode::Race, density: 2, harm: Harm::Off, weather: Weather::Clear, ..it },
            // One plain run, with nobody else on the hill.
            Road::Downhill => Self { mode: Mode::Race, density: NO_TRAFFIC, harm: Harm::Off, weather: Weather::Clear, ..it },
            _ => it,
        }
    }

    /// What ranks a round of this, the lowest is best. On the putting course strokes are all that counts, and time only
    /// breaks a tie. Elsewhere it is `Outcome::score`.
    pub fn score(&self, outcome: &Outcome) -> u32 {
        match self.road {
            Road::PuttPalace => u32::from(outcome.strokes).saturating_mul(1_000_000).saturating_add(outcome.ticks),
            // The most points are best.
            Road::CutUp => u32::MAX - outcome.points(),
            _ => outcome.score(),
        }
    }
}

/// How a round ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Steps from the green light to the end.
    pub ticks: u32,
    pub strokes: u16,
    pub style_strokes: u8,
}

impl Outcome {
    pub fn of(world: &World) -> Self {
        if world.is_cut_up() {
            // Points take the place of strokes, which there are none of.
            let points = world.points();
            return Self { ticks: world.played, strokes: points as u16, style_strokes: (points >> 16) as u8 };
        }
        Self {
            ticks: world.played,
            strokes: world.strokes.min(u32::from(u16::MAX)) as u16,
            style_strokes: world.style_strokes() as u8,
        }
    }

    /// Points of a run on the endless road.
    pub fn points(&self) -> u32 {
        u32::from(self.style_strokes) << 16 | u32::from(self.strokes)
    }

    /// What ranks it, in steps: the lowest is best. The same formula as `World::score`.
    pub fn score(&self) -> u32 {
        let strokes = u32::from(self.strokes).saturating_sub(self.style_strokes.into());
        self.ticks.saturating_add(strokes.saturating_mul(STROKE_SECONDS as u32 * TICK_RATE))
    }
}

/// From this step on, the player did this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    pub tick: u32,
    pub to: Pressed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recording {
    /// See `RULES`.
    pub rules: u16,
    pub setup: Setup,
    /// The step at which play started, which depends on skipping the introduction.
    pub go: u32,
    /// The computer drove for some of the time, by the player's own account.
    pub helped: bool,
    pub claim: Outcome,
    pub(crate) changes: Vec<Change>,
}

/// Why a record is worth nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not a record, damaged, or not written the way we would.
    Garbage,
    /// Another version of the rules.
    Rules,
    TooLong,
    /// Nobody can be this quick with this car.
    TooFast,
    /// Strokes that can't be made in this time, or in this mode.
    Strokes,
    /// Played again, it ends like this instead, or not at all by then.
    Differs(Option<Outcome>),
}

impl Recording {
    /// The step at which it ends.
    pub fn end(&self) -> u32 {
        self.go.saturating_add(self.claim.ticks).saturating_sub(1)
    }

    /// Whether everything in it is within limits and in order. Always true for what
    /// `Recorder` and `decode` give.
    pub(crate) fn is_sound(&self) -> bool {
        let mut before = Change { tick: 0, to: Pressed::default() };
        // An endless run starts rolling.
        let start = if self.setup.road == Road::CutUp { 1..=1 } else { COUNTDOWN_TICKS..=GO_TICK };
        start.contains(&self.go)
            && self.claim.ticks > 0
            && self.end() <= self.setup.most_ticks()
            && usize::from(self.setup.density) < SPACINGS.len()
            && self.setup == self.setup.plain()
            && CarKind::GARAGE.contains(&self.setup.car)
            && self.changes.iter().all(|c| {
                let fine = c.tick > before.tick && c.tick <= self.end() && c.to.is_sound() && c.to != before.to.held();
                before = *c;
                fine
            })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 * 1024);
        out.extend(MAGIC);
        out.push(FORMAT);
        out.extend(self.rules.to_le_bytes());
        out.extend([
            self.setup.road.index(),
            u8::from(self.setup.mode == Mode::Race),
            self.setup.density,
            self.setup.car.index(),
        ]);
        out.extend(self.setup.seed.to_le_bytes());
        out.extend((self.go as u16).to_le_bytes());
        out.push(u8::from(self.helped));
        out.extend(self.claim.ticks.to_le_bytes());
        out.extend(self.claim.strokes.to_le_bytes());
        out.push(self.claim.style_strokes);
        out.extend((self.changes.len() as u32).to_le_bytes());
        out.push(self.setup.harm.index());
        out.push(self.setup.weather.index());
        // 0 for the usual ones, as in all records from before there were others.
        out.push(self.setup.tires.index());
        debug_assert_eq!(out.len(), HEAD);
        let (mut writer, mut model) = (Writer::new(), Model::new());
        for change in &self.changes {
            model.code(&mut writer, *change);
        }
        out.extend(writer.finish());
        out
    }

    /// What it says about itself, without looking at what the player did: the cheapest way
    /// to find out whether the rest is worth the time.
    pub fn peek(data: &[u8]) -> Result<Self, Refused> {
        Self::head(data).map(|(recording, ..)| recording)
    }

    /// Everything before the inputs, how many of those there should be, and their bytes.
    fn head(data: &[u8]) -> Result<(Self, u32, &[u8]), Refused> {
        if data.len() > MOST_BYTES {
            return Err(Refused::TooLong);
        }
        let mut head = Head(data);
        if head.take()? != MAGIC || head.take()? != [FORMAT] {
            return Err(Refused::Garbage);
        }
        let rules = u16::from_le_bytes(head.take()?);
        let [road, mode, density, car] = head.take()?;
        let mut setup = Setup {
            road: Some(Road::from_index(road)).filter(|r| r.index() == road).ok_or(Refused::Garbage)?,
            mode: *[Mode::Golf, Mode::Race].get(usize::from(mode)).ok_or(Refused::Garbage)?,
            density,
            car: *CarKind::EVERY.get(usize::from(car)).ok_or(Refused::Garbage)?,
            harm: Harm::default(),
            weather: Weather::default(),
            tires: Tires::default(),
            seed: u64::from_le_bytes(head.take()?),
        };
        let go = u32::from(u16::from_le_bytes(head.take()?));
        let [helped] = head.take()?;
        let claim = Outcome {
            ticks: u32::from_le_bytes(head.take()?),
            strokes: u16::from_le_bytes(head.take()?),
            style_strokes: u8::from_le_bytes(head.take()?),
        };
        let count = u32::from_le_bytes(head.take()?);
        let [harm, weather, tires] = head.take()?;
        setup.harm = *Harm::ALL.get(usize::from(harm)).ok_or(Refused::Garbage)?;
        setup.weather = *Weather::ALL.get(usize::from(weather)).ok_or(Refused::Garbage)?;
        setup.tires = *Tires::ALL.get(usize::from(tires)).ok_or(Refused::Garbage)?;
        let recording = Self { rules, setup, go, helped: helped != 0, claim, changes: Vec::new() };
        Ok((recording, count, head.0))
    }

    pub fn decode(data: &[u8]) -> Result<Self, Refused> {
        let (mut recording, count, inputs) = Self::head(data)?;
        // Before the inputs, as this also limits how many of those there can be.
        if !recording.is_sound() || count > recording.end() {
            return Err(Refused::Garbage);
        }
        let (mut reader, mut model) = (Reader::new(inputs), Model::new());
        for _ in 0..count {
            let change = model.code(&mut reader, Change { tick: 0, to: Pressed::default() });
            if !reader.is_sound() || change.tick > recording.end() {
                return Err(Refused::Garbage);
            }
            recording.changes.push(change);
        }
        // There is only one way to write a record down, so that nobody can hand in the
        // same round twice looking different.
        if !recording.is_sound() || recording.encode() != data {
            return Err(Refused::Garbage);
        }
        Ok(recording)
    }

    /// Plays the round again, and gives how it ended if that is what the record claims.
    /// Heavy traffic takes 0.7 s for 4 minutes on one core, so do `check` first.
    pub fn replay(&self) -> Result<Outcome, Refused> {
        let mut playback = self.playback()?;
        loop {
            if let Some(result) = playback.step() {
                return result;
            }
        }
    }

    /// The same one step at a time, for whoever has other things to do in between.
    pub fn playback(&self) -> Result<Playback, Refused> {
        if self.rules != rules_of(self.setup.car) {
            return Err(Refused::Rules);
        }
        if !self.is_sound() {
            return Err(Refused::Garbage);
        }
        let mut world = self.setup.world();
        world.go = self.go;
        Ok(Playback { world, inputs: self.inputs(), end: self.end(), claim: self.claim, events: Vec::new() })
    }

    /// Everything the player did, for a world of one's own.
    pub fn inputs(&self) -> Inputs {
        Inputs { changes: self.changes.clone().into_iter().peekable(), now: Pressed::default(), tick: 0 }
    }
}

/// What the player did, one step after the other.
#[derive(Clone, Debug)]
pub struct Inputs {
    changes: std::iter::Peekable<std::vec::IntoIter<Change>>,
    now: Pressed,
    tick: u32,
}

impl Inputs {
    /// For the step that comes now, starting with the first. Hands off after the last.
    pub fn take(&mut self) -> Input {
        self.tick += 1;
        self.now = self.now.held();
        if let Some(change) = self.changes.next_if(|c| c.tick == self.tick) {
            self.now = change.to;
        }
        self.now.input()
    }
}

/// A round that is being played again.
pub struct Playback {
    pub world: World,
    inputs: Inputs,
    end: u32,
    claim: Outcome,
    events: Vec<Event>,
}

impl Playback {
    /// Gives how it ended once it has.
    pub fn step(&mut self) -> Option<Result<Outcome, Refused>> {
        if self.world.tick >= self.end {
            return Some(Err(Refused::Differs(None)));
        }
        self.world.step(self.inputs.take(), &mut self.events);
        self.events.clear();
        (self.world.phase == Phase::Done).then(|| {
            let outcome = Outcome::of(&self.world);
            if outcome == self.claim { Ok(outcome) } else { Err(Refused::Differs(Some(outcome))) }
        })
    }
}

struct Head<'a>(&'a [u8]);

impl Head<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Refused> {
        let (first, rest) = self.0.split_first_chunk().ok_or(Refused::Garbage)?;
        self.0 = rest;
        Ok(*first)
    }
}

/// Guesses what the player does next.
struct Model {
    last: Change,
    /// How much the wheel turned last time.
    turned: i16,
    gap: Number,
    /// Whether each thing changes, given whether it did the last time.
    changes: [[Guess; 2]; 6],
    was: [bool; 6],
    /// The wheel, by how much it turned before.
    steer: [Number; 6],
    steer_way: [Guess; 3],
    others: [Number; 4],
    others_way: [Guess; 4],
    buttons: [Guess; BUTTONS as usize],
}

impl Model {
    fn new() -> Self {
        Self {
            last: Change { tick: 0, to: Pressed::default() },
            turned: 0,
            gap: Number::NEW,
            changes: [[Guess::EVEN; 2]; 6],
            was: [false; 6],
            steer: [Number::NEW; 6],
            steer_way: [Guess::EVEN; 3],
            others: [Number::NEW; 4],
            others_way: [Guess::EVEN; 4],
            buttons: [Guess::EVEN; BUTTONS as usize],
        }
    }

    /// Writes a change, or reads the next one, depending on the coder. Whatever comes
    /// out of damaged data is some change, and the caller checks whether it makes sense.
    fn code(&mut self, c: &mut impl Coder, change: Change) -> Change {
        let (before, to) = (self.last.to.held(), change.to);
        let after = u32::from(self.gap.code(c, change.tick.wrapping_sub(self.last.tick).min(GAP) as u16));
        let mut tick = self.last.tick.saturating_add(after);
        if after == GAP {
            // Nothing happened for ages.
            tick = tick.saturating_add(c.plain(20, change.tick.wrapping_sub(tick)));
        }
        let differs = [
            to.steer != before.steer,
            to.throttle != before.throttle,
            to.brake != before.brake,
            to.walk.0 != before.walk.0,
            to.walk.1 != before.walk.1,
            to.buttons != before.buttons,
        ];
        for (i, differs) in differs.into_iter().enumerate() {
            self.was[i] = c.bit(&mut self.changes[i][usize::from(self.was[i])], differs);
        }
        let mut now = before;
        if self.was[0] {
            let pace = (u16::BITS - self.turned.unsigned_abs().leading_zeros()).div_ceil(2).min(5);
            let way = &mut self.steer_way[(self.turned.cmp(&0) as i8 + 1) as usize];
            // A hand that turns the wheel likely goes on doing so.
            let guess = before.steer.wrapping_add(self.turned);
            let off = to.steer.wrapping_sub(guess);
            // `signed` has no zero, so make room for it.
            let off = signed(c, way, &mut self.steer[pace as usize], if off < 0 { off } else { off.wrapping_add(1) });
            now.steer = guess.wrapping_add(if off > 0 { off - 1 } else { off });
            self.turned = now.steer.wrapping_sub(before.steer);
        } else {
            self.turned = 0;
        }
        let pairs = [
            (i16::from(before.throttle), i16::from(to.throttle)),
            (i16::from(before.brake), i16::from(to.brake)),
            (i16::from(before.walk.0), i16::from(to.walk.0)),
            (i16::from(before.walk.1), i16::from(to.walk.1)),
        ];
        let mut others = pairs.map(|p| p.0);
        for (i, (from, to)) in pairs.into_iter().enumerate() {
            if self.was[i + 1] {
                others[i] = from.wrapping_add(signed(c, &mut self.others_way[i], &mut self.others[i], to.wrapping_sub(from)));
            }
        }
        (now.throttle, now.brake) = (others[0] as u8, others[1] as u8);
        now.walk = (others[2] as i8, others[3] as i8);
        if self.was[5] {
            for (i, guess) in self.buttons.iter_mut().enumerate() {
                now.buttons ^= u16::from(c.bit(guess, (to.buttons ^ before.buttons) >> i & 1 == 1)) << i;
            }
        }
        self.last = Change { tick, to: now };
        self.last
    }
}

/// Longer gaps than this are written out in full.
const GAP: u32 = u16::MAX as u32;

/// A number that isn't zero, with its sign.
fn signed(c: &mut impl Coder, way: &mut Guess, number: &mut Number, value: i16) -> i16 {
    let less = c.bit(way, value < 0);
    let size = number.code(c, value.unsigned_abs().wrapping_sub(1)).wrapping_add(1) as i16;
    if less { size.wrapping_neg() } else { size }
}

// --------------------------------------------------------------- Recording

/// Sits between the player and a world with only them in it, and writes down what the
/// rules get to see.
///
/// New input counts at once, unless the wheel or a pedal already moved less than 1/60 s
/// ago: then it waits for the rest of that time, 12.5 ms at the very most, and hardly ever
/// in a game that draws up to 60 pictures a second. Buttons never wait. Matches don't use
/// this at all, as their results rest on the word of the server that ran them.
pub struct Recorder {
    setup: Setup,
    tick: u32,
    /// Before this step the wheel and the pedals stay as they are.
    next: u32,
    now: Pressed,
    changes: Vec<Change>,
    pub helped: bool,
}

impl Recorder {
    /// For a fresh `setup.world()`. Skipping its introduction is fine, but nothing else
    /// may be done to it than taking steps with what `take` says.
    pub fn new(setup: Setup) -> Self {
        Self { setup: setup.plain(), tick: 0, next: 0, now: Pressed::default(), changes: Vec::new(), helped: false }
    }

    /// What the player does in the step that comes now, for the world to use.
    pub fn take(&mut self, wanted: Input) -> Input {
        self.tick += 1;
        let wanted = Pressed::of(&wanted);
        let pressed = wanted.buttons != self.now.buttons;
        if !pressed && (wanted == self.now || self.tick < self.next) {
            return self.now.input();
        }
        if self.tick <= self.setup.most_ticks() {
            self.changes.push(Change { tick: self.tick, to: wanted });
        }
        self.next = self.tick + INPUT_EVERY;
        self.now = wanted.held();
        wanted.input()
    }

    /// Call right after the step in which the round ended. Nothing comes back for
    /// a round that can't be recorded, such as one that took too long.
    pub fn finish(self, world: &World) -> Option<Recording> {
        let recording = Recording {
            rules: rules_of(self.setup.car),
            setup: self.setup,
            go: world.go,
            helped: self.helped,
            claim: Outcome::of(world),
            changes: self.changes,
        };
        let whole = world.phase == Phase::Done && world.tick == self.tick && recording.end() == self.tick;
        (whole && recording.is_sound()).then_some(recording)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::exact::Exact;

    /// Whole random numbers, and evenly spread ones from -1 to 1.
    pub struct Dice(pub u64);

    impl Dice {
        pub fn roll(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }

        pub fn spread(&mut self) -> f32 {
            (self.roll() >> 40) as f32 / (1 << 23) as f32 - 1.0
        }
    }

    pub fn setup(road: Road, mode: Mode, density: u8, car: CarKind, seed: u64) -> Setup {
        Setup { road, mode, density, car, harm: Harm::Normal, weather: Weather::Clear, tires: Tires::Street, seed }
    }

    /// A person at a wheel: wants what the bot wants, but gets there with the speed of
    /// a hand, which overshoots, trembles, and is read by a sensor. Feet are no better.
    struct Hands {
        dice: Dice,
        /// How much the hands shake, in degrees.
        shake: f32,
        /// What it is after, as quickly as people make up their minds: the bot changes
        /// its own thirty times a second.
        goal: [f32; 3],
        at: f32,
        speed: f32,
        tremble: f32,
        feet: [f32; 2],
        time: f32,
    }

    impl Hands {
        fn new(seed: u64, shake: f32) -> Self {
            Self { dice: Dice(seed), shake, goal: [0.0; 3], at: 0.0, speed: 0.0, tremble: 0.0, feet: [0.0; 2], time: 0.0 }
        }

        fn drive(&mut self, wanted: Input, dt: f32) -> Input {
            self.time += dt;
            for (goal, wanted) in self.goal.iter_mut().zip([wanted.steer, wanted.throttle, wanted.brake]) {
                *goal += (wanted - *goal) * (9.0 * dt).min(1.0);
            }
            // In degrees, with full lock at 110. A strong hand on the wheel.
            let force = (self.goal[0] * 110.0 - self.at) * 180.0 - self.speed * 20.0 + self.dice.spread() * self.shake * 6000.0;
            self.speed += force * dt;
            self.at += self.speed * dt;
            // Hands shake about ten times a second, and never quite regularly.
            self.tremble += (self.dice.spread() * 3.0 - self.tremble) * (40.0 * dt).min(1.0);
            let shake = ((self.time * 63.0).sine() + self.tremble) * self.shake;
            let sensor = 900.0 / 65_536.0;
            let steer = ((self.at + shake) / sensor).round() * sensor / 110.0;
            for (foot, goal) in self.feet.iter_mut().zip([self.goal[1], self.goal[2]]) {
                *foot += (goal - *foot) * (15.0 * dt).min(1.0);
            }
            let noise = self.dice.spread() * 0.006;
            let pedal = |v: f32| if v > 0.985 { 1.0 } else { ((v + noise - 0.02).max(0.0) * 255.0).round() / 255.0 };
            Input { steer, throttle: pedal(self.feet[0]), brake: pedal(self.feet[1]), ..wanted }
        }
    }

    /// A hand resting on a wheel trembles by about 0.1 mm at the rim, and one that does so
    /// five times as much is far worse than any real one.
    pub const STEADY: f32 = 0.03;

    /// Plays a round with `frames` pictures a second, by the bot, or by a person who shakes this much.
    pub fn play(setup: Setup, frames: u32, shake: Option<f32>) -> (Option<Recording>, World) {
        let mut world = setup.world();
        world.show_intro();
        let mut recorder = Recorder::new(setup);
        let mut hands = shake.map(|shake| Hands::new(setup.seed, shake));
        let (mut wanted, mut drive) = (Input::default(), Input::default());
        let (mut frame, mut events) = (0, Vec::new());
        while world.phase != Phase::Done && world.tick < setup.most_ticks() {
            if world.tick == 500 {
                world.skip_intro();
            }
            if world.tick % 8 == 0 {
                wanted = match world.putt {
                    // The bot knows only roads. This one drives into its ball, and round and round.
                    Some(_) => Input { steer: (world.clock * 0.2).sine(), throttle: 1.0, ..Input::default() },
                    None => bot::drive(&world),
                };
            }
            if world.tick * frames / TICK_RATE != frame || world.tick == 0 {
                frame = world.tick * frames / TICK_RATE;
                drive = hands.as_mut().map_or(wanted, |h| h.drive(wanted, 1.0 / frames as f32));
            }
            // A button lasts one step.
            let now = recorder.take(drive);
            (drive.door, wanted.door) = (false, false);
            world.step(now, &mut events);
            events.clear();
        }
        (recorder.finish(&world), world)
    }

    #[test]
    fn a_recorded_round_plays_back_the_same_and_stays_small() {
        let putt = play(setup(Road::PuttPalace, Mode::Race, 1, CarKind::GolfCart, 5), 60, Some(STEADY)).0;
        for recording in [putt.expect("the round ends"), sample()] {
            let data = recording.encode();
            assert_eq!(Recording::decode(&data).as_ref(), Ok(&recording));
            assert_eq!(recording.check(), Ok(()));
            assert_eq!(recording.replay(), Ok(recording.claim), "{:?}", recording.setup);
            let minutes = recording.end() as f32 / TICK_RATE as f32 / 60.0;
            let long = data.len() as f32 / minutes / 1000.0;
            assert!(long < 5.0, "{long} kB a minute");
        }
    }

    /// The real thing. Playing it takes a while, so all tests share one.
    fn sample() -> Recording {
        static ONCE: std::sync::OnceLock<Recording> = std::sync::OnceLock::new();
        ONCE.get_or_init(|| play(Setup { harm: Harm::Brutal, weather: Weather::Rain, ..setup(Road::CoastBends, Mode::Race, 0, CarKind::Police, 4) }, 60, Some(STEADY)).0.unwrap()).clone()
    }

    #[test]
    fn altered_records_are_found_out() {
        let good = sample();
        assert_eq!(good.replay(), Ok(good.claim));
        let changed = |f: fn(&mut Recording)| {
            let mut r = good.clone();
            f(&mut r);
            r.replay()
        };
        assert!(matches!(changed(|r| r.claim.ticks -= 1), Err(Refused::Differs(None) | Refused::Garbage)));
        assert!(matches!(changed(|r| r.claim.ticks += 1), Err(Refused::Differs(Some(_)))));
        assert!(matches!(changed(|r| r.claim.strokes += 1), Err(Refused::Differs(Some(_)))));
        assert!(matches!(changed(|r| r.setup.seed += 1), Err(Refused::Differs(_))));
        assert!(matches!(changed(|r| r.setup.weather = Weather::Clear), Err(Refused::Differs(_))));
        assert!(matches!(changed(|r| r.setup.tires = Tires::Slick), Err(Refused::Differs(_))));
        assert!(matches!(changed(|r| r.go += 1), Err(Refused::Differs(_) | Refused::Garbage)));
        assert!(matches!(changed(|r| r.changes[400].to.steer ^= 1), Err(Refused::Differs(_))));
        assert_eq!(changed(|r| r.rules += 1), Err(Refused::Rules));
        assert_eq!(changed(|r| r.claim.ticks = u32::MAX), Err(Refused::Garbage));
        assert_eq!(changed(|r| r.go = 0), Err(Refused::Garbage));
        assert_eq!(changed(|r| r.changes.swap(3, 4)), Err(Refused::Garbage));
        let raw = |r: &mut Recording| r.changes[400].to = Pressed::of(&Input { raw_steering: true, help: Help::Relaxed, ..r.changes[400].to.input() });
        assert_eq!(changed(raw), Err(Refused::Garbage));
    }

    /// Every way of being damaged gives an error or another sound record, and never
    /// a crash, a hang or a second way of writing the same thing.
    #[test]
    fn hostile_bytes_are_harmless() {
        let good = sample().encode();
        let mut dice = Dice(7);
        let try_it = |data: &[u8]| {
            if let Ok(r) = Recording::decode(data) {
                assert!(r.is_sound());
                assert_eq!(r.encode(), data);
                let _ = r.check();
            }
        };
        for length in (0..64).chain((64..good.len()).step_by(37)) {
            try_it(&good[..length]);
        }
        for extra in 1..9 {
            assert_eq!(Recording::decode(&[&good[..], &vec![0; extra]].concat()), Err(Refused::Garbage));
        }
        for at in 0..HEAD {
            for bit in 0..8 {
                let mut data = good.clone();
                data[at] ^= 1 << bit;
                try_it(&data);
            }
        }
        for _ in 0..300 {
            let mut data = good.clone();
            for _ in 0..=dice.roll() % 4 {
                let at = dice.roll() as usize % data.len();
                data[at] = dice.roll() as u8;
            }
            try_it(&data);
        }
        for i in 0..600 {
            // Noise after a head that is fine, so that it gets further.
            let mut data = good[..if i % 3 == 0 { 0 } else { HEAD }].to_vec();
            data.extend((0..dice.roll() % 600).map(|_| 0_u8));
            let from = data.len().min(HEAD);
            data[from..].iter_mut().for_each(|b| *b = dice.roll() as u8);
            try_it(&data);
        }
        assert_eq!(Recording::decode(&vec![0; MOST_BYTES + 1]), Err(Refused::TooLong));
        // The most work that a small record can cause.
        let mut data = good[..HEAD].to_vec();
        data[21..25].copy_from_slice(&(MOST_TICKS - GO_TICK).to_le_bytes());
        data[28..32].copy_from_slice(&(MOST_TICKS - GO_TICK).to_le_bytes());
        data.extend(vec![0; MOST_BYTES - HEAD]);
        try_it(&data);
    }
}
