//! Plays the songs of the game, or a player's own from a `music` folder instead of them. Missing
//! folders, missing files and files that cannot be read all just mean silence.

use std::{
    f32::consts::{FRAC_PI_2, PI},
    fs::File,
    io::Cursor,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use bevy::log::{info, warn};
use rtrb::Producer;
use symphonia::core::{
    codecs::audio::{AudioDecoder, AudioDecoderOptions},
    errors::Error,
    formats::{FormatReader, SeekMode, SeekTo, TrackType, probe::Hint},
    io::{MediaSource, MediaSourceStream},
    units::Time,
};

use super::{beat, dsp::Noise};

/// Folder and name, and what is in the file.
type Song = (&'static str, &'static [u8]);
// `SONGS`: the ones in the program itself. See `build.rs`.
include!(concat!(env!("OUT_DIR"), "/songs.rs"));

/// Where a track comes from.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    File(PathBuf),
    Inside(&'static str, &'static [u8]),
}

impl Source {
    /// Whether it is this one of `protocol::dj::SONGS`.
    fn is_song(&self, song: u8) -> bool {
        let path = match self {
            Source::File(path) => path.as_path(),
            Source::Inside(name, _) => name.as_ref(),
        };
        path.file_stem().is_some_and(|stem| *stem == *format!("mall{}", song + 1))
    }
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Source::File(path) => path.display().fmt(f),
            Source::Inside(name, _) => name.fmt(f),
        }
    }
}

/// What everybody at the mall hears at once: which of `protocol::dj::SONGS`, or none while he is quiet, and when it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub song: Option<u8>,
    pub began: Instant,
    /// Somebody has tipped him, so what was on ends there and then.
    pub cut: bool,
}

/// What to play, what the course would have, and maybe exactly which song.
pub type Order = (Folder, Folder, Option<Cue>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    Menu,
    Coast,
    Results,
    /// A sting for the slow motion at the finish.
    Finish,
    Drift,
    Street,
    Beach,
    Putt,
    PuttEvening,
    Quarry,
    /// Both dirt tracks.
    Dirt,
    Motocross,
    Studio,
    Hill,
    Airport,
    /// Whatever the course is.
    Getaway,
    /// Between the events of a Party Night.
    Party,
    /// A fanfare for the podium, played once.
    PartyWinner,
    /// Cut Up has tracks of its own, shuffled with those of the stretch it is on.
    CutUpCoast,
    CutUpCity,
    CutUpCanyon,
    CutUpMountain,
    CutUpRough,
    /// The places of a Car Meet.
    Mall,
    Casino,
    /// In the casino, while the player digs in the sand, and once for whoever wins big.
    Bunker,
    Jackpot,
}

impl Folder {
    /// The tracks of all of these are shuffled together.
    fn names(self) -> &'static [&'static str] {
        match self {
            Folder::Menu => &["menu"],
            Folder::Coast => &["coast"],
            Folder::Results => &["results"],
            Folder::Finish => &["finish"],
            Folder::Drift => &["drift"],
            Folder::Street => &["street"],
            Folder::Beach => &["beach"],
            Folder::Putt => &["putt"],
            Folder::PuttEvening => &["putt-evening"],
            Folder::Quarry => &["quarry"],
            Folder::Dirt => &["dirt"],
            Folder::Motocross => &["motocross"],
            Folder::Studio => &["studio"],
            Folder::Hill => &["downhill"],
            Folder::Airport => &["airport"],
            Folder::Getaway => &["getaway"],
            Folder::Party => &["party"],
            Folder::PartyWinner => &["party-winner"],
            Folder::CutUpCoast => &["cut-up", "coast"],
            Folder::CutUpCity => &["cut-up", "city"],
            Folder::CutUpCanyon => &["cut-up", "beach"],
            Folder::CutUpMountain => &["cut-up", "drift"],
            Folder::CutUpRough => &["cut-up", "street"],
            Folder::Mall => &["mall"],
            Folder::Casino => &["casino"],
            Folder::Bunker => &["bunker"],
            Folder::Jackpot => &["jackpot"],
        }
    }

    /// What plays as long as this one has no tracks.
    fn instead(self, course: Folder) -> Option<Folder> {
        match self {
            Folder::PuttEvening => Some(Folder::Putt),
            Folder::Putt | Folder::Quarry | Folder::Hill | Folder::Airport => Some(Folder::Beach),
            Folder::Dirt | Folder::Motocross => Some(Folder::Quarry),
            Folder::Studio => Some(Folder::Coast),
            Folder::CutUpCity => Some(Folder::Street),
            Folder::Mall => Some(Folder::Street),
            Folder::Casino => Some(Folder::Studio),
            Folder::Getaway | Folder::Bunker | Folder::Jackpot => Some(course),
            Folder::Party => Some(Folder::Menu),
            Folder::PartyWinner => Some(Folder::Party),
            _ => None,
        }
    }
}

