//! What does somebody want to see? "drop a piano from the Eiffel Tower on Mars" becomes an
//! experiment by rules: a thing, a place and what happens to it. Nothing is guessed: a word
//! that is not understood is named, and the nearest ideas that work are offered.
use crate::data::{DATA, Thing};
use crate::num::seed_of;
use crate::{Args, EXPERIMENTS, words, words::capital};
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub struct Idea {
    pub experiment: &'static str,
    pub args: Args,
}

/// Why it cannot be done, in one plain sentence, and what can.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub why: String,
    pub ideas: Vec<String>,
}

/// Words that only hold a sentence together.
const SMALL: &str = "what if not would will could can should might happen happens happened when you we i they he she it its a an the this that these from off of top edge on at in to into onto and or vs versus against with how fast long far high hard quick quickly fall falls falling fell drop drops dropped dropping do does did is are be was were really actually ever just only same time then until so real big one building house roof cliff tower bridge skyscraper window balcony hill mountain down over out up through let go gets get much many it's what's survive survives land lands hit hits ground kill kills test experiment compare compared than show your my our there who wins first faster slower between for them each other both after before like all way as together by which every each another some again me us does there's sky often take takes";
/// Numbers that nobody asked for are not passed over in silence.
const COUNTS: &str = "two three four five six seven eight nine ten twelve thirteen fifteen twenty fifty hundred thousand million";
/// What we cannot do, and what comes nearest.
const INSTEAD: &[(&str, &str)] = &[("kick", "throw"), ("kicks", "throw"), ("kicking", "throw"), ("kicked", "throw"), ("roll", "drop"), ("rolls", "drop")];

/// Words that name an experiment, the more special ones first. A "+" needs both words.
const TOPICS: &[(&str, &[&str])] = &[
    ("wave", &["pendulum wave", "pendulum waves", "row of pendulums", "dancing pendulums", "fifteen pendulums"]),
    ("chaos", &["double pendulum", "double pendulums", "butterfly effect", "chaos", "two pendulums"]),
    ("cradle", &["newton's cradle", "newtons cradle", "newton cradle", "swinging steel balls", "cradle"]),
    ("galton", &["galton board", "galton", "bell curve", "plinko", "bean machine", "pegs", "board of nails", "nails"]),
    ("dominoes", &["domino", "dominoes", "dominos"]),
    ("pi", &["blocks count pi", "colliding blocks", "blocks that count pi", "count pi", "counting pi", "pi"]),
    ("tower", &["stacked balls", "on top of a basketball", "stacked on another ball", "ball on another ball", "ball on top of another", "ball on top of a", "ball on a basketball", "balls on top of balls", "galilean cannon"]),
    ("race", &["fastest slide", "fastest track", "fastest curve", "fastest way down", "brachistochrone", "slide", "ramp", "ramps", "slides"]),
    ("stack", &["overhang", "lean over the edge", "stack books", "stack of books", "stack blocks", "stack of blocks", "overhanging", "books", "blocks"]),
    ("lift", &["elevator", "elevators"]),
    ("tunnel", &["gravity train", "tunnel", "hole through", "dig through", "through a hole", "hole in the earth", "through the earth", "through the planet", "through the center", "through the middle"]),
    ("swing", &["swing", "swings", "resonance"]),
    ("orbit", &["into orbit", "orbit", "around a moon", "around the moon", "around deimos", "around phobos", "from behind"]),
];
/// Words that belong to an experiment and are no riddle there.
const KNOWN: &[(&str, &str)] = &[
    ("wave", "pendulum pendulums wave waves row dance dances dancing fifteen 15 in step"),
    ("chaos", "pendulum pendulums double two 2 twins chaos butterfly effect start degree apart almost start"),
    ("cradle", "newton's newtons newton cradle steel ball balls swinging heavy lift two three four five 5 heavier"),
    ("galton", "galton board bell curve plinko bean machine pegs balls ball marbles make makes luck nails 200 hundred two"),
    ("dominoes", "domino dominoes dominos grow grows growing bigger larger tiny small giant knock knocks topple topples push building skyscraper size taller tower last previous times 1.5 half chain reaction thirteen 13"),
    ("pi", "blocks block count counts counting compute computes calculate find finds know knows two 2 three pi colliding collide knock knocks digits wall"),
    ("tower", "stacked balls ball basketball tennis soccer galilean cannon bounce bounces higher two 2 another each"),
    ("race", "three 3 two fastest slide slides track tracks curve curves brachistochrone ramp ramps race races ball balls straight line shortest shape bent"),
    ("stack", "five 5 stack stacks stacked stacking overhang overhanging lean leaning table books book blocks block without glue falling tower"),
    ("lift", "elevator elevators cable breaks break broke snaps snap jump jumping jumps person last moment second me"),
    ("tunnel", "gravity train tunnel hole dig dug digging middle center centre earth jump jumping other side world planet paris tokyo new york sydney london straight me person"),
    ("swing", "higher swing swings resonance push pushes pushing small rhythm child kid playground tiny"),
    ("orbit", "comes come back behind three 3 orbit throw throws throwing ball baseball around moon small tiny pitch person me hand"),
];
const DROP: &[&str] = &["drop", "drops", "dropped", "dropping", "fall", "falls", "falling", "fell", "jump", "jumps", "jumping", "jumped", "push", "pushed", "let", "falls", "land", "lands"];
const THROW: &[&str] = &["throw", "throws", "throwing", "threw", "thrown", "pitch", "pitched", "hurl", "toss", "hit", "launch", "shoot", "fly", "flies"];
const BOUNCE: &[&str] = &["bounce", "bounces", "bouncing", "bounced"];

