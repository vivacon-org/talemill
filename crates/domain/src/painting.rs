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
    /// For the film, not only for the painter.
    pub fine: bool,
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

/// Panels of a page are the same in both formats; a picture that fills the screen is not.
fn size(b: &Storyboard, a: Aspect) -> (u32, u32) {
    match (b.style.staging.as_str(), a) {
        ("comic", _) => (896, 672),
        (_, Aspect::Tall) => (576, 1024),
        (_, Aspect::Wide) => (1024, 576),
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

/// The picture of a shot.
pub fn picture(b: &Storyboard, s: &Shot, a: Aspect) -> Order {
    let (width, height) = size(b, a);
    let shot = match s.size {
        Size::Wide => "Wide shot, seen from far away",
        Size::Medium => "Medium shot from the waist up",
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
    if height > width && !s.who.is_empty() {
        // captions are below, cards above
        words += " The heads are a little above the middle of the picture.";
    }
    words += " No text, no letters, no frame.";
    let like = s.who.iter().map(|f| portrait(b, f).file).collect();
    // every try has another number; so has every shot, or they would all be built alike
    let seed = (fnv(&s.see) % 100_000) + s.take as u64 * 7919;
    named(Order { about: s.see.clone(), words, width, height, seed, like, fine: true, someone: !s.who.is_empty() && s.size != Size::Wide, ..Default::default() }, "")
}

/// The same picture once more, only the eyes are closed.
fn closed(o: &Order) -> Order {
    let words = "Exactly the same picture, same framing, same colours. Only change: the eyes are closed".into();
    Order { file: shut(&o.file), about: format!("Closed eyes for: {}", o.about), words, like: vec![o.file.clone()], ..o.clone() }
}

/// Everything that has to be painted for these formats, in the order in which it can be done.
pub fn orders(b: &Storyboard, formats: &[Aspect]) -> Vec<Order> {
    if !is_painted(&b.style) {
        return vec![];
    }
    let shots = shots(b);
    // the thumbnail is made for both formats
    let thumb = b.thumb().0;
    let thumbs = shots.iter().rev().find(|s| s.start <= thumb).into_iter().flat_map(|s| [Aspect::Tall, Aspect::Wide].map(|a| picture(b, s, a)));
    once(needed(b, &shots, formats).into_iter().chain(thumbs))
}

/// Only what one shot needs.
pub fn orders_of(b: &Storyboard, shot: usize, formats: &[Aspect]) -> Vec<Order> {
    if !is_painted(&b.style) {
        return vec![];
    }
    once(shots(b).get(shot).map(|s| needed(b, std::slice::from_ref(s), formats)).unwrap_or_default().into_iter())
}

fn needed(b: &Storyboard, shots: &[Shot], formats: &[Aspect]) -> Vec<Order> {
    let people = shots.iter().flat_map(|s| &s.who).map(|f| portrait(b, f));
    let pictures = formats.iter().flat_map(|a| shots.iter().map(move |s| (s, picture(b, s, *a)))).flat_map(|(s, o)| {
        let eyes = blinks(b, s).then(|| closed(&o));
        [Some(o), eyes].into_iter().flatten()
    });
    people.chain(pictures).collect()
}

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

    #[test]
    fn everybody_is_painted_once_and_before_the_pictures() {
        let b = board("anime", "dress");
        let v = orders(&b, &[Aspect::Tall, Aspect::Wide]);
        assert_eq!(v.iter().map(|o| (o.fine, o.width, o.like.len())).collect::<Vec<_>>(), [(false, 384, 0), (true, 576, 1), (true, 576, 1), (true, 1024, 1), (true, 1024, 1)]);
        assert_eq!(v[1].like[0], v[0].file);
        assert!(v[1].words.starts_with("Oil on wood. Tall picture. Wide shot") && v[1].words.contains("The rower is a woman"), "{}", v[1].words);
        // a face that is near can close its eyes
        let near = Storyboard { scenes: b.scenes[..1].iter().map(|s| Scene { camera: vec![crate::storyboard::CameraKey { at: s.start, args: [("shot".to_string(), "close".to_string())].into() }], ..s.clone() }).collect(), ..b.clone() };
        let v = orders(&near, &[Aspect::Tall]);
        assert_eq!(v.iter().map(|o| o.file.ends_with("-shut.jpg")).collect::<Vec<_>>(), [false, false, true, false], "{v:#?}");
        assert_eq!(v[3].width, 1024, "the thumbnail of the other format");
        assert_eq!(v[2].like, [v[1].file.clone()]);
        // a page looks the same in both formats
        assert_eq!(orders(&board("comic", "dress"), &[Aspect::Tall, Aspect::Wide]).len(), 3);
        assert!(orders(&Storyboard { style: Style::default(), ..b }, &[Aspect::Tall]).is_empty());
    }

    #[test]
    fn one_shot_needs_only_its_own_pictures() {
        let b = board("anime", "dress");
        let all = orders(&b, &[Aspect::Tall]);
        let one = orders_of(&b, 1, &[Aspect::Tall]);
        assert_eq!(one.iter().map(|o| &o.file).collect::<Vec<_>>(), [&all[0].file, &all[2].file]);
        assert!(orders_of(&b, 7, &[Aspect::Tall]).is_empty());
    }

    #[test]
    fn the_painter_hears_of_the_storm_when_the_words_forgot_it() {
        let mut b = board("anime", "dress");
        b.scenes[0].args.insert("storm".into(), "1".into());
        let words = |see: &str, told| picture(&b, &Shot { see: see.into(), told, ..Default::default() }, Aspect::Tall).words;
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
        let (a, b) = (orders(&board("anime", "dress"), &[Aspect::Tall]), orders(&board("anime", "suit"), &[Aspect::Tall]));
        assert_eq!(a, orders(&board("anime", "dress"), &[Aspect::Tall]));
        assert!(a.iter().zip(&b).all(|(x, y)| x.file != y.file), "other clothes, other pictures");
        let s = &shots(&board("anime", "dress"))[0];
        let again = Shot { take: 1, ..s.clone() };
        assert_ne!(picture(&board("anime", "dress"), &again, Aspect::Tall).file, a[1].file);
        assert_eq!(figure("0a.jpg"), "0a-figure.png");
    }
}
