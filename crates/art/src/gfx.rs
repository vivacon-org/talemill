//! Drawing helpers: a small pen on top of Skia with the look of the channel.
use skia_safe::{
    BlendMode, Canvas, Color, Data, Font, FontMgr, Paint, Path, PathBuilder, PathEffect, Point, RRect, Rect, Typeface, paint, utils::parse_path,
    FontArguments, font_arguments::{VariationPosition, variation_position::Coordinate},
};
use crate::look::{Medium, lum};
use std::collections::HashMap;

pub const INK: u32 = 0x2b2126;
pub const CREAM: u32 = 0xfdf6e6;
pub const RED: u32 = 0xe4483b;
pub const YELLOW: u32 = 0xffc93c;
pub const TEAL: u32 = 0x2a9d8f;
pub const BLUE: u32 = 0x3d7ea6;

/// A word that is drawn after everything else.
pub struct Word {
    s: String,
    x: f32,
    y: f32,
    f: Face,
    size: f32,
    c: u32,
    al: Align,
    edge: Option<(u32, f32)>,
    at: skia_safe::M44,
}

thread_local! {
    /// Some: words are kept for later.
    static KEPT: std::cell::RefCell<Option<Vec<Word>>> = const { std::cell::RefCell::new(None) };
}

/// Runs something and gives back the words it wanted to write.
pub fn keep_words(f: impl FnOnce()) -> Vec<Word> {
    KEPT.set(Some(vec![]));
    f();
    KEPT.take().unwrap_or_default()
}

pub fn col(hex: u32) -> Color {
    Color::new(0xff00_0000 | hex)
}
pub fn cola(hex: u32, a: f32) -> Color {
    Color::new((((a.clamp(0.0, 1.0) * 255.0) as u32) << 24) | (hex & 0xff_ffff))
}
/// Mixes two colours, k = 0..1.
pub fn mix(a: u32, b: u32, k: f32) -> u32 {
    let k = k.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * k).round() as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}
pub fn dark(c: u32, k: f32) -> u32 {
    mix(c, 0x1d1430, k)
}
pub fn light(c: u32, k: f32) -> u32 {
    mix(c, 0xffffff, k)
}
pub fn hex(s: &str) -> Option<u32> {
    let named = match s {
        "red" => RED,
        "yellow" => YELLOW,
        "teal" => TEAL,
        "blue" => BLUE,
        "cream" | "white" => CREAM,
        "ink" | "black" => INK,
        "green" => 0x5a9e4b,
        "orange" => 0xf28c38,
        "purple" => 0x7d5ba6,
        "brown" => 0x8a5a3b,
        "grey" | "gray" => 0x8d8a92,
        "pink" => 0xf29ca3,
        "navy" => 0x2c3e63,
        "gold" => 0xe9b44c,
        "tan" => 0xd2a679,
        "khaki" => 0xb5a267,
        _ => return u32::from_str_radix(s.trim_start_matches("0x"), 16).ok(),
    };
    Some(named)
}

// ---- motion ----
pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
pub fn smooth(k: f32) -> f32 {
    let k = clamp01(k);
    k * k * (3.0 - 2.0 * k)
}
pub fn out_cubic(k: f32) -> f32 {
    1.0 - (1.0 - clamp01(k)).powi(3)
}
pub fn in_cubic(k: f32) -> f32 {
    clamp01(k).powi(3)
}
/// Overshoots, then settles.
pub fn out_back(k: f32) -> f32 {
    let k = clamp01(k) - 1.0;
    1.0 + 2.4 * k * k * k + 1.4 * k * k
}
pub fn out_bounce(k: f32) -> f32 {
    let mut x = clamp01(k);
    let (n, d) = (7.5625, 2.75);
    if x < 1.0 / d {
        n * x * x
    } else if x < 2.0 / d {
        x -= 1.5 / d;
        n * x * x + 0.75
    } else if x < 2.5 / d {
        x -= 2.25 / d;
        n * x * x + 0.9375
    } else {
        x -= 2.625 / d;
        n * x * x + 0.984375
    }
}
/// Repeatable random number 0..1.
pub fn rnd(seed: u32, i: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ i.wrapping_mul(0x85EB_CA6B) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297a_2d39);
    x ^= x >> 15;
    (x & 0xff_ffff) as f32 / 16_777_216.0
}
pub fn hash(s: &str) -> u32 {
    s.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}
