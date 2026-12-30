//! A painted film is cut into shots, as a real one: every shot is one picture, and somebody has to say
//! what can be seen in it. No AI: only rules. What the script says itself, {cam see="..."}, wins.
use crate::catalog::{ANIMALS, CARDS, COLORS, EFFECTS, name_of};
use crate::compile::LEAD;
use crate::script::{Args, Cue, Script};
use crate::storyboard::{ActorTrack, Scene, Storyboard, TimedWord};
use crate::style::Style;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How near the camera is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    #[default]
    Wide,
    Medium,
    Close,
}

/// What the picture is about: it decides how the film moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    #[default]
    Calm,
    /// Somebody is shocked, shouts, or something explodes.
    Shock,
    /// Somebody runs.
    Run,
}

/// Somebody who must look the same in every picture.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Figure {
    /// As the words call them: "rower".
    pub name: String,
    /// "a woman with long brown hair, wearing a navy long dress".
    pub look: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub start: f32,
    pub end: f32,
    /// The scene of the storyboard.
    pub scene: usize,
    /// The first word that is said in it, counted from the beginning of the film.
    pub word: usize,
    pub size: Size,
    /// What the picture shows.
    pub see: String,
    /// Somebody wrote these words; otherwise they come from the rules.
    pub told: bool,
    /// How often it was painted again.
    pub take: u32,
    /// What is said meanwhile.
    pub said: String,
    pub who: Vec<Figure>,
    pub act: Act,
    /// When and where it is, and what one sees there. Empty = today, or nobody has said it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub world: String,
}

/// The arguments of the camera that order a picture. "world" is only for one that shows another time or
/// place than the story.
pub const ORDERS: [&str; 4] = ["see", "shot", "take", "world"];
/// Where a script says when and where its story happens: in its header.
pub const WORLD: &str = "world";
/// How somebody looks in this story, in words: an argument of the person. It wins over the clothes that the
/// studio can draw, because a painter can paint any.
pub const LOOKS: &str = "looks";

/// A shot that is shorter is not seen, one that is longer is boring.
const SHORT: f32 = 2.2;
const LONG: f32 = 5.6;
const LAST: f32 = 1.5;

/// Is this style made by a painter?
pub fn is_painted(s: &Style) -> bool {
    s.engine == "paint"
}

/// Drawings that explain, real pictures, chats and quizzes stay as they are: a painter knows no numbers.
pub fn is_painted_scene(s: &Scene) -> bool {
    !crate::sky::is_drawing(&s.bg) && !matches!(s.bg.as_str(), "photo" | "chat" | "split") && !s.actors.iter().any(|a| a.kind == "quiz")
}

/// All pictures of a film, in order.
pub fn shots(b: &Storyboard) -> Vec<Shot> {
    if !b.shots.is_empty() {
        return b.shots.clone();
    }
    let (mut out, mut place): (Vec<Shot>, _) = (vec![], String::new());
    for (i, sc) in b.scenes.iter().enumerate().filter(|(_, s)| is_painted_scene(s)) {
        let here = place_words(&sc.bg, &sc.args);
        let times = cuts(b, sc);
        for (n, start) in times.iter().copied().enumerate() {
            let end = times.get(n + 1).copied().unwrap_or(sc.end);
            let new = n == 0 && here != place;
            let shot = one(b, i, (start, end), new, out.last().map(|s| s.size));
            out.push(shot);
        }
        place = here;
    }
    out
}

