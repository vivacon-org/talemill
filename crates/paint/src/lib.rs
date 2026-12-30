//! The third drawing engine: it films pictures that a painter (the port "Painter") has made. It never
//! starts the painter itself: what is not painted yet is drawn by the flat engine, with a small sign.
mod acting;
mod air;
mod anime;
mod comic;
mod plate;

use anyhow::{Context, Result};
use plate::{Album, Plate, soft};
use skia_safe::{AlphaType, Canvas, ColorType, Data, Image, ImageInfo, Paint, Rect, images, surfaces};
use std::sync::Arc;
use studio_art::gfx::{Face, Pen};
use studio_art::theatre::{Over, Theatre};
use studio_art::widgets::TEXTY;
use studio_art3d::Both;
use studio_domain::painting::{RATE, choices, drawing, folder, moves};
use studio_domain::ports::{Artist, Files, Frame};
use studio_domain::script::Args;
use studio_domain::shots::{Shot, is_painted, is_painted_scene, shots};
use studio_domain::storyboard::{Aspect, Scene, Storyboard};
use studio_domain::style::Style;

type Boxes = Vec<(String, [f32; 4])>;

/// All engines as one: a style of the painter is filmed here, every other one goes on to the next.
pub struct Painting {
    other: Both,
    album: Album,
}

impl Painting {
    pub fn new(other: Both, files: Arc<dyn Files>) -> Self {
        Self { other, album: Album::new(files) }
    }
}

/// What is needed to draw one moment.
pub(crate) struct Film<'a> {
    pub b: &'a Storyboard,
    pub shots: Vec<Shot>,
    pub aspect: Aspect,
    pub scale: f32,
    /// When the words begin.
    pub words: Vec<f32>,
    folder: Option<String>,
    engine: &'a Painting,
}

fn info(w: i32, h: i32) -> ImageInfo {
    ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Premul, None)
}

/// Even sizes, as video needs.
fn pixels(aspect: Aspect, scale: f32) -> (i32, i32) {
    let (w, h) = aspect.size();
    (((w as f32 * scale) as i32) & !1, ((h as f32 * scale) as i32) & !1)
}

/// Which moment of a movement is seen. In a long shot it takes longer, but nobody shall move as under
/// water: then its end stays.
fn moment(age: f32, long: f32, moments: usize) -> usize {
    let rate = (moments as f32 / long.max(0.1)).clamp(RATE * 0.7, RATE);
    ((age * rate + 0.01).max(0.0) as usize).min(moments.saturating_sub(1))
}

