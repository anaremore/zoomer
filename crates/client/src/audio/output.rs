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
    mixer::{Command, Mixer},
    music::{self, Folder},
    wav,
};

pub enum Mode {
    Speakers,
    /// Write what would be heard to a WAV file, and play nothing.
    Capture(PathBuf),
}

/// The game's end of the line.
pub struct Link {
    commands: Producer<Command>,
    music: mpsc::Sender<Folder>,
}

impl Link {
    /// Dropped when nothing is listening, which is harmless.
    pub fn send(&mut self, command: Command) {
        let _ = self.commands.push(command);
    }

    pub fn play_from(&mut self, folder: Folder) {
        let _ = self.music.send(folder);
    }

    /// Commands the mixer has not picked up yet.
    #[cfg(test)]
    pub fn waiting(&self) -> usize {
        self.commands.buffer().capacity() - self.commands.slots()
    }
}

/// Everything the audio callback touches.
struct Core {
    mixer: Mixer,
    commands: Consumer<Command>,
    music: Consumer<[f32; 2]>,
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
    }

    fn listen(&mut self) {
        while let Ok(command) = self.commands.pop() {
            self.mixer.apply(&command);
        }
    }

    fn tick(&mut self) -> [f32; 2] {
        self.mixer.tick(Some(&mut self.music))
    }
}

const DEFAULT_RATE: u32 = 48_000;

pub fn start(mode: Mode) -> Option<Link> {
    let (commands, command_queue) = RingBuffer::new(256);
    let (song, song_queue) = RingBuffer::new(DEFAULT_RATE as usize / 4);
    let (folders, folder_queue) = mpsc::channel();
    let rate = Arc::new(AtomicU32::new(DEFAULT_RATE));
    let core =
        Core { mixer: Mixer::new(DEFAULT_RATE as f32), commands: command_queue, music: song_queue };

    let music_rate = rate.clone();
    let spawned = thread::Builder::new()
        .name("music".into())
        .spawn(move || music::run(folder_queue, song, music_rate))
        .and_then(|_| {
            thread::Builder::new().name("audio".into()).spawn(move || match mode {
                Mode::Speakers => speakers(core, &rate),
                Mode::Capture(path) => {
                    if let Err(error) = capture(core, &path) {
                        warn!("could not write {}: {error}", path.display());
                    }
                }
            })
        });
    if let Err(error) = spawned {
        warn!("no sound: {error}");
        return None;
    }
    Some(Link { commands, music: folders })
}

/// Keeps a stream open, and opens another when the device goes away.
fn speakers(core: Core, rate: &AtomicU32) {
    // The callback only ever tries this lock, and nothing else holds it while
    // a stream is running.
    let core = Arc::new(Mutex::new(core));
    let mut complained = false;
    loop {
        let (lost, wait) = mpsc::channel();
        match open(&core, rate, lost) {
            Ok(stream) => {
                complained = false;
                let reason = wait.recv();
                drop(stream);
                if let Ok(reason) = reason {
                    info!("sound device lost ({reason}), looking for another");
                }
                thread::sleep(Duration::from_millis(200));
            }
            Err(error) => {
                if !complained {
                    warn!("no sound device, playing on without sound: {error}");
                    complained = true;
                }
                thread::sleep(Duration::from_secs(3));
            }
        }
    }
}

fn open(
    core: &Arc<Mutex<Core>>,
    rate: &AtomicU32,
    lost: mpsc::Sender<cpal::Error>,
) -> Result<Stream, cpal::Error> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| cpal::Error::from(ErrorKind::DeviceNotAvailable))?;
    let supported = device.default_output_config()?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    rate.store(config.sample_rate, Ordering::Relaxed);
    core.lock().unwrap_or_else(|e| e.into_inner()).reset(config.sample_rate as f32);

    let core = core.clone();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, core, lost),
        SampleFormat::F64 => build::<f64>(&device, config, core, lost),
        SampleFormat::I16 => build::<i16>(&device, config, core, lost),
        SampleFormat::U16 => build::<u16>(&device, config, core, lost),
        SampleFormat::I24 => build::<cpal::I24>(&device, config, core, lost),
        SampleFormat::I32 => build::<i32>(&device, config, core, lost),
        SampleFormat::U8 => build::<u8>(&device, config, core, lost),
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
    lost: mpsc::Sender<cpal::Error>,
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
                let _ = lost.send(error);
            }
        },
        None,
    )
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