/// Quotation marks and brackets have a meaning in a script.
fn plain(v: &str) -> String {
    v.replace(['"', '{', '}', '\n', '\r'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Writes into the script when and where the story happens. An empty text takes it back.
pub fn settle(s: &mut Script, world: &str) {
    let v = plain(world);
    if v.is_empty() { s.meta.remove(WORLD) } else { s.meta.insert(WORLD.into(), v) };
}

/// Writes into the script how somebody looks in this story: "name" is what the pictures call them, "shared"
/// are the characters of all scripts. An empty text takes it back.
pub fn dress(s: &mut Script, shared: &BTreeMap<String, (String, Args)>, name: &str, looks: &str) {
    let looks = plain(looks);
    let put = |a: &mut Args| { if looks.is_empty() { a.remove(LOOKS) } else { a.insert(LOOKS.into(), looks.clone()) }; };
    let mut kinds: Vec<String> = vec![];
    for sc in &mut s.scenes {
        let all = sc.setup.iter_mut().chain(sc.lines.iter_mut().flat_map(|l| l.words.iter_mut().flat_map(|w| &mut w.cues).chain(&mut l.tail)));
        for c in all {
            let Cue::Enter { kind, args, .. } = c else { continue };
            if kind == "person" && someone(args) == name {
                put(args);
            } else if name_of(kind).to_lowercase() == name && !kinds.contains(kind) {
                kinds.push(kind.clone());
            }
        }
    }
    for k in kinds {
        let Some(mut def) = s.cast.get(&k).or(shared.get(&k)).cloned() else { continue };
        put(&mut def.1);
        // who looks as in every other script needs no line in this one
        if shared.get(&k) == Some(&def) { s.cast.remove(&k) } else { s.cast.insert(k, def) };
    }
}

/// What the pictures call a person without a name.
fn someone(a: &Args) -> &'static str {
    if look(a).split(|c: char| !c.is_alphabetic()).any(|w| ["woman", "girl"].contains(&w)) { "woman" } else { "man" }
}

/// Writes into the script what the picture that begins with this word shall be: "see", "shot", "take".
/// An empty value takes an order back.
pub fn order(s: &mut Script, word: usize, new: &Args) {
    let words = s.scenes.iter_mut().flat_map(|sc| &mut sc.lines).flat_map(|l| &mut l.words);
    let Some(w) = words.into_iter().nth(word) else { return };
    let mine = |c: &Cue| matches!(c, Cue::Camera(a) if ordered(a));
    let at = w.cues.iter().position(mine).unwrap_or_else(|| { w.cues.insert(0, Cue::Camera(Args::new())); 0 });
    let Cue::Camera(args) = &mut w.cues[at] else { return };
    for (k, v) in new.iter().filter(|(k, _)| ORDERS.contains(&k.as_str())) {
        let v = plain(v);
        if v.is_empty() { args.remove(k) } else { args.insert(k.clone(), v) };
    }
    if args.is_empty() {
        w.cues.remove(at);
    }
}

fn ordered(a: &Args) -> bool {
    ORDERS.iter().any(|k| a.contains_key(*k))
}

/// The moments at which a new picture begins: where a sentence begins, and where the script says so.
fn cuts(b: &Storyboard, sc: &Scene) -> Vec<f32> {
    let words: Vec<&TimedWord> = b.words.iter().filter(|w| w.start >= sc.start && w.start < sc.end).collect();
    let after = |end: &[char]| -> Vec<f32> { words.windows(2).filter(|p| p[0].text.trim_end_matches(['"', '\u{201d}', ')']).ends_with(end)).map(|p| p[1].start - LEAD).collect() };
    let told: Vec<f32> = sc.camera.iter().filter(|k| ordered(&k.args) && k.at - sc.start > 0.4).map(|k| k.at).collect();
    let mut out = vec![sc.start];
    for at in after(&['.', '!', '?']) {
        let near = told.iter().any(|t| (t - at).abs() < SHORT * 0.6 && (t - at).abs() > 0.05);
        if at - out[out.len() - 1] >= SHORT && sc.end - at >= LAST && !near {
            out.push(at);
        }
    }
    out.extend(told.iter().filter(|t| !out.iter().any(|o| (*t - o).abs() <= 0.05)).collect::<Vec<_>>());
    out.sort_by(f32::total_cmp);
    // a long sentence is cut where it breathes, or between two words
    let (clauses, all) = (after(&[',', ';', ':', '\u{2014}']), words.iter().map(|w| w.start - LEAD).collect::<Vec<_>>());
    let mut more = vec![];
    for (a, z) in out.iter().copied().zip(out.iter().copied().skip(1).chain([sc.end])) {
        let parts = if z - a > LONG { ((z - a) / 4.6).round().max(2.0) as i32 } else { 1 };
        for k in 1..parts {
            let ideal = a + (z - a) * k as f32 / parts as f32;
            let nearest = |l: &[f32], reach: f32| l.iter().copied().filter(|t| (t - ideal).abs() < reach && t - a > 1.4 && z - t > 1.4).min_by(|x, y| (x - ideal).abs().total_cmp(&(y - ideal).abs()));
            more.extend(nearest(&clauses, 1.2).or_else(|| nearest(&all, 1.6)));
        }
    }
    out.extend(more);
    out.sort_by(f32::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 0.3);
    out
}

/// An actor as it is at one moment.
struct Now<'a> {
    track: &'a ActorTrack,
    args: Args,
    x: f32,
    /// When something about it changed last.
    new: f32,
}

impl Now<'_> {
    fn has(&self, k: &str) -> bool {
        self.args.get(k).is_some_and(|v| !matches!(v.as_str(), "0" | "off" | "none" | ""))
    }
    fn s(&self, k: &str) -> &str {
        self.args.get(k).map_or("", String::as_str)
    }
    fn name(&self) -> String {
        match self.args.get("cast").unwrap_or(&self.track.kind).as_str() {
            "person" => someone(&self.args).into(),
            kind => name_of(kind).to_lowercase(),
        }
    }
    fn alive(&self) -> bool {
        matches!(self.track.kind.as_str(), "person" | "crowd") || ANIMALS.iter().any(|a| a.0 == self.track.kind)
    }
}