impl<'a> Film<'a> {
    fn new(engine: &'a Painting, b: &'a Storyboard, aspect: Aspect, scale: f32) -> Self {
        Self { b, shots: shots(b), aspect, scale, words: b.words.iter().map(|w| w.start - 0.1).collect(), folder: folder(b), engine }
    }
    fn flat(&self) -> &Theatre {
        self.engine.other.flat()
    }
    /// The stage, in its own units.
    pub fn size(&self) -> (f32, f32) {
        let (w, h) = self.aspect.size();
        (w as f32, h as f32)
    }
    /// The shot at a time, if this moment is painted at all.
    fn at(&self, t: f32) -> Option<usize> {
        let scene = self.b.scenes.iter().rposition(|s| s.start <= t).unwrap_or(0);
        self.shots.iter().rposition(|s| s.start <= t + 0.001).filter(|i| self.shots[*i].scene == scene)
    }
    /// The painted picture of a shot, and its name.
    fn painted(&self, i: usize) -> Option<(String, Arc<Plate>)> {
        self.engine.album.first(self.folder.as_deref()?, &choices(self.b, &self.shots[i], self.aspect).map(|o| o.file))
    }
    pub fn plate(&self, i: usize) -> Option<Arc<Plate>> {
        self.painted(i).map(|p| p.1)
    }
    /// The people of this film move; those of the other one are filmed as they always were.
    pub fn lively(&self) -> bool {
        self.b.style.moves > 0
    }
    /// The drawings of a shot in which people really move: the name of the list, and what it says.
    pub fn reel(&self, i: usize) -> Option<(String, Arc<Vec<usize>>)> {
        if !self.lively() {
            return None;
        }
        let list = moves(&self.painted(i)?.0, self.shots[i].act);
        let shown = self.engine.album.reel(self.folder.as_deref()?, &list)?;
        Some((list, shown))
    }
    /// The drawing that is seen now.
    pub fn drawing(&self, i: usize, t: f32) -> Option<Arc<Plate>> {
        let (list, shown) = self.reel(i)?;
        let s = &self.shots[i];
        self.engine.album.get(self.folder.as_deref()?, &drawing(&list, shown[moment(t - s.start, s.end - s.start, shown.len())]))
    }
    /// The camera of the script shakes now.
    pub fn shaken(&self, t: f32) -> bool {
        self.b.scenes.iter().any(|s| s.start <= t && t < s.end && s.camera.iter().any(|k| k.args.contains_key("shake") && (0.0..0.45).contains(&(t - k.at))))
    }
    /// Something drawn as a picture of its own.
    pub fn picture(&self, f: impl FnOnce(&Pen)) -> Option<Image> {
        let (w, h) = pixels(self.aspect, self.scale);
        let mut s = surfaces::raster(&info(w, h), None, None)?;
        s.canvas().scale((self.scale, self.scale));
        self.flat().with_pen(s.canvas(), &self.b.style, 0.0, f);
        Some(s.image_snapshot())
    }
    /// The scene as the flat engine draws it, where the painted picture is missing.
    pub fn stand_in(&self, g: &Pen, i: usize, t: f32, r: Rect) {
        let (w, h) = pixels(self.aspect, self.scale);
        let mut px = vec![0u8; (w * h * 4) as usize];
        let Ok(_) = self.flat().over(self.b, self.aspect, t, self.scale, &mut px, Over::Scene(self.shots[i].scene)) else { return };
        let Some(image) = images::raster_from_data(&info(w, h), Data::new_copy(&px), (w * 4) as usize) else { return };
        // the middle of it, as large as the place
        let k = (r.width() / w as f32).max(r.height() / h as f32);
        let (pw, ph) = (r.width() / k, r.height() / k);
        let from = Rect::from_xywh((w as f32 - pw) / 2.0, ((h as f32 - ph) * 0.45).max(0.0), pw, ph);
        g.c.draw_image_rect_with_sampling_options(&image, Some((&from, skia_safe::canvas::SrcRectConstraint::Fast)), r, soft(), &Paint::default());
        if self.folder.is_some() {
            let size = (r.width() * 0.036).max(26.0);
            g.words("not painted yet", r.left + r.width() * 0.5, r.top + size * 2.4, g.font(Face::Body, size), 0xffffff, 0x2b2126, size * 0.24);
        }
    }
}

/// Only writing, at places of the screen: nobody of the painted people stands where the script has them.
fn cards(b: &Storyboard, i: usize, shots: &[Shot]) -> Storyboard {
    let mut sc = Scene { camera: vec![], ..b.scenes[i].clone() };
    sc.actors.retain(|a| TEXTY.contains(&a.kind.as_str()) || matches!(a.kind.as_str(), "confetti" | "money"));
    for a in &mut sc.actors {
        // a sign belongs to its picture; with the next one it goes, if it could be read
        if let Some(s) = shots.iter().rev().find(|s| s.start <= a.enter + 0.05) {
            let end = s.end.max(a.enter + 1.5);
            if end < sc.end - 0.05 && a.exit.is_none_or(|e| e > end) {
                a.exit = Some(end);
                a.exit_args = [("cut".to_string(), "1".to_string())].into();
            }
        }
        if a.args.remove("on").is_some() || a.kind == "bubble" {
            a.args.insert("at".into(), "c.top".into());
            for k in ["dx", "dy", "to"] {
                a.args.remove(k);
            }
        }
    }
    Storyboard { style: b.style.clone(), scenes: vec![sc], meta: b.meta.clone(), ..Default::default() }
}

