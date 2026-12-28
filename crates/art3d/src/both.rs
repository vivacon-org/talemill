//! Both engines as one: every storyboard goes to the engine that its style asks for.
use crate::build::{Build, Scene as Room, around, turn, v};
use crate::gpu::{Gpu, Look, Quality};
use crate::things::Things;
use crate::toy::Person;
use crate::{acting, beasts, camera, crowd, cuts, dress, places};
use anyhow::{Result, anyhow};
use glam::Vec3;
use std::path::Path;
use std::sync::OnceLock;
use studio_art::Theatre;
use studio_art::stage::Stage;
use studio_art::theatre::Over;
use studio_domain::ports::{Artist, Frame};
use studio_domain::script::Args;
use studio_domain::sky;
use studio_domain::storyboard::{Aspect, Scene, Storyboard};
use studio_domain::style::Style;

type Boxes = Vec<(String, [f32; 4])>;

pub struct Both {
    flat: Theatre,
    things: Things,
    /// Looked for when the first 3D picture is wanted; without a graphics chip the reason stays here.
    gpu: OnceLock<std::result::Result<Gpu, String>>,
    /// Is there a chip at all? Known long before the first picture.
    chip: OnceLock<std::result::Result<(), String>>,
    quality: Option<Quality>,
}

impl Both {
    pub fn new(flat: Theatre, root: &Path) -> Result<Self> {
        Ok(Self { flat, things: Things::load(root)?, gpu: OnceLock::new(), chip: OnceLock::new(), quality: None })
    }
    /// The flat engine, for whoever draws over its pictures.
    pub fn flat(&self) -> &Theatre {
        &self.flat
    }
    /// Fixes what a picture may cost. Without this small pictures are drawn faster than large ones.
    pub fn with_quality(self, q: Quality) -> Self {
        Self { quality: Some(q), ..self }
    }
    pub fn gpu(&self) -> Result<&Gpu> {
        self.gpu.get_or_init(|| Gpu::new().map_err(|e| e.to_string())).as_ref().map_err(|e| anyhow!("{e}"))
    }

    /// The shapes, lights and camera of a scene, and what lies where on the stage.
    pub fn room(&self, style: &Style, sc: &Scene, aspect: Aspect, t: f32, thumb: bool) -> (Room, Boxes) {
        let st = Stage::new(aspect);
        let mut b3 = Build::new();
        let (l, r) = acting::width(&st, sc);
        // the camera of the drawn look is nearer: furniture in front goes further aside
        let more = if drawn(style) { 1.6 } else { 0.0 };
        places::build(&mut b3, &sc.bg, &sc.args, st.tall(), t, if l < 0.0 && r < 0.0 { (l, r) } else { (l + more, r + more) });
        if drawn(style) {
            b3.scene.look = Look::Drawn;
            dress::dress(&mut b3, &sc.bg, &sc.args, st.tall(), t, style);
        }
        b3.next();
        let first = b3.bodies();
        let mut shot = acting::camera(&st, sc, t);
        if thumb {
            // a little closer, like the flat engine
            let (cx, cy) = (st.w / 2.0, st.h * if st.tall() { 0.43 } else { 0.5 });
            (shot.dx, shot.dy) = (1.12 * shot.dx + 0.12 * (cx - st.w * 0.5), 1.12 * shot.dy + 0.12 * (cy - st.h * 0.62));
            shot.zoom *= 1.12;
        }
        camera::aim(&mut b3.scene.view, aspect, &shot, t);
        let mut boxes = vec![];
        for p in acting::on_stage(&st, sc, t, &|k| self.size(k)) {
            let from = b3.scene.shapes.len();
            let (sx, sy) = p.scale;
            let place = v(p.x / 100.0, -p.y / 100.0, p.z);
            b3.at(place, turn(0.0, 0.0, -p.turned), v(sx, sy, (sx.abs() * sy).sqrt()), |b3| self.actor(b3, style, &p));
            if let Some(r) = seen(&b3.scene, from, aspect) {
                boxes.push((format!("actor/{}", p.track.id), r));
            }
        }
        if drawn(style) {
            dress::finish(&mut b3, first);
        }
        (b3.scene, boxes)
    }

    fn size(&self, kind: &str) -> Option<(f32, f32)> {
        match beasts::name(kind) {
            Some(n) => Some((beasts::tall(n) * beasts::size(kind) * 45.0, beasts::tall(n) * beasts::size(kind) * 100.0)),
            None => self.things.size(kind),
        }
    }

