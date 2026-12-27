//! Adds everything up. Runs inside the audio callback, so it never allocates,
//! locks or waits.

use rtrb::Consumer;

use super::{
    ambience::Ambience,
    dsp::{BLOCK, DcBlock, Limiter, Smooth, Svf, finite, lerp, pan},
    engine::Engine,
    green::{Green, Greens},
    horn::{Horns, Siren},
    players::{OTHERS, Other, Players},
    shots::{Shot, Shots},
    traffic::{Near, Traffic, VOICES},
    voices::{Packet, Speaker, VoiceEffects, Voices},
};

/// What the car is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    pub car: sim::CarKind,
    /// A horn from the shop, see `horn::pick`.
    pub bought: u8,
    pub speed: f32,
    pub throttle: f32,
    pub brake: f32,
    pub boosting: bool,
    /// Free to rev, as on the start line.
    pub neutral: bool,
    pub crashed: bool,
    pub grip_used: f32,
    pub scrape: f32,
    pub horn: bool,
    pub siren: bool,
    /// Nobody is in the car, and it is somewhere else.
    pub away: bool,
    /// Nobody has an engine, as down the hill: there are only the wind and what rattles.
    pub coasts: bool,
    /// How much of it there is to hear, 0..1.
    pub rain: f32,
    /// How much of a disk that turns under the car, 0..1.
    pub hum: f32,
}

/// Volumes as set by the player, 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Volumes {
    pub master: f32,
    pub music: f32,
    pub engine: f32,
    pub sfx: f32,
    pub voice: f32,
}

/// Sent once per rendered frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub drive: Drive,
    pub near: [Option<Near>; VOICES],
    pub others: [Option<Other>; OTHERS],
    pub speakers: [Option<Speaker>; OTHERS],
    pub voice_effects: VoiceEffects,
    pub volumes: Volumes,
    /// The car and traffic can be heard.
    pub world: bool,
    /// The sea can be heard.
    pub sea: bool,
    /// Somebody else leans on a horn, this loud.
    pub angry: f32,
    /// A horn that is tried out in the shop, or 0.
    pub tried: u8,
    /// Music sits quietly in the background.
    pub muffled: bool,
    /// All of Putt Palace, and nothing anywhere else.
    pub green: Green,
    /// How loud a car full of speakers is from here, and where, from -1 on the left to 1.
    pub bass: (f32, f32),
}

#[derive(Clone, Copy, Debug)]
pub enum Command {
    State(State),
    Shot(Shot),
}

/// Loudness steps feel even when the slider is squared.
fn curve(volume: f32) -> f32 {
    let v = finite(volume).clamp(0.0, 1.0);
    v * v
}

/// Music makes room for the driving, and fills the room without it.
const MUSIC_DRIVING: f32 = 0.65;
const MUSIC_ALONE: f32 = 1.1;
/// The player's own siren is on the roof, and may be on for the whole round.
const SIREN_INSIDE: f32 = 0.18;

const TALK_DUCK: f32 = 0.45;

/// What a trunk full of speakers makes of the music: only what is below this, and this much more of it.
const DEEP: f32 = 85.0;
const DEEPER: f32 = 4.5;

pub struct Mixer {
    state: State,
    left_in_block: usize,
    speed: Smooth,
    /// How much of the player's own car there is to hear.
    aboard: Smooth,
    powered: Smooth,
    /// Wind takes longer to change than the engine does.
    air: Smooth,
    engine: Engine,
    ambience: Ambience,
    traffic: Traffic,
    horn: Horns,
    angry: Horns,
    angry_level: Smooth,
    tried: Horns,
    trying: u8,
    siren: Siren,
    players: Players,
    voices: Voices,
    shots: Shots,
    greens: Greens,
    volumes: [Smooth; 5],
    world: Smooth,
    sea: Smooth,
    duck_target: f32,
    duck: Smooth,
    duck_fade: f32,
    muffle: Smooth,
    muffle_low: [Svf; 2],
    music: MusicTap,
    music_room: Smooth,
    bass: [Smooth; 2],
    bass_low: Svf,
    block_dc: [DcBlock; 2],
    limiter: Limiter,
}

