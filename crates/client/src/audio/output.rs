//! Gets mixed sound to the speakers. Everything slow happens on its own
//! thread, and the game runs the same when there is no sound device at all.

use std::{
    io::{Seek, SeekFrom, Write},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use bevy::log::{info, warn};
use cpal::{
    ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rtrb::{Consumer, Producer, RingBuffer};

use super::{
    beat,
    mixer::{Command, Mixer},
    music::{self, Cue, Folder},
    voices::Packet,
    wav,
};

pub enum Mode {
    Speakers,
    /// Write what would be heard to a WAV file, and play nothing.
    Capture(PathBuf),
    /// The same for films, a picture's worth at a time.
    Film(mpsc::Receiver<Take>),
}

/// What the sound of a film has to do.
pub enum Take {
    /// Write into this file from now on.
    Begin(PathBuf),
    /// Go on for as long as one picture is on.
    Picture,
    End,
}

/// Pictures per second of films.
pub const FILM_RATE: u32 = 60;

/// The game's end of the line.
pub struct Link {
    commands: Producer<Command>,
    music: mpsc::Sender<music::Order>,
    device: Arc<Mutex<String>>,
    chosen: String,
    wake: mpsc::Sender<Stop>,
}

/// Why a stream has to end.
enum Stop {
    Lost(cpal::Error),
    /// The player wants to hear the game somewhere else.
    Moved,
}

impl Link {
    /// Dropped when nothing is listening, which is harmless.
    pub fn send(&mut self, command: Command) {
        let _ = self.commands.push(command);
    }

    /// Plays this, or what the course would have if there is nothing for it.
    pub fn play_from(&mut self, folder: Folder, course: Folder, cue: Option<Cue>) {
        let _ = self.music.send((folder, course, cue));
    }

    /// Moves the sound to the device with this id. Empty is the system's choice.
    pub fn play_on(&mut self, id: &str) {
        if self.chosen != id {
            self.chosen = id.into();
            *self.device.lock().unwrap() = id.into();
            let _ = self.wake.send(Stop::Moved);
        }
    }
}

/// Everything the audio callback touches.
struct Core {
    mixer: Mixer,
    commands: Consumer<Command>,
    music: Consumer<[f32; 2]>,
    voices: Consumer<Packet>,
}

impl Core {
    /// Starts over for a new device, forgetting sounds that queued up meanwhile.
    fn reset(&mut self, rate: f32) {
        self.mixer = Mixer::new(rate);
        while let Ok(command) = self.commands.pop() {
            if let Command::State(_) = command {
                self.mixer.apply(&command);
            }
        }
        while self.voices.pop().is_ok() {}
    }

    fn listen(&mut self) {
        while let Ok(command) = self.commands.pop() {
            self.mixer.apply(&command);
        }
        while let Ok(packet) = self.voices.pop() {
            self.mixer.hear(packet);
        }
    }

    fn tick(&mut self) -> [f32; 2] {
        self.mixer.tick(Some(&mut self.music))
    }
}

const DEFAULT_RATE: u32 = 48_000;

pub fn start(mode: Mode, beat: beat::Shared) -> Option<(Link, Producer<Packet>)> {
    let (commands, command_queue) = RingBuffer::new(256);
    let (song, song_queue) = RingBuffer::new(DEFAULT_RATE as usize / 4);
    let (folders, folder_queue) = mpsc::channel();
    let (ear, voices) = RingBuffer::new(100);
    let (wake, stops) = mpsc::channel();
    let device = Arc::new(Mutex::new(String::new()));
    let rate = Arc::new(AtomicU32::new(DEFAULT_RATE));
    let core =
        Core { mixer: Mixer::new(DEFAULT_RATE as f32), commands: command_queue, music: song_queue, voices };

    let music_rate = rate.clone();
    let (chosen, lost) = (device.clone(), wake.clone());
    let spawned = thread::Builder::new()
        .name("music".into())
        .spawn(move || music::run(folder_queue, song, music_rate, beat))
        .and_then(|_| {
            thread::Builder::new().name("audio".into()).spawn(move || match mode {
                Mode::Speakers => speakers(core, &rate, &chosen, &lost, &stops),
                Mode::Capture(path) => {
                    if let Err(error) = capture(core, &path) {
                        warn!("could not write {}: {error}", path.display());
                    }
                }
                Mode::Film(takes) => {
                    if let Err(error) = film(core, &takes) {
                        warn!("could not write the sound of a film: {error}");
                    }
                }
            })
        });
    if let Err(error) = spawned {
        warn!("no sound: {error}");
        return None;
    }
    Some((Link { commands, music: folders, device, chosen: String::new(), wake }, ear))
}

/// Keeps a stream open, and opens another when the device goes away.
fn speakers(
    core: Core,
    rate: &AtomicU32,
    device: &Mutex<String>,
    lost: &mpsc::Sender<Stop>,
    stops: &mpsc::Receiver<Stop>,
) {
    // The callback only ever tries this lock, and nothing else holds it while
    // a stream is running.
    let core = Arc::new(Mutex::new(core));
    let mut complained = false;
    loop {
        while stops.try_recv().is_ok() {}
        let id = device.lock().unwrap().clone();
        match open(&core, rate, &id, &lost) {
            Ok((stream, missing)) => {
                complained = false;
                let reason = if missing { until_back(&id, stops) } else { stops.recv().ok() };
                drop(stream);
                if let Some(Stop::Lost(reason)) = reason {
                    info!("sound device lost ({reason}), looking for another");
                }
                thread::sleep(Duration::from_millis(200));
            }
            Err(error) => {
                if !complained {
                    warn!("no sound device, playing on without sound: {error}");
                    complained = true;
                }
                let _ = stops.recv_timeout(Duration::from_secs(3));
            }
        }
    }
}

/// Waits until the stream has to end, or the chosen device is there that another one stands in for.
fn until_back(id: &str, stops: &mpsc::Receiver<Stop>) -> Option<Stop> {
    loop {
        match stops.recv_timeout(Duration::from_secs(3)) {
            Ok(stop) => return Some(stop),
            Err(mpsc::RecvTimeoutError::Timeout) if find(id).is_none() => {}
            Err(_) => return None,
        }
    }
}

fn find(id: &str) -> Option<cpal::Device> {
    let id = id.parse().ok()?;
    cpal::default_host().device_by_id(&id)
}

/// Opens the chosen device, or the system's own if that isn't there or can't be opened. Also says whether it isn't
/// there. One that can't be opened is not tried again and again, as the sound would stop each time.
fn open(
    core: &Arc<Mutex<Core>>,
    rate: &AtomicU32,
    id: &str,
    lost: &mpsc::Sender<Stop>,
) -> Result<(Stream, bool), cpal::Error> {
    let chosen = find(id);
    let missing = !id.is_empty() && chosen.is_none();
    if let Some(stream) = chosen.and_then(|device| open_on(&device, core, rate, lost.clone()).ok()) {
        return Ok((stream, false));
    }
    let device = cpal::default_host().default_output_device().ok_or_else(|| cpal::Error::from(ErrorKind::DeviceNotAvailable))?;
    Ok((open_on(&device, core, rate, lost.clone())?, missing))
}

fn open_on(
    device: &cpal::Device,
    core: &Arc<Mutex<Core>>,
    rate: &AtomicU32,
    lost: mpsc::Sender<Stop>,
) -> Result<Stream, cpal::Error> {
    let supported = device.default_output_config()?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    rate.store(config.sample_rate, Ordering::Relaxed);
    core.lock().unwrap_or_else(|e| e.into_inner()).reset(config.sample_rate as f32);

    let core = core.clone();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(device, config, core, lost),
        SampleFormat::F64 => build::<f64>(device, config, core, lost),
        SampleFormat::I16 => build::<i16>(device, config, core, lost),
        SampleFormat::U16 => build::<u16>(device, config, core, lost),
        SampleFormat::I24 => build::<cpal::I24>(device, config, core, lost),
        SampleFormat::I32 => build::<i32>(device, config, core, lost),
        SampleFormat::U8 => build::<u8>(device, config, core, lost),
        _ => Err(ErrorKind::UnsupportedConfig.into()),
    }?;
    stream.play()?;
    info!("sound: {} Hz, {} channels, {format}", config.sample_rate, config.channels);
    Ok(stream)
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    core: Arc<Mutex<Core>>,
    lost: mpsc::Sender<Stop>,
) -> Result<Stream, cpal::Error> {
    let channels = config.channels.max(1) as usize;
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let Ok(mut core) = core.try_lock() else {
                data.fill(T::from_sample(0.0));
                return;
            };
            core.listen();
            for frame in data.chunks_mut(channels) {
                let [left, right] = core.tick();
                match frame {
                    [only] => *only = T::from_sample((left + right) * 0.5),
                    [l, r, others @ ..] => {
                        *l = T::from_sample(left);
                        *r = T::from_sample(right);
                        others.fill(T::from_sample(0.0));
                    }
                    [] => {}
                }
            }
        },
        move |error| match error.kind() {
            // The stream carries on after these.
            ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {}
            _ => {
                let _ = lost.send(Stop::Lost(error));
            }
        },
        None,
    )
}

