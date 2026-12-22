//! What other players say. Evens out the network, decodes, and places each voice
//! where its car is. Runs inside the audio callback like everything in the mixer.

use opus::{Channels, Decoder};
use protocol::{EARSHOT, MAX_SPOKEN, Spoken, VOICE_FRAME, VOICE_RATE};

use super::{
    dsp::{BLOCK, Ramp, Smooth, Svf, finite, lerp, pan, smoothstep},
    players::OTHERS,
    traffic::doppler,
};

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

/// As in `players::Other`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub dx: f32,
    pub ds: f32,
    pub closing: f32,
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

// ------------------------------------------------------------------ Voices

struct Voice {
    who: Option<Speaker>,
    buffer: Buffer,
    decoder: Option<Decoder>,
    /// Decoded and not played yet.
    sound: [f32; VOICE_FRAME],
    length: usize,
    /// Place in `sound`, and the sample before it.
    at: f32,
    before: f32,
    pitch: Smooth,
    bend: Bend,
    far: [Svf; 2],
    gain: [Ramp; 2],
}

pub struct Voices {
    rate: f32,
    voices: [Voice; OTHERS],
    /// Other sounds make room for somebody who talks.
    pub talking: Smooth,
}

impl Voices {
    pub fn new(rate: f32) -> Self {
        let voice = |_| Voice {
            who: None,
            buffer: Buffer::new(),
            decoder: Decoder::new(VOICE_RATE, Channels::Mono).ok(),
            sound: [0.0; VOICE_FRAME],
            length: 0,
            at: 0.0,
            before: 0.0,
            pitch: Smooth::new(1.0, 0.05, rate / BLOCK as f32),
            bend: Bend::new(rate),
            far: std::array::from_fn(|_| Svf::new(8000.0, 0.7, rate)),
            gain: Default::default(),
        };
        Self {
            rate,
            voices: std::array::from_fn(voice),
            talking: Smooth::new(0.0, 0.12, rate / BLOCK as f32),
        }
    }

