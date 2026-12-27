//! Real pictures: shown as they are, only the camera moves over them.
use crate::gfx::*;
use crate::stage::Stage;
use skia_safe::{Canvas, Image, Paint, Rect, SamplingOptions, canvas::SrcRectConstraint};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use studio_domain::files;
use studio_domain::ports::Files;
use studio_domain::storyboard::Scene;

#[derive(Default)]
pub struct Album {
    /// Without it no picture is ever there.
    pub files: Option<Arc<dyn Files>>,
    /// The picture and a tiny one for the blurred background.
    seen: RwLock<HashMap<String, Option<Arc<(Image, Image)>>>>,
}

impl Album {
    /// Forgets the pictures; the next one that is wanted is read again.
    pub fn clear(&self) {
        if let Ok(mut m) = self.seen.write() {
            m.clear();
        }
    }
    pub fn get(&self, name: &str) -> Option<Arc<(Image, Image)>> {
        if let Some(x) = self.seen.read().ok()?.get(name) {
            return x.clone();
        }
        let safe = !name.is_empty() && !name.contains("..") && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'));
        let load = || {
            let files = self.files.as_ref().filter(|_| safe)?;
            let raw = files.read(&files::picture(name)).unwrap_or_else(|e| { log::warn!("{e:#}"); None })?;
            let img = Image::from_encoded(skia_safe::Data::new_copy(&raw))?;
            let k = (2400.0 / img.width().max(img.height()) as f32).min(1.0);
            Some(Arc::new((small(&img, k)?, small(&img, 28.0 / img.width() as f32)?)))
        };
        let x = load();
        let mut m = self.seen.write().ok()?;
        if m.len() > 40 {
            m.clear();
        }
        // a file that is not there may come later
        if x.is_some() {
            m.insert(name.to_string(), x.clone());
        }
        x
    }
}

fn small(img: &Image, k: f32) -> Option<Image> {
    let (w, h) = (((img.width() as f32 * k) as i32).max(2), ((img.height() as f32 * k) as i32).max(2));
    let mut s = skia_safe::surfaces::raster_n32_premul((w, h))?;
    let smooth = SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::Linear);
    s.canvas().draw_image_rect_with_sampling_options(img, None, Rect::from_iwh(w, h), smooth, &Paint::default());
    Some(s.image_snapshot())
}

/// The part of a picture that fills a frame, "zoom" times closer, around a point 0-1.
fn cover(img: &Image, frame: Rect, zoom: f32, at: (f32, f32)) -> Rect {
    let (iw, ih) = (img.width() as f32, img.height() as f32);
    let k = (frame.width() / iw).max(frame.height() / ih) * zoom;
    let (w, h) = (frame.width() / k, frame.height() / k);
    Rect::from_xywh((at.0 * iw - w / 2.0).clamp(0.0, iw - w), (at.1 * ih - h / 2.0).clamp(0.0, ih - h), w, h)
}

/// Where the picture hangs, and whether it fills the whole screen.
fn frame(st: &Stage, aspect: f32, filmed: bool) -> (Rect, bool) {
    if !st.tall() && (1.25..2.3).contains(&aspect) || filmed && st.tall() && aspect < 1.6 {
        return (Rect::from_wh(st.w, st.h), true);
    }
    let r = if filmed && st.tall() {
        // from edge to edge, as a film shows a wide picture
        let h = (st.w / aspect).clamp(700.0, 900.0);
        Rect::from_xywh(0.0, 790.0 - h / 2.0, st.w, h)
    } else if st.tall() {
        let (w, h) = (1000.0, (1000.0 / aspect).clamp(740.0, 1180.0));
        Rect::from_xywh((st.w - w) / 2.0, 800.0 - h / 2.0, w, h)
    } else {
        let h = 930.0;
        let w = (h * aspect).clamp(640.0, 1700.0);
        Rect::from_xywh((st.w - w) / 2.0, (st.h - h) / 2.0, w, h)
    };
    (r, false)
}

