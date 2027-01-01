//! What other players say. Evens out the network, decodes, and places each voice
//! where its car is. Runs inside the audio callback like everything in the mixer.
//!
//! A voice takes up to three ways at once, and glides from one to the other: plain, as it was
//! sent; natural, from where that person is; and over the radio, for those who are far away.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use opus::{Channels, Decoder};
use protocol::{EARSHOT, LOUD, MAX_SPOKEN, Spoken, VOICE_FRAME, VOICE_RATE};

use super::{
    dsp::{BLOCK, Comb, Noise, Ramp, Smooth, Svf, finite, lerp, pan, smoothstep},
    players::OTHERS,
    traffic::doppler,
};

/// What the player listens with, or no effects at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoiceEffects {
    #[default]
    Headphones,
    Speakers,
    Off,
}

impl VoiceEffects {
    /// In the order of their numbers.
    pub const ALL: [Self; 3] = [Self::Headphones, Self::Speakers, Self::Off];

    pub fn name(self) -> &'static str {
        match self {
            Self::Headphones => "Headphones",
            Self::Speakers => "Speakers",
            Self::Off => "Off",
        }
    }
}

/// How loud everybody is whom one hears right now, by their number in the room, as the bits of a float. The sound that is
/// played writes it, and mouths move by it.
static SAID: [AtomicU32; 256] = [const { AtomicU32::new(0) }; 256];

/// How loud this player is in what is played right now: 0 is silence, and 1 as loud as people speak.
pub fn said(id: u8) -> f32 {
    f32::from_bits(SAID[id as usize].load(Relaxed))
}

/// Which frame of them that is, plus 1, or 0 for none. Lips move by it, see `voice::lips`.
static PLAYS: [AtomicU32; 256] = [const { AtomicU32::new(0) }; 256];

/// The number of the frame of this player that is played right now.
pub fn playing(id: u8) -> Option<u16> {
    PLAYS[id as usize].load(Relaxed).checked_sub(1).map(|n| n as u16)
}

/// `Spoken` without any memory of its own, so it can go through a ring buffer.
#[derive(Clone, Copy)]
pub struct Packet {
    from: u8,
    number: u16,
    last: bool,
    length: u8,
    sound: [u8; MAX_SPOKEN],
}

impl Packet {
    pub fn new(spoken: &Spoken) -> Self {
        let mut sound = [0; MAX_SPOKEN];
        let length = spoken.sound.len().min(MAX_SPOKEN);
        sound[..length].copy_from_slice(&spoken.sound[..length]);
        Self { from: spoken.from, number: spoken.number, last: spoken.last, length: length as u8, sound }
    }

    fn sound(&self) -> &[u8] {
        &self.sound[..self.length as usize]
    }
}

/// Another player who may say something.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Speaker {
    pub id: u8,
    /// 1 is as they sent it, 0 is muted.
    pub gain: f32,
    /// None if distance doesn't matter.
    pub place: Option<Place>,
}

/// Where somebody is, as seen from the ear, and what is in between.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// Meters to the right and ahead, and how fast those grow.
    pub right: f32,
    pub ahead: f32,
    pub moves: (f32, f32),
    /// How many closed cars the voice has to get through.
    pub shut: f32,
    /// How much of a roof there is around the two, 0..1.
    pub roof: f32,
    /// From afar they are heard over the radio. Otherwise they fade away.
    pub radio: bool,
    /// Over the radio and always alike, so that nothing depends on the place.
    pub secret: bool,
    /// Through the horns on their roof.
    pub loud: bool,
    /// The step of their last bad crash, 0 before the first. None if a crash changes nothing.
    pub crash: Option<u32>,
}

// ------------------------------------------------------------ Jitter buffer

const SLOTS: usize = 32;
/// Frames to have in hand before somebody is heard: 40 ms, and more on a bad line.
const SHORTEST: usize = 2;
const LONGEST: usize = 10;
/// Frames to make up when the next one is late. After that it is a pause.
const MADE_UP: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum Now {
    Idle,
    /// Somebody has begun to talk. Holds how many steps we have waited.
    Filling(usize),
    Playing,
}

enum Step {
    Frame(Packet),
    /// Two at once, to catch up without a jump.
    Both(Packet, Packet),
    /// It is late or lost: the first, second or third in a row.
    Missing(usize),
    Silence,
}

