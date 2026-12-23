//! Makes a file of the pictures of a clip, with the sound and the title. All of it on a thread
//! of its own, because it takes longer than a frame may.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
};

use bevy::prelude::*;

#[cfg(not(any(windows, target_os = "macos")))]
use super::elsewhere as system;
#[cfg(target_os = "macos")]
use super::mac as system;
#[cfg(windows)]
use super::windows as system;
use super::{gif, mp4, title::Title};
use crate::audio::tape::{Desk, Note, RATE};

pub const SIZE: (u32, u32) = (1280, 720);
pub const FPS: u32 = 30;
/// About 8 MB for the longest clip. Discord takes 10.
pub const VIDEO_BITS: u32 = 4_600_000;
pub const SOUND_BITS: u32 = 128_000;

/// Red, green, blue and nothing of every pixel.
pub struct Picture(pub Vec<u8>);

impl Picture {
    /// What encoders want: all of the brightness, then half as much color each way.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn to_nv12(&self, out: &mut Vec<u8>) {
        let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
        out.resize(w * h * 3 / 2, 0);
        let (light, color) = out.split_at_mut(w * h);
        for (y, p) in light.iter_mut().zip(self.0.chunks_exact(4)) {
            let [r, g, b] = [p[0], p[1], p[2]].map(i32::from);
            *y = (((47 * r + 157 * g + 16 * b + 128) >> 8) + 16) as u8;
        }
        for (row, line) in color.chunks_exact_mut(w).enumerate() {
            for (x, uv) in line.chunks_exact_mut(2).enumerate() {
                let sum = |c: usize| {
                    let at = |dx: usize, dy: usize| i32::from(self.0[((row * 2 + dy) * w + x * 2 + dx) * 4 + c]);
                    at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)
                };
                let (r, g, b) = (sum(0), sum(1), sum(2));
                uv[0] = (((-26 * r - 86 * g + 112 * b + 512) >> 10) + 128) as u8;
                uv[1] = (((112 * r - 102 * g - 10 * b + 512) >> 10) + 128) as u8;
            }
        }
    }
}

/// Whatever can write a video.
pub trait Encoder {
    /// The next picture, and what is heard during it.
    fn add(&mut self, picture: &Picture, sound: &[[i16; 2]]) -> Result<(), String>;
    fn finish(self: Box<Self>) -> Result<(), String>;
}

/// One picture and its number. They may arrive in another order.
pub struct Piece {
    pub number: u32,
    pub picture: Vec<u8>,
}

/// All that is known about a clip before it is drawn.
pub struct Plan {
    pub folder: PathBuf,
    pub pictures: u32,
    pub title: Title,
    /// What is heard from which picture on, in order.
    pub notes: Vec<(f32, Note)>,
}

/// Where the pictures go. Letting go of it gives the clip up.
pub struct Press {
    pub pieces: Sender<Piece>,
    /// Pictures on the way that aren't packed yet.
    pub behind: Arc<AtomicU32>,
}

pub type Saved = Result<PathBuf, String>;

pub fn start(plan: Plan, done: Sender<Saved>) -> Press {
    let (pieces, take) = channel();
    let behind = Arc::new(AtomicU32::new(0));
    let left = behind.clone();
    std::thread::spawn(move || {
        let saved = pack(&plan, &take, &left);
        if let Err(e) = &saved {
            eprintln!("Could not save a clip in {}: {e}", plan.folder.display());
        }
        let _ = done.send(saved);
    });
    Press { pieces, behind }
}

/// Beside the real ones while it is not finished.
const PART: &str = ".part";

fn pack(plan: &Plan, take: &Receiver<Piece>, behind: &AtomicU32) -> Saved {
    fs::create_dir_all(&plan.folder).map_err(|e| e.to_string())?;
    sweep(&plan.folder);
    let part = plan.folder.join(format!("Zoomer clip {}{PART}", std::process::id()));
    let made = write(plan, take, behind, &part);
    let saved = made.and_then(|kind| {
        let path = free_name(&plan.folder, kind)?;
        fs::rename(&part, &path).map_err(|e| {
            let _ = fs::remove_file(&path);
            e.to_string()
        })?;
        Ok(path)
    });
    if saved.is_err() {
        let _ = fs::remove_file(&part);
    }
    saved
}

