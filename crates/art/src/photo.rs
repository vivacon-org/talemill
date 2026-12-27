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

/// "0.3,0.6": what matters in a picture.
fn point(focus: &str, or: (f32, f32)) -> (f32, f32) {
    let f: Vec<f32> = focus.split(',').filter_map(|v| v.parse().ok()).collect();
    (f.first().copied().unwrap_or(or.0), f.get(1).copied().unwrap_or(or.1))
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
    let aspect = both.0.width() as f32 / both.0.height() as f32;
    let (r, filled) = if sc.args.get("fit").is_some_and(|f| f == "whole") { (whole(st, aspect), false) } else { frame(st, aspect, filmed) };
    let middle = Rect::from_ltrb(r.left + r.width() * 0.22, r.top + r.height() * 0.18, r.right - r.width() * 0.22, r.top + r.height() * 0.80);
    // nothing is beside a picture that fills the screen
    Some((middle, if filled { middle } else { r }))
}

/// The colour around a picture if its edge has only one: paper, a wall, the sky. A comic then lies on its
/// own paper, and nobody sees where the picture ends.
fn paper(img: &Image) -> Option<u32> {
    let px = img.peek_pixels()?;
    // so many points on every side, a hair inside: the last line of a picture is often mixed
    const POINTS: i32 = 48;
    let (w, h, inside) = (img.width(), img.height(), img.width() / 250);
    let along = |i: i32, long: i32| (long - 1) * i / (POINTS - 1);
    let mut edge: Vec<[f32; 3]> = (0..POINTS)
        .flat_map(|i| [(along(i, w), inside), (along(i, w), h - 1 - inside), (inside, along(i, h)), (w - 1 - inside, along(i, h))])
        .map(|p| px.get_color(p))
        .map(|c| [c.r(), c.g(), c.b()].map(f32::from))
        .collect();
    // the one in the middle: a name written at the edge of a page does not change it
    let usual = [0, 1, 2].map(|i| {
        edge.sort_by(|a, b| a[i].total_cmp(&b[i]));
        edge.get(edge.len() / 2).map_or(0.0, |c| c[i])
    });
    let far = edge.iter().filter(|c| (0..3).any(|i| (c[i] - usual[i]).abs() > 16.0)).count() as f32;
    (far / (edge.len().max(1) as f32) < 0.15).then(|| usual.iter().fold(0, |all, v| all << 8 | *v as u32))
}

/// Where a picture lies that is always seen whole: on a phone between the top and the captions.
fn whole(st: &Stage, aspect: f32) -> Rect {
    // a photo of a phone has the form of the screen
    if st.tall() && aspect < 0.62 || !st.tall() && (1.6..2.0).contains(&aspect) {
        return Rect::from_wh(st.w, st.h);
    }
    let room = if st.cover { Rect::from_wh(st.w, st.h).with_inset((16.0, 24.0)) } else if st.tall() { Rect::from_xywh(16.0, 56.0, st.w - 32.0, 1330.0) } else { Rect::from_xywh(40.0, 24.0, st.w - 80.0, 900.0) };
    let w = room.width().min(room.height() * aspect);
    let h = w / aspect;
    // a wide one hangs a little above the middle, as pictures do
    Rect::from_xywh(room.left + (room.width() - w) / 2.0, room.top + (room.height() - h) * if st.cover { 0.5 } else { 0.55 }, w, h)
}