struct Buffer {
    slots: [Option<Packet>; SLOTS],
    now: Now,
    next: u16,
    target: usize,
    missing: usize,
    /// The fewest frames in hand lately, and for how many frames that is.
    low: usize,
    since: usize,
    /// Seconds without anything late.
    calm: usize,
}

impl Buffer {
    fn new() -> Self {
        Self {
            slots: [None; SLOTS],
            now: Now::Idle,
            next: 0,
            target: SHORTEST,
            missing: 0,
            low: SLOTS,
            since: 0,
            calm: 0,
        }
    }

    fn depth(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    fn slot(&mut self, number: u16) -> &mut Option<Packet> {
        &mut self.slots[number as usize % SLOTS]
    }

    fn put(&mut self, packet: Packet) {
        let ahead = packet.number.wrapping_sub(self.next) as i16;
        if self.now == Now::Idle || ahead >= SLOTS as i16 {
            self.slots = [None; SLOTS];
            (self.now, self.next) = (Now::Filling(0), packet.number);
        } else if ahead < 0 {
            return;
        }
        *self.slot(packet.number) = Some(packet);
    }

    /// Whether the next step starts a sentence.
    fn starts(&self) -> bool {
        matches!(self.now, Now::Filling(_))
    }

    /// What to play next. Silence is a quarter of a frame, the others are a whole one.
    fn step(&mut self) -> Step {
        match self.now {
            Now::Idle => return Step::Silence,
            Now::Filling(waited) => {
                let whole = self.slots.iter().flatten().any(|p| p.last);
                if self.depth() < self.target && waited < self.target * 4 && !whole {
                    self.now = Now::Filling(waited + 1);
                    return Step::Silence;
                }
                (self.now, self.missing, self.low, self.since) = (Now::Playing, 0, SLOTS, 0);
            }
            Now::Playing => {}
        }
        let mut depth = self.depth();
        // Far too much has piled up. Half a second old is worse than a word missing.
        while depth > LONGEST + SHORTEST {
            depth -= usize::from(self.slot(self.next).take().is_some());
            self.next = self.next.wrapping_add(1);
        }
        let Some(packet) = self.slot(self.next).take() else {
            if depth > 0 {
                // It was thrown away on the way here.
                self.next = self.next.wrapping_add(1);
                return Step::Missing(1);
            }
            self.missing += 1;
            if self.missing == 1 {
                (self.target, self.calm) = ((self.target + 1).min(LONGEST), 0);
            }
            if self.missing > MADE_UP {
                self.now = Now::Idle;
                return Step::Silence;
            }
            return Step::Missing(self.missing);
        };
        self.next = self.next.wrapping_add(1);
        self.missing = 0;
        if packet.last {
            self.now = if depth > 1 { Now::Filling(0) } else { Now::Idle };
            return Step::Frame(packet);
        }
        self.low = self.low.min(depth);
        self.since += 1;
        if self.since >= 25 {
            self.calm += 1;
            let extra = self.low > self.target;
            (self.low, self.since) = (SLOTS, 0);
            if self.calm >= 20 {
                (self.target, self.calm) = ((self.target - 1).max(SHORTEST), 0);
            }
            if extra
                && let Some(after) = self.slot(self.next).filter(|p| !p.last)
            {
                *self.slot(self.next) = None;
                self.next = self.next.wrapping_add(1);
                return Step::Both(packet, after);
            }
        }
        Step::Frame(packet)
    }
}

// ------------------------------------------------------------------ Pitch

/// Shifts the pitch of a sound that arrives in real time, for the doppler effect:
/// two read heads run at the new speed and take turns.
struct Bend {
    line: Vec<f32>,
    at: usize,
    phase: f32,
    /// How far the read heads fall back, in samples.
    span: f32,
    wet: Smooth,
}

impl Bend {
    fn new(rate: f32) -> Self {
        let span = 0.03 * rate;
        Self { line: vec![0.0; span as usize + 4], at: 0, phase: 0.0, span, wet: Smooth::new(0.0, 0.05, rate) }
    }