/// One text of the user, word by word; what is understood is crossed out.
struct Text {
    words: Vec<String>,
    done: Vec<bool>,
}

impl Text {
    fn new(t: &str) -> Self {
        let t = t.to_lowercase().replace('\u{2019}', "'").replace("show me", " ");
        // "300ft" -> "300 ft"; "1,000" -> "1000"
        let c: Vec<char> = t.chars().collect();
        let mut s = String::new();
        for (i, x) in c.iter().enumerate() {
            let digit = |j: Option<usize>| j.and_then(|j| c.get(j)).is_some_and(char::is_ascii_digit);
            match x {
                ',' if digit(i.checked_sub(1)) && digit(Some(i + 1)) => {}
                '.' if digit(Some(i + 1)) => s.push('.'),
                x if x.is_alphabetic() && digit(i.checked_sub(1)) => { s.push(' '); s.push(*x) }
                x if x.is_alphanumeric() || *x == '\'' => s.push(*x),
                _ => s.push(' '),
            }
        }
        let words: Vec<String> = s.split_whitespace().map(|w| w.trim_matches('\'').to_string()).filter(|w| !w.is_empty()).collect();
        Self { done: vec![false; words.len()], words }
    }
    /// Where this name stands, as whole words that are still free. "a cats" finds cat.
    fn find(&self, name: &str) -> Option<usize> {
        let n: Vec<&str> = name.split(' ').collect();
        let same = |have: &str, want: &str| have == want || have.strip_suffix('s').is_some_and(|h| h == want);
        (0..(self.words.len() + 1).saturating_sub(n.len())).find(|i| n.iter().enumerate().all(|(j, w)| !self.done[i + j] && same(&self.words[i + j], w)))
    }
    /// The same, and crosses it out. Answers where it stood.
    fn take(&mut self, name: &str) -> Option<usize> {
        let i = self.find(name)?;
        let n = name.split(' ').count();
        self.done[i..i + n].iter_mut().for_each(|d| *d = true);
        Some(i)
    }
    fn has(&self, l: &[&str]) -> bool {
        self.words.iter().any(|w| l.contains(&w.as_str()))
    }
    fn left(&self) -> Vec<&str> {
        self.words.iter().zip(&self.done).filter(|(_, d)| !**d).map(|(w, _)| w.as_str()).collect()
    }
}

/// All things, worlds or places that are named, in the order of the text; the longest names
/// are looked for first ("person with a parachute" before "person").
fn all<'a>(t: &mut Text, names: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<String> {
    let mut n: Vec<(&str, &str)> = names.collect();
    n.sort_by_key(|x| std::cmp::Reverse(x.0.len()));
    let mut found: Vec<(usize, &str)> = vec![];
    for (name, id) in n {
        while let Some(i) = t.take(name) {
            if !found.iter().any(|f| f.1 == id) {
                found.push((i, id));
            }
        }
    }
    found.sort();
    found.into_iter().map(|f| f.1.to_string()).collect()
}

