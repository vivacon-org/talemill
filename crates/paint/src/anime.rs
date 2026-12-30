//! Pictures that fill the screen, filmed as Japanese television filmed its drawings: few of them, but
//! the camera, the light and the air never stand still.
use crate::acting::{Acting, HOLD, WIND, held};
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

/// The heads of the people in a shot, from left to right. The mask also has other tall things: a hand
/// that waves, a lighthouse behind somebody.
fn people(s: &Shot, p: &Plate) -> Vec<Rect> {
    let mut all = p.heads.clone();
    if s.who.len() == 1 && s.size == Size::Wide && all.len() > 1 {
        // the painter was told where a head belongs
        let far = |r: &Rect| (r.center_x() - 0.5).hypot(r.top - 0.36);
        all.sort_by(|a, b| far(a).total_cmp(&far(b)));
    }
    all.truncate(s.who.len().max(1));
    all.sort_by(|a, b| a.left.total_cmp(&b.left));
    all
}

/// Where the face is, or all faces together.
fn seat(s: &Shot, p: &Plate) -> Rect {
    match people(s, p)[..] {
        [one] if s.size == Size::Wide && p.heads.len() > 1 => one,
        _ => p.face,
    }
}

/// The part of a shot between two cuts: when, and from where to where the camera goes.
fn beat(s: &Shot, p: &Plate, (w, h): (f32, f32), words: &[f32], seed: u32, t: f32) -> (f32, f32, View, View) {
    let (someone, turn) = (p.figure.is_some(), seed % 3);
    // a square picture is for both formats: this film sees only a part of it, around the people
    let k = (w / p.w).max(h / p.h);
    let (sx, sy) = (w / p.w / k, h / p.h / k);
    let (narrow, flat) = (someone && sx < 0.9, someone && sy < 0.9);
    let (seat, all) = (seat(s, p), people(s, p));
    let heads = match all[..] {
        [a, .., b] if s.who.len() > 1 && (narrow || flat) => Some((a, b)),
        _ => None,
    };
    // something else that is as tall as a person belongs to the figure: then only the person counts
    let alone = seat != p.face;
    let (top, tall) = if alone { (seat.top, p.body.bottom - seat.top) } else { (p.body.top, p.body.height()) };
    let middle = heads.map_or(seat.center_x(), |(a, b)| (a.left + b.right) / 2.0);
    let cx = if heads.is_some() || (alone && narrow) { middle } else if narrow { (p.body.center_x() + middle) / 2.0 } else { 0.5 };
    // everybody is larger in a flat part already, and a group must stay whole
    let most = heads.map_or(f32::MAX, |(a, b)| (sx * 0.97 / (b.right - a.left)).max(1.0));
    let near = |zoom: f32| if flat { 1.0 + (zoom - 1.0) * 0.42 } else { zoom }.min(most);
    // a flat part begins above the hat; of a large face it shows the eyes and the mouth
    let high = |zoom: f32| {
        let over = top - 0.03 + sy / 2.0 / near(zoom);
        // above somebody with a tower beside them there is room for a part of it
        let over = if alone { over - sy * 0.16 } else { over };
        if !flat { 0.5 } else if s.size == Size::Close { over.max(top + tall * 0.40) } else { over }
    };
    // a head belongs a little above the middle, because captions are below it
    let face = |zoom: f32| View { x: middle, y: if flat { high(zoom) } else { seat.center_y() + 0.07 / zoom }, zoom: near(zoom) };
    let body = View { x: if heads.is_some() || alone { middle } else { p.body.center_x() }, y: if flat { high(1.12) } else { p.body.center_y() }, zoom: near(1.12) };
    let v = |x: f32, y: f32, zoom: f32| View { x: cx + (x - 0.5) * sx, y: high(zoom) + (y - 0.5) * sy, zoom: near(zoom) };
    // two people who do not fit side by side: the camera goes from one to the other
    let group = heads.filter(|(a, b)| narrow && b.right - a.left > sx * 0.94).map(|(a, b)| (a.center_x(), b.center_x()));
    let first = match s.size {
        _ if let Some((l, r)) = group => {
            let (l, r) = if turn == 0 { (r, l) } else { (l, r) };
            (View { x: l, y: 0.5, zoom: 1.04 }, View { x: r, y: 0.5, zoom: 1.08 })
        }
        Size::Close => (v(0.5, 0.5, 1.02), face(1.10)),
        Size::Medium if someone => (v(0.5, 0.5, 1.03), face(1.14)),
        _ => match turn {
            0 => (v(0.42, 0.5, 1.14), v(0.58, 0.5, 1.14)),
            1 => (v(0.5, 0.5, 1.02), View { zoom: 1.16, ..body }),
            _ => (v(0.5, 0.60, 1.12), v(0.5, 0.44, 1.12)),
        },
    };
    let second = match s.size {
        _ if let Some((l, r)) = group => {
            let one = all[if turn == 0 { all.len() - 1 } else { 0 }];
            let v = |zoom: f32| View { x: if turn == 0 { r } else { l }, y: one.center_y() + 0.07 / zoom, zoom };
            (v(1.4), v(1.5))
        }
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
    let (one, two) = if s.size == Size::Medium && turn == 1 && group.is_none() { ((second.0, second.1), (first.1, first.0)) } else { (first, second) };
    if t < cut { (s.start, cut, one.0, one.1) } else { (cut, s.end, two.0, two.1) }
}

/// What the camera does between two cuts.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Nearer,
    Back,
    Still,
}

