//! Colors that players mix themselves, and how strong each may get. The game and the server go by the same limits, so nobody
//! can send one that the wheel doesn't have.
//!
//! A color is a place on the wheel, how strong it is and how bright. All that can be chosen like this suits the poster:
//! neon stops where the ready-made ones do, nothing gets as dark as the ink lines, and around the red of tail lights and
//! the pink of the ball the wheel has cherry and raspberry. See `docs/LOOK.md`.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

/// 0xRRGGBB, as on the screen.
pub type Rgb = u32;

/// The lightness of the darkest and the brightest there is, from night blue to cream.
const LOW: f32 = 0.27;
const HIGH: f32 = 0.95;
/// The strongest there is, and how much less that is right at one of the two that are taken.
const STRONGEST: f32 = 0.19;
const LESS: f32 = 0.05;
/// Lightness and hue of the red of tail lights, and of the ball.
const TAKEN: [(f32, f32); 2] = [(0.606, 24.6), (0.652, 359.5)];
/// So far a color may be off, as a screen only has whole steps, and not every computer counts the last digit alike.
const LOOSE: f32 = 0.006;

/// A color taken apart: how light it is, how strong, and its hue in degrees. (This is Oklch.)
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tone {
    light: f32,
    strong: f32,
    hue: f32,
}

impl Tone {
    /// The light of each lamp of a screen. Below 0 or above 1 it can't show it.
    fn lamps(self) -> [f32; 3] {
        let (sin, cos) = self.hue.to_radians().sin_cos();
        let (a, b) = (self.strong * cos, self.strong * sin);
        let l = (self.light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (self.light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (self.light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    }

    fn rgb(self) -> Rgb {
        self.lamps().into_iter().fold(0, |all, lamp| {
            let lamp = lamp.clamp(0.0, 1.0);
            let v = if lamp <= 0.003_130_8 { lamp * 12.92 } else { 1.055 * lamp.powf(1.0 / 2.4) - 0.055 };
            all << 8 | (v * 255.0).round() as Rgb
        })
    }

    fn of(color: Rgb) -> Self {
        let [r, g, b] = [16, 8, 0].map(|at| {
            let v = (color >> at & 255) as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        });
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        let light = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
        let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
        let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
        Self { light, strong: a.hypot(b), hue: b.atan2(a).to_degrees().rem_euclid(360.0) }
    }
}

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
        let strong = (low + high) / 2.0;
        let fits = Tone { light, strong, hue }.lamps().iter().all(|v| (-1e-4..=1.0001).contains(v));
        if fits { low = strong } else { high = strong }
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
        Tone { light, strong: strongest(light, self.hue) * self.strength, hue: self.hue }.rgb()
    }

    /// The one that comes closest to this color. A strong red becomes cherry and a strong pink raspberry, which are darker, as
    /// the same lightness would only leave something pale.
    pub fn near(color: Rgb) -> Self {
        let Tone { light, strong, hue } = Tone::of(color);
        let (light, middle) = (light.clamp(LOW, HIGH), middle(hue));
        let taken = TAKEN.map(|(_, at)| hill(apart(hue, at), 26.0));
        let light = light.min(light + (middle - light) * taken[0].max(taken[1]) * ((strong - 0.14) / 0.06).clamp(0.0, 1.0));
        let bright = if light < middle { (light - LOW) / (middle - LOW) * 0.5 } else { 0.5 + (light - middle) / (HIGH - middle) * 0.5 };
        Self { hue, strength: (strong / strongest(light, hue).max(1e-4)).min(1.0), bright }
    }
}

/// Whether the wheel has it.
pub fn is_allowed(color: Rgb) -> bool {
    let Tone { light, strong, hue } = Tone::of(color);
    color <= 0xFFFFFF && (LOW - LOOSE..=HIGH + LOOSE).contains(&light) && strong <= strongest(light, hue) + LOOSE
}

/// The color itself if the wheel has it, and else the nearest that it has.
pub fn allowed(color: Rgb) -> Rgb {
    if is_allowed(color) { color } else { Mix::near(color & 0xFFFFFF).rgb() }
}

/// What keeps the wheel from having a color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// Too close to tail lights, or to the ball.
    Red,
    Pink,
    Dark,
    Strong,
}

pub fn taken(color: Rgb) -> Option<Taken> {
    let Tone { light, strong, hue } = Tone::of(color);
    let near = |i: usize| strong > 0.14 && apart(hue, TAKEN[i].1).abs() < 17.0;
    match () {
        _ if is_allowed(color) => None,
        _ if light < LOW => Some(Taken::Dark),
        _ if near(0) => Some(Taken::Red),
        _ if near(1) => Some(Taken::Pink),
        _ => Some(Taken::Strong),
    }
}

pub fn is_light(color: Rgb) -> bool {
    Tone::of(color).light > 0.62
}

/// The colors of a look that somebody mixed: what of theirs has it, by a number that only the game knows, and the color.
/// Unlike the rest of a look the server understands these.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dyes(pub Vec<(u8, [u8; 3])>);

/// The paint of the car, and two for each of the eight things on a driver that can be dyed.
pub const MAX_DYES: usize = 17;

impl Dyes {
    pub fn put(&mut self, place: u8, color: Rgb) {
        let [_, r, g, b] = color.to_be_bytes();
        self.0.push((place, [r, g, b]));
    }

    pub fn get(&self, place: u8) -> Option<Rgb> {
        self.0.iter().find(|d| d.0 == place).map(|(_, [r, g, b])| Rgb::from_be_bytes([0, *r, *g, *b]))
    }

    /// Whatever the wheel doesn't have becomes the nearest that it has.
    pub(crate) fn tidy(&mut self) {
        for (_, color) in &mut self.0 {
            let [_, r, g, b] = allowed(Rgb::from_be_bytes([0, color[0], color[1], color[2]])).to_be_bytes();
            *color = [r, g, b];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How different two colors look.
    fn between(a: Rgb, b: Rgb) -> f32 {
        let [a, b] = [a, b].map(|c| {
            let Tone { light, strong, hue } = Tone::of(c);
            let (sin, cos) = hue.to_radians().sin_cos();
            [light, strong * cos, strong * sin]
        });
        a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt()
    }

    /// Red says that somebody brakes, and pink is where the ball is. Nobody may wear either, whatever their game sends.
    #[test]
    fn nobody_gets_the_red_of_tail_lights_or_the_pink_of_the_ball() {
        const RED: Rgb = 0xF0202A;
        const PINK: Rgb = 0xFF1E8C;
        for color in (0..=0xFFFFFF).step_by(997).chain([RED, PINK, 0xFF0000, 0xFF00FF, 0x00FF00, 0, 0xFFFFFF, u32::MAX]) {
            let now = allowed(color);
            assert!(between(now, RED) > 0.08 && between(now, PINK) > 0.08, "{color:06X} became {now:06X}");
            assert!(Tone::of(now).strong < STRONGEST + LOOSE && Tone::of(now).light > 0.25, "{color:06X} became {now:06X}");
            assert_eq!(allowed(now), now, "{color:06X} changes again");
        }
        assert!(![RED, PINK].into_iter().any(is_allowed));
        // What the wheel shows is what others get, down to the last step.
        for i in 0..36 * 11 * 11 {
            let mix = Mix { hue: (i / 121 * 10) as f32, strength: (i / 11 % 11) as f32 / 10.0, bright: (i % 11) as f32 / 10.0 };
            assert!(is_allowed(mix.rgb()), "{mix:?}");
        }
    }
}
