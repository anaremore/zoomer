//! Words made of flat shapes, for signs and the sides of trucks.

use std::sync::LazyLock;

use ab_glyph::{Font, FontRef, ScaleFont, point};
use bevy::prelude::*;

use crate::art::{Rgb, Shape};

static FONT: LazyLock<FontRef<'static>> = LazyLock::new(|| {
    FontRef::try_from_slice(include_bytes!("fonts/Kanit-BoldItalic.ttf")).expect("the font is built in")
});

/// Rows of strips a line of text is cut into.
const DETAIL: f32 = 44.0;

/// Adds a line of text in the x-y plane facing +z, centered on the origin. `height` is
/// that of the whole line. Returns its width.
pub fn letters(m: &mut Shape, text: &str, height: f32, color: Rgb) -> f32 {
    let font = FONT.as_scaled(DETAIL);
    let mut x = 0.0;
    let mut last = None;
    let mut strips: Vec<(f32, f32, f32)> = Vec::new();
    for c in text.chars() {
        let id = font.glyph_id(c);
        if let Some(last) = last.replace(id) {
            x += font.kern(last, id);
        }
        if let Some(outline) = FONT.outline_glyph(id.with_scale_and_position(DETAIL, point(x, 0.0))) {
            let bounds = outline.px_bounds();
            let wide = bounds.width() as usize + 1;
            let mut row = vec![0.0_f32; wide * (bounds.height() as usize + 1)];
            outline.draw(|px, py, cover| row[py as usize * wide + px as usize] = cover);
            for (y, row) in row.chunks(wide).enumerate() {
                // Each run of covered pixels is one strip. Partly covered ends make it
                // that much shorter, which keeps slanted edges smooth.
                let mut from: Option<f32> = None;
                for (i, &cover) in row.iter().chain([&0.0]).enumerate() {
                    let at = bounds.min.x + i as f32;
                    match from {
                        None if cover > 0.05 => from = Some(at + 1.0 - cover),
                        Some(start) if cover < 0.95 => {
                            strips.push((start, at + cover, bounds.min.y + y as f32));
                            from = None;
                        }
                        _ => {}
                    }
                }
            }
        }
        x += font.h_advance(id);
    }
    let size = height / DETAIL;
    // Capitals reach about 0.45 of the line above the baseline.
    let place = |px: f32, py: f32| Vec3::new((px - x / 2.0) * size, (-py - DETAIL * 0.225) * size, 0.0);
    for (from, to, y) in strips {
        m.quad(place(from, y + 1.0), place(to, y + 1.0), place(to, y), place(from, y), color);
    }
    x * size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_centered_and_face_the_reader() {
        let mut m = Shape::new();
        let wide = letters(&mut m, "FORE", 1.0, 0);
        let (low, high) = m.bounds();
        assert!(m.triangles() > 50 && wide > 1.0);
        assert!((low.x + high.x).abs() < 0.15 && (low.y + high.y).abs() < 0.12, "{low} {high}");
        assert!(m.normals().all(|n| n.z > 0.99));
    }
}
