//! Everything before the hall: the terminal and its kerb on the left, long-stay parking, taxis and a hotel on the right.
//! s -210 to 460.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use sim::airport::HALL;

use super::super::{BLUE, CONCRETE, CREAM, DARK, Job, LAMP, LINE, MINT, ORANGE, PAINT, ROAD, STEEL, TAR, YELLOW, jet::round, job, props::{self, SIGN}, rand, shows::{Beat, Stagehand}, slab, there, turned, v};
use super::{cases, on_wall, wall};
use crate::{
    art::{Rgb, Shape, Surface},
    crowd::{Holds, Seat, Way, beside},
    lettering::Face,
    people::Character,
    signs::{Corner, Icon, board, disk, fade, hazard, icon, sheet, write},
    track::at,
};

const WHITE: Rgb = 0xFFFDF2;
const PAVED: [Rgb; 2] = [0xC9C6BE, 0xBFBDB8];
const NIGHT: Rgb = 0x2B4A78;

pub fn build() -> Vec<Job> {
    let mut jobs: Vec<Job> = (0..BAYS).map(|i| job(move || bay(i))).collect();
    jobs.extend((0..DECKS_LONG).map(|i| job(move || parking(i))));
    jobs.extend([job(drum), job(signs), job(cars), job(rank), job(island), job(monument), job(hotel), job(tube)]);
    jobs
}

/// Bends something that was made along a straight road, from `s` on, along the real one.
fn along(m: &Shape, s: f32) -> Shape {
    let bent = (118.0..345.0).contains(&s);
    let place = |p: Vec3| at(ROAD, p.x, p.y, s - p.z);
    if bent { m.refined(6.0).moved(place) } else { m.moved(place) }
}

/// Words on the road, for whoever drives there.
fn on_road(m: &mut Shape, text: &str, s: f32, (high, long): (f32, f32), color: Rgb) {
    let mut it = Shape::new();
    write(&mut it, Face::Road, text, Vec3::ZERO, high, 6.3, color);
    m.add(&it, there(0.0, PAINT, s) * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(1.0, long, 1.0)));
}

// --------------------------------------------------------------- Terminal

/// A bay of the terminal is this long. It begins behind the start and ends where the road is straight again.
const BAY: f32 = 30.0;
const BAYS: usize = 18;
const FIRST: f32 = -210.0;
/// The kerb, the columns, the front of glass and the wall behind it all, across the road.
const CURB: f32 = -18.4;
const POST: f32 = -23.6;
const GLASS: f32 = -30.0;
const REAR: f32 = -53.0;
const STEP: f32 = 0.16;
/// The roof from the road to the back: up like a wing over the cars, and up again behind the counters.
const WAVE: [(f32, f32); 10] = [(-14.8, 13.4), (-17.5, 12.9), (-20.5, 12.0), (-24.0, 11.2), (-28.0, 10.7), (-33.0, 10.9), (-38.0, 12.2), (-43.0, 14.0), (-48.5, 15.2), (REAR - 1.0, 15.0)];

/// How high the roof is there. Between two columns it goes up in an arch. `t` is 0 to 1 along the bay.
fn roof(x: f32, t: f32) -> f32 {
    let i = WAVE.windows(2).position(|w| x <= w[0].0 && x >= w[1].0).unwrap_or(0);
    let (a, b) = (WAVE[i], WAVE[i + 1]);
    let y = a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0);
    let out = ((x - REAR) / (WAVE[0].0 - REAR)).clamp(0.0, 1.0);
    y + (0.5 + 1.9 * out * out) * (1.0 - (2.0 * t - 1.0).powi(2))
}

fn bay(i: usize) -> Shape {
    let mut m = Shape::new();
    let s = FIRST + i as f32 * BAY;
    const STEPS: usize = 10;
    let t = |k: usize| k as f32 / STEPS as f32;
    // The roof, white above and warm below, as all the lamps are under it.
    let row = |k: usize, up: f32| WAVE.iter().map(|&(x, _)| v(x, roof(x, t(k)) + up, -t(k) * BAY)).collect::<Vec<_>>();
    let above: Vec<Vec<Vec3>> = (0..=STEPS).map(|k| row(k, 0.75).into_iter().rev().collect()).collect();
    let below: Vec<Vec<Vec3>> = (0..=STEPS).map(|k| row(k, 0.0)).collect();
    m.skin(&above, |k, j| Some(match j {
        _ if j == WAVE.len() - 2 => YELLOW,
        2 | 3 if (2..8).contains(&k) => [0x6FA0D0, 0x5F92C6][k % 2],
        _ => [0xE9EEF0, 0xDDE4E8][k % 2],
    }));
    m.add(Shape::new().skin(&below, |k, j| Some(if j == 0 { CREAM } else { [0xF6DDA8, 0xEED093][k % 2] })).lamplit(0.86), Transform::IDENTITY);
    for k in 0..STEPS {
        let p = |k: usize, up: f32| v(WAVE[0].0, roof(WAVE[0].0, t(k)) + up, -t(k) * BAY);
        m.quad(p(k, 0.0), p(k + 1, 0.0), p(k + 1, 0.75), p(k, 0.75), CREAM);
        // A line of light along all of its edge.
        let out = Vec3::X * 0.03;
        m.glowing().quad(p(k, 0.22) + out, p(k + 1, 0.22) + out, p(k + 1, 0.50) + out, p(k, 0.50) + out, LAMP).lit();
        let r = |k: usize, up: f32| v(REAR - 1.0, roof(REAR - 1.0, t(k)) + up, -t(k) * BAY);
        m.quad(r(k + 1, 0.0), r(k, 0.0), r(k, 0.75), r(k + 1, 0.75), CREAM);
        wall(&mut m, 1.0, REAR, (-t(k) * BAY, -t(k + 1) * BAY), (0.0, 14.9), NIGHT);
    }
    // Tubes of light under it, over the kerb.
    for k in 0..4 {
        let z = -(k as f32 + 0.5) * BAY / 4.0;
        let y = roof(-20.5, (k as f32 + 0.5) / 4.0) - 0.45;
        m.cube(v(-20.5, y + 0.12, z), v(0.7, 0.2, 5.0), DARK).glowing().cube(v(-20.5, y, z), v(0.5, 0.1, 4.8), LAMP).lit();
    }
    front(&mut m, i);
    // A lane to stop in, and the kerb.
    let mut low = Shape::new();
    low.floor((CURB, -13.82), (-BAY, 0.0), 0.0, 0x545D74);
    for k in 0..5 {
        let (a, b) = (-(k as f32) * 6.0, -(k as f32 + 1.0) * 6.0);
        low.floor((GLASS + 4.0, CURB - 0.5), (b, a), STEP, PAVED[k % 2]);
        // It is bright in front of the glass.
        low.floor((GLASS, GLASS + 4.0), (b, a), STEP, fade(PAVED[k % 2], 0xFFD27A, 0.6));
        low.floor((-14.6, -14.42), (a - 3.6, a - 0.6), PAINT, LINE);
    }
    low.floor((CURB - 0.5, CURB), (-BAY, 0.0), STEP + 0.012, YELLOW);
    wall(&mut low, -1.0, CURB, (0.0, -BAY), (0.0, STEP + 0.012), 0xD9A21E);
    low.as_ground();
    m.add(&low, Transform::IDENTITY);
    column(&mut m);
    if i + 1 == BAYS {
        let mut last = Shape::new();
        column(&mut last);
        m.add(&last, Transform::from_xyz(0.0, 0.0, -BAY));
        // The far end. Whoever sees it has driven the wrong way.
        for w in WAVE[4..].windows(2) {
            let (a, b) = (w[0].0.min(GLASS), w[1].0.max(REAR));
            m.quad(v(a, 0.0, -BAY), v(b, 0.0, -BAY), v(b, roof(b, 1.0), -BAY), v(a, roof(a, 1.0), -BAY), CREAM);
        }
    }
    things(&mut m, i);
    along(&m, s)
}

