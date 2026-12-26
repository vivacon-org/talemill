//! Pictures that fill the screen, filmed as Japanese television filmed its drawings: few of them, but
//! the camera, the light and the air never stand still.
use crate::plate::{Plate, soft};
use crate::{Film, air};
use skia_safe::{Matrix, Paint, Rect, TileMode, image_filters};
use studio_art::gfx::*;
use studio_domain::shots::{Act, Shot, Size, is_dry};

/// A shot that is longer gets a second cut, to another part of the same picture.
const LONG: f32 = 3.3;

/// Where the camera looks (0-1 of the picture) and how near it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

impl View {
    fn to(self, o: View, k: f32) -> View {
        View { x: lerp(self.x, o.x, k), y: lerp(self.y, o.y, k), zoom: lerp(self.zoom, o.zoom, k) }
    }
    /// From the picture to a frame of this size; the picture always fills it.
    pub fn matrix(self, p: (f32, f32), (w, h): (f32, f32)) -> Matrix {
        let k = (w / p.0).max(h / p.1) * self.zoom.max(1.0);
        let (hw, hh) = (w / 2.0 / k, h / 2.0 / k);
        let (x, y) = ((self.x * p.0).clamp(hw, (p.0 - hw).max(hw)), (self.y * p.1).clamp(hh, (p.1 - hh).max(hh)));
        let mut m = Matrix::translate((w / 2.0, h / 2.0));
        m.pre_scale((k, k), None);
        m.pre_translate((-x, -y));
        m
    }
}

/// The part of a shot between two cuts: when, and from where to where the camera goes.
fn beat(s: &Shot, p: &Plate, words: &[f32], seed: u32, t: f32) -> (f32, f32, View, View) {
    // a head belongs a little above the middle, because captions are below it
    let face = |zoom: f32| View { x: p.face.center_x(), y: p.face.center_y() + 0.07 / zoom, zoom };
    let body = View { x: p.body.center_x(), y: p.body.center_y(), zoom: 1.12 };
    let v = |x: f32, y: f32, zoom: f32| View { x, y, zoom };
    let (someone, turn) = (p.figure.is_some(), seed % 3);
    let first = match s.size {
        Size::Close => (v(0.5, 0.5, 1.02), face(1.10)),
        Size::Medium if someone => (v(0.5, 0.5, 1.03), face(1.14)),
        _ => match turn {
            0 => (v(0.42, 0.5, 1.14), v(0.58, 0.5, 1.14)),
            1 => (v(0.5, 0.5, 1.02), View { zoom: 1.16, ..body }),
            _ => (v(0.5, 0.60, 1.12), v(0.5, 0.44, 1.12)),
        },
    };
    let second = match s.size {
        _ if !someone => (v(0.38, 0.55, 1.42), v(0.50, 0.50, 1.50)),
        Size::Close => (face(1.34), face(1.42)),
        Size::Medium => (face(1.55), face(1.66)),
        // somebody far away is small: nearer than this the picture gets soft
        Size::Wide => (face(1.5), face(1.62)),
    };
    let long = s.end - s.start;
    let middle = s.start + long * 0.54;
    let cut = words.iter().copied().filter(|w| *w - s.start > 1.3 && s.end - *w > 1.2).min_by(|a, b| (a - middle).abs().total_cmp(&(b - middle).abs()));
    let Some(cut) = cut.filter(|_| long > LONG) else { return (s.start, s.end, first.0, first.1) };
    // sometimes the face comes first, and then everything around it
    let (one, two) = if s.size == Size::Medium && turn == 1 { ((second.0, second.1), (first.1, first.0)) } else { (first, second) };
    if t < cut { (s.start, cut, one.0, one.1) } else { (cut, s.end, two.0, two.1) }
}

/// Everywhere where the face is on the screen during a shot: no sign may lie there.
pub fn face(f: &Film, i: usize) -> Option<Rect> {
    let (s, p) = (&f.shots[i], f.plate(i)?);
    p.figure.as_ref()?;
    let seed = hash(&s.see).wrapping_add(i as u32);
    let r = Rect::from_ltrb(p.face.left * p.w, p.face.top * p.h, p.face.right * p.w, p.face.bottom * p.h);
    let mut all = Rect::default();
    for t in [s.start, s.end - 0.02] {
        let (_, _, a, b) = beat(s, &p, &f.words, seed, t);
        for v in [a, b] {
            all.join(v.matrix((p.w, p.h), f.size()).map_rect(r).0);
        }
    }
    Some(all)
}