/// Smooth noise -1..1 over time.
pub fn wander(seed: u32, t: f32) -> f32 {
    let i = t.floor();
    let (a, b) = (rnd(seed, i as i32 as u32), rnd(seed, (i as i32 + 1) as u32));
    lerp(a, b, smooth(t - i)) * 2.0 - 1.0
}

// ---- shapes ----
pub fn svg(d: &str) -> Path {
    parse_path::from_svg(d).unwrap_or_default()
}
pub fn poly(pts: &[(f32, f32)]) -> Path {
    let mut b = PathBuilder::new();
    for (i, p) in pts.iter().enumerate() {
        if i == 0 {
            b.move_to(*p);
        } else {
            b.line_to(*p);
        }
    }
    b.close();
    b.detach()
}
/// A smooth line through points (closed = an organic blob).
pub fn curve(pts: &[(f32, f32)], closed: bool) -> Path {
    let n = pts.len();
    let mut b = PathBuilder::new();
    if n < 2 {
        return b.detach();
    }
    let at = |i: i32| -> (f32, f32) {
        if closed { pts[i.rem_euclid(n as i32) as usize] } else { pts[i.clamp(0, n as i32 - 1) as usize] }
    };
    b.move_to(pts[0]);
    for i in 0..(if closed { n } else { n - 1 }) as i32 {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        b.cubic_to(
            (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0),
            (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0),
            p2,
        );
    }
    if closed {
        b.close();
    }
    b.detach()
}
pub fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Path {
    Path::oval(Rect::from_ltrb(x - rx, y - ry, x + rx, y + ry), None)
}
pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    Path::rrect(RRect::new_rect_xy(Rect::from_xywh(x, y, w, h), r, r), None)
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Path {
    Path::rect(Rect::from_xywh(x, y, w, h), None)
}
/// A rectangle cut by hand: the corners are a little off.
pub fn cut_rect(x: f32, y: f32, w: f32, h: f32, seed: u32, j: f32) -> Path {
    let r = |i| (rnd(seed, i) - 0.5) * 2.0 * j;
    poly(&[(x + r(0), y + r(1)), (x + w + r(2), y + r(3)), (x + w + r(4), y + h + r(5)), (x + r(6), y + h + r(7))])
}

// ---- resources ----
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    Title,
    Comic,
    Type,
    Hand,
    News,
    Tech,
    West,
    Roman,
    Body,
    Pirate,
    Gothic,
    Marker,
    Arcade,
    Chalk,
    Cinema,
    Modern,
    Gochi,
    /// For captions in languages whose letters the font of the style does not have.
    World,
}

pub const FIBRE: usize = 512;

pub struct Res {
    fonts: HashMap<Face, Typeface>,
    /// Paper fibre, a FIBRE x FIBRE tile.
    pub fibre: Vec<i16>,
}