/// A camera that always comes nearer makes a slideshow out of a film. It never does it three times in a
/// row, whichever shots have a second cut.
fn way(i: usize, second: bool) -> Way {
    match (i % 2 == 0, second) {
        (true, false) | (false, true) => Way::Nearer,
        (true, true) => Way::Still,
        (false, false) => Way::Back,
    }
}

/// Where people really move, the camera looks on: no second cut, and it hardly comes nearer.
fn watch(s: &Shot, p: &Plate, frame: (f32, f32), seed: u32, i: usize) -> (f32, f32, View, View) {
    let size = if s.size == Size::Wide { Size::Medium } else { s.size };
    let (_, _, a, b) = beat(&Shot { size, end: s.start + 1.0, ..s.clone() }, p, frame, &[], seed, s.start);
    // from one person to the other, or the same view a little nearer
    let b = if s.who.len() > 1 && a.x != b.x && a.y == b.y { b } else { View { zoom: a.zoom * 1.05, ..a } };
    let (a, b) = if way(i, false) == Way::Back { (b, a) } else { (a, b) };
    (s.start, s.end, a, b)
}

/// The part of shot number "i" between two cuts, and the way that the camera takes in it.
fn travel(f: &Film, p: &Plate, seed: u32, i: usize, t: f32) -> (f32, f32, View, View) {
    let s = &f.shots[i];
    if f.reel(i).is_some() {
        return watch(s, p, f.size(), seed, i);
    }
    let all = beat(s, p, f.size(), &f.words, seed, t);
    if f.lively() { varied(s, i, all) } else { all }
}

/// The same part, but the camera does something else than in the shots before.
fn varied(s: &Shot, i: usize, (from, to, a, b): (f32, f32, View, View)) -> (f32, f32, View, View) {
    let (far, near) = if a.zoom <= b.zoom { (a, b) } else { (b, a) };
    let (a, b) = match way(i, from > s.start) {
        Way::Nearer => (far, near),
        Way::Back => (near, far),
        Way::Still => (far.to(near, 0.5), far.to(near, 0.5)),
    };
    (from, to, a, b)
}

/// How much of its way the camera has gone. It goes, arrives and rests; only a slide along the picture
/// takes the whole time.
fn gone(age: f32, long: f32, rest: f32, slide: bool) -> f32 {
    let go = if slide { long } else { (long * 0.6).clamp(0.5, 1.4) };
    0.88 * smooth((age - rest) / go) + 0.12 * clamp01(age / long)
}

