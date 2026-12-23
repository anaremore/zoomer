//! What is written over the end of a clip: where it was and what happened, and never who.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use bevy::prelude::*;

use super::pack::{Picture, SIZE};
use crate::hud::{ACCENT, CREAM, DIM, PANEL};

/// Seconds before the end at which it comes, and how long that takes.
const SHOWN: f32 = 2.6;
const COMES: f32 = 0.3;

#[derive(Clone, Debug, PartialEq)]
pub struct Title {
    pub place: String,
    pub what: String,
}

/// Ready to be laid over a picture: its place, size and pixels with how solid they are.
pub struct Drawn {
    at: (usize, usize),
    size: (usize, usize),
    pixels: Vec<[f32; 4]>,
}

fn write(d: &mut Drawn, font: &FontRef, text: &str, size: f32, (mut x, y): (f32, f32), color: Color) {
    let c = color.to_srgba();
    let font = font.as_scaled(PxScale::from(size));
    let mut last = None;
    for letter in text.chars() {
        let id = font.glyph_id(letter);
        x += last.map_or(0.0, |last| font.kern(last, id));
        last = Some(id);
        let glyph = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(x, y + font.ascent()));
        x += font.h_advance(id);
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let from = outline.px_bounds().min;
        outline.draw(|dx, dy, share| {
            let (px, py) = (from.x as i32 + dx as i32, from.y as i32 + dy as i32);
            if px < 0 || py < 0 || px as usize >= d.size.0 || py as usize >= d.size.1 {
                return;
            }
            let at = &mut d.pixels[py as usize * d.size.0 + px as usize];
            let share = share.min(1.0);
            for (to, from) in at.iter_mut().zip([c.red, c.green, c.blue, 1.0]) {
                *to += (from - *to) * share;
            }
        });
    }
}

fn width(font: &FontRef, text: &str, size: f32) -> f32 {
    let font = font.as_scaled(PxScale::from(size));
    text.chars().map(|c| font.h_advance(font.glyph_id(c))).sum()
}

impl Title {
    pub fn draw(&self) -> Drawn {
        let font = |data: &'static [u8]| FontRef::try_from_slice(data).expect("the fonts are built in");
        let bold = font(include_bytes!("../fonts/Kanit-BoldItalic.ttf"));
        let medium = font(include_bytes!("../fonts/Kanit-MediumItalic.ttf"));
        let place = self.place.to_uppercase();
        const GAME: &str = "ZOOMER";
        let most = SIZE.0 as f32 - 160.0;
        // Long ones get smaller instead of leaving the picture.
        let fit = |f: &FontRef, text: &str, size: f32| size * (most / width(f, text, size).max(1.0)).min(1.0);
        let big = fit(&bold, &self.what, 60.0);
        let wide = width(&bold, &self.what, big).max(width(&medium, &place, 30.0) + 60.0 + width(&bold, GAME, 26.0));
        let size = ((wide + 64.0) as usize, 128);
        let p = PANEL.to_srgba();
        let mut d = Drawn { at: (48, SIZE.1 as usize - 48 - size.1), size, pixels: vec![[p.red, p.green, p.blue, p.alpha]; size.0 * size.1] };
        let a = ACCENT.to_srgba();
        for row in d.pixels.chunks_exact_mut(size.0) {
            row[..8].fill([a.red, a.green, a.blue, 1.0]);
        }
        write(&mut d, &medium, &place, 30.0, (32.0, 12.0), DIM);
        let right = size.0 as f32 - 28.0 - width(&bold, GAME, 26.0);
        write(&mut d, &bold, GAME, 26.0, (right, 15.0), ACCENT);
        write(&mut d, &bold, &self.what, big, (30.0, 44.0 + (60.0 - big) / 2.0), CREAM);
        d
    }
}

impl Drawn {
    /// Over the picture at this second of so many.
    pub fn over(&self, picture: &mut Picture, now: f32, all: f32) {
        let share = ((now - (all - SHOWN)) / COMES).clamp(0.0, 1.0);
        if share <= 0.0 {
            return;
        }
        let left = (1.0 - share).powi(2);
        let slide = (left * 60.0) as usize;
        for (y, row) in self.pixels.chunks_exact(self.size.0).enumerate() {
            let start = ((self.at.1 + y) * SIZE.0 as usize + self.at.0.saturating_sub(slide)) * 4;
            for (to, &[r, g, b, solid]) in picture.0[start..].chunks_exact_mut(4).zip(row) {
                for (to, from) in to.iter_mut().zip([r, g, b]) {
                    let was = f32::from(*to);
                    *to = (was + (from * 255.0 - was) * solid * share) as u8;
                }
            }
        }
    }
}
