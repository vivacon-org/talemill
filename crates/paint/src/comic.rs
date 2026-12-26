//! The pictures of a comic: panels on a page, and the camera travels over it as an eye does.
use crate::plate::{Plate, soft};
use crate::{Film, air, anime::View};
use skia_safe::{Paint, PaintStyle, Path, Rect};
use std::ops::Range;
use studio_art::gfx::*;
use studio_domain::shots::{Act, Shot, Size, is_dry};

const GAP: f32 = 24.0;
/// How long the camera needs from one panel to the next.
const TRAVEL: f32 = 0.42;
/// The page is seen as a whole for a moment before it is turned.
const LOOK_BACK: f32 = 0.95;

#[derive(Debug, Clone)]
pub struct Page {
    pub shots: Range<usize>,
    /// The four corners of every panel, from the top left one on.
    pub panels: Vec<[(f32, f32); 4]>,
    pub w: f32,
    pub h: f32,
}

/// How many panels a page gets: three to five, and the last page is not left with one.
fn sizes(n: usize) -> Vec<usize> {
    match n {
        0 => vec![],
        1..=5 => vec![n],
        6 => vec![3, 3],
        7 => vec![4, 3],
        _ => [vec![4], sizes(n - 4)].concat(),
    }
}

fn page(shots: Range<usize>, all: &[Shot], tall: bool, seed: u32) -> Page {
    let rows: &[usize] = match (shots.len(), tall, seed % 2) {
        (1, ..) => &[1],
        (2, true, _) => &[1, 1],
        (2, ..) => &[2],
        (3, true, 0) => &[1, 2],
        (3, true, _) => &[2, 1],
        (3, ..) => &[1, 2],
        (4, true, 0) => &[1, 2, 1],
        (4, true, _) => &[2, 1, 1],
        (4, ..) => &[2, 2],
        (_, true, _) => &[2, 1, 2],
        _ => &[2, 3],
    };
    let w = if tall { 1000.0 } else { 1700.0 };
    let (mut panels, mut y, mut n) = (vec![], GAP * 1.6, shots.start);
    for (r, count) in rows.iter().enumerate() {
        let tilt = |k: u32, most: f32| (rnd(seed + r as u32 * 7, k) - 0.5) * 2.0 * most;
        let h = match (count, tall) { (1, true) => 690.0, (1, false) => 800.0, (2, true) => 610.0, (2, false) => 650.0, _ => 560.0 };
        let inner = w - GAP * 3.2;
        // the more happens in a panel, the more room it gets
        let weight: Vec<f32> = (0..*count).map(|k| match all[n + k] { Shot { act: Act::Shock, .. } => 1.3, Shot { size: Size::Close, .. } => 0.86, _ => 1.06 }).collect();
        let sum: f32 = weight.iter().sum();
        let (mut x, mut left) = (GAP * 1.6, 0.0);
        for k in 0..*count {
            let wide = (inner - GAP * (*count as f32 - 1.0)) * weight[k] / sum;
            // the gap between two panels stands a little askew, the edges of the page do not
            let right = if k + 1 < *count { tilt(k as u32, 34.0) } else { 0.0 };
            let (up, down) = if *count == 1 { (0.0, tilt(9, 12.0)) } else { (0.0, 0.0) };
            panels.push([(x + left, y + up), (x + wide + right, y), (x + wide - right, y + h + down), (x - left, y + h)]);
            (x, left) = (x + wide + GAP, right);
            n += 1;
        }
        y += h + GAP;
    }
    Page { shots, panels, w, h: y + GAP * 0.6 }
}

/// Shots that follow each other share pages; a map between them begins a new one.
pub fn pages(shots: &[Shot], tall: bool) -> Vec<Page> {
    let (mut out, mut from) = (vec![], 0);
    for i in 1..=shots.len() {
        if i == shots.len() || shots[i].start - shots[i - 1].end > 0.2 {
            for n in sizes(i - from) {
                out.push(page(from..from + n, shots, tall, hash(&shots[from].see)));
                from += n;
            }
        }
    }
    out
}