    fn actor(&self, b: &mut Build, style: &Style, p: &acting::Placed) {
        let (kind, s) = (p.track.kind.as_str(), &p.state);
        let held = |k: &str| Some(s.s(k, "")).filter(|v| !matches!(*v, "" | "0" | "none" | "off")).map(str::to_string);
        match kind {
            "person" => {
                let who = Person::new(s);
                let hands = if drawn(style) { who.draw_slim(b) } else { who.draw(b) };
                if let Some(k) = held("hold") {
                    self.things.hold(b, &self.flat, style, hands.right, &k, s.f("holds", 0.5), s.f("holdrot", 0.0));
                }
                if let Some(k) = held("holdl") {
                    self.things.hold(b, &self.flat, style, hands.left, &k, 0.5, 0.0);
                }
            }
            "crowd" => crowd::draw(b, s),
            // an animal in the air is a sign, not an animal
            _ => match beasts::name(kind).filter(|_| p.y > -60.0 && !s.has("on") || acting::alive(kind)) {
                Some(n) => {
                    b.at(Vec3::ZERO, turn(0.0, 0.0, 0.0), Vec3::splat(beasts::size(kind)), |b| beasts::draw(b, n, s));
                    if let Some(k) = held("hold") {
                        let hand = b.place() * glam::Affine3A::from_translation(v(0.75, 1.25, 0.6));
                        self.things.hold(b, &self.flat, style, hand, &k, s.f("holds", 0.4), 0.0);
                    }
                }
                None => {
                    // on the ground it stands still, in the air it turns slowly
                    let away = if p.y > -60.0 { if p.x > 60.0 { -14.0 } else { 14.0 } } else { (s.now * 0.9 + (s.seed % 7) as f32).sin() * 16.0 };
                    self.things.stand(b, &self.flat, style, kind, s, away);
                }
            },
        }
    }

    /// A storyboard of this scene only, with its people near enough. Both engines draw the same one, so speech bubbles stay at their heads.
    fn near(&self, b: &Storyboard, i: usize, aspect: Aspect) -> Storyboard {
        let (st, sc) = (Stage::new(aspect), &b.scenes[i]);
        let sc = if drawn(&b.style) { acting::framed(&st, sc, &|k| self.size(k), b.style.close) } else { acting::nearer(&st, sc) };
        // the flat engine has people of its own for "anime", with other heads and another camera
        let style = Style { figure: "chibi".into(), ..b.style.clone() };
        Storyboard { style, scenes: vec![sc], ..Default::default() }
    }

    /// One scene without captions, and what lies where. Without "paint" only the second is right, but it costs almost nothing.
    fn scene(&self, b: &Storyboard, i: usize, aspect: Aspect, t: f32, scale: f32, paint: bool) -> Result<(Vec<u8>, Boxes)> {
        let (w, h) = pixels(aspect, scale);
        let mut px = vec![255u8; w * h * 4];
        if flat_place(&b.scenes[i].bg) {
            let boxes = self.flat.over(b, aspect, t, scale, &mut px, Over::Scene(i))?;
            return Ok((px, boxes));
        }
        let one = self.near(b, i, aspect);
        let (room, mut boxes) = self.room(&b.style, &one.scenes[0], aspect, t, false);
        if paint {
            px = self.gpu()?.draw(&room, w as u32, h as u32, self.quality.unwrap_or(Quality::at(scale)))?.rgba;
        }
        boxes.extend(self.flat.over(&one, aspect, t, scale, &mut px, Over::Cards { scene: 0, thumb: false })?);
        Ok((px, boxes))
    }

    fn whole(&self, b: &Storyboard, aspect: Aspect, t: f32, scale: f32, paint: bool) -> Result<Frame> {
        let i = b.scenes.iter().rposition(|s| s.start <= t).unwrap_or(0);
        let (w, h) = pixels(aspect, scale);
        let (mut px, mut boxes) = self.scene(b, i, aspect, t, scale, paint)?;
        let (sc, k) = (&b.scenes[i], (t - b.scenes[i].start) / cuts::LONG);
        if i > 0 && k < 1.0 && matches!(sc.transition.as_str(), "slide" | "whip" | "iris" | "tear") {
            if paint {
                let old = self.scene(b, i - 1, aspect, t, scale, true)?.0;
                px = cuts::cut(&sc.transition, &old, px, w, h, k);
            }
            // nothing is where it belongs yet
            boxes.clear();
        }
        boxes.extend(self.flat.over(b, aspect, t, scale, &mut px, Over::Captions)?);
        Ok(Frame { width: w as i32, height: h as i32, rgba: px, boxes })
    }
}

/// Places that explain something are drawings; they stay flat.
fn flat_place(bg: &str) -> bool {
    sky::is_drawing(bg) || matches!(bg, "photo" | "chat")
}
fn pixels(aspect: Aspect, scale: f32) -> (usize, usize) {
    let (w, h) = aspect.size();
    // even sizes, as video needs
    ((w as f32 * scale) as usize & !1, (h as f32 * scale) as usize & !1)
}
/// The drawn look: slim people, flat light, lines. Without it everybody is a toy.
fn drawn(s: &Style) -> bool {
    s.figure == "anime"
}
fn is_3d(s: &Style) -> bool {
    s.engine == "3d"
}