/// It stands at the kerb and holds the roof with four arms.
fn column(m: &mut Shape) {
    m.lathe(v(POST, STEP, 0.0), &[(0.95, 0.0), (0.95, 0.7), (0.62, 0.95), (0.46, 5.2), (0.55, 5.7), (0.0, 5.9)], 12, |i| if i < 2 { YELLOW } else { WHITE });
    for (x, z) in [(-16.6, 4.4), (-16.6, -4.4), (-29.0, 3.6), (-29.0, -3.6)] {
        let t = 1.0 - (z as f32).abs() / BAY;
        m.rod(v(POST, 5.4, 0.0), v(x, roof(x, t) - 0.02, z), 0.27, 8, WHITE);
    }
}

/// The front of glass with everybody behind it who is late, as shadows on the light.
fn front(m: &mut Shape, i: usize) {
    const PANES: usize = 10;
    let wide = BAY / PANES as f32;
    let warm = [0xFFD88E, 0xFFDF9E, 0xFBCF82];
    let shade = 0xD9A052;
    let door = |k: usize| k == 4 || k == 5;
    for k in 0..PANES {
        let z = (-(k as f32) * wide, -(k as f32 + 1.0) * wide);
        let r = rand((i * 17 + k) as i32, 5);
        let color = warm[(r * 2.99) as usize];
        m.glowing();
        wall(m, -1.0, GLASS, z, (STEP, 3.9), color);
        wall(m, -1.0, GLASS, z, (4.6, 7.4), fade(color, 0xFFF1CC, 0.45));
        let up = |z: f32| roof(GLASS, -z / BAY);
        m.quad(v(GLASS, 7.4, z.0), v(GLASS, 7.4, z.1), v(GLASS, up(z.1), z.1), v(GLASS, up(z.0), z.0), fade(color, 0xF0A860, 0.35));
        // Who is in there.
        let mut inside = Shape::new();
        inside.glowing();
        if !door(k) {
            shadow(&mut inside, (rand((i * 31 + k) as i32, 8) * 7.99) as usize, shade);
        }
        m.add(&inside, Transform::from_xyz(GLASS + 0.03, STEP, (z.0 + z.1) / 2.0).with_rotation(on_wall(-1.0)));
        m.lit();
        m.cube(v(GLASS + 0.1, 5.4, z.0), v(0.26, 10.4, 0.2), NIGHT);
    }
    m.cube(v(GLASS + 0.12, 4.25, -BAY / 2.0), v(0.5, 0.7, BAY), BLUE).cube(v(GLASS + 0.1, 7.4, -BAY / 2.0), v(0.22, 0.18, BAY), NIGHT);
    m.cube(v(GLASS + 0.1, STEP + 0.2, -BAY / 2.0), v(0.26, 0.4, BAY), NIGHT);
    // A porch, whose number one can read from the car.
    let z = -BAY / 2.0;
    m.cube(v(GLASS + 1.3, 4.2, z), v(2.8, 0.45, 7.0), YELLOW);
    for off in [-3.3, 3.3] {
        m.cube(v(GLASS + 2.4, 2.1, z + off), v(0.3, 4.0, 0.3), YELLOW);
    }
    m.cube(v(GLASS + 0.2, 1.9, z), v(0.2, 3.6, 0.16), NIGHT);
    let mut number = Shape::new();
    board(&mut number, Vec3::ZERO, (2.2, 2.2), Corner::Round(0.25), (0.3, 0.12), DARK, YELLOW);
    write(&mut number, Face::Road, &format!("{}", i + 1), v(0.0, 0.0, 0.05), 2.1, 1.8, DARK);
    m.add(&number, Transform::from_xyz(GLASS + 1.7, 5.7, z + 3.0));
}

/// Something behind the glass, no wider than a pane, from its foot at 0.
fn shadow(m: &mut Shape, what: usize, color: Rgb) {
    let person = |m: &mut Shape, x: f32, high: f32| {
        disk(m, v(x, high - 0.16, 0.0), 0.16, color);
        sheet(m, v(x, high * 0.60, 0.0), (0.52, high * 0.48), Corner::Round(0.18), color);
        sheet(m, v(x, high * 0.2, 0.0), (0.36, high * 0.42), Corner::Cut(0.04), color);
    };
    match what {
        0 => {
            person(m, -0.7, 1.75);
            person(m, 0.1, 1.6);
            sheet(m, v(0.8, 0.45, 0.0), (0.55, 0.85), Corner::Round(0.1), color);
        }
        // Behind a counter, and before it, for an hour already.
        1 => {
            sheet(m, v(0.3, 0.6, 0.0), (1.9, 1.2), Corner::Cut(0.08), color);
            person(m, 0.6, 1.85);
            person(m, -1.05, 1.7);
        }
        2 => {
            // A plant that is doing well.
            sheet(m, v(0.0, 0.35, 0.0), (0.7, 0.7), Corner::Cut(0.12), color);
            for k in 0..5 {
                let a = 0.5 + k as f32 * 0.53;
                let (tip, side) = (v(a.cos() * 1.2, 0.7 + a.sin() * 1.5, 0.0), v(a.sin(), -a.cos(), 0.0) * 0.2);
                m.tri(v(0.0, 0.6, 0.0) + side, tip, v(0.0, 0.6, 0.0) - side, color);
            }
        }
        3 => {
            person(m, 0.0, 1.8);
            sheet(m, v(0.62, 0.42, 0.0), (0.5, 0.8), Corner::Round(0.1), color);
            sheet(m, v(-0.66, 0.36, 0.0), (0.5, 0.7), Corner::Round(0.1), color);
        }
        4 => {
            // The row of seats, all of them taken by one man.
            sheet(m, v(0.0, 0.5, 0.0), (2.5, 0.22), Corner::Cut(0.05), color);
            sheet(m, v(0.1, 0.78, 0.0), (1.6, 0.36), Corner::Round(0.16), color);
            disk(m, v(-1.0, 0.85, 0.0), 0.17, color);
            for x in [-1.0, 1.0] {
                sheet(m, v(x, 0.25, 0.0), (0.12, 0.5), Corner::Cut(0.02), color);
            }
        }
        _ => {}
    }
}

/// What the signs under the roof say. One hangs in every other bay.
const DESKS: [(Icon, &str, &str); 8] = [
    (Icon::Ticket, "CHECK IN", "YOUR CLUBS FLY SEPARATELY"),
    (Icon::Ball, "LOST BALLS", "THIRD QUEUE ON THE LEFT"),
    (Icon::Eye, "PASSPORTS", "AND SCORECARDS, PLEASE"),
    (Icon::Coin, "EXCESS BAGGAGE", "AND EXCESS SLICE"),
    (Icon::Cup, "LAST COFFEE", "BEFORE THE NEXT ONE"),
    (Icon::Bed, "GATE 19", "THEY ARE STILL WAITING"),
    (Icon::Umbrella, "WEATHER DESK", "IT IS NOT THE WIND"),
    (Icon::Bell, "COMPLAINTS", "BACK IN FIVE STROKES"),
];

