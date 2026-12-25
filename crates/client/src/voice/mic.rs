//! The microphone. It is open exactly as long as a [`Mic`] exists.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use cpal::{
    ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use opus::{Application, Bitrate, Channels, Encoder, Signal};
use protocol::{MAX_SPOKEN, Spoken, VOICE_FRAME, VOICE_RATE};
use rtrb::{Consumer, Producer, RingBuffer};

use super::line::Mouth;

const BITRATE: i32 = 24_000;
/// Frames to go on after the button is let go, and after an open microphone hears
/// nothing any more, so that no word loses its end.
const AFTER_BUTTON: u32 = 5;
const AFTER_SOUND: u32 = 15;

/// A number that both sides may change at any time.
#[derive(Default)]
pub struct Dial(AtomicU32);

impl Dial {
    pub fn set(&self, value: f32) {
        self.0.store(value.to_bits(), Relaxed);
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
}

/// Between the game and the thread of the microphone.
#[derive(Default)]
pub struct Shared {
    /// The button is held.
    pub talk: AtomicBool,
    /// No button needed.
    pub open: AtomicBool,
    /// With `open`, quieter than this is not sent. As `level`.
    pub gate: Dial,
    pub gain: Dial,
    /// How loud it is now: 0 is silence, 1 as loud as it gets.
    pub level: Dial,
    /// Others hear us right now.
    pub sending: AtomicBool,
    /// Why there is no microphone.
    pub problem: Mutex<Option<String>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// As `cpal::DeviceId` writes it. Empty is the system's choice.
    Device(String),
    /// Something like a voice, for tests. Touches no device.
    Pretend,
}

pub struct Mic {
    pub source: Source,
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
}

impl Mic {
    pub fn open(source: Source, shared: Arc<Shared>, mouth: Arc<Mouth>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (stopped, controls, from) = (stop.clone(), shared.clone(), source.clone());
        *shared.problem.lock().unwrap() = None;
        let spawned = thread::Builder::new().name("microphone".into()).spawn(move || {
            let mut talker = match Talker::new() {
                Ok(talker) => talker,
                Err(error) => {
                    *controls.problem.lock().unwrap() = Some(format!("Voice can't start: {error}"));
                    return;
                }
            };
            let mut hear = |frame: &mut [f32; VOICE_FRAME]| {
                talker.hear(frame, &controls, |spoken| mouth.say(spoken));
            };
            match from {
                Source::Pretend => pretend(&stopped, &mut hear),
                Source::Device(id) => listen(&id, &stopped, &controls, &mut hear),
            }
            // Here as well, in case it heard something just as it was closed.
            controls.level.set(0.0);
            controls.sending.store(false, Relaxed);
        });
        if let Err(error) = spawned {
            *shared.problem.lock().unwrap() = Some(format!("Voice can't start: {error}"));
        }
        Self { source, shared, stop }
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        self.shared.level.set(0.0);
        self.shared.sending.store(false, Relaxed);
    }
}

// ----------------------------------------------------------------- Talking

/// Decides what is worth sending, and compresses it.
pub struct Talker {
    encoder: Encoder,
    number: u16,
    on: bool,
    /// Frames left to send.
    left: u32,
    /// The frame before this one, which may hold the beginning of a word.
    before: [f32; VOICE_FRAME],
    /// Below 80 Hz there is only rumble.
    rumble: [f32; 2],
    level: Level,
}

/// How loud everybody is in the end, in dB, and by how much that may change them.
const EVEN: f32 = -23.0;
const MOST: (f32, f32) = (-9.0, 12.0);

/// Brings quiet and loud people to about the same loudness. It goes by the last few seconds of
/// speech and moves slowly, so whoever shouts is still louder. In silence it holds still.
struct Level {
    /// In dB: what is always there in the room, how loud this person speaks, and what is done about it.
    room: f32,
    voice: f32,
    gain: f32,
    /// Seconds of speech so far.
    heard: f32,
    /// The gain at the end of the last frame that was sent.
    was: f32,
}

impl Level {
    /// Listens to a frame of so much power. Only what others hear counts.
    fn learn(&mut self, power: f32, sending: bool) {
        const DT: f32 = 0.02;
        let now = 10.0 * (power + 1e-9).log10();
        self.room = if now < self.room { self.room + (now - self.room) * 0.2 } else { self.room + DT };
        if !sending || now < self.room + 10.0 || now < -50.0 {
            return;
        }
        self.heard += DT;
        // The first words count for more, and a shout never for much.
        let apart = if self.heard < 0.5 { now - self.voice } else { (now - self.voice).clamp(-8.0, 6.0) };
        self.voice += apart * (DT / self.heard.min(4.0));
        if self.heard > 0.3 {
            let wanted = (EVEN - self.voice).clamp(MOST.0, MOST.1);
            self.gain += (wanted - self.gain).clamp(-6.0 * DT, 6.0 * DT);
        }
    }