const EXTENSIONS: [&str; 4] = ["ogg", "mp3", "wav", "flac"];
const CROSSFADE_SECONDS: f32 = 2.0;
/// Where a song is cut off: too short to hear two at once, and long enough not to click.
const CUT_SECONDS: f32 = 0.25;
/// Seconds into a song from which on it doesn't begin at its beginning.
const LATE: f32 = 0.5;
/// How long it may be silent between two songs that are played for everybody.
const PATIENCE: Duration = Duration::from_secs(4);

/// Next to the program first, then where it was started from.
fn default_roots() -> Vec<PathBuf> {
    let program = std::env::current_exe().ok();
    let beside = program.as_ref().and_then(|p| Some(p.parent()?.join("music")));
    // In `Zoomer.app` the program is in Contents/MacOS, where only programs may be.
    let app = program.as_ref().and_then(|p| p.parent()?.parent()).filter(|p| p.ends_with("Contents"));
    let next_to = app.and_then(|p| Some(p.parent()?.parent()?.join("music")));
    let here = std::env::current_dir().ok().map(|p| p.join("music"));
    // Survives an update of the game.
    let own = crate::settings::own_folder().map(|p| p.join("music"));
    let mut roots: Vec<PathBuf> = Vec::new();
    for root in [own, beside, next_to, here].into_iter().flatten().filter_map(|p| p.canonicalize().ok()) {
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    roots
}

/// The music thread. Keeps the queue to the mixer full until the game ends.
pub fn run(folders: Receiver<Order>, mut out: Producer<[f32; 2]>, rate: Arc<AtomicU32>, beat: beat::Shared) {
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
    let mut jukebox = Jukebox::new(default_roots(), SONGS, seed);
    let mut chunk = [[0.0; 2]; 512];
    let mut listener = beat::Listener::new(beat.clone());
    let mut plays = None;
    let room = out.slots();
    loop {
        match folders.recv_timeout(Duration::from_millis(15)) {
            Ok((folder, course, cue)) => {
                jukebox.switch_to(folder, course, cue);
                beat.set_own(cue.is_some() && jukebox.cue.is_none());
                // A sting begins at once, with a beat of its own. And nobody hears one while the DJ is quiet.
                let anew = jukebox.cue.is_some_and(|cue| cue.cut || cue.song.is_none());
                if anew || folder == Folder::Finish && jukebox.folder == Some(folder) {
                    listener.forget();
                }
            }
            Err(RecvTimeoutError::Timeout) => jukebox.carry_on(),
            Err(RecvTimeoutError::Disconnected) => return,
        }
        while out.slots() >= chunk.len() {
            let hertz = rate.load(Ordering::Relaxed) as f32;
            if !jukebox.fill(&mut chunk, hertz) {
                break;
            }
            if plays != jukebox.last {
                plays.clone_from(&jukebox.last);
                beat.begins(&plays.as_ref().map(ToString::to_string).unwrap_or_default());
            }
            for frame in chunk {
                let _ = out.push(frame);
            }
            listener.hear(&chunk, hertz, (room - out.slots()) as f32 / hertz);
        }
    }
}

/// Picks tracks and blends between them.
pub struct Jukebox {
    roots: Vec<PathBuf>,
    inside: &'static [Song],
    folder: Option<Folder>,
    /// The song that was asked for, and since when it has been over. The next one is on its way then.
    cue: Option<Cue>,
    over: Option<Instant>,
    /// Still to play before the folder is shuffled again.
    bag: Vec<Source>,
    last: Option<Source>,
    /// The current track is last. Earlier ones are fading out.
    decks: Vec<Deck>,
    rng: Noise,
}

struct Deck {
    track: Track,
    fade: f32,
    leaving: bool,
    /// Seconds that it takes to go.
    goes: f32,
}

impl Jukebox {
    pub fn new(roots: Vec<PathBuf>, inside: &'static [Song], seed: u32) -> Self {
        Self {
            roots,
            inside,
            folder: None,
            cue: None,
            over: None,
            bag: Vec::new(),
            last: None,
            decks: Vec::new(),
            rng: Noise::new(seed),
        }
    }

    fn scan(&self, folder: Folder) -> Vec<Source> {
        let mut found: Vec<Source> = folder.names().iter().flat_map(|name| self.scan_one(name)).collect();
        found.sort();
        found
    }

    /// Whoever puts their own tracks into a folder hears only those there.
    fn scan_one(&self, name: &str) -> Vec<Source> {
        let own: Vec<Source> = self
            .roots
            .iter()
            .filter_map(|root| std::fs::read_dir(root.join(name)).ok())
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| {
                let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(extension))
            })
            .map(Source::File)
            .collect();
        if !own.is_empty() {
            return own;
        }
        let here = |song: &&Song| song.0.split_once('/').is_some_and(|(folder, _)| folder == name);
        self.inside.iter().filter(here).map(|(name, bytes)| Source::Inside(name, bytes)).collect()
    }

    pub fn switch_to(&mut self, mut folder: Folder, course: Folder, cue: Option<Cue>) {
        let mut files = self.scan(folder);
        // Whoever has music of their own there hears that.
        let asked = cue.and_then(|cue| Some((cue, match cue.song {
            Some(song) => Some(files.iter().find(|s| s.is_song(song))?.clone()),
            None => (0..protocol::dj::SONGS.len() as u8).any(|song| files.iter().any(|s| s.is_song(song))).then_some(None)?,
        })));
        let new = asked.as_ref().is_some_and(|(cue, _)| self.cue.is_none_or(|old| old.song != cue.song));
        // Whoever only comes in now has heard nothing of what was cut off.
        let cut = new && self.cue.is_some() && self.folder == Some(folder) && cue.is_some_and(|cue| cue.cut);
        (self.cue, self.over) = (asked.as_ref().map(|a| a.0), None);
        while let (true, Some(other)) = (files.is_empty(), folder.instead(course)) {
            folder = other;
            files = self.scan(folder);
        }
        if self.folder == Some(folder) && !new {
            return;
        }
        if matches!(folder, Folder::Results | Folder::Finish) && files.is_empty() {
            // Nothing special to play, so the course music carries on.
            return;
        }
        self.folder = Some(folder);
        self.bag.clear();
        // A track that belongs here too just goes on.
        if !new && self.decks.iter().any(|d| !d.leaving) && self.last.as_ref().is_some_and(|last| files.contains(last)) {
            return;
        }
        for deck in &mut self.decks {
            (deck.leaving, deck.goes) = (true, if cut { CUT_SECONDS } else { deck.goes });
        }
        // Flicking through screens quickly must not stack up tracks.
        while self.decks.len() > 2 {
            self.decks.remove(0);
        }
        // A sting has to land on its first beat.
        let quiet = self.decks.is_empty() || matches!(folder, Folder::Finish | Folder::PartyWinner | Folder::Bunker | Folder::Jackpot);
        let fade = if quiet { 1.0 } else { 0.0 };
        match asked {
            Some((cue, Some(source))) => {
                let from = cue.began.elapsed().as_secs_f32();
                // From its very first note, if the news of it was quick.
                self.open(source, if cut && from <= LATE { 1.0 } else { fade }, from);
            }
            Some((_, None)) => {}
            None => self.next(fade),
        }
    }

    /// The line to the server may be gone, and the songs go on all the same.
    fn carry_on(&mut self) {
        if self.over.is_some_and(|since| since.elapsed() > PATIENCE) {
            (self.cue, self.over) = (None, None);
            self.next(1.0);
        }
    }

    /// Whether it plays now, from so many seconds in.
    fn open(&mut self, source: Source, fade: f32, from: f32) -> bool {
        match Track::open(&source, from) {
            Ok(track) => {
                info!("music: {source}");
                self.last = Some(source);
                self.decks.push(Deck { track, fade, leaving: false, goes: CROSSFADE_SECONDS });
                true
            }
            Err(error) => {
                warn!("skipping {source}: {error}");
                false
            }
        }
    }

    /// Starts another track from the current folder, skipping broken files.
    fn next(&mut self, fade: f32) {
        let Some(folder) = self.folder else { return };
        if self.bag.is_empty() {
            self.bag = self.scan(folder);
            for i in (1..self.bag.len()).rev() {
                let j = (self.rng.range(0.0, (i + 1) as f32) as usize).min(i);
                self.bag.swap(i, j);
            }
            // Never the same track twice in a row, unless it is the only one.
            if self.bag.len() > 1 && self.bag.last() == self.last.as_ref() {
                self.bag.rotate_right(1);
            }
        }
        while let Some(source) = self.bag.pop() {
            if self.open(source, fade, 0.0) {
                return;
            }
        }
    }

    /// Returns false when there is nothing to play.
    pub fn fill(&mut self, out: &mut [[f32; 2]], rate: f32) -> bool {
        if self.decks.is_empty() {
            return false;
        }
        out.fill([0.0; 2]);
        for deck in &mut self.decks {
            let step = 1.0 / (if deck.leaving { deck.goes } else { CROSSFADE_SECONDS } * rate);
            for frame in out.iter_mut() {
                let Some(sample) = deck.track.tick(rate) else { break };
                deck.fade = (deck.fade + if deck.leaving { -step } else { step }).clamp(0.0, 1.0);
                let gain = (deck.fade * FRAC_PI_2).sin();
                frame[0] += sample[0] * gain;
                frame[1] += sample[1] * gain;
            }
        }
        let current = self.decks.iter().find(|d| !d.leaving);
        // A file with nothing in it is not replaced, or a folder of them would
        // be opened over and over.
        let ended = current.is_some_and(|d| d.track.finished() && d.track.played > 4800);
        self.decks.retain(|d| !d.track.finished() && !(d.leaving && d.fade <= 0.0));
        if ended {
            // The party goes on after the fanfare.
            if self.folder == Some(Folder::PartyWinner) && self.bag.is_empty() {
                self.switch_to(Folder::Party, Folder::Menu, None);
            } else if self.cue.is_some() {
                self.over = Some(Instant::now());
            } else {
                self.next(1.0);
            }
        }
        true
    }

}