/// What stands at the kerb and hangs over it.
fn things(m: &mut Shape, i: usize) {
    let r = |k: i32| rand(i as i32 * 7 + 3, k);
    if i.is_multiple_of(2) && i != 8 {
        let (what, big, small) = DESKS[i / 2 % DESKS.len()];
        m.add(&props::sign((7.6, 1.9), what, big, small), Transform::from_xyz(-20.0, 7.9, -6.0));
        for x in [-22.6, -17.4] {
            m.rod(v(x, 8.8, -6.2), v(x, roof(x, 0.2), -6.2), 0.07, 4, DARK);
        }
    }
    for k in 0..5 {
        m.lathe(v(CURB - 0.9, STEP, -3.0 - k as f32 * 6.0), &[(0.17, 0.0), (0.17, 0.85), (0.1, 0.98), (0.0, 1.0)], 8, |i| if i == 0 { DARK } else { YELLOW });
    }
    // Trolleys, all in one row and none of them free.
    if i % 3 == 1 {
        for k in 0..7 {
            m.add(&cases::trolley(0), Transform::from_xyz(-21.0, STEP, -14.0 - k as f32 * 0.42));
        }
    }
    for k in 0..2 {
        let (x, z) = (-20.6 - 3.0 * r(k * 3 + 1), -4.0 - 11.0 * k as f32 - 6.0 * r(k * 3 + 2));
        if (i + k as usize) % 3 != 1 {
            m.add(&cases::trolley(1 + (r(k * 3 + 4) * 2.99) as usize), Transform::from_xyz(x, STEP, z).with_rotation(Quat::from_rotation_y(TAU * r(k + 20))));
        } else {
            for n in 0..3 {
                m.add(&cases::bag((r(n + 30) * 5.99) as usize), Transform::from_xyz(x + n as f32 * 0.8, STEP, z + r(n + 40) * 0.8).with_rotation(Quat::from_rotation_y(TAU * r(n + 50))));
            }
        }
    }
    // Green in a tub, between every second pair of columns.
    if i % 2 == 1 {
        for z in [-7.5, -22.5] {
            m.cube(v(-26.4, STEP + 0.4, z), v(1.5, 0.8, 4.4), CREAM).cube(v(-26.4, STEP + 0.82, z), v(1.7, 0.1, 4.6), YELLOW);
            m.surface(Surface::Leaves);
            for k in 0..3 {
                m.blob(v(-26.4, STEP + 1.25, z - 1.4 + k as f32 * 1.4), v(0.75, 0.75, 0.85), 0.2, i as i32 * 3 + k, [0x3F8A58, 0x4B9A60][k as usize % 2]);
            }
            m.lit();
        }
    }
}

/// Those that stop for only a minute, in the lane at the kerb.
fn cars() -> Shape {
    let mut m = Shape::new();
    for (k, s) in [-172.0, -118.0, -96.0, -64.0, -20.0, 12.0, 28.0, 96.0, 118.0, 168.0, 205.0, 238.0, 290.0].into_iter().enumerate() {
        m.add(&parked(k), there(-16.3, 0.01, s));
    }
    m
}

/// A car that nobody drives. Those of the traffic have twenty times as many faces, and there are hundreds here.
fn parked(k: usize) -> Shape {
    let colors = [0x3E7CB1, YELLOW, 0x5E8F6A, 0xE8DFC8, 0x8A6FA8, 0xD98B4A, 0x4C5A78];
    if k % 4 == 1 { taxi() } else { car(colors[k % 7], k % 4) }
}

/// The same for deep in a car park, where one sees only half of it over the edge of the deck.
fn hidden(k: usize) -> Shape {
    let mut m = Shape::new();
    let paint = [0x3E7CB1, YELLOW, 0x5E8F6A, 0xE8DFC8, 0x8A6FA8, 0xD98B4A, 0x4C5A78][k % 7];
    let (belt, high, back) = if k % 4 == 3 { (1.12, 1.95, 2.4) } else { (0.88, 1.43, 1.5) };
    m.block((0.32, belt), (0.82, -2.1, 2.15), (0.8, -2.02, 2.1), paint);
    m.block((belt, high - 0.07), (0.75, -0.95, back), (0.65, -0.35, back - 0.4), 0x26304A);
    m.block((high - 0.07, high), (0.66, -0.4, back - 0.36), (0.6, -0.3, back - 0.46), paint);
    for z in [-1.32, 1.36] {
        m.cube(v(0.0, 0.33, z), v(1.72, 0.62, 0.62), DARK);
    }
    m
}

/// Saloon, estate or van, looking along -z.
fn car(paint: Rgb, kind: usize) -> Shape {
    let mut m = Shape::new();
    let glass = 0x26304A;
    let (tail, high) = if kind == 3 { (2.5, 1.95) } else { (2.12, 1.43) };
    let shade = fade(paint, DARK, 0.35);
    // Its side, which is the same all the way across.
    let mut body = Shape::new();
    let belt = if kind == 3 { 1.12 } else { 0.88 };
    props::prism(&mut body, &[(-2.0, 0.56), (-1.9, 0.34), (tail - 0.15, 0.34), (tail, 0.52), (tail, belt - 0.06), (tail - 0.12, belt), (-0.9, belt), (-2.0, belt - 0.14), (-2.12, 0.66)], (-0.82, 0.82), paint);
    m.add(&body, Transform::from_rotation(Quat::from_rotation_y(-FRAC_PI_2)));
    let (front, back, slope) = match kind { 3 => (-1.75, tail - 0.08, 0.45), 2 => (-0.92, 1.98, 0.62), _ => (-0.92, 1.45, 0.62) };
    let rear = match kind { 3 => 0.1, 2 => 0.25, _ => 0.55 };
    m.block((belt, high - 0.05), (0.75, front, back), (0.64, front + slope, back - rear), glass);
    m.block((high - 0.07, high), (0.665, front + slope - 0.04, back - rear + 0.04), (0.60, front + slope + 0.05, back - rear - 0.05), paint);
    // The posts between its windows.
    for (low, up) in [(front + 0.02, front + slope), (0.38, 0.38), (back - 0.12, back - rear - 0.04)] {
        for side in [-1.0f32, 1.0] {
            let p = |x: f32, y: f32, z: f32| v(side * x, y, z);
            let [a, b, c, d] = [p(0.765, belt, low + 0.05), p(0.765, belt, low - 0.05), p(0.655, high - 0.05, up - 0.05), p(0.655, high - 0.05, up + 0.05)];
            if side > 0.0 { m.quad(a, b, c, d, paint) } else { m.quad(b, a, d, c, paint) };
        }
    }
    m.cube(v(0.0, 0.42, -2.08), v(1.6, 0.16, 0.16), shade).cube(v(0.0, 0.42, tail), v(1.6, 0.16, 0.14), shade);
    m.cube(v(0.0, 0.64, tail + 0.02), v(0.5, 0.14, 0.04), CREAM);
    for x in [-0.6, 0.6] {
        m.cube(v(x, 0.66, tail + 0.01), v(0.34, 0.14, 0.05), 0xB24A34).cube(v(x, 0.62, -2.09), v(0.34, 0.14, 0.08), WHITE);
        m.cube(v(x * 1.42, belt + 0.06, front + 0.28), v(0.14, 0.13, 0.16), paint);
    }
    for (x, z) in [(-0.76, -1.32), (0.76, -1.32), (-0.76, 1.36), (0.76, 1.36)] {
        m.wheel(v(x, 0.33, z), 0.33, 0.2, STEEL);
    }
    m
}