fn on_stage(sc: &Scene, t: f32) -> Vec<Now<'_>> {
    let mut v: Vec<Now> = sc
        .actors
        .iter()
        .filter(|a| a.enter <= t && a.exit.is_none_or(|e| e > t))
        .map(|track| {
            let (mut args, mut new) = (track.args.clone(), track.enter);
            for c in track.changes.iter().filter(|c| c.at <= t) {
                new = c.at;
                args.extend(c.args.clone());
            }
            let at = args.get("to").or(args.get("at")).cloned().unwrap_or("c".into());
            Now { track, x: crate::catalog::slot(false, &at).0, args, new }
        })
        .collect();
    v.sort_by(|a, b| a.x.total_cmp(&b.x));
    v
}

fn one(b: &Storyboard, scene: usize, (start, end): (f32, f32), new_place: bool, before: Option<Size>) -> Shot {
    let sc = &b.scenes[scene];
    // most of what happens in the shot has happened by then
    let t = start + (end - start) * 0.62;
    let mut order = Args::new();
    for k in sc.camera.iter().filter(|k| ordered(&k.args) && k.at >= start - 0.05 && k.at < end - 0.05) {
        order.extend(k.args.clone());
    }
    let all = on_stage(sc, t);
    let alive: Vec<&Now> = all.iter().filter(|a| a.alive()).collect();
    let (whom, near) = sc.camera_at(t);
    let speaks = sc.said.iter().rev().find(|s| s.start <= t && !s.who.is_empty() && s.end > start).map(|s| s.who.as_str());
    let by_id = |id: Option<&str>| id.and_then(|id| alive.iter().find(|a| a.track.id == id).copied());
    let lead = by_id(whom).or(by_id(speaks)).or_else(|| alive.iter().copied().max_by(|a, b| a.new.total_cmp(&b.new)));

    let excited = |a: &&Now| matches!(a.s("face"), "shock" | "yell" | "crazy") || a.s("pose") == "panic";
    let bang = sc.camera.iter().any(|k| k.args.contains_key("shake") && k.at >= start - 0.1 && k.at < end);
    let runs = |a: &&Now| a.s("pose") == "run" || a.s("in") == "run" && !a.track.preset && a.track.enter > start - 0.1;
    let act = if alive.iter().any(|a| runs(&a)) { Act::Run } else if bang || lead.iter().any(excited) { Act::Shock } else { Act::Calm };
    let size = match order.get("shot").map(String::as_str) {
        Some("wide") => Size::Wide,
        Some("medium") => Size::Medium,
        Some("close") => Size::Close,
        _ if alive.is_empty() => Size::Wide,
        _ if whom.is_some() && near >= 1.3 => Size::Close,
        _ if new_place => Size::Wide,
        _ if before == Some(Size::Medium) || act == Act::Shock && before != Some(Size::Close) => Size::Close,
        _ => Size::Medium,
    };

    // a face, two people, or everybody who is there
    let room = match size { Size::Close => 1, Size::Medium => 2, Size::Wide => 3 };
    let mut seen: Vec<&Now> = lead.into_iter().collect();
    for a in &alive {
        if seen.len() < room && !seen.iter().any(|s| s.track.id == a.track.id) {
            seen.push(a);
        }
    }
    seen.sort_by(|a, b| a.x.total_cmp(&b.x));
    let (see, told) = match order.get("see").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        Some(s) => (s.to_string(), true),
        None => (words(sc, size, &seen, &all), false),
    };
    // whoever is named in the words is in the picture, also somebody from another scene
    let others = b.scenes.iter().flat_map(|s| &s.actors).map(|track| Now { track, args: track.args.clone(), x: 0.0, new: 0.0 });
    let mut who: Vec<Figure> = vec![];
    for a in all.into_iter().chain(others).filter(|a| a.track.kind == "person" && names(&see, &a.name())) {
        let f = Figure { name: a.name(), look: look(&a.args) };
        // more than three make the painter mix them up
        if who.len() < 3 && !who.iter().any(|w| w.name == f.name) {
            who.push(f);
        }
    }
    let word = b.words.iter().position(|w| w.start >= start).unwrap_or(b.words.len());
    let said = b.words.iter().filter(|w| w.start >= start && w.start < end).map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    let take = order.get("take").and_then(|t| t.parse().ok()).unwrap_or(0);
    let world = order.get(WORLD).or(sc.args.get(WORLD)).or(b.meta.get(WORLD)).cloned().unwrap_or_default();
    Shot { start, end, scene, word, size, see, told, take, said, who, act, world }
}

