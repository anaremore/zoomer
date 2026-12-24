//! What is on tonight: five short films and an intermission. Each is a function of its own time, so everybody sees the
//! same picture at the same moment, as long as their clocks agree.

use super::{pen::*, sounds as s, *};
use crate::audio::shots::Shot;

/// How far between two moments we are, 0 before and 1 after.
fn to(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

/// The same, but it starts and stops softly.
fn soft(t: f32, a: f32, b: f32) -> f32 {
    let x = to(t, a, b);
    x * x * (3.0 - 2.0 * x)
}

/// Up and down again.
fn hop(t: f32, a: f32, b: f32) -> f32 {
    (to(t, a, b) * PI).sin()
}

fn wave(t: f32, per_second: f32) -> f32 {
    (t * per_second * TAU).sin()
}

pub struct Film {
    pub title: &'static str,
    pub long: f32,
    pub draw: fn(&mut Pen, f32),
    /// What is heard, and when.
    pub cues: &'static [(f32, fn() -> Shot)],
}

pub const FILMS: [Film; 6] = [
    Film { title: "The Three-Foot Putt", long: 36.0, draw: putt, cues: &[
        (0.2, s::ragtime), (3.5, s::pluck), (4.7, s::pluck), (5.9, s::pluck), (9.2, s::slide_down), (11.0, s::tick), (12.0, s::tick), (13.0, s::tick), (15.0, s::plonk),
        (18.0, s::roll), (20.0, s::tock), (23.2, s::boing), (24.6, s::slide_down), (27.0, s::clunk), (29.6, s::alarm), (31.4, s::alarm), (33.6, s::trombone),
    ] },
    Film { title: "Parallel Parking at Par 4", long: 34.0, draw: parking, cues: &[
        (0.2, s::chimes), (3.6, s::beeps), (7.0, s::bonk), (10.0, s::ding), (13.0, s::chirp), (15.2, s::clatter), (20.0, s::ding), (23.6, s::pop), (25.4, s::stamp), (26.0, s::polite), (31.0, s::chimes),
    ] },
    Film { title: "Invasion of the Sand Trap", long: 42.0, draw: saucer, cues: &[
        (0.2, s::theremin), (3.8, s::hum), (6.4, s::hum), (10.2, s::beam), (13.4, s::beam), (18.0, s::bleeps), (21.0, s::bleeps), (23.2, s::buzzer), (25.0, s::plonk), (28.3, s::slide_down), (29.0, s::poof), (31.2, s::beam), (34.6, s::whoosh), (36.2, s::theremin),
    ] },
    Film { title: "The Valet", long: 38.0, draw: valet, cues: &[
        (0.2, s::walking), (2.0, s::walking), (4.2, s::keys), (6.6, s::growl), (8.6, s::drums), (10.6, s::screech), (12.6, s::drums), (14.6, s::screech), (17.0, s::whoosh), (18.6, s::cymbal), (20.6, s::clunk), (22.5, s::plonk), (26.0, s::putter), (31.0, s::till), (33.6, s::walking),
    ] },
    Film { title: "18th Hole, Last Light", long: 36.0, draw: newsreel, cues: &[
        (0.2, s::fanfare), (6.0, s::crack), (6.3, s::whoosh), (9.4, s::propeller), (13.0, s::slide_up), (15.6, s::whoosh), (18.0, s::roll), (21.6, s::tock), (22.4, s::slide_up), (26.6, s::music_box), (28.3, s::boop), (32.6, s::fanfare),
    ] },
    Film { title: "Intermission", long: 28.0, draw: intermission, cues: &[
        (0.2, s::marimba), (3.0, s::march), (5.0, s::march), (7.0, s::march), (9.0, s::march), (12.0, s::ding), (24.0, s::boop), (25.0, s::boop), (26.0, s::boop),
    ] },
];

pub fn program() -> f32 {
    FILMS.iter().map(|f| f.long).sum()
}

/// Which film is on at a time, and for how long it has been.
pub fn at(time: f64) -> (usize, f32) {
    let mut t = time.rem_euclid(f64::from(program())) as f32;
    for (i, film) in FILMS.iter().enumerate() {
        if t < film.long {
            return (i, t);
        }
        t -= film.long;
    }
    (0, 0.0)
}

// ------------------------------------------------------------- What many of them need

/// A card with words, as silent films have.
fn card(p: &mut Pen, [dark, line, ink]: [Rgb; 3], face: Face, big: (&'static str, f32), small: &'static str) {
    p.fill(dark);
    for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        // A corner of two lines, with a small fan in it.
        let c = (x * 7.2, y * 3.8);
        p.line(c, (c.0 - x * 2.6, c.1), 0.07, line);
        p.line(c, (c.0, c.1 - y * 1.7), 0.07, line);
        for k in 0..3 {
            let a = Vec2::new(-x, -y) * Vec2::from_angle((k as f32 + 0.5) / 3.0 * FRAC_PI_2);
            p.line((c.0 - x * 0.2, c.1 - y * 0.2), (c.0 + a.x * 0.85, c.1 + a.y * 0.85), 0.05, line);
        }
    }
    p.line((-6.2, 3.8), (6.2, 3.8), 0.03, line);
    p.line((-6.2, -3.8), (6.2, -3.8), 0.03, line);
    let up = if small.is_empty() { 0.0 } else { 0.55 };
    p.text(face, big.0, 0.0, up, big.1, 13.0, ink);
    if !small.is_empty() {
        p.text(Face::Deco, small, 0.0, -1.35, 0.62, 12.0, line);
    }
}

/// Somebody of paper, seen from the side and looking to the right. The feet are at the origin.
struct Figure {
    coat: Rgb,
    legs: Rgb,
    skin: Rgb,
    hat: Rgb,
    /// How far the front arm is up from hanging down, and what is in its hand.
    arm: f32,
    club: f32,
    /// How far the knees are bent.
    low: f32,
    shades: bool,
}

fn figure(p: &mut Pen, f: &Figure) {
    let hip = 1.0 - f.low * 0.4;
    let bend = f.low * 0.35;
    for (x, k) in [(-0.13, -1.0f32), (0.16, 1.0)] {
        p.line((x * 0.5, hip), (x + bend, hip * 0.52), 0.24, f.legs);
        p.line((x + bend, hip * 0.55), (x + k * 0.03, 0.08), 0.20, f.legs);
        p.poly(&[(x - 0.12, 0.0), (x + 0.30, 0.0), (x + 0.24, 0.13), (x - 0.12, 0.16)], f.hat);
    }
    let chest = (0.05 + f.low * 0.25, hip + 0.95);
    p.poly(&[(-0.26, hip - 0.12), (0.26, hip - 0.12), (chest.0 + 0.34, chest.1 - 0.1), (chest.0 + 0.2, chest.1 + 0.08), (chest.0 - 0.28, chest.1 + 0.08), (chest.0 - 0.36, chest.1 - 0.15)], f.coat);
    let head = (chest.0 + 0.08, chest.1 + 0.40);
    p.rect(chest.0 + 0.02, chest.1 + 0.12, 0.17, 0.2, f.skin);
    p.oval(head.0, head.1, 0.27, 0.31, f.skin);
    p.poly(&[(head.0 + 0.24, head.1 + 0.06), (head.0 + 0.38, head.1 - 0.07), (head.0 + 0.22, head.1 - 0.09)], f.skin);
    p.poly(&[(head.0 - 0.31, head.1 + 0.08), (head.0 + 0.27, head.1 + 0.10), (head.0 + 0.20, head.1 + 0.33), (head.0 - 0.18, head.1 + 0.36)], f.hat);
    p.poly(&[(head.0 + 0.12, head.1 + 0.09), (head.0 + 0.52, head.1 + 0.08), (head.0 + 0.24, head.1 + 0.18)], f.hat);
    if f.shades {
        p.poly(&[(head.0 - 0.02, head.1 + 0.07), (head.0 + 0.27, head.1 + 0.07), (head.0 + 0.23, head.1 - 0.07), (head.0 + 0.04, head.1 - 0.06)], f.legs);
    } else {
        p.dot(head.0 + 0.13, head.1 + 0.02, 0.035, f.hat);
        p.poly(&[(head.0 + 0.06, head.1 - 0.09), (head.0 + 0.31, head.1 - 0.13), (head.0 + 0.27, head.1 - 0.19), (head.0 + 0.08, head.1 - 0.15)], f.hat);
    }
    let shoulder = Vec2::new(chest.0 + 0.02, chest.1 - 0.08);
    let way = |a: f32| Vec2::from_angle(a - FRAC_PI_2);
    let elbow = shoulder + way(f.arm * 0.8) * 0.42;
    let hand = elbow + way(f.arm * 1.25 + 0.2) * 0.42;
    if f.club > 0.0 {
        let tip = hand + way(f.arm * 1.1 - 0.05) * f.club;
        p.line(hand.into(), tip.into(), 0.05, f.hat);
        p.poly(&[(tip.x - 0.05, tip.y - 0.05), (tip.x + 0.24, tip.y - 0.05), (tip.x + 0.22, tip.y + 0.09), (tip.x - 0.03, tip.y + 0.09)], f.hat);
    }
    p.line(shoulder.into(), elbow.into(), 0.19, f.coat);
    p.line(elbow.into(), hand.into(), 0.16, f.coat);
    p.dot(hand.x, hand.y, 0.10, f.skin);
}

fn wheel(p: &mut Pen, x: f32, y: f32, r: f32, turn: f32, [dark, light]: [Rgb; 2]) {
    p.dot(x, y, r, dark);
    p.dot(x, y, r * 0.62, light);
    for k in 0..4 {
        let a = Vec2::from_angle(turn + k as f32 * PI / 4.0) * r * 0.6;
        p.line((x - a.x, y - a.y), (x + a.x, y + a.y), r * 0.1, dark);
    }
    p.dot(x, y, r * 0.16, dark);
}

/// A car from the side with its nose to the right, 4 long, standing on the origin.
fn car(p: &mut Pen, [body, dark, glass, chrome]: [Rgb; 4], open: bool, rolled: f32) {
    if open {
        p.line((0.35, 0.95), (0.05, 1.42), 0.07, chrome);
        p.poly(&[(-0.75, 0.9), (-0.42, 0.9), (-0.5, 1.22), (-0.72, 1.22)], dark);
    } else {
        p.poly(&[(-1.25, 0.9), (0.72, 0.9), (0.22, 1.48), (-0.72, 1.50)], body);
        p.poly(&[(-1.0, 0.92), (-0.28, 0.92), (-0.28, 1.38), (-0.66, 1.38)], glass);
        p.poly(&[(-0.18, 0.92), (0.52, 0.92), (0.14, 1.36), (-0.18, 1.38)], glass);
    }
    p.poly(&[(-1.95, 0.34), (1.95, 0.34), (2.02, 0.62), (1.8, 0.80), (0.7, 0.95), (-1.6, 0.98), (-1.98, 0.86)], body);
    p.line((-1.85, 0.62), (1.95, 0.60), 0.05, chrome);
    p.poly(&[(-2.06, 0.34), (-1.7, 0.34), (-1.7, 0.48), (-2.06, 0.48)], chrome);
    p.poly(&[(1.72, 0.34), (2.10, 0.34), (2.10, 0.48), (1.72, 0.48)], chrome);
    p.dot(1.86, 0.68, 0.10, chrome);
    for x in [-1.2, 1.18] {
        p.dot(x, 0.40, 0.44, dark);
        wheel(p, x, 0.36, 0.36, rolled, [dark, chrome]);
    }
}

/// A golf cart, 2.4 long.
fn cart(p: &mut Pen, [body, dark, chrome]: [Rgb; 3], rolled: f32) {
    p.line((-0.75, 0.7), (-0.75, 1.75), 0.06, chrome);
    p.line((0.62, 0.7), (0.38, 1.75), 0.06, chrome);
    p.poly(&[(-1.0, 1.72), (0.62, 1.72), (0.55, 1.88), (-0.92, 1.90)], body);
    p.poly(&[(-1.1, 0.34), (1.12, 0.34), (1.12, 0.62), (0.85, 0.84), (0.52, 0.84), (0.48, 0.56), (-0.15, 0.56), (-0.2, 0.86), (-1.05, 0.9)], body);
    p.rect(-0.45, 0.92, 0.62, 0.16, dark);
    p.rect(-0.70, 1.16, 0.13, 0.5, dark);
    for (i, x) in [-1.0f32, -0.9, -1.08].into_iter().enumerate() {
        p.line((-0.98, 0.8), (x - 0.12, 1.5 + i as f32 * 0.08), 0.04, chrome);
    }
    for x in [-0.72, 0.76] {
        wheel(p, x, 0.28, 0.28, rolled, [dark, chrome]);
    }
}

fn flag(p: &mut Pen, x: f32, y: f32, high: f32, t: f32, [pole, cloth]: [Rgb; 2]) {
    p.line((x, y), (x, y + high), 0.06, pole);
    let w = wave(t, 0.7) * 0.06;
    p.poly(&[(x, y + high), (x + 0.45, y + high - 0.16 + w), (x + 0.9, y + high - 0.25 - w), (x, y + high - 0.52)], cloth);
}

/// A star with as many points, to go off or to shine.
fn star(p: &mut Pen, x: f32, y: f32, points: i32, (inner, outer): (f32, f32), turn: f32, color: Rgb) {
    p.dot(x, y, inner, color);
    for k in 0..points {
        let a = turn + k as f32 / points as f32 * TAU;
        let half = PI / points as f32;
        let q = |a: f32, r: f32| (x + a.cos() * r, y + a.sin() * r);
        p.poly(&[q(a - half, inner * 0.98), q(a, outer), q(a + half, inner * 0.98)], color);
    }
}

fn puff(p: &mut Pen, x: f32, y: f32, r: f32, color: Rgb) {
    p.dot(x, y, r, color);
    p.dot(x - r * 0.8, y - r * 0.25, r * 0.65, color);
    p.dot(x + r * 0.85, y - r * 0.2, r * 0.7, color);
}

// ------------------------------------------------------------- 1. The Three-Foot Putt

fn putt(p: &mut Pen, t: f32) {
    const INK: Rgb = 0x17171C;
    const DARK: Rgb = 0x4A4A54;
    const GRAY: Rgb = 0x8C8C96;
    const SILVER: Rgb = 0xBDBDC6;
    const PAPER: Rgb = 0xEFECE4;
    let cards = [INK, GRAY, PAPER];
    if t < 3.0 {
        return card(p, cards, Face::Slab, ("THE THREE-FOOT PUTT", 1.35), "A TRAGEDY IN ONE STROKE");
    }
    if (15.0..17.6).contains(&t) {
        return card(p, cards, Face::Slab, ("\"THE WIND IS FROM THE WEST.", 0.95), "SO IS MY MORTGAGE.\"");
    }
    if t >= 33.6 {
        return card(p, cards, Face::Slab, ("\"GIMME.\"", 1.7), "THE END");
    }
    p.fill(SILVER);
    p.dot(5.4, 2.6, 0.85, PAPER);
    for (x, y, r) in [(-5.6, 2.9, 0.55), (0.6, 3.3, 0.42)] {
        p.at(x + ((t * 0.12) % 2.0) - 1.0, y, 0.0, (1.6, 0.8), |p| puff(p, 0.0, 0.0, r, PAPER));
    }
    // Trees, the green, and the slope behind it with the road at its foot.
    for i in 0..9 {
        let x = -7.6 + i as f32 * 1.35;
        let r = 0.55 + (i * 7 % 5) as f32 * 0.09;
        p.rect(x, -0.7, 0.14, 1.0, DARK);
        p.dot(x, 0.1, r, GRAY);
    }
    p.poly(&[(-8.0, -4.5), (8.0, -4.5), (8.0, -3.5), (4.4, -3.2), (2.6, -1.5), (1.8, -1.2), (-8.0, -1.2)], GRAY);
    p.poly(&[(-8.0, -4.5), (8.0, -4.5), (8.0, -3.72), (-8.0, -3.72)], DARK);
    for i in 0..6 {
        p.rect(-7.0 + i as f32 * 2.8, -4.1, 1.3, 0.09, PAPER);
    }
    let green = -1.2;
    p.oval(1.0, green, 0.24, 0.07, INK);
    flag(p, 1.0, green, 2.5, t, [INK, PAPER]);
    p.dot(0.66, green + 0.05, 0.07, DARK);
    // The car waits for its part.
    let rings = t >= 29.5;
    let bounce = if rings { wave(t, 1.4).abs() * 0.12 } else { 0.0 };
    p.paper(5.4, -3.75 + bounce, if rings { wave(t, 0.7) * 0.03 } else { 0.0 }, (0.95, 0.95), DARK, |p| car(p, [PAPER, INK, GRAY, SILVER], true, 0.0));
    if rings {
        for i in 0..6 {
            let a = 0.4 + i as f32 * 0.46;
            let far = 1.6 + 0.5 * wave(t + i as f32 * 0.12, 0.7);
            star(p, 5.4 + a.cos() * far * 1.5, -2.6 + a.sin() * far, 5, (0.09, 0.24), t, PAPER);
        }
        p.text(Face::Comic, "HONK", 5.2, -0.6 + bounce, 0.8, 3.0, INK);
    }
    // The ball.
    let start = -1.35;
    let ball = if t < 20.0 {
        (start, green + 0.13)
    } else if t < 23.2 {
        (mix(start, 0.55, soft(t, 19.4, 23.4).min(1.0)), green + 0.13)
    } else if t < 24.8 {
        let u = to(t, 23.2, 24.8);
        (mix(0.55, 2.0, u), green + 0.13 + (u * PI).sin() * 1.9)
    } else if t < 27.0 {
        let u = to(t, 24.8, 27.0);
        let y = mix(green + 0.13, -2.45, u * u);
        (mix(2.0, 5.0, u), y + (u * PI * 3.0).sin().abs() * 0.75 * (1.0 - u))
    } else {
        (5.0, -9.0)
    };
    p.dot(ball.0, ball.1, 0.13, INK);
    p.dot(ball.0, ball.1, 0.105, PAPER);
    // The man, who has all day.
    let science = (9.0..15.0).contains(&t);
    let low = if t < 9.0 { soft(t, 3.6, 4.6) * 0.9 - soft(t, 8.0, 8.8) * 0.9 } else if science { 0.35 } else { 0.0 };
    let swing = if t < 17.6 { 0.35 } else if t < 20.0 { 0.35 - soft(t, 17.8, 19.7) * 0.75 } else { -0.4 + soft(t, 19.85, 20.15) * 1.2 };
    let grief = t >= 29.5;
    let arm = if t < 9.0 { 1.45 } else if science { 1.5 + wave(t, 0.6) * 0.12 } else if grief { 2.3 } else { swing };
    let man = Figure { coat: DARK, legs: INK, skin: PAPER, hat: INK, arm, club: if t >= 17.6 && !grief { 1.05 } else { 0.0 }, low, shades: false };
    p.paper(-2.25, green, 0.0, (1.12, 1.12), GRAY, |p| figure(p, &man));
    if t < 9.0 && t > 4.4 {
        // A plumb line, for a hole one could step into.
        let a = wave(t, 0.55) * 0.35 * (1.0 - to(t, 5.0, 8.6) * 0.7);
        p.at(-1.25, green + 2.0, a, (1.0, 1.0), |p| {
            p.line((0.0, 0.0), (0.0, -1.35), 0.03, INK);
            p.poly(&[(-0.15, -1.3), (0.15, -1.3), (0.0, -1.72)], INK);
        });
    }
    if science {
        let down = soft(t, 9.1, 10.2) - soft(t, 14.4, 15.0);
        p.paper(-0.4, mix(5.8, green + 0.05, down), 0.0, (1.0, 1.0), GRAY, |p| {
            p.arc(0.0, 0.0, (1.65, 2.35), (0.0, PI), PAPER);
            p.rect(0.0, 0.10, 4.7, 0.20, PAPER);
            for i in 1..12 {
                let way = Vec2::from_angle(i as f32 / 12.0 * PI);
                p.line((way * if i % 3 == 0 { 1.8 } else { 2.05 }).into(), (way * 2.3).into(), 0.05, INK);
            }
            p.text(Face::Slab, "90", 0.0, 1.95, 0.42, 1.0, INK);
        });
        p.at(-0.4, green + 0.05, FRAC_PI_2 + (t * 1.1).sin() * 0.8 * down, (1.0, 1.0), |p| p.line((0.0, 0.0), (2.2, 0.0), 0.06, INK));
        // Wind, or the lack of it.
        p.line((-5.2, green), (-5.2, green + 2.9), 0.07, INK);
        for k in 0..4 {
            let limp = -1.35 + wave(t, 0.3) * 0.12;
            let q = Vec2::from_angle(limp);
            let a = Vec2::new(-5.2, green + 2.75) + q * k as f32 * 0.34;
            let b = a + q * 0.36;
            p.line(a.into(), b.into(), 0.42 - k as f32 * 0.06, if k % 2 == 0 { PAPER } else { DARK });
        }
    }
}

// ------------------------------------------------------------- 2. Parallel Parking at Par 4

fn parking(p: &mut Pen, t: f32) {
    const NAVY: Rgb = 0x14283C;
    const GRID: Rgb = 0x24506C;
    const CYAN: Rgb = 0x86C8DA;
    const CREAM: Rgb = 0xF2EAD8;
    let cards = [NAVY, CYAN, CREAM];
    if t < 3.0 {
        return card(p, cards, Face::Deco, ("PARALLEL PARKING AT PAR 4", 1.0), "DEPARTMENT OF MOTOR OPTIMISM");
    }
    if (10.0..12.6).contains(&t) {
        return card(p, cards, Face::Deco, ("CHECK YOUR MIRRORS.", 1.0), "IGNORE YOUR PASSENGERS.");
    }
    if (20.0..22.6).contains(&t) {
        return card(p, cards, Face::Deco, ("WHEN IN DOUBT,", 1.0), "DECLARE IT A GREEN.");
    }
    if t >= 31.0 {
        return card(p, cards, Face::Deco, ("DRIVE SAFELY.", 1.2), "PARK CREATIVELY.");
    }
    let shake = if t > 25.4 { (-(t - 25.4) * 7.0).exp() * 0.3 } else { 0.0 };
    p.at(shake * (t * 60.0).sin(), shake * (t * 47.0).cos(), 0.0, (1.0, 1.0), |p| {
        p.fill(NAVY);
        for i in -8..=8 {
            p.rect(i as f32, 0.0, 0.025, 9.4, GRID);
            p.rect(0.0, i as f32, 16.4, 0.025, GRID);
        }
        // The curb is above, the road below.
        p.poly(&[(-8.4, 1.9), (8.4, 1.9), (8.4, 4.8), (-8.4, 4.8)], GRID);
        p.rect(0.0, 1.9, 16.8, 0.10, CYAN);
        for i in 0..7 {
            p.rect(-7.2 + i as f32 * 2.4, -2.6, 1.2, 0.09, CYAN);
        }
        let above = |p: &mut Pen, body: Rgb, steer: f32| {
            for (x, y, turn) in [(-1.05, 0.72, 0.0), (-1.05, -0.72, 0.0), (1.05, 0.72, steer), (1.05, -0.72, steer)] {
                p.at(x, y, turn, (1.0, 1.0), |p| p.rect(0.0, 0.0, 0.62, 0.22, CREAM));
            }
            p.poly(&[(-1.75, -0.62), (-1.6, -0.74), (1.5, -0.74), (1.8, -0.5), (1.8, 0.5), (1.5, 0.74), (-1.6, 0.74), (-1.75, 0.62)], body);
            p.poly(&[(-1.05, -0.58), (0.62, -0.58), (0.62, 0.58), (-1.05, 0.58)], NAVY);
            p.poly(&[(-0.72, -0.52), (0.25, -0.52), (0.25, 0.52), (-0.72, 0.52)], body);
        };
        let nudge = hop(t, 7.0, 7.5) * 0.12;
        for (x, turn) in [(-3.9 - nudge, nudge * 0.6), (3.9, 0.0)] {
            p.paper(x, 0.95, turn, (1.0, 1.0), GRID, |p| above(p, CYAN, 0.0));
        }
        p.text(Face::Deco, "A", -3.9, 3.0, 0.7, 2.0, CREAM);
        p.text(Face::Deco, "B", 3.9, 3.0, 0.7, 2.0, CREAM);
        // The can, before and after.
        let hit = to(t, 15.2, 17.4);
        p.paper(1.9 + hit * 7.2, 2.9 + hop(t, 15.2, 16.4) * 0.8, -hit * 9.0, (1.0, 1.0), NAVY, |p| {
            p.rect(0.0, 0.0, 0.62, 0.82, CREAM);
            p.rect(0.0, 0.47, 0.78, 0.13, CYAN);
            p.rect(0.0, -0.05, 0.4, 0.10, CYAN);
        });
        let (x, y, turn, steer);
        if t < 10.0 {
            // How it should go, and how it goes.
            for k in 0..14 {
                let u = k as f32 / 13.0;
                p.dot(mix(3.8, 0.0, u), mix(-1.15, 0.95, (u * u) * (3.0 - 2.0 * u)), 0.07, CREAM);
            }
            let back = soft(t, 3.6, 7.0) - soft(t, 7.8, 9.8);
            (x, y, turn, steer) = (mix(3.8, -0.75, back), mix(-1.15, 0.3, back * back), back * 0.36 * (1.2 - back), -0.5 * hop(t, 3.6, 9.8));
        } else {
            let u = to(t, 12.8, 15.6);
            let go = 1.0 - (1.0 - u) * (1.0 - u);
            (x, y, turn, steer) = (mix(-8.9, 0.6, go), mix(-3.4, 2.35, go), 0.72 + soft(t, 14.8, 16.0) * 1.0, 0.3);
            if u < 1.0 && u > 0.0 {
                for k in 0..4 {
                    let v = (go - 0.05 - k as f32 * 0.05).max(0.0);
                    puff(p, mix(-8.9, 0.6, v) - 1.2, mix(-3.4, 2.35, v) - 1.1, 0.16 + k as f32 * 0.06, GRID);
                }
            }
        }
        p.paper(x, y, turn, (1.0, 1.0), NAVY, |p| above(p, CREAM, steer));
        if t < 10.0 {
            let on = hop(t, 6.9, 8.4);
            star(p, -2.6, 0.7, 8, (0.12 * on, 0.75 * on), 0.2, CREAM);
        } else if t > 16.0 && t < 20.0 {
            p.text(Face::Hand, "?", 2.6, 3.4 + wave(t, 0.5) * 0.1, 1.5, 2.0, CREAM);
        }
        let up = soft(t, 23.4, 23.8) + hop(t, 23.8, 24.2) * 0.15;
        if up > 0.0 {
            p.at(0.6, 2.35, 0.0, (1.0, up), |p| flag(p, 0.0, 0.0, 1.9, t, [CREAM, CYAN]));
        }
        if t > 25.2 {
            let down = 1.0 + (1.0 - to(t, 25.2, 25.42)) * 2.2;
            p.paper(0.0, -0.5, 0.14, (down, down), NAVY, |p| {
                p.rect(0.0, 0.0, 9.6, 2.3, CREAM);
                p.rect(0.0, 0.0, 9.2, 1.9, NAVY);
                p.rect(0.0, 0.0, 9.0, 1.7, CREAM);
                p.text(Face::Stencil, "HOLE IN ONE", 0.0, 0.0, 1.5, 8.2, NAVY);
            });
        }
    });
}

// ------------------------------------------------------------- 3. Invasion of the Sand Trap

fn saucer(p: &mut Pen, t: f32) {
    const NIGHT: Rgb = 0x172019;
    const PINE: Rgb = 0x2C3F31;
    const OLIVE: Rgb = 0x4F6E54;
    const MINT: Rgb = 0x93C391;
    const PALE: Rgb = 0xEDF3D8;
    let cards = [NIGHT, MINT, PALE];
    if t < 3.5 {
        return card(p, cards, Face::Fat, ("INVASION OF THE SAND TRAP", 1.05), "IN SHOCKING TWO-TONE");
    }
    if (25.0..28.0).contains(&t) {
        return card(p, cards, Face::Fat, ("EVEN MARS HAS STANDARDS.", 1.0), "");
    }
    if t >= 36.0 {
        return card(p, cards, Face::Fat, ("WATCH THE SKIES.", 1.3), "LOCK YOUR CART.");
    }
    p.fill(NIGHT);
    for i in 0..26 {
        let (x, y) = (rand(i, 301) * 15.6 - 7.8, rand(i, 302) * 5.0 - 0.6);
        p.dot(x, y, 0.03 + rand(i, 303) * 0.04, OLIVE);
    }
    p.dot(-6.0, 3.0, 0.75, OLIVE);
    p.dot(-5.72, 3.14, 0.68, NIGHT);
    for i in 0..13 {
        let x = -8.0 + i as f32 * 1.34;
        let h = 1.6 + rand(i, 304) * 1.4;
        for k in 0..3 {
            let y = -2.0 + k as f32 * h * 0.28;
            let w = 0.75 - k as f32 * 0.2;
            p.poly(&[(x - w, y), (x + w, y), (x, y + h * 0.5)], PINE);
        }
    }
    p.poly(&[(-8.0, -4.5), (8.0, -4.5), (8.0, -2.1), (2.0, -1.85), (-8.0, -2.1)], OLIVE);
    p.oval(-0.2, -3.15, 3.3, 0.75, PALE);
    p.oval(-0.2, -3.22, 3.0, 0.60, MINT);
    // Two who saw it first, and left.
    if t < 11.0 {
        let run = to(t, 6.0, 10.5);
        for k in 0..2 {
            let x = mix(-4.2, -10.0, run) - k as f32 * 1.1;
            let panic = Figure { coat: MINT, legs: NIGHT, skin: PALE, hat: PINE, arm: if t > 5.4 { 2.7 + wave(t + k as f32 * 0.3, 1.3) * 0.35 } else { 0.4 }, club: 0.0, low: 0.0, shades: false };
            p.at(x, -2.5 + if run > 0.0 { wave(t + k as f32 * 0.2, 1.4).abs() * 0.18 } else { 0.0 }, 0.0, (if run > 0.0 { -0.85 } else { 0.85 }, 0.85), |p| figure(p, &panic));
        }
    }
    // Where it is: in from the left, over the car, and then over what is really worth having.
    let over = soft(t, 28.6, 31.0);
    let away = to(t, 34.4, 35.8);
    let shakes = if (22.6..25.0).contains(&t) { wave(t, 0.9) * 0.20 } else { wave(t, 0.35) * 0.04 };
    let (x, y) = (mix(-9.5, 0.0, soft(t, 3.6, 8.0)) + over * 4.4 + away * 5.0, 2.55 + wave(t, 0.4) * 0.10 + away * away * 4.0);
    let small = 1.0 - away * 0.75;
    let beam = if t < 28.2 { soft(t, 9.8, 10.6) } else { soft(t, 31.0, 31.6) * (1.0 - to(t, 34.0, 34.4)) };
    if beam > 0.0 {
        let w = beam * 1.75;
        p.poly(&[(x - 0.7, y - 0.3), (x + 0.7, y - 0.3), (x + w * 1.2, -2.75), (x - w * 1.2, -2.75)], MINT);
        p.poly(&[(x - 0.4, y - 0.3), (x + 0.4, y - 0.3), (x + w * 0.75, -2.75), (x - w * 0.75, -2.75)], PALE);
    }
    let up = soft(t, 10.6, 16.6);
    let fall = to(t, 28.0, 28.9);
    let lift = if t < 28.0 { up * 2.55 } else { 2.55 * (1.0 - fall * fall) };
    p.paper(0.0, -2.85 + lift - to(t, 28.9, 29.0) * 0.45, up * 0.12 * (1.0 - fall) + if t > 28.9 { -0.22 } else { wave(t, 0.5) * 0.03 * up }, (0.92, 0.92), PINE, |p| car(p, [PINE, NIGHT, MINT, PALE], false, t * 0.6));
    if t > 28.9 {
        let u = to(t, 28.9, 30.6);
        for k in 0..5 {
            let a = 0.3 + k as f32 * 0.62;
            puff(p, a.cos() * (1.2 + u * 2.4), -2.9 + a.sin() * (0.5 + u * 1.7), 0.42 * (1.0 - u), PALE);
        }
        // What is left of the trap lies in front of it.
        p.oval(-0.2, -3.45, 2.7, 0.38, PALE);
    }
    let taken = soft(t, 31.6, 34.2);
    let (cx, cy) = (mix(4.4, x, to(t, 34.2, 34.4)), mix(-2.6, 1.9, taken));
    if away <= 0.0 {
        p.paper(cx, cy, taken * wave(t, 0.4) * 0.12, (1.0 - taken * 0.65, 1.0 - taken * 0.65), PINE, |p| cart(p, [PALE, NIGHT, MINT], 0.0));
    }
    // What they found out about the car.
    if (17.6..25.0).contains(&t) {
        let line = mix(1.4, -0.6, to(t, 17.8, 20.0));
        if t < 20.0 {
            p.rect(0.0, line, 4.4, 0.08, NIGHT);
        }
        let on = soft(t, 18.4, 18.9);
        p.paper(5.3, 0.5, 0.0, (on, on), PINE, |p| {
            p.rect(0.0, 0.0, 4.3, 3.1, PALE);
            p.rect(0.0, 0.0, 4.0, 2.8, NIGHT);
            p.text(Face::Tube, "294,812 MILES", 0.0, 0.85, 0.6, 3.5, PALE);
            for k in 0..3 {
                let a = (-1.3 + k as f32 * 0.5, -0.9);
                let b = (a.0 + 0.45, 0.0);
                p.line(a, b, 0.07, MINT);
                p.line(b, (b.0 + 0.45, -0.35), 0.07, MINT);
                p.rect(b.0 + 0.5, -0.42, 0.22, 0.14, MINT);
            }
            wheel(p, 1.35, -0.55, 0.42, 0.3, [MINT, NIGHT]);
        });
        if t > 22.6 {
            p.text(Face::Fat, "NO", -4.6, 1.2, 1.7, 3.0, PALE);
        }
    }
    p.paper(x, y, shakes - away * 0.3, (small, small), NIGHT, |p| {
        p.arc(0.0, 0.28, (0.0, 1.05), (0.0, PI), MINT);
        // Whoever drives it.
        p.dot(0.0, 0.62, 0.26, NIGHT);
        for side in [-1.0f32, 1.0] {
            p.oval(side * 0.10, 0.66, 0.07, 0.10, PALE);
            p.line((side * 0.12, 0.85), (side * 0.26, 1.08), 0.04, NIGHT);
        }
        p.oval(0.0, 0.10, 2.65, 0.46, OLIVE);
        p.oval(0.0, 0.22, 2.35, 0.26, MINT);
        for k in 0..5 {
            let lit = (t * 2.2) as i32 % 5 == k;
            p.dot(-1.8 + k as f32 * 0.9, 0.0 - 0.07 * (2 - (k - 2).abs()) as f32, 0.13, if lit { PALE } else { PINE });
        }
    });
}

// ------------------------------------------------------------- 4. The Valet

fn valet(p: &mut Pen, t: f32) {
    const INK: Rgb = 0x18161D;
    const DUSK: Rgb = 0x35302F;
    const ROADS: Rgb = 0x574D49;
    const AMBER: Rgb = 0xE2A242;
    const CREAM: Rgb = 0xF4EAD5;
    let cards = [INK, AMBER, CREAM];
    let paint = [AMBER, INK, DUSK, CREAM];
    if t < 3.0 {
        return card(p, cards, Face::Cinema, ("THE VALET", 2.2), "A FILM ABOUT TRUST");
    }
    if (22.5..25.0).contains(&t) {
        return card(p, cards, Face::Cinema, ("DISTANCE TRAVELED:", 1.5), "");
    }
    if t >= 33.5 {
        return card(p, cards, Face::Cinema, ("FOUR METERS.", 1.9), "CASH ONLY.");
    }
    let him = |arm: f32| Figure { coat: INK, legs: INK, skin: CREAM, hat: AMBER, arm, club: 0.0, low: 0.0, shades: true };
    if t < 8.5 {
        p.fill(DUSK);
        // A lamp, and somebody under it.
        p.poly(&[(-2.6, 4.5), (-1.6, 4.5), (1.4, -3.0), (-5.6, -3.0)], ROADS);
        p.rect(0.0, -3.75, 16.0, 1.5, INK);
        p.oval(-2.1, -3.0, 3.4, 0.35, AMBER);
        let up = soft(t, 4.4, 5.0);
        let gone = to(t, 5.8, 6.2);
        if gone < 1.0 {
            p.paper(-2.3, -3.0, 0.0, (2.1, 2.1), INK, |p| figure(p, &him(0.2 + up * 1.5)));
            if t < 4.9 {
                let u = to(t, 3.3, 4.9);
                let (x, y) = (mix(7.6, -0.6, u), mix(0.6, 1.2, u) + (u * PI).sin() * 2.2);
                p.at(x, y, t * 9.0, (1.0, 1.0), |p| {
                    p.arc(0.0, 0.0, (0.16, 0.27), (0.0, TAU), AMBER);
                    p.rect(0.5, 0.0, 0.55, 0.12, CREAM);
                    p.rect(0.68, -0.12, 0.10, 0.16, CREAM);
                });
            }
        }
        let on = t > 6.6;
        let shake = if on { wave(t, 1.4) * 0.03 } else { 0.0 };
        if on {
            p.poly(&[(5.2, -1.95), (8.0, -1.1), (8.0, -3.0), (5.2, -2.25)], AMBER);
        }
        p.paper(3.0, -3.4 + shake, 0.0, (1.55, 1.55), INK, |p| car(p, paint, false, 0.0));
        if on {
            p.dot(5.9, -2.35, 0.3, CREAM);
            p.text(Face::Cinema, "VROOM", 3.0, 1.0 + shake * 3.0, 1.2, 5.0, CREAM);
        }
        return;
    }
    if t < 17.0 {
        // As fast as a drawing can go.
        p.fill(AMBER);
        p.dot(5.0, 2.0, 1.5, CREAM);
        let far = (t - 8.5) * 2.4;
        for i in 0..7 {
            let x = (i as f32 * 3.4 + far).rem_euclid(23.8) - 11.9;
            let h = 1.7 + rand(i, 321) * 2.1;
            p.poly(&[(x - 3.0, -2.0), (x + 3.0, -2.0), (x + 0.4, -2.0 + h), (x - 0.5, -2.0 + h * 0.9)], ROADS);
        }
        p.rect(0.0, -3.3, 16.0, 2.6, DUSK);
        for i in 0..6 {
            let x = (i as f32 * 3.6 + far * 7.0).rem_euclid(21.6) - 10.8;
            p.rect(x, -3.9, 1.9, 0.13, CREAM);
            let post = (i as f32 * 3.6 + far * 5.0).rem_euclid(21.6) - 10.8;
            p.rect(post, -1.75, 0.16, 0.75, INK);
        }
        p.rect(0.0, -1.55, 16.0, 0.12, INK);
        let bend = (11.8..14.4).contains(&t);
        let turn = if bend { hop(t, 11.8, 14.4) * 0.16 } else { 0.0 } + wave(t, 1.3) * 0.012;
        for k in 0..if bend { 6 } else { 2 } {
            let u = (t * 1.3 + k as f32 / 6.0).fract();
            puff(p, 3.0 + u * 5.0, -3.1 + u * 0.9, 0.24 + u * 0.55, CREAM);
        }
        p.paper(-0.2 + wave(t, 0.23) * 1.2, -3.35, turn, (-1.75, 1.75), INK, |p| car(p, paint, false, t * 14.0));
        for i in 0..8 {
            let x = (rand(i, 331) * 20.0 + t * 26.0).rem_euclid(22.0) - 11.0;
            p.rect(x, rand(i, 332) * 5.6 - 1.6, 2.2 + rand(i, 333) * 1.8, 0.06, CREAM);
        }
        return;
    }
    if t < 22.5 {
        p.fill(AMBER);
        p.dot(0.0, 1.1, 2.6, CREAM);
        for k in 0..3 {
            p.rect(0.0, -0.4 - k as f32 * 0.45, 16.0, 0.16, AMBER);
        }
        p.poly(&[(8.0, -4.5), (3.4, -4.5), (3.4, -1.4), (8.0, -2.9)], INK);
        p.poly(&[(-8.0, -4.5), (-4.0, -4.5), (-4.0, -2.3), (-8.0, -2.3)], INK);
        for i in 0..9 {
            let x = -3.9 + i as f32 * 0.9 + wave(t, 0.4) * 0.12;
            p.poly(&[(x - 0.55, -4.5), (x + 0.55, -4.5), (x, -3.5)], if i % 2 == 0 { DUSK } else { ROADS });
        }
        p.text(Face::Road, "WATER HAZARD", 5.7, -3.9, 0.42, 3.6, CREAM);
        // It hangs there for longer than it should.
        let u = 0.30 * to(t, 17.0, 18.0) + 0.24 * to(t, 18.0, 19.6) + 0.46 * to(t, 19.6, 20.6);
        let x = mix(9.0, -5.9, u);
        let y = if x > 3.4 { mix(-1.4, -2.9, to(x, 3.4, 8.0)) } else if x > -4.4 { -1.4 + (to(-x, -3.4, 4.4) * PI).sin() * 2.6 - to(-x, -3.4, 4.4) * 0.9 } else { -2.3 };
        let turn = if x > 3.4 { -0.3 } else if x > -4.4 { mix(-0.3, 0.22, to(-x, -3.4, 4.4)) } else { 0.0 };
        p.paper(x, y, turn, (-1.15, 1.15), INK, |p| car(p, paint, false, t * 10.0));
        return;
    }
    // All of it, from far enough away.
    p.fill(DUSK);
    p.dot(5.8, 3.2, 0.5, CREAM);
    p.poly(&[(-8.0, 0.6), (8.0, 0.6), (8.0, -4.5), (-8.0, -4.5)], ROADS);
    for i in 0..9 {
        let x = -6.4 + i as f32 * 1.6;
        p.line((x, -0.9), (x - 0.35, -2.9), 0.06, CREAM);
    }
    p.line((-7.6, 0.6), (-7.6, 3.2), 0.07, INK);
    p.dot(-7.6, 3.25, 0.17, CREAM);
    let go = soft(t, 25.8, 28.6);
    p.paper(mix(0.65, -0.95, go), -2.2, 0.0, (-0.34, 0.34), DUSK, |p| car(p, paint, false, go * 5.0));
    if t > 26.0 && t < 28.6 {
        let u = (t * 1.2).fract();
        puff(p, mix(0.65, -0.95, go) + 0.8 + u * 0.5, -2.0 + u * 0.3, 0.05 + u * 0.09, CREAM);
    }
    if t > 29.4 {
        p.paper(-1.9, -2.25, 0.0, (0.62, 0.62), DUSK, |p| p.at(0.0, 0.0, 0.0, (-1.0, 1.0), |p| figure(p, &him(0.2 + soft(t, 30.2, 30.8) * 1.35))));
        if t > 31.0 {
            p.text(Face::Cinema, "AHEM.", -2.5, -0.2, 0.6, 3.0, CREAM);
        }
    }
}

// ------------------------------------------------------------- 5. 18th Hole, Last Light

fn newsreel(p: &mut Pen, t: f32) {
    const UMBER: Rgb = 0x221813;
    const BRONZE: Rgb = 0x6E5238;
    const TAN: Rgb = 0xA47C4C;
    const OCHRE: Rgb = 0xD2A65C;
    const PALE: Rgb = 0xF6E8CC;
    let cards = [UMBER, OCHRE, PALE];
    if t < 3.0 {
        return card(p, cards, Face::Slab, ("18TH HOLE, LAST LIGHT", 1.25), "NEWS OF THE FAIRWAY  -  HISTORY IN THE MAKING");
    }
    if (18.0..21.0).contains(&t) {
        return card(p, cards, Face::Slab, ("A SHOT FOR THE AGES.", 1.2), "FOUR HUNDRED AND TWELVE YARDS.");
    }
    if t >= 32.5 {
        return card(p, cards, Face::Slab, ("PLAY IT AS IT LIES.", 1.3), "THE END");
    }
    if t < 9.0 {
        p.fill(OCHRE);
        for k in 0..12 {
            let a = k as f32 / 12.0 * PI;
            p.poly(&[(2.5, -1.8), (2.5 + a.cos() * 14.0, -1.8 + a.sin() * 14.0), (2.5 + (a + 0.13).cos() * 14.0, -1.8 + (a + 0.13).sin() * 14.0)], PALE);
        }
        p.dot(2.5, -1.8, 1.9, PALE);
        p.poly(&[(-8.0, -4.5), (8.0, -4.5), (8.0, -2.2), (0.0, -1.7), (-8.0, -2.4)], BRONZE);
        // Those who will tell their children about it.
        for i in 0..10 {
            let x = 3.2 + i as f32 * 0.52;
            let up = if t > 6.0 { hop((t * 1.2 + i as f32 * 0.17).fract(), 0.0, 1.0) * 0.18 } else { 0.0 };
            p.dot(x, -1.75 + up, 0.20, UMBER);
            p.rect(x, -2.2 + up, 0.40, 0.65, UMBER);
        }
        let back = soft(t, 3.4, 5.4);
        let through = soft(t, 5.75, 6.15);
        let arm = -0.2 - back * 1.9 + through * 4.6;
        let hero = Figure { coat: UMBER, legs: UMBER, skin: TAN, hat: UMBER, arm, club: 1.3, low: 0.2 * back * (1.0 - through), shades: false };
        p.paper(-4.6, -2.5, 0.0, (1.65, 1.65), TAN, |p| figure(p, &hero));
        let u = to(t, 6.0, 7.6);
        let (x, y) = (mix(-3.3, 9.0, u), -2.0 + (u * 1.9).sin() * 6.2);
        if t < 6.0 {
            p.rect(-3.3, -2.28, 0.06, 0.32, PALE);
        }
        for k in 1..7 {
            let v = (u - k as f32 * 0.035).max(0.0);
            if u > 0.0 {
                p.dot(mix(-3.3, 9.0, v), -2.0 + (v * 1.9).sin() * 6.2, 0.10 - k as f32 * 0.012, UMBER);
            }
        }
        p.dot(x, y, 0.17, UMBER);
        p.dot(x, y, 0.14, PALE);
        star(p, -3.3, -2.0, 9, (0.4 * hop(t, 5.98, 6.4), 1.5 * hop(t, 5.98, 6.4)), 0.1, PALE);
        return;
    }
    if t < 18.0 {
        p.fill(UMBER);
        for i in 0..30 {
            p.dot(rand(i, 341) * 16.0 - 8.0, rand(i, 342) * 9.0 - 4.5, 0.03 + rand(i, 343) * 0.04, OCHRE);
        }
        // The moon, which has seen better.
        p.dot(3.0, 1.2, 1.55, OCHRE);
        p.dot(3.0, 1.2, 1.40, PALE);
        for (x, y, r) in [(2.4, 1.7, 0.22), (3.7, 0.6, 0.28), (3.3, 2.1, 0.14), (2.5, 0.6, 0.12)] {
            p.dot(x, y, r, OCHRE);
        }
        p.dot(3.4, 1.45, 0.09, UMBER);
        p.dot(2.85, 1.45, 0.09, UMBER);
        p.line((2.85, 0.75), (3.35, 0.75), 0.07, UMBER);
        for (x, y, w) in [(-5.0, -3.6, 2.6), (0.4, -4.1, 3.4), (5.6, -3.5, 2.4)] {
            p.at(x, y, 0.0, (w * 0.7, 1.0), |p| puff(p, 0.0, 0.0, 0.9, BRONZE));
        }
        // Up past the plane, around the moon, and home on fire.
        let up = to(t, 9.2, 12.6);
        let round = to(t, 12.6, 15.4);
        let down = to(t, 15.4, 17.8);
        let place = |up: f32, round: f32, down: f32| {
            if round <= 0.0 {
                (mix(-8.4, 3.0, up), mix(-4.8, -0.95, up) + (up * PI).sin() * 1.7)
            } else if down <= 0.0 {
                let a = -FRAC_PI_2 + round * TAU;
                (3.0 + a.cos() * 2.15, 1.2 + a.sin() * 2.15)
            } else {
                (mix(3.0, -6.6, down), mix(-0.95, -5.4, down * down))
            }
        };
        let (x, y) = place(up, round, down);
        if down > 0.0 {
            let way = Vec2::new(0.88, 0.36 + down * 0.35).normalize();
            let side = way.perp();
            for (long, wide, color) in [(3.4, 0.55, BRONZE), (2.5, 0.40, OCHRE), (1.5, 0.26, PALE)] {
                let long = long + wave(t, 1.4) * 0.25;
                p.poly(&[(x - side.x * wide, y - side.y * wide), (x + way.x * long, y + way.y * long), (x + side.x * wide, y + side.y * wide)], color);
            }
        } else {
            for k in 1..9 {
                let d = k as f32 * 0.035;
                let (x, y) = if round > 0.0 { if round > d { place(1.0, round - d, 0.0) } else { place(1.0 - (d - round), 0.0, 0.0) } } else { place((up - d).max(0.0), 0.0, 0.0) };
                p.dot(x, y, 0.075, OCHRE);
            }
        }
        p.dot(x, y, 0.20, PALE);
        // The pilot will not be believed.
        let fly = to(t, 9.0, 16.5);
        p.paper(mix(6.0, -10.0, fly), -1.5 + wave(t, 0.35) * 0.18 + hop(t, 10.6, 11.6) * 0.5, 0.05, (-1.0, 1.0), UMBER, |p| {
            p.poly(&[(-1.7, 0.0), (-1.2, -0.28), (1.0, -0.32), (1.35, 0.0), (1.0, 0.30), (-1.2, 0.18)], TAN);
            p.poly(&[(-1.75, 0.0), (-1.35, 0.05), (-1.5, 0.65), (-1.85, 0.65)], OCHRE);
            p.rect(0.35, 0.72, 1.9, 0.13, OCHRE);
            p.rect(0.35, -0.42, 1.9, 0.13, OCHRE);
            for x in [-0.3, 1.0] {
                p.line((x, -0.4), (x, 0.7), 0.05, PALE);
            }
            p.dot(-0.25, 0.42, 0.20, PALE);
            p.poly(&[(-0.4, 0.40), (-1.35, 0.55 + wave(t, 1.4) * 0.12), (-1.3, 0.38 + wave(t, 1.4) * 0.12), (-0.4, 0.28)], PALE);
            p.rect(1.42, 0.0, 0.08, 1.5 * wave(t, 1.4).abs().max(0.25), PALE);
        });
        return;
    }
    p.fill(OCHRE);
    p.dot(-4.8, 0.4, 1.3, PALE);
    p.poly(&[(-8.0, -1.0), (-4.5, 0.0), (-1.0, -0.8), (3.0, 0.3), (8.0, -0.7), (8.0, -4.5), (-8.0, -4.5)], TAN);
    p.poly(&[(-8.0, -4.5), (8.0, -4.5), (8.0, -1.9), (-8.0, -1.9)], BRONZE);
    p.oval(1.6, -2.6, 4.6, 0.62, TAN);
    let cup = 2.6;
    p.oval(cup, -2.62, 0.24, 0.07, UMBER);
    flag(p, cup, -2.62, 2.7, t, [UMBER, PALE]);
    let falls = to(t, 21.0, 21.6);
    let rolls = soft(t, 21.6, 28.2);
    let bumped = to(t, 28.3, 29.4);
    let bx = if t < 21.6 { mix(-5.0, -2.2, falls) } else { mix(-2.2, cup - 1.62, rolls) - bumped * 1.0 };
    let by = if t < 21.6 { mix(4.8, -2.48, falls) } else { -2.48 + hop(t, 21.6, 22.4) * 0.8 + hop(t, 28.3, 28.8) * 0.5 };
    // Somebody with a job to do.
    let came = soft(t, 25.6, 28.2);
    let truck = mix(11.0, cup + 0.2, came);
    p.paper(truck, -2.72, 0.0, (1.0, 1.0), UMBER, |p| {
        p.poly(&[(-1.75, 0.35), (1.6, 0.35), (1.6, 2.15), (-0.9, 2.15), (-0.95, 1.35), (-1.75, 1.15)], PALE);
        p.poly(&[(-1.0, 1.35), (-1.55, 1.18), (-1.02, 1.95)], UMBER);
        p.rect(0.35, 0.72, 2.5, 0.16, OCHRE);
        p.rect(0.55, 1.52, 1.35, 0.68, UMBER);
        for i in 0..6 {
            p.rect(-0.05 + i as f32 * 0.25, 1.95, 0.25, 0.20, if i % 2 == 0 { OCHRE } else { BRONZE });
        }
        p.poly(&[(0.25, 3.0), (0.85, 3.0), (0.55, 2.1)], TAN);
        p.dot(0.55, 3.15, 0.40, PALE);
        p.dot(0.55, 3.55, 0.09, BRONZE);
        for x in [-1.05, 0.95] {
            wheel(p, x, 0.34, 0.34, came * -20.0, [UMBER, PALE]);
        }
        if came >= 1.0 {
            p.dot(0.5, 1.45, 0.20, TAN);
            p.rect(0.5, 1.68, 0.36, 0.12, PALE);
        }
    });
    p.dot(bx, by, 0.15, UMBER);
    p.dot(bx, by, 0.12, PALE);
    if t > 28.8 {
        let walk = to(t, 28.8, 30.2);
        let buys = t > 30.8;
        let caddie = Figure { coat: UMBER, legs: UMBER, skin: TAN, hat: PALE, arm: if buys { 1.5 } else { 0.3 }, club: 0.0, low: 0.0, shades: false };
        let x = mix(9.0, 5.2, walk);
        p.paper(x, -2.9 + if walk < 1.0 { wave(t, 1.4).abs() * 0.08 } else { 0.0 }, 0.0, (-1.0, 1.0), TAN, |p| {
            figure(p, &caddie);
            if buys {
                p.poly(&[(0.78, 1.92), (1.0, 1.92), (0.89, 1.52)], TAN);
                p.dot(0.89, 2.02, 0.17, PALE);
            }
        });
    }
}

// ------------------------------------------------------------- Intermission

fn intermission(p: &mut Pen, t: f32) {
    const NIGHT: Rgb = 0x1E2E3A;
    const TEAL: Rgb = 0x2F5A62;
    const ORANGE: Rgb = 0xE67E45;
    const YELLOW: Rgb = 0xF2C94C;
    const CREAM: Rgb = 0xF7F0DC;
    const BUN: Rgb = 0xD9984A;
    if (12.0..17.0).contains(&t) {
        return card(p, [NIGHT, YELLOW, CREAM], Face::Deco, ("PLEASE TURN OFF YOUR LIGHTS.", 0.95), "WE CAN SEE YOUR ALIGNMENT.");
    }
    if t >= 27.0 {
        p.fill(NIGHT);
        // The dot that tells the projectionist to change the reel.
        return p.dot(7.0, 3.7, 0.24, CREAM);
    }
    let turn = t * 0.05;
    p.fill(TEAL);
    for k in 0..12 {
        let a = turn + k as f32 / 12.0 * TAU;
        p.poly(&[(0.0, -0.4), (a.cos() * 12.0, a.sin() * 12.0 - 0.4), ((a + 0.26).cos() * 12.0, (a + 0.26).sin() * 12.0 - 0.4)], NIGHT);
    }
    if t >= 17.0 {
        // Backwards to nothing, as it should be.
        let left = 27.0 - t;
        let part = left.fract();
        p.dot(0.0, 0.35, 3.25, CREAM);
        p.dot(0.0, 0.35, 3.02, ORANGE);
        p.arc(0.0, 0.35, (0.0, 3.02), (FRAC_PI_2, FRAC_PI_2 + part * TAU), YELLOW);
        p.arc(0.0, 0.35, (2.35, 2.45), (0.0, TAU), CREAM);
        p.rect(0.0, 0.35, 6.4, 0.05, CREAM);
        p.rect(0.0, 0.35, 0.05, 6.4, CREAM);
        p.dot(0.0, 0.35, 1.45, NIGHT);
        const COUNT: [&str; 11] = ["1", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];
        p.text(Face::Slab, COUNT[(left.ceil() as usize).min(10)], 0.0, 0.35, 2.0, 2.3, CREAM);
        p.text(Face::Deco, "NEXT FEATURE STARTS WHEN THIS STOPS", 0.0, -3.7, 0.6, 14.0, CREAM);
        return;
    }
    let legs = |p: &mut Pen, high: f32, phase: f32| {
        for k in [-1.0f32, 1.0] {
            let a = wave(t + phase, 0.75) * k * 0.55;
            p.at(k * 0.3, high, a, (1.0, 1.0), |p| {
                p.line((0.0, 0.0), (0.0, -high), 0.10, NIGHT);
                p.poly(&[(-0.12, -high - 0.05), (0.36, -high - 0.05), (0.28, -high + 0.14), (-0.12, -high + 0.14)], CREAM);
            });
        }
    };
    let arms = |p: &mut Pen, x: f32, y: f32, phase: f32| {
        for k in [-1.0f32, 1.0] {
            let a = k * (1.0 + wave(t + phase, 0.75) * 0.6);
            let hand = (k * x + a.sin() * 0.8, y + a.cos().abs() * 0.5);
            p.line((k * x, y), hand, 0.09, NIGHT);
            p.dot(hand.0, hand.1, 0.14, CREAM);
        }
    };
    let face = |p: &mut Pen, y: f32| {
        for k in [-1.0f32, 1.0] {
            p.oval(k * 0.22, y, 0.10, 0.15, NIGHT);
        }
        p.arc(0.0, y - 0.18, (0.20, 0.28), (PI * 1.1, PI * 1.9), NIGHT);
    };
    p.poly(&[(-8.0, -4.5), (8.0, -4.5), (8.0, -3.0), (-8.0, -3.0)], ORANGE);
    p.rect(0.0, -3.0, 16.0, 0.14, YELLOW);
    if t < 3.0 {
        let on = soft(t, 0.1, 0.6);
        p.paper(0.0, 0.7, -0.05, (on, on), NIGHT, |p| {
            p.poly(&[(-6.6, -1.3), (6.6, -1.3), (7.0, 0.0), (6.6, 1.3), (-6.6, 1.3), (-7.0, 0.0)], YELLOW);
            p.text(Face::Script, "Intermission", 0.0, 0.1, 2.2, 11.5, NIGHT);
        });
        p.text(Face::Deco, "STRETCH YOUR TIRES", 0.0, -1.7, 0.8, 12.0, CREAM);
        return;
    }
    let walk = (t - 3.0) * 2.05 - 10.0;
    let bob = |phase: f32| wave(t + phase, 0.75).abs() * 0.22;
    // Popcorn leads, as it is the lightest.
    p.paper(walk + 6.6, -3.0 + bob(0.0), 0.0, (1.25, 1.25), NIGHT, |p| {
        legs(p, 0.75, 0.0);
        arms(p, 0.75, 1.6, 0.0);
        for i in 0..7 {
            let x = -0.72 + i as f32 * 0.24;
            p.dot(x, 2.5 + (i % 2) as f32 * 0.16, 0.24, if i % 3 == 0 { YELLOW } else { CREAM });
        }
        p.poly(&[(-0.66, 0.75), (0.66, 0.75), (0.86, 2.45), (-0.86, 2.45)], CREAM);
        for k in [-2, 0, 2] {
            let (a, b) = (k as f32 * 0.19, k as f32 * 0.245);
            p.poly(&[(a - 0.10, 0.75), (a + 0.10, 0.75), (b + 0.13, 2.45), (b - 0.13, 2.45)], ORANGE);
        }
        p.dot(0.0, 1.6, 0.48, CREAM);
        face(p, 1.72);
    });
    for i in 0..5 {
        let u = (t * 0.8 + i as f32 * 0.2).fract();
        p.dot(walk + 6.6 + (i as f32 - 2.0) * 0.55 * (0.5 + u), 0.6 + (u * PI).sin() * 1.3, 0.16, CREAM);
    }
    p.paper(walk + 1.6, -3.0 + bob(0.33), 0.06, (1.25, 1.25), NIGHT, |p| {
        legs(p, 0.7, 0.33);
        arms(p, 0.62, 1.4, 0.33);
        p.poly(&[(-0.62, 0.95), (-0.4, 0.7), (0.4, 0.7), (0.62, 0.95), (0.62, 2.35), (0.4, 2.6), (-0.4, 2.6), (-0.62, 2.35)], BUN);
        p.dot(0.0, 2.65, 0.34, ORANGE);
        p.poly(&[(-0.34, 0.8), (0.34, 0.8), (0.34, 2.65), (-0.34, 2.65)], ORANGE);
        for k in 0..5 {
            let y = 0.95 + k as f32 * 0.17;
            p.line((if k % 2 == 0 { -0.2 } else { 0.2 }, y), (if k % 2 == 0 { 0.2 } else { -0.2 }, y + 0.17), 0.08, YELLOW);
        }
        face(p, 2.25);
    });
    p.paper(walk - 3.2, -3.0 + bob(0.66), 0.0, (1.25, 1.25), NIGHT, |p| {
        legs(p, 0.7, 0.66);
        arms(p, 0.66, 1.5, 0.66);
        p.line((0.12, 2.3), (0.42, 3.25), 0.12, YELLOW);
        p.line((0.42, 3.25), (0.85, 3.32), 0.12, YELLOW);
        p.poly(&[(-0.52, 0.7), (0.52, 0.7), (0.72, 2.3), (-0.72, 2.3)], YELLOW);
        p.rect(0.0, 2.36, 1.6, 0.18, CREAM);
        p.poly(&[(-0.6, 1.3), (0.6, 1.3), (0.67, 1.95), (-0.67, 1.95)], CREAM);
        face(p, 1.72);
    });
    let words = if t < 6.0 { "HOT BUTTERED POPCORN" } else if t < 9.0 { "ALL-BEEF(?) DOGS" } else { "COLD SODA, LUKEWARM ADVICE" };
    p.text(Face::Fat, words, 0.0, 3.3, 0.95, 14.0, YELLOW);
}