fn taxi() -> Shape {
    let mut m = car(YELLOW, 0);
    for side in [-1.0f32, 1.0] {
        for i in 0..9 {
            m.cube(v(side * 0.825, 0.66 + 0.09 * (i % 2) as f32, -1.0 + i as f32 * 0.25), v(0.02, 0.09, 0.25), DARK);
        }
    }
    m.cube(v(0.0, 1.46, 0.3), v(0.7, 0.08, 0.3), DARK);
    m.glowing().cube(v(0.0, 1.59, 0.3), v(0.62, 0.2, 0.22), LAMP).lit();
    m
}

// ------------------------------------------------------------------ Signs

/// Two posts beside the road and a beam over it, whose signs hang this high.
const HANGS: f32 = 8.4;

/// What the camera has to stay under: the bar, and the signs of both gantries.
pub const HANGING: [super::Hangs; 4] = [
    ((-60.5, -59.6), (1.6, 12.8), 5.7),
    ((-60.5, -59.6), (-14.1, -0.3), 6.7),
    ((-60.5, -59.6), (0.3, 14.1), 6.7),
    ((374.5, 375.4), (-8.6, 8.6), 6.6),
];

fn gantry(signs: &[(f32, Shape)]) -> Shape {
    let mut m = Shape::new();
    let half = 14.7;
    for side in [-1.0f32, 1.0] {
        m.cube(v(side * half, 5.1, -0.8), v(0.5, 10.2, 0.5), STEEL).cube(v(side * half, 0.6, -0.8), v(1.2, 1.2, 1.2), YELLOW);
    }
    for y in [HANGS + 0.5, HANGS + 1.7] {
        m.cube(v(0.0, y, -0.8), v(half * 2.0 + 0.5, 0.26, 0.26), STEEL);
    }
    for i in 0..14 {
        let x = (i as f32 / 14.0 - 0.5) * 2.0 * half;
        let (a, b) = if i % 2 == 0 { (0.5, 1.7) } else { (1.7, 0.5) };
        m.rod(v(x, HANGS + a, -0.8), v(x + half / 7.0, HANGS + b, -0.8), 0.08, 4, STEEL);
    }
    for (x, sign) in signs {
        m.add(sign, Transform::from_xyz(*x, HANGS, 0.0));
        for off in [-3.0, 3.0] {
            m.cube(v(x + off, HANGS + 0.4, -0.55), v(0.2, 2.4, 0.4), DARK);
        }
    }
    m
}

/// The bar that hangs in front of every car park, right below a sign on two short chains. This one is no use to anybody
/// either.
fn highest() -> Shape {
    let mut m = Shape::new();
    for x in [-4.6, 4.6] {
        m.rod(v(x, 0.1, -0.2), v(x, -0.4, -0.2), 0.06, 4, DARK);
    }
    m.cube(v(0.0, -0.72, -0.2), v(11.0, 0.92, 0.3), YELLOW);
    for side in [-1.0f32, 1.0] {
        hazard(&mut m, v(side * 4.95, -0.72, -0.04), (0.9, 0.92), (DARK, YELLOW));
    }
    write(&mut m, Face::Road, "MAX HEIGHT: PAR", v(0.0, -0.72, -0.03), 1.5, 8.4, DARK);
    m
}

fn signs() -> Shape {
    let mut m = Shape::new();
    m.add(&gantry(&[(-7.2, props::sign((13.6, 3.0), Icon::Plane, "DEPARTURES", "ARRIVALS ARE UP TO YOU")), (7.2, props::sign((13.6, 3.0), Icon::Flag, "GATES 1 TO 18", "THE LAST ONE IS GREEN"))]), there(0.0, 0.0, -60.0));
    m.add(&highest(), there(7.2, HANGS - 1.5, -60.0));
    m.add(&gantry(&[(0.0, props::sign(SIGN, Icon::Ticket, "UNATTENDED LUGGAGE", "IT ATTENDS TO YOU"))]), there(0.0, 0.0, 375.0));
    m.add(&props::standing((15.0, 3.2), 2.6, Icon::Car, "KISS AND DRIVE", "PLEASE FINISH ONE FIRST"), turned(24.5, 0.0, 250.0, -0.35));
    on_road(&mut m, "DROP OFF", -92.0, (2.6, 2.6), LINE);
    on_road(&mut m, "ONLY", -84.0, (2.6, 2.6), LINE);
    on_road(&mut m, "DO NOT", 60.0, (2.6, 2.6), LINE);
    on_road(&mut m, "HOOK", 68.0, (2.6, 2.6), LINE);
    on_road(&mut m, "BAGS", 418.0, (2.8, 2.6), YELLOW);
    let p = |x: f32, s: f32| at(ROAD, x, PAINT, s);
    m.quad(p(-0.8, 428.0), p(0.8, 428.0), p(0.8, 435.0), p(-0.8, 435.0), YELLOW).tri(p(-2.1, 435.0), p(2.1, 435.0), p(0.0, 440.0), YELLOW);
    // The board. Its rows are one by one in `row`, and turn.
    let mut it = Shape::new();
    let (w, h) = (BOARD.0, BOARD.1);
    it.cube(v(0.0, 0.0, -0.8), v(w, h - 0.1, 0.3), DARK);
    for (x, y, wide, high) in [(0.0, h / 2.0, w + 0.5, 0.4), (0.0, -h / 2.0, w + 0.5, 0.4), (-w / 2.0, 0.0, 0.5, h), (w / 2.0, 0.0, 0.5, h)] {
        it.cube(v(x, y, -0.35), v(wide, high, 1.4), YELLOW);
    }
    it.cube(v(0.0, h / 2.0 - 0.92, -0.3), v(w - 0.4, 1.4, 0.8), BLUE);
    icon(&mut it, Icon::Plane, v(-w / 2.0 + 1.25, h / 2.0 - 0.92, 0.14), 1.2, (WHITE, BLUE));
    it.glowing();
    write(&mut it, Face::Road, "DEPARTURES", v(-1.0, h / 2.0 - 0.92, 0.14), 1.5, 6.2, WHITE);
    write(&mut it, Face::Road, "ALL TIMES ARE PAR", v(3.9, h / 2.0 - 0.92, 0.14), 0.62, 3.2, YELLOW);
    m.add(&it, board_at(0.0));
    for x in [-4.0, 4.0] {
        m.add(Shape::new().cube(v(x, h / 2.0 + 0.9, -0.5), v(0.3, 1.5, 0.3), DARK), board_at(0.0));
    }
    m
}

/// How wide and high the board of departures is, and how high a row of it.
const BOARD: (f32, f32) = (11.4, 7.0);
const ROW: f32 = 1.02;

fn board_at(y: f32) -> Transform {
    turned(-20.6, 7.6 + y, 52.0, 0.10)
}

/// Where to, from which gate, and what has become of it, before and after it turns.
const ROWS: [(&str, &str, [&str; 2]); 5] = [
    ("LOST BALL", "9", ["LAST SEEN IN ROUGH", "STILL IN ROUGH"]),
    ("BUNKER", "4", ["DIGGING", "STILL DIGGING"]),
    ("MULLIGAN", "2", ["DEPARTING AGAIN", "AND AGAIN"]),
    ("WATER HAZARD", "7", ["DIVERTED", "SPLASHED DOWN"]),
    ("THE GREEN", "18", ["ON TIME, UNLIKE YOU", "LAST CALL FOR YOU"]),
];