/// How far a card must go so that it does not lie on a face: beside it, above it or below it.
fn aside(card: Rect, face: Rect, (w, h): (f32, f32)) -> (f32, f32) {
    const GAP: f32 = 18.0;
    let near = Rect::from_ltrb(face.left - GAP, face.top - GAP, face.right + GAP, face.bottom + GAP);
    if card.is_empty() || !card.intersects(near) {
        return (0.0, 0.0);
    }
    let tall = h > w;
    // captions are at the bottom of the tall film
    let (top, bottom, side) = (h * 0.035, h * if tall { 0.715 } else { 0.95 }, w * 0.02);
    let up = near.top - card.bottom;
    let (left, right) = (near.left - card.right, near.right - card.left);
    let ways = [
        ((right, 0.0), !tall && card.right + right <= w - side),
        ((left, 0.0), !tall && card.left + left >= side),
        ((0.0, up), card.top + up >= top),
        ((0.0, near.bottom - card.top), near.bottom + card.height() <= bottom),
    ];
    if let Some((way, _)) = ways.into_iter().find(|w| w.1) {
        return way;
    }
    // the face is everywhere: then where it hides the least of it, and better the hair than the mouth
    let hides = |(dx, dy): (f32, f32)| {
        let mut r = card.with_offset((dx, dy));
        if r.intersect(face) { r.width() * r.height() } else { 0.0 }
    };
    let mut ways = vec![((0.0, top - card.top), 1.0), ((0.0, bottom - card.bottom), 3.0)];
    if !tall {
        ways.extend([((w - side - card.right, 0.0), 1.0), ((side - card.left, 0.0), 1.0)]);
    }
    ways.into_iter().min_by(|a, b| (hides(a.0) * a.1).total_cmp(&(hides(b.0) * b.1))).map_or((0.0, 0.0), |w| w.0)
}

