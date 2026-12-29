//! Colors that players mix themselves, and how strong each may get.
//!
//! A color is a place on the wheel, how strong it is and how bright. All that can be chosen like this suits the poster,
//! so nobody is ever told no: neon stops where the presets do, nothing gets as dark as the ink lines, and around the red of
//! tail lights and the pink of the ball the wheel has cherry and raspberry. See `docs/LOOK.md`.
//!
//! So far this is a mock for `--menu-part wheel` and postcards. Nothing of it is saved, sent or sold.

use std::sync::{LazyLock, atomic::{AtomicU32, Ordering::Relaxed}};

use bevy::{color::Oklcha, prelude::*};

use crate::art::Rgb;

/// The lightness of the darkest and the brightest there is, from night blue to cream.
const LOW: f32 = 0.27;
const HIGH: f32 = 0.95;
/// The strongest there is, and how much less that is right at one of the two that are taken.
const STRONGEST: f32 = 0.19;
const LESS: f32 = 0.05;
/// Lightness and hue of the red of tail lights, and of the ball.
const TAKEN: [(f32, f32); 2] = [(0.606, 24.6), (0.652, 359.5)];

/// All three can be turned on their own. Hue in degrees, the others 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    pub hue: f32,
    pub strength: f32,
    pub bright: f32,
}

/// A soft hill, 1 at the top.
fn hill(away: f32, wide: f32) -> f32 {
    (-(away / wide).powi(2)).exp()
}

fn apart(a: f32, b: f32) -> f32 {
    (a - b + 180.0).rem_euclid(360.0) - 180.0
}

/// The strongest color that a screen can show.
fn shown(light: f32, hue: f32) -> f32 {
    let (mut low, mut high) = (0.0, 0.4);
    for _ in 0..12 {
        let c = (low + high) / 2.0;
        let it = LinearRgba::from(Oklcha::lch(light, c, hue));
        let fits = [it.red, it.green, it.blue].iter().all(|v| (-1e-4..=1.0001).contains(v));
        if fits { low = c } else { high = c }
    }
    low
}

fn strongest(light: f32, hue: f32) -> f32 {
    let taken = TAKEN.map(|(l, h)| hill(light - l, 0.12) * hill(apart(hue, h), 26.0));
    (shown(light, hue) * 0.92).min(STRONGEST - LESS * taken[0].max(taken[1]))
}

/// How light each hue is where it is most itself: yellow is light and blue is dark.
static MIDDLE: LazyLock<Vec<f32>> = LazyLock::new(|| {
    let middle = |h: usize| {
        let hue = h as f32;
        let lights = (40..90).map(|l| l as f32 / 100.0);
        let most = lights.max_by(|a, b| shown(*a, hue).total_cmp(&shown(*b, hue))).unwrap_or(0.6);
        let taken = TAKEN.map(|(_, at)| hill(apart(hue, at), 30.0));
        most.clamp(0.48, 0.78 + 0.08 * hill(apart(hue, 95.0), 30.0)) - 0.14 * taken[0].max(taken[1])
    };
    (0..360).map(middle).collect()
});

fn middle(hue: f32) -> f32 {
    let hue = hue.rem_euclid(360.0);
    let (at, on) = (hue as usize % 360, hue.fract());
    MIDDLE[at] + (MIDDLE[(at + 1) % 360] - MIDDLE[at]) * on
}

impl Mix {
    pub fn rgb(self) -> Rgb {
        let middle = middle(self.hue);
        let light = if self.bright < 0.5 { LOW + (middle - LOW) * self.bright * 2.0 } else { middle + (HIGH - middle) * (self.bright * 2.0 - 1.0) };
        let [r, g, b, _] = Srgba::from(Oklcha::lch(light, strongest(light, self.hue) * self.strength, self.hue)).to_u8_array();
        Rgb::from(r) << 16 | Rgb::from(g) << 8 | Rgb::from(b)
    }

    /// The one that comes closest to this color. A strong red becomes cherry and a strong pink raspberry, which are darker, as
    /// the same lightness would only leave something pale.
    pub fn near(color: Rgb) -> Self {
        let it = Oklcha::from(Srgba::rgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8));
        let (light, middle) = (it.lightness.clamp(LOW, HIGH), middle(it.hue));
        let taken = TAKEN.map(|(_, at)| hill(apart(it.hue, at), 26.0));
        let light = light.min(light + (middle - light) * taken[0].max(taken[1]) * ((it.chroma - 0.14) / 0.06).clamp(0.0, 1.0));
        let bright = if light < middle { (light - LOW) / (middle - LOW) * 0.5 } else { 0.5 + (light - middle) / (HIGH - middle) * 0.5 };
        Self { hue: it.hue, strength: (it.chroma / strongest(light, it.hue).max(1e-4)).min(1.0), bright }
    }
}

pub fn is_light(color: Rgb) -> bool {
    Oklcha::from(Srgba::rgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8)).lightness > 0.62
}

/// `mix_17A398` in the list of what a car has on.
pub fn read(key: &str) -> Option<Rgb> {
    Rgb::from_str_radix(key.strip_prefix("mix_").filter(|hex| hex.len() == 6)?, 16).ok()
}

/// The place in a palette that stands for `CLOTH`. No palette is that long.
pub const OWN: u8 = 255;
/// What the clothes in the mock are dyed in, as a character has no room for a color of its own yet.
pub static CLOTH: AtomicU32 = AtomicU32::new(0);

pub fn cloth() -> Rgb {
    CLOTH.load(Relaxed)
}