/// One row, with its two sides.
fn row(k: usize) -> Shape {
    let mut m = Shape::new();
    let (name, gate, says) = ROWS[k];
    let w = BOARD.0 - 0.7;
    m.cube(Vec3::ZERO, v(w, ROW - 0.12, 0.1), if k % 2 == 0 { 0x323A54 } else { 0x2B3249 });
    for (n, what) in says.into_iter().enumerate() {
        let mut side = Shape::new();
        side.glowing();
        let mut left = |text: &str, x: f32, most: f32, color: Rgb| {
            let mut it = Shape::new();
            it.glowing();
            let wide = write(&mut it, Face::Road, text, Vec3::ZERO, 0.92, most, color);
            side.add(&it, Transform::from_xyz(x + wide / 2.0, 0.0, 0.065));
        };
        left(name, -w / 2.0 + 0.2, 4.0, CREAM);
        left(gate, -0.95, 0.8, WHITE);
        left(what, 0.15, 5.0, if k == 4 { 0xA8E8C0 } else { YELLOW });
        m.add(&side, Transform::from_rotation(Quat::from_rotation_x(n as f32 * PI)));
    }
    m
}

/// Every four seconds the next one turns over, from the top to the bottom.
fn turns<const K: usize>(_: usize, beat: &Beat) -> Transform {
    let time = beat.tick as f32 / 240.0 + beat.part / 240.0;
    let round = ROWS.len() as f32 * 4.0;
    let mine = time - K as f32 * 4.0;
    let (done, now) = ((mine / round).floor(), mine.rem_euclid(round));
    let part = (now / 0.7).min(1.0);
    let half = (done.rem_euclid(2.0) + part * part * (3.0 - 2.0 * part)) * PI;
    let y = BOARD.1 / 2.0 - 1.65 - (K as f32 + 0.5) * ROW;
    board_at(y) * Transform::from_xyz(0.0, 0.0, -0.08).with_rotation(Quat::from_rotation_x(-half))
}

// ---------------------------------------------------------------- Parking

const PARK: (f32, f32, f32) = (17.6, 58.0, -115.0);
const PART: f32 = 45.0;
const DECKS_LONG: usize = 5;
const STOREY: f32 = 3.5;