/// "300 feet", "2 miles", "100 m" -> metres. A floor of a house: around 3 m (article "Storey").
fn metres(t: &mut Text) -> Option<f64> {
    const UNITS: &[(&str, f64)] = &[("feet", 0.3048), ("foot", 0.3048), ("ft", 0.3048), ("meters", 1.0), ("metres", 1.0), ("meter", 1.0), ("metre", 1.0), ("m", 1.0), ("miles", 1609.344), ("mile", 1609.344), ("mi", 1609.344), ("kilometers", 1000.0), ("kilometres", 1000.0), ("km", 1000.0), ("story", 3.0), ("stories", 3.0), ("storey", 3.0), ("storeys", 3.0), ("floor", 3.0), ("floors", 3.0)];
    let i = (0..t.words.len().saturating_sub(1)).find(|i| t.words[*i].parse::<f64>().is_ok() && UNITS.iter().any(|u| u.0 == t.words[i + 1]))?;
    let k = UNITS.iter().find(|u| u.0 == t.words[i + 1])?.1;
    (t.done[i], t.done[i + 1]) = (true, true);
    Some(t.words[i].parse::<f64>().ok()? * k)
}

fn args(pairs: &[(&str, &str)]) -> Args {
    pairs.iter().filter(|p| !p.1.is_empty()).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

pub fn understand(idea: &str) -> Result<Idea, Refusal> {
    let no = |why: String| Err(Refusal { why, ideas: near(idea, 3) });
    let mut t = Text::new(idea);
    if t.words.is_empty() {
        return no("Type what should happen, for example: drop a piano from the Eiffel Tower.".into());
    }
    let bare = ["without a parachute", "without parachute", "no parachute"].iter().any(|w| t.take(w).is_some());
    let vacuum = ["without any air", "without air", "no air", "in a vacuum", "in vacuum", "vacuum"].iter().any(|w| t.take(w).is_some());

    let around = t.has(THROW) && t.has(&["around"]) && DATA.world.iter().any(|w| t.has(&[w.id.as_str()]));
    let topic = if around { Some("orbit") } else { TOPICS.iter().find(|(_, names)| names.iter().any(|n| t.find(n).is_some())).map(|x| x.0) };
    // two pendulums are chaos, but a ball is dropped, thrown or raced
    if let Some(id) = topic.filter(|id| !(["race", "stack"].contains(id) && t.has(DROP) && !t.has(&["fastest", "slide", "stack", "overhang"]))) {
        return special(id, t, idea);
    }

    let worlds = all(&mut t, DATA.world.iter().flat_map(|w| w.names.iter().map(String::as_str).chain([w.id.as_str()]).map(|n| (n, w.id.as_str()))));
    let mut things = all(&mut t, DATA.thing.iter().flat_map(|w| w.names.iter().map(|n| (n.as_str(), w.id.as_str()))));
    let places = all(&mut t, DATA.place.iter().filter(|p| !p.hidden).flat_map(|w| w.names.iter().map(|n| (n.as_str(), w.id.as_str()))));
    let high = metres(&mut t);
    if bare && things.is_empty() {
        things.push("person".into());
    }
    // "bouncy ball or basketball?": without a verb and without a height, balls bounce
    let balls = !things.is_empty() && places.is_empty() && high.is_none() && !t.has(DROP) && !t.has(THROW) && things.iter().all(|x| crate::data::thing(x).is_some_and(|x| x.bounce > 0.0));
    let (throw, bounce) = (t.has(THROW) && !t.has(DROP), t.has(BOUNCE) || balls);

    let verbs = [DROP, THROW, BOUNCE].concat();
    let strange: Vec<String> = t.left().iter().filter(|w| !SMALL.split(' ').any(|s| s == **w) && !verbs.contains(w)).map(|w| w.to_string()).collect();
    if !strange.is_empty() {
        return Err(unknown(&strange, idea, false));
    }
    let many = |v: &[String]| v.join("|");
    if things.len() > 3 || worlds.len() > 3 || (things.len() > 1 && worlds.len() > 1 && things.len() != worlds.len()) {
        return no("That is too much for one experiment. Take up to three things in one place, or one thing on up to three worlds.".into());
    }
    // "fall from an airliner": the one who watches falls
    if things.is_empty() && t.has(&["jump", "fall", "jumping", "falling"]) {
        things.push("person".into());
    }
    if things.is_empty() {
        let w = if throw { "throw" } else if bounce { "bounce" } else { "drop" };
        return no(format!("What do you want to {w}? I have real numbers for {}.", some_things(6)));
    }
    let on = many(&worlds);
    let air = if vacuum { "0" } else { "" };
    if bounce {
        if let Some(x) = things.iter().filter_map(|x| crate::data::thing(x)).find(|x| x.bounce <= 0.0) {
            return no(format!("I do not know how well {} bounces. I know it for a rubber ball, a basketball, a tennis ball, a soccer ball, a golf ball and a baseball.", x.say));
        }
        let from = high.map(|h| format!("{h}")).unwrap_or_default();
        return Ok(Idea { experiment: "bounce", args: args(&[("bounce", "1"), ("what", &many(&things)), ("on", &on), ("from", &from), ("air", air)]) });
    }
    if throw {
        // a ball that is thrown on a very small moon does not come back
        if worlds.iter().any(|w| crate::data::world(w).escape < 60.0) && worlds.len() == 1 {
            return Ok(Idea { experiment: "orbit", args: args(&[("orbit", "1"), ("on", &on)]) });
        }
        return Ok(Idea { experiment: "throw", args: args(&[("throw", "1"), ("what", &many(&things)), ("on", &on), ("air", air)]) });
    }
    let from = match (places.first(), high) {
        (Some(_), _) if places.len() > 1 => return no("One place at a time, please: which height should I take?".into()),
        (Some(p), _) => p.clone(),
        (None, Some(h)) if h > 60_000.0 => return no(format!("That is too high for this experiment. I can drop things from up to {}.", words::say(60_000.0, crate::Unit::Length))),
        (None, Some(h)) if h < 1.0 => return no("That is too low to see anything. Take at least 4 feet.".into()),
        (None, Some(h)) => format!("{h}"),
        (None, None) => {
            let the = crate::data::thing(&things[0]).map_or("it", |x| x.the.as_str());
            let mut r = Refusal { why: format!("From where do you want to drop {the}? Name a place or a height, for example 300 feet."), ideas: vec![] };
            let say: Vec<&str> = things.iter().filter_map(|x| crate::data::thing(x)).map(|x| x.say.as_str()).collect();
            let here = worlds.first().map(|w| format!(" {}", crate::data::world(w).on)).unwrap_or_default() + if vacuum { " without air" } else { "" };
            r.ideas = ["the Eiffel Tower", "the Burj Khalifa", "an airliner"].iter().map(|p| format!("Drop {} from {p}{here}", say.join(" and "))).collect();
            return Err(r);
        }
    };
    let mut on = on;
    if let Some(p) = crate::data::place(&from).filter(|p| !p.world.is_empty()) {
        if worlds.iter().any(|w| *w != p.world) {
            return no(format!("{} is a cliff {}, and nowhere else.", p.say, crate::data::world(&p.world).on));
        }
        on = p.world.clone();
    }
    Ok(Idea { experiment: "fall", args: args(&[("fall", "1"), ("what", &many(&things)), ("from", &from), ("on", &on), ("air", air)]) })
}

/// Experiments that are not about any thing in any place.
fn special(id: &'static str, mut t: Text, idea: &str) -> Result<Idea, Refusal> {
    let no = |why: String| Err(Refusal { why, ideas: near(idea, 3) });
    let mut a = args(&[(id, "1")]);
    let worlds = all(&mut t, DATA.world.iter().flat_map(|w| w.names.iter().map(String::as_str).chain([w.id.as_str()]).map(|n| (n, w.id.as_str()))));
    let mine = KNOWN.iter().find(|k| k.0 == id).map_or("", |k| k.1);
    match id {
        "lift" => {
            let places = all(&mut t, DATA.place.iter().filter(|p| p.shape == "building" || p.shape == "tower").flat_map(|w| w.names.iter().map(|n| (n.as_str(), w.id.as_str()))));
            if let Some(p) = places.first() {
                a.insert("from".into(), p.clone());
            }
        }
        "tunnel" => {
            if t.has(&["paris"]) && t.has(&["tokyo"]) {
                a.insert("to".into(), "paris-tokyo".into());
            }
        }
        "orbit" => {
            let small = worlds.iter().find(|w| crate::data::world(w).escape < 60.0).cloned();
            if small.is_none() && !worlds.is_empty() {
                let w = crate::data::world(&worlds[0]);
                return no(format!("Nobody can throw that hard. {}, a ball needs {} to get away. It works on Deimos and Phobos, the small moons of Mars.", capital(&w.on), words::say(w.escape, crate::Unit::Speed)));
            }
            a.insert("on".into(), small.unwrap_or_else(|| "deimos".into()));
        }
        _ => {}
    }
    if id != "orbit" && worlds.iter().any(|w| w != "earth") {
        if !EXPERIMENTS.iter().any(|e| e.id == id && e.keys.contains(&"on")) {
            return no("I do this experiment on Earth. On other worlds I can drop, throw and bounce things.".into());
        }
        if worlds.len() > 1 {
            return no("One world at a time for this experiment, please: which one should I take?".into());
        }
        a.insert("on".into(), worlds[0].clone());
    }
    let strange: Vec<String> = t.left().iter().filter(|w| !SMALL.split(' ').chain(mine.split(' ')).any(|s| s == **w)).map(|w| w.to_string()).collect();
    if !strange.is_empty() {
        return Err(unknown(&strange, idea, true));
    }
    Ok(Idea { experiment: id, args: a })
}

/// "special": an experiment that takes no things and no places.
fn unknown(strange: &[String], idea: &str, special: bool) -> Refusal {
    let mut ideas = near(idea, 3);
    let mut first = |new: String| {
        if understand(&new).is_ok() {
            ideas.retain(|i| *i != new);
            ideas.insert(0, new);
            ideas.truncate(3);
        }
    };
    let quoted = |l: &[&String]| l.iter().take(3).map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(" and ");
    if let Some((w, can)) = strange.iter().find_map(|w| INSTEAD.iter().find(|i| i.0 == w).map(|i| (w, i.1))) {
        first(swap(idea, w, can));
        return Refusal { why: format!("I cannot show \"{w}\" yet. I can {can} it."), ideas };
    }
    if let Some(n) = strange.iter().find(|w| w.parse::<f64>().is_ok() || COUNTS.split(' ').any(|c| c == *w)) {
        return Refusal { why: format!("I do not know what to do with the number \"{n}\" here. Leave it out, or write a height, for example 300 feet."), ideas };
    }
    // a slip of the finger: "elefant"
    let names = || DATA.thing.iter().flat_map(|t| &t.names).chain(DATA.place.iter().filter(|p| !p.hidden).flat_map(|p| &p.names)).chain(DATA.world.iter().map(|w| &w.id));
    let known: Vec<&String> = strange.iter().filter(|w| names().any(|n| n.split(' ').any(|n| n == *w))).collect();
    if special && !known.is_empty() {
        return Refusal { why: format!("I know {}, but not in this experiment. Leave it out, or take one of these ideas.", quoted(&known)), ideas };
    }
    let close = strange.iter().find_map(|w| names().filter(|n| w.len() > 3 && n.len() > 3).map(|n| (slips(w, n), w, n)).filter(|x| x.0 <= 2 && x.0 * 3 < x.1.len()).min_by_key(|x| x.0));
    if let Some((_, w, n)) = close {
        first(swap(idea, w, n));
        return Refusal { why: format!("I do not know \"{w}\". Did you mean \"{n}\"?"), ideas };
    }
    Refusal { why: format!("I have no numbers for {}, and I do not make numbers up. I know things like {}, and places like the Eiffel Tower, the Burj Khalifa and Mount Everest.", quoted(&strange.iter().collect::<Vec<_>>()), some_things(5)), ideas }
}

/// The idea with another word, as the user wrote it: "Eifel Tower" -> "Eiffel Tower".
fn swap(idea: &str, old: &str, new: &str) -> String {
    let l: Vec<String> = idea.split_whitespace().map(|w| {
        let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
        if bare.to_lowercase() != old {
            return w.to_string();
        }
        let new = if bare.starts_with(|c: char| c.is_uppercase()) { capital(new) } else { new.to_string() };
        w.replacen(bare, &new, 1)
    }).collect();
    capital(&l.join(" "))
}


fn some_things(n: usize) -> String {
    let v: Vec<&str> = DATA.thing.iter().take(n).map(|t: &Thing| t.say.as_str()).collect();
    v.join(", ")
}

/// How many letters are wrong.
fn slips(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut last = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let up = row[j];
            row[j] = (up + 1).min(row[j - 1] + 1).min(last + usize::from(a[i - 1] != b[j - 1]));
            last = up;
        }
    }
    row[b.len()]
}

/// Ideas that work, from the kind of video itself (packs/kinds/experiment.toml).
pub static IDEAS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let kind: toml::Table = toml::from_str(include_str!("../../../packs/kinds/experiment.toml")).unwrap_or_default();
    kind.get("topics").and_then(|t| t.as_array()).map(|t| t.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
});

/// The ideas that look most like this text.
pub fn near(idea: &str, n: usize) -> Vec<String> {
    let have = Text::new(idea).words;
    let seed = seed_of(idea);
    let small = |w: &str| w.len() < 3 || SMALL.split(' ').any(|s| s == w);
    let mut v: Vec<(usize, usize, &String)> = IDEAS.iter().enumerate().map(|(i, x)| {
        let same = Text::new(x).words.iter().filter(|w| !small(w) && have.iter().any(|h| h == *w || (h.len() > 3 && slips(h, w) == 1))).count();
        (same, (i + seed as usize) % IDEAS.len(), x)
    }).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v.into_iter().take(n).map(|x| x.2.clone()).collect()
}