impl Mixer {
    pub fn new(rate: f32) -> Self {
        Self {
            state: State::default(),
            left_in_block: 0,
            speed: Smooth::new(0.0, 0.03, rate / BLOCK as f32),
            aboard: Smooth::new(1.0, 0.12, rate),
            powered: Smooth::new(1.0, 0.12, rate),
            air: Smooth::new(0.0, 0.09, rate / BLOCK as f32),
            engine: Engine::new(rate),
            ambience: Ambience::new(rate),
            traffic: Traffic::new(rate),
            horn: Horns::new(rate),
            angry: Horns::new(rate),
            angry_level: Smooth::new(0.0, 0.05, rate),
            tried: Horns::new(rate),
            trying: 0,
            siren: Siren::new(rate),
            players: Players::new(rate),
            voices: Voices::new(rate),
            shots: Shots::new(rate),
            greens: Greens::new(rate),
            volumes: std::array::from_fn(|_| Smooth::new(0.0, 0.03, rate)),
            world: Smooth::new(0.0, 0.05, rate),
            sea: Smooth::new(0.0, 0.3, rate),
            duck_target: 0.0,
            duck: Smooth::new(0.0, 0.004, rate),
            duck_fade: (-1.0 / (0.22 * rate)).exp(),
            muffle: Smooth::new(0.0, 0.18, rate),
            muffle_low: std::array::from_fn(|_| Svf::new(620.0, 0.6, rate)),
            music: MusicTap::new(rate),
            music_room: Smooth::new(MUSIC_ALONE, 0.6, rate),
            bass: std::array::from_fn(|_| Smooth::new(0.0, 0.08, rate)),
            bass_low: Svf::new(DEEP, 0.9, rate),
            block_dc: std::array::from_fn(|_| DcBlock::new(18.0, rate)),
            limiter: Limiter::new(rate),
        }
    }

    pub fn apply(&mut self, command: &Command) {
        match command {
            Command::State(state) => {
                self.state = *state;
                let d = &mut self.state.drive;
                d.speed = finite(d.speed).clamp(0.0, 150.0);
                d.throttle = finite(d.throttle).clamp(0.0, 1.0);
                d.brake = finite(d.brake).clamp(0.0, 1.0);
                self.traffic.follow(&state.near);
                self.players.follow(&state.others);
                self.voices.follow(&state.speakers, state.voice_effects);
                self.greens.follow(&state.green);
            }
            Command::Shot(shot) => {
                self.duck_target = self.duck_target.max(shot.duck);
                self.shots.play(shot);
            }
        }
    }

    pub fn hear(&mut self, packet: Packet) {
        self.voices.hear(packet);
    }