/// Does a text speak of this one? "rower" is in "the rower's boat", but not in "the grower".
fn names(text: &str, name: &str) -> bool {
    let t = text.to_lowercase();
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    t.match_indices(name).any(|(i, _)| edge(t[..i].chars().next_back()) && edge(t[i + name.len()..].chars().next()))
}

/// What the picture shows, from what the script put on the stage.
fn words(sc: &Scene, size: Size, seen: &[&Now], all: &[Now]) -> String {
    let boat = all.iter().any(|a| a.track.kind.contains("boat") || a.track.kind == "raft");
    let mut parts: Vec<String> = vec![];
    for (i, a) in seen.iter().enumerate() {
        let side = match (seen.len(), i) { (1, _) => "", (_, 0) => "on the left ", (n, i) if i + 1 == n => "on the right ", _ => "in the middle " };
        parts.push(format!("{side}{}", figure(a, boat)));
    }
    if size != Size::Close {
        let card = |k: &str| k == "text" || CARDS.iter().any(|c| c.0 == k) || EFFECTS.iter().any(|c| c.0 == k) || matches!(k, "tag" | "dim" | "point");
        let things: Vec<String> = all.iter().filter(|a| !a.alive() && !card(&a.track.kind) && !(boat && a.track.kind.contains("boat") && !seen.is_empty())).take(2).map(|a| article(&name_of(&a.track.kind).to_lowercase())).collect();
        if !things.is_empty() {
            parts.push(format!("next to {}", things.join(" and ")));
        }
    }
    let mut place = place_words(&sc.bg, &sc.args);
    for (k, w) in WEATHER {
        if sc.args.get(*k).is_some_and(|v| v != "0") {
            place += w;
        }
    }
    let place = if seen.is_empty() && parts.is_empty() { place } else { format!("{} {place}", if size == Size::Close { "behind:" } else { "place:" }) };
    parts.push(place);
    parts.join(", ")
}

fn figure(a: &Now, boat: bool) -> String {
    let mut w = match a.track.kind.as_str() {
        "crowd" => format!("a crowd of {}s", name_of(a.args.get("of").map_or("emu", String::as_str)).to_lowercase().replace("person", "different people").replace("peoples", "people")).replace("peoples", "people"),
        "person" => format!("the {}", a.name()),
        _ => article(&a.name()),
    };
    let pose = POSES.iter().find(|p| p.0 == a.s("pose")).map_or("", |p| p.1);
    let mut add = |t: &str| if !t.is_empty() { w += &format!(" {t}") };
    match (a.has("bob"), a.has("bust"), boat) {
        (true, true, _) => add("in the water up to the chest"),
        (true, _, true) => add("sitting in a small rowing boat"),
        _ => {}
    }
    add(pose);
    if a.has("hold") {
        add(&format!("holding {}", article(&name_of(a.s("hold")).to_lowercase())));
    }
    let face = FACES.iter().find(|p| p.0 == a.s("face")).map_or("", |p| p.1);
    if face.is_empty() { w } else { format!("{w}, {face}") }
}