/// The box on the stage around all shapes from this one on.
fn seen(scene: &Room, from: usize, aspect: Aspect) -> Option<[f32; 4]> {
    let mut all: Option<[f32; 4]> = None;
    for s in &scene.shapes[from..] {
        if s.i[1] != 0 {
            continue;
        }
        let (m, h) = around(s);
        let (x, y) = camera::seen_at(&scene.view, aspect, m);
        let k = (camera::seen_at(&scene.view, aspect, m + Vec3::X).0 - x).abs();
        let r = [x - h.x * k, y - h.y * k, x + h.x * k, y + h.y * k];
        all = Some(all.map_or(r, |a| [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[2]), a[3].max(r[3])]));
    }
    all
}

impl Artist for Both {
    fn rest(&self) {
        self.flat.rest();
        self.things.clear();
    }

    fn frame(&self, b: &Storyboard, aspect: Aspect, t: f32, scale: f32) -> Result<Frame> {
        if !is_3d(&b.style) || b.scenes.is_empty() {
            return self.flat.frame(b, aspect, t, scale);
        }
        self.whole(b, aspect, t, scale, true)
    }

    fn boxes(&self, b: &Storyboard, aspect: Aspect, t: f32) -> Result<Boxes> {
        if !is_3d(&b.style) || b.scenes.is_empty() {
            return self.flat.boxes(b, aspect, t);
        }
        Ok(self.whole(b, aspect, t, 0.1, false)?.boxes)
    }

    fn ready(&self, style: &Style) -> Result<()> {
        if !is_3d(style) {
            return Ok(());
        }
        if let Some(g) = self.gpu.get() {
            return g.as_ref().map(|_| ()).map_err(|e| anyhow!("{e}"));
        }
        self.chip.get_or_init(|| Gpu::there().map_err(|e| e.to_string())).clone().map_err(|e| anyhow!("{e}"))
    }

    fn vocabulary(&self) -> (Vec<String>, Vec<String>) {
        self.flat.vocabulary()
    }

    fn thumbnail(&self, b: &Storyboard, aspect: Aspect, scale: f32) -> Result<Frame> {
        let (t, text) = b.thumb();
        let i = b.scenes.iter().rposition(|s| s.start <= t).unwrap_or(0);
        if !is_3d(&b.style) || b.scenes.get(i).is_none_or(|s| flat_place(&s.bg)) {
            return self.flat.thumbnail(b, aspect, scale);
        }
        let (w, h) = pixels(aspect, scale);
        let one = self.near(b, i, aspect);
        let (room, boxes) = self.room(&b.style, &one.scenes[0], aspect, t, true);
        let mut px = self.gpu()?.draw(&room, w as u32, h as u32, self.quality.unwrap_or(Quality::FULL))?.rgba;
        self.flat.over(&one, aspect, t, scale, &mut px, Over::Cards { scene: 0, thumb: true })?;
        // a whole sentence is too small to read
        let title = if b.title.split_whitespace().count() <= 5 { b.title.as_str() } else { "" };
        let text = if text.is_empty() { title } else { text.as_str() };
        if !text.is_empty() {
            // the head is the upper half of the body
            let faces: Vec<[f32; 4]> = boxes.iter().filter(|(n, _)| b.scenes[i].actors.iter().any(|a| acting::alive(&a.kind) && *n == format!("actor/{}", a.id))).map(|(_, r)| [r[0], r[1], r[2], r[1] + (r[3] - r[1]) * 0.52]).collect();
            self.flat.over(b, aspect, t, scale, &mut px, Over::Title { text, faces: &faces })?;
        }
        Ok(Frame { width: w as i32, height: h as i32, rgba: px, boxes: vec![] })
    }

    fn portrait(&self, kind: &str, args: &Args, style: &Style, size: u32) -> Result<Vec<u8>> {
        self.flat.portrait(kind, args, style, size)
    }
    fn jpeg(&self, f: &Frame, quality: u32) -> Result<Vec<u8>> {
        self.flat.jpeg(f, quality)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::NO_CHIP;
    use studio_domain::storyboard::ActorTrack;

    #[test]
    fn without_a_chip_only_the_3d_style_stops() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let both = Both::new(Theatre::load(&root).unwrap(), &root).unwrap();
        assert!(both.gpu.set(Err(NO_CHIP.into())).is_ok());
        let scene = Scene { bg: "farm".into(), end: 5.0, actors: vec![ActorTrack { id: "a".into(), kind: "person".into(), preset: true, ..Default::default() }], ..Default::default() };
        let mut b = Storyboard { duration: 5.0, scenes: vec![scene], ..Default::default() };
        assert!(both.frame(&b, Aspect::Tall, 1.0, 0.1).is_ok() && both.ready(&b.style).is_ok());
        b.style.engine = "3d".into();
        assert_eq!(both.frame(&b, Aspect::Tall, 1.0, 0.1).err().unwrap().to_string(), NO_CHIP);
        assert_eq!(both.thumbnail(&b, Aspect::Tall, 0.1).err().unwrap().to_string(), NO_CHIP);
        assert_eq!(both.ready(&b.style).err().unwrap().to_string(), NO_CHIP);
        // the plan can still be measured
        assert!(both.boxes(&b, Aspect::Tall, 1.0).unwrap().iter().any(|x| x.0 == "actor/a"));
    }
}