impl Res {
    pub fn load(dir: &std::path::Path) -> anyhow::Result<Self> {
        let m = FontMgr::new();
        let mut fonts = HashMap::new();
        for (f, file) in [
            (Face::Title, "LilitaOne-Regular.ttf"),
            (Face::Comic, "Bangers-Regular.ttf"),
            (Face::Type, "SpecialElite-Regular.ttf"),
            (Face::Hand, "PatrickHand-Regular.ttf"),
            (Face::News, "AbrilFatface-Regular.ttf"),
            (Face::Tech, "ShareTechMono-Regular.ttf"),
            (Face::West, "Rye-Regular.ttf"),
            (Face::Roman, "Cinzel.ttf"),
            (Face::Body, "Nunito.ttf"),
            (Face::Pirate, "PirataOne-Regular.ttf"),
            (Face::Gothic, "UnifrakturCook.ttf"),
            (Face::Marker, "PermanentMarker-Regular.ttf"),
            (Face::Arcade, "PressStart2P-Regular.ttf"),
            (Face::Chalk, "CabinSketch-Bold.ttf"),
            (Face::Cinema, "Limelight-Regular.ttf"),
            (Face::Modern, "Poppins-Black.ttf"),
            (Face::Gochi, "GochiHand-Regular.ttf"),
        ] {
            let bytes = std::fs::read(dir.join("fonts").join(file)).map_err(|e| anyhow::anyhow!("font {file}: {e}"))?;
            let tf = m.new_from_data(Data::new_copy(&bytes), None).ok_or_else(|| anyhow::anyhow!("font {file} is not readable"))?;
            fonts.insert(f, tf);
        }
        // Nunito knows most letters of Europe and Vietnam; its thickest cut reads best in a video
        let bold = [Coordinate { axis: Coordinate::wght, value: 900.0 }];
        let thin = &fonts[&Face::Body];
        let world = thin.clone_with_arguments(&FontArguments::new().set_variation_design_position(VariationPosition { coordinates: &bold })).unwrap_or_else(|| thin.clone());
        fonts.insert(Face::World, world);
        Ok(Self { fonts, fibre: noise(FIBRE as i32, 11, 16.0, 3) })
    }
    /// The font has a sign for every letter of this text.
    pub fn knows(&self, f: Face, text: &str) -> bool {
        text.chars().filter(|c| !c.is_whitespace()).all(|c| self.fonts[&f].unichar_to_glyph(c as i32) != 0)
    }
    pub fn font(&self, f: Face, size: f32) -> Font {
        let mut font = Font::new(self.fonts[&f].clone(), size);
        font.set_subpixel(true);
        font.set_edging(skia_safe::font::Edging::AntiAlias);
        font
    }
}

/// Paper fibre: grey noise around the middle, tileable, used with soft light.
fn noise(n: i32, seed: u32, amp: f32, blur: i32) -> Vec<i16> {
    let mut v = vec![0f32; (n * n) as usize];
    for (i, p) in v.iter_mut().enumerate() {
        *p = rnd(seed, i as u32) - 0.5;
    }
    for pass in 0..blur {
        let src = v.clone();
        let step = 1 + pass;
        for y in 0..n {
            for x in 0..n {
                let g = |dx: i32, dy: i32| src[((y + dy).rem_euclid(n) * n + (x + dx).rem_euclid(n)) as usize];
                v[(y * n + x) as usize] = (g(0, 0) * 2.0 + g(step, 0) + g(-step, 0) + g(0, step) + g(0, -step)) / 4.2;
            }
        }
    }
    // strength for raster::finish: soft light at 85 %
    v.iter().map(|p| (p * amp * 2.0 / 128.0 * 0.85 * 257.0) as i16).collect()
}

// ---- pen ----
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Draws in the current coordinates of a canvas.
pub struct Pen<'a> {
    pub c: &'a Canvas,
    pub res: &'a Res,
    pub pack: &'a crate::pack::Pack,
    pub look: &'a crate::look::Look,
    /// Time in the scene, for idle motion.
    pub t: f32,
    /// Outline width.
    pub w: f32,
    /// How much of every line is already drawn, 0-1; colour comes after the lines.
    pub reveal: f32,
}