    fn tick(&mut self, input: f32, pitch: f32) -> f32 {
        let length = self.line.len();
        self.line[self.at] = input;
        let read = |phase: f32| {
            let back = phase * self.span;
            let (whole, part) = (back as usize, back.fract());
            let old = |n: usize| self.line[(self.at + length - n) % length];
            lerp(old(whole), old(whole + 1), part)
        };
        let share = 1.0 - (2.0 * self.phase - 1.0).abs();
        let bent = read(self.phase) * share + read((self.phase + 0.5).fract()) * (1.0 - share);
        self.phase = (self.phase + (1.0 - pitch) / self.span).rem_euclid(1.0);
        self.at = (self.at + 1) % length;
        // Two heads that stand still would only make an echo.
        let wet = self.wet.tick(smoothstep(0.01, 0.03, (pitch - 1.0).abs()));
        lerp(input, bent, wet)
    }
}

// ------------------------------------------------------------------- Ways

/// Sound reaches the far ear this much later, in seconds.
const EARS_APART: f32 = 0.0007;
/// Between these distances a voice goes over to the radio, in meters.
const RADIO: (f32, f32) = (45.0, 110.0);

/// What a voice is like right now, worked out once per block.
#[derive(Clone, Copy, Default)]
struct Aim {
    plain: f32,
    near: f32,
    radio: f32,
    /// From -1, on the left, to 1.
    side: f32,
    pitch: f32,
    /// Nothing above this frequency gets through.
    top: f32,
    echo: f32,
    /// How much it sounds like a loudspeaker, 0..1.
    horn: f32,
}

/// How loud somebody is at a distance if voices fade away.
fn fades(distance: f32, loud: bool) -> f32 {
    let (half, reach) = if loud { (150.0, LOUD) } else { (32.0, EARSHOT) };
    (1.0 / (1.0 + (distance / half).powi(2)).sqrt()) * (1.0 - smoothstep(reach * 0.5, reach, distance))
}

fn aim(who: &Speaker, effects: VoiceEffects) -> Aim {
    let gain = finite(who.gain).clamp(0.0, 2.0);
    let plain = Aim { plain: gain, pitch: 1.0, top: 12_000.0, ..Aim::default() };
    let Some(p) = who.place else { return plain };
    let distance = (p.right * p.right + p.ahead * p.ahead + 4.0).sqrt();
    let gain = if p.radio || p.secret { gain } else { gain * fades(distance, p.loud) };
    if effects == VoiceEffects::Off {
        return Aim { plain: gain, ..plain };
    }
    if p.secret {
        return Aim { plain: 0.0, radio: gain, ..plain };
    }
    let (from, to, half) = if p.loud { (LOUD * 0.6, LOUD, 260.0) } else { (RADIO.0, RADIO.1, 70.0) };
    let radio = if p.radio { smoothstep(from, to, distance) } else { 0.0 };
    let near = if p.radio { 1.0 / (1.0 + (distance / half).powi(2)).sqrt() } else { 1.0 };
    let approach = -(p.right * p.moves.0 + p.ahead * p.moves.1) / distance;
    // Air, the windows, and our own head when somebody is behind us.
    let behind = smoothstep(0.0, 0.9, -p.ahead / distance);
    let losses = [1.0 / (1500.0 + 10_500.0 / (1.0 + distance / 60.0)), p.shut / 4500.0, behind / 6000.0];
    Aim {
        plain: 0.0,
        // Halfway both are there, and together about as loud as one.
        near: gain * near * (1.0 - radio).sqrt(),
        radio: gain * radio.sqrt(),
        side: p.right / distance,
        pitch: doppler(approach, 1.0),
        top: losses.iter().map(|x| x * x).sum::<f32>().sqrt().recip(),
        echo: p.roof,
        horn: f32::from(p.loud),
    }
}

/// A voice from where somebody is, for two ears.
struct Near {
    line: Vec<f32>,
    at: usize,
    bend: Bend,
    dull: Svf,
    /// How much later the left and the right ear hear it, in samples, and how much the head takes away.
    late: [Ramp; 2],
    shade: [Ramp; 2],
    soft: [Smooth; 2],
    gain: [Ramp; 2],
}

impl Near {
    fn new(rate: f32) -> Self {
        Self {
            line: vec![0.0; (EARS_APART * rate) as usize + 3],
            at: 0,
            bend: Bend::new(rate),
            dull: Svf::new(12_000.0, 0.7, rate),
            late: Default::default(),
            shade: Default::default(),
            soft: std::array::from_fn(|_| Smooth::new(0.0, 1.0 / (std::f32::consts::TAU * 1800.0), rate)),
            gain: Default::default(),
        }
    }

