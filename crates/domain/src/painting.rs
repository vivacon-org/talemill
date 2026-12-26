//! What a painter gets: for every shot of a film the words, the size and the pictures of its people.
//! A picture is called after all of that, so it is painted once, and again when something changes.
use crate::files::fnv;
use crate::shots::{Act, Figure, Shot, Size, is_painted, shots, weather};
use crate::storyboard::{Aspect, Storyboard};
use std::collections::BTreeSet;

/// The folder of the painted pictures, in the folder of a video.
pub const FOLDER: &str = "painted";
/// Where a storyboard says which folder its video has.
pub const PLACE: &str = "place";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Order {
    /// The name of the picture, without its folder.
    pub file: String,
    /// What the page says while it is painted.
    pub about: String,
    pub words: String,
    pub width: u32,
    pub height: u32,
    pub seed: u64,
    /// The names of the portraits that it needs.
    pub like: Vec<String>,
    /// For the film: how large it is there, on its long side. 0 = only for the painter.
    pub large: u32,
    /// The picture in "like" with closed eyes: only its face is painted.
    pub eyes: bool,
    /// Somebody is near: a picture without a figure would be a mistake.
    pub someone: bool,
}

/// The file that says where in a picture somebody stands.
pub fn figure(file: &str) -> String {
    format!("{}-figure.png", file.trim_end_matches(".jpg"))
}

/// The file of the same picture with closed eyes.
pub fn shut(file: &str) -> String {
    format!("{}-shut.jpg", file.trim_end_matches(".jpg"))
}

/// The place of the picture that shows a style; it belongs to no channel.
pub fn sample(style: &str) -> String {
    format!("{}/.styles/{}", crate::files::FILMS, crate::files::plain(style))
}

/// Where the pictures of a film are, if it has a place.
pub fn folder(b: &Storyboard) -> Option<String> {
    b.meta.get(PLACE).filter(|p| !p.is_empty()).map(|p| format!("{p}/{FOLDER}"))
}

/// A face that is large in the picture closes its eyes now and then.
fn blinks(b: &Storyboard, s: &Shot) -> bool {
    b.style.staging != "comic" && s.size == Size::Close && s.act != Act::Run && !s.who.is_empty() && s.end - s.start > 2.0
}

/// What is cut from a picture: one format, or both from a square.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cut {
    Only(Aspect),
    Both,
}

/// Every point costs time, and heat makes the computer slower still. So only somebody far away, whose
/// face is small, gets many of them. Panels of a page are the same in both formats.
fn size(comic: bool, cut: Cut, many: bool) -> (u32, u32) {
    match (comic, cut, many) {
        (true, _, true) => (832, 624),
        (true, _, false) => (768, 576),
        (_, Cut::Both, true) => (704, 704),
        (_, Cut::Both, false) => (640, 640),
        (_, Cut::Only(Aspect::Tall), true) => (512, 912),
        (_, Cut::Only(Aspect::Tall), false) => (448, 800),
        (_, Cut::Only(Aspect::Wide), true) => (912, 512),
        (_, Cut::Only(Aspect::Wide), false) => (800, 448),
    }
}

fn named(o: Order, before: &str) -> Order {
    let key = fnv(&format!("{}|{}x{}|{}|{}", o.words, o.width, o.height, o.seed, o.like.join(",")));
    Order { file: format!("{before}{key:016x}.jpg"), ..o }
}

/// Somebody alone, for the painter to look at.
fn portrait(b: &Storyboard, f: &Figure) -> Order {
    let words = format!("{}. Character portrait of one person, upper body, both arms down, plain light grey background: {}, calm face", b.style.brush, f.look);
    named(Order { about: format!("How the {} looks", f.name), words, width: 384, height: 512, seed: fnv(&f.look) % 100_000, ..Default::default() }, "who-")
}

/// As large as every picture was in the first version.
fn first_size(comic: bool, a: Aspect) -> (u32, u32) {
    match (comic, a) {
        (true, _) => (896, 672),
        (_, Aspect::Tall) => (576, 1024),
        (_, Aspect::Wide) => (1024, 576),
    }
}

fn is_comic(b: &Storyboard) -> bool {
    b.style.staging == "comic"
}

/// The picture of a shot.
pub fn picture(b: &Storyboard, s: &Shot, cut: Cut) -> Order {
    of_size(b, s, cut, size(is_comic(b), cut, s.size == Size::Wide && !s.who.is_empty()))
}