impl<'a> Pen<'a> {
    pub(crate) fn plain(color: Color) -> Paint {
        let mut p = Paint::default();
        p.set_anti_alias(true);
        p.set_color(color);
        p
    }
    pub(crate) fn stroke_plain(c: Color, w: f32) -> Paint {
        let mut p = Self::plain(c);
        p.set_style(paint::Style::Stroke);
        p.set_stroke_width(w);
        p.set_stroke_cap(paint::Cap::Round);
        p.set_stroke_join(paint::Join::Round);
        p
    }
    /// The unsteady hand of the style. A shape and its outline shake alike.
    pub(crate) fn shaky(&self, mut p: Paint) -> Paint {
        if self.reveal < 1.0 {
            return self.half_done(p);
        }
        let s = &self.look.s;
        if s.wobble > 0.0 {
            let phase = (self.t * s.boil + 0.01).floor() as i32 as u32 % 97;
            let rough = PathEffect::discrete(17.0, s.wobble, phase * 31 + 7);
            let soft = PathEffect::corner_path(13.0);
            p.set_path_effect(match (soft, rough) {
                (Some(a), Some(b)) => Some(PathEffect::compose(a, b)),
                (a, b) => a.or(b),
            });
        }
        p
    }
    /// While something is being drawn: lines grow, then the colour comes.
    fn half_done(&self, mut p: Paint) -> Paint {
        if p.style() == paint::Style::Stroke {
            p.set_path_effect(PathEffect::trim(0.0, clamp01(self.reveal / 0.8), None));
        } else {
            p.set_alpha_f(p.alpha_f() * clamp01((self.reveal - 0.55) / 0.45));
        }
        p
    }
    fn special(&self) -> bool {
        self.look.medium != Medium::Flat && self.reveal >= 1.0
    }
    /// A paint in the colours of the style, for what is drawn without the pen.
    pub fn paint(&self, c: u32) -> Paint {
        Self::plain(col(self.look.fill(c)))
    }
    pub fn stroke_paint(&self, c: u32, w: f32) -> Paint {
        Self::stroke_plain(col(self.look.mark(c)), w)
    }
    pub fn fill(&self, path: &Path, c: u32) {
        if self.special() && self.fill_medium(path, c) {
            return;
        }
        self.c.draw_path(path, &self.shaky(Self::plain(col(self.look.fill(c)))));
    }
    pub fn filla(&self, path: &Path, c: u32, a: f32) {
        // soft shades would only make a drawing dirty
        if self.look.medium == Medium::Hatch && a < 0.5 {
            return self.hatch(path, a * 1.5 * (1.0 - lum(c)), -34.0);
        }
        let a = if self.look.drawn() && a < 0.3 { a * 0.5 } else { a };
        self.c.draw_path(path, &Self::plain(cola(self.look.fill(c), a * clamp01(self.reveal * 2.0 - 1.0))));
    }
    pub fn line(&self, path: &Path, c: u32, w: f32) {
        if self.look.medium == Medium::Neon {
            return self.tube(path, self.look.mark(c), w * 0.8, 1.0);
        }
        self.c.draw_path(path, &self.shaky(Self::stroke_plain(col(self.look.mark(c)), w)));
    }
    pub fn linea(&self, path: &Path, c: u32, w: f32, a: f32) {
        if self.look.medium == Medium::Neon {
            return self.tube(path, self.look.mark(c), w * 0.8, a);
        }
        self.c.draw_path(path, &self.shaky(Self::stroke_plain(cola(self.look.mark(c), a), w)));
    }
    pub fn seg(&self, a: (f32, f32), b: (f32, f32), c: u32, w: f32) {
        let mut l = PathBuilder::new();
        l.move_to(a).line_to(b);
        self.line(&l.detach(), c, w);
    }
    /// An outline of any thickness around a shape of colour c.
    pub fn edge(&self, path: &Path, c: u32, w: f32) {
        if w > 0.0 {
            if self.look.medium == Medium::Neon {
                return self.tube(path, self.look.outline(c), w * 0.6, 1.0);
            }
            self.c.draw_path(path, &self.shaky(Self::stroke_plain(col(self.look.outline(c)), w)));
        }
    }
    /// A line around a part of a body: ink, or whatever the medium has instead.
    pub fn rim(&self, path: &Path, c: u32, w: f32) {
        if self.look.soft() { self.outline(path, c) } else { self.line(path, INK, w) }
    }
    /// The outline of a shape of colour c.
    pub fn outline(&self, path: &Path, c: u32) {
        if self.look.s.outline > 0.0 {
            if self.look.medium == Medium::Neon {
                return self.tube(path, self.look.outline(c), self.w * self.look.s.outline, 1.0);
            }
            self.c.draw_path(path, &self.shaky(Self::stroke_plain(col(self.look.outline(c)), self.w * self.look.s.outline)));
        }
    }
    /// Filled shape with its outline.
    pub fn shape(&self, path: &Path, c: u32) {
        self.fill(path, c);
        self.outline(path, c);
    }
    /// A shape shaded on one side, clipped to itself: cheap volume.
    pub fn shaded(&self, path: &Path, c: u32, shade: &Path) {
        self.fill(path, c);
        self.inside(path, |p| p.filla(shade, 0x2a1540, 0.16));
        self.outline(path, c);
    }
    pub fn inside(&self, clip: &Path, f: impl FnOnce(&Pen)) {
        self.c.save();
        self.c.clip_path(clip, None, Some(true));
        f(self);
        self.c.restore();
    }
    pub fn at(&self, x: f32, y: f32, rot: f32, sx: f32, sy: f32, f: impl FnOnce(&Pen)) {
        self.c.save();
        self.c.translate((x, y));
        if rot != 0.0 {
            self.c.rotate(rot, None);
        }
        self.c.scale((sx, sy));
        f(self);
        self.c.restore();
    }
    pub fn with_alpha(&self, a: f32, f: impl FnOnce(&Pen)) {
        if a >= 0.995 {
            return f(self);
        }
        if a <= 0.005 {
            return;
        }
        self.c.save_layer_alpha(None, (a * 255.0) as u32);
        f(self);
        self.c.restore();
    }
    /// A limb: outline first, colour on top, so joints look like one piece.
    pub fn limb(&self, path: &Path, c: u32, w: f32) {
        if self.special() && self.limb_medium(path, c, w) {
            return;
        }
        if self.reveal < 1.0 {
            // a line that grows has no width to fill yet
            self.line(path, INK, 6.0);
            return self.with_alpha(clamp01((self.reveal - 0.55) / 0.45), |g| g.limb_plain(path, c, w));
        }
        self.limb_plain(path, c, w);
    }
    fn limb_plain(&self, path: &Path, c: u32, w: f32) {
        let o = self.look.s.outline;
        if o > 0.0 {
            self.c.draw_path(path, &self.shaky(Self::stroke_plain(col(self.look.outline(c)), w + self.w * 2.0 * o)));
        }
        self.c.draw_path(path, &self.shaky(Self::stroke_plain(col(self.look.fill(c)), w)));
    }
    /// A few strokes on the ground instead of a soft shadow.
    pub fn scribble(&self, x: f32, y: f32, w: f32) {
        for i in 0..3 {
            let k = 1.0 - i as f32 * 0.24;
            let o = (i as f32 - 1.0) * w * 0.12;
            self.linea(&curve(&[(x - w * k + o, y + i as f32 * 7.0), (x + o, y + 3.0 + i as f32 * 7.0), (x + w * k + o, y + i as f32 * 7.0)], false), INK, 3.0, 0.42);
        }
    }
    pub fn glow(&self, x: f32, y: f32, r: f32, c: u32, a: f32) {
        let a = a * self.look.s.glow;
        if a <= 0.01 {
            return;
        }
        let c = self.look.fill(c);
        let mut p = Self::plain(col(c));
        let colors = [cola(c, a), cola(c, a * 0.4), cola(c, 0.0)];
        #[allow(deprecated)]
        p.set_shader(skia_safe::gradient_shader::radial((x, y), r, colors.as_slice(), Some([0.0, 0.45, 1.0].as_slice()), skia_safe::TileMode::Clamp, None, None));
        self.c.draw_circle((x, y), r, &p);
    }
    pub fn vgrad(&self, r: Rect, top: u32, bottom: u32) {
        // where light and dark are turned round, a night would shine
        let turn = |c: u32| if self.look.turned() && lum(c) < 0.4 { mix(0xffffff, c, 0.25) } else { c };
        let (top, bottom) = (turn(top), turn(bottom));
        let tones = (top, bottom);
        let (top, bottom) = (self.look.fill(top), self.look.fill(bottom));
        let mut p = Self::plain(col(top));
        let colors = [col(top), col(bottom)];
        #[allow(deprecated)]
        p.set_shader(skia_safe::gradient_shader::linear((Point::new(0.0, r.top), Point::new(0.0, r.bottom)), colors.as_slice(), None, skia_safe::TileMode::Clamp, None, None));
        p.set_alpha_f(clamp01(self.reveal * 1.4));
        self.c.draw_rect(r, &p);
        if self.look.medium == Medium::Hatch {
            // three bands of level lines, denser where it is darker
            let k = self.look.s.strength;
            for i in 0..3 {
                let t = 1.0 - lum(self.look.tone(mix(tones.0, tones.1, i as f32 / 2.0)));
                let band = Rect::from_xywh(r.left, r.top + r.height() * i as f32 / 3.0, r.width(), r.height() / 3.0);
                self.hatch(&rect(band.left, band.top, band.width(), band.height()), t * 0.8 * k, 0.0);
            }
        }
    }
    pub fn tint(&self, r: Rect, c: u32, a: f32, mode: BlendMode) {
        let c = self.look.fill(c);
        let mut p = Self::plain(cola(c, if self.look.drawn() { a * 0.35 * self.look.s.glow } else { a * self.look.s.glow.min(1.0) }));
        p.set_blend_mode(mode);
        self.c.draw_rect(r, &p);
    }

