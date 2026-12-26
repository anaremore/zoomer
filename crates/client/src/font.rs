//! The letters of a font as curves, for signs, and painted into a picture. Menus get theirs from Bevy.

use ab_glyph_rasterizer::{Point, Rasterizer, point};
use bevy::math::Vec2;
use skrifa::{
    DrawMemory, GlyphId, ScalerFont,
    font::glyph::outline::PathSink,
    raw::{TableProvider, tables::kern::SubtableKind},
};

/// In the units of the font, with y going up from the baseline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Line(Vec2, Vec2),
    Quad(Vec2, Vec2, Vec2),
    Cubic(Vec2, Vec2, Vec2, Vec2),
}

impl Curve {
    fn points(&self) -> impl Iterator<Item = Vec2> {
        let (some, more) = match *self {
            Self::Line(a, b) => ([a, b], [b, b]),
            Self::Quad(a, b, c) => ([a, b], [c, c]),
            Self::Cubic(a, b, c, d) => ([a, b], [c, d]),
        };
        some.into_iter().chain(more)
    }
}

/// One of ours, so it is known to be whole.
pub struct Font {
    scaler: ScalerFont,
    /// How far lines reach above the baseline, and how high they are altogether.
    pub rise: f32,
    pub tall: f32,
    /// The same for capitals, without what is below the baseline.
    pub capitals: f32,
}

impl Font {
    pub fn new(file: &'static [u8]) -> Self {
        let font = skrifa::Font::new(file, 0).expect("the font is built in");
        let all = font.metrics();
        // Some fonts want other numbers used than those that come first.
        let line = all.typo_line.as_ref().filter(|_| all.use_typo_metrics).or(all.hhea_line.as_ref()).expect("the font is built in");
        let (rise, fall) = (line.ascender.to_f64() as f32, line.descender.to_f64() as f32);
        let mut it = Self { scaler: ScalerFont::unhinted(font, None), rise, tall: rise - fall, capitals: 0.0 };
        it.capitals = it.outline(it.glyph('H')).iter().flat_map(Curve::points).fold(0.0, |top, p| top.max(p.y));
        it
    }

    pub fn glyph(&self, c: char) -> GlyphId {
        self.scaler.font().charmap().map_unicode(c).unwrap_or_default()
    }

    /// From the beginning of this letter to that of the next.
    pub fn advance(&self, id: GlyphId) -> f32 {
        self.scaler.font().glyph_metrics().h_advance(id)
    }

    /// How much further apart these two are than others.
    pub fn kern(&self, a: GlyphId, b: GlyphId) -> f32 {
        let Ok(kern) = self.scaler.font().tables().kern() else { return 0.0 };
        let pairs = kern.subtables().flatten().filter(|t| t.is_horizontal() && !t.is_cross_stream());
        let by = pairs.filter_map(|t| match t.kind() { Ok(SubtableKind::Format0(pairs)) => pairs.kerning(a, b), _ => None }).next();
        by.unwrap_or(0) as f32
    }

    pub fn outline(&self, id: GlyphId) -> Vec<Curve> {
        let mut pen = Pen::default();
        if let Some(outline) = self.scaler.outline(id) {
            outline.draw(DrawMemory::Scratch, &mut pen).expect("the font is built in");
        }
        pen.curves
    }

    /// Tells `dot` how much of each dot a letter covers whose baseline begins at `at`, with y going down. `scale` is
    /// the size of one unit of the font.
    pub fn paint(&self, id: GlyphId, scale: f32, at: Vec2, mut dot: impl FnMut(i32, i32, f32)) {
        let curves = self.outline(id);
        let place = |p: Vec2| at + p * Vec2::new(scale, -scale);
        let ends = curves.iter().flat_map(Curve::points).map(place).fold(None, |ends: Option<(Vec2, Vec2)>, p| {
            Some(ends.map_or((p, p), |(low, high)| (low.min(p), high.max(p))))
        });
        let Some((low, high)) = ends else { return };
        let (low, high) = (low.floor(), high.ceil());
        let to = |p: Vec2| -> Point {
            let p = place(p) - low;
            point(p.x, p.y)
        };
        let mut ink = Rasterizer::new((high.x - low.x) as usize, (high.y - low.y) as usize);
        for curve in curves {
            match curve {
                Curve::Line(a, b) => ink.draw_line(to(a), to(b)),
                Curve::Quad(a, b, c) => ink.draw_quad(to(a), to(b), to(c)),
                Curve::Cubic(a, b, c, d) => ink.draw_cubic(to(a), to(b), to(c), to(d)),
            }
        }
        ink.for_each_pixel_2d(|x, y, much| dot(low.x as i32 + x as i32, low.y as i32 + y as i32, much.min(1.0)));
    }
}

#[derive(Default)]
struct Pen {
    curves: Vec<Curve>,
    from: Vec2,
    at: Vec2,
}

impl PathSink for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = Vec2::new(x, y);
        self.from = self.at;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = Vec2::new(x, y);
        self.curves.push(Curve::Line(self.at, to));
        self.at = to;
    }

    fn quad_to(&mut self, bx: f32, by: f32, x: f32, y: f32) {
        let to = Vec2::new(x, y);
        self.curves.push(Curve::Quad(self.at, Vec2::new(bx, by), to));
        self.at = to;
    }

    fn curve_to(&mut self, bx: f32, by: f32, cx: f32, cy: f32, x: f32, y: f32) {
        let to = Vec2::new(x, y);
        self.curves.push(Curve::Cubic(self.at, Vec2::new(bx, by), Vec2::new(cx, cy), to));
        self.at = to;
    }

    fn close(&mut self) {
        if self.at != self.from {
            self.line_to(self.from.x, self.from.y);
        }
    }
}