/// Renders in step with the pictures, however long they take.
fn film(mut core: Core, takes: &mpsc::Receiver<Take>) -> std::io::Result<()> {
    let mut out: Option<(PathBuf, Vec<u8>)> = None;
    for take in takes {
        match take {
            Take::Begin(path) => out = Some((path, Vec::new())),
            Take::Picture => {
                core.listen();
                for _ in 0..DEFAULT_RATE / FILM_RATE {
                    let sides = core.tick();
                    if let Some((_, sound)) = &mut out {
                        sound.extend(wav::frame(sides));
                    }
                }
            }
            Take::End => {
                if let Some((path, sound)) = out.take() {
                    std::fs::write(path, [&wav::header(DEFAULT_RATE, sound.len() as u32 / 4)[..], &sound].concat())?;
                }
            }
        }
    }
    Ok(())
}

/// Renders in real time, so events land when they really happened.
fn capture(mut core: Core, path: &std::path::Path) -> std::io::Result<()> {
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
    file.write_all(&wav::header(DEFAULT_RATE, 0))?;
    let start = Instant::now();
    let mut frames = 0;
    let mut saved = 0;
    while !core.commands.is_abandoned() {
        thread::sleep(Duration::from_millis(5));
        core.listen();
        let due = (start.elapsed().as_secs_f64() * DEFAULT_RATE as f64) as u32;
        while frames < due {
            file.write_all(&wav::frame(core.tick()))?;
            frames += 1;
        }
        // Keep the header right, because the game may exit at any time.
        if frames - saved > DEFAULT_RATE / 4 {
            saved = frames;
            file.seek(SeekFrom::Start(0))?;
            file.write_all(&wav::header(DEFAULT_RATE, frames))?;
            file.seek(SeekFrom::End(0))?;
            file.flush()?;
        }
    }
    Ok(())
}