    /// In a picture made of bricks or wool, small words cannot be read. While they
    /// are kept, they are only written down here, to be drawn when the bricks lie.
    fn later(&self, w: Word) -> bool {
        KEPT.with_borrow_mut(|k| match k {
            Some(list) => { list.push(Word { at: self.c.local_to_device(), ..w }); true }
            None => false,
        })
    }
    /// Draws a kept word where it was written.
    pub fn now(&self, w: &Word) {
        self.c.save();
        self.c.set_matrix(&w.at);
        match w.edge {
            Some((edge, ew)) => self.outlined(&w.s, w.x, w.y, w.f, w.size, w.c, edge, ew),
            None => self.text(&w.s, w.x, w.y, w.f, w.size, w.c, w.al),
        }
        self.c.restore();
    }

    // ---- text ----
    pub fn text_width(&self, s: &str, f: Face, size: f32) -> f32 {
        self.font(f, size).measure_str(s, None).0
    }
    pub fn font(&self, f: Face, size: f32) -> Font {
        let f = self.look.face(f);
        let f = if self.look.letters.is_empty() || self.res.knows(f, &self.look.letters) { f } else { Face::World };
        // some fonts are drawn much wider than others at the same size
        let k = match f {
            Face::Arcade => 0.62,
            Face::Modern | Face::Marker => 0.84,
            Face::Cinema => 0.9,
            _ => 1.0,
        };
        self.res.font(f, size * k)
    }
    pub fn text(&self, s: &str, x: f32, y: f32, f: Face, size: f32, c: u32, al: Align) {
        if self.later(Word { s: s.into(), x, y, f, size, c, al, edge: None, at: Default::default() }) {
            return;
        }
        let font = self.font(f, size);
        let w = font.measure_str(s, None).0;
        let x = match al {
            Align::Left => x,
            Align::Center => x - w / 2.0,
            Align::Right => x - w,
        };
        self.c.draw_str(s, (x, y), &font, &Self::plain(col(self.look.mark(c))));
    }
    /// Text with a thick outline, for titles and captions.
    #[allow(clippy::too_many_arguments)]
    pub fn outlined(&self, s: &str, x: f32, y: f32, f: Face, size: f32, c: u32, edge: u32, ew: f32) {
        if self.later(Word { s: s.into(), x, y, f, size, c, al: Align::Center, edge: Some((edge, ew)), at: Default::default() }) {
            return;
        }
        let l = self.look;
        // on paper, big words are written in ink with the paper around them
        let (c, edge) = if l.drawn() { (l.mark(c), l.paper) } else { (l.fill(c), l.fill(edge)) };
        self.words(s, x, y, self.font(f, size), c, edge, ew);
    }
    /// The same in exact colours.
    #[allow(clippy::too_many_arguments)]
    pub fn words(&self, s: &str, x: f32, y: f32, font: Font, c: u32, edge: u32, ew: f32) {
        let w = font.measure_str(s, None).0;
        if ew > 0.0 {
            self.c.draw_str(s, (x - w / 2.0, y), &font, &Self::stroke_plain(col(edge), ew));
        }
        if self.look.medium == Medium::Neon && c != edge {
            self.shine(s, x - w / 2.0, y, &font, c);
        }
        self.c.draw_str(s, (x - w / 2.0, y), &font, &Self::plain(col(c)));
    }
    /// Breaks text into lines no wider than max; '|' forces a break.
    pub fn wrap(&self, s: &str, f: Face, size: f32, max: f32) -> Vec<String> {
        let mut out = vec![];
        for part in s.split('|') {
            let mut cur = String::new();
            for w in part.split_whitespace() {
                let next = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
                if !cur.is_empty() && self.text_width(&next, f, size) > max {
                    out.push(std::mem::replace(&mut cur, w.to_string()));
                } else {
                    cur = next;
                }
            }
            out.push(cur);
        }
        out
    }
}