/// Half the width of the resampling filter, in source frames.
const REACH: usize = 16;
const PHASES: usize = 256;

/// One file, decoded as it plays and converted to the device's sample rate.
struct Track {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    id: u32,
    scratch: Vec<f32>,
    source: Vec<[f32; 2]>,
    source_rate: f32,
    /// Position of the next output frame within `source`.
    at: f64,
    drained: bool,
    done: bool,
    /// Packets that could not be decoded.
    bad: u32,
    played: u64,
    filter: Vec<[f32; REACH * 2]>,
    filter_for: (f32, f32),
}

impl Track {
    fn open(source: &Source, from: f32) -> Result<Self, String> {
        let (bytes, name): (Box<dyn MediaSource>, PathBuf) = match source {
            Source::File(path) => (Box::new(File::open(path).map_err(|e| e.to_string())?), path.clone()),
            Source::Inside(name, bytes) => (Box::new(Cursor::new(*bytes)), name.into()),
        };
        let stream = MediaSourceStream::new(bytes, Default::default());
        let mut hint = Hint::new();
        if let Some(extension) = name.extension().and_then(|e| e.to_str()) {
            hint.with_extension(extension);
        }
        let mut reader = symphonia::default::get_probe()
            .probe(&hint, stream, Default::default(), Default::default())
            .map_err(|e| e.to_string())?;
        let track = reader.default_track(TrackType::Audio).ok_or("no audio in it")?;
        let id = track.id;
        let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("unknown codec")?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .map_err(|e| e.to_string())?;
        if from > LATE && let Some(time) = Time::try_from_secs_f64(from.into()) {
            // If it can't, it begins at the beginning.
            let _ = reader.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(id) });
        }
        let mut track = Self {
            reader,
            decoder,
            id,
            scratch: Vec::new(),
            source: vec![[0.0; 2]; REACH],
            source_rate: 48_000.0,
            at: REACH as f64,
            drained: false,
            done: false,
            bad: 0,
            played: 0,
            filter: Vec::new(),
            filter_for: (0.0, 0.0),
        };
        // Find out now whether it can be decoded at all.
        track.decode();
        if track.source.len() <= REACH * 2 && track.drained {
            return Err("no sound in it".into());
        }
        Ok(track)
    }

    /// Everything that is in it, from the left side.
    fn all(mut self) -> Vec<f32> {
        while !self.drained {
            self.decode();
        }
        self.source.iter().map(|f| f[0]).collect()
    }

    fn finished(&self) -> bool {
        self.done
    }

    /// Adds at least one more packet of sound, or marks the end.
    fn decode(&mut self) {
        while self.bad < 200 {
            let packet = match self.reader.next_packet() {
                Ok(Some(packet)) => packet,
                _ => break,
            };
            if packet.track_id != self.id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(sound) if sound.frames() > 0 => {
                    self.source_rate = sound.spec().rate().max(1) as f32;
                    let channels = sound.num_planes().max(1);
                    sound.copy_to_vec_interleaved(&mut self.scratch);
                    self.source.extend(
                        self.scratch
                            .chunks_exact(channels)
                            .map(|f| [f[0], if channels > 1 { f[1] } else { f[0] }]),
                    );
                    return;
                }
                Ok(_) => {}
                Err(Error::DecodeError(_) | Error::IoError(_)) => self.bad += 1,
                Err(_) => break,
            }
        }
        self.drained = true;
        self.source.extend([[0.0; 2]; REACH]);
    }

    fn tick(&mut self, rate: f32) -> Option<[f32; 2]> {
        if self.done {
            return None;
        }
        while self.at as usize + REACH >= self.source.len() {
            if self.drained {
                self.done = true;
                return None;
            }
            self.decode();
        }
        if self.filter_for != (self.source_rate, rate) {
            self.filter = make_filter((rate / self.source_rate).min(1.0));
            self.filter_for = (self.source_rate, rate);
        }
        let base = self.at as usize;
        let phase = (self.at - base as f64) as f32 * PHASES as f32;
        let (a, b) = (&self.filter[phase as usize], &self.filter[phase as usize + 1]);
        let between = phase.fract();
        let mut out = [0.0; 2];
        for (i, frame) in self.source[base + 1 - REACH..=base + REACH].iter().enumerate() {
            let weight = a[i] + (b[i] - a[i]) * between;
            out[0] += frame[0] * weight;
            out[1] += frame[1] * weight;
        }
        self.at += (self.source_rate / rate) as f64;
        self.played += 1;
        if self.at > 16_384.0 {
            let spent = self.at as usize - REACH;
            self.source.drain(..spent);
            self.at -= spent as f64;
        }
        Some(out)
    }
}