fn around(q: &[(f32, f32); 4]) -> Rect {
    let (xs, ys) = (q.map(|p| p.0), q.map(|p| p.1));
    Rect::from_ltrb(xs.iter().copied().fold(f32::MAX, f32::min), ys.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max), ys.iter().copied().fold(f32::MIN, f32::max))
}

/// The middle of what the camera sees, and how large it is.
#[derive(Clone, Copy)]
struct Eye {
    x: f32,
    y: f32,
    zoom: f32,
}

fn eye(r: Rect, (w, h): (f32, f32)) -> Eye {
    let tall = h > w;
    let (kw, kh) = if tall { (0.95, 0.60) } else { (0.93, 0.86) };
    Eye { x: r.center_x(), y: r.center_y(), zoom: (w * kw / r.width()).min(h * kh / r.height()) }
}

/// Dots of cheap print, larger towards the bottom.
fn dots(g: &Pen, r: Rect, colour: u32) {
    let mut path = skia_safe::PathBuilder::new();
    let step = 30.0;
    let mut row = 0;
    let mut y = r.top;
    while y < r.bottom {
        let mut x = r.left + if row % 2 == 0 { 0.0 } else { step / 2.0 };
        let size = 3.0 + 7.0 * (y - r.top) / r.height();
        while x < r.right {
            path.add_circle((x, y), size, None);
            x += step;
        }
        (y, row) = (y + step * 0.86, row + 1);
    }
    g.fill(&path.detach(), colour);
}

/// How the picture of a shot lies in its panel, "k" = 0 to 1 of its time.
fn lies(p: &Plate, s: &Shot, k: f32) -> View {
    let near = View { x: p.face.center_x(), y: p.face.center_y() + 0.05, zoom: if s.size == Size::Wide { 1.2 } else { 1.16 } };
    View { x: lerp(p.body.center_x(), near.x, k), y: lerp(p.body.center_y(), near.y, k), zoom: lerp(1.03, near.zoom, smooth(k)) }
}

/// The height at which the camera has the middle of a panel.
fn middle(h: f32, w: f32) -> f32 {
    h * if h > w { 0.425 } else { 0.485 }
}

/// Everywhere where the face is on the screen while a panel is told: no sign may lie there.
pub fn face(f: &Film, i: usize) -> Option<Rect> {
    let (w, h) = f.size();
    let (s, p) = (&f.shots[i], f.plate(i)?);
    p.figure.as_ref()?;
    let page = pages(&f.shots, h > w).into_iter().find(|p| p.shots.contains(&i))?;
    let r = around(&page.panels[i - page.shots.start]);
    let e = eye(r, (w, h));
    let mut all = Rect::default();
    for k in [0.0, 1.0] {
        let m = lies(&p, s, k).matrix((p.w, p.h), (r.width(), r.height()));
        let a = m.map_rect(Rect::from_ltrb(p.face.left * p.w, p.face.top * p.h, p.face.right * p.w, p.face.bottom * p.h)).0;
        let on = |x: f32, y: f32| (w / 2.0 + (x + r.left - e.x) * e.zoom, middle(h, w) + (y + r.top - e.y) * e.zoom);
        let ((x0, y0), (x1, y1)) = (on(a.left, a.top), on(a.right, a.bottom));
        all.join(Rect::from_ltrb(x0, y0, x1, y1));
    }
    Some(all)
}

