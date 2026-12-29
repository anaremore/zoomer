//! Small drawings for the menus that are made of more than boxes. White, for whoever shows them to color.

use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};

use crate::mixer::Mix;

/// How many pixels there are for one of the drawing, and points that are looked at in each, both ways.
const FINE: u32 = 2;
const LOOKS: u32 = 4;

fn draw(size: UVec2, is_in: impl Fn(Vec2) -> bool) -> Image {
    let whole = size * FINE;
    let mut data = Vec::with_capacity((whole.x * whole.y * 4) as usize);
    for y in 0..whole.y {
        for x in 0..whole.x {
            let looks = (0..LOOKS * LOOKS).map(|i| Vec2::new(x as f32, y as f32) + (Vec2::new((i % LOOKS) as f32, (i / LOOKS) as f32) + 0.5) / LOOKS as f32);
            let hits = looks.filter(|p| is_in(*p / FINE as f32)).count() as u32;
            data.extend([255, 255, 255, (hits * 255 / (LOOKS * LOOKS)) as u8]);
        }
    }
    let size = Extent3d { width: whole.x, height: whole.y, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn inside(p: Vec2, corners: &[(f32, f32)]) -> bool {
    let mut odd = false;
    for (i, a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        if (a.1 > p.y) != (b.1 > p.y) && p.x < (b.0 - a.0) * (p.y - a.1) / (b.1 - a.1) + a.0 {
            odd = !odd;
        }
    }
    odd
}

/// A low car from the side, with a glint: it is new.
pub fn won() -> Image {
    const BODY: [(f32, f32); 17] = [
        (0.8, 8.2), (0.6, 6.4), (5.2, 6.9), (8.4, 7.4), (15.0, 3.0), (17.4, 2.3), (23.6, 2.5), (26.0, 3.4), (32.2, 8.2), (39.0, 9.7),
        (42.6, 11.4), (43.4, 13.2), (43.2, 16.0), (42.0, 17.4), (3.0, 17.4), (1.6, 16.2), (1.2, 12.0),
    ];
    const REAR: [(f32, f32); 4] = [(11.4, 7.9), (16.2, 4.5), (18.9, 4.2), (18.9, 7.9)];
    const FRONT: [(f32, f32); 4] = [(20.9, 4.2), (24.4, 4.5), (28.9, 7.9), (20.9, 7.9)];
    draw(UVec2::new(44, 22), |p| {
        let wheel = [9.8, 33.6].map(|x| p.distance(Vec2::new(x, 16.8))).into_iter().fold(f32::MAX, f32::min);
        if wheel < 5.4 {
            return wheel < 4.3 && wheel > 1.5;
        }
        let glint = (p - Vec2::new(37.6, 4.2)).abs();
        glint.x.sqrt() + glint.y.sqrt() < 2.05 || inside(p, &BODY) && !inside(p, &REAR) && !inside(p, &FRONT)
    })
}

/// Flat wedges in all hues, from `inner` of the way out to the edge, with the first in the middle at the top. `rings` steps
/// from gray to the strongest, or only that.
pub fn wheel(size: u32, inner: f32, rings: usize, bright: f32) -> Image {
    const WEDGES: usize = 36;
    let chip = |wedge: usize, ring: usize| {
        let strength = if rings > 1 { ring as f32 / (rings - 1) as f32 } else { 1.0 };
        Mix { hue: wedge as f32 * 360.0 / WEDGES as f32, strength, bright }.rgb()
    };
    let chips: Vec<_> = (0..WEDGES * rings).map(|i| chip(i / rings, i % rings)).collect();
    let (whole, half) = (size * FINE, (size * FINE) as f32 / 2.0);
    let mut data = Vec::with_capacity((whole * whole * 4) as usize);
    for i in 0..whole * whole {
        let p = Vec2::new((i % whole) as f32, (i / whole) as f32) + 0.5 - half;
        let out = p.length();
        let wedge = (p.x.atan2(-p.y) / std::f32::consts::TAU * WEDGES as f32).round().rem_euclid(WEDGES as f32) as usize % WEDGES;
        // The one in the middle is a dot, and the last ring is as wide as the others.
        let ring = ((out / half * (rings as f32 - 0.5) + 0.5) as usize).min(rings - 1);
        let c = chips[wedge * rings + if rings > 1 { ring } else { 0 }];
        let there = (half - out).min(out - inner * half + if inner == 0.0 { 1.0 } else { 0.0 }).clamp(0.0, 1.0);
        data.extend([(c >> 16) as u8, (c >> 8) as u8, c as u8, (there * 255.0) as u8]);
    }
    let size = Extent3d { width: whole, height: whole, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}