    pub fn follow(&mut self, speakers: &[Option<Speaker>; OTHERS]) {
        for voice in &mut self.voices {
            let id = voice.who.map(|w| w.id);
            voice.who = speakers.iter().flatten().find(|s| Some(s.id) == id).copied();
            if id.is_some() && voice.who.is_none() {
                (voice.buffer, voice.length) = (Buffer::new(), 0);
            }
        }
        for speaker in speakers.iter().flatten() {
            let known = self.voices.iter().any(|v| v.who.is_some_and(|w| w.id == speaker.id));
            if !known && let Some(voice) = self.voices.iter_mut().find(|v| v.who.is_none()) {
                voice.who = Some(*speaker);
            }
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
        for voice in &mut self.voices {
            let Some(who) = voice.who else { continue };
            let (mut gain, mut sides, mut pitch, mut top) = (finite(who.gain).clamp(0.0, 2.0), [1.0; 2], 1.0, 9000.0);
            if let Some(place) = who.place {
                // These numbers came over the network.
                let [dx, ds, closing] = [place.dx, place.ds, place.closing].map(finite);
                let distance = (dx * dx + ds * ds + 1.0).sqrt();
                gain *= (1.0 / (1.0 + (distance / 32.0).powi(2)).sqrt())
                    * (1.0 - smoothstep(EARSHOT * 0.5, EARSHOT, distance));
                // Equally loud in the middle as without a place.
                sides = pan(dx / distance * 0.85).map(|g| g * std::f32::consts::SQRT_2);
                pitch = doppler(closing.clamp(-150.0, 150.0), ds, distance);
                top = 1200.0 + 7800.0 / (1.0 + distance / 60.0);
            }
            voice.pitch.tick(pitch);
            for i in 0..2 {
                voice.gain[i].aim(gain * sides[i]);
                voice.far[i].set(top, 0.7, self.rate);
            }
            if voice.buffer.now == Now::Playing {
                loudest = loudest.max(gain);
            }
        }
        self.talking.tick(loudest.min(1.0));
    }

    pub fn tick(&mut self) -> [f32; 2] {
        let mut heard = [0.0; 2];
        for voice in &mut self.voices {
            if voice.who.is_none() {
                continue;
            }
            let sound = voice.pull(VOICE_RATE as f32 / self.rate);
            let sound = voice.bend.tick(sound, voice.pitch.value);
            for i in 0..2 {
                heard[i] += voice.far[i].tick(sound).low * voice.gain[i].tick();
            }
        }
        heard
    }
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
mod tests {
    use super::*;

    fn packet(number: u16, last: bool) -> Packet {
        Packet::new(&Spoken { from: 1, number, last, sound: vec![1] })
    }

    /// Plays while frames arrive at these times, in ms. Returns how much later than it
    /// was said each one is heard, and how many had to be made up.
    fn play(buffer: &mut Buffer, arrivals: &[(u64, u16)]) -> (Vec<u64>, usize) {
        let (mut time, mut made_up, mut delays) = (0, 0, Vec::new());
        let mut coming = arrivals.iter().peekable();
        let end = arrivals.last().unwrap().0 + 500;
        while time < end {
            while let Some(&&(_, n)) = coming.peek().filter(|a| a.0 <= time) {
                buffer.put(packet(n, false));
                coming.next();
            }
            let mut heard = |p: Packet| delays.push(time - p.number as u64 * 20);
            time += match buffer.step() {
                Step::Frame(p) => {
                    heard(p);
                    20
                }
                Step::Both(p, q) => {
                    heard(p);
                    heard(q);
                    20
                }
                Step::Missing(_) => {
                    made_up += 1;
                    20
                }
                Step::Silence => 5,
            };
        }
        (delays, made_up)
    }

    #[test]
    fn a_steady_line_adds_little_delay() {
        let arrivals: Vec<_> = (0..500).map(|n| (n as u64 * 20 + 30, n)).collect();
        let (delays, made_up) = play(&mut Buffer::new(), &arrivals);
        assert_eq!((delays.len(), made_up), (500, MADE_UP), "only once they have stopped");
        // 30 ms on the way, and at most two frames in hand.
        assert!(delays.iter().all(|d| (30..=75).contains(d)), "{delays:?}");
    }

    #[test]
    fn a_stall_is_survived_and_the_delay_comes_back_down() {
        // Nothing for 200 ms after two seconds, and then all of it at once.
        let arrive = |n: u16| {
            let at = n as u64 * 20 + 30;
            (if (2000..2200).contains(&at) { 2200 } else { at }, n)
        };
        let arrivals: Vec<_> = (0..2000).map(arrive).collect();
        let mut buffer = Buffer::new();
        let (delays, made_up) = play(&mut buffer, &arrivals);
        let worst = *delays.iter().max().unwrap();
        assert!(made_up <= 2 * MADE_UP && worst <= 300, "{made_up} {worst}");
        assert!(delays.len() >= 1990, "{}", delays.len());
        // Ten seconds later it is as if nothing had happened.
        let later = delays[delays.len() - 1000..].iter().max().unwrap();
        assert!(*later <= 95, "{later}");
        assert_eq!(buffer.now == Now::Idle, true);
    }

    #[test]
    fn sentences_end_and_begin_again() {
        let mut buffer = Buffer::new();
        buffer.put(packet(65534, false));
        buffer.put(packet(65535, false));
        assert!(matches!(buffer.step(), Step::Frame(p) if p.number == 65534));
        // The number starts over, one is missing, and they stop.
        buffer.put(packet(1, true));
        assert!(matches!(buffer.step(), Step::Frame(_)));
        assert!(matches!(buffer.step(), Step::Missing(1)));
        assert!(matches!(buffer.step(), Step::Frame(p) if p.last));
        assert!(matches!(buffer.step(), Step::Silence) && buffer.now == Now::Idle);
        // A short word doesn't wait for more.
        buffer.put(packet(2, true));
        assert!(buffer.starts() && matches!(buffer.step(), Step::Frame(_)));
        // Something from long ago, or far in the future.
        buffer.put(packet(9, false));
        buffer.put(packet(3, false));
        buffer.put(packet(20_000, false));
        assert_eq!((buffer.depth(), buffer.next), (1, 20_000));
    }

    #[test]
    fn voices_bend_and_fade_with_distance() {
        let rate = 48_000.0;
        let mut bend = Bend::new(rate);
        let tone = |i: usize| (i as f32 / rate * 300.0 * std::f32::consts::TAU).sin();
        let mut crossings = 0;
        let mut before = 0.0;
        for i in 0..48_000 {
            let out = bend.tick(tone(i), 1.2);
            assert!(out.abs() < 1.2);
            crossings += usize::from(i > 24_000 && before < 0.0 && out >= 0.0);
            before = out;
        }
        assert!((165..=195).contains(&crossings), "300 Hz became {} Hz", crossings * 2);

        let loudness = |ds: f32| {
            let mut encoder =
                opus::Encoder::new(VOICE_RATE, Channels::Mono, opus::Application::Voip).unwrap();
            let mut voices = Voices::new(rate);
            let place = Some(Place { dx: 3.0, ds, closing: 0.0 });
            voices.follow(&[Some(Speaker { id: 1, gain: 1.0, place }), None, None]);
            let mut sides = [0.0_f32; 2];
            for n in 0..25 {
                let frame: Vec<f32> = (0..VOICE_FRAME).map(|i| tone(n * VOICE_FRAME + i) * 0.5).collect();
                let sound = encoder.encode_vec_float(&frame, MAX_SPOKEN).unwrap();
                voices.hear(Packet::new(&Spoken { from: 1, number: n as u16, last: false, sound }));
                for i in 0..VOICE_FRAME {
                    if i % BLOCK == 0 {
                        voices.control();
                    }
                    let out = voices.tick();
                    sides = [0, 1].map(|s| sides[s].max(out[s].abs()));
                }
            }
            sides
        };
        let (near, far, gone) = (loudness(4.0), loudness(80.0), loudness(EARSHOT + 1.0));
        assert!(near[1] > 0.3 && near[1] > near[0] * 1.3, "from the right: {near:?}");
        assert!(far[1] < near[1] * 0.6 && far[1] > 0.02, "{far:?}");
        assert!(gone[1] < 1e-3, "{gone:?}");
    }
}