fn panel(g: &Pen, f: &Film, i: usize, q: &[(f32, f32); 4], t: f32) {
    let (s, r) = (&f.shots[i], around(q));
    let (age, live) = (t - s.start, t < s.end);
    let k = clamp01(age / (s.end - s.start).max(0.1));
    let pop = if age < 0.26 { lerp(0.8, 1.0, out_back(age / 0.26)) } else { 1.0 };
    let ink = g.look.ink;
    let edge: Path = poly(q);
    let c = g.c;
    c.save();
    c.translate((r.center_x(), r.center_y()));
    c.scale((pop, pop));
    c.translate((-r.center_x(), -r.center_y()));
    let Some(p) = f.plate(i) else {
        g.inside(&edge, |g| f.stand_in(g, i, t.min(s.end - 0.02), r));
        g.line(&edge, ink, 8.0);
        c.restore();
        return;
    };
    let seed = hash(&s.see);
    let mut view = lies(&p, s, k);
    if s.act == Act::Shock && live {
        let shake = 0.018 * (-age * 5.0).exp();
        view.x += wander(seed, t * 17.0) * shake;
        view.y += wander(seed + 5, t * 17.0) * shake;
    }
    let mut m = view.matrix((p.w, p.h), (r.width(), r.height()));
    m.post_translate((r.left, r.top));
    let lay = |clip: &Path, back: bool| {
        c.save();
        c.clip_path(clip, None, true);
        c.concat(&m);
        if back {
            c.draw_image_rect_with_sampling_options(&p.back, None, Rect::from_wh(p.w, p.h), soft(), &Paint::default());
        }
        if let Some(figure) = &p.figure {
            let (x, y) = (p.body.center_x() * p.w, p.body.bottom * p.h);
            let grow = 1.0 + 0.03 * k;
            c.translate((x, y));
            c.scale((grow, grow));
            c.translate((-x, -y));
            Plate::lay(c, figure);
        }
        c.restore();
    };
    lay(&edge, true);
    let sc = &f.b.scenes[s.scene];
    g.inside(&edge, |g| {
        c.save();
        c.translate((r.left, r.top));
        if live && !is_dry(s) {
            air::weather(g, (r.width(), r.height()), &sc.bg, &sc.args, t);
        }
        if s.act == Act::Shock {
            let at = m.map_point((p.face.center_x() * p.w, p.face.center_y() * p.h));
            air::focus(g, (r.width(), r.height()), (at.x - r.left, at.y - r.top), seed, if live { t } else { s.end }, 0.8);
        }
        c.restore();
    });
    g.line(&edge, ink, 8.0);
    if s.act != Act::Calm && p.figure.is_some() {
        // too much happens for one panel: the figure comes out of it at the top
        let mut free = *q;
        free[0].1 -= 74.0 * smooth(age / 0.4);
        free[1].1 -= 74.0 * smooth(age / 0.4);
        lay(&poly(&free), false);
        // only the upper edge is broken
        let mut p = Paint::default();
        p.set_anti_alias(true);
        p.set_color(col(ink));
        p.set_style(PaintStyle::Stroke);
        p.set_stroke_width(8.0);
        let mut low = skia_safe::PathBuilder::new();
        low.move_to(q[1]);
        low.line_to(q[2]);
        low.line_to(q[3]);
        low.line_to(q[0]);
        c.draw_path(&low.detach(), &p);
    }
    c.restore();
}

/// A panel that is not told yet: only its frame is there, in blue pencil.
fn pencil(g: &Pen, q: &[(f32, f32); 4], seed: u32) {
    const BLUE: u32 = 0x9cc4d8;
    g.fill(&poly(q), 0xf3ead0);
    g.line(&poly(q), BLUE, 5.0);
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_color(col(BLUE));
    p.set_stroke_width(3.0);
    // the hand does not stop at the corner
    for k in 0..4 {
        let (a, b) = (q[k], q[(k + 1) % 4]);
        let long = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(1.0);
        let (x, y) = ((b.0 - a.0) / long, (b.1 - a.1) / long);
        let (over, off) = (10.0 + 12.0 * rnd(seed, k as u32), 4.0 * rnd(seed, 9 + k as u32));
        g.c.draw_line((a.0 - x * over - y * off, a.1 - y * over + x * off), (b.0 + x * over - y * off, b.1 + y * over + x * off), &p);
    }
}

/// The corner of a panel for a loud word: away from the face, the upper ones first. "half" is half its size.
fn corner(r: Rect, half: (f32, f32), face: Option<Rect>, n: usize) -> (f32, f32) {
    let left = face.is_none_or(|f| f.center_x() > r.center_x()) == (n == 1);
    let at = |left: bool, top: bool| (if left { r.left + half.0 + 14.0 } else { r.right - half.0 - 14.0 }, if top { r.top + half.1 } else { r.bottom - half.1 - 10.0 });
    let all = [at(left, n == 1), at(left, n != 1), at(!left, n == 1), at(!left, n != 1)];
    let hides = |(x, y): (f32, f32)| {
        let mut both = Rect::from_ltrb(x - half.0, y - half.1, x + half.0, y + half.1);
        if face.is_some_and(|f| both.intersect(f)) { both.width() * both.height() } else { 0.0 }
    };
    all.into_iter().min_by(|a, b| hides(*a).total_cmp(&hides(*b))).unwrap_or(all[0])
}

