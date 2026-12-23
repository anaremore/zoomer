//! For computers without an encoder for video: a small moving picture without sound, which
//! every chat can show too.

use std::{borrow::Cow, fs::File, io::BufWriter, path::Path};

use gif::{DisposalMethod, Encoder as Gif, Frame, Repeat};

use super::pack::{Encoder, FPS, Picture, SIZE};

/// One pixel of this many each way, and one picture of this many.
const SMALLER: u32 = 3;
const FEWER: u32 = 3;
const SMALL: (usize, usize) = ((SIZE.0 / SMALLER) as usize, (SIZE.1 / SMALLER) as usize);

pub struct Writer {
    gif: Gif<BufWriter<File>>,
    count: u32,
}

impl Writer {
    pub fn begin(path: &Path) -> Result<Self, String> {
        let file = BufWriter::new(File::create(path).map_err(|e| e.to_string())?);
        let mut gif = Gif::new(file, SMALL.0 as u16, SMALL.1 as u16, &[]).map_err(|e| e.to_string())?;
        gif.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
        Ok(Self { gif, count: 0 })
    }
}

fn shrink(picture: &Picture) -> Vec<u8> {
    let n = SMALLER as usize;
    let mut out = Vec::with_capacity(SMALL.0 * SMALL.1 * 3);
    for y in 0..SMALL.1 {
        for x in 0..SMALL.0 {
            for c in 0..3 {
                let row = |dy: usize| (0..n).map(move |dx| ((y * n + dy) * SIZE.0 as usize + x * n + dx) * 4 + c);
                let sum: u32 = (0..n).flat_map(row).map(|i| u32::from(picture.0[i])).sum();
                out.push((sum / (n * n) as u32) as u8);
            }
        }
    }
    out
}

impl Encoder for Writer {
    fn add(&mut self, picture: &Picture, _: &[[i16; 2]]) -> Result<(), String> {
        self.count += 1;
        if !(self.count - 1).is_multiple_of(FEWER) {
            return Ok(());
        }
        let mut frame = Frame::from_rgb_speed(SMALL.0 as u16, SMALL.1 as u16, &shrink(picture), 10);
        (frame.delay, frame.dispose) = ((100 * FEWER / FPS) as u16, DisposalMethod::Keep);
        frame.buffer = Cow::Owned(frame.buffer.into_owned());
        self.gif.write_frame(&frame).map_err(|e| e.to_string())
    }

    fn finish(self: Box<Self>) -> Result<(), String> {
        self.gif.into_inner().map_err(|e| e.to_string())?.into_inner().map(drop).map_err(|e| e.to_string())
    }
}