/// Long-stay parking: four decks full of cars whose owners are still on the course.
fn parking(i: usize) -> Shape {
    let mut m = Shape::new();
    let (x0, x1, first) = PARK;
    let (deep, mid) = (x1 - x0, -PART / 2.0);
    let bands = [MINT, YELLOW, 0x5B8FD0, ORANGE];
    for level in 0..5 {
        let y = level as f32 * STOREY;
        if level > 0 {
            m.cube(v((x0 + x1) / 2.0 + 0.05, y - 0.2, mid), v(deep - 0.1, 0.4, PART), CONCRETE);
            m.indoors().quad(v(x0, y - 0.41, 0.0), v(x0, y - 0.41, -PART), v(x0 + 13.0, y - 0.41, -PART), v(x0 + 13.0, y - 0.41, 0.0), 0x6C7793).lit();
            // The edge, in the color by which one is supposed to remember it.
            m.cube(v(x0 - 0.1, y - 0.1, mid), v(0.4, 0.8, PART), CREAM);
            m.cube(v(x0 - 0.32, y - 0.1, mid), v(0.1, 0.42, PART), bands[level - 1]);
            m.rod(v(x0, y + 0.9, 0.0), v(x0, y + 0.9, -PART), 0.07, 5, CREAM);
        }
        if level == 4 {
            continue;
        }
        // It ends not far behind the cars, where nobody can see it.
        m.indoors();
        wall(&mut m, 1.0, x0 + 13.0, (0.0, -PART), (y, y + STOREY), 0x55689A);
        m.lit();
        for k in 0..5 {
            let z = -(k as f32 + 0.5) * PART / 5.0;
            m.cube(v(x0 + 4.2, y + STOREY - 0.5, z), v(0.5, 0.16, 5.6), DARK);
            m.glowing().cube(v(x0 + 4.2, y + STOREY - 0.62, z), v(0.36, 0.1, 5.4), 0xFFE9B8).lit();
            m.cube(v(x0 + 0.5, y + STOREY / 2.0 - 0.21, -(k as f32) * PART / 5.0 - 0.4), v(0.7, STOREY - 0.42, 0.7), CREAM);
        }
        for k in 0..12 {
            let n = i * 60 + level * 13 + k;
            if rand(n as i32, 71) < 0.24 || level == 0 {
                continue;
            }
            let mut car = hidden([0, 2, 4, 6, 8, 3, 10, 12][(rand(n as i32, 72) * 7.99) as usize]);
            let nose = if rand(n as i32, 73) > 0.4 { FRAC_PI_2 } else { -FRAC_PI_2 };
            m.add(car.brighten(), Transform::from_xyz(x0 + 2.8, y, -(k as f32 + 0.75) * PART / 12.5 - 0.4).with_rotation(Quat::from_rotation_y(nose)));
        }
    }
    let (y, r) = (4.0 * STOREY, |k: i32| rand(i as i32 + 90, k));
    for k in 0..6 {
        if r(k) > 0.35 {
            let car = parked((r(k + 9) * 12.0) as usize);
            m.add(&car, Transform::from_xyz(x0 + 4.0, y, -3.0 - k as f32 * 7.2).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
        }
    }
    m.column(v(x0 + 9.0, y, -20.0), 5.0, (0.16, 0.12), 6, STEEL).cube(v(x0 + 9.0, y + 5.0, -20.0), v(3.0, 0.2, 0.5), DARK);
    m.glowing().cube(v(x0 + 9.0, y + 4.86, -20.0), v(2.6, 0.12, 0.4), LAMP).lit();
    if i == 1 || i == 3 {
        let (big, small) = [("LONG STAY", "LEVEL 4 HAS BEEN HERE SINCE MAY"), ("LONGER STAY", "NOBODY REMEMBERS THE LEVEL")][i / 2];
        m.add(&props::standing((13.0, 3.4), 1.8, Icon::Car, big, small), Transform::from_xyz(x0 + 7.4, y, -5.0));
    }
    // The wall at both ends.
    if i == 0 || i + 1 == DECKS_LONG {
        for side in [0.0, -PART] {
            if (side == 0.0) == (i == 0) {
                m.cube(v((x0 + x1) / 2.0 + 1.0, 2.0 * STOREY + 0.1, side), v(deep - 1.8, 4.0 * STOREY + 0.2, 0.6), 0xD9D5CC);
                if i == 0 {
                    mural(&mut m);
                }
            }
        }
    }
    along(&m, first + i as f32 * PART)
}

/// What is painted on its end, for everybody who waits at the start: the colors of the decks go on, and what it all is.
fn mural(m: &mut Shape) {
    let (x0, x1, _) = PARK;
    let (from, to) = (x0 + 2.0, x1 - 0.5);
    // Each band is a ledge, so that it gets a line and a shadow.
    for (level, color) in [MINT, YELLOW, 0x5B8FD0, ORANGE].into_iter().enumerate() {
        let y = (level as f32 + 1.0) * STOREY - 0.5;
        m.cube(v((from + to) / 2.0 + 0.2, y, 0.42), v(to - from, 1.0, 0.24), color);
    }
    // The drum hides the right half, so all of it is on the left.
    let x = 28.6;
    let mut it = Shape::new();
    board(&mut it, v(0.0, 0.0, 0.0), (13.0, 9.6), Corner::Round(0.7), (0.5, 0.3), CREAM, BLUE);
    // A P whose bowl is a ball.
    let (leg, r) = (v(-2.1, 0.0, 0.05), 2.35);
    sheet(&mut it, leg, (1.6, 7.8), Corner::Round(0.2), YELLOW);
    disk(&mut it, v(0.35, 1.5, 0.09), r + 0.45, YELLOW);
    disk(&mut it, v(0.35, 1.5, 0.13), r - 0.35, WHITE);
    for (dx, dy) in [(0.0, 0.0), (0.85, 0.35), (-0.85, 0.3), (0.45, -0.85), (-0.5, -0.8), (0.1, 1.05)] {
        disk(&mut it, v(0.35 + dx, 1.5 + dy, 0.17), 0.24, 0xB9C3DC);
    }
    crate::signs::arrow(&mut it, v(4.2, 0.6, 0.06), 3.0, FRAC_PI_2, WHITE);
    m.add(&it, Transform::from_xyz(x, 9.0, 0.95));
    m.add(&props::sign((13.0, 2.6), Icon::Bed, "SHORT STAY", "LONGER THAN YOU THINK"), Transform::from_xyz(x, 2.75, 0.95));
    // Behind these are the stairs that nobody takes.
    m.cube(v(38.4, 1.2, 0.42), v(1.9, 2.4, 0.3), DARK).cube(v(38.4, 1.15, 0.5), v(1.5, 2.2, 0.24), ORANGE).cube(v(38.4, 2.75, 0.9), v(2.6, 0.22, 1.3), YELLOW);
    for k in 0..3 {
        let y = 5.0 + k as f32 * STOREY;
        m.cube(v(38.4, y, 0.42), v(1.6, 2.0, 0.3), DARK).glowing().cube(v(38.4, y, 0.5), v(1.2, 1.6, 0.24), 0xFFD98C).lit();
    }
}

/// The way up, round and round, which is where people first feel at home.
fn drum() -> Shape {
    let mut m = Shape::new();
    let (r, inner, high) = (11.0, 6.0, 4.0 * STOREY);
    let steps = 112;
    let p = |k: usize, r: f32, up: f32| {
        let t = k as f32 / steps as f32;
        let a = t * 4.0 * TAU + 0.6;
        v(a.cos() * r, t * high + up, -a.sin() * r)
    };
    for k in 0..steps {
        let q = |r: f32, a: f32, b: f32| [p(k, r, a), p(k + 1, r, a), p(k + 1, r, b), p(k, r, b)];
        let [a, b, c, d] = q(r, -0.45, 1.0);
        m.quad(a, b, c, d, CREAM);
        let [a, b, c, d] = q(r + 0.06, -0.1, 0.32);
        m.quad(a, b, c, d, [MINT, YELLOW, 0x5B8FD0, ORANGE][k / 28]);
        let [a, b, c, d] = q(r - 0.35, 0.0, 1.0);
        m.quad(b, a, d, c, 0xD9D5CC);
        m.quad(p(k, r, 1.0), p(k + 1, r, 1.0), p(k + 1, r - 0.35, 1.0), p(k, r - 0.35, 1.0), CREAM);
        // The road itself, and its underside in the light of the turn below.
        m.quad(p(k, inner, 0.0), p(k, r, 0.0), p(k + 1, r, 0.0), p(k + 1, inner, 0.0), 0x6A7389);
        m.indoors().quad(p(k, r, -0.45), p(k, inner, -0.45), p(k + 1, inner, -0.45), p(k + 1, r, -0.45), CONCRETE).lit();
    }
    m.column(Vec3::ZERO, high + 6.4, (inner, inner), 20, BLUE).column(v(0.0, high + 6.4, 0.0), 0.5, (inner + 0.4, inner + 0.4), 20, YELLOW);
    for k in 0..14 {
        let a = k as f32 / 14.0 * TAU;
        let lamp = v(a.cos() * (inner + 0.05), 2.2 + k as f32 / 14.0 * STOREY, -a.sin() * (inner + 0.05));
        for level in 0..4 {
            m.glowing().cube(lamp + Vec3::Y * level as f32 * STOREY, v(0.5, 0.3, 0.5), LAMP).lit();
        }
    }
    let mut sign = Shape::new();
    disk(&mut sign, Vec3::ZERO, 2.7, WHITE);
    disk(&mut sign, v(0.0, 0.0, 0.03), 2.4, YELLOW);
    write(&mut sign, Face::Road, "P", v(0.0, 0.0, 0.06), 4.4, 3.4, DARK);
    m.add(&sign, Transform::from_rotation(Quat::from_rotation_y(-0.35)) * Transform::from_xyz(0.0, high + 3.4, inner + 0.12));
    let mut all = Shape::new();
    all.add(&m, there(47.5, 0.0, -127.5));
    all
}

// ----------------------------------------------------- Inside of the bend

/// Eleven taxis, and room for whoever thinks that five drivers are enough.
fn rank() -> Shape {
    let mut m = Shape::new();
    let mut low = Shape::new();
    low.floor((13.82, 18.6), (-104.0, 0.0), 0.0, 0x545D74);
    low.floor((18.6, 19.0), (-104.0, 0.0), 0.14, YELLOW);
    wall(&mut low, 1.0, 18.6, (0.0, -104.0), (0.0, 0.14), 0xD9A21E);
    low.as_ground();
    m.add(&along(&low, 246.0), Transform::IDENTITY);
    for k in 0..11 {
        m.add(&taxi(), there(16.4, 0.01, 262.0 + k as f32 * 7.4));
    }
    m.add(&props::standing((8.6, 2.2), 2.4, Icon::Car, "TAXI", "HE KNOWS A SHORTCUT"), turned(23.2, 0.0, 322.0, -0.1));
    m
}

fn tree(m: &mut Shape, at: Vec3, size: f32, seed: i32) {
    m.column(at, 2.2 * size, (0.22 * size, 0.16 * size), 7, 0x7A5A44);
    m.surface(Surface::Leaves);
    let r = |k: i32| rand(seed, k) - 0.5;
    m.blob(at + v(0.0, 3.4 * size, 0.0), v(1.7, 1.6, 1.7) * size, 0.22, seed, 0x3F8A58);
    m.blob(at + v(0.9 + r(1), 2.9, 0.6 * r(2)) * size, v(1.1, 1.0, 1.1) * size, 0.2, seed + 1, 0x4B9A60);
    m.blob(at + v(-0.8 + r(3), 4.2, 0.8 * r(4)) * size, v(1.0, 0.9, 1.0) * size, 0.2, seed + 2, 0x4B9A60);
    m.lit();
}

/// Lawn with trees, and lamps along the road.
fn island() -> Shape {
    let mut m = Shape::new();
    for (from, to, inner, outer) in [(128.0f32, 338.0f32, 20.5f32, 44.0f32), (346.0, 432.0, 17.5, 31.0)] {
        let mut low = Shape::new();
        let long = to - from;
        low.floor((inner, outer), (-long, 0.0), 0.16, 0x5F8F6A);
        for x in [inner, outer] {
            let (a, b) = if x == inner { (x - 0.45, x) } else { (x, x + 0.45) };
            low.floor((a, b), (-long, 0.0), 0.2, CREAM);
            wall(&mut low, if x == inner { 1.0 } else { -1.0 }, if x == inner { a } else { b }, (0.0, -long), (-0.02, 0.2), 0xD9CDB4);
        }
        low.quad(v(inner - 0.45, -0.02, 0.0), v(outer + 0.45, -0.02, 0.0), v(outer + 0.45, 0.18, 0.0), v(inner - 0.45, 0.18, 0.0), 0xD9CDB4);
        low.as_ground();
        m.add(&along(&low, if from < 200.0 { from } else { 346.0 }), Transform::IDENTITY);
        let count = (long / 11.0) as i32;
        for k in 0..count {
            let r = |n: i32| rand(k + from as i32, n);
            let s = from + 5.0 + k as f32 * 11.0;
            // Nothing in front of the old plane, the signs, or the taxis.
            let x = inner + 2.0 + r(1) * (outer - inner - 4.0);
            if (196.0..256.0).contains(&s) && x < 38.0 || (300.0..326.0).contains(&s) && x < 30.0 {
                continue;
            }
            let p = at(ROAD, x, 0.1, s);
            tree(&mut m, p, 1.0 + 0.7 * r(2), k * 5 + from as i32);
        }
    }
    for k in 0..16 {
        let s = -190.0 + k as f32 * 40.0;
        // The deck of the garage has its own.
        if (-150.0..120.0).contains(&s) || s == 210.0 {
            continue;
        }
        let mut lamp = Shape::new();
        lamp.column(Vec3::ZERO, 8.4, (0.16, 0.1), 7, STEEL).cube(v(0.0, 0.4, 0.0), v(0.7, 0.8, 0.7), YELLOW);
        lamp.rod(v(0.0, 8.3, 0.0), v(-1.6, 9.2, 0.0), 0.09, 6, STEEL).cube(v(-2.2, 9.25, 0.0), v(1.7, 0.2, 0.6), DARK);
        lamp.glowing().cube(v(-2.2, 9.1, 0.0), v(1.4, 0.12, 0.46), LAMP);
        m.add(&lamp, there(19.6, 0.0, s));
    }
    m
}

/// What the airport began with, on a pole and in a climb that has lasted for sixty years.
const OLD: (f32, f32, f32) = (29.0, 8.6, 214.0);

fn old_at() -> Transform {
    turned(OLD.0, OLD.1, OLD.2, 0.5) * Transform::from_rotation(Quat::from_rotation_x(0.32) * Quat::from_rotation_z(0.3)).with_scale(Vec3::splat(1.45))
}

fn monument() -> Shape {
    let mut m = Shape::new();
    round(&mut m, v(0.0, 0.0, 4.5), &[(0.0, 0.0), (0.22, 0.1), (0.5, 2.0), (0.85, 4.5), (0.95, 6.4), (0.95, 8.2), (0.78, 8.9), (0.26, 9.2), (0.0, 9.6)], 14, |i| match i { 0..=4 => YELLOW, 5 => BLUE, _ => CREAM });
    for (y, wide, z, color) in [(-0.62, 10.4, -2.0, YELLOW), (1.75, 11.8, -2.4, YELLOW)] {
        m.cube(v(0.0, y, z), v(wide, 0.17, 1.75), color);
        for side in [-1.0f32, 1.0] {
            m.cube(v(side * (wide / 2.0 - 0.8), y, z), v(1.1, 0.2, 1.8), BLUE);
        }
    }
    for x in [-4.4f32, -1.0, 1.0, 4.4] {
        for z in [-1.5, -2.8] {
            m.rod(v(x, -0.6, z + 0.2), v(x, 1.7, z), 0.07, 5, DARK);
        }
    }
    m.cube(v(0.0, 0.25, 4.0), v(3.8, 0.12, 1.1), BLUE).cube(v(0.0, 0.95, 4.1), v(0.12, 1.5, 1.1), BLUE);
    for x in [-1.1, 1.1] {
        m.wheel(v(x, -1.75, -2.6), 0.42, 0.24, CREAM).rod(v(x, -1.75, -2.6), v(x * 0.5, -0.7, -2.4), 0.07, 5, DARK);
    }
    // Its pilot, with goggles on.
    m.sphere(v(0.0, 1.05, 0.2), Vec3::splat(0.55), (8, 12), |r, s| if (r + s) % 2 == 0 { WHITE } else { 0xE9E3D4 });
    for x in [-0.2, 0.2] {
        m.rod(v(x, 1.14, -0.2), v(x, 1.14, -0.42), 0.19, 10, DARK);
    }
    let mut all = Shape::new();
    all.add(&m, old_at());
    let foot = there(OLD.0, 0.0, OLD.2);
    let top = old_at() * v(0.0, -0.8, 0.4);
    let base = foot * v(3.0, 0.1, -1.0);
    let bend = v(base.x, top.y * 0.55, base.z);
    let mut last = base;
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        let next = base.lerp(bend, t).lerp(bend.lerp(top, t), t);
        all.rod(last, next, 0.42 - 0.02 * k as f32, 9, WHITE);
        last = next;
    }
    all.add(Shape::new().lathe(Vec3::ZERO, &[(3.4, 0.0), (3.4, 0.7), (3.0, 1.0), (0.0, 1.0)], 20, |i| if i == 1 { YELLOW } else { CREAM }), Transform::from_translation(base));
    all
}