/// The shots as long as their panel is what one looks at: at the end of a page it is the whole page.
pub fn told(f: &Film) -> Vec<Shot> {
    let (w, h) = f.size();
    let mut all = f.shots.clone();
    for p in pages(&f.shots, h > w).iter().filter(|p| looks_back(p, &f.shots)) {
        all[p.shots.end - 1].end -= LOOK_BACK;
    }
    all
}

/// The loud sounds of a shot, in letters.
fn sounds(g: &Pen, f: &Film, i: usize, q: &[(f32, f32); 4], t: f32) {
    let (s, r) = (&f.shots[i], around(q));
    let face = f.plate(i).filter(|p| p.figure.is_some()).map(|p| {
        let m = lies(&p, s, clamp01((t - s.start) / (s.end - s.start).max(0.1))).matrix((p.w, p.h), (r.width(), r.height()));
        m.map_rect(Rect::from_ltrb(p.face.left * p.w, p.face.top * p.h, p.face.right * p.w, p.face.bottom * p.h)).0.with_offset((r.left, r.top))
    });
    let mut n = 0;
    for x in f.b.sfx.iter().filter(|x| x.at >= s.start - 0.05 && x.at < s.end) {
        let Some((text, k)) = air::sound(&x.name) else { continue };
        n += 1;
        if !(0.0..1.0).contains(&(t - x.at)) || n > 2 {
            continue;
        }
        let unit = g.text_width(text, Face::Title, 100.0) / 100.0;
        let size = (r.width() * 0.42 / unit).min(r.height() * 0.24) * k;
        let at = corner(r, (unit * size * 0.56, size * 0.8), face, n);
        air::bang(g, text, at, size, t - x.at, hash(&x.name).wrapping_add(i as u32), (0xe3261f, 0xffdf3a, g.look.ink));
    }
}

fn sheet(g: &Pen, f: &Film, page: &Page, t: f32) {
    let r = Rect::from_wh(page.w, page.h);
    g.filla(&rect(14.0, 18.0, page.w, page.h), 0x000000, 0.4);
    g.fill(&rect(r.left, r.top, r.width(), r.height()), 0xf8f1dc);
    let there: Vec<usize> = (0..page.panels.len()).filter(|k| f.shots[page.shots.start + k].start <= t).collect();
    for k in there.len()..page.panels.len() {
        pencil(g, &page.panels[k], page.shots.start as u32 * 5 + k as u32);
    }
    // the newest one lies on top: somebody may come out of it
    for k in &there {
        panel(g, f, page.shots.start + k, &page.panels[*k], t);
    }
    if let Some(k) = there.last() {
        sounds(g, f, page.shots.start + k, &page.panels[*k], t);
    }
}

/// Is the page seen as a whole before it is turned?
fn looks_back(p: &Page, shots: &[Shot]) -> bool {
    let s = &shots[p.shots.end - 1];
    p.panels.len() > 2 && s.end - s.start > 2.5
}