/// The pictures that can show a shot in this format, the best one first. The last one has the
/// size of the first version: what is painted stays good.
pub fn choices(b: &Storyboard, s: &Shot, a: Aspect) -> [Order; 3] {
    [picture(b, s, Cut::Only(a)), picture(b, s, Cut::Both), of_size(b, s, Cut::Only(a), first_size(is_comic(b), a))]
}

/// The one of them that is painted already.
pub fn seen(b: &Storyboard, s: &Shot, a: Aspect, there: &BTreeSet<String>) -> Option<Order> {
    choices(b, s, a).into_iter().find(|o| there.contains(&o.file))
}

fn of_size(b: &Storyboard, s: &Shot, cut: Cut, (width, height): (u32, u32)) -> Order {
    let comic = is_comic(b);
    let square = !comic && cut == Cut::Both;
    let shot = match s.size {
        Size::Wide => "Wide shot, seen from far away",
        Size::Medium => "Medium shot from the waist up",
        Size::Close if square => "Close-up of head and shoulders",
        Size::Close => "Close-up of the face, large in the picture",
    };
    let mut words = format!("{}. {}{shot}: {}.", b.style.brush, if height > width { "Tall picture. " } else { "" }, s.see.trim_end_matches('.'));
    // whoever wrote the words forgot the storm
    let weather = b.scenes.get(s.scene).filter(|_| s.told).map(|sc| weather(sc, &s.see)).unwrap_or_default();
    if !weather.is_empty() {
        words += &format!(" It is outside, {weather}.");
    }
    for (i, f) in s.who.iter().enumerate() {
        words += &format!(" The {} is {}, the same person as in picture {}.", f.name, f.look, i + 1);
    }
    if square {
        // the tall film shows its middle, the wide one a band across it
        words += " Everything important is close together in the middle of the picture, with room on all sides.";
    }
    if (square || height > width) && !s.who.is_empty() {
        // captions are below, cards above
        words += " The heads are a little above the middle of the picture.";
    }
    words += " No text, no letters, no frame.";
    let like = s.who.iter().map(|f| portrait(b, f).file).collect();
    // every try has another number; so has every shot, or they would all be built alike
    let seed = (fnv(&s.see) % 100_000) + s.take as u64 * 7919;
    named(Order { about: s.see.clone(), words, width, height, seed, like, large: if comic { 2240 } else { 2560 }, someone: !s.who.is_empty() && s.size != Size::Wide, ..Default::default() }, "")
}

/// The same picture once more, only the eyes are closed. The face alone is painted, so it is small.
fn closed(o: &Order) -> Order {
    let words = "Exactly the same picture, same framing, same colours. Only change: the eyes are closed".into();
    Order { file: shut(&o.file), about: format!("Closed eyes for: {}", o.about), words, width: 384, height: 384, like: vec![o.file.clone()], eyes: true, someone: false, ..o.clone() }
}

const BOTH: [Aspect; 2] = [Aspect::Tall, Aspect::Wide];

/// All pictures of the films in these formats, in the order in which they can be painted. "there" are
/// the ones that are painted: they are used before new ones are ordered.
pub fn orders(b: &Storyboard, formats: &[Aspect], there: &BTreeSet<String>) -> Vec<Order> {
    if !is_painted(&b.style) {
        return vec![];
    }
    let shots = shots(b);
    // the thumbnail is made for both formats
    let thumb = b.thumb().0;
    let thumb = shots.iter().rposition(|s| s.start <= thumb);
    let people = shots.iter().flat_map(|s| &s.who).map(|f| portrait(b, f));
    once(people.chain(shots.iter().enumerate().flat_map(|(i, s)| needed(b, s, if thumb == Some(i) { &BOTH } else { formats }, there))))
}

/// Only what one shot needs.
pub fn orders_of(b: &Storyboard, shot: usize, formats: &[Aspect], there: &BTreeSet<String>) -> Vec<Order> {
    if !is_painted(&b.style) {
        return vec![];
    }
    once(shots(b).get(shot).into_iter().flat_map(|s| s.who.iter().map(|f| portrait(b, f)).chain(needed(b, s, formats, there))))
}