/// Turns a little in the wind. It would like to.
fn propeller() -> Shape {
    let mut m = Shape::new();
    let p = |x: f32, y: f32, z: f32| v(x, y, z);
    for k in 0..2 {
        let mut blade = Shape::new();
        slab(&mut blade, [p(-0.10, 0.1, 0.0), p(0.10, 0.1, 0.0), p(0.17, 1.7, 0.08), p(-0.15, 1.7, 0.0)], v(0.0, 0.0, -0.08), 0x8A5A3A);
        slab(&mut blade, [p(-0.15, 1.7, 0.0), p(0.17, 1.7, 0.08), p(0.12, 2.0, 0.08), p(-0.08, 2.0, 0.0)], v(0.0, 0.0, -0.08), YELLOW);
        m.add(&blade, Transform::from_rotation(Quat::from_rotation_z(k as f32 * PI)));
    }
    m
}

/// Somewhere to stay for those who have missed it.
fn hotel() -> Shape {
    let mut m = Shape::new();
    let (wide, deep, floors) = (17.0, 62.0, 7);
    let (step, foot) = (3.2, 4.6);
    let high = foot + floors as f32 * step;
    m.cube(v(0.0, high / 2.0, 0.0), v(wide, high, deep), CREAM);
    m.cube(v(0.0, foot - 0.2, 0.0), v(wide + 1.6, 0.6, deep + 1.6), YELLOW).cube(v(0.0, high + 0.3, 0.0), v(wide + 0.8, 0.6, deep + 0.8), BLUE);
    // One of its ends looks at whoever comes, and one side at the road. The other two have a view of the fuel.
    let mut facade = |across: f32, count: usize, turn: Quat, out: f32| {
        let mut it = Shape::new();
        let room = across / count as f32;
        for f in 0..floors {
            let y = foot + (f as f32 + 0.5) * step;
            for k in 0..count {
                let x = (k as f32 + 0.5) * room - across / 2.0;
                let r = rand((f * 31 + k) as i32 + count as i32, 17);
                let on = r > 0.52;
                it.cube(v(x, y + 0.1, 0.0), v(room * 0.66, step * 0.62, 0.12), NIGHT);
                if on {
                    let color = [0xFFD98C, 0xF9C56E, 0xFFEBC0][(r * 97.0) as usize % 3];
                    it.glowing().quad(v(x - room * 0.28, y - 0.75, 0.09), v(x + room * 0.28, y - 0.75, 0.09), v(x + room * 0.28, y + 0.95, 0.09), v(x - room * 0.28, y + 0.95, 0.09), color);
                    if r > 0.8 {
                        // Half drawn, and somebody behind it practises putting.
                        it.quad(v(x - room * 0.28, y - 0.75, 0.12), v(x - room * 0.02, y - 0.75, 0.12), v(x - room * 0.08, y + 0.95, 0.12), v(x - room * 0.28, y + 0.95, 0.12), 0xD9A052);
                    }
                    it.lit();
                }
                it.cube(v(x, y - step * 0.36, 0.45), v(room * 0.8, 0.5, 0.9), if (f + k) % 2 == 0 { MINT } else { 0xE8D9B8 });
            }
        }
        it.glowing().quad(v(-across * 0.46, 0.4, 0.02), v(across * 0.46, 0.4, 0.02), v(across * 0.46, foot - 0.9, 0.02), v(-across * 0.46, foot - 0.9, 0.02), 0xFFDF9E).lit();
        for k in 0..=count {
            it.cube(v(((k as f32 / count as f32) - 0.5) * across * 0.92, foot / 2.0, 0.1), v(0.3, foot, 0.3), NIGHT);
        }
        m.add(&it, Transform::from_rotation(turn) * Transform::from_xyz(0.0, 0.0, out));
    };
    facade(wide, 4, Quat::IDENTITY, deep / 2.0);
    facade(deep, 14, Quat::from_rotation_y(-FRAC_PI_2), wide / 2.0);
    let mut words = Shape::new();
    board(&mut words, Vec3::ZERO, (19.0, 5.0), Corner::Round(0.6), (0.6, 0.18), YELLOW, DARK);
    icon(&mut words, Icon::Moon, v(-7.4, 0.0, 0.05), 3.2, (YELLOW, DARK));
    words.glowing();
    write(&mut words, Face::Script, "The Layover", v(1.7, 0.6, 0.05), 3.6, 13.4, CREAM);
    write(&mut words, Face::Road, "ROOMS BY THE HOLE", v(1.7, -1.6, 0.05), 1.1, 13.0, YELLOW);
    m.add(&words, Transform::from_xyz(0.0, high + 4.4, deep / 2.0 - 3.0));
    for x in [-6.0, 6.0] {
        m.cube(v(x, high + 2.6, deep / 2.0 - 3.8), v(0.4, 5.0, 0.4), STEEL);
    }
    let mut all = Shape::new();
    all.add(&m, there(46.0, 0.0, 388.0));
    all
}