    fn aim(&mut self, level: f32, side: f32, top: f32, effects: VoiceEffects, rate: f32) {
        let head = effects == VoiceEffects::Headphones;
        // With headphones the delay says where it comes from. Speakers have only the volume.
        let sides = pan(side * if head { 0.55 } else { 0.9 });
        for i in 0..2 {
            let far = if head { (if i == 0 { side } else { -side }).max(0.0) } else { 0.0 };
            self.late[i].aim(far * EARS_APART * rate);
            self.shade[i].aim(far * 0.65);
            // Equally loud in the middle as without a place.
            self.gain[i].aim(level * sides[i] * std::f32::consts::SQRT_2);
        }
        self.dull.set(top, 0.7, rate);
    }

    /// Forgets what was said the last time that anybody listened this way.
    fn wake(&mut self) {
        self.line.fill(0.0);
        self.bend.line.fill(0.0);
    }

    /// For both ears, and what goes into the echo.
    fn tick(&mut self, input: f32, pitch: f32) -> ([f32; 2], f32) {
        let sound = self.dull.tick(self.bend.tick(input, pitch)).low;
        let length = self.line.len();
        self.line[self.at] = sound;
        let mut level = 0.0;
        let heard = std::array::from_fn(|i| {
            let late = self.late[i].tick().clamp(0.0, (length - 2) as f32);
            let old = |n: usize| self.line[(self.at + length - n) % length];
            let x = lerp(old(late as usize), old(late as usize + 1), late.fract());
            let gain = self.gain[i].tick();
            level += gain * 0.5;
            lerp(x, self.soft[i].tick(x), self.shade[i].tick()) * gain
        });
        self.at = (self.at + 1) % length;
        (heard, sound * level)
    }
}

/// A small loudspeaker in the dashboard: no lows, no highs, a little hoarse.
struct Radio {
    low: Svf,
    high: Svf,
    noise: Noise,
    gain: Ramp,
}

impl Radio {
    fn new(rate: f32, seed: u32) -> Self {
        Self { low: Svf::new(330.0, 0.75, rate), high: Svf::new(3600.0, 0.9, rate), noise: Noise::new(seed), gain: Ramp::default() }
    }

    fn tick(&mut self, input: f32, talks: bool) -> f32 {
        // Now and then something crackles, but only while somebody talks.
        let n = self.noise.tick();
        let crackle = if talks && n.abs() > 0.9998 { n * 0.03 } else { 0.0 };
        let low = self.low.tick(input);
        let thin = self.high.tick(input - low.low - low.band + crackle).low * 1.5;
        thin / (1.0 + 0.55 * thin.abs()) * self.gain.tick()
    }
}

/// Two horns on a roof: only the middle of a voice, too loud for them, and it comes back from the houses.
struct Horn {
    low: Svf,
    throat: Svf,
    high: Svf,
    slap: Comb,
}

/// Seconds until the houses answer.
const SLAP: f32 = 0.16;

impl Horn {
    fn new(rate: f32) -> Self {
        Self { low: Svf::new(520.0, 0.8, rate), throat: Svf::new(1550.0, 2.2, rate), high: Svf::new(3400.0, 0.9, rate), slap: Comb::new(SLAP, 0.24, 1800.0, rate) }
    }

    fn tick(&mut self, input: f32) -> f32 {
        let low = self.low.tick(input);
        let thin = input - low.low - low.band;
        let pressed = (thin + self.throat.tick(thin).band * 0.9) * 3.2;
        let out = self.high.tick(pressed / (1.0 + pressed.abs())).low * 0.62;
        self.slap.tick(out)
    }
}

/// The walls of a tunnel. All voices share it.
struct Echo {
    lines: [[Comb; 4]; 2],
    /// Samples until the last of it has died away.
    left: u32,
    lasts: u32,
    /// Closes at once when the player wants no effects.
    open: Smooth,
}

impl Echo {
    fn new(rate: f32) -> Self {
        // No two have a length in common, so that nothing rings.
        let lines = [[0.0297, 0.0371, 0.0419, 0.0531], [0.0313, 0.0353, 0.0443, 0.0509]];
        Self { lines: lines.map(|side| side.map(|t| Comb::new(t, 0.76, 2600.0, rate))), left: 0, lasts: (rate * 2.5) as u32, open: Smooth::new(1.0, 0.03, rate) }
    }