/// The pictures of a shot: those that are there, and one more for all formats that have none.
fn needed(b: &Storyboard, s: &Shot, formats: &[Aspect], there: &BTreeSet<String>) -> Vec<Order> {
    let (mut all, mut open) = (vec![], vec![]);
    for a in formats {
        match seen(b, s, *a, there) {
            Some(o) => all.push(o),
            None => open.push(*a),
        }
    }
    all.extend(match open[..] {
        [] => None,
        [a] => Some(picture(b, s, Cut::Only(a))),
        _ => Some(picture(b, s, Cut::Both)),
    });
    all.into_iter().flat_map(|o| { let eyes = blinks(b, s).then(|| closed(&o)); [Some(o), eyes] }).flatten().collect()
}

/// The box around everything that is there in a small picture of this size (left, top, right, bottom,
/// each 0-1), with a little room.
pub fn bounds(w: usize, h: usize, there: impl Fn(usize) -> bool) -> Option<[f32; 4]> {
    let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
    for i in (0..w * h).filter(|i| there(*i)) {
        let (x, y) = (i % w, i / w);
        (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
    }
    let (fw, fh) = (w as f32, h as f32);
    (l <= r).then(|| [l.saturating_sub(2) as f32 / fw, t.saturating_sub(2) as f32 / fh, ((r + 3) as f32 / fw).min(1.0), ((b + 3) as f32 / fh).min(1.0)])
}

/// The head is at the top of a figure, and about as high as it is wide there.
pub fn head(w: usize, h: usize, body: [f32; 4], there: impl Fn(usize) -> bool) -> [f32; 4] {
    let (top, tall) = (body[1] * h as f32, (body[3] - body[1]) * h as f32);
    // of somebody seen as a whole the head is small, of a portrait it is nearly everything
    let part = if tall > 1.9 * (body[2] - body[0]) * w as f32 { 0.2 } else { 0.42 };
    let low = top + tall * part;
    let (mut sum, mut n, mut rows) = (0.0, 0.0f32, vec![]);
    for y in top as usize..(low as usize).min(h) {
        let mut row = 0.0;
        for x in (0..w).filter(|x| there(y * w + x)) {
            sum += x as f32;
            row += 1.0;
        }
        n += row;
        rows.push(row);
    }
    // the shoulders begin above its end, and they are wider than it is
    rows.sort_by(f32::total_cmp);
    let wide = rows.get(rows.len() * 7 / 10).copied().unwrap_or(0.0);
    let x = if n > 0.0 { sum / n / w as f32 } else { (body[0] + body[2]) / 2.0 };
    let half = (wide / w as f32 / 2.0).clamp(0.06, 0.3);
    [(x - half).max(0.0), body[1], (x + half).min(1.0), (low.floor() / h as f32).min(1.0)]
}

/// Everything in a figure that stands up like a head: the surest first. Seen from the top downwards, a
/// head stands alone for a long time before it grows together with somebody else; a wave, an oar or a
/// lock of hair does not.
pub fn heads(w: usize, h: usize, body: [f32; 4], there: impl Fn(usize) -> bool) -> Vec<[f32; 4]> {
    struct Top {
        from: usize,
        to: usize,
        left: usize,
        right: usize,
    }
    let tall = (body[3] - body[1]) * h as f32;
    let deep = (tall * 0.16) as usize;
    let mut all: Vec<Top> = vec![];
    // the parts of the row above: left, right, and whose it is
    let mut above: Vec<(usize, usize, usize)> = vec![];
    for y in 0..h {
        let mut row = vec![];
        let mut x = 0;
        while x < w {
            if !there(y * w + x) {
                x += 1;
                continue;
            }
            let l = x;
            while x < w && there(y * w + x) {
                x += 1;
            }
            let mut mine: Vec<usize> = above.iter().filter(|(a, b, _)| *a < x && *b > l).map(|p| p.2).collect();
            mine.sort_unstable();
            mine.dedup();
            let who = mine.first().copied().unwrap_or_else(|| {
                all.push(Top { from: y, to: y, left: l, right: x });
                all.len() - 1
            });
            // the one that began higher goes on, the others end here
            for other in mine.into_iter().skip(1) {
                for p in above.iter_mut().chain(row.iter_mut()).filter(|p| p.2 == other) {
                    p.2 = who;
                }
            }
            all[who].to = y;
            if y <= all[who].from + deep {
                (all[who].left, all[who].right) = (all[who].left.min(l), all[who].right.max(x));
            }
            row.push((l, x, who));
        }
        above = row;
    }
    all.retain(|t| (t.to - t.from) as f32 >= tall * 0.1 && (t.right - t.left) as f32 >= w as f32 * 0.04);
    all.sort_by_key(|t| std::cmp::Reverse(t.to - t.from));
    let (fw, fh) = (w as f32, h as f32);
    all.iter().map(|t| [t.left as f32 / fw, t.from as f32 / fh, t.right as f32 / fw, ((t.from as f32 + tall * 0.34) / fh).min(1.0)]).collect()
}

/// Where a face is when nobody knows.
pub const FACE: [f32; 4] = [0.3, 0.2, 0.7, 0.55];

fn once(all: impl Iterator<Item = Order>) -> Vec<Order> {
    let mut seen = BTreeSet::new();
    all.filter(|o| seen.insert(o.file.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storyboard::{ActorTrack, Scene};
    use crate::style::Style;

    fn board(staging: &str, wear: &str) -> Storyboard {
        let a = ActorTrack { id: "a".into(), kind: "person".into(), args: [("wear".to_string(), wear.to_string()), ("cast".to_string(), "rower".to_string())].into(), preset: true, ..Default::default() };
        let scene = |start: f32| Scene { start, end: start + 4.0, bg: "shore".into(), actors: vec![a.clone()], ..Default::default() };
        Storyboard { style: Style { engine: "paint".into(), staging: staging.into(), brush: "Oil on wood".into(), ..Default::default() }, duration: 8.0, scenes: vec![scene(0.0), scene(4.0)], ..Default::default() }
    }

    fn none() -> BTreeSet<String> {
        BTreeSet::new()
    }

    #[test]
    fn everybody_is_painted_once_and_before_the_pictures() {
        let b = board("anime", "dress");
        let v = orders(&b, &BOTH, &none());
        assert_eq!(v.iter().map(|o| (o.large, o.width, o.height, o.like.len())).collect::<Vec<_>>(), [(0, 384, 512, 0), (2560, 704, 704, 1), (2560, 640, 640, 1)], "one picture for both formats, a larger one for somebody far away");
        assert_eq!(v[1].like[0], v[0].file);
        assert!(v[1].words.starts_with("Oil on wood. Wide shot") && v[1].words.contains("The rower is a woman") && v[1].words.contains("room on all sides"), "{}", v[1].words);
        let v = orders(&b, &[Aspect::Tall], &none());
        assert_eq!(v.iter().map(|o| (o.width, o.height)).collect::<Vec<_>>(), [(384, 512), (704, 704), (448, 800)], "the first one is also the thumbnail of the other format");
        assert!(v[2].words.starts_with("Oil on wood. Tall picture. Medium shot") && !v[2].words.contains("room on all sides"), "{}", v[2].words);
        // a face that is near can close its eyes
        let near = Storyboard { scenes: b.scenes[..1].iter().map(|s| Scene { camera: vec![crate::storyboard::CameraKey { at: s.start, args: [("shot".to_string(), "close".to_string())].into() }], ..s.clone() }).collect(), ..b.clone() };
        let v = orders(&near, &[Aspect::Tall], &none());
        assert_eq!(v.iter().map(|o| (o.file.ends_with("-shut.jpg"), o.eyes, o.width)).collect::<Vec<_>>(), [(false, false, 384), (false, false, 640), (true, true, 384)], "{v:#?}");
        assert_eq!(v[2].like, [v[1].file.clone()]);
        // a page looks the same in both formats
        assert_eq!(orders(&board("comic", "dress"), &BOTH, &none()).len(), 3);
        assert!(orders(&Storyboard { style: Style::default(), ..b }, &[Aspect::Tall], &none()).is_empty());
    }

    #[test]
    fn what_is_painted_already_is_used_before_anything_new() {
        let b = board("anime", "dress");
        let all = shots(&b);
        // the tall film was painted when every picture was as large as this
        let near = Shot { size: Size::Medium, ..all[0].clone() };
        let [a, square, large] = choices(&b, &near, Aspect::Tall);
        assert_eq!(((a.width, a.height), (square.width, square.height), (large.width, large.height)), ((448, 800), (640, 640), (576, 1024)));
        let there = |o: &Order| BTreeSet::from([o.file.clone()]);
        assert_eq!(seen(&b, &near, Aspect::Tall, &there(&large)), Some(large.clone()));
        assert_eq!(seen(&b, &near, Aspect::Wide, &there(&large)), None);
        assert_eq!(seen(&b, &near, Aspect::Wide, &there(&square)), Some(square));
        // the wide film needs only its own picture then
        let v = needed(&b, &near, &BOTH, &there(&large));
        assert_eq!(v.iter().map(|o| (o.width, o.height)).collect::<Vec<_>>(), [(576, 1024), (800, 448)]);
    }

    #[test]
    fn shoulders_are_no_head() {
        let there = |i: usize| { let (x, y) = (i % 200, i / 200); ((80..120).contains(&x) && y >= 20) || ((40..160).contains(&x) && y >= 80) };
        let r = head(200, 200, bounds(200, 200, there).unwrap(), there);
        assert!((r[0] - 0.4).abs() < 0.02 && (r[2] - 0.6).abs() < 0.02 && r[1] < 0.11 && r[3] > 0.4, "{r:?}");
    }

    #[test]
    fn two_people_have_two_heads() {
        // two bodies that touch below the shoulders; the right one is smaller and holds up a stick, a
        // wave rises beside them and a bird flies at the left
        let there = |i: usize| {
            let (x, y) = (i % 200, i / 200);
            ((40..70).contains(&x) && y >= 20) || ((120..146).contains(&x) && y >= 34) || ((20..180).contains(&x) && y >= 80) || (x == 170 && y >= 20) || ((20..36).contains(&x) && y >= 70) || (x < 12 && (30..44).contains(&y))
        };
        let body = bounds(200, 200, there).unwrap();
        let v = heads(200, 200, body, there);
        assert_eq!(v.iter().map(|r| ((r[0] * 200.0).round(), (r[1] * 200.0).round(), (r[2] * 200.0).round())).collect::<Vec<_>>(), [(40.0, 20.0, 70.0), (120.0, 34.0, 146.0)]);
        let one = |i: usize| (40..70).contains(&(i % 200)) && i / 200 >= 20;
        assert_eq!(heads(200, 200, bounds(200, 200, one).unwrap(), one).len(), 1);
        assert!(bounds(200, 200, |_| false).is_none());
    }

    #[test]
    fn one_shot_needs_only_its_own_pictures() {
        let b = board("anime", "dress");
        let all = orders(&b, &BOTH, &none());
        let one = orders_of(&b, 1, &BOTH, &none());
        assert_eq!(one.iter().map(|o| &o.file).collect::<Vec<_>>(), [&all[0].file, &all[2].file]);
        assert!(orders_of(&b, 7, &[Aspect::Tall], &none()).is_empty());
    }

    #[test]
    fn the_painter_hears_of_the_storm_when_the_words_forgot_it() {
        let mut b = board("anime", "dress");
        b.scenes[0].args.insert("storm".into(), "1".into());
        let words = |see: &str, told| picture(&b, &Shot { see: see.into(), told, ..Default::default() }, Cut::Only(Aspect::Tall)).words;
        for see in ["The rower climbed on the lighthouse", "Water and snow splash around the rower"] {
            assert!(words(see, true).contains("It is outside, in a storm with dark clouds."), "{see}");
        }
        let dry = |see: &str, told| crate::shots::is_dry(&Shot { see: see.into(), told, ..Default::default() });
        assert!(dry("The rower sits in a warm room", true) && !dry("The rower sits in a warm room", false) && !dry("The rower in the dark storm", true));
        for (see, told) in [("The rower sits in a warm room", true), ("The rower under a sunny sky", true), ("The rower climbed on the lighthouse", false)] {
            assert!(!words(see, told).contains("It is outside"), "{see}");
        }
    }

    #[test]
    fn a_picture_has_a_new_name_when_something_changed() {
        let (a, b) = (orders(&board("anime", "dress"), &[Aspect::Tall], &none()), orders(&board("anime", "suit"), &[Aspect::Tall], &none()));
        assert_eq!(a, orders(&board("anime", "dress"), &[Aspect::Tall], &none()));
        assert!(a.iter().zip(&b).all(|(x, y)| x.file != y.file), "other clothes, other pictures");
        let s = &shots(&board("anime", "dress"))[0];
        let again = Shot { take: 1, ..s.clone() };
        assert_ne!(picture(&board("anime", "dress"), &again, Cut::Only(Aspect::Tall)).file, a[1].file);
        assert_eq!(figure("0a.jpg"), "0a-figure.png");
    }
}
