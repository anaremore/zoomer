//! Linux has no encoder that is always there, but nearly everybody has ffmpeg from their
//! distribution. It is only asked if it is installed: nothing of it comes with the game.

use std::{
    ffi::OsStr,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
};

use super::pack::{Encoder, FPS, Picture, SIZE, SOUND_BITS, VIDEO_BITS};
use crate::audio::tape::RATE;

/// It reads one thing at a time from us. So first the pictures, then the sound to go with them.
pub struct Writer {
    path: PathBuf,
    silent: PathBuf,
    child: Child,
    to: Option<ChildStdin>,
    sound: Vec<u8>,
}

fn ffmpeg(args: &[&OsStr]) -> Result<Child, String> {
    Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))
}

fn end(mut child: Child) -> Result<(), String> {
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("ffmpeg ended with {status}")) }
}

/// Nothing about who made it or with what.
const PLAIN: [&str; 6] = ["-map_metadata", "-1", "-fflags", "+bitexact", "-f", "mp4"];

/// Some distributions leave out what they have no license for, and that only shows when it is used.
fn can_write() -> Result<(), String> {
    let tiny = ["-f", "lavfi", "-i", "color=s=128x128:d=0.1", "-pix_fmt", "yuv420p", "-c:v", "h264", "-f", "null", "-"];
    end(ffmpeg(&tiny.map(OsStr::new))?)
}

impl Writer {
    pub fn begin(path: &Path) -> Result<Self, String> {
        can_write()?;
        let silent = path.with_extension("silent.part");
        let (size, rate, bits) = (format!("{}x{}", SIZE.0, SIZE.1), FPS.to_string(), VIDEO_BITS.to_string());
        let before = ["-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", &rate, "-i", "pipe:0"];
        // Whichever encoder for H.264 this one was built with.
        let how = ["-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "h264", "-b:v", &bits];
        let colors = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-flags:v", "+bitexact"];
        let all = before.iter().chain(&how).chain(&colors).chain(&PLAIN).map(OsStr::new).chain([silent.as_os_str()]);
        let mut child = ffmpeg(&all.collect::<Vec<_>>())?;
        let to = child.stdin.take();
        Ok(Self { path: path.into(), silent, child, to, sound: Vec::new() })
    }
}

impl Encoder for Writer {
    fn add(&mut self, picture: &Picture, sound: &[[i16; 2]]) -> Result<(), String> {
        self.sound.extend(sound.iter().flatten().flat_map(|x| x.to_le_bytes()));
        let to = self.to.as_mut().ok_or("ffmpeg does not listen")?;
        to.write_all(&picture.0).map_err(|e| e.to_string())
    }

    fn finish(mut self: Box<Self>) -> Result<(), String> {
        self.to = None;
        let first = self.child.wait().map_err(|e| e.to_string())?;
        if !first.success() {
            return Err(format!("ffmpeg ended with {first}"));
        }
        let (rate, bits) = (RATE.to_string(), SOUND_BITS.to_string());
        let heard = ["-f", "s16le", "-ar", &rate, "-ac", "2", "-i", "pipe:0"];
        let how = ["-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", &bits, "-flags:a", "+bitexact", "-movflags", "+faststart"];
        let all = [OsStr::new("-i"), self.silent.as_os_str()].into_iter();
        let all = all.chain(heard.iter().chain(&how).chain(&PLAIN).map(OsStr::new)).chain([self.path.as_os_str()]);
        let mut child = ffmpeg(&all.collect::<Vec<_>>())?;
        if let Some(mut to) = child.stdin.take() {
            to.write_all(&self.sound).map_err(|e| e.to_string())?;
        }
        end(child)
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.to = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_file(&self.silent);
    }
}
