//! Plays the owner's tracks from the `music` folder. Missing folders, missing
//! files and files that cannot be read all just mean silence.

use std::{
    f32::consts::{FRAC_PI_2, PI},
    fs::File,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bevy::log::{info, warn};
use rtrb::Producer;
use symphonia::core::{
    codecs::audio::{AudioDecoder, AudioDecoderOptions},
    errors::Error,
    formats::{FormatReader, TrackType, probe::Hint},
    io::MediaSourceStream,
};

use super::{beat, dsp::Noise};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    Menu,
    Coast,
    City,
    Results,
    /// A sting for the slow motion at the finish.
    Finish,
    Drift,
    Street,
    Beach,
    Putt,
    PuttEvening,
    Quarry,
    Studio,
    /// Whatever the course is.
    Getaway,
    /// Cut Up has tracks of its own, shuffled with those of the stretch it is on.
    CutUpCoast,
    CutUpCity,
    CutUpCanyon,
}

impl Folder {
    /// The tracks of all of these are shuffled together.
    fn names(self) -> &'static [&'static str] {
        match self {
            Folder::Menu => &["menu"],
            Folder::Coast => &["coast"],
            Folder::City => &["city"],
            Folder::Results => &["results"],
            Folder::Finish => &["finish"],
            Folder::Drift => &["drift"],
            Folder::Street => &["street"],
            Folder::Beach => &["beach"],
            Folder::Putt => &["putt"],
            Folder::PuttEvening => &["putt-evening"],
            Folder::Quarry => &["quarry"],
            Folder::Studio => &["studio"],
            Folder::Getaway => &["getaway"],
            Folder::CutUpCoast => &["cut-up", "coast"],
            Folder::CutUpCity => &["cut-up", "city"],
            Folder::CutUpCanyon => &["cut-up", "beach"],
        }
    }

    /// What plays as long as this one has no tracks.
    fn instead(self, course: Folder) -> Option<Folder> {
        match self {
            Folder::PuttEvening => Some(Folder::Putt),
            Folder::Putt | Folder::Quarry => Some(Folder::Beach),
            Folder::Studio => Some(Folder::Coast),
            Folder::CutUpCity => Some(Folder::Street),
            Folder::Getaway => Some(course),
            _ => None,
        }
    }
}

const EXTENSIONS: [&str; 4] = ["ogg", "mp3", "wav", "flac"];
const CROSSFADE_SECONDS: f32 = 2.0;

/// Next to the program first, then where it was started from.
fn default_roots() -> Vec<PathBuf> {
    let program = std::env::current_exe().ok();
    let beside = program.as_ref().and_then(|p| Some(p.parent()?.join("music")));
    // In `Zoomer.app` the program is in Contents/MacOS, where only programs may be.
    let app = program.as_ref().and_then(|p| p.parent()?.parent()).filter(|p| p.ends_with("Contents"));
    let inside = app.map(|p| p.join("Resources/music"));
    let next_to = app.and_then(|p| Some(p.parent()?.parent()?.join("music")));
    let here = std::env::current_dir().ok().map(|p| p.join("music"));
    // Survives an update of the game.
    let own = crate::settings::own_folder().map(|p| p.join("music"));
    let mut roots: Vec<PathBuf> = Vec::new();
    for root in [own, beside, inside, next_to, here].into_iter().flatten().filter_map(|p| p.canonicalize().ok()) {
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    roots
}

/// The music thread. Gets what to play, and what the course would have. Keeps the queue to the mixer full until the game ends.
pub fn run(folders: Receiver<(Folder, Folder)>, mut out: Producer<[f32; 2]>, rate: Arc<AtomicU32>, beat: beat::Shared) {
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
    let mut jukebox = Jukebox::new(default_roots(), seed);
    let mut chunk = [[0.0; 2]; 512];
    let mut listener = beat::Listener::new(beat);
    let room = out.slots();
    loop {
        match folders.recv_timeout(Duration::from_millis(15)) {
            Ok((folder, course)) => {
                jukebox.switch_to(folder, course);
                // A sting begins at once, with a beat of its own.
                if folder == Folder::Finish && jukebox.folder == Some(folder) {
                    listener.forget();
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        while out.slots() >= chunk.len() {
            let hertz = rate.load(Ordering::Relaxed) as f32;
            if !jukebox.fill(&mut chunk, hertz) {
                break;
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
    folder: Option<Folder>,
    /// Still to play before the folder is shuffled again.
    bag: Vec<PathBuf>,
    last: Option<PathBuf>,
    /// The current track is last. Earlier ones are fading out.
    decks: Vec<Deck>,
    rng: Noise,
}

struct Deck {
    track: Track,
    fade: f32,
    leaving: bool,
}

impl Jukebox {
    pub fn new(roots: Vec<PathBuf>, seed: u32) -> Self {
        Self {
            roots,
            folder: None,
            bag: Vec::new(),
            last: None,
            decks: Vec::new(),
            rng: Noise::new(seed),
        }
    }

    fn scan(&self, folder: Folder) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = self
            .roots
            .iter()
            .flat_map(|root| folder.names().iter().filter_map(move |name| std::fs::read_dir(root.join(name)).ok()))
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| {
                let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(extension))
            })
            .collect();
        found.sort();
        found
    }

    pub fn switch_to(&mut self, mut folder: Folder, course: Folder) {
        let mut files = self.scan(folder);
        while let (true, Some(other)) = (files.is_empty(), folder.instead(course)) {
            folder = other;
            files = self.scan(folder);
        }
        if self.folder == Some(folder) {
            return;
        }
        if matches!(folder, Folder::Results | Folder::Finish) && files.is_empty() {
            // Nothing special to play, so the course music carries on.
            return;
        }
        self.folder = Some(folder);
        self.bag.clear();
        // A track that belongs here too just goes on.
        if self.decks.iter().any(|d| !d.leaving) && self.last.as_ref().is_some_and(|last| files.contains(last)) {
            return;
        }
        for deck in &mut self.decks {
            deck.leaving = true;
        }
        // Flicking through screens quickly must not stack up tracks.
        while self.decks.len() > 2 {
            self.decks.remove(0);
        }
        // A sting has to land on its first beat.
        let quiet = self.decks.is_empty() || folder == Folder::Finish;
        self.next(if quiet { 1.0 } else { 0.0 });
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
        while let Some(path) = self.bag.pop() {
            match Track::open(&path) {
                Ok(track) => {
                    info!("music: {}", path.display());
                    self.last = Some(path);
                    self.decks.push(Deck { track, fade, leaving: false });
                    return;
                }
                Err(error) => warn!("skipping {}: {error}", path.display()),
            }
        }
    }

    /// Returns false when there is nothing to play.
    pub fn fill(&mut self, out: &mut [[f32; 2]], rate: f32) -> bool {
        if self.decks.is_empty() {
            return false;
        }
        out.fill([0.0; 2]);
        let step = 1.0 / (CROSSFADE_SECONDS * rate);
        for deck in &mut self.decks {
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
            self.next(1.0);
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
    fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(extension) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(extension);
        }
        let reader = symphonia::default::get_probe()
            .probe(&hint, stream, Default::default(), Default::default())
            .map_err(|e| e.to_string())?;
        let track = reader.default_track(TrackType::Audio).ok_or("no audio in it")?;
        let id = track.id;
        let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("unknown codec")?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .map_err(|e| e.to_string())?;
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