/// The page at this moment, with the camera over the panel that is told now.
pub fn film(g: &Pen, f: &Film, i: usize, t: f32) {
    let size = f.size();
    let (w, h) = size;
    let pages = pages(&f.shots, h > w);
    let Some(n) = pages.iter().position(|p| p.shots.contains(&i)) else { return };
    let page = &pages[n];
    let whole = |p: &Page| Eye { x: p.w / 2.0, y: p.h / 2.0, zoom: (w * 0.94 / p.w).min(h * if h > w { 0.80 } else { 0.95 } / p.h) };
    let at = |p: &Page, k: usize| eye(around(&p.panels[k]), size);
    let k = i - page.shots.start;
    let s = &f.shots[i];
    let last = i + 1 == page.shots.end;
    let backs = |p: &Page| looks_back(p, &f.shots);

    let to = at(page, k);
    let from = if k > 0 { at(page, k - 1) } else { to };
    let go = smooth((t - s.start) / TRAVEL);
    let mut e = Eye { x: lerp(from.x, to.x, go), y: lerp(from.y, to.y, go), zoom: lerp(from.zoom, to.zoom, go) };
    // half way it rises a little, as a hand that turns to the next picture
    if k > 0 {
        e.zoom *= 1.0 - 0.13 * (go * std::f32::consts::PI).sin();
    }
    e.zoom *= 1.0 + 0.035 * clamp01((t - s.start) / (s.end - s.start).max(0.1));
    if last && backs(page) {
        let away = smooth((t - (s.end - LOOK_BACK)) / 0.5);
        let all = whole(page);
        e = Eye { x: lerp(e.x, all.x, away), y: lerp(e.y, all.y, away), zoom: lerp(e.zoom, all.zoom, away) };
    }
    if f.shaken(t) {
        e.x += wander(3, t * 17.0) * 16.0;
        e.y += wander(4, t * 17.0) * 16.0;
    }

    g.fill(&rect(0.0, 0.0, w, h), 0xe9b52b);
    dots(g, Rect::from_wh(w, h), 0xd9861f);
    let c = g.c;
    let show = |page: &Page, e: Eye, dx: f32, turn: f32, t: f32| {
        c.save();
        c.translate((w / 2.0 + dx, middle(h, w)));
        c.rotate(turn, None);
        c.scale((e.zoom, e.zoom));
        c.translate((-e.x, -e.y));
        sheet(g, f, page, t);
        c.restore();
    };
    // the old page is pulled away, and the new one lies under it already
    let pull = (t - f.shots[page.shots.start].start) / 0.38;
    show(page, e, 0.0, 0.0, t);
    if n > 0 && pull < 1.0 && f.shots[page.shots.start].start - f.shots[pages[n - 1].shots.end - 1].end < 0.2 {
        let old = &pages[n - 1];
        let e = if backs(old) { whole(old) } else { at(old, old.panels.len() - 1) };
        let k = in_cubic(pull);
        show(old, e, -k * w * 1.35, -k * 9.0, f.shots[old.shots.end - 1].end - 0.01);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shots(n: usize) -> Vec<Shot> {
        (0..n).map(|i| Shot { start: i as f32 * 4.0, end: i as f32 * 4.0 + 4.0, see: format!("{i}"), ..Default::default() }).collect()
    }

    #[test]
    fn a_loud_word_does_not_lie_on_the_face() {
        let r = Rect::from_ltrb(40.0, 40.0, 960.0, 730.0);
        let half = (190.0, 90.0);
        for (face, n) in [(Rect::from_ltrb(420.0, 90.0, 560.0, 300.0), 1), (Rect::from_ltrb(80.0, 60.0, 300.0, 300.0), 1), (Rect::from_ltrb(650.0, 400.0, 900.0, 720.0), 2)] {
            let (x, y) = corner(r, half, Some(face), n);
            let word = Rect::from_ltrb(x - half.0, y - half.1, x + half.0, y + half.1);
            assert!(!word.intersects(face) && word.left > r.left && word.right < r.right && word.top >= r.top && word.bottom < r.bottom, "{word:?}");
        }
        assert_eq!(corner(r, half, None, 1), (244.0, 130.0));
    }

    #[test]
    fn every_shot_has_its_panel_on_a_page() {
        for tall in [true, false] {
            for n in 1..30 {
                let v = pages(&shots(n), tall);
                assert_eq!(v.iter().flat_map(|p| p.shots.clone()).collect::<Vec<_>>(), (0..n).collect::<Vec<_>>());
                for p in &v {
                    assert!(p.panels.len() == p.shots.len() && p.panels.len() <= 5);
                    let all: Vec<Rect> = p.panels.iter().map(around).collect();
                    assert!(all.iter().all(|r| r.left > 0.0 && r.top > 0.0 && r.right < p.w && r.bottom < p.h && r.width() > 200.0), "{p:?}");
                }
                assert!(n < 3 || v.iter().all(|p| p.panels.len() > 2));
            }
        }
        // a map between two shots begins a new page
        let mut s = shots(6);
        s[3..].iter_mut().for_each(|s| { s.start += 5.0; s.end += 5.0 });
        assert_eq!(pages(&s, true).iter().map(|p| p.panels.len()).collect::<Vec<_>>(), [3, 3]);
    }
}
