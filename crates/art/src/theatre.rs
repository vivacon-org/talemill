//! Puts a frame together: set, actors, camera, transition, captions, paper.
use crate::cache::{Cache, Cel};
use crate::gfx::*;
use crate::look::Look;
use crate::pack::Pack;
use crate::stage::{Stage, State};
use crate::photo::{self, Album};
use crate::{animals, backgrounds, diagrams, person, phone, raster, widgets};
use anyhow::{Context, Result};
use skia_safe::{Canvas, Paint, Rect, SamplingOptions, canvas::SaveLayerRec, surfaces};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::{Arc, RwLock};
use studio_domain::sky;
use studio_domain::ports::{Artist, Files, Frame};
use studio_domain::script::Args;
use studio_domain::storyboard::*;

const TRANSITION: f32 = 0.34;
const ANIMALS: &[&str] = &["emu", "rat", "cat", "bat", "pigeon", "dog"];

pub struct Theatre {
    res: Res,
    pack: Pack,
    cels: Cache,
    sets: Cache,
    corners: RwLock<HashMap<(usize, usize), Arc<Vec<u8>>>>,
    stones: RwLock<HashMap<(String, usize, usize, usize), Arc<raster::Cells>>>,
    album: Album,
}

/// What another drawing engine can take from this one, see [`Theatre::over`].
pub enum Over<'a> {
    /// A whole scene: maps, photos and chats stay flat.
    Scene(usize),
    /// Writing, effects and diagrams of a scene. "thumb": as a thumbnail shows it, without writing.
    Cards { scene: usize, thumb: bool },
    /// Captions and the sign of the channel.
    Captions,
    /// Big words of a thumbnail, away from these faces (left, top, right, bottom).
    Title { text: &'a str, faces: &'a [[f32; 4]] },
}

type Boxes = RefCell<Vec<(String, [f32; 4])>>;

struct Camera {
    zoom: f32,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    rot: f32,
}

impl Theatre {
    pub fn load(root: &Path) -> Result<Self> {
        let assets = root.join("assets");
        backgrounds::load_maps(&assets);
        Ok(Self { res: Res::load(&assets)?, pack: Pack::load(&root.join("packs"), &assets)?, cels: Cache::new(700 << 20), sets: Cache::new(500 << 20), corners: RwLock::default(), stones: RwLock::default(), album: Album::default() })
    }
    /// Real pictures come from here.
    pub fn with_pictures(mut self, files: Arc<dyn Files>) -> Self {
        self.album.files = Some(files);
        self
    }
    pub fn icon_names(&self) -> Vec<String> {
        self.pack.icon_names()
    }

