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
    /// The first picture in "like" begins to move, and the second one is the person in it. "file" is the
    /// list of its drawings then.
    pub moves: bool,
    /// What that first picture shows.
    pub shows: String,
}

/// How many moments a second a movement has. Japanese television shows a drawing for three frames of a
/// film, or for four.
pub const RATE: f32 = 8.0;

/// The file that says where in a picture somebody stands.
pub fn figure(file: &str) -> String {
    format!("{}-figure.png", file.trim_end_matches(".jpg"))
}

/// The file of the same picture with closed eyes.
pub fn shut(file: &str) -> String {
    format!("{}-shut.jpg", file.trim_end_matches(".jpg"))
}

/// The list of the drawings in which this picture moves. It is written after all of them.
pub fn moves(file: &str, act: Act) -> String {
    let act = match act {
        Act::Calm => "calm",
        Act::Shock => "shock",
        Act::Run => "run",
    };
    format!("{}-{act}.txt", file.trim_end_matches(".jpg"))
}

/// One drawing of such a list.
pub fn drawing(list: &str, n: usize) -> String {
    format!("{}-{n:02}.jpg", list.trim_end_matches(".txt"))
}

/// Does this file belong to a picture: the picture itself, its figure, its eyes or its drawings?
pub fn part_of(file: &str, picture: &str) -> bool {
    let key = picture.trim_end_matches(".jpg");
    file.strip_prefix(key).is_some_and(|rest| rest.starts_with(['.', '-']))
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
    if !s.world.is_empty() {
        words += &format!(" The time and the place: {}. Everybody and everything in the picture belongs there.", s.world.trim_end_matches('.'));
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

/// Beginnings of words for something that nobody does while they stand still.
const STRONG: [&str; 34] = [
    "leap", "jump", "run", "throw", "fall", "climb", "pull", "push", "hit", "fight", "swim", "danc", "grab", "catch", "chas", "kick", "punch", "dive", "drop", "lift", "swing", "ride", "slip", "fly", "burst", "row", "press",
    "knead", "knock", "shrug", "smash", "chop", "stumbl", "spin",
];

/// Do the words of a picture speak of action? A runner, a diver and a rowing boat are only things.
fn strong(see: &str) -> bool {
    see.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| !w.ends_with("er") && !w.ends_with("ers") && w != "rowing" && STRONG.iter().any(|v| w.strip_prefix(v).is_some_and(|end| end.len() < 5)))
}

/// The shots in which somebody moves: first those with the most action, then those where a person is large
/// enough to be seen well.
fn moving(b: &Storyboard, shots: &[Shot]) -> Vec<usize> {
    let mut all: Vec<usize> = (0..shots.len()).filter(|i| !shots[*i].who.is_empty()).collect();
    // the number backwards (0, 8, 4, 12, 2, ...): so the ones that are chosen are spread over the film
    all.sort_by_key(|i| (shots[*i].act == Act::Calm && !strong(&shots[*i].see), shots[*i].size == Size::Wide, i.reverse_bits()));
    all.truncate(b.style.moves as usize);
    all
}

/// What happens in a picture, for somebody who has to draw the movement. Nobody moves everything at once:
/// first the eyes, then the head, the body, and at the end the hair.
fn movement(s: &Shot) -> String {
    let how = match (s.act, s.size) {
        (Act::Shock, _) => "Something frightens them: they crouch a little, then they jerk back, the eyes open wide, the hands go up, the hair flies and settles last.",
        (Act::Run, _) => "They run fast, the knees come up high, the arms swing, hair and clothes fly behind them.",
        _ if strong(&s.see) => "They do it with all their strength, in one large fast movement of the arms and the whole body: they draw back first, then it happens, the head and the shoulders go with it, hair and clothes swing after them and settle last.",
        (_, Size::Close) => "The eyes move first, then the head follows, they breathe in and blink, the hair swings a little and settles last, then they hold still.",
        _ => "They do it with a strong clear movement of the whole body: the eyes look first, the head and the shoulders follow, hair and clothes swing after them and settle last, then they hold still.",
    };
    format!("{} {how}", scenery(s))
}

/// What a picture shows, and who that is. Without the second half the painter gives everybody the skin and the
/// hair that it has seen most often.
fn scenery(s: &Shot) -> String {
    let who: String = s.who.iter().map(|f| format!(" The {} is {}.", f.name, f.look)).collect();
    format!("{}.{who}", s.see.trim_end_matches('.'))
}

/// The drawings for a picture of a shot.
fn drawings(b: &Storyboard, s: &Shot, o: &Order) -> Order {
    // two people would both get the face of the first one
    let face = match &s.who[..] {
        [one] => Some(portrait(b, one).file),
        _ => None,
    };
    Order { file: moves(&o.file, s.act), about: format!("The movement of: {}", o.about), words: movement(s), like: std::iter::once(o.file.clone()).chain(face).collect(), large: 2080, someone: false, moves: true, shows: scenery(s), ..o.clone() }
}

fn movements(b: &Storyboard, s: &Shot, formats: &[Aspect], there: &BTreeSet<String>) -> Vec<Order> {
    needed(b, s, formats, there).iter().filter(|o| !o.eyes).map(|o| drawings(b, s, o)).collect()
}

/// All pictures of the films in these formats, in the order in which they can be painted. "there" are
/// the ones that are painted: they are used before new ones are ordered.
pub fn orders(b: &Storyboard, formats: &[Aspect], there: &BTreeSet<String>) -> Vec<Order> {
    if !is_painted(&b.style) {
        return vec![];
    }
    let shots = shots(b);
    let people = shots.iter().flat_map(|s| &s.who).map(|f| portrait(b, f));
    let moving = moving(b, &shots).into_iter().flat_map(|i| movements(b, &shots[i], formats, there));
    once(people.chain(shots.iter().flat_map(|s| needed(b, s, formats, there))).chain(moving))
}

/// Only what one shot needs, without its movement: that begins with the picture, so somebody should like
/// the picture first.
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

    /// Somebody can still ask for both.
    const BOTH: [Aspect; 2] = [Aspect::Tall, Aspect::Wide];

    #[test]
    fn everybody_is_painted_once_and_before_the_pictures() {
        let b = board("anime", "dress");
        let v = orders(&b, &BOTH, &none());
        assert_eq!(v.iter().map(|o| (o.large, o.width, o.height, o.like.len())).collect::<Vec<_>>(), [(0, 384, 512, 0), (2560, 704, 704, 1), (2560, 640, 640, 1)], "one picture for both formats, a larger one for somebody far away");
        assert_eq!(v[1].like[0], v[0].file);
        assert!(v[1].words.starts_with("Oil on wood. Wide shot") && v[1].words.contains("The rower is a woman") && v[1].words.contains("room on all sides"), "{}", v[1].words);
        let v = orders(&b, &[Aspect::Tall], &none());
        assert_eq!(v.iter().map(|o| (o.width, o.height)).collect::<Vec<_>>(), [(384, 512), (512, 912), (448, 800)], "one format gets nothing that only the other one needs");
        assert!(v[2].words.starts_with("Oil on wood. Tall picture. Medium shot") && !v[2].words.contains("room on all sides"), "{}", v[2].words);
        // a face that is near can close its eyes
        let near = Storyboard { scenes: b.scenes[..1].iter().map(|s| Scene { camera: vec![crate::storyboard::CameraKey { at: s.start, args: [("shot".to_string(), "close".to_string())].into() }], ..s.clone() }).collect(), ..b.clone() };
        let v = orders(&near, &[Aspect::Tall], &none());
        assert_eq!(v.iter().map(|o| (o.file.ends_with("-shut.jpg"), o.eyes, o.width)).collect::<Vec<_>>(), [(false, false, 384), (false, false, 448), (true, true, 384)], "{v:#?}");
        assert_eq!(v[2].like, [v[1].file.clone()]);
        // a page looks the same in both formats
        assert_eq!(orders(&board("comic", "dress"), &BOTH, &none()).len(), 3);
        assert!(orders(&Storyboard { style: Style::default(), ..b }, &[Aspect::Tall], &none()).is_empty());
    }

    #[test]
    fn people_move_only_where_the_style_wants_it() {
        let still = board("anime", "dress");
        let b = Storyboard { style: Style { moves: 1, ..still.style.clone() }, ..still.clone() };
        let (was, now) = (orders(&still, &[Aspect::Tall], &none()), orders(&b, &[Aspect::Tall], &none()));
        // the other pictures stay the same, and the drawings come after all of them
        assert_eq!(now[..was.len()], was[..]);
        assert_eq!(now.len(), was.len() + 1);
        let o = now.last().unwrap();
        let looks = shots(&b)[0].who[0].look.clone();
        // somebody near is seen better than somebody far away
        assert_eq!((o.moves, &o.like, o.width), (true, &vec![was[2].file.clone(), was[0].file.clone()], 448));
        assert!(o.file.ends_with("-calm.txt") && o.words.starts_with(&o.shows) && o.shows.contains(&looks) && o.shows.starts_with(&o.about["The movement of: ".len()..]), "{o:?}");
        let one = drawing(&o.file, 3);
        assert!(one.ends_with("-calm-03.jpg") && part_of(&one, &was[2].file) && part_of(&o.file, &was[2].file) && !part_of(&one, &was[1].file));
        // "Draw again" is only for the picture
        assert!(!orders_of(&b, 1, &[Aspect::Tall], &none()).iter().any(|o| o.moves));
        // action comes first, and the others are spread over the film
        let mut all = vec![Shot { size: Size::Medium, who: shots(&b)[0].who.clone(), ..Default::default() }; 12];
        all[7].act = Act::Run;
        let b = Storyboard { style: Style { moves: 4, ..b.style.clone() }, ..b };
        assert_eq!(moving(&b, &all), [7, 0, 8, 4]);
        all[3].see = "The rower leaps into a rowing boat".into();
        all[5].see = "The runner sits beside a small rowing boat".into();
        assert_eq!(moving(&b, &all)[..2], [3, 7]);
        assert!(movement(&all[3]).contains("all their strength") && !movement(&all[5]).contains("all their strength") && movement(&all[7]).contains("run fast"));
        assert!(!strong("A runner and a diver look at the rowing boat, and the trunk is empty") && strong("Two men are running"));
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
    fn the_painter_hears_when_and_where_it_is() {
        let mut b = board("anime", "dress");
        let was = orders(&b, &[Aspect::Tall], &none());
        b.meta.insert(crate::shots::WORLD.into(), "ancient Egypt, mud-brick houses and clay pots.".into());
        let now = orders(&b, &[Aspect::Tall], &none());
        assert!(was.iter().all(|o| !o.words.contains("The time and the place")));
        assert!(now[1].words.contains(" The time and the place: ancient Egypt, mud-brick houses and clay pots. Everybody"), "{}", now[1].words);
        assert!(now[1].file != was[1].file && now[0] == was[0], "a portrait shows no place");
        // one scene is somewhere else
        b.scenes[0].args.insert(crate::shots::WORLD.into(), "Baghdad".into());
        assert!(orders(&b, &[Aspect::Tall], &none())[1].words.contains("the place: Baghdad."));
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