/// Everywhere where the face is on the screen during a shot: no sign may lie there.
pub fn face(f: &Film, i: usize) -> Option<Rect> {
    let (s, p) = (&f.shots[i], f.plate(i)?);
    p.figure.as_ref()?;
    let seed = hash(&s.see).wrapping_add(i as u32);
    let r = seat(s, &p);
    let r = Rect::from_ltrb(r.left * p.w, r.top * p.h, r.right * p.w, r.bottom * p.h);
    let mut all = Rect::default();
    for t in [s.start, s.end - 0.02] {
        let (_, _, a, b) = travel(f, &p, seed, i, t);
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
    let (from, to, a, b) = travel(f, &p, seed, i, t);
    let (age, long) = (t - from, (to - from).max(0.1));
    let (lively, drawing) = (f.lively(), f.drawing(i, t));
    let shock = s.act == Act::Shock && from == s.start;
    let even = clamp01(age / long);
    // it starts at once and never quite stops
    let eased = lerp(even, out_cubic(even), 0.45);
    // the camera, and the figure in front of its background
    let (go, k) = if lively && drawing.is_none() { let go = gone(age, long, if shock { HOLD } else { 0.0 }, a.zoom == b.zoom); (go, go) } else { (eased, even) };
    let mut view = a.to(b, go);
    // right before a shock everything draws back a little
    let next = lively && f.shots.get(i + 1).is_some_and(|n| n.act == Act::Shock && s.act != Act::Shock && n.start - s.end < 0.05);
    let wind = |t: f32| if next { smooth((t - s.end + WIND) / WIND) } else { 0.0 };
    view.zoom *= 1.0 - 0.035 * wind(t);
    let mut shake = 0.0016;
    if shock {
        view.zoom *= 1.0 + 0.22 * (-age * 11.0).exp();
        shake += 0.020 * (-age * 5.5).exp();
    }
    if f.shaken(t) {
        shake += 0.012;
    }
    let run = s.act == Act::Run && (p.figure.is_some() || drawing.is_some());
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
    if let Some(d) = &drawing {
        c.draw_image_rect_with_sampling_options(&d.back, None, full, soft(), &Paint::default());
    } else if run {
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
    if drawing.is_some() {
        // everybody is in it already
    } else if let Some(figure) = &p.figure {
        c.save();
        let whole = p.body.left > 0.015 && p.body.right < 0.985;
        // nearer than the background, so it grows and moves more
        let grow = 1.0 + lerp(0.006, 0.034, k);
        let side = if whole { (b.x - a.x).signum() * (k - 0.5) * -0.012 * p.w } else { 0.0 };
        let (bx, by) = (p.body.center_x() * p.w, p.body.bottom * p.h);
        let (mut dy, mut turn) = (0.0, 0.0);
        if run {
            // as everything that was drawn: twelve times a second
            let t = if lively { held(t) } else { t };
            dy = -(t * 9.5).sin().abs() * 0.014 * p.h;
            turn = (t * 9.5).sin() * 0.9;
        }
        c.translate((bx + side, by + dy));
        c.rotate(turn, None);
        let breath = if lively { 1.0 } else { 1.0 + (t * 1.9 + seed as f32 % 6.0).sin() * 0.0032 };
        c.scale((grow, grow * breath));
        c.translate((-bx, -by));
        if run && p.body.bottom > 0.97 {
            // the picture ends at its knees: they must not come up from below
            c.translate((0.0, 0.016 * p.h));
        }
        let acting = Acting { seed: seed.wrapping_add(u32::from(from > s.start) * 7), age, long, shock, wind: wind(held(t)) };
        let (tall, half) = (p.body.height() * p.h, p.body.width() * p.w / 2.0);
        let to = |x: f32, y: f32| {
            let (dx, dy) = acting.at((x - bx) / half.max(1.0), (by - y) / tall.max(1.0));
            (x + dx * tall, y + dy * tall)
        };
        let lay = |part| if lively { Plate::bend(c, part, to) } else { Plate::lay(c, part) };
        lay(figure);
        if let Some(lids) = p.lids.as_ref().filter(|_| shut(t - s.start, seed) || (lively && acting.blinks())) {
            lay(lids);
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
        let seat = seat(s, &p);
        let at = m.map_point((seat.center_x() * p.w, seat.center_y() * p.h));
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

    const TALL: (f32, f32) = (1080.0, 1920.0);
    const WIDE: (f32, f32) = (1920.0, 1080.0);

    #[test]
    fn the_picture_always_fills_the_frame() {
        for (x, y, zoom) in [(0.0, 0.0, 1.0), (1.4, 0.5, 1.3), (0.5, -2.0, 0.4), (0.9, 0.9, 2.0)] {
            for (p, f) in [((1440.0, 2560.0), (1080.0, 1920.0)), ((2240.0, 1680.0), (1080.0, 1920.0)), ((2240.0, 1680.0), (1920.0, 1080.0))] {
                let r = View { x, y, zoom }.matrix(p, f).map_rect(Rect::from_wh(p.0, p.1)).0;
                assert!(r.left <= 0.5 && r.top <= 0.5 && r.right >= f.0 - 0.5 && r.bottom >= f.1 - 0.5, "{r:?}");
            }
        }
    }

    /// A square picture with these people (left and right side of a head, 0-1).
    fn square(heads: &[(f32, f32)]) -> Plate {
        towers(&heads.iter().map(|(l, r)| (*l, *r, 0.14)).collect::<Vec<_>>())
    }

    /// The same, and where everybody begins.
    fn towers(heads: &[(f32, f32, f32)]) -> Plate {
        let one = |back: u32, front: u32| {
            let mut s = skia_safe::surfaces::raster_n32_premul((640, 640)).unwrap();
            s.canvas().clear(skia_safe::Color::from(back));
            let mut p = Paint::default();
            p.set_color(skia_safe::Color::from(front));
            for (l, r, top) in heads {
                s.canvas().draw_rect(Rect::from_ltrb(l * 640.0, top * 640.0, r * 640.0, 640.0), &p);
            }
            s.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, 100).unwrap().as_bytes().to_vec()
        };
        Plate::new(&one(0xff808080, 0xffd02020), Some(&one(0xff000000, 0xffffffff)), None).unwrap()
    }

    /// Where a part of the picture (0-1) is on the screen.
    fn on(v: View, p: &Plate, frame: (f32, f32), r: Rect) -> Rect {
        v.matrix((p.w, p.h), frame).map_rect(Rect::from_ltrb(r.left * p.w, r.top * p.h, r.right * p.w, r.bottom * p.h)).0
    }

    #[test]
    fn both_formats_find_the_people_in_a_square() {
        let words = [11.9, 12.8];
        for size in [Size::Wide, Size::Medium, Size::Close] {
            let s = Shot { start: 10.0, end: 15.0, size, ..Default::default() };
            // somebody at the side, too: the tall film goes there
            for heads in [(0.4, 0.6), (0.14, 0.32), (0.7, 0.9)] {
                let p = square(&[heads]);
                for (frame, seed, t) in [TALL, WIDE].into_iter().flat_map(|f| [0, 1, 2].into_iter().flat_map(move |n| [10.5, 14.0].map(|t| (f, n, t)))) {
                    let (_, _, a, b) = beat(&s, &p, frame, &words, seed, t);
                    for v in [a, b] {
                        // the hat may be cut, the face not; of a near one it is lower in the picture
                        let (top, bottom) = if size == Size::Close { (0.30, 0.56) } else { (0.22, 0.34) };
                        let r = on(v, &p, frame, Rect::from_ltrb(heads.0 + 0.03, top, heads.1 - 0.03, bottom));
                        assert!(r.left >= 0.0 && r.right <= frame.0 && r.top >= 0.0 && r.bottom <= frame.1, "{size:?} {heads:?} {frame:?} {seed} {t}: {r:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_camera_does_not_do_the_same_all_the_time() {
        // every mixture of shots with and without a second cut
        for mix in 0..256usize {
            let ways: Vec<Way> = (0..8).flat_map(|i| [Some(way(i, false)), (mix >> i & 1 == 1).then(|| way(i, true))]).flatten().collect();
            assert!(ways.windows(3).all(|w| w[0] != w[1] || w[1] != w[2]), "{mix}: {ways:?}");
        }
        let p = square(&[(0.4, 0.6)]);
        let s = Shot { start: 10.0, end: 12.0, size: Size::Close, ..Default::default() };
        let zooms = |i: usize| { let (_, _, a, b) = varied(&s, i, beat(&s, &p, TALL, &[], 1, 10.5)); (a.zoom, b.zoom) };
        let (near, back) = (zooms(0), zooms(1));
        assert!(near.0 < near.1 && near == (back.1, back.0), "{near:?} {back:?}");
        // where people move it hardly does anything
        let (_, end, a, b) = watch(&Shot { end: 15.0, ..s.clone() }, &p, TALL, 1, 0);
        assert!(end == 15.0 && a.x == b.x && a.zoom < b.zoom && b.zoom < a.zoom * 1.06, "{a:?} {b:?}");
        // it arrives, and then it almost rests
        assert!(gone(1.4, 4.0, 0.0, false) > 0.9 && gone(0.4, 4.0, HOLD, false) < 0.02 && gone(4.0, 4.0, 0.0, true) > 0.999);
    }

    #[test]
    fn a_lighthouse_is_nobody() {
        // somebody left of the middle, and a tower at the right that the mask took with them
        let p = towers(&[(0.28, 0.38, 0.37), (0.58, 0.72, 0.03)]);
        let s = Shot { start: 10.0, end: 15.0, size: Size::Wide, who: vec![Default::default()], ..Default::default() };
        for (frame, seed, t) in [TALL, WIDE].into_iter().flat_map(|f| [0, 1, 2].into_iter().flat_map(move |n| [10.5, 14.0].map(|t| (f, n, t)))) {
            let (_, _, a, b) = beat(&s, &p, frame, &[11.9, 12.8], seed, t);
            for v in [a, b] {
                let r = on(v, &p, frame, Rect::from_ltrb(0.28, 0.40, 0.38, 0.48));
                assert!(r.left >= 0.0 && r.right <= frame.0 && r.top >= 0.0 && r.bottom <= frame.1, "{frame:?} {seed} {t}: {r:?}");
            }
        }
        // a hand that waves is not one of the two
        let p = towers(&[(0.2, 0.34, 0.14), (0.5, 0.64, 0.2), (0.7, 0.78, 0.5)]);
        let two = Shot { who: vec![Default::default(), Default::default()], ..s };
        assert_eq!((p.heads.len(), people(&two, &p).len()), (3, 2));
        assert!(people(&two, &p)[1].right < 0.66);
    }

    #[test]
    fn the_tall_film_goes_from_one_person_to_the_other() {
        let p = square(&[(0.1, 0.3), (0.7, 0.9)]);
        assert_eq!(p.heads.len(), 2);
        let s = Shot { start: 10.0, end: 15.0, size: Size::Medium, who: vec![Default::default(), Default::default()], ..Default::default() };
        let words = [11.9, 12.8];
        let seen = |v: View, frame, n: usize| { let r = on(v, &p, frame, p.heads[n]); r.left >= -1.0 && r.right <= frame.0 + 1.0 };
        let (_, _, a, b) = beat(&s, &p, TALL, &words, 1, 11.0);
        assert!(seen(a, TALL, 0) && !seen(a, TALL, 1) && seen(b, TALL, 1), "{a:?} {b:?}");
        // then nearer to one of them, not to the empty place between them
        let (_, _, a, _) = beat(&s, &p, TALL, &words, 1, 14.0);
        assert!(seen(a, TALL, 0) && a.zoom > 1.3, "{a:?}");
        // the wide film has room for both
        for t in [11.0, 14.0] {
            let (_, _, a, b) = beat(&s, &p, WIDE, &words, 1, t);
            assert!([a, b].iter().all(|v| seen(*v, WIDE, 0) && seen(*v, WIDE, 1)), "{a:?} {b:?}");
        }
        // a picture that has the shape of the film is filmed as before
        let (picture, mask) = crate::plate::tests::example(360, 640);
        let p = Plate::new(&picture, Some(&mask), None).unwrap();
        assert_eq!(beat(&s, &p, TALL, &words, 1, 14.0).3, View { x: 0.5, y: 0.5, zoom: 1.03 });
    }

    #[test]
    fn a_long_shot_is_cut_between_two_words() {
        let (picture, mask) = crate::plate::tests::example(360, 640);
        let p = Plate::new(&picture, Some(&mask), None).unwrap();
        let s = Shot { start: 10.0, end: 15.0, size: Size::Medium, ..Default::default() };
        let words = [10.2, 11.9, 12.8, 14.6];
        let (a, b) = (beat(&s, &p, TALL, &words, 0, 11.0), beat(&s, &p, TALL, &words, 0, 14.0));
        assert_eq!((a.0, a.1, b.0, b.1), (10.0, 12.8, 12.8, 15.0));
        assert!(b.2.zoom > a.3.zoom + 0.2, "the second one is nearer");
        let short = Shot { end: 12.5, ..s };
        assert_eq!(beat(&short, &p, TALL, &words, 0, 12.0).1, 12.5);
        // eyes are open most of the time
        let n = (0..1000).filter(|i| shut(*i as f32 / 100.0, 3)).count();
        assert!((30..70).contains(&n), "{n}");
    }
}