    fn pen<'a>(&'a self, c: &'a Canvas, look: &'a Look, t: f32) -> Pen<'a> {
        Pen { c, res: &self.res, pack: &self.pack, look, t, w: 5.5, reveal: 1.0 }
    }

    /// For another drawing engine: a pen with the fonts and colours of this style.
    pub fn with_pen(&self, c: &Canvas, style: &studio_domain::style::Style, t: f32, f: impl FnOnce(&Pen)) {
        f(&self.pen(c, &Look::new(style), t));
    }

    /// For another drawing engine: draws one part of the storyboard over the picture that engine made.
    /// Answers what lies where, like the boxes of a frame.
    pub fn over(&self, b: &Storyboard, aspect: Aspect, t: f32, scale: f32, rgba: &mut [u8], part: Over) -> Result<Vec<(String, [f32; 4])>> {
        let look = &Look::of(b);
        let st = Stage::of(aspect, look);
        let boxes: Boxes = RefCell::new(vec![]);
        if let Over::Scene(i) = part {
            let (_, _, px) = self.render(look, &st, scale, t, |c| self.scene(c, look, &st, &b.scenes[i], t, Some(&boxes), false), |_| {})?;
            rgba.copy_from_slice(&px);
        } else {
            let (w, h) = (((st.w * scale) as i32) & !1, ((st.h * scale) as i32) & !1);
            let info = skia_safe::ImageInfo::new((w, h), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
            let mut sf = surfaces::wrap_pixels(&info, rgba, (w * 4) as usize, None).context("surface")?;
            let c = sf.canvas();
            c.scale((scale, scale));
            match part {
                Over::Scene(_) => {}
                Over::Cards { scene, thumb } => self.over_cards(c, look, &st, &b.scenes[scene], t, &boxes, thumb),
                Over::Captions => {
                    let show = b.meta.get("captions").map_or(st.tall(), |v| if st.tall() { v != "off" } else { v == "on" });
                    if show {
                        self.captions(c, look, &st, b, t, Some(&boxes));
                    }
                    let sign = b.meta.get("watermark").map(String::as_str).unwrap_or("");
                    if !sign.is_empty() {
                        let g = self.pen(c, look, t);
                        let (x, y) = if st.tall() { (st.w / 2.0, 118.0) } else { (st.w - 40.0 - g.text_width(sign, Face::Body, 30.0) / 2.0, st.h - 34.0) };
                        g.with_alpha(0.62, |g| g.words(sign, x, y, g.font(Face::Body, 30.0), 0xffffff, 0x2b2126, 5.0));
                    }
                }
                Over::Title { text, faces } => self.over_title(c, look, &st, text, faces),
            }
        }
        Ok(boxes.into_inner().into_iter().map(|(n, r)| if n == "caption" { (n, r) } else { (n, r.map(|v| v / scale)) }).collect())
    }

    /// Writing, effects and diagrams of a scene; people and things belong to the other engine.
    #[allow(clippy::too_many_arguments)]
    fn over_cards(&self, c: &Canvas, look: &Look, st: &Stage, sc: &Scene, t: f32, boxes: &Boxes, thumb: bool) {
        let g = self.pen(c, look, t - sc.start);
        let st = &Stage { split: sc.bg == "split", ..*st };
        let mut cam = camera(st, sc, t);
        if st.tall() && sc.actors.iter().any(|a| a.kind == "quiz") {
            (cam.x, cam.y, cam.zoom) = (0.0, st.h * 0.43 - st.ground, cam.zoom.min(1.02));
        }
        c.save();
        if thumb {
            c.translate((st.w * 0.5, st.h * 0.62));
            c.scale((1.12, 1.12));
            c.translate((-st.w * 0.5, -st.h * 0.62));
        }
        c.translate((st.w / 2.0 + cam.dx, st.h * if st.tall() { 0.43 } else { 0.5 } + cam.dy));
        c.rotate(cam.rot, None);
        c.scale((cam.zoom, cam.zoom));
        c.translate((-cam.x, -cam.y));
        let gone = |a: &ActorTrack| a.exit.is_some_and(|e| t >= e + if a.exit_args.contains_key("cut") { 0.0 } else { exit_time(a) });
        let texty = |a: &ActorTrack| widgets::TEXTY.contains(&a.kind.as_str());
        let flat = |a: &ActorTrack| texty(a) && !thumb || widgets::EFFECTS.contains(&a.kind.as_str()) || diagrams::NAMES.contains(&a.kind.as_str());
        let mut all: Vec<(f32, &ActorTrack)> = sc.actors.iter().filter(|a| flat(a) && t >= a.enter && !gone(a) && !Self::on_screen(look, a)).map(|a| (a.args.get("z").and_then(|z| z.parse::<f32>().ok()).unwrap_or(0.0) + if texty(a) { 50.0 } else { 0.0 }, a)).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, a) in all {
            self.actor(&g, st, &sc.actors, a, t, Some(boxes));
        }
        c.restore();
        if !thumb {
            self.cards(c, look, st, sc, t, Some(boxes));
        }
    }

    /// The font of large words; another one when it lacks a letter, as for "PHI VỤ".
    fn title_face(&self, text: &str) -> Face {
        if self.res.knows(Face::Title, text) { Face::Title } else { Face::World }
    }

    /// The words of a thumbnail, as large as they fit and not over a face.
    fn over_title(&self, c: &Canvas, look: &Look, st: &Stage, text: &str, faces: &[[f32; 4]]) {
        let g = self.pen(c, look, 0.0);
        let two: Vec<&str> = text.split('|').collect();
        let one = [two.join(" ")];
        let face = self.title_face(text);
        let (lo, hi) = if st.tall() { (170.0, st.h - 420.0) } else { (36.0, st.h - 50.0) };
        let mut best = (f32::MIN, vec![], 100.0, 0.0, 0.0);
        for lines in [two.clone(), vec![one[0].as_str()]] {
            let unit = lines.iter().map(|l| g.text_width(l, face, 100.0)).fold(1.0, f32::max) / 100.0;
            for (max, fx) in [(0.92, 0.5), (0.8, 0.5), (0.66, 0.5), (0.5, 0.29), (0.5, 0.71), (0.42, 0.29), (0.42, 0.71)] {
                let size = (st.w * max / unit).min(255.0);
                let (w, h) = (unit * size, size * (0.98 * lines.len() as f32 + 0.12));
                for k in 0..=12 {
                    let (x, y) = (st.w * fx - w / 2.0, lerp(lo, hi - h, k as f32 / 12.0));
                    let hidden: f32 = faces.iter().map(|f| ((x + w + 24.0).min(f[2]) - (x - 24.0).max(f[0])).max(0.0) * ((y + h + 24.0).min(f[3]) - (y - 10.0).max(f[1])).max(0.0)).sum();
                    let score = w * h - hidden * 7.0 - (y - lo) * 60.0;
                    if score > best.0 && x > 24.0 {
                        best = (score, lines.clone(), size, st.w * fx, y);
                    }
                }
            }
        }
        let (_, lines, size, x, top) = best;
        let (plain, now, edge) = look.caption;
        for (i, l) in lines.iter().enumerate() {
            let color = if i % 2 == 1 || lines.len() == 1 { now } else { plain };
            g.at(x, top + size * (0.86 + i as f32 * 0.98), -2.0, 1.0, 1.0, |g| {
                g.words(l, 8.0, 12.0, g.font(face, size), edge, edge, size * 0.2);
                g.words(l, 0.0, 0.0, g.font(face, size), color, edge, size * 0.18);
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn scene(&self, c: &Canvas, look: &Look, st: &Stage, sc: &Scene, t: f32, boxes: Option<&Boxes>, thumb: bool) {
        let g = self.pen(c, look, t - sc.start);
        let st = &Stage { phone: sc.bg == "chat", split: sc.bg == "split", ..*st };
        let mut cam = camera(st, sc, t);
        if st.phone {
            // a phone is held still
            (cam.zoom, cam.x, cam.y) = (1.0, 0.0, if st.tall() { st.h * 0.43 - st.ground } else { st.h * 0.5 - st.ground });
        } else if st.tall() && sc.actors.iter().any(|a| a.kind == "quiz") {
            // the card needs its place, and people time to read it
            (cam.x, cam.y) = (0.0, st.h * 0.43 - st.ground);
            cam.zoom = cam.zoom.min(1.02);
        }
        if sky::is_drawing(&sc.bg) && sc.bg != "map" && (sc.bg != "river" || sc.args.contains_key("show")) {
            // a drawing that explains must be seen whole
            (cam.x, cam.y) = (0.0, st.h * if st.tall() { 0.43 } else { 0.5 } - st.ground);
            (cam.zoom, cam.rot) = (cam.zoom.clamp(1.0, 1.03), 0.0);
        }
        if sc.bg == "photo" {
            photo::draw(c, &g, &self.album, st, sc, t - sc.start, cam.zoom);
        }
        c.save();
        // the camera looks at a point a little above the middle
        let (cx, cy) = (st.w / 2.0, st.h * if st.tall() { 0.43 } else { 0.5 });
        c.translate((cx + cam.dx, cy + cam.dy));
        c.rotate(cam.rot, None);
        c.scale((cam.zoom, cam.zoom));
        c.translate((-cam.x, -cam.y));
        let v = {
            let (hw, up, dn) = (st.w / 2.0 / cam.zoom + 30.0, cy / cam.zoom + 30.0, (st.h - cy) / cam.zoom + 30.0);
            Rect::from_ltrb(cam.x - hw, cam.y - up, cam.x + hw, cam.y + dn)
        };
        if sc.bg != "photo" {
            if look.blocks() && boxes.is_some() && sky::is_drawing(&sc.bg) {
                let words = keep_words(|| self.set(&g, st, sc, t - sc.start, &cam, v, cy));
                WORDS.set(words);
            } else {
                self.set(&g, st, sc, t - sc.start, &cam, v, cy);
            }
            // an experiment writes its own labels: the review must see them, too
            if let Some(b) = boxes.filter(|_| sc.bg == "sim") {
                b.borrow_mut().extend(crate::lab::boxes());
            }
        }
        if st.phone {
            phone::draw(&g, sc, t, st.tall(), &|g, id, x, y, r| self.head(g, sc, id, t, (x, y, r)));
        }
        let mut order: Vec<(f32, &ActorTrack)> = sc
            .actors
            .iter()
            .enumerate()
            .filter(|(_, a)| t >= a.enter && a.exit.is_none_or(|e| t < e + if a.exit_args.contains_key("cut") { 0.0 } else { exit_time(a) }))
            .map(|(i, a)| {
                let texty = widgets::TEXTY.contains(&a.kind.as_str());
                let z = a.args.get("z").and_then(|z| z.parse::<f32>().ok()).unwrap_or(0.0);
                (z * 100.0 + i as f32 * 0.1 + if texty { 5000.0 } else { 0.0 }, a)
            })
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        // a hand draws what came last
        let hand = std::cell::Cell::new(None);
        // cards at the top belong to the screen, not to the world: a zoom must not cut them
        let on_screen = |a: &ActorTrack| Self::on_screen(look, a);
        for (_, a) in &order {
            if !(on_screen(a) || thumb && widgets::TEXTY.contains(&a.kind.as_str())) {
                if let Some(tip) = self.actor(&g, st, &sc.actors, a, t, boxes) {
                    hand.set(Some(tip));
                }
            }
        }
        backgrounds::front(&g, &sc.bg, &backgrounds::Set { v, t: t - sc.start, cam: cam.x, args: &sc.args, tall: st.tall() });
        if let Some((x, y)) = hand.get().filter(|_| !thumb) {
            g.drawing_hand(x, y);
        }
        c.restore();
        if look.filmed() {
            // real pictures keep their colours
            if sc.bg != "photo" {
                crate::anime::film::grade(&g, Rect::from_wh(st.w, st.h));
            }
            crate::anime::film::frame(c, st.w, st.h, if sc.bg == "photo" { 0.0 } else { t });
        }
        if thumb {
            return;
        }
        if look.blocks() && boxes.is_some() {
            LATE.set(true); // render() asks for the cards when the bricks lie
        } else {
            self.cards(c, look, st, sc, t, boxes);
        }
    }

    fn on_screen(look: &Look, a: &ActorTrack) -> bool {
        widgets::TEXTY.contains(&a.kind.as_str()) && !a.args.contains_key("on") && (look.blocks() && a.kind != "bubble" || a.args.get("at").is_some_and(|s| s.ends_with(".top")))
    }

    /// Cards that belong to the screen, in front of everything.
    fn cards(&self, c: &Canvas, look: &Look, st: &Stage, sc: &Scene, t: f32, boxes: Option<&Boxes>) {
        let g = self.pen(c, look, t - sc.start);
        let st = &Stage { phone: sc.bg == "chat", split: sc.bg == "split", ..*st };
        let cam = camera(st, sc, t);
        let v = st.view();
        c.save();
        c.translate((cam.dx, cam.dy));
        c.scale((st.w / v.width(), st.h / v.height()));
        c.translate((-v.left, -v.top));
        if sc.bg == "split" {
            plates(&g, st, sc, t, &cam);
        }
        let gone = |a: &ActorTrack| a.exit.is_some_and(|e| t >= e + if a.exit_args.contains_key("cut") { 0.0 } else { exit_time(a) });
        let mut all: Vec<&ActorTrack> = sc.actors.iter().filter(|a| Self::on_screen(look, a) && t >= a.enter && !gone(a)).collect();
        all.sort_by(|a, b| { let z = |a: &ActorTrack| a.args.get("z").and_then(|z| z.parse::<f32>().ok()).unwrap_or(0.0); z(a).total_cmp(&z(b)) });
        for a in all {
            self.actor(&g, st, &sc.actors, a, t, boxes);
        }
        c.restore();
    }

    /// The head of somebody on stage, as it looks now, in a circle.
    fn head(&self, g: &Pen, sc: &Scene, id: &str, t: f32, (x, y, r): (f32, f32, f32)) {
        let Some(a) = sc.actors.iter().rev().find(|a| a.id == id && a.enter <= t) else { return };
        let s = State::new(a, t, false);
        let own = g.look.front();
        let g = &Pen { look: own.as_ref().unwrap_or(g.look), ..self.pen(g.c, g.look, g.t) };
        let person = a.kind == "person";
        let k = r / if !person { 105.0 } else if g.look.anime { 66.0 } else if g.look.chibi { 150.0 } else { 112.0 };
        let up = if !person { self.extent(g, &a.kind, &s, 500.0).top * -0.72 } else if g.look.anime { 446.0 } else if g.look.chibi { 375.0 } else { 372.0 };
        g.inside(&oval(x, y, r, r), |g| g.at(x, y, 0.0, k, k, |g| g.at(0.0, up, 0.0, 1.0, 1.0, |g| self.draw_kind(g, &a.kind, &s, 500.0))));
    }

    /// The background: painted once, then moved as a picture until it has to change.
    #[allow(clippy::too_many_arguments)]
    fn set(&self, g: &Pen, st: &Stage, sc: &Scene, t: f32, cam: &Camera, v: Rect, cy: f32) {
        let has = |k: &str| sc.args.contains_key(k);
        let fps = match sc.bg.as_str() {
            _ if has("scroll") || has("rain") || has("snow") => 0.0,
            "map" if t < 2.4 => 0.0,
            "paper" | "dots" | "blueprint" | "desk" | "dark" | "room" | "cellar" => 0.001,
            "rays" => 15.0,
            n if n != "map" && sky::is_drawing(n) => 0.0,
            "sea" | "deck" | "stadium" | "tech" | "shore" | "marsh" => 10.0,
            _ if has("dust") || has("fog") => 10.0,
            _ => 5.0,
        };
        let drawing = g.look.s.motion == "draw" && t < DRAW;
        let fps = if drawing { 0.0 } else { fps };
        let draw = |g: &Pen, v: Rect, t: f32| {
            backgrounds::draw(g, &sc.bg, &backgrounds::Set { v, t, cam: cam.x, args: &sc.args, tall: st.tall() });
            if g.look.s.grid > 0.0 {
                backgrounds::squares(g, v, g.look.s.grid);
            }
        };
        if fps == 0.0 {
            let g = Pen { reveal: if drawing { smooth(t / DRAW) } else { 1.0 }, ..self.pen(g.c, g.look, t) };
            return draw(&g, v, t);
        }
        let step = (t * fps + 0.01).floor();
        let out = g.c.local_to_device_as_3x3().map_radius(1.0).unwrap_or(1.0) / cam.zoom;
        let bucket = (cam.zoom.ln() / 1.06f32.ln() + 0.001).floor();
        let (z0, z1) = (1.06f32.powf(bucket), 1.06f32.powf(bucket + 1.0) * out);
        let v = Rect::from_ltrb(cam.x - st.w / 2.0 / z0 - 30.0, cam.y - cy / z0 - 30.0, cam.x + st.w / 2.0 / z0 + 30.0, cam.y + (st.h - cy) / z0 + 30.0);
        let mut k = DefaultHasher::new();
        (g.look.key, &sc.bg, &sc.args, st.tall(), step as i32, bucket as i32, (cam.x * 4.0) as i32, (cam.y * 4.0) as i32, (out * 1000.0) as i32).hash(&mut k);
        let cel = self.sets.get(k.finish(), || self.paint(v, z1, |c| draw(&self.pen(c, g.look, step / fps), v, step / fps), None));
        match cel {
            Some(cel) => place_cel(g.c, &cel, 1.0),
            None => draw(g, v, t),
        }
    }

    /// Draws into a picture of its own.
    fn paint(&self, r: Rect, scale: f32, f: impl FnOnce(&Canvas), paper: Option<&raster::Paper>) -> Option<Cel> {
        let (w, h) = (((r.width() * scale).ceil() as i32 + 2) & !1, ((r.height() * scale).ceil() as i32 + 2) & !1);
        let info = skia_safe::ImageInfo::new((w, h), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
        let mut px = vec![0u8; (w * h * 4) as usize];
        {
            let mut sf = surfaces::wrap_pixels(&info, &mut px, (w * 4) as usize, None)?;
            let c = sf.canvas();
            c.scale((scale, scale));
            c.translate((-r.left, -r.top));
            f(c);
        }
        if let Some(p) = paper.filter(|p| p.edge > 0.0 || p.shadow.3 > 0.01) {
            raster::cut_out(&mut px, w as usize, h as usize, scale, p);
        }
        let image = skia_safe::images::raster_from_data(&info, skia_safe::Data::new_copy(&px), (w * 4) as usize)?;
        Some(Cel { image, left: r.left, top: r.top, scale })
    }

    /// Draws one actor. Answers where the pen is while a hand still draws it.
    fn actor(&self, g: &Pen, st: &Stage, cast: &[ActorTrack], a: &ActorTrack, t: f32, boxes: Option<&Boxes>) -> Option<(f32, f32)> {
        // "only=tall": a thing one format has no room for
        if a.args.get("only").is_some_and(|o| (o == "tall") != st.tall()) {
            return None;
        }
        let mut s = State::new(a, t, st.tall());
        let kind = a.kind.as_str();
        let is_person = kind == "person";
        let is_animal = ANIMALS.contains(&kind);
        let is_text = widgets::TEXTY.contains(&kind);
        let is_effect = widgets::EFFECTS.contains(&kind);
        let alive = is_person || is_animal || kind == "crowd";
        // ---- where ----
        let (mut x, mut y, speed) = place(st, a, t, alive);
        s.speed = speed;
        let mut near = 1.0;
        if st.phone && alive {
            // in tall video only head and shoulders look into the picture
            (x, y, near) = if st.tall() { (x * 0.92, y + 742.0, 1.2) } else { (x * 1.36, y + 40.0, 1.0) };
        }
        if alive && st.tall() && cast.iter().any(|a| a.kind == "quiz") {
            near = 0.74; // the host stands under the card
        }
        if st.split && !st.tall() && is_text && !a.args.contains_key("on") && a.args.get("at").is_some_and(|s| s == "c.top") {
            y = st.h - st.ground - 76.0; // the names need the top
        }
        if kind == "quiz" {
            // on top, or beside the host
            (x, y) = if st.tall() { (0.0, -5000.0) } else { (st.w / 2.0, -5000.0) };
        }
        if let Some(host) = a.args.get("on").and_then(|id| cast.iter().rev().find(|h| h.id == *id && h.enter <= t)) {
            if host.exit.is_some_and(|e| t > e + 0.1) {
                return None;
            }
            (x, y) = self.attach(g, st, host, kind, t, &mut s);
            x += s.f("dx", 0.0);
            y += s.f("dy", 0.0);
        }
        let max = {
            let slot = a.args.get("at").map(String::as_str).unwrap_or("c");
            let full = st.w * if st.tall() { 0.88 } else { 0.80 };
            if slot.starts_with('c') || slot.contains(',') { full } else { st.w * if st.tall() { 0.62 } else { 0.42 } }
        };
        // cards are read on a phone: bigger in tall video
        let mut card: f32 = if st.tall() && is_text && !matches!(kind, "text" | "count" | "label" | "tag") { if kind == "bubble" { 1.22 } else { 1.34 } } else if matches!(kind, "list" | "note" | "folder" | "newspaper" | "chart") { 1.25 } else { 1.0 };
        if is_text {
            // keep text inside the picture
            let (hw, up, dn) = widgets::extent(g, kind, &s, max);
            card = card.min(980.0 / (2.0 * hw)).max(if kind == "label" { 0.6 } else { 1.0 });
            let z = s.f("s", 1.0) * card;
            let m = if st.tall() { 40.0 } else { 60.0 };
            let v = st.view();
            let hw = hw * z;
            if st.tall() && y == 60.0 {
                // below the captions
                y = 330.0;
            }
            x = x.clamp((v.left + m + hw).min(0.0), (v.right - m - hw).max(0.0));
            y = y.max(v.top + if st.tall() { 170.0 } else { 40.0 } + up * z).min(v.bottom - dn * z - 40.0);
        }
        // ---- size and entrance ----
        let base = if diagrams::NAMES.contains(&kind) { if st.tall() { (470.0 / diagrams::extent(kind).right).min(1.4) } else { 1.35 } } else if is_person { st.person() } else if !is_animal { card } else if st.tall() { 1.16 } else { 1.12 };
        let size = s.glide("s", 1.0, 0.45) * base * near;
        let still = !(alive || is_text || is_effect) && speed == 0.0 && x.abs() < st.w * 0.45 && !a.args.contains_key("on");
        if still {
            // things stay inside the picture too
            let (v, e) = (st.view(), self.extent(g, kind, &s, max));
            let (l, r, up) = (e.left * size, e.right * size, e.top * size);
            if r - l < v.width() - 24.0 {
                x = x.clamp((v.left + 12.0 - l).min(0.0), (v.right - 12.0 - r).max(0.0));
            }
            if y < -1.0 {
                y = y.max((v.top + 18.0 - up).min(0.0));
            }
        }
        let (mut sx, mut sy, mut rot, mut alpha) = (size, size, s.glide("rot", 0.0, 0.3), 1.0f32);
        if is_text || kind == "arrow" {
            rot = 0.0;
        }
        let enter = if a.preset { "none" } else { a.args.get("in").map(String::as_str).unwrap_or(if is_effect { "none" } else { "pop" }) };
        let e = s.t;
        let motion = g.look.s.motion.as_str();
        let enter = if is_text || is_effect || a.args.contains_key("on") && motion != "flicker" { enter } else { entrance(motion, enter, a.preset) };
        let mut reveal = 1.0;
        match enter {
            "none" | "walk" | "run" => {}
            "draw" => reveal = clamp01(e / DRAW),
            "puppet" => {
                y += (1.0 - out_back(e / 0.5)) * 900.0;
                rot += (e * 9.0).sin() * 11.0 * (-e * 3.0).exp();
            }
            "squash" => {
                let k = 1.0 - (-e * 7.5).exp() * (e * 15.0).cos();
                sy *= k.max(0.02);
                sx *= 1.0 + (1.0 - k) * 0.5;
            }
            "flicker" => {
                if e < 0.42 && rnd(s.seed, (e * 22.0) as u32) < 0.5 {
                    alpha = 0.12;
                }
            }
            "rise" => {
                alpha = clamp01(e / 0.5);
                y += (1.0 - out_cubic(e / 0.7)) * 50.0;
            }
            "drop" => y -= (1.0 - out_bounce(e / 0.5)) * 900.0,
            "fade" => alpha = clamp01(e / 0.4),
            "up" => y += (1.0 - out_back(e / 0.32)) * 700.0,
            "left" => x -= (1.0 - out_cubic(e / 0.35)) * 1100.0,
            "right" => x += (1.0 - out_cubic(e / 0.35)) * 1100.0,
            "zoom" => {
                let k = lerp(2.2, 1.0, out_cubic(e / 0.25));
                sx *= k;
                sy *= k;
                alpha = clamp01(e / 0.12);
            }
            _ if kind == "text" => {}
            _ => {
                // a pop-up book: folds up from the ground
                let k = out_back(e / 0.3).max(0.02);
                if alive || y == 0.0 {
                    sy *= k;
                    sx *= lerp(0.75, 1.0, clamp01(e / 0.2));
                } else {
                    sx *= k;
                    sy *= k;
                }
            }
        }
        if let Some(x0) = a.exit.filter(|x0| t >= *x0) {
            let k = clamp01((t - x0) / exit_time(a));
            match a.exit_args.keys().find(|k| ["fade", "drop", "fly", "left", "right", "run", "walk", "spin"].contains(&k.as_str())).map(String::as_str) {
                Some("fade") => alpha *= 1.0 - k,
                Some("drop") => y += in_cubic(k) * 1500.0,
                Some("fly") => {
                    y -= in_cubic(k) * 1600.0;
                    rot += k * 200.0;
                }
                Some("spin") => {
                    rot += k * 540.0;
                    sx *= 1.0 - k;
                    sy *= 1.0 - k;
                }
                Some(d @ ("left" | "right" | "run" | "walk")) => {
                    let dir = if d == "left" || ((d == "run" || d == "walk") && x < 0.0) { -1.0 } else { 1.0 };
                    x += dir * k * (st.w / 2.0 + 350.0 + x.abs());
                    s.speed = dir * if d == "walk" { 300.0 } else { 900.0 };
                }
                _ => {
                    let q = 1.0 - in_cubic(k);
                    sy *= q.max(0.01);
                    if !(alive || y == 0.0) {
                        sx *= q.max(0.01);
                    }
                }
            }
        }
        // ---- idle life ----
        let step = (t * 8.0).floor() as u32;
        if alive {
            rot += match motion {
                // a puppet hangs on its stick, calm people only breathe
                "puppet" => (t * 1.9 + s.seed as f32).sin() * 1.7,
                "calm" => (t * 0.9 + s.seed as f32).sin() * 0.4,
                "squash" => 0.0,
                _ => (rnd(s.seed, step) - 0.5) * 0.9,
            };
            if motion == "squash" {
                let q = (t * if s.has("talk") { 13.0 } else { 3.4 } + s.seed as f32 % 7.0).sin() * if s.has("talk") { 0.028 } else { 0.014 };
                sy *= 1.0 + q;
                sx *= 1.0 - q;
            }
        }
        if s.has("shake") {
            x += (t * 71.0).sin() * 7.0;
            rot += (t * 63.0).sin() * 1.6;
        }
        if s.has("spin") {
            rot += t * s.f("spin", 1.0).max(1.0) * 90.0;
        }
        if s.has("float") {
            y += (t * 2.1 + s.seed as f32).sin() * 16.0;
            rot += (t * 1.4).sin() * 2.5;
        }
        if s.has("bob") {
            // everything on the same water moves as one
            let lean = (t * 1.5).sin() * 2.2;
            y += (t * 1.1).sin() * 12.0 + x * lean.to_radians().sin();
            rot += lean;
        }
        if s.has("pulse") {
            let k = 1.0 + (t * 6.0).sin() * 0.05;
            sx *= k;
            sy *= k;
        }
        if s.has("hop") {
            y -= (t * 7.5 + s.seed as f32).sin().abs() * 60.0;
        }
        if s.has("wob") {
            rot += (t * 4.0).sin() * 7.0;
        }
        // ---- which way ----
        let moving = s.speed.abs() > 40.0;
        let dir = if moving { s.speed.signum() } else if s.has("flip") { -1.0 } else if alive && x > 90.0 && !s.has("noflip") { -1.0 } else { 1.0 };
        if s.has("flip") && !alive || alive || (kind == "bubble" && false) {
            sx *= dir;
        }
        if dir < 0.0 && alive {
            s.args.insert("mirrored".into(), "1".into());
        }

        let ground = (y == 0.0 || (alive && y > -40.0)) && !(st.phone && st.tall());
        if (ground || s.has("shadow")) && !is_text && !is_effect && alpha > 0.5 && !s.has("noshadow") {
            let w = if kind == "crowd" { 0.0 } else if alive { 120.0 } else { self.pack.get(kind).map_or(200.0, |p| p.w * 0.5) };
            if g.look.drawn() { g.scribble(x, y + 3.0, w * sx.abs()) } else { g.filla(&oval(x, y + 3.0, w * sx.abs(), 17.0 * size), 0x2a1540, 0.24) }
        }
        let c = g.c;
        if motion == "puppet" && !(is_text || is_effect || a.args.contains_key("on")) && kind != "crowd" {
            // the stick that holds it
            let stick = mix(g.look.ink, g.look.paper, 0.12);
            let low = st.view().bottom + 60.0;
            for dx in if alive { [-3.0, 62.0 * size] } else { [0.0, 0.0] } {
                let from = if dx > 3.0 { (x + dx, y - 150.0 * size) } else { (x + dx, y - 8.0) };
                c.draw_line(from, (x + dx * 0.4, low), &{ let mut p = exact(stick); p.set_stroke_width(if dx > 3.0 { 5.0 } else { 9.0 }); p });
            }
        }
        c.save();
        c.translate((x, y));
        if rot != 0.0 {
            c.rotate(rot, None);
        }
        c.scale((sx, sy));
        let ext = self.extent(g, kind, &s, max);
        if let Some(b) = boxes {
            let m = c.local_to_device_as_3x3();
            let r = m.map_rect(ext).0;
            b.borrow_mut().push((format!("{}{}", if is_text { "text/" } else if is_effect { "fx/" } else { "actor/" }, a.id), [r.left, r.top, r.right, r.bottom]));
        }
        let l = &g.look.s;
        // people and things may look different from the place they are in
        let own = if is_text || is_effect { None } else { g.look.front() };
        let look = own.as_ref().unwrap_or(g.look);
        let paper = if is_text {
            Some(raster::Paper { edge: 0.0, color: 0, shadow: (7.0, 10.0, 5.0, 0.35 * l.shadow) })
        } else if !is_effect && !s.has("noedge") {
            Some(raster::Paper { edge: l.edge, color: g.look.edge, shadow: (9.0, 11.0, 6.0, 0.34 * l.shadow) })
        } else {
            None
        };
        if let Some(paper) = paper {
            // the same pose is drawn once, then moved
            let fast = is_text && s.t < 1.1 || reveal < 1.0;
            let step = if fast { 30.0 } else { g.look.s.poses.clamp(4.0, 30.0) };
            let at = ((t * step + 0.02).floor() / step).max(a.enter);
            let unit = c.local_to_device_as_3x3().map_radius(1.0).unwrap_or(1.0) / (sx * sy).abs().sqrt().max(0.01) * size;
            let b = (unit.max(0.02).ln() / 1.15f32.ln() - 0.001).ceil();
            let flip = if sx < 0.0 { -1.0 } else { 1.0 };
            let mut k = DefaultHasher::new();
            ((look.key, (reveal * 200.0) as i32), kind, &a.id, &s.args, a.changes.iter().filter(|c| c.at <= at).count(), at.to_bits(), a.enter.to_bits(), (s.speed / 50.0) as i32, b as i32, flip as i32, max as i32, st.tall()).hash(&mut k);
            let room = if is_text { 60.0 } else { 50.0 };
            let r = Rect::from_ltrb(ext.left - room, ext.top - room, ext.right + room, ext.bottom + room);
            let mut held = State::new(a, at, st.tall());
            held.args = s.args.clone();
            held.speed = s.speed;
            let paper = raster::Paper { shadow: (paper.shadow.0 * flip, paper.shadow.1, paper.shadow.2, paper.shadow.3), ..paper };
            let cel = self.cels.get(k.finish(), || self.paint(r, 1.15f32.powf(b), |c| self.draw_kind(&Pen { reveal, ..self.pen(c, look, at) }, kind, &held, max), Some(&paper)));
            if let Some(cel) = cel {
                place_cel(c, &cel, alpha);
            }
        } else {
            let layered = alpha < 0.995;
            if layered {
                let mut p = Paint::default();
                p.set_alpha_f(alpha);
                let b = Rect::from_ltrb(ext.left - 60.0, ext.top - 60.0, ext.right + 60.0, ext.bottom + 60.0);
                c.save_layer(&SaveLayerRec::default().paint(&p).bounds(&b));
            }
            self.draw_kind(g, kind, &s, max);
            if layered {
                c.restore();
            }
        }
        c.restore();
        // the pen goes down the thing from side to side
        (reveal < 1.0).then(|| (x + (e * 15.0).sin() * ext.width() * sx.abs() * 0.26, y + lerp(ext.top, ext.bottom, reveal) * sy))
    }

    /// Where something sits on another actor: a bubble beside the mouth, the rest over the head.
    fn attach(&self, g: &Pen, st: &Stage, host: &ActorTrack, kind: &str, t: f32, s: &mut State) -> (f32, f32) {
        let hs = State::new(host, t, st.tall());
        let hk = host.kind.as_str();
        let alive = hk == "person" || ANIMALS.contains(&hk);
        let (hx, hy, _) = place(st, host, t, alive || hk == "crowd");
        let size = hs.f("s", 1.0) * if hk == "person" { st.person() } else if !alive { 1.0 } else if st.tall() { 1.16 } else { 1.12 };
        let top = match hk {
            "person" => if hs.has("hat") { 540.0 } else { 480.0 },
            "crowd" => 330.0,
            _ => -self.extent(g, hk, &hs, 900.0).top - 20.0,
        } * size;
        if kind != "bubble" {
            return (hx, hy - top - if widgets::TEXTY.contains(&kind) { 70.0 } else { 0.0 });
        }
        let side = if hx > 60.0 { -1.0 } else { 1.0 };
        s.args.insert("tail".into(), if side < 0.0 { "r" } else { "l" }.into());
        if st.tall() {
            (hx + side * 120.0, hy - top - 6.0)
        } else {
            let (hw, _, _) = widgets::extent(g, kind, s, 700.0);
            (hx + side * (130.0 * size + hw), hy - top * 0.80)
        }
    }

    fn draw_kind(&self, g: &Pen, kind: &str, s: &State, max: f32) {
        // animals stand against the light like people; a thing keeps a few lines, or nobody would know it
        if g.look.anime && g.look.shadow() && ANIMALS.contains(&kind) {
            return crate::anime::body::against_light(g, || self.kind(g, kind, s, max));
        }
        self.kind(g, kind, s, max);
    }

    fn kind(&self, g: &Pen, kind: &str, s: &State, max: f32) {
        match kind {
            // only the upper half, for windows and beds: the waist is the origin
            "person" if s.has("bust") => {
                let waist = if g.look.anime { 256.0 } else { 175.0 };
                g.inside(&rect(-420.0, -520.0, 840.0, 520.0), |g| g.at(0.0, waist, 0.0, 1.0, 1.0, |g| person::draw(g, s)));
                if s.has("bob") {
                    // in the water: rings of foam where the body goes under
                    let k = 1.0 + (s.now * 2.3).sin() * 0.06;
                    g.filla(&oval(4.0, 0.0, 150.0 * k, 17.0), 0xd8f3ef, 0.55);
                    g.filla(&oval(0.0, 3.0, 112.0 * k, 11.0), 0xffffff, 0.75);
                }
            }
            "person" => person::draw(g, s),
            "emu" => animals::emu(g, s),
            "rat" => animals::rat(g, s),
            "cat" => animals::cat(g, s),
            "bat" => animals::bat(g, s),
            "pigeon" => animals::pigeon(g, s),
            "dog" => animals::dog(g, s),
            "crowd" => self.crowd(g, s, max),
            _ => {
                if widgets::draw(g, kind, s, max) || diagrams::draw(g, kind, s) {
                    return;
                }
                if let Some(p) = self.pack.get(kind) {
                    p.draw(g, s);
                }
            }
        }
    }

    /// Many of one kind: of=emu n=12 w=900 rows=3.
    fn crowd(&self, g: &Pen, s: &State, max: f32) {
        let of = s.s("of", "emu").to_string();
        let n = s.f("n", 12.0) as u32;
        let rows = s.f("rows", 3.0) as u32;
        let w = s.f("w", if s.tall { 860.0 } else { 1500.0 });
        let per = n.div_ceil(rows);
        for r in 0..rows {
            let depth = r as f32 / rows.max(2) as f32;
            for i in 0..per {
                let id = r * 100 + i;
                let fx = (i as f32 + 0.5 + (rnd(s.seed, id) - 0.5) * 0.7) / per as f32 - 0.5;
                let k = s.f("each", 0.62) * (0.62 + 0.5 * depth);
                let appear = if s.track.preset { 1.0 } else { out_back((s.t - rnd(s.seed + 1, id) * 0.45) / 0.25).max(0.0) };
                let y = -(1.0 - depth) * s.f("depth", 130.0);
                let mut one = State::new(s.track, s.now, s.tall);
                one.args = s.args.clone();
                one.seed = s.seed ^ (id * 7919 + 13);
                one.t = s.t + rnd(s.seed + 2, id) * 5.0;
                one.speed = s.speed;
                if s.has("mixed") && of == "person" {
                    let tops = ["red", "teal", "gold", "blue", "brown", "purple", "green"];
                    one.args.insert("top".into(), tops[(rnd(s.seed + 4, id) * 7.0) as usize % 7].into());
                    one.args.insert("skin".into(), ((rnd(s.seed + 5, id) * 5.0) as u32).to_string());
                    one.args.insert("style".into(), ["short", "long", "bun", "side", "bald"][(rnd(s.seed + 6, id) * 5.0) as usize % 5].into());
                }
                let flip = if s.speed.abs() < 40.0 && rnd(s.seed + 3, id) > 0.6 && !s.has("same") { -1.0 } else { 1.0 };
                g.at(fx * w, y, 0.0, k * flip, k * appear, |g| self.draw_kind(g, &of, &one, max));
            }
        }
    }

    fn extent(&self, g: &Pen, kind: &str, s: &State, max: f32) -> Rect {
        match kind {
            "person" => {
                let lie = s.s("pose", "") == "lie" || (s.now - s.since("pose") < 0.5 && s.step("pose", 0.5).0 == Some("lie"));
                let side = if lie { 190.0 } else if s.has("hold") || s.has("holdl") { 160.0 } else { 60.0 };
                // only the upper half: the head is lower by the length of the legs
                let sunk = if s.has("bust") { if g.look.anime { 256.0 } else { 175.0 } } else { 0.0 };
                Rect::from_ltrb(-150.0, if s.has("hat") { -590.0 } else { -510.0 } + sunk, 150.0, 20.0).with_outset((side, 30.0))
            }
            "emu" => Rect::from_ltrb(-190.0, -590.0, 270.0, 20.0),
            "rat" => Rect::from_ltrb(-250.0, -270.0, 200.0, 30.0),
            "cat" => Rect::from_ltrb(-200.0, -430.0, 240.0, 30.0),
            "bat" => Rect::from_ltrb(-200.0, -170.0, 200.0, 120.0),
            "pigeon" => Rect::from_ltrb(-250.0, -260.0, 250.0, 20.0),
            "dog" => Rect::from_ltrb(-190.0, -260.0, 260.0, 30.0),
            "crowd" => {
                let w = s.f("w", if s.tall { 860.0 } else { 1500.0 }) / 2.0 + 140.0;
                Rect::from_ltrb(-w, -620.0, w, 60.0)
            }
            "truck" | "oldcar" | "taxi" | "gun" | "cannon" => Rect::from_ltrb(-300.0, -300.0, 340.0, 20.0),
            _ if diagrams::NAMES.contains(&kind) => diagrams::extent(kind),
            _ => match self.pack.get(kind) {
                Some(p) => Rect::from_ltrb(-p.w / 2.0, -p.h, p.w / 2.0, 0.0),
                None => {
                    let (hw, up, dn) = widgets::extent(g, kind, s, max);
                    Rect::from_ltrb(-hw, -up, hw, dn)
                }
            },
        }
    }

    fn captions(&self, c: &Canvas, look: &Look, st: &Stage, b: &Storyboard, t: f32, boxes: Option<&Boxes>) {
        let Some(cur) = b.words.iter().rposition(|w| w.start - 0.04 <= t) else { return };
        let mut a = cur;
        while a > 0 && !b.words[a - 1].breaks {
            a -= 1;
        }
        let mut z = cur;
        while z + 1 < b.words.len() && !b.words[z].breaks {
            z += 1;
        }
        if t > b.words[z].end + 0.45 {
            return;
        }
        let g = self.pen(c, look, t);
        let l = &look.s;
        let upper = !matches!(l.caption_font.as_str(), "hand" | "gochi");
        let tongue = b.meta.get("language").map(String::as_str);
        let capitals = |t: &str| if tongue == Some("tr") { t.replace('i', "\u{130}").to_uppercase() } else { t.to_uppercase() };
        let words: Vec<String> = b.words[a..=z].iter().map(|w| if upper { capitals(&w.text) } else { w.text.clone() }.trim_matches(['"', '\u{201c}', '\u{201d}']).trim_end_matches([',', '.', ';', ':']).to_string()).collect();
        let mut size = 78.0 * l.caption_size;
        let sp = 0.24;
        // another language may need letters that the font of the style does not have; one font for the whole video
        let known = tongue.is_none() || b.words.iter().all(|w| g.res.knows(look.caption_face, &if upper { capitals(&w.text) } else { w.text.clone() }));
        let f = if known { look.caption_face } else { Face::World };
        let width = |size: f32| words.iter().map(|w| g.text_width(w, f, size)).sum::<f32>() + (words.len() as f32 - 1.0) * size * sp;
        while width(size) > st.w * 0.86 {
            size *= 0.94;
        }
        let total = width(size);
        // somebody who speaks has captions in the colour of their clothes
        let at = b.words[cur].start;
        let scene = b.scenes.iter().rev().find(|s| s.start <= at + 0.2);
        if scene.is_some_and(|s| s.bg == "chat") {
            return; // the words stand on the phone
        }
        let who = scene.and_then(|s| Some((s, s.said.iter().rev().find(|x| x.start <= at + 0.01 && !x.who.is_empty() && at <= x.end + 0.05)?)));
        let own = who.and_then(|(s, x)| s.actors.iter().rev().find(|a| a.id == x.who)).map(|a| a.args.get("top").and_then(|v| hex(v)).unwrap_or(if a.kind == "cat" { 0xf28c38 } else { YELLOW }));
        let y = st.ground + 190.0;
        let mut x = st.w / 2.0 - total / 2.0;
        if let Some(bx) = boxes {
            bx.borrow_mut().push(("caption".into(), [x, y - size, x + total, y + size * 0.2]));
        }
        let (plain, now, edge) = look.caption;
        let now = match own {
            Some(c) if crate::look::lum(edge) < 0.5 => light(crate::look::vivid(c), 0.28),
            Some(c) => dark(crate::look::vivid(c), 0.22),
            None => now,
        };
        if l.caption_look == "box" {
            let r = cut_rect(x - 34.0, y - size * 0.98, total + 68.0, size * 1.42, words.len() as u32, 5.0);
            c.draw_path(&r, &exact(edge));
            let mut line = exact(look.ink);
            line.set_style(skia_safe::paint::Style::Stroke);
            line.set_stroke_width(7.0 * l.outline.min(1.4));
            if l.outline > 0.0 {
                c.draw_path(&r, &line);
            }
        }
        for (i, w) in words.iter().enumerate() {
            let tw = &b.words[a + i];
            let ww = g.text_width(w, f, size);
            let on = a + i == cur;
            let k = if on { 1.0 + 0.09 * (1.0 - clamp01((t - tw.start) / 0.16)) } else { 1.0 };
            let color = if on { now } else { plain };
            g.at(x + ww / 2.0, y - size * 0.34, 0.0, k, k, |g| {
                if l.caption_look == "outline" {
                    g.words(w, 0.0, size * 0.34 + 5.0, g.font(f, size), edge, edge, size * 0.27);
                    g.words(w, 0.0, size * 0.34, g.font(f, size), color, edge, size * 0.22);
                } else {
                    g.words(w, 0.0, size * 0.34, g.font(f, size), color, edge, if l.caption_look == "plain" { size * 0.16 } else { 0.0 });
                }
            });
            x += ww + size * sp;
        }
    }

    /// Worked out once for every size: which pixel belongs to which stitch or stone.
    fn cells(&self, kind: &str, w: usize, h: usize, size: usize) -> Arc<raster::Cells> {
        let key = (kind.to_string(), w, h, size);
        if let Some(c) = self.stones.read().ok().and_then(|m| m.get(&key).cloned()) {
            return c;
        }
        let c = Arc::new(raster::Cells::new(kind, w, h, size));
        if let Ok(mut m) = self.stones.write() {
            if m.len() > 7 {
                m.clear();
            }
            m.insert(key, c.clone());
        }
        c
    }

    /// Draws a whole frame, then lays the paper look over it.
    /// "over" is drawn last and stays sharp: captions and thumbnail words.
    fn render(&self, look: &Look, st: &Stage, scale: f32, t: f32, f: impl FnOnce(&Canvas), over: impl FnOnce(&Canvas)) -> Result<(i32, i32, Vec<u8>)> {
        // even sizes, as video needs
        let (w, h) = (((st.w * scale) as i32) & !1, ((st.h * scale) as i32) & !1);
        let info = skia_safe::ImageInfo::new((w, h), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
        let mut px = vec![255u8; (w * h * 4) as usize];
        {
            let mut sf = surfaces::wrap_pixels(&info, &mut px, (w * 4) as usize, None).context("surface")?;
            let c = sf.canvas();
            c.scale((scale, scale));
            f(c);
        }
        let (w, h) = (w as usize, h as usize);
        let known = self.corners.read().ok().and_then(|m| m.get(&(w, h)).cloned());
        let vig = known.unwrap_or_else(|| {
            let v = Arc::new(raster::vignette(w, h));
            if let Ok(mut m) = self.corners.write() {
                m.insert((w, h), v.clone());
            }
            v
        });
        // the fibre moves 6 times a second, like stop motion
        let k = (t * 6.0).floor() as u32;
        let l = &look.s;
        raster::finish(&mut px, w, &self.res.fibre, FIBRE, ((rnd(1, k) * 511.0) as usize, (rnd(2, k) * 511.0) as usize), &vig, l.grain, l.vignette, if l.film > 0.0 || l.fill < 0.7 { dark(look.ink.min(look.paper), 0.4) } else { 0x2a1230 });
        if l.dots > 0.0 {
            raster::dots(&mut px, w, (17.0 * scale).round() as usize, l.dots);
        }
        if l.misprint > 0.0 {
            raster::misprint(&mut px, w, (l.misprint * scale).round() as usize);
        }
        if l.pixel > 1 {
            let size = ((l.pixel as f32 * scale).round() as usize).max(2);
            if l.cell.is_empty() { raster::pixelate(&mut px, w, h, size) } else { self.cells(&l.cell, w, h, size).lay(&mut px, w) }
        }
        if l.tape > 0.0 {
            raster::tape(&mut px, w, h, t, l.tape, scale);
        }
        {
            let mut sf = surfaces::wrap_pixels(&info, &mut px, w * 4, None).context("surface")?;
            let c = sf.canvas();
            c.scale((scale, scale));
            if l.film > 0.0 {
                film(c, st, t, l.film);
            }
            let g = self.pen(c, look, t);
            for w in WORDS.take() {
                g.now(&w);
            }
            if l.tape > 0.5 {
                play_sign(&self.pen(c, look, t), st, t);
            }
            over(c);
        }
        Ok((w as i32, h as i32, px))
    }
}

/// Who is who on a split screen, and the score.
fn plates(g: &Pen, st: &Stage, sc: &Scene, t: f32, cam: &Camera) {
    let arg = |k: &str| sc.args.get(k).map(String::as_str).unwrap_or("");
    let score: Vec<i32> = arg("score").split('-').filter_map(|n| n.parse().ok()).collect();
    let y = -st.ground + if st.tall() { 262.0 } else { 88.0 };
    for (i, (key, side, tint, d)) in [("a", "l", "ca", 0x2a9d8f), ("b", "r", "cb", 0xf28c38)].into_iter().enumerate() {
        let name = arg(key);
        if name.is_empty() {
            continue;
        }
        let dir = i as f32 * 2.0 - 1.0;
        // points of this scene arrive when their star has flown up
        let won: Vec<f32> = sc.actors.iter().filter(|a| a.kind == "point" && a.args.get("side").is_some_and(|s| s == side)).map(|a| t - a.enter - 0.9).filter(|e| *e >= 0.0).collect();
        let size = (58.0f32).min(58.0 * (st.w * 0.30) / g.text_width(name, Face::Title, 58.0));
        let w = g.text_width(name, Face::Title, size) + 64.0;
        // it goes with its side, but stays in the picture
        let edge = st.w / 2.0 - w / 2.0 - 34.0;
        let x = ((dir * st.w / 4.0 - cam.x) * cam.zoom).clamp(-edge, edge);
        let c = sc.args.get(tint).and_then(|v| hex(v)).unwrap_or(d);
        let bump = won.iter().fold(1.0f32, |m, e| m.max(1.0 + 0.3 * (1.0 - e / 0.3).max(0.0)));
        g.at(x, y, -1.5 * dir, 1.0, 1.0, |g| {
            g.shape(&rrect(-w / 2.0, -48.0, w, 96.0, 22.0), c);
            g.outlined(name, 0.0, size * 0.36, Face::Title, size, 0xffffff, INK, 10.0);
        });
        if let Some(n) = score.get(i) {
            let n = (n + won.len() as i32).to_string();
            g.at(x + w / 2.0 + 8.0, y - 44.0, 0.0, bump, bump, |g| {
                g.shape(&oval(0.0, 0.0, 38.0, 38.0), YELLOW);
                g.text(&n, 0.0, 17.0, Face::Title, 48.0, INK, Align::Center);
            });
        }
    }
}

thread_local! {
    /// The words of the frame that is being drawn, for on top of the bricks.
    static WORDS: std::cell::RefCell<Vec<Word>> = const { std::cell::RefCell::new(vec![]) };
    /// The cards still have to be drawn.
    static LATE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How long a hand needs to draw something, in seconds.
const DRAW: f32 = 0.95;

/// The way of a style to bring something in, unless the script means a special one.
fn entrance<'a>(motion: &'a str, asked: &'a str, preset: bool) -> &'a str {
    let usual = matches!(asked, "pop" | "up" | "zoom" | "fade");
    match motion {
        "draw" if usual || asked == "drop" || preset => "draw",
        "puppet" if usual => "puppet",
        "squash" if matches!(asked, "pop" | "up" | "zoom") => "squash",
        "flicker" if usual => "flicker",
        "calm" if usual || asked == "drop" => "rise",
        _ => asked,
    }
}

fn exact(c: u32) -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_color(col(c));
    p
}

/// What a video recorder writes into the corner.
fn play_sign(g: &Pen, st: &Stage, t: f32) {
    let (x, y) = if st.tall() { (62.0, 196.0) } else { (60.0, 84.0) };
    let s = t as i32;
    let words = format!("{:02}:{:02}", s / 60, s % 60);
    g.c.draw_str("PLAY", (x, y), &g.res.font(Face::Tech, 46.0), &exact(0xffffff));
    g.c.draw_path(&poly(&[(x + 118.0, y - 32.0), (x + 146.0, y - 16.0), (x + 118.0, y)]), &exact(0xffffff));
    g.c.draw_str(&words, (x, y + 48.0), &g.res.font(Face::Tech, 40.0), &exact(0xffffff));
}

/// Scratches, dust and an unsteady lamp.
fn film(c: &Canvas, st: &Stage, t: f32, k: f32) {
    let n = (t * 12.0).floor() as u32;
    let mut p = exact(0xfff4d8);
    let a = |p: &mut Paint, v: f32| {
        p.set_alpha_f(v * k);
    };
    for i in 0..3 {
        if rnd(n / 5 + 9, i) > 0.45 {
            let x = rnd(n / 5, i + 20) * st.w + (rnd(n, i) - 0.5) * 5.0;
            a(&mut p, 0.10 + 0.22 * rnd(n, i + 30));
            p.set_stroke_width(1.5 + 2.0 * rnd(n / 5, i + 40));
            c.draw_line((x, 0.0), (x, st.h), &p);
        }
    }
    let mut d = exact(0x140c06);
    for i in 0..9 {
        a(&mut d, 0.5 * rnd(n, i + 50));
        let (x, y, r) = (rnd(n, i + 60) * st.w, rnd(n, i + 70) * st.h, 1.5 + rnd(n, i + 80).powi(4) * 9.0);
        c.draw_circle((x, y), r, &d);
    }
    let lamp = rnd(n, 99) - 0.5;
    let mut f = exact(if lamp > 0.0 { 0xffffff } else { 0x000000 });
    a(&mut f, lamp.abs() * 0.12);
    c.draw_rect(Rect::from_wh(st.w, st.h), &f);
}

fn place_cel(c: &Canvas, cel: &Cel, alpha: f32) {
    let mut p = Paint::default();
    p.set_alpha_f(alpha);
    let to = Rect::from_xywh(cel.left, cel.top, cel.image.width() as f32 / cel.scale, cel.image.height() as f32 / cel.scale);
    c.draw_image_rect_with_sampling_options(&cel.image, None, to, SamplingOptions::from(skia_safe::FilterMode::Linear), &p);
}

fn exit_time(a: &ActorTrack) -> f32 {
    if ["run", "walk", "left", "right", "fly", "drop"].iter().any(|k| a.exit_args.contains_key(*k)) { if a.exit_args.contains_key("walk") { 1.3 } else { 0.55 } } else { 0.2 }
}

/// Position and horizontal speed of an actor.
fn place(st: &Stage, a: &ActorTrack, t: f32, alive: bool) -> (f32, f32, f32) {
    let home = st.slot(a.args.get("at").map(String::as_str).unwrap_or("c"));
    let f = |m: &Args, k: &str| m.get(k).and_then(|v| v.parse::<f32>().ok());
    let mut p = home;
    let mut speed = 0.0;
    let edge = st.w / 2.0 + 260.0;
    match a.args.get("in").map(String::as_str) {
        Some(m @ ("walk" | "run")) if !a.preset => {
            let from = if a.args.contains_key("fromr") || (home.0 > 0.0 && !a.args.contains_key("froml")) { edge } else { -edge };
            let d = f(&a.args, "dur").unwrap_or(if m == "run" { 0.65 } else { 1.2 });
            let k = clamp01((t - a.enter) / d);
            p.0 = lerp(from, home.0, k);
            if k < 1.0 {
                speed = (home.0 - from) / d;
            }
        }
        _ => {}
    }
    let mut cur = home;
    for c in a.changes.iter().filter(|c| c.at <= t) {
        let Some(to) = c.args.get("to") else { continue };
        let to = match to.as_str() {
            "offl" => (-edge, cur.1),
            "offr" => (edge, cur.1),
            s => st.slot(s),
        };
        let dist = (to.0 - cur.0).hypot(to.1 - cur.1);
        let d = f(&c.args, "dur").unwrap_or(if alive { (dist / 620.0).clamp(0.3, 1.6) } else { 0.45 });
        let raw = clamp01((t - c.at) / d);
        let k = if alive { raw } else { out_back(raw) };
        p = (lerp(cur.0, to.0, k), lerp(cur.1, to.1, k));
        // an arc for things that are thrown
        if c.args.contains_key("arc") {
            p.1 -= (raw * std::f32::consts::PI).sin() * 320.0;
        }
        speed = if raw < 1.0 { (to.0 - cur.0) / d } else { 0.0 };
        cur = to;
    }
    let mv = |k: &str| a.args.get(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    (p.0 + mv("dx"), p.1 + mv("dy"), speed)
}

fn camera(st: &Stage, sc: &Scene, t: f32) -> Camera {
    let home = (0.0, if st.tall() { st.h * 0.43 - st.ground } else { st.h * 0.5 - st.ground });
    let len = (sc.end - sc.start).max(1.0);
    let drift = 1.0 + 0.035 * clamp01((t - sc.start) / len);
    let (mut zoom, mut x, mut y): (f32, f32, f32) = (1.0, home.0, home.1);
    let (mut dx, mut dy, mut rot, mut bump) = (0.0, 0.0, 0.0, 1.0);
    for k in sc.camera.iter().filter(|k| k.at <= t) {
        let e = t - k.at;
        let auto = k.args.contains_key("auto");
        let num = |n: &str| k.args.get(n).and_then(|v| v.parse::<f32>().ok());
        if let Some(z) = num("zoom") {
            // heads are small here: to see a face the camera has to go closer
            let host = k.args.get("on").and_then(|id| sc.actors.iter().rev().find(|a| &a.id == id && a.enter <= k.at + 0.05));
            let face = st.anime && host.is_some_and(|a| a.kind == "person");
            let z = if face && z > 1.0 { 1.0 + (z - 1.0) * 1.9 } else { z };
            // an automatic move never undoes one the script asked for
            let d = num("dur").unwrap_or(if auto { 1.7 } else { 0.42 });
            let p = if auto { smooth(e / d) } else { out_cubic(e / d) };
            if auto && (x - home.0).abs() + (y - home.1).abs() > 1.0 {
                zoom = lerp(zoom, zoom * lerp(1.0, z, 0.4), p);
            } else {
                zoom = lerp(zoom, z, p);
            }
            if !auto {
                let to = host.map_or(home, |a| {
                    let alive = a.kind == "person" || ANIMALS.contains(&a.kind.as_str());
                    let q = place(st, a, t, alive);
                    let sunk = if a.kind == "person" && a.args.contains_key("bust") { if face { 350.0 } else { 195.0 } } else { 0.0 };
                    let h = if alive { (num("up").unwrap_or(if face { 545.0 } else { 330.0 }) - sunk) * a.args.get("s").and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0) } else if q.1 == 0.0 { 130.0 } else { 0.0 };
                    (q.0, q.1 - h)
                });
                x = lerp(x, to.0, p);
                y = lerp(y, to.1, p);
            }
        }
        if k.args.contains_key("reset") {
            let p = out_cubic(e / 0.4);
            zoom = lerp(zoom, 1.0, p);
            x = lerp(x, home.0, p);
            y = lerp(y, home.1, p);
        }
        if k.args.contains_key("punch") && e < 0.35 {
            bump *= 1.0 + 0.09 * (1.0 - out_cubic(e / 0.35));
        }
        if k.args.contains_key("shake") {
            let d = num("shake").filter(|v| *v > 1.0).unwrap_or(1.0);
            let p = (1.0 - e / (0.55 * d)).max(0.0);
            dx += (t * 83.0).sin() * 22.0 * p;
            dy += (t * 97.0).cos() * 18.0 * p;
            rot += (t * 71.0).sin() * 1.1 * p;
        }
    }
    // zooming in never shows more ground than sky
    Camera { zoom: zoom * drift * bump, x, y, dx, dy, rot }
}

impl Artist for Theatre {
    fn rest(&self) {
        self.cels.clear();
        self.sets.clear();
        self.album.clear();
        crate::anime::air::forget();
        if let (Ok(mut corners), Ok(mut stones)) = (self.corners.write(), self.stones.write()) {
            corners.clear();
            stones.clear();
        }
    }

    fn frame(&self, b: &Storyboard, aspect: Aspect, t: f32, scale: f32) -> Result<Frame> {
        let look = &Look::of(b);
        let st = Stage::of(aspect, look);
        let boxes: Boxes = RefCell::new(vec![]);
        let i = b.scenes.iter().rposition(|s| s.start <= t).unwrap_or(0);
        let (w, h, rgba) = self.render(look, &st, scale, t, |c| {
            let sc = &b.scenes[i];
            let k = (t - sc.start) / TRANSITION;
            let full = Rect::from_wh(st.w, st.h);
            let clipped = |r: &skia_safe::Path, dx: f32, dy: f32, rot: f32, f: &dyn Fn()| {
                c.save();
                c.translate((dx, dy));
                c.rotate(rot, None);
                c.clip_path(r, None, Some(true));
                f();
                c.restore();
            };
            let new = |bx| self.scene(c, look, &st, sc, t, bx, false);
            let whole = skia_safe::Path::rect(full, None);
            if i > 0 && k < 1.0 {
                let old = || self.scene(c, look, &st, &b.scenes[i - 1], t, None, false);
                match sc.transition.as_str() {
                    "slide" => {
                        let q = smooth(k);
                        clipped(&whole, -q * st.w, 0.0, 0.0, &old);
                        clipped(&whole, (1.0 - q) * st.w, 0.0, 0.0, &|| new(None));
                    }
                    "whip" => {
                        let q = out_cubic(k);
                        clipped(&whole, 0.0, q * st.h, 0.0, &old);
                        clipped(&whole, 0.0, (q - 1.0) * st.h, 0.0, &|| new(None));
                    }
                    "tear" => {
                        new(None);
                        let q = in_cubic(k * 0.9 + 0.1);
                        let n = 16;
                        let edge: Vec<(f32, f32)> = (0..=n).map(|j| (st.w * 0.5 + (rnd(77, j) - 0.5) * 90.0 + (j as f32 / n as f32 - 0.5) * -260.0, st.h * j as f32 / n as f32)).collect();
                        for m in [-1.0f32, 1.0] {
                            let far = if m < 0.0 { -20.0 } else { st.w + 20.0 };
                            let mut p = vec![(far, -20.0)];
                            p.extend(edge.iter().copied());
                            p.push((far, st.h + 20.0));
                            let r = poly(&p);
                            c.save();
                            c.translate((m * q * st.w * 0.75, q * 80.0));
                            c.rotate(m * q * 7.0, None);
                            let g = self.pen(c, look, t);
                            g.line(&curve(&edge, false), CREAM, 34.0);
                            c.clip_path(&r, None, Some(true));
                            old();
                            c.restore();
                        }
                    }
                    "iris" => {
                        old();
                        let r = in_cubic(k) * (st.w.hypot(st.h) / 2.0 + 60.0) + 10.0;
                        let o = oval(st.w / 2.0, st.h * 0.44, r, r);
                        let g = self.pen(c, look, t);
                        g.line(&o, CREAM, 38.0);
                        clipped(&o, 0.0, 0.0, 0.0, &|| new(None));
                    }
                    _ => new(Some(&boxes)),
                }
            } else {
                new(Some(&boxes));
            }
        }, |c| {
            let show = match b.meta.get("captions").map(String::as_str) {
                Some("off") => false,
                Some("on") => true,
                _ => st.tall(),
            };
            if LATE.take() {
                self.cards(c, look, &st, &b.scenes[i], t, Some(&boxes));
            }
            if show {
                self.captions(c, look, &st, b, t, Some(&boxes));
            }
            let sign = b.meta.get("watermark").map(String::as_str).unwrap_or("");
            if !sign.is_empty() {
                let g = self.pen(c, look, t);
                let (x, y) = if st.tall() { (st.w / 2.0, 118.0) } else { (st.w - 40.0 - g.text_width(sign, Face::Body, 30.0) / 2.0, st.h - 34.0) };
                g.with_alpha(0.62, |g| g.words(sign, x, y, g.font(Face::Body, 30.0), 0xffffff, 0x2b2126, 5.0));
            }
        })?;
        // boxes in full-size pixels
        let boxes = boxes.into_inner().into_iter().map(|(n, r)| if n == "caption" { (n, r) } else { (n, r.map(|v| v / scale)) }).collect();
        Ok(Frame { width: w, height: h, rgba, boxes })
    }

    fn vocabulary(&self) -> (Vec<String>, Vec<String>) {
        let mut a: Vec<String> = ["person", "crowd"].iter().chain(ANIMALS).chain(widgets::TEXTY).chain(widgets::THINGS).chain(widgets::EFFECTS).chain(diagrams::NAMES).map(|s| s.to_string()).collect();
        a.extend(self.pack.names());
        a.extend(self.pack.icon_names().into_iter().map(|n| format!("icon:{n}")));
        (a, backgrounds::NAMES.iter().map(|s| s.to_string()).collect())
    }

    fn portrait(&self, kind: &str, args: &Args, style: &studio_domain::style::Style, size: u32) -> Result<Vec<u8>> {
        let look = Look::new(style);
        let look = look.front().unwrap_or(look);
        let mut args = args.clone();
        if kind == "crowd" {
            args.entry("w".into()).or_insert("500".into());
            args.entry("n".into()).or_insert("6".into());
        }
        for (k, v) in [("text", "Abc"), ("n", "100"), ("items", "one|two|three")] {
            args.entry(k.into()).or_insert(v.into());
        }
        let track = ActorTrack { id: "a".into(), kind: kind.into(), args, preset: true, ..Default::default() };
        let mut s = State::new(&track, 0.0, false);
        (s.t, s.now) = (1.3, 1.3);
        let info = skia_safe::ImageInfo::new((8, 8), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
        let mut tiny = surfaces::raster(&info, None, None).context("surface")?;
        let g = self.pen(tiny.canvas(), &look, 1.3);
        let e = self.extent(&g, kind, &s, 700.0).with_outset((24.0, 24.0));
        let e = if kind == "person" { { let w = if matches!(s.s("pose", ""), "" | "stand" | "hips" | "cheer" | "panic" | "salute" | "think" | "facepalm" | "cross" | "drink" | "sit" | "strut") { if s.has("hat") { 175.0 } else { 130.0 } } else { 225.0 }; let w = if look.chibi { w + 45.0 } else { w }; Rect::from_ltrb(-w, if s.has("hat") { -590.0 } else { -520.0 }, w, 40.0) } } else { e };
        let scale = size as f32 / e.width().max(e.height());
        let paper = raster::Paper { edge: style.edge, color: look.edge, shadow: (6.0, 8.0, 5.0, 0.28 * style.shadow) };
        let cel = self.paint(e, scale, |c| self.draw_kind(&self.pen(c, &look, 1.3), kind, &s, 700.0), Some(&paper)).context("picture")?;
        #[allow(deprecated)]
        let png = cel.image.encode(None, skia_safe::EncodedImageFormat::PNG, None).context("png")?;
        Ok(png.as_bytes().to_vec())
    }

    fn jpeg(&self, f: &Frame, quality: u32) -> Result<Vec<u8>> {
        let info = skia_safe::ImageInfo::new((f.width, f.height), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Opaque, None);
        let img = skia_safe::images::raster_from_data(&info, skia_safe::Data::new_copy(&f.rgba), f.width as usize * 4).context("picture")?;
        #[allow(deprecated)]
        let jpg = img.encode(None, skia_safe::EncodedImageFormat::JPEG, quality).context("jpeg")?;
        Ok(jpg.as_bytes().to_vec())
    }

    /// thumb: <seconds> "BIG|TEXT"
    fn thumbnail(&self, b: &Storyboard, aspect: Aspect, scale: f32) -> Result<Frame> {
        // a picture of the user is its own cover: seen whole, and with words only if somebody wrote some
        let own = b.meta.get("pictures").is_some_and(|p| p == studio_domain::album::OWN);
        let st = Stage { cover: own, ..Stage::of(aspect, &Look::of(b)) };
        let (t, text) = b.thumb();
        // a whole sentence is too small to read
        let title = if !own && b.title.split_whitespace().count() <= 5 { b.title.clone() } else { String::new() };
        let text = if text.is_empty() { title } else { text };
        let near = if own { 1.0 } else { 1.12 };
        let face = self.title_face(&text);
        let i = b.scenes.iter().rposition(|s| s.start <= t).unwrap_or(0);
        let look = &Look::of(b);
        let picture = |c: &Canvas, boxes: Option<&Boxes>| {
            c.save();
            c.translate((st.w * 0.5, st.h * 0.62));
            c.scale((near, near));
            c.translate((-st.w * 0.5, -st.h * 0.62));
            self.scene(c, look, &st, &b.scenes[i], t, boxes, true);
            c.restore();
        };
        // where the faces are: the upper part of everybody on stage
        let small: Boxes = RefCell::new(vec![]);
        self.render(look, &st, 0.25, t, |c| picture(c, Some(&small)), |_| {})?;
        let mut people: Vec<(Rect, Rect)> = small
            .borrow()
            .iter()
            .filter_map(|(id, r)| {
                let a = b.scenes[i].actors.iter().find(|a| format!("actor/{}", a.id) == *id)?;
                let r = Rect::new(r[0] * 4.0, r[1] * 4.0, r[2] * 4.0, r[3] * 4.0);
                let alive = a.kind == "person" || ANIMALS.contains(&a.kind.as_str());
                // the middle of a diagram is what the video is about, and so is the whole picture of an animal
                let (from, to) = if alive { (0.0, 0.46) } else if studio_domain::stage::is_beast(&a.kind) { (0.0, 0.9) } else if diagrams::NAMES.contains(&a.kind.as_str()) { (0.2, 0.85) } else { (0.0, 0.0) };
                let head = Rect::new(r.left, r.top + r.height() * from, r.right, r.top + r.height() * to);
                Some((head, r))
            })
            .collect();
        // a real picture has its face or its building in the middle
        let photo = photo::subject(&self.album, &st, &b.scenes[i], look.filmed()).filter(|_| b.scenes[i].bg == "photo");
        people.extend(photo);
        let (width, height, rgba) = self.render(look, &st, scale, t, |c| picture(c, None), |c| {
            let g = self.pen(c, look, t);
            // try the text in several places and sizes; big is good, on a face is bad
            let two: Vec<String> = text.split('|').map(str::to_string).collect();
            let one = vec![two.join(" ")];
            let over = |a: Rect, b: Rect| {
                let (w, h) = (a.right.min(b.right) - a.left.max(b.left), a.bottom.min(b.bottom) - a.top.max(b.top));
                w.max(0.0) * h.max(0.0)
            };
            let mut best: (f32, Vec<String>, f32, f32, f32) = (f32::MIN, two.clone(), 100.0, st.w / 2.0, 0.0);
            for lines in [&two, &one] {
                let unit = lines.iter().map(|l| g.text_width(l, face, 100.0)).fold(1.0, f32::max) / 100.0;
                for max in [0.92, 0.8, 0.66, 0.5, 0.42, 0.31] {
                    let size = (st.w * max / unit).min(if st.tall() { 250.0 } else { 260.0 });
                    let (w, h) = (unit * size, size * (0.98 * lines.len() as f32 + 0.12));
                    for fx in [0.5, 0.29, 0.71, 0.25, 0.75, 0.35, 0.65, 0.172, 0.828] {
                        for fy in 0..=12 {
                            let (lo, hi) = if st.tall() { (170.0, st.h - 420.0 - h) } else { (36.0, st.h - 50.0 - h) };
                            let top = lerp(lo, hi, fy as f32 / 12.0);
                            let r = Rect::from_xywh((st.w * fx - w / 2.0) - 24.0, top - 10.0, w + 48.0, h + 34.0);
                            if r.left < 6.0 || r.right > st.w - 6.0 {
                                continue;
                            }
                            let hide: f32 = people.iter().map(|(head, all)| over(r, *head) * 7.0 + over(r, *all) * 0.8).sum();
                            let score = w * h - hide - (top - lo) * 60.0;
                            if score > best.0 {
                                best = (score, lines.clone(), size, st.w * fx, top);
                            }
                        }
                    }
                }
            }
            let (_, lines, size, x, top) = best;
            for (i, l) in lines.iter().enumerate() {
                g.at(x, top + size * (0.86 + i as f32 * 0.98), -2.0, 1.0, 1.0, |g| {
                    let (a, b, edge) = look.caption;
                    // caption colours may be dark on a light box; big words need a dark edge
                    let edge = if crate::look::lum(edge) > 0.5 { look.ink.min(0x2b2126) } else { edge };
                    let c = if i % 2 == 1 || lines.len() == 1 { b } else { a };
                    let c = if crate::look::lum(c) < 0.45 { if i % 2 == 1 || lines.len() == 1 { YELLOW } else { CREAM } } else { c };
                    g.words(l, 8.0, 12.0, g.font(face, size), edge, edge, size * 0.2);
                    g.words(l, 0.0, 0.0, g.font(face, size), c, edge, size * 0.18);
                });
            }
        })?;
        Ok(Frame { width, height, rgba, boxes: vec![] })
    }
}