    /// Never a step, and never past what fits.
    fn apply(&mut self, frame: &[f32; VOICE_FRAME]) -> [f32; VOICE_FRAME] {
        let to = 10.0_f32.powf(self.gain / 20.0);
        let from = std::mem::replace(&mut self.was, to);
        std::array::from_fn(|i| {
            let x = frame[i] * (from + (to - from) * i as f32 / VOICE_FRAME as f32);
            const KNEE: f32 = 0.6;
            if x.abs() < KNEE { x } else { x.signum() * (KNEE + 0.35 * ((x.abs() - KNEE) / 0.35).tanh()) }
        })
    }
}

impl Talker {
    pub fn new() -> Result<Self, opus::Error> {
        let mut encoder = Encoder::new(VOICE_RATE, Channels::Mono, Application::Voip)?;
        encoder.set_bitrate(Bitrate::Bits(BITRATE))?;
        encoder.set_signal(Signal::Voice)?;
        encoder.set_complexity(5)?;
        let level = Level { room: -60.0, voice: EVEN, gain: 0.0, heard: 0.0, was: 1.0 };
        Ok(Self { encoder, number: 0, on: false, left: 0, before: [0.0; VOICE_FRAME], rumble: [0.0; 2], level })
    }

    pub fn hear(&mut self, frame: &mut [f32; VOICE_FRAME], controls: &Shared, mut say: impl FnMut(Spoken)) {
        let gain = controls.gain.get();
        let mut power = 0.0;
        for x in frame.iter_mut() {
            let input = if x.is_finite() { *x * gain } else { 0.0 };
            let [was_in, was_out] = self.rumble;
            let out = input - was_in + 0.9896 * was_out;
            self.rumble = [input, out];
            *x = out.clamp(-1.0, 1.0);
            power += *x * *x;
        }
        let level = loudness(power / VOICE_FRAME as f32);
        self.level.learn(power / VOICE_FRAME as f32, self.on);
        // Rises at once and falls slowly, which is easier to read.
        controls.level.set(level.max(controls.level.get() - 0.04));

        let button = controls.talk.load(Relaxed);
        let gate = controls.gate.get();
        // Once open it takes a little less to stay open.
        let loud = controls.open.load(Relaxed) && level > if self.on { gate - 0.06 } else { gate };
        if button {
            self.left = AFTER_BUTTON;
        } else if loud {
            self.left = AFTER_SOUND;
        } else {
            self.left = self.left.saturating_sub(1);
        }
        if (button || loud) && !self.on {
            self.on = true;
            let _ = self.encoder.reset_state();
            if loud && !button {
                let before = self.before;
                self.send(&before, false, &mut say);
            }
        }
        if self.on {
            self.on = self.left > 0;
            self.send(frame, !self.on, &mut say);
        }
        controls.sending.store(self.on, Relaxed);
        self.before = *frame;
    }