impl Painting {
    /// The cards of a shot, moved away from its face.
    fn cards(&self, f: &Film, i: usize) -> Storyboard {
        let (b, s) = (f.b, &f.shots[i]);
        let comic = b.style.staging == "comic";
        let mut out = if comic { cards(b, s.scene, &comic::told(f)) } else { cards(b, s.scene, &f.shots) };
        let face = if comic { comic::face(f, i) } else { anime::face(f, i) };
        let Some(face) = face else { return out };
        const SMALL: f32 = 0.1;
        let (w, h) = pixels(f.aspect, SMALL);
        let mut px = vec![0u8; (w * h * 4) as usize];
        for n in 0..out.scenes[0].actors.len() {
            let a = &out.scenes[0].actors[n];
            // where it is when it has come to rest
            let at = a.exit.unwrap_or(s.end).min(s.end) - 0.03;
            if !TEXTY.contains(&a.kind.as_str()) || a.enter > at || a.exit.is_some_and(|e| e < s.start) {
                continue;
            }
            let id = format!("/{}", a.id);
            let boxes = self.other.flat().over(&out, f.aspect, at, SMALL, &mut px, Over::Cards { scene: 0, thumb: false }).unwrap_or_default();
            let Some((_, r)) = boxes.into_iter().find(|(name, _)| name.ends_with(&id) || *name == a.id) else { continue };
            let (dx, dy) = aside(Rect::from_ltrb(r[0], r[1], r[2], r[3]), face, f.size());
            let args = &mut out.scenes[0].actors[n].args;
            for (k, d) in [("dx", dx), ("dy", dy)] {
                if d != 0.0 {
                    let was = args.get(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                    args.insert(k.into(), format!("{:.0}", was + d));
                }
            }
        }
        out
    }

    fn surface(&self, px: &mut [u8], (w, h): (i32, i32), scale: f32, draw: impl FnOnce(&Canvas)) -> Result<()> {
        let mut s = surfaces::wrap_pixels(&info(w, h), px, (w * 4) as usize, None).context("surface")?;
        s.canvas().scale((scale, scale));
        draw(s.canvas());
        Ok(())
    }

    fn whole(&self, b: &Storyboard, aspect: Aspect, t: f32, scale: f32, paint: bool) -> Result<Frame> {
        let (f, (w, h)) = (Film::new(self, b, aspect, scale), pixels(aspect, scale));
        let flat = self.other.flat();
        let scene = b.scenes.iter().rposition(|s| s.start <= t).unwrap_or(0);
        let mut px = vec![255u8; (w * h * 4) as usize];
        let mut boxes: Boxes = vec![];
        match f.at(t).filter(|_| is_painted_scene(&b.scenes[scene])) {
            None => boxes.extend(flat.over(b, aspect, t, scale, &mut px, Over::Scene(scene))?),
            Some(i) => {
                if paint {
                    self.surface(&mut px, (w, h), scale, |c| {
                        flat.with_pen(c, &b.style, t, |g| if b.style.staging == "comic" { comic::film(g, &f, i, t) } else { anime::film(g, &f, i, t) });
                    })?;
                }
                let (sw, sh) = f.size();
                // the review asks whether there is anything to see
                boxes.push(("picture".into(), [0.0, 0.0, sw, sh]));
                boxes.extend(flat.over(&self.cards(&f, i), aspect, t, scale, &mut px, Over::Cards { scene: 0, thumb: false })?);
            }
        }
        boxes.extend(flat.over(b, aspect, t, scale, &mut px, Over::Captions)?);
        Ok(Frame { width: w, height: h, rgba: px, boxes })
    }

    /// The strongest picture with big words.
    fn poster(&self, b: &Storyboard, aspect: Aspect, scale: f32) -> Result<Option<Frame>> {
        let (t, text) = b.thumb();
        let f = Film::new(self, b, aspect, scale);
        let Some(p) = f.at(t).and_then(|i| f.plate(i)) else { return Ok(None) };
        let ((w, h), size) = (pixels(aspect, scale), f.size());
        let view = anime::View { x: (p.body.center_x() + p.face.center_x()) / 2.0, y: 0.5, zoom: 1.04 };
        let m = view.matrix((p.w, p.h), size);
        let mut px = vec![255u8; (w * h * 4) as usize];
        self.surface(&mut px, (w, h), scale, |c| {
            c.concat(&m);
            c.draw_image_rect_with_sampling_options(&p.back, None, Rect::from_wh(p.w, p.h), soft(), &Paint::default());
            if let Some(figure) = &p.figure {
                Plate::lay(c, figure);
            }
        })?;
        // a whole sentence is too small to read
        let title = if b.title.split_whitespace().count() <= 5 { b.title.as_str() } else { "" };
        let text = if text.is_empty() { title } else { text.as_str() };
        if !text.is_empty() {
            let r = m.map_rect(Rect::from_ltrb(p.face.left * p.w, p.face.top * p.h, p.face.right * p.w, p.face.bottom * p.h)).0;
            self.other.flat().over(b, aspect, t, scale, &mut px, Over::Title { text, faces: &[[r.left, r.top, r.right, r.bottom]] })?;
        }
        Ok(Some(Frame { width: w, height: h, rgba: px, boxes: vec![] }))
    }
}

impl Artist for Painting {
    fn rest(&self) {
        self.other.rest();
        self.album.clear();
    }
    fn frame(&self, b: &Storyboard, aspect: Aspect, t: f32, scale: f32) -> Result<Frame> {
        if !is_painted(&b.style) || b.scenes.is_empty() {
            return self.other.frame(b, aspect, t, scale);
        }
        self.whole(b, aspect, t, scale, true)
    }
    fn boxes(&self, b: &Storyboard, aspect: Aspect, t: f32) -> Result<Boxes> {
        if !is_painted(&b.style) || b.scenes.is_empty() {
            return self.other.boxes(b, aspect, t);
        }
        Ok(self.whole(b, aspect, t, 0.1, false)?.boxes)
    }
    fn ready(&self, style: &Style) -> Result<()> {
        self.other.ready(style)
    }
    fn vocabulary(&self) -> (Vec<String>, Vec<String>) {
        self.other.vocabulary()
    }
    fn thumbnail(&self, b: &Storyboard, aspect: Aspect, scale: f32) -> Result<Frame> {
        match is_painted(&b.style).then(|| self.poster(b, aspect, scale)).transpose()?.flatten() {
            Some(f) => Ok(f),
            None => self.other.thumbnail(b, aspect, scale),
        }
    }
    fn portrait(&self, kind: &str, args: &Args, style: &Style, size: u32) -> Result<Vec<u8>> {
        self.other.portrait(kind, args, style, size)
    }
    fn jpeg(&self, f: &Frame, quality: u32) -> Result<Vec<u8>> {
        self.other.jpeg(f, quality)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_goes_away_from_the_face() {
        let (tall, wide) = ((1080.0, 1920.0), (1920.0, 1080.0));
        let r = Rect::from_ltrb;
        let card = r(400.0, 330.0, 680.0, 560.0);
        assert_eq!(aside(card, r(300.0, 900.0, 700.0, 1300.0), tall), (0.0, 0.0));
        // there is room above the head, or else below the chin
        for (face, up) in [(r(300.0, 420.0, 700.0, 900.0), true), (r(250.0, 60.0, 800.0, 1000.0), false)] {
            let (dx, dy) = aside(card, face, tall);
            let new = card.with_offset((dx, dy));
            assert!(!new.intersects(face) && dx == 0.0 && (dy < 0.0) == up && new.top > 60.0 && new.bottom < 1380.0, "{new:?}");
        }
        // a wide film has room at the sides
        let card = r(820.0, 200.0, 1100.0, 430.0);
        let new = card.with_offset(aside(card, r(800.0, 100.0, 1150.0, 600.0), wide));
        assert!(new.left > 1150.0 && new.top == 200.0, "{new:?}");
        // no room at all: it stays in the picture
        let new = r(400.0, 330.0, 680.0, 560.0).with_offset(aside(r(400.0, 330.0, 680.0, 560.0), r(0.0, 0.0, 1080.0, 1500.0), tall));
        assert!(new.top > 0.0 && new.bottom < 400.0);
        // a wide film has a little too less room at the side: still better than on the forehead
        let card = r(640.0, 60.0, 1260.0, 240.0);
        let new = card.with_offset(aside(card, r(600.0, 40.0, 1290.0, 1060.0), wide));
        assert!(new.left > 1240.0 && new.right < 1900.0, "{new:?}");
    }

    #[test]
    fn a_movement_fills_its_shot() {
        // a short shot sees only its beginning, in its own time
        assert_eq!([0.0, 0.13, 1.0, 1.49].map(|t| moment(t, 1.5, 17)), [0, 1, 8, 11]);
        // a longer one sees all of it, a little slower
        assert_eq!([0.0, 1.3, 2.59].map(|t| moment(t, 2.6, 17)), [0, 8, 16]);
        // and then the end stays
        assert_eq!([2.0, 3.1, 5.0].map(|t| moment(t, 5.5, 17)), [11, 16, 16]);
    }

    #[test]
    fn a_sign_goes_with_its_picture() {
        use studio_domain::storyboard::ActorTrack;
        let sign = |enter: f32| ActorTrack { id: "y".into(), kind: "year".into(), enter, ..Default::default() };
        let shot = |start: f32, end: f32| Shot { start, end, ..Default::default() };
        let b = Storyboard { scenes: vec![Scene { end: 12.0, actors: vec![sign(1.0), sign(3.5), sign(9.0)], ..Default::default() }], ..Default::default() };
        let out = cards(&b, 0, &[shot(0.0, 4.0), shot(4.0, 8.0), shot(8.0, 12.0)]);
        // the second one came too late to be read, so it stays a little longer
        assert_eq!(out.scenes[0].actors.iter().map(|a| a.exit).collect::<Vec<_>>(), [Some(4.0), Some(5.0), None]);
    }
}