/// How the bags get from the counters to the hall, over everybody's heads.
fn tube() -> Shape {
    let mut m = Shape::new();
    let (x, from, to) = (-34.0, 329.0, HALL.from + 6.0);
    let long = to - from;
    let (low, high, half) = (6.4, 9.8, 2.2);
    m.cube(v(x, (low + high) / 2.0, -long / 2.0), v(half * 2.0, high - low, long), CREAM);
    m.cube(v(x, high + 0.15, -long / 2.0), v(half * 2.0 + 0.5, 0.3, long), YELLOW).cube(v(x, low - 0.1, -long / 2.0), v(half * 2.0 + 0.5, 0.5, long + 0.1), BLUE);
    let bays = 14;
    for k in 0..bays {
        let z = -(k as f32 + 0.5) * long / bays as f32;
        let wide = long / bays as f32 - 1.1;
        m.glowing();
        wall(&mut m, -1.0, x + half + 0.02, (z + wide / 2.0, z - wide / 2.0), (low + 1.0, high - 0.6), if k % 3 == 1 { 0xFFE6AE } else { 0xFFD88E });
        let mut it = Shape::new();
        it.glowing();
        for n in 0..3 {
            let (at, r) = ((n as f32 - 1.0) * 2.4, rand(k * 3 + n, 60));
            sheet(&mut it, v(at + r, 0.3 + r * 0.25, 0.0), (0.9 + r * 0.7, 0.6 + r * 0.5), Corner::Round(0.12), 0xC98A42);
        }
        m.add(&it, Transform::from_xyz(x + half + 0.05, low + 1.0, z).with_rotation(on_wall(-1.0)));
        m.lit().cube(v(x + half + 0.05, (low + high) / 2.0, z - wide / 2.0 - 0.55), v(0.3, high - low - 0.1, 0.5), YELLOW);
    }
    for k in 0..6 {
        let z = -10.0 - k as f32 * 22.0;
        m.column(v(x, 0.0, z), 4.2, (0.8, 0.5), 10, WHITE).column(v(x, 0.0, z), 0.7, (1.1, 1.1), 10, YELLOW);
        for side in [-1.0f32, 1.0] {
            m.rod(v(x, 4.0, z), v(x + side * 2.0, low - 0.2, z), 0.26, 7, WHITE);
        }
    }
    let mut all = Shape::new();
    // Its beginning is where the road is still bent, so it starts inside of the terminal.
    all.add(&m, there(0.0, 0.0, HALL.from) * Transform::from_xyz(0.0, 0.0, HALL.from - from));
    // Trucks that bring what doesn't fit in it.
    for (k, s) in [352.0, 398.0].into_iter().enumerate() {
        all.add(&props::train(3 + k, 12 + k as i32), turned(-22.0 - k as f32 * 3.0, 0.0, s, 0.1));
    }
    for (x, s, k) in [(-20.0, 418.0, 0), (-24.5, 421.0, 2), (-19.5, 367.0, 1)] {
        all.add(&props::container([MINT, CREAM, ORANGE][k]), turned(x, 0.0, s, 0.3 + k as f32));
    }
    all.add(Shape::new().cube(v(0.0, 0.5, 0.0), v(3.0, 1.0, 1.0), TAR), there(-17.0, 0.0, 341.0));
    all
}

// ----------------------------------------------------------------- People

/// Everybody who sees somebody off.
pub fn crowd() -> Vec<Vec<Seat>> {
    let ways = [Way::Wave, Way::Call, Way::Any, Way::Film, Way::Wave, Way::Nod, Way::Any, Way::Spy];
    let group = |s: f32, count: usize, seed: u32| -> Vec<Seat> {
        (0..count).map(|i| {
            let r = |k: i32| rand((seed * 40) as i32 + i as i32, k);
            let at = beside(ROAD, CURB - 1.0 - 2.4 * r(1), STEP, s + (i as f32 + r(2) * 0.6) * 1.9, 0.3 + 0.5 * r(3));
            Seat::new(Character::random(seed * 733 + i as u32 * 37), at, ways[(i * 3 + seed as usize) % ways.len()]).with(if r(4) < 0.2 { Holds::Cup } else { Holds::Nothing })
        }).collect()
    };
    let mut all = vec![group(-166.0, 5, 1), group(-112.0, 5, 2), group(-36.0, 5, 3), group(38.0, 6, 4), group(140.0, 5, 5), group(222.0, 5, 6)];
    // The drivers of the taxis, who have opinions.
    all.push((0..5).map(|i| Seat::new(Character::random(900 + i * 17), beside(ROAD, 19.6 + (i % 2) as f32 * 0.7, 0.14, 266.0 + i as f32 * 13.0, 0.5), [Way::Nod, Way::Call, Way::Any][i as usize % 3])).collect());
    all
}

pub fn liven(hand: &mut Stagehand) {
    let mut rows = |k: usize, place: fn(usize, &Beat) -> Transform| hand.near(&row(k), 1, 250.0, place);
    rows(0, turns::<0>);
    rows(1, turns::<1>);
    rows(2, turns::<2>);
    rows(3, turns::<3>);
    rows(4, turns::<4>);
    hand.near(&propeller(), 1, 350.0, |_, beat| old_at() * Transform::from_xyz(0.0, 0.0, -4.95).with_rotation(Quat::from_rotation_z(beat.now * 0.7)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// None of it costs more to draw than it is worth. The first view of the course has nearly all of it in it.
    #[test]
    fn nothing_here_is_too_fine() {
        let car = |k| parked(k).triangles();
        println!("saloon {} taxi {} van {}, bags {:?}, trolley {}", car(0), car(1), car(3), (0..cases::KINDS).map(|k| cases::bag(k).triangles()).collect::<Vec<_>>(), cases::trolley(3).triangles());
        let all: Vec<usize> = super::super::build().into_iter().map(|make| make().shape.triangles()).collect();
        println!("{all:?}, {} in all", all.iter().sum::<usize>());
        assert!(all.iter().all(|&n| n < 60_000));
    }
}
