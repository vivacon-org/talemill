//! One painted picture as an animator uses it: the figure on its own glass plate, and a background
//! without a hole where the figure stood.
use skia_safe::vertices::{VertexMode, Vertices};
use skia_safe::{AlphaType, BlendMode, Canvas, Color, ColorType, Data, Image, ImageInfo, Paint, Point, Rect, SamplingOptions, TileMode, canvas::SrcRectConstraint, images, surfaces};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use studio_domain::painting::{FACE, figure, head, heads, shut};
use studio_domain::ports::Files;

pub struct Plate {
    pub w: f32,
    pub h: f32,
    /// The whole picture; where the figure stands, its surroundings are painted on.
    pub back: Image,
    /// The figure alone, and where it lies in the picture.
    pub figure: Option<(Image, Rect)>,
    /// The closed eyes, and where they lie.
    pub lids: Option<(Image, Rect)>,
    /// The background as it looks when somebody runs past it.
    pub streaks: Image,
    /// Where the head is (left, top, right, bottom, each 0-1).
    pub face: Rect,
    /// Everything that stands up like a head, the surest first.
    pub heads: Vec<Rect>,
    /// The box around the figure, 0-1; everything when there is none.
    pub body: Rect,
}

/// From here on a point of the mask belongs to the figure.
const SURE: u8 = 87;
/// From here on nothing behind it shines through.
const FIRM: u8 = 190;

/// The part of the long side that a mask is looked at with.
const SMALL: i32 = 256;

pub fn soft() -> SamplingOptions {
    SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::Linear)
}

fn info(w: i32, h: i32) -> ImageInfo {
    ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Premul, None)
}

/// The points of an image at another size, 4 bytes each.
fn points(i: &Image, w: i32, h: i32) -> Option<Vec<u8>> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut s = surfaces::wrap_pixels(&info(w, h), &mut px, (w * 4) as usize, None)?;
    s.canvas().draw_image_rect_with_sampling_options(i, None, Rect::from_iwh(w, h), soft(), &Paint::default());
    drop(s);
    Some(px)
}

fn image(px: &[u8], w: i32, h: i32) -> Option<Image> {
    images::raster_from_data(&info(w, h), Data::new_copy(px), (w * 4) as usize)
}

/// An image that is only there where the mask is white.
fn alpha(w: i32, h: i32, a: impl Fn(usize) -> f32) -> Option<Image> {
    let px: Vec<u8> = (0..(w * h) as usize).flat_map(|i| [(a(i).clamp(0.0, 1.0) * 255.0) as u8; 4]).collect();
    image(&px, w, h)
}

fn drawn(w: i32, h: i32, f: impl FnOnce(&Canvas)) -> Option<Image> {
    let mut s = surfaces::raster(&info(w, h), None, None)?;
    f(s.canvas());
    Some(s.image_snapshot())
}

fn step(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Lets the colours around a hole flow into it. "known" is 0 in the hole.
fn heal(px: &mut [f32], known: &[f32], w: usize, h: usize) {
    if w < 3 || h < 3 {
        return;
    }
    let (w2, h2) = (w.div_ceil(2), h.div_ceil(2));
    let (mut small, mut k2) = (vec![0f32; w2 * h2 * 3], vec![0f32; w2 * h2]);
    for y in 0..h {
        for x in 0..w {
            let (i, j) = (y * w + x, y / 2 * w2 + x / 2);
            k2[j] += known[i];
            for c in 0..3 {
                small[j * 3 + c] += px[i * 3 + c] * known[i];
            }
        }
    }
    for j in 0..w2 * h2 {
        if k2[j] > 0.0 {
            for c in 0..3 {
                small[j * 3 + c] /= k2[j];
            }
            k2[j] = 1.0;
        }
    }
    heal(&mut small, &k2, w2, h2);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if known[i] >= 1.0 {
                continue;
            }
            // between four points of the smaller picture
            let (fx, fy) = ((x as f32 / 2.0 - 0.25).max(0.0), (y as f32 / 2.0 - 0.25).max(0.0));
            let (x0, y0) = (fx as usize, fy as usize);
            let (x1, y1) = ((x0 + 1).min(w2 - 1), (y0 + 1).min(h2 - 1));
            let (kx, ky) = (fx.fract(), fy.fract());
            for c in 0..3 {
                let at = |x: usize, y: usize| small[(y * w2 + x) * 3 + c];
                let v = (at(x0, y0) * (1.0 - kx) + at(x1, y0) * kx) * (1.0 - ky) + (at(x0, y1) * (1.0 - kx) + at(x1, y1) * kx) * ky;
                px[i * 3 + c] = px[i * 3 + c] * known[i] + v * (1.0 - known[i]);
            }
        }
    }
}