/// A picture of the user: all of it can be seen, and the camera goes closer to what matters in it.
#[allow(deprecated)]
fn draw_whole(c: &Canvas, st: &Stage, both: &(Image, Image), at: (f32, f32), near: f32) {
    let (img, tiny) = both;
    let full = Rect::from_wh(st.w, st.h);
    let soft = SamplingOptions::from(skia_safe::CubicResampler::mitchell());
    let frame = whole(st, img.width() as f32 / img.height() as f32);
    let paper = paper(img);
    match paper {
        Some(p) => {
            c.draw_rect(full, &Pen::plain(col(p)));
        }
        None => {
            let mut p = Paint::default();
            p.set_alpha_f(0.5);
            c.draw_image_rect_with_sampling_options(tiny, Some((&cover(tiny, full, 1.15, (0.5, 0.5)), SrcRectConstraint::Fast)), full, soft, &p);
        }
    }
    // closer: it grows over its frame, and what matters moves to the middle of the frame
    let near = near.max(1.0);
    let (w, h) = (frame.width() * near, frame.height() * near);
    let go = clamp01((near - 1.0) / 0.3);
    let place = |from: f32, long: f32, size: f32, at: f32| {
        let still = from - (size - long) * 0.5;
        // never so far that the picture leaves its frame
        // (min and max: at near = 1 both ends are the same but for a rounding error, and clamp breaks on that)
        lerp(still, from + long * 0.5 - size * at, go).max(from + long - size).min(from)
    };
    let r = Rect::from_xywh(place(frame.left, frame.width(), w, at.0), place(frame.top, frame.height(), h, at.1), w, h);
    // on a phone the captions keep their own place under it
    let floor = if st.tall() && !st.cover && frame.bottom < st.h { frame.bottom } else { st.h };
    c.save();
    c.clip_rect(Rect::new(0.0, 0.0, st.w, floor), None, true);
    let mut p = Paint::default();
    p.set_anti_alias(true);
    c.draw_image_rect_with_sampling_options(img, None, r, SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::Linear), &p);
    // paper is never quite even: the edge melts into what is around it
    if let Some(colour) = paper {
        let (a, b, soft) = (cola(colour, 1.0), cola(colour, 0.0), 14.0);
        let (from, end) = (r.top, r.bottom.min(floor));
        // softer where the drawing itself is cut
        let cut = if r.bottom > floor + 1.0 { 46.0 } else { soft };
        for (from, to, strip) in [
            ((r.left, 0.0), (r.left + soft, 0.0), Rect::from_xywh(r.left - 1.0, r.top - 1.0, soft + 1.0, h + 2.0)),
            ((r.right, 0.0), (r.right - soft, 0.0), Rect::from_xywh(r.right - soft, r.top - 1.0, soft + 1.0, h + 2.0)),
            ((0.0, from), (0.0, from + soft), Rect::from_xywh(r.left - 1.0, from - 1.0, w + 2.0, soft + 1.0)),
            ((0.0, end), (0.0, end - cut), Rect::from_xywh(r.left - 1.0, end - cut, w + 2.0, cut + 1.0)),
        ] {
            let mut p = Paint::default();
            p.set_shader(skia_safe::gradient_shader::linear((from, to), [a, b].as_slice(), None, skia_safe::TileMode::Clamp, None, None));
            c.draw_rect(strip, &p);
        }
    }
    c.restore();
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
    if arg("fit") == "whole" {
        return draw_whole(c, st, &both, point(arg("focus"), (0.5, 0.45)), near);
    }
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
    let (fx, fy) = point(arg("focus"), (0.5, 0.42));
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

#[cfg(test)]
mod tests {
    use super::*;
    use studio_domain::storyboard::Aspect;

    fn image(w: i32, h: i32, paint: impl Fn(&Canvas)) -> Image {
        let mut s = skia_safe::surfaces::raster_n32_premul((w, h)).unwrap();
        paint(s.canvas());
        s.image_snapshot()
    }

    #[test]
    fn a_page_lies_on_its_own_paper() {
        let page = image(28, 35, |c| {
            c.clear(col(0xf7efe2));
            c.draw_rect(Rect::from_xywh(4.0, 4.0, 20.0, 27.0), &Pen::plain(col(0x225588)));
        });
        assert_eq!(paper(&page), Some(0xf7efe2));
        let signed = image(28, 35, |c| {
            c.clear(col(0xf7efe2));
            c.draw_rect(Rect::from_xywh(8.0, 33.0, 9.0, 2.0), &Pen::plain(col(0x888888)));
        });
        assert_eq!(paper(&signed), Some(0xf7efe2), "a name at the edge changes nothing");
        let photo = image(28, 35, |c| {
            c.clear(col(0xf7efe2));
            c.draw_rect(Rect::from_xywh(0.0, 20.0, 28.0, 15.0), &Pen::plain(col(0x225588)));
        });
        assert_eq!(paper(&photo), None, "a photo has no paper");
    }

    #[test]
    fn the_captions_have_clean_paper() {
        let page = image(280, 350, |c| {
            c.clear(col(0xf7efe2));
            c.draw_rect(Rect::from_xywh(20.0, 20.0, 240.0, 310.0), &Pen::plain(col(0x225588)));
        });
        let both = (page.clone(), small(&page, 0.1).unwrap());
        let st = Stage::new(Aspect::Tall);
        // also at the zoom at which clamp once broke, and very near
        for near in [1.0, 1.0001, 1.035, 1.27, 1.6] {
            let seen = image(1080, 1920, |c| draw_whole(c, &st, &both, (0.5, 0.9), near));
            let px = seen.peek_pixels().unwrap();
            let at = |x, y| { let c = px.get_color((x, y)); [c.r(), c.g(), c.b()] };
            assert_eq!(at(540, 1480), [0xf7, 0xef, 0xe2], "{near}");
            assert_eq!(at(540, 700), [0x22, 0x55, 0x88], "{near}");
        }
    }

    #[test]
    fn a_picture_is_seen_whole_in_every_form() {
        for aspect in [Aspect::Tall, Aspect::Wide] {
            let st = Stage::new(aspect);
            for form in [0.8, 1.0, 1.5, 0.56, 1.78, 3.0] {
                let r = whole(&st, form);
                assert!(r.left >= 0.0 && r.top >= 0.0 && r.right <= st.w + 0.1 && r.bottom <= st.h + 0.1, "{form} {r:?}");
                let filled = r.width() >= st.w && r.height() >= st.h;
                assert!(filled || (r.width() / r.height() - form).abs() < 0.01, "{form} {r:?}");
                // the captions of a phone need their place
                assert!(filled || !st.tall() || r.bottom < 1400.0, "{form} {r:?}");
            }
        }
    }
}