/// All of a short sound that is in the program.
pub fn whole(bytes: &'static [u8]) -> Vec<f32> {
    Track::open(&Source::Inside("horn.ogg", bytes), 0.0).expect("it came with the game").all()
}

/// Windowed sinc weights for every position between two source frames.
/// `cutoff` is a fraction of the source's own limit.
fn make_filter(cutoff: f32) -> Vec<[f32; REACH * 2]> {
    let reach = REACH as f32;
    (0..=PHASES)
        .map(|phase| {
            let offset = phase as f32 / PHASES as f32;
            let mut weights: [f32; REACH * 2] = std::array::from_fn(|i| {
                let x = i as f32 - (reach - 1.0) - offset;
                let sinc =
                    if x.abs() < 1e-6 { 1.0 } else { (PI * x * cutoff).sin() / (PI * x * cutoff) };
                let w = (x / reach).clamp(-1.0, 1.0);
                sinc * (0.42 + 0.5 * (PI * w).cos() + 0.08 * (2.0 * PI * w).cos())
            });
            let sum: f32 = weights.iter().sum();
            weights.iter_mut().for_each(|w| *w /= sum);
            weights
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever comes in late has to hear the same as the others, and no song may be shorter or longer than the server thinks.
    #[test]
    fn the_songs_of_the_dj_are_as_long_as_they_say_and_can_be_joined_anywhere() {
        let check = |(i, song): (usize, &protocol::dj::Song)| {
            let source = Source::File(format!("{}/../../music/mall/mall{}.ogg", env!("CARGO_MANIFEST_DIR"), i + 1).into());
            assert!(source.is_song(i as u8));
            let all = |from: f32| {
                let mut track = Track::open(&source, from).unwrap();
                while !track.drained {
                    track.decode();
                }
                (track.source.split_off(REACH), track.source_rate)
            };
            let ((whole, rate), (late, _)) = (all(0.0), all(40.0));
            let long = whole.len() as f32 / rate;
            assert!((long - song.seconds).abs() < 0.2, "{}: {long} s", song.name);
            // A second in, as the first packets may still fade in.
            let (skip, reach) = (rate as usize, (rate * 0.1) as usize);
            let off = |shift: usize| (0..1500).map(|k| (late[skip + k][0] - whole[41 * skip + shift - reach + k][0]).abs()).sum::<f32>();
            let best = (0..2 * reach).map(off).fold(f32::MAX, f32::min);
            assert!(best < 1.5, "{} is somewhere else: {best}", song.name);
        };
        std::thread::scope(|s| protocol::dj::SONGS.iter().enumerate().for_each(|song| _ = s.spawn(move || check(song))));
    }
}