    fn tick(&mut self, input: f32, on: bool) -> [f32; 2] {
        if input.abs() > 1e-5 {
            self.left = self.lasts;
        } else if self.left == 0 {
            return [0.0; 2];
        }
        self.left = self.left.saturating_sub(1);
        let level = self.open.tick(f32::from(on)) * 0.16;
        std::array::from_fn(|i| self.lines[i].iter_mut().map(|line| line.tick(input) - input).sum::<f32>() * level)
    }
}

// ------------------------------------------------------------------- Crash

/// Seconds for which a crash cuts a voice off, and until another one may.
const CUT: f32 = 1.0;
const CUT_EVERY: f32 = 8.0;

/// A crash cuts a voice off, with a little crackle, and lets it come back.
struct Cut {
    /// The last crash we know of.
    seen: Option<u32>,
    /// Seconds since the last cut began, and whether the voice is gone.
    age: f32,
    on: bool,
    open: Smooth,
    /// How loud they have been lately. The crackle stays below that, and there is none for whoever is quiet.
    level: f32,
    fades: f32,
    noise: Noise,
    grain: f32,
    thin: Svf,
    step: f32,
}

impl Cut {
    fn new(rate: f32, seed: u32) -> Self {
        Self {
            seen: None,
            age: CUT_EVERY,
            on: false,
            open: Smooth::new(1.0, 0.012, rate),
            level: 0.0,
            fades: (-1.0 / (0.4 * rate)).exp(),
            noise: Noise::new(seed),
            grain: 0.0,
            thin: Svf::new(1900.0, 0.8, rate),
            step: 1.0 / rate,
        }
    }

    /// `crash` as in `Place`.
    fn follow(&mut self, crash: Option<u32>, effects: VoiceEffects) {
        let wanted = effects != VoiceEffects::Off;
        let new = self.seen.zip(crash).is_some_and(|(old, new)| new > old);
        if new && wanted && self.age >= CUT_EVERY {
            (self.age, self.on) = (0.0, true);
        }
        // At the results everybody is heard at once.
        self.on &= wanted && crash.is_some();
        self.seen = crash;
    }

    fn tick(&mut self, input: f32) -> f32 {
        self.level = (self.level * self.fades).max(input.abs()).max(1e-9);
        self.age += self.step;
        self.on &= self.age < CUT;
        let open = self.open.tick(f32::from(!self.on));
        if !self.on && open > 0.9999 {
            self.open.value = 1.0;
            return input;
        }
        // Many crackles at first, then none, and a few as it comes back.
        let many = 1.0 - smoothstep(0.1, 0.4, self.age) + 0.5 * smoothstep(CUT - 0.25, CUT - 0.1, self.age);
        if self.on && self.noise.tick().abs() < 110.0 * many * self.step {
            self.grain = 1.0;
        }
        self.grain *= 1.0 - 250.0 * self.step;
        let crackle = self.thin.tick(self.noise.tick() * self.grain * self.level * 0.5).band;
        input * open + crackle * (1.0 - open)
    }
}

// ------------------------------------------------------------------ Voices

struct Voice {
    who: Option<Speaker>,
    buffer: Buffer,
    cut: Cut,
    decoder: Option<Decoder>,
    /// Decoded and not played yet.
    sound: [f32; VOICE_FRAME],
    length: usize,
    /// Place in `sound`, and the sample before it.
    at: f32,
    before: f32,
    /// Every number glides, as news of where people are comes in jumps.
    now: [Smooth; 8],
    pitch: f32,
    plain: Ramp,
    near: Near,
    radio: Radio,
    echo: Ramp,
    horn: Horn,
    /// How much of the horn is in it.
    loud: f32,
    /// Only the plain way is in use.
    bare: bool,
}

pub struct Voices {
    rate: f32,
    voices: [Voice; OTHERS],
    echo: Echo,
    effects: VoiceEffects,
    /// Other sounds make room for somebody who talks.
    pub talking: Smooth,
}

impl Voices {
    pub fn new(rate: f32) -> Self {
        let ticks = rate / BLOCK as f32;
        let mut seed = 90;
        let voice = |_| {
            seed += 1;
            let glide = |value: f32, seconds: f32| Smooth::new(value, seconds, ticks);
            Voice {
                who: None,
                buffer: Buffer::new(),
                cut: Cut::new(rate, seed + 40),
                decoder: Decoder::new(VOICE_RATE, Channels::Mono).ok(),
                sound: [0.0; VOICE_FRAME],
                length: 0,
                at: 0.0,
                before: 0.0,
                now: [
                    glide(0.0, 0.03),
                    glide(0.0, 0.03),
                    glide(0.0, 0.03),
                    glide(0.0, 0.04),
                    glide(1.0, 0.05),
                    glide(12_000.0, 0.15),
                    glide(0.0, 0.15),
                    glide(0.0, 0.05),
                ],
                pitch: 1.0,
                plain: Ramp::default(),
                near: Near::new(rate),
                radio: Radio::new(rate, seed),
                echo: Ramp::default(),
                horn: Horn::new(rate),
                loud: 0.0,
                bare: true,
            }
        };
        Self {
            rate,
            voices: std::array::from_fn(voice),
            echo: Echo::new(rate),
            effects: VoiceEffects::default(),
            talking: Smooth::new(0.0, 0.12, ticks),
        }
    }