/// The picture with its surroundings where the figure was.
fn behind(picture: &Image, mask: &Image) -> Option<Image> {
    let k = 640.0 / picture.width().max(picture.height()) as f32;
    let (w, h) = ((picture.width() as f32 * k) as i32, (picture.height() as f32 * k) as i32);
    let (px, m) = (points(picture, w, h)?, points(mask, w, h)?);
    let (wu, hu) = (w as usize, h as usize);
    // the soft edge of the figure belongs to the hole. Where the mask is not sure there is something
    // else, and the figure is half glass there: the picture stays behind it, or it would be wiped away
    let r = 6i32;
    let (mut hole, mut show) = (vec![0f32; wu * hu], vec![0f32; wu * hu]);
    let firm = |x: i32, y: i32| m[((y * w + x) * 4) as usize] > FIRM;
    for y in 0..h {
        for x in 0..w {
            if !firm(x, y) {
                continue;
            }
            let i = (y * w + x) as usize;
            (hole[i], show[i]) = (1.0, 1.0);
            // only its edge reaches further
            if [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().all(|(a, b)| !(0..w).contains(&(x + a)) || !(0..h).contains(&(y + b)) || firm(x + a, y + b)) {
                continue;
            }
            for yy in (y - r).max(0)..=(y + r).min(h - 1) {
                for xx in (x - r).max(0)..=(x + r).min(w - 1) {
                    let j = (yy * w + xx) as usize;
                    let far = (((xx - x).pow(2) + (yy - y).pow(2)) as f32).sqrt();
                    hole[j] = 1.0;
                    // narrow and soft, or it is a blurred ring around everybody
                    show[j] = show[j].max(1.0 - step(2.0, r as f32, far));
                }
            }
        }
    }
    let mut rgb: Vec<f32> = px.chunks(4).flat_map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
    let known: Vec<f32> = hole.iter().map(|h| 1.0 - h).collect();
    heal(&mut rgb, &known, wu, hu);
    let patch: Vec<u8> = (0..wu * hu).flat_map(|i| { let a = show[i]; [(rgb[i * 3] * a) as u8, (rgb[i * 3 + 1] * a) as u8, (rgb[i * 3 + 2] * a) as u8, (a * 255.0) as u8] }).collect();
    let patch = image(&patch, w, h)?;
    drawn(picture.width(), picture.height(), |c| {
        c.draw_image(picture, (0, 0), None);
        c.draw_image_rect_with_sampling_options(&patch, None, Rect::from_iwh(picture.width(), picture.height()), soft(), &Paint::default());
    })
}

/// Cuts a part out of a picture, as the mask says.
fn cut(picture: &Image, mask: &Image, part: Rect) -> Option<(Image, Rect)> {
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    let r = Rect::from_ltrb((part.left * w).floor(), (part.top * h).floor(), (part.right * w).ceil(), (part.bottom * h).ceil());
    let i = drawn(r.width() as i32, r.height() as i32, |c| {
        c.translate((-r.left, -r.top));
        c.draw_image(picture, (0, 0), None);
        let mut p = Paint::default();
        p.set_blend_mode(BlendMode::DstIn);
        c.draw_image_rect_with_sampling_options(mask, None, Rect::from_wh(w, h), soft(), &p);
    })?;
    Some((i, r))
}

fn rect([l, t, r, b]: [f32; 4]) -> Rect {
    Rect::from_ltrb(l, t, r, b)
}

/// The box around everything that is there, 0-1.
fn bounds(w: i32, h: i32, there: impl Fn(usize) -> bool) -> Option<[f32; 4]> {
    studio_domain::painting::bounds(w as usize, h as usize, there)
}

impl Plate {
    pub fn new(picture: &[u8], mask: Option<&[u8]>, shut: Option<&[u8]>) -> Option<Self> {
        let read = |b: &[u8]| Image::from_encoded(Data::new_copy(b))?.make_raster_image(None, None);
        let picture = read(picture)?;
        let (w, h) = (picture.width(), picture.height());
        let k = SMALL as f32 / w.max(h) as f32;
        let (sw, sh) = ((w as f32 * k) as i32, (h as f32 * k) as i32);

        let (mut back, mut figure, mut body, mut face, mut all) = (picture.clone(), None, Rect::from_wh(1.0, 1.0), rect(FACE), vec![]);
        if let Some(mask) = mask.filter(|m| !m.is_empty()).and_then(read) {
            let m = points(&mask, sw, sh)?;
            if let Some(b) = bounds(sw, sh, |i| m[i * 4] > SURE) {
                let (mw, mh) = (mask.width(), mask.height());
                let full = points(&mask, mw, mh)?;
                // a little inside of its edge, or the background sticks to it
                let sharp = alpha(mw, mh, |i| step(0.34, 0.78, full[i * 4] as f32 / 255.0))?;
                back = behind(&picture, &mask)?;
                figure = cut(&picture, &sharp, rect(b));
                let there = |i: usize| m[i * 4] > 127;
                (body, face) = (rect(b), rect(head(sw as usize, sh as usize, b, there)));
                all = heads(sw as usize, sh as usize, b, there).into_iter().map(rect).collect();
            }
        }
        let lids = shut.and_then(read).and_then(|s| eyelids(&picture, &s));
        let (tw, th) = (w / 3, h / 3);
        let streaks = drawn(tw, th, |c| {
            let mut p = Paint::default();
            p.set_image_filter(skia_safe::image_filters::blur((tw as f32 / 14.0, 0.6), skia_safe::TileMode::Mirror, None, None));
            c.draw_image_rect_with_sampling_options(&back, None, Rect::from_iwh(tw, th), soft(), &p);
        })?;
        Some(Self { w: w as f32, h: h as f32, back, figure, lids, streaks, face, heads: all, body })
    }

    pub fn bytes(&self) -> usize {
        let size = |i: &Image| i.width() as usize * i.height() as usize * 4;
        size(&self.back) + size(&self.streaks) + self.figure.as_ref().map_or(0, |f| size(&f.0)) + self.lids.as_ref().map_or(0, |f| size(&f.0))
    }

    /// The same, but every point goes where "to" says: so a flat figure can bend.
    pub fn bend(c: &Canvas, (i, r): &(Image, Rect), to: impl Fn(f32, f32) -> (f32, f32)) {
        const CELL: f32 = 110.0;
        let count = |long: f32| (long / CELL).ceil().clamp(2.0, 40.0) as u16;
        let (nx, ny) = (count(r.width()), count(r.height()));
        let (mut at, mut from, mut corners) = (vec![], vec![], vec![]);
        for y in 0..=ny {
            for x in 0..=nx {
                let (u, v) = (x as f32 / nx as f32, y as f32 / ny as f32);
                at.push(Point::from(to(r.left + u * r.width(), r.top + v * r.height())));
                from.push(Point::new(u * i.width() as f32, v * i.height() as f32));
                if x < nx && y < ny {
                    let a = y * (nx + 1) + x;
                    let b = a + nx + 1;
                    corners.extend([a, a + 1, b, a + 1, b + 1, b]);
                }
            }
        }
        let mut p = Paint::default();
        p.set_shader(i.to_shader((TileMode::Clamp, TileMode::Clamp), soft(), None));
        // white times the picture is the picture
        let white = vec![Color::WHITE; at.len()];
        c.draw_vertices(&Vertices::new_copy(VertexMode::Triangles, &at, &from, &white, Some(&corners)), BlendMode::Modulate, &p);
    }
    /// Puts a layer where it lies in the picture.
    pub fn lay(c: &Canvas, (i, r): &(Image, Rect)) {
        c.draw_image_rect_with_sampling_options(i, Some((&Rect::from_iwh(i.width(), i.height()), SrcRectConstraint::Fast)), r, soft(), &Paint::default());
    }
}

/// Only what is different in the picture with closed eyes: so nothing else trembles when they close.
fn eyelids(open: &Image, shut: &Image) -> Option<(Image, Rect)> {
    let k = SMALL as f32 / open.width().max(open.height()) as f32;
    let (w, h) = ((open.width() as f32 * k) as i32, (open.height() as f32 * k) as i32);
    let (a, b) = (points(open, w, h)?, points(shut, w, h)?);
    let diff: Vec<f32> = (0..(w * h) as usize).map(|i| (0..3).map(|c| (a[i * 4 + c] as f32 - b[i * 4 + c] as f32).abs()).sum::<f32>() / 3.0).collect();
    // it became another picture
    if diff.iter().filter(|d| **d > 30.0).count() as f32 > (w * h) as f32 * 0.09 {
        return None;
    }
    let near = |i: usize| {
        let (x, y) = (i as i32 % w, i as i32 / w);
        let mut most = 0f32;
        for yy in (y - 2).max(0)..=(y + 2).min(h - 1) {
            for xx in (x - 2).max(0)..=(x + 2).min(w - 1) {
                most = most.max(diff[(yy * w + xx) as usize]);
            }
        }
        step(16.0, 34.0, most)
    };
    let part = rect(bounds(w, h, |i| diff[i] > 16.0)?);
    let mask = alpha(w, h, near)?;
    // both pictures have the same size, or the eyes would be somewhere else
    let shut = if (shut.width(), shut.height()) == (open.width(), open.height()) { shut.clone() } else { drawn(open.width(), open.height(), |c| { c.draw_image_rect_with_sampling_options(shut, None, Rect::from_iwh(open.width(), open.height()), soft(), &Paint::default()); })? };
    cut(&shut, &mask, part)
}

type Seen = Arc<OnceLock<Option<Arc<Plate>>>>;

/// The plates that were needed lately, for all threads that draw.
pub struct Album {
    files: Arc<dyn Files>,
    seen: Mutex<HashMap<String, (Seen, Instant)>>,
    reels: Mutex<HashMap<String, (Option<Arc<Vec<usize>>>, Instant)>>,
}

/// What was not there may be painted by now.
const AGAIN: Duration = Duration::from_secs(2);

/// Pages of a comic need the most: two with five panels.
const KEEP: usize = 620 << 20;

impl Album {
    pub fn new(files: Arc<dyn Files>) -> Self {
        Self { files, seen: Mutex::default(), reels: Mutex::default() }
    }

    /// Forgets the plates; the next film reads its own again.
    pub fn clear(&self) {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.reels.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// The first of these pictures that is painted. One that was shown already comes before all others:
    /// so nobody looks for the missing ones again and again.
    pub fn first(&self, folder: &str, files: &[String]) -> Option<(String, Arc<Plate>)> {
        let known = {
            let all = self.seen.lock().unwrap_or_else(|e| e.into_inner());
            files.iter().find(|f| all.get(&format!("{folder}/{f}")).is_some_and(|(s, _)| matches!(s.get(), Some(Some(_))))).cloned()
        };
        known.iter().chain(files).find_map(|f| Some((f.clone(), self.get(folder, f)?)))
    }

    /// The list of the drawings of a movement: which one is seen, moment after moment.
    pub fn reel(&self, folder: &str, list: &str) -> Option<Arc<Vec<usize>>> {
        let name = format!("{folder}/{list}");
        let mut all = self.reels.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((reel, at)) = all.get(&name)
            && (reel.is_some() || at.elapsed() < AGAIN)
        {
            return reel.clone();
        }
        let text = self.files.read(&name).unwrap_or_else(|e| { log::warn!("{e:#}"); None });
        let reel = text.map(|t| String::from_utf8_lossy(&t).split_whitespace().filter_map(|n| n.parse().ok()).collect::<Vec<usize>>()).filter(|r| !r.is_empty()).map(Arc::new);
        all.insert(name, (reel.clone(), Instant::now()));
        reel
    }

    pub fn get(&self, folder: &str, file: &str) -> Option<Arc<Plate>> {
        let name = format!("{folder}/{file}");
        let now = Instant::now();
        let slot = {
            let mut all = self.seen.lock().unwrap_or_else(|e| e.into_inner());
            if all.get(&name).is_some_and(|(s, at)| matches!(s.get(), Some(None)) && at.elapsed() > AGAIN) {
                all.remove(&name);
            }
            let e = all.entry(name.clone()).or_insert_with(|| (Seen::default(), now));
            if !matches!(e.0.get(), Some(None)) {
                e.1 = now;
            }
            e.0.clone()
        };
        let mut new = false;
        let plate = slot.get_or_init(|| { new = true; self.load(folder, file) }).clone();
        if new {
            self.tidy();
        }
        plate
    }

    fn load(&self, folder: &str, file: &str) -> Option<Arc<Plate>> {
        let read = |f: &str| self.files.read(&format!("{folder}/{f}")).unwrap_or_else(|e| { log::warn!("{e:#}"); None });
        let picture = read(file)?;
        Plate::new(&picture, read(&figure(file)).as_deref(), read(&shut(file)).as_deref()).map(Arc::new)
    }

    fn tidy(&self) {
        let mut all = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        let size = |s: &Seen| s.get().and_then(Option::as_ref).map_or(0, |p| p.bytes());
        while all.len() > 2 && all.values().map(|v| size(&v.0)).sum::<usize>() > KEEP {
            let Some(old) = all.iter().filter(|(_, v)| size(&v.0) > 0).min_by_key(|(_, v)| v.1).map(|(k, _)| k.clone()) else { return };
            all.remove(&old);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A grey field with somebody red in the middle, and the mask.
    pub fn example(w: i32, h: i32) -> (Vec<u8>, Vec<u8>) {
        let body = Rect::from_ltrb(w as f32 * 0.4, h as f32 * 0.3, w as f32 * 0.6, h as f32);
        let one = |back: u32, front: u32| {
            let i = drawn(w, h, |c| {
                c.clear(skia_safe::Color::from(back));
                let mut p = Paint::default();
                p.set_color(skia_safe::Color::from(front));
                c.draw_rect(body, &p);
            });
            i.unwrap().encode(None, skia_safe::EncodedImageFormat::PNG, 100).unwrap().as_bytes().to_vec()
        };
        (one(0xff808080, 0xffd02020), one(0xff000000, 0xffffffff))
    }

    #[test]
    fn the_figure_leaves_no_hole() {
        let (picture, mask) = example(360, 640);
        let p = Plate::new(&picture, Some(&mask), None).unwrap();
        let (px, x, y) = (points(&p.back, 360, 640).unwrap(), 180, 480);
        let i = (y * 360 + x) * 4;
        assert!((px[i] as i32 - 128).abs() < 6 && (px[i + 1] as i32 - 128).abs() < 6, "{:?}", &px[i..i + 4]);
        let (f, r) = p.figure.as_ref().unwrap();
        assert!((r.left - 144.0).abs() < 8.0 && (r.top - 192.0).abs() < 8.0 && r.bottom == 640.0, "{r:?}");
        let px = points(f, f.width(), f.height()).unwrap();
        let m = ((f.height() / 2 * f.width() + f.width() / 2) * 4) as usize;
        assert!(px[m] > 190 && px[m + 1] < 60 && px[m + 3] == 255);
        assert!((p.face.center_x() - 0.5).abs() < 0.03 && p.face.top < 0.32 && p.face.bottom < 0.5, "{:?}", p.face);
    }

    #[test]
    fn what_the_mask_is_not_sure_of_stays_where_it_is() {
        let (picture, _) = example(360, 640);
        // a mask that is a little grey everywhere, and sure of nobody below the middle
        let mask = drawn(360, 640, |c| {
            c.clear(skia_safe::Color::from(0xff303030));
            let mut p = Paint::default();
            p.set_color(skia_safe::Color::WHITE);
            c.draw_rect(Rect::from_ltrb(144.0, 192.0, 216.0, 320.0), &p);
        });
        let p = Plate::new(&picture, Some(mask.unwrap().encode(None, skia_safe::EncodedImageFormat::PNG, 100).unwrap().as_bytes()), None).unwrap();
        let px = points(&p.back, 360, 640).unwrap();
        let at = |x: usize, y: usize| px[(y * 360 + x) * 4];
        assert!(at(180, 500) > 190 && at(180, 250) < 175, "{} {}", at(180, 500), at(180, 250));
        assert!(p.body.bottom < 0.55);
    }

    #[test]
    fn only_the_eyes_close() {
        let (a, _) = example(360, 640);
        let with = |r: Rect, c: u32| {
            let i = Image::from_encoded(Data::new_copy(&a)).unwrap();
            let i = drawn(360, 640, |cv| {
                cv.draw_image(&i, (0, 0), None);
                let mut p = Paint::default();
                p.set_color(skia_safe::Color::from(c));
                cv.draw_rect(r, &p);
            });
            i.unwrap().encode(None, skia_safe::EncodedImageFormat::PNG, 100).unwrap().as_bytes().to_vec()
        };
        let p = Plate::new(&a, None, Some(&with(Rect::from_xywh(160.0, 230.0, 40.0, 12.0), 0xff101010))).unwrap();
        let r = p.lids.unwrap().1;
        assert!(r.width() < 80.0 && r.height() < 50.0 && (r.left..r.right).contains(&180.0) && (r.top..r.bottom).contains(&236.0), "{r:?}");
        // another picture is no blink
        assert!(Plate::new(&a, None, Some(&with(Rect::from_wh(360.0, 300.0), 0xff101010))).unwrap().lids.is_none());
        assert!(Plate::new(b"no picture", None, None).is_none());
    }
}