    fn send(&mut self, frame: &[f32; VOICE_FRAME], last: bool, say: &mut impl FnMut(Spoken)) {
        self.number = self.number.wrapping_add(1);
        match self.encoder.encode_vec_float(&self.level.apply(frame), MAX_SPOKEN) {
            Ok(sound) if !sound.is_empty() => {
                say(Spoken { from: 0, number: self.number, last, sound: sound.into() });
            }
            _ => {}
        }
    }
}

/// From the average of the squares: 0 at -60 dB and 1 at 0 dB.
fn loudness(power: f32) -> f32 {
    (1.0 + 10.0 * (power + 1e-9).log10() / 60.0).clamp(0.0, 1.0)
}

// ----------------------------------------------------------------- Sources

/// A buzz with the rhythm of speech, which comes in real time.
fn pretend(stop: &AtomicBool, hear: &mut dyn FnMut(&mut [f32; VOICE_FRAME])) {
    let start = Instant::now();
    for n in 0_u32.. {
        thread::sleep((start + Duration::from_millis(20) * n).saturating_duration_since(Instant::now()));
        if stop.load(Relaxed) {
            return;
        }
        let mut frame = std::array::from_fn(|i| pretended((n as usize * VOICE_FRAME + i) as f32 / VOICE_RATE as f32));
        hear(&mut frame);
    }
}

/// Says something for 1.4 s of every 2.2 s.
fn pretended(time: f32) -> f32 {
    use std::f32::consts::TAU;
    if time % 2.2 > 1.4 {
        return 0.0;
    }
    let pitch = 140.0 + 25.0 * (time * 3.0).sin();
    let mouth = 0.55 + 0.45 * (time * 4.5 * TAU).sin();
    let buzz: f32 = (1..14)
        .map(|k| {
            let f = pitch * k as f32;
            let vowel = (-((f - 550.0) / 300.0).powi(2)).exp() + 0.5 * (-((f - 1400.0) / 350.0).powi(2)).exp();
            (time * f * TAU).sin() * vowel
        })
        .sum();
    buzz * mouth * 0.12
}

/// Keeps the microphone open, and opens it again when it goes away.
fn listen(id: &str, stop: &AtomicBool, controls: &Shared, hear: &mut dyn FnMut(&mut [f32; VOICE_FRAME])) {
    while !stop.load(Relaxed) {
        // A second is plenty, as we look every few milliseconds.
        let (push, mut pull) = RingBuffer::new(200_000);
        let (lost, trouble) = mpsc::channel();
        let (stream, rate, missing) = match open(id, push, lost) {
            Ok(open) => open,
            Err(error) => {
                *controls.problem.lock().unwrap() = Some(match error.kind() {
                    ErrorKind::DeviceNotAvailable => "No microphone found.".into(),
                    ErrorKind::PermissionDenied => {
                        "The system doesn't let Zoomer use the microphone. Allow it in the privacy settings.".into()
                    }
                    _ => format!("The microphone can't be opened: {error}"),
                });
                for _ in 0..30 {
                    if stop.load(Relaxed) {
                        return;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
                continue;
            }
        };
        *controls.problem.lock().unwrap() = None;
        let mut frames = Frames::new(rate);
        let mut looked = Instant::now();
        let mut search: Option<thread::JoinHandle<bool>> = None;
        while !stop.load(Relaxed) && trouble.try_recv().is_err() {
            while let Some(frame) = frames.next(&mut pull) {
                hear(frame);
            }
            // Another one stands in for the chosen one until that is plugged in again. To look for it may take longer than
            // the others can wait for the next frame, so that happens elsewhere.
            if let Some(done) = search.take_if(|s| s.is_finished()) {
                if done.join().unwrap_or(false) {
                    break;
                }
                looked = Instant::now();
            } else if missing && search.is_none() && looked.elapsed() > Duration::from_secs(3) {
                let id = id.to_owned();
                let look = move || find(&cpal::default_host(), &id).is_some();
                search = thread::Builder::new().name("microphones".into()).spawn(look).ok();
                looked = Instant::now();
            }
            thread::sleep(Duration::from_millis(4));
        }
        drop(stream);
    }
}

fn find(host: &cpal::Host, id: &str) -> Option<cpal::Device> {
    let id = id.parse().ok()?;
    host.device_by_id(&id)
}

/// The last one says whether the chosen microphone isn't there, and this is another.
fn open(id: &str, push: Producer<f32>, lost: mpsc::Sender<cpal::Error>) -> Result<(Stream, u32, bool), cpal::Error> {
    let host = cpal::default_host();
    let chosen = find(&host, id);
    let missing = !id.is_empty() && chosen.is_none();
    // One that isn't plugged in any more shouldn't leave the player mute.
    let device = chosen
        .or_else(|| host.default_input_device())
        .ok_or_else(|| cpal::Error::from(ErrorKind::DeviceNotAvailable))?;
    let supported = device.default_input_config()?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let rate = config.sample_rate;
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, push, lost),
        SampleFormat::F64 => build::<f64>(&device, config, push, lost),
        SampleFormat::I16 => build::<i16>(&device, config, push, lost),
        SampleFormat::U16 => build::<u16>(&device, config, push, lost),
        SampleFormat::I24 => build::<cpal::I24>(&device, config, push, lost),
        SampleFormat::I32 => build::<i32>(&device, config, push, lost),
        SampleFormat::U8 => build::<u8>(&device, config, push, lost),
        _ => Err(ErrorKind::UnsupportedConfig.into()),
    }?;
    stream.play()?;
    Ok((stream, rate, missing))
}

fn build<T: SizedSample>(
    device: &cpal::Device,
    config: StreamConfig,
    mut push: Producer<f32>,
    lost: mpsc::Sender<cpal::Error>,
) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let channels = config.channels.max(1) as usize;
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            for frame in data.chunks_exact(channels) {
                let sum: f32 = frame.iter().map(|x| <f32 as FromSample<T>>::from_sample_(*x)).sum();
                let _ = push.push(sum / channels as f32);
            }
        },
        move |error| match error.kind() {
            ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {}
            _ => {
                let _ = lost.send(error);
            }
        },
        None,
    )
}

/// Cuts what comes from the device into frames at the rate everyone uses.
struct Frames {
    frame: [f32; VOICE_FRAME],
    filled: usize,
    /// Input samples per output sample, and how far we are between the last two.
    step: f32,
    at: f32,
    last: [f32; 2],
}