    pub fn follow(&mut self, speakers: &[Option<Speaker>; OTHERS], effects: VoiceEffects) {
        self.effects = effects;
        // These numbers came over the network.
        let sane = |s: &Speaker| {
            let far = |x: f32| finite(x).clamp(-20_000.0, 20_000.0);
            let fast = |x: f32| finite(x).clamp(-150.0, 150.0);
            let place = s.place.map(|p| Place { right: far(p.right), ahead: far(p.ahead), moves: (fast(p.moves.0), fast(p.moves.1)), ..p });
            Speaker { place, ..*s }
        };
        for voice in &mut self.voices {
            let id = voice.who.map(|w| w.id);
            voice.who = speakers.iter().flatten().find(|s| Some(s.id) == id).map(sane);
            if let Some(id) = id.filter(|_| voice.who.is_none()) {
                SAID[id as usize].store(0, Relaxed);
                PLAYS[id as usize].store(0, Relaxed);
                (voice.buffer, voice.length) = (Buffer::new(), 0);
                // Somebody else may come in their place.
                (voice.cut.seen, voice.cut.on, voice.cut.age) = (None, false, CUT_EVERY);
            }
        }
        for speaker in speakers.iter().flatten() {
            let known = self.voices.iter().any(|v| v.who.is_some_and(|w| w.id == speaker.id));
            if !known && let Some(voice) = self.voices.iter_mut().find(|v| v.who.is_none()) {
                voice.who = Some(sane(speaker));
            }
        }
        for voice in &mut self.voices {
            voice.cut.follow(voice.who.and_then(|w| w.place).and_then(|p| p.crash), effects);
        }
    }

    pub fn hear(&mut self, packet: Packet) {
        let mut voices = self.voices.iter_mut();
        if let Some(voice) = voices.find(|v| v.who.is_some_and(|w| w.id == packet.from)) {
            voice.buffer.put(packet);
        }
    }

    pub fn control(&mut self) {
        let mut loudest = 0.0_f32;
        let dt = BLOCK as f32 / self.rate;
        for voice in &mut self.voices {
            let Some(who) = &mut voice.who else { continue };
            if let Some(p) = &mut who.place {
                (p.right, p.ahead) = (p.right + p.moves.0 * dt, p.ahead + p.moves.1 * dt);
            }
            let a = aim(who, self.effects);
            // Whoever is on the plain way has no side or pitch. The other ways keep theirs until they are silent.
            let to = if a.near + a.radio > 0.0 { [a.side, a.pitch, a.top, a.echo, a.horn] } else { std::array::from_fn(|i| voice.now[i + 3].value) };
            let mut now = [a.plain, a.near, a.radio, to[0], to[1], to[2], to[3], to[4]];
            now.iter_mut().zip(&mut voice.now).for_each(|(x, glide)| *x = glide.tick(*x));
            let [mut plain, near, radio, side, pitch, top, echo, horn] = now;
            let bare = near + radio < 0.0005;
            if voice.bare && !bare {
                voice.near.wake();
            }
            voice.bare = bare;
            // Exactly as loud as it should be in the end, and not nearly.
            if (plain - a.plain).abs() < 0.0005 {
                plain = a.plain;
            }
            voice.pitch = pitch;
            if voice.loud == 0.0 && horn > 0.0 {
                voice.horn.slap.set_length(SLAP, self.rate);
            }
            voice.loud = if horn > 0.001 { horn } else { 0.0 };
            voice.plain.aim(plain);
            if !voice.bare {
                voice.near.aim(near, side, top, self.effects, self.rate);
                voice.radio.gain.aim(radio);
                voice.echo.aim(echo);
            }
            if voice.buffer.now == Now::Playing {
                loudest = loudest.max(a.plain + a.near + a.radio);
            }
        }
        self.talking.tick(loudest.min(1.0));
    }