    pub fn tick(&mut self, music: Option<&mut Consumer<[f32; 2]>>) -> [f32; 2] {
        if self.left_in_block == 0 {
            self.left_in_block = BLOCK;
            let d = self.state.drive;
            // A crash or respawn is a jump, and the gearbox needs to see it as one.
            if (d.speed - self.speed.value).abs() > 15.0 {
                self.speed.value = d.speed;
            }
            let speed = self.speed.tick(d.speed);
            self.engine.control(&Drive { speed, ..d });
            let air = self.air.tick(d.speed);
            self.ambience.control(&d, air);
            self.traffic.control();
            let yelp = d.siren && d.horn;
            self.horn.control((d.car, d.bought), d.horn && !yelp, 1.0);
            self.siren.control(d.siren, yelp, 1.0);
            // A big old car with three trumpets, a bit lower than the muscle car's.
            self.angry.control((sim::CarKind::Muscle, 0), self.state.angry > 0.0, 0.84);
            if self.state.angry > 0.0 {
                self.angry_level.value = finite(self.state.angry).clamp(0.0, 1.0);
            }
            // Another one waits until the last one has died away.
            let next = if self.state.tried > 0 { self.state.tried } else { self.trying };
            self.trying = next;
            self.tried.control((sim::CarKind::Coupe, next), self.state.tried > 0, 1.0);
            self.players.control();
            self.voices.control();
            self.greens.control();
        }
        self.left_in_block -= 1;

        let v = self.state.volumes;
        let [master, music_level, engine_level, sfx] = [v.master, v.music, v.engine, v.sfx];
        let master = self.volumes[0].tick(curve(master));
        let music_level = self.volumes[1].tick(curve(music_level))
            * self.music_room.tick(if self.state.world { MUSIC_DRIVING } else { MUSIC_ALONE });
        let engine_level = self.volumes[2].tick(curve(engine_level));
        let sfx = self.volumes[3].tick(curve(sfx));
        let voice_level = self.volumes[4].tick(curve(v.voice));
        let world = self.world.tick(if self.state.world { 1.0 } else { 0.0 });
        let sea = self.sea.tick(if self.state.sea { 1.0 } else { 0.0 });
        self.duck_target *= self.duck_fade;
        let duck = self.duck.tick(self.duck_target);
        // Everything steps back a little when somebody talks.
        let room = (1.0 - duck) * (1.0 - TALK_DUCK * self.voices.talking.value * voice_level.min(1.0));
        let muffle = self.muffle.tick(if self.state.muffled { 1.0 } else { 0.0 });

        let aboard = self.aboard.tick(if self.state.drive.away { 0.0 } else { 1.0 });
        let powered = self.powered.tick(if self.state.drive.coasts { 0.0 } else { 1.0 });
        let engine = self.engine.tick().map(|x| x * aboard * powered);
        let around = self.ambience.tick(self.air.value);
        let traffic = self.traffic.tick();
        let horn = self.horn.tick() + self.angry.tick() * self.angry_level.value;
        let tried = self.tried.tick();
        let siren = self.siren.tick() * SIREN_INSIDE;
        let others = self.players.tick();
        let [shots, ui] = self.shots.tick();
        let song = self.music.tick(music);
        let voices = self.voices.tick();
        let green = self.greens.tick();
        let shore = self.greens.sea();
        // A speaker that is driven too hard: it gives in softly.
        let (loud, side) = self.state.bass;
        let deep = (self.bass_low.tick((song[0] + song[1]) * 0.5).low * DEEPER).tanh();
        let sides = pan(finite(side));
        let bass: [f32; 2] = std::array::from_fn(|i| deep * self.bass[i].tick(finite(loud).clamp(0.0, 1.5) * sides[i]));

        let mut out = [0.0; 2];
        for i in 0..2 {
            let background = ((engine[i] + others.engines[i] * powered) * engine_level
                + (around.world[i] + traffic[i] + siren + others.signals[i] + green[i]) * sfx)
                * room;
            let low = self.muffle_low[i].tick(song[i]).low;
            let song = lerp(song[i], low * 0.5, muffle) * music_level * lerp(1.0, room, 0.7);
            let mix = (background + (shots[i] + horn) * sfx) * world
                + around.sea[i] * shore[i] * sea * sfx * room
                + (ui[i] + tried * 0.7) * sfx
                + voices[i] * voice_level
                + bass[i] * music_level * room * world
                + song;
            out[i] = self.block_dc[i].tick(mix);
        }
        // Volume comes after the limiter, so turning it down changes nothing else.
        self.limiter.tick(out).map(|x| x * master)
    }
}

/// Reads streamed music, and fades instead of clicking if the stream runs dry.
struct MusicTap {
    last: [f32; 2],
    level: f32,
    step: f32,
}

impl MusicTap {
    fn new(rate: f32) -> Self {
        Self { last: [0.0; 2], level: 0.0, step: 1.0 / (0.01 * rate) }
    }

    fn tick(&mut self, stream: Option<&mut Consumer<[f32; 2]>>) -> [f32; 2] {
        match stream.and_then(|s| s.pop().ok()) {
            Some(frame) => {
                self.level = (self.level + self.step).min(1.0);
                self.last = frame.map(|x| finite(x) * self.level);
            }
            None => {
                self.level = 0.0;
                self.last = self.last.map(|x| if x.abs() < 1e-6 { 0.0 } else { x * 0.995 });
            }
        }
        self.last
    }
}