/// One shot, without captions and cards.
pub fn draw(g: &Pen, f: &Film, i: usize, t: f32) {
    let (c, s, (w, h)) = (g.c, &f.shots[i], f.size());
    let Some(p) = f.plate(i) else { return f.stand_in(g, i, t, Rect::from_wh(w, h)) };
    let seed = hash(&s.see).wrapping_add(i as u32);
    let (from, to, a, b) = beat(s, &p, &f.words, seed, t);
    let (age, k) = (t - from, clamp01((t - from) / (to - from).max(0.1)));
    // it starts at once and never quite stops
    let mut view = a.to(b, lerp(k, out_cubic(k), 0.45));
    let shock = s.act == Act::Shock && from == s.start;
    let mut shake = 0.0016;
    if shock {
        view.zoom *= 1.0 + 0.22 * (-age * 11.0).exp();
        shake += 0.020 * (-age * 5.5).exp();
    }
    if f.shaken(t) {
        shake += 0.012;
    }
    let run = s.act == Act::Run && p.figure.is_some();
    if run {
        shake += 0.003;
    }
    let quick = if shake > 0.003 { 17.0 } else { 0.7 };
    view.x += wander(seed, t * quick) * shake;
    view.y += wander(seed + 9, t * quick) * shake;
    view.zoom = view.zoom.max(1.0 + shake * 2.0);

    let m = view.matrix((p.w, p.h), (w, h));
    c.save();
    c.concat(&m);
    let full = Rect::from_wh(p.w, p.h);
    if run {
        // who runs stays in the picture, and the world flies past
        let k = p.w / p.streaks.width() as f32;
        let mut local = Matrix::translate((-(t * p.w * 1.35) % (p.w * 2.0), 0.0));
        local.pre_scale((k, k), None);
        let mut paint = Paint::default();
        paint.set_shader(p.streaks.to_shader((TileMode::Mirror, TileMode::Clamp), soft(), &local));
        c.draw_rect(full, &paint);
    } else {
        c.draw_image_rect_with_sampling_options(&p.back, None, full, soft(), &Paint::default());
    }
    if let Some(figure) = &p.figure {
        c.save();
        let whole = p.body.left > 0.015 && p.body.right < 0.985;
        // nearer than the background, so it grows and moves more
        let grow = 1.0 + lerp(0.006, 0.034, k);
        let side = if whole { (b.x - a.x).signum() * (k - 0.5) * -0.012 * p.w } else { 0.0 };
        let breath = 1.0 + (t * 1.9 + seed as f32 % 6.0).sin() * 0.0032;
        let (bx, by) = (p.body.center_x() * p.w, p.body.bottom * p.h);
        let (mut dy, mut turn) = (0.0, 0.0);
        if run {
            dy = -(t * 9.5).sin().abs() * 0.014 * p.h;
            turn = (t * 9.5).sin() * 0.9;
        }
        c.translate((bx + side, by + dy));
        c.rotate(turn, None);
        c.scale((grow, grow * breath));
        c.translate((-bx, -by));
        if run && p.body.bottom > 0.97 {
            // the picture ends at its knees: they must not come up from below
            c.translate((0.0, 0.016 * p.h));
        }
        Plate::lay(c, figure);
        if let Some(lids) = p.lids.as_ref().filter(|_| shut(t - s.start, seed)) {
            Plate::lay(c, lids);
        }
        c.restore();
    } else if let Some(lids) = p.lids.as_ref().filter(|_| shut(t - s.start, seed)) {
        Plate::lay(c, lids);
    }
    c.restore();

    let sc = &f.b.scenes[s.scene];
    if !is_dry(s) {
        air::weather(g, (w, h), &sc.bg, &sc.args, t);
    }
    if run {
        air::wind(g, (w, h), seed, t);
    }
    if shock {
        let at = m.map_point((p.face.center_x() * p.w, p.face.center_y() * p.h));
        air::focus(g, (w, h), (at.x, at.y), seed, t, 0.85 * clamp01((1.5 - age) / 0.5));
        if i == 0 || f.shots[i - 1].act != Act::Shock {
            air::flash(g, (w, h), age);
        }
    }
}