impl Frames {
    fn new(rate: u32) -> Self {
        let step = rate as f32 / VOICE_RATE as f32;
        Self { frame: [0.0; VOICE_FRAME], filled: 0, step, at: 1.0, last: [0.0; 2] }
    }

    fn next(&mut self, input: &mut Consumer<f32>) -> Option<&mut [f32; VOICE_FRAME]> {
        if self.filled == VOICE_FRAME {
            self.filled = 0;
        }
        while self.filled < VOICE_FRAME {
            while self.at >= 1.0 {
                self.last = [self.last[1], input.pop().ok()?];
                self.at -= 1.0;
            }
            self.frame[self.filled] = self.last[0] + (self.last[1] - self.last[0]) * self.at;
            self.at += self.step;
            self.filled += 1;
        }
        Some(&mut self.frame)
    }
}

/// Names and ids of what there is, for the settings. The first list is microphones.
/// Takes a while, so not for the thread that draws.
pub fn devices() -> [Vec<(String, String)>; 2] {
    fn list(devices: Result<impl Iterator<Item = cpal::Device>, cpal::Error>) -> Vec<(String, String)> {
        let entry = |d: cpal::Device| Some((d.id().ok()?.to_string(), d.description().ok()?.name().to_owned()));
        devices.map(|all| all.filter_map(entry).collect()).unwrap_or_default()
    }
    let host = cpal::default_host();
    [list(host.input_devices()), list(host.output_devices())]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds two seconds of sound and returns the frames that were sent.
    fn say(controls: &Shared, loud: impl Fn(usize) -> f32) -> Vec<(usize, Spoken)> {
        let mut talker = Talker::new().unwrap();
        let mut sent = Vec::new();
        for n in 0..100 {
            let mut frame = std::array::from_fn(|i| {
                (i as f32 * 0.05).sin() * loud(n) + (i as f32 * 1.7).sin() * 0.002
            });
            talker.hear(&mut frame, controls, |s| sent.push((n, s)));
        }
        sent
    }

    #[test]
    fn nothing_is_sent_unless_the_player_wants_it() {
        let controls = Shared::default();
        controls.gain.set(1.0);
        controls.gate.set(0.4);
        let speech = |n: usize| if (30..50).contains(&n) { 0.3 } else { 0.0 };
        assert!(say(&controls, speech).is_empty());
        // With the button everything is, even silence.
        controls.talk.store(true, Relaxed);
        assert_eq!(say(&controls, speech).len(), 100);
        controls.talk.store(false, Relaxed);
        // An open microphone sends the sentence, with a little before and after it.
        controls.open.store(true, Relaxed);
        let sent = say(&controls, speech);
        assert_eq!((sent[0].0, sent.len()), (30, 1 + 20 + AFTER_SOUND as usize));
        assert!(sent.last().unwrap().1.last && sent.iter().filter(|s| s.1.last).count() == 1);
        assert!(sent.windows(2).all(|w| w[1].1.number == w[0].1.number + 1));
        // Turned down far enough, it isn't loud any more.
        controls.gain.set(0.001);
        assert!(say(&controls, speech).is_empty());
    }

    #[test]
    fn everybody_is_about_as_loud_and_a_shout_still_is_one() {
        let spoken = |sound: &[f32]| 10.0 * (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).log10();
        // Words of a second with half a second in between, then a shout.
        let mut ends = Vec::new();
        for quiet in [0.03, 0.4] {
            let mut talker = Talker::new().unwrap();
            let mut say = |n: usize, loud: f32| {
                let frame = std::array::from_fn(|i| (i as f32 * 0.05).sin() * loud);
                talker.level.learn(frame.iter().map(|x: &f32| x * x).sum::<f32>() / VOICE_FRAME as f32, true);
                (n, talker.level.gain, talker.level.apply(&frame))
            };
            let mut last = 0.0;
            for n in 0..400 {
                let pause = n % 75 >= 50;
                let (_, gain, sound) = say(n, if pause { 0.0005 } else { quiet });
                assert!(!pause || gain == last, "it moved in silence");
                last = gain;
                if n == 345 {
                    ends.push(spoken(&sound));
                }
            }
            let calm = *ends.last().unwrap();
            if quiet < 0.1 {
                let shout = (0..50).map(|n| spoken(&say(n, quiet * 4.0).2)).last().unwrap();
                assert!(shout > calm + 7.0, "{shout} after {calm}");
            }
            assert!((0..200).all(|n| say(n, 3.0).2.iter().all(|x| x.abs() < 1.0)));
        }
        assert!((ends[0] - ends[1]).abs() < 5.0, "{ends:?}");
    }
}