/// What is left of clips that the game was closed in the middle of. One that somebody still
/// writes to can't be deleted on Windows, and lives on without its name elsewhere.
fn sweep(folder: &Path) {
    let old = |f: &fs::DirEntry| {
        let long_ago = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 3600);
        long_ago && f.file_name().to_str().is_some_and(|n| n.starts_with("Zoomer clip ") && n.ends_with(PART))
    };
    let there = fs::read_dir(folder).into_iter().flatten().flatten();
    there.filter(old).for_each(|f| _ = fs::remove_file(f.path()));
}

/// Returns what kind of file it became.
fn write(plan: &Plan, take: &Receiver<Piece>, behind: &AtomicU32, path: &Path) -> Result<&'static str, String> {
    let (mut encoder, kind): (Box<dyn Encoder>, _) = match system::Writer::begin(path) {
        Ok(it) => (Box::new(it), "mp4"),
        Err(e) => {
            eprintln!("No encoder for video, so the clip becomes a GIF: {e}");
            (Box::new(gif::Writer::begin(path)?), "gif")
        }
    };
    let title = plan.title.draw();
    let mut desk = Desk::new();
    let mut notes = plan.notes.iter().peekable();
    // The engine is already running when it begins, and nothing clicks.
    while let Some((_, note)) = notes.next_if(|n| n.0 <= 0.0) {
        desk.play(note);
    }
    (0..RATE / 4).for_each(|_| _ = desk.tick());
    let mut early = BTreeMap::new();
    let each = RATE / FPS;
    for number in 0..plan.pictures {
        let mut picture = loop {
            if let Some(picture) = early.remove(&number) {
                break Picture(picture);
            }
            let piece = take.recv().map_err(|_| "it was given up".to_string())?;
            early.insert(piece.number, piece.picture);
        };
        if picture.0.len() != (SIZE.0 * SIZE.1 * 4) as usize {
            return Err("a picture has the wrong size".into());
        }
        title.over(&mut picture, number as f32 / FPS as f32, plan.pictures as f32 / FPS as f32);
        let sound: Vec<[i16; 2]> = (0..each)
            .map(|i| {
                let now = number as f32 + i as f32 / each as f32;
                while let Some((_, note)) = notes.next_if(|n| n.0 <= now) {
                    desk.play(note);
                }
                // Fades at both ends.
                let gain = (now / 6.0).min((plan.pictures as f32 - now) / 12.0).clamp(0.0, 1.0);
                desk.tick().map(|x| (x * gain * 32767.0).clamp(-32767.0, 32767.0) as i16)
            })
            .collect();
        encoder.add(&picture, &sound)?;
        behind.fetch_sub(1, Ordering::Relaxed);
    }
    encoder.finish()?;
    if kind == "mp4" && let Some(tidy) = fs::read(path).ok().and_then(|data| mp4::tidy(&data)) {
        fs::write(path, tidy).map_err(|e| e.to_string())?;
    }
    Ok(kind)
}

/// The number after the highest one there, so clips are in order and none is ever lost.
fn free_name(folder: &Path, kind: &str) -> Result<PathBuf, String> {
    let number = |name: &str| name.strip_prefix("Zoomer clip ")?.split('.').next()?.parse::<u32>().ok();
    let there = fs::read_dir(folder).map_err(|e| e.to_string())?;
    let names = there.flatten().map(|f| f.file_name());
    let last = names.filter(|n| !n.to_string_lossy().ends_with(PART)).filter_map(|n| number(n.to_str()?)).max().unwrap_or(0);
    for n in last.saturating_add(1)..=last.saturating_add(100) {
        let path = folder.join(format!("Zoomer clip {n}.{kind}"));
        match File::create_new(&path) {
            Ok(_) => return Ok(path),
            // Another copy of the game was quicker.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("No name is free".into())
}