    pub fn tick(&mut self) -> [f32; 2] {
        let (mut heard, mut walls) = ([0.0; 2], 0.0);
        for voice in &mut self.voices {
            if voice.who.is_none() {
                continue;
            }
            let sound = voice.pull(VOICE_RATE as f32 / self.rate);
            let sound = voice.cut.tick(sound);
            let mut both = [sound * voice.plain.tick(); 2];
            if !voice.bare {
                let (near, rings) = voice.near.tick(if voice.loud > 0.0 { lerp(sound, voice.horn.tick(sound), voice.loud) } else { sound }, voice.pitch);
                let radio = voice.radio.tick(sound, voice.buffer.now == Now::Playing);
                walls += rings * voice.echo.tick();
                both = std::array::from_fn(|i| both[i] + near[i] + radio);
            }
            heard = std::array::from_fn(|i| heard[i] + both[i]);
        }
        let echo = self.echo.tick(walls, self.effects != VoiceEffects::Off);
        std::array::from_fn(|i| heard[i] + echo[i])
    }
}

/// How far a mouth is open for this average of the squares. Everybody arrives about equally loud, see `mic`.
pub fn opens(power: f32) -> f32 {
    let loud = 10.0 * (power + 1e-9).log10();
    smoothstep(-42.0, -16.0, loud)
}

impl Voice {
    /// The next sample at the speed of the sound card.
    fn pull(&mut self, step: f32) -> f32 {
        while self.at >= self.length as f32 {
            if self.length == 0 && self.buffer.now == Now::Idle {
                self.at = 0.0;
                self.before = 0.0;
                return 0.0;
            }
            self.at -= self.length as f32;
            self.before = if self.length > 0 { self.sound[self.length - 1] } else { 0.0 };
            self.decode();
            if let Some(who) = &self.who {
                let power = self.sound.iter().map(|x| x * x).sum::<f32>() / VOICE_FRAME as f32;
                SAID[who.id as usize].store(opens(power).to_bits(), Relaxed);
                let number = if self.length == VOICE_FRAME { u32::from(self.buffer.next.wrapping_sub(1)) + 1 } else { 0 };
                PLAYS[who.id as usize].store(number, Relaxed);
            }
        }
        let whole = self.at as usize;
        let from = if whole == 0 { self.before } else { self.sound[whole - 1] };
        let value = lerp(from, self.sound[whole], self.at.fract());
        self.at += step;
        value
    }

    fn decode(&mut self) {
        let starts = self.buffer.starts();
        let step = self.buffer.step();
        let Some(decoder) = self.decoder.as_mut().filter(|_| !matches!(step, Step::Silence)) else {
            self.length = if self.buffer.now == Now::Idle { 0 } else { VOICE_FRAME / 4 };
            self.sound.fill(0.0);
            return;
        };
        if starts {
            let _ = decoder.reset_state();
        }
        // Errors leave silence. Whatever arrives was checked only for its length.
        let mut decode = |bytes: &[u8], out: &mut [f32; VOICE_FRAME]| {
            let length = decoder.decode_float(bytes, out, false).unwrap_or(0);
            out[length.min(VOICE_FRAME)..].fill(0.0);
            out.iter_mut().for_each(|x| *x = finite(*x).clamp(-1.5, 1.5));
        };
        self.length = VOICE_FRAME;
        match step {
            Step::Frame(packet) => decode(packet.sound(), &mut self.sound),
            Step::Both(first, second) => {
                let mut after = [0.0; VOICE_FRAME];
                decode(first.sound(), &mut self.sound);
                decode(second.sound(), &mut after);
                for (i, (now, after)) in self.sound.iter_mut().zip(after).enumerate() {
                    *now = lerp(*now, after, i as f32 / VOICE_FRAME as f32);
                }
            }
            Step::Missing(nth) => {
                decode(&[], &mut self.sound);
                // Gone by the end of the last one that is made up.
                let whole = (MADE_UP * VOICE_FRAME) as f32;
                for (i, x) in self.sound.iter_mut().enumerate() {
                    *x *= 1.0 - ((nth - 1) * VOICE_FRAME + i) as f32 / whole;
                }
            }
            Step::Silence => {}
        }
    }
}

#[cfg(test)]
mod takes;

#[cfg(test)]
mod tests {
    use super::*;