/// What nobody may write on: the middle of the picture, where the face or the building is, and
/// what is better left alone too: the whole picture when there is room beside it.
pub fn subject(album: &Album, st: &Stage, sc: &Scene, filmed: bool) -> Option<(Rect, Rect)> {
    let both = album.get(sc.args.get("file")?)?;
    let (r, filled) = frame(st, both.0.width() as f32 / both.0.height() as f32, filmed);
    let middle = Rect::from_ltrb(r.left + r.width() * 0.22, r.top + r.height() * 0.18, r.right - r.width() * 0.22, r.top + r.height() * 0.80);
    // nothing is beside a picture that fills the screen
    Some((middle, if filled { middle } else { r }))
}

/// Fills the screen; "near" is how much closer the camera of the scene is.
pub fn draw(c: &Canvas, g: &Pen, album: &Album, st: &Stage, sc: &Scene, t: f32, near: f32) {
    let full = Rect::from_wh(st.w, st.h);
    c.draw_rect(full, &g.paint(0x17161c));
    let arg = |k: &str| sc.args.get(k).map(String::as_str).unwrap_or("");
    let Some(both) = album.get(arg("file")) else {
        g.text("This picture is missing", st.w / 2.0, st.h * 0.42, Face::Title, 60.0, 0xf4efe6, Align::Center);
        return;
    };
    let (img, tiny) = (&both.0, &both.1);
    let aspect = img.width() as f32 / img.height() as f32;
    let soft = SamplingOptions::from(skia_safe::CubicResampler::mitchell());
    let show = |img: &Image, from: Rect, to: Rect, how: SamplingOptions, a: f32| {
        let mut p = Paint::default();
        p.set_anti_alias(true);
        p.set_alpha_f(a);
        c.draw_image_rect_with_sampling_options(img, Some((&from, SrcRectConstraint::Fast)), to, how, &p);
    };
    // the same picture, far out of focus, fills what is left
    show(tiny, cover(tiny, full, 1.15, (0.5, 0.5)), full, soft, 0.42);

    let filmed = g.look.filmed();
    let (frame, filled) = frame(st, aspect, filmed);
    // slow movement over the whole scene
    let k = smooth(clamp01(t / (sc.end - sc.start).max(1.0)) * 0.9 + 0.05);
    let f: Vec<f32> = arg("focus").split(',').filter_map(|v| v.parse().ok()).collect();
    let (fx, fy) = (f.first().copied().unwrap_or(0.5), f.get(1).copied().unwrap_or(0.42));
    let (zoom, at) = match arg("move") {
        "out" => (lerp(1.22, 1.03, k), (lerp(fx, 0.5, k), lerp(fy, 0.5, k))),
        "left" => (1.18, (lerp(0.66, 0.34, k), fy)),
        "right" => (1.18, (lerp(0.34, 0.66, k), fy)),
        "still" => (1.0, (fx, fy)),
        // a wide picture in a tall film: the camera travels over it
        "" if filmed && filled && st.tall() && aspect > 0.75 => (1.04, (lerp((fx - 0.17).max(0.0), (fx + 0.17).min(1.0), k), fy)),
        _ => (lerp(1.03, 1.24, k), (lerp(0.5, fx, k), lerp(0.5, fy, k))),
    };
    if !filled && !filmed {
        let mut p = Paint::default();
        p.set_color(cola(0x000000, 0.45));
        p.set_mask_filter(skia_safe::MaskFilter::blur(skia_safe::BlurStyle::Normal, 22.0, None));
        c.draw_rect(frame.with_offset((0.0, 16.0)), &p);
        let mut p = Paint::default();
        p.set_color(col(0xf6f1e7));
        c.draw_rect(frame.with_outset((12.0, 12.0)), &p);
    }
    show(img, cover(img, frame, zoom * near.max(1.0), at), frame, SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::None), 1.0);
    let credit = arg("credit");
    if !credit.is_empty() {
        let size = if st.tall() { 25.0 } else { 23.0 };
        let font = g.font(Face::Body, size);
        let w = g.text_width(credit, Face::Body, size);
        let (x, y) = (frame.right - 18.0 - w / 2.0, frame.bottom - 18.0);
        g.with_alpha(0.86, |g| g.words(credit, x, y, font, 0xffffff, 0x101014, 5.0));
    }
}
