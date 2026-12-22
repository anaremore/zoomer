//! The few Japanese words on the signs of Midnight Spiral, drawn stroke by stroke, since
//! the game's font has only Latin letters. All of them are everyday words for shops.

use bevy::prelude::*;

use crate::art::{Rgb, Shape};

/// Strokes of one character in a square from (0, 0) at the bottom left to (1, 1).
fn strokes(c: char) -> Vec<&'static [(f32, f32)]> {
    match c {
        'ラ' => vec![&[(0.22, 0.88), (0.78, 0.88)], &[(0.14, 0.62), (0.84, 0.62), (0.72, 0.32), (0.36, 0.06)]],
        'ー' => vec![&[(0.08, 0.5), (0.92, 0.5)]],
        'メ' => vec![&[(0.74, 0.92), (0.56, 0.46), (0.16, 0.08)], &[(0.28, 0.68), (0.80, 0.24)]],
        'ン' => vec![&[(0.14, 0.82), (0.38, 0.64)], &[(0.16, 0.10), (0.52, 0.26), (0.86, 0.70)]],
        'コ' => vec![&[(0.16, 0.78), (0.82, 0.78), (0.82, 0.10)], &[(0.12, 0.16), (0.82, 0.16)]],
        'ゴ' => [strokes('コ'), dots()].concat(),
        'ヒ' => vec![&[(0.80, 0.70), (0.22, 0.54)], &[(0.22, 0.90), (0.22, 0.20), (0.34, 0.10), (0.86, 0.10)]],
        'ル' => vec![&[(0.30, 0.86), (0.28, 0.42), (0.08, 0.10)], &[(0.56, 0.90), (0.56, 0.12), (0.92, 0.48)]],
        'フ' => vec![&[(0.14, 0.84), (0.84, 0.84), (0.72, 0.42), (0.30, 0.06)]],
        'ホ' => vec![
            &[(0.10, 0.70), (0.90, 0.70)],
            &[(0.50, 0.94), (0.50, 0.06), (0.38, 0.12)],
            &[(0.30, 0.50), (0.12, 0.18)],
            &[(0.70, 0.50), (0.88, 0.18)],
        ],
        'ボ' => [strokes('ホ'), dots()].concat(),
        'テ' => vec![&[(0.24, 0.88), (0.76, 0.88)], &[(0.10, 0.60), (0.90, 0.60)], &[(0.52, 0.60), (0.46, 0.30), (0.24, 0.06)]],
        'カ' => vec![&[(0.12, 0.70), (0.84, 0.70), (0.78, 0.14), (0.62, 0.12)], &[(0.46, 0.94), (0.42, 0.48), (0.12, 0.06)]],
        'オ' => vec![&[(0.10, 0.70), (0.90, 0.70)], &[(0.62, 0.94), (0.62, 0.06), (0.48, 0.12)], &[(0.60, 0.68), (0.12, 0.16)]],
        'ケ' => vec![&[(0.32, 0.94), (0.12, 0.48)], &[(0.24, 0.68), (0.90, 0.68)], &[(0.62, 0.68), (0.56, 0.34), (0.30, 0.06)]],
        'ス' => vec![&[(0.16, 0.84), (0.78, 0.84), (0.56, 0.44), (0.12, 0.08)], &[(0.56, 0.44), (0.88, 0.08)]],
        'シ' => vec![&[(0.16, 0.88), (0.38, 0.76)], &[(0.10, 0.62), (0.32, 0.50)], &[(0.14, 0.08), (0.54, 0.26), (0.88, 0.68)]],
        '山' => vec![&[(0.50, 0.94), (0.50, 0.12)], &[(0.14, 0.62), (0.14, 0.12), (0.86, 0.12)], &[(0.86, 0.62), (0.86, 0.04)]],
        '出' => vec![
            &[(0.50, 0.96), (0.50, 0.08)],
            &[(0.20, 0.80), (0.20, 0.52), (0.80, 0.52)],
            &[(0.80, 0.80), (0.80, 0.48)],
            &[(0.10, 0.36), (0.10, 0.08), (0.90, 0.08)],
            &[(0.90, 0.36), (0.90, 0.02)],
        ],
        '口' => vec![&[(0.18, 0.80), (0.18, 0.08)], &[(0.18, 0.76), (0.82, 0.76), (0.82, 0.08)], &[(0.18, 0.16), (0.82, 0.16)]],
        _ => panic!("no strokes for {c}"),
    }
}

/// The two small strokes that turn k into g and h into b.
fn dots() -> Vec<&'static [(f32, f32)]> {
    vec![&[(0.80, 1.02), (0.87, 0.89)], &[(0.93, 1.06), (1.00, 0.93)]]
}

/// Adds a word in the x-y plane facing +z, centered on the origin. `down` writes it from
/// top to bottom, where the long mark stands upright.
pub fn kana(m: &mut Shape, word: &str, size: f32, down: bool, color: Rgb) {
    let count = word.chars().count() as f32;
    for (i, c) in word.chars().enumerate() {
        let step = (i as f32 - (count - 1.0) / 2.0) * 1.12;
        let middle = if down { Vec2::new(0.0, -step) } else { Vec2::new(step, 0.0) };
        for line in strokes(c) {
            let turned = down && c == 'ー';
            let at = |p: (f32, f32)| {
                let p = Vec2::new(p.0 - 0.5, p.1 - 0.5);
                (middle + if turned { Vec2::new(p.y, -p.x) } else { p }) * size
            };
            for pair in line.windows(2) {
                let (a, b) = (at(pair[0]), at(pair[1]));
                let along = (b - a).normalize_or(Vec2::X) * 0.055 * size;
                let side = along.perp();
                // Runs on a little, so that corners are closed.
                let q = [a - along - side, b + along - side, b + along + side, a - along + side];
                let [p0, p1, p2, p3] = q.map(|p| p.extend(0.0));
                m.quad(p0, p1, p2, p3, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_can_be_written_and_faces_the_reader() {
        for word in super::super::WORDS {
            for down in [false, true] {
                let mut m = Shape::new();
                kana(&mut m, word, 1.0, down, 0);
                assert!(m.triangles() > 4 && m.normals().all(|n| n.z > 0.99), "{word}");
            }
        }
    }
}