/// Eyes close for a tenth of a second, every two or three seconds.
fn shut(age: f32, seed: u32) -> bool {
    let (turn, rest) = ((age / 2.3) as u32, age % 2.3);
    let at = 0.7 + rnd(seed, turn) * 1.2;
    (at..at + 0.11).contains(&rest)
}

/// How long a whip pan takes, before and after the cut.
const BEFORE: f32 = 0.10;
const AFTER: f32 = 0.20;

/// The shot at this moment; between two places the camera is torn around.
pub fn film(g: &Pen, f: &Film, i: usize, t: f32) {
    let whips = |i: usize| i > 0 && f.shots[i].scene != f.shots[i - 1].scene && matches!(f.b.scenes[f.shots[i].scene].transition.as_str(), "slide" | "whip" | "tear") && f.shots[i].start - f.shots[i - 1].end < 0.2;
    let s = &f.shots[i];
    // -1 .. 0 while it leaves, 1 .. 0 while the next one arrives
    let k = if whips(i) && t < s.start + AFTER {
        1.0 - out_cubic((t - s.start) / AFTER)
    } else if i + 1 < f.shots.len() && whips(i + 1) && t > s.end - BEFORE {
        -in_cubic(1.0 - (s.end - t) / BEFORE)
    } else {
        0.0
    };
    let (w, h) = f.size();
    let still = (k.abs() > 0.004).then(|| f.picture(|g| draw(g, f, i, t))).flatten();
    let Some(still) = still else { return draw(g, f, i, t) };
    let mut local = Matrix::translate((k * w * 0.8, 0.0));
    local.pre_scale((w / still.width() as f32, h / still.height() as f32), None);
    let mut p = Paint::default();
    p.set_shader(still.to_shader((TileMode::Mirror, TileMode::Clamp), soft(), &local));
    p.set_image_filter(image_filters::blur((k.abs() * 95.0, 0.5), TileMode::Mirror, None, None));
    g.c.draw_rect(Rect::from_wh(w, h), &p);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_always_fills_the_frame() {
        for (x, y, zoom) in [(0.0, 0.0, 1.0), (1.4, 0.5, 1.3), (0.5, -2.0, 0.4), (0.9, 0.9, 2.0)] {
            for (p, f) in [((1440.0, 2560.0), (1080.0, 1920.0)), ((2240.0, 1680.0), (1080.0, 1920.0)), ((2240.0, 1680.0), (1920.0, 1080.0))] {
                let r = View { x, y, zoom }.matrix(p, f).map_rect(Rect::from_wh(p.0, p.1)).0;
                assert!(r.left <= 0.5 && r.top <= 0.5 && r.right >= f.0 - 0.5 && r.bottom >= f.1 - 0.5, "{r:?}");
            }
        }
    }

    #[test]
    fn a_long_shot_is_cut_between_two_words() {
        let (picture, mask) = crate::plate::tests::example(360, 640);
        let p = Plate::new(&picture, Some(&mask), None).unwrap();
        let s = Shot { start: 10.0, end: 15.0, size: Size::Medium, ..Default::default() };
        let words = [10.2, 11.9, 12.8, 14.6];
        let (a, b) = (beat(&s, &p, &words, 0, 11.0), beat(&s, &p, &words, 0, 14.0));
        assert_eq!((a.0, a.1, b.0, b.1), (10.0, 12.8, 12.8, 15.0));
        assert!(b.2.zoom > a.3.zoom + 0.2, "the second one is nearer");
        let short = Shot { end: 12.5, ..s };
        assert_eq!(beat(&short, &p, &words, 0, 12.0).1, 12.5);
        // eyes are open most of the time
        let n = (0..1000).filter(|i| shut(*i as f32 / 100.0, 3)).count();
        assert!((30..70).contains(&n), "{n}");
    }
}