fn article(w: &str) -> String {
    format!("{} {w}", if w.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" })
}

const FACES: &[(&str, &str)] = &[
    ("neutral", "calm face"), ("happy", "happy smile"), ("grin", "big grin"), ("smug", "smug smile"), ("proud", "proud face"), ("sus", "suspicious look"), ("angry", "angry face"), ("yell", "shouting, mouth wide open"),
    ("shock", "shocked, wide open eyes"), ("worried", "worried face"), ("sad", "sad face"), ("tired", "tired face"), ("sick", "pale, feeling sick"), ("crazy", "crazy laugh"), ("sleep", "asleep, eyes closed"), ("dead", "asleep, eyes closed"),
];

const POSES: &[(&str, &str)] = &[
    ("hips", "with both hands on the hips"), ("point", "pointing at something"), ("pointup", "raising one finger"), ("cheer", "cheering with both arms up"), ("panic", "in panic, both hands at the head"), ("shrug", "shrugging"),
    ("salute", "saluting"), ("think", "thinking, one hand at the chin"), ("facepalm", "with one hand over the face"), ("cross", "with crossed arms"), ("present", "showing something with an open hand"), ("give", "holding something out"),
    ("reach", "reaching out"), ("wave", "waving one arm"), ("write", "writing"), ("drink", "drinking"), ("tap", "knocking at a door"), ("bow", "bowing"), ("sneak", "sneaking"), ("sit", "sitting"),
    ("kneel", "kneeling"), ("lie", "lying on the ground"), ("slump", "exhausted, with hanging shoulders"), ("walk", "walking"), ("run", "running fast"), ("strut", "walking proudly"),
];

/// Words of a picture in which no rain falls: a room, or a fine day.
const DRY: [&str; 10] = ["sun", "clear", "room", "inside", "indoor", "bed", "kitchen", "hall", "cellar", "cabin"];
/// Words that say how the sky looks. "Snow" does not: it was painted under a blue one.
const SKY: [&str; 14] = ["storm", "rain", "fog", "night", "moon", "evening", "morning", "dawn", "dusk", "dark", "lightning", "cloud", "sky", "light"];

fn speaks_of(see: &str, words: &[&str]) -> bool {
    let see = see.to_lowercase();
    see.split(|c: char| !c.is_alphabetic()).any(|w| !w.starts_with("lighthouse") && words.iter().any(|k| w.starts_with(k)))
}

/// The weather of the scene cannot be in this picture.
pub fn is_dry(s: &Shot) -> bool {
    s.told && speaks_of(&s.see, &DRY)
}

/// The weather and the time of day of a scene, for a picture whose words do not speak of them.
pub fn weather(sc: &Scene, see: &str) -> String {
    if speaks_of(see, &DRY) || speaks_of(see, &SKY) {
        return String::new();
    }
    let all: Vec<&str> = WEATHER.iter().filter(|(k, _)| sc.args.get(*k).is_some_and(|v| v != "0")).map(|w| w.1.trim_start_matches(", ")).collect();
    all.join(", ")
}

const WEATHER: &[(&str, &str)] = &[
    ("night", ", at night, moonlight"), ("dusk", ", in warm evening light"), ("dawn", ", early in the morning"), ("storm", ", in a storm with dark clouds"), ("rain", ", heavy rain"), ("snow", ", snow is falling"), ("fog", ", thick fog"), ("dust", ", dust in the air"),
];

fn place_words(bg: &str, a: &Args) -> String {
    let arg = |k: &str| a.get(k).map_or("", String::as_str);
    match (bg, if bg == "city" { arg("era") } else { arg("style") }) {
        ("paper" | "dots" | "rays", _) => "a simple background in one bright colour",
        ("dark", _) => "a dark empty stage with one light from above",
        ("desk", _) => "a wooden desk with papers and a lamp",
        ("blueprint" | "tech", _) => "a workshop full of plans and machines",
        ("city", "victorian") => "a Victorian street with brick houses and gas lamps",
        ("city", "1900") => "a busy city street in the year 1900",
        ("city", "roman") => "a street in ancient Rome",
        ("city", "medieval") => "a street in a medieval town",
        ("city", "hanoi") => "an old street in Hanoi with small shops",
        ("city", _) => "a street in a big city",
        ("roof", _) => "a roof high above the city",
        ("road", _) => "a long country road",
        ("park", _) => "a green park with old trees",
        ("farm", _) => "a farm with wide fields",
        ("outback", _) => "a dry red desert",
        ("stadium", _) => "a stadium full of people",
        ("sea", _) => "the open sea",
        ("shore", _) => "a rocky shore with a white lighthouse",
        ("marsh", _) => "a green swamp",
        ("reef", _) => "a coral reef under water",
        ("deck", _) => "the wooden deck of an old sailing ship",
        ("sky", _) => "the sky high above the clouds",
        ("cave", _) => "a dark cave",
        ("sewer", _) => "an old brick sewer",
        ("cellar", _) => "a dark stone cellar",
        ("room", "bedroom") => "an old bedroom",
        ("room", "living") => "a cosy old living room",
        ("room", "kitchen") => "a kitchen",
        ("room", "bath") => "a bathroom",
        ("room", "office") => "an office",
        ("room", "cafe") => "a restaurant",
        ("room", "class") => "a classroom",
        ("room", "thermae") => "a Roman bath with columns",
        ("room", "hotel") => "a hotel room",
        ("room", "lab") => "a laboratory full of bottles",
        ("room", "palace") => "a rich hall in a palace",
        ("room", "shop") => "a small old shop",
        ("room", "attic") => "a dusty attic",
        ("room", _) => "a simple room",
        _ => return article(&name_of(bg).to_lowercase()),
    }
    .to_string()
}

/// The name of the colour that is nearest: "3fa7a0" -> "teal".
fn colour(c: &str) -> String {
    let parts = |h: &str| u32::from_str_radix(h, 16).ok().filter(|_| h.len() == 6).map(|v| [16, 8, 0].map(|s| (v >> s & 255) as i32));
    let named = |n: &str| match n { "grey" => "gray".to_string(), "navy" => "navy blue".into(), "gold" => "golden".into(), "ink" => "black".into(), n => n.into() };
    let Some(c) = parts(c) else { return named(c) };
    COLORS.iter().filter_map(|(n, h)| Some((*n, parts(h)?))).min_by_key(|(_, h)| (0..3).map(|i| (h[i] - c[i]).pow(2)).sum::<i32>()).map_or("grey".into(), |n| named(n.0))
}

/// How somebody looks, for a painter who has never seen them.
pub fn look(a: &Args) -> String {
    let s = |k: &str| a.get(k).map(String::as_str).filter(|v| !matches!(*v, "0" | "none" | "off")).unwrap_or("");
    if !s(LOOKS).is_empty() {
        return s(LOOKS).trim_end_matches('.').to_string();
    }
    if s("wear") == "creature" {
        return format!("a small round friendly furry creature with {} fur and big eyes", colour(s("top")));
    }
    let beard = match s("beard") { "stubble" => ", stubble", "mustache" => ", a moustache", "handlebar" => ", a big handlebar moustache", "goatee" => ", a goatee", "full" => ", a full beard", _ => "" };
    let woman = beard.is_empty() && (matches!(s("style"), "long" | "wavy" | "bun") || matches!(s("wear"), "dress" | "apron") || s("hat") == "bonnet");
    let hair = if s("hair").is_empty() { "brown".into() } else { colour(s("hair")).replace("orange", "red").replace("ginger", "red") };
    let cut = match s("style") {
        "bald" => "a bald head".to_string(),
        "bun" => format!("{hair} hair in a bun"),
        "side" => format!("{hair} hair with a side part"),
        "slick" => format!("{hair} hair combed back"),
        "bowl" => format!("a {hair} bowl cut"),
        "" => format!("short {hair} hair"),
        x => format!("{x} {hair} hair"),
    };
    let skin = match s("skin") { "2" => " with tan skin,", "3" => " with brown skin,", "4" => " with dark skin,", _ => "" };
    let top = if s("top").is_empty() { "red".into() } else { colour(s("top")) };
    let cloth = match s("wear") {
        "suit" => format!("a {top} suit"),
        "lab" => "a white lab coat".into(),
        "military" => format!("a {top} military uniform{}", if s("medals").is_empty() { "" } else { " with medals" }),
        "vest" => format!("a {top} vest over a white shirt"),
        "apron" => format!("a {top} dress with a white apron"),
        "dress" => format!("a long {top} dress"),
        "hoodie" => format!("a {top} hoodie"),
        "stripes" => format!("a {top} and white striped shirt"),
        "tank" => format!("a {top} sports shirt"),
        "peasant" => format!("simple old {top} farmer clothes"),
        "tunic" => format!("a {top} tunic"),
        "toga" => format!("a {top} Roman toga"),
        "tudor" => format!("a {top} Tudor doublet"),
        "robe" => format!("a {top} royal robe with fur"),
        _ => format!("a {top} shirt"),
    };
    let hat = match s("hat") {
        "" => "",
        "cap" => " and a flat cap",
        "bowler" => " and a bowler hat",
        "tophat" => " and a black top hat",
        "fedora" => " and a fedora",
        "slouch" => " and a wide hat",
        "helmet" => " and a steel helmet",
        "officer" => " and an officer's cap",
        "crown" => " and a golden crown",
        "pirate" => " and a pirate hat",
        "bandana" => " and a red bandana",
        "bonnet" => " and a white bonnet",
        "nightcap" => " and a nightcap",
        "pith" => " and a white pith helmet",
        "conical" => " and a cone-shaped straw hat",
        "roman" => " and a Roman helmet",
        "laurel" => " and a laurel wreath",
        "tudorcap" => " and a flat Tudor cap",
        "party" => " and a party hat",
        "headphones" => " and headphones",
        _ => "",
    };
    let cape = if s("cape").is_empty() { String::new() } else { format!(" with a long {} cape", colour(s("cape"))) };
    let fat = a.get("fat").and_then(|f| f.parse::<f32>().ok()).unwrap_or(1.0) > 1.15;
    let glasses = if s("glasses").is_empty() { "" } else { ", glasses" };
    let old = matches!(s("hair"), "gray" | "white") && s("style") != "wild";
    let build = match (old, fat) { (true, true) => "an old heavy", (true, _) => "an old", (_, true) => "a heavy", _ => "a" };
    format!("{build} {}{skin} with {cut}{beard}{glasses}, wearing {cloth}{cape}{hat}", if woman { "woman" } else { "man" }).replace(", with", " and")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::{LineTiming, compile};
    use crate::script::parse;

    #[test]
    fn a_hero_is_painted_with_the_cape() {
        let who = |a: &[(&str, &str)]| look(&a.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
        let hero = who(&[("top", "purple"), ("cape", "yellow"), ("hat", "crown")]);
        assert!(hero.ends_with("wearing a purple shirt with a long yellow cape and a golden crown"), "{hero}");
        assert!(!who(&[("top", "purple")]).contains("cape"));
    }

    #[test]
    fn a_story_says_when_it_happens_and_how_its_people_look() {
        let shared: BTreeMap<String, (String, Args)> = crate::script::parse_cast("you = person wear=hoodie top=teal voice=am_michael\nfarmer = person wear=vest").into_iter().collect();
        let text = "title: T\n---\n== farm\n@ you#a l; person#b r wear=suit; person#c wear=dress\nOne two three.\n";
        let mut s = parse(text).unwrap();
        let was = s.clone();
        settle(&mut s, "Ancient Egypt: \"mud\" brick\nhouses");
        dress(&mut s, &shared, "viewer", "an Egyptian man in a {white} linen tunic");
        dress(&mut s, &shared, "man", "an Egyptian scribe in a long white robe");
        dress(&mut s, &shared, "farmer", "nobody has seen this one");
        let again = parse(&crate::script::print(&s)).unwrap();
        assert_eq!((again.get(WORLD), again.cast.len()), ("Ancient Egypt: mud brick houses", 1));
        let you = &again.cast["you"];
        assert_eq!((you.0.as_str(), you.1["voice"].as_str(), look(&you.1).as_str()), ("person", "am_michael", "an Egyptian man in a white linen tunic"));
        let who: Vec<String> = again.scenes[0].setup.iter().filter_map(|c| if let Cue::Enter { kind, args, .. } = c { (kind == "person").then(|| look(args)) } else { None }).collect();
        assert_eq!(who, ["an Egyptian scribe in a long white robe", "a woman with short brown hair, wearing a long red dress"]);
        // an empty text takes it back
        settle(&mut s, " ");
        dress(&mut s, &shared, "viewer", "");
        dress(&mut s, &shared, "man", "");
        assert_eq!(s, was);
    }

    fn board(text: &str) -> Storyboard {
        let mut s = parse(&format!("title: T\ncast: rower = person wear=dress top=navy style=long hair=brown\ncast: soldier = person wear=military top=khaki hat=helmet\n---\n{text}")).unwrap();
        s.meta.insert("music".into(), "x".into());
        // two and a half words a second
        let times: Vec<LineTiming> = s.scenes.iter().flat_map(|x| &x.lines).map(|l| LineTiming { duration: l.words.len() as f32 * 0.4, words: (0..l.words.len()).map(|i| (i as f32 * 0.4, i as f32 * 0.4 + 0.35)).collect(), ..Default::default() }).collect();
        compile(&s, &times, &Style { engine: "paint".into(), ..Default::default() })
    }

    const STORM: &str = "== sea storm\n@ rower#a l bob face=worried; rowboat#b l bob\nThe storm turned over a boat.\nShe {a face=shock pose=panic} ran out with no coat and no shoes, and then she rowed.\n\n== shore\n@ rower#a l; soldier#s r pose=salute\nShe pulled two soldiers out of the sea.\n";

    #[test]
    fn a_story_becomes_pictures_with_words() {
        let v = shots(&board(STORM));
        assert_eq!(v.iter().map(|s| (s.scene, s.size)).collect::<Vec<_>>(), [(0, Size::Wide), (0, Size::Close), (1, Size::Wide)]);
        assert_eq!(v[0].see, "the rower sitting in a small rowing boat, worried face, place: the open sea, in a storm with dark clouds");
        assert_eq!(v[1].act, Act::Shock);
        assert_eq!(v[0].who[0].look, "a woman with long brown hair, wearing a long navy blue dress");
        assert_eq!(v[2].see, "on the left the rower, on the right the soldier saluting, place: a rocky shore with a white lighthouse");
        assert_eq!(v[2].who.len(), 2);
        // without a gap from the first to the last picture
        assert!(v.windows(2).all(|p| (p[0].end - p[1].start).abs() < 0.11), "{v:#?}");
    }

    #[test]
    fn the_words_of_the_script_win_and_cut_nothing_else() {
        let old = shots(&board(STORM));
        let text = STORM.replace("She {a face", "{cam see=\"the soldier waves from a rock\" shot=wide take=2} She {a face");
        let new = shots(&board(&text));
        assert_eq!(new.iter().map(|s| (s.start * 100.0) as i32).collect::<Vec<_>>(), old.iter().map(|s| (s.start * 100.0) as i32).collect::<Vec<_>>());
        assert_eq!((new[1].see.as_str(), new[1].told, new[1].take, new[1].size), ("the soldier waves from a rock", true, 2, Size::Wide));
        assert_eq!(new[1].who.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["soldier"], "he is known from another scene, and the rower is not in the words");
        // in the middle of a sentence it begins a picture of its own
        let text = STORM.replace("and then", "{cam see=\"an oar\"} and then");
        assert_eq!(shots(&board(&text)).len(), 4);
    }

    #[test]
    fn an_order_is_written_where_the_picture_begins() {
        let mut s = parse(&format!("title: T\n---\n{STORM}")).unwrap();
        let args = |l: &[(&str, &str)]| -> Args { l.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
        let shot = &shots(&board(STORM))[1];
        assert_eq!(shot.word, 6);
        order(&mut s, shot.word, &args(&[("see", "a \"wet\" {rower}"), ("shot", "wide"), ("zoom", "3")]));
        order(&mut s, shot.word, &args(&[("take", "1")]));
        let text = crate::script::print(&s);
        assert!(text.contains("{cam see=\"a wet rower\" shot=wide take} She"), "{text}");
        order(&mut s, shot.word, &args(&[("see", ""), ("shot", ""), ("take", "")]));
        assert!(!crate::script::print(&s).contains("cam"));
        order(&mut s, 9999, &args(&[("take", "1")]));
    }

    #[test]
    fn a_long_sentence_gets_more_than_one_picture() {
        let long = "One two three four five six seven eight nine ten, one two three four five six seven eight nine ten one two three.";
        let v = shots(&board(&format!("== farm\n{long}\n")));
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].said.split(' ').next(), Some("one"), "it is cut after the comma");
        assert_eq!(v[0].see, "a farm with wide fields");
        // a map is drawn, not painted
        assert!(shots(&board(&format!("== map\n{long}\n"))).is_empty());
    }

    #[test]
    fn a_name_is_a_whole_word() {
        assert!(names("The Rower's boat", "rower") && !names("a grower", "rower") && !names("rowers", "rower"));
        assert_eq!((colour("3fa7a0"), colour("khaki")), ("teal".into(), "khaki".into()));
    }
}