    /// Mouths open with what is played, and shut when it ends.
    #[test]
    fn whoever_is_heard_opens_their_mouth() {
        let mut coder = opus::Encoder::new(VOICE_RATE, Channels::Mono, opus::Application::Voip).unwrap();
        let mut voices = Voices::new(48_000.0);
        voices.follow(&[Some(Speaker { id: 201, gain: 1.0, place: None }), None, None, None, None], VoiceEffects::Headphones);
        let mut open = Vec::new();
        for i in 0..60 * VOICE_FRAME {
            if i % VOICE_FRAME == 0 {
                open.push(said(201));
                let number = i / VOICE_FRAME;
                if number < 30 {
                    let sound: Vec<f32> = (0..VOICE_FRAME).map(|n| (n as f32 * 0.05).sin() * 0.2).collect();
                    let sound = coder.encode_vec_float(&sound, MAX_SPOKEN).unwrap();
                    voices.hear(Packet::new(&Spoken { from: 201, number: number as u16, last: number == 29, sound: sound.into() }));
                }
            }
            voices.tick();
        }
        assert!(open[0] == 0.0 && open[10..28].iter().all(|x| *x > 0.6) && open[45..].iter().all(|x| *x == 0.0), "{open:.2?}");
    }

    #[test]
    fn effects_can_be_off_and_no_secret_is_told() {
        let place = Place { right: 12.0, ahead: -30.0, moves: (3.0, 25.0), shut: 2.0, roof: 1.0, radio: true, secret: false, loud: false, crash: Some(0) };
        let heard = |place: Option<Place>, effects: VoiceEffects| {
            let mut coder = opus::Encoder::new(VOICE_RATE, Channels::Mono, opus::Application::Voip).unwrap();
            let mut voices = Voices::new(48_000.0);
            voices.follow(&[Some(Speaker { id: 1, gain: 1.0, place }), None, None, None, None], effects);
            // Long enough for the loudness to have settled.
            (0..40 * VOICE_FRAME).map(|i| {
                if i % VOICE_FRAME == 0 {
                    let sound: Vec<f32> = (0..VOICE_FRAME).map(|n| (n as f32 * 0.05).sin() * 0.3).collect();
                    let sound = coder.encode_vec_float(&sound, MAX_SPOKEN).unwrap();
                    voices.hear(Packet::new(&Spoken { from: 1, number: (i / VOICE_FRAME) as u16, last: false, sound: sound.into() }));
                }
                if i % BLOCK == 0 {
                    voices.control();
                }
                voices.tick()
            }).skip(20 * VOICE_FRAME).collect::<Vec<_>>()
        };
        let plain = heard(None, VoiceEffects::Headphones);
        assert!(plain.iter().all(|x| x[0] == x[1]) && plain.iter().any(|x| x[0].abs() > 0.1));
        assert!(heard(Some(place), VoiceEffects::Off) == plain);
        // The robber is on the radio, the same from everywhere.
        let robber = |place: Place, effects: VoiceEffects| heard(Some(Place { secret: true, ..place }), effects);
        let radio = robber(place, VoiceEffects::Headphones);
        let elsewhere = Place { right: 0.0, ahead: 900.0, moves: (0.0, -40.0), shut: 0.0, roof: 0.0, ..place };
        assert!(radio == robber(elsewhere, VoiceEffects::Headphones) && radio != plain);
        assert!(radio.iter().all(|x| x[0] == x[1]) && radio.iter().any(|x| x[0].abs() > 0.02));
        assert!(robber(place, VoiceEffects::Off) == plain);
        assert!(heard(Some(place), VoiceEffects::Headphones).iter().any(|x| x[0] != x[1]));
        // With distance as the rule it only gets quieter, on both sides alike.
        let faint = heard(Some(Place { radio: false, ..place }), VoiceEffects::Off);
        assert!(faint.iter().zip(&plain).all(|(f, p)| f[0] == f[1] && f[0].abs() <= p[0].abs()));
    }
}
