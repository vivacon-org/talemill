//! What somebody does in a sentence, and what happens to the thing it is about. "She stole the
//! crown" is a hand that takes a crown, not a crown that hangs in the air beside her.
//! Only tables and rules: no AI, and the same words always give the same picture.
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    Take,
    Steal,
    Give,
    Throw,
    Carry,
    Eat,
    Make,
    Break,
    Push,
    Look,
    Come,
    Leave,
    Run,
    Fall,
    Sneak,
}

const ACTS: &[(Do, &[&str])] = &[
    (Do::Steal, &["stole", "stolen", "steal", "steals", "stealing", "robbed"]),
    (Do::Take, &["took", "taken", "take", "takes", "taking", "grabbed", "grabs", "found", "finds", "find", "picked", "picks", "caught", "bought", "buys", "discovered", "collected", "received", "pulled", "dug", "opened", "opens", "used", "uses", "got", "won"]),
    (Do::Give, &["gave", "given", "give", "gives", "giving", "handed", "sent", "sends", "brought", "brings", "delivered", "offered", "offers", "sold", "sells", "paid", "pays", "showed", "shows", "lent"]),
    (Do::Throw, &["threw", "thrown", "throw", "throws", "tossed", "dropped", "drops", "fired", "launched"]),
    (Do::Carry, &["carried", "carries", "carry", "carrying", "held", "holds", "holding", "hugged", "lifted", "wore", "wearing"]),
    (Do::Eat, &["ate", "eat", "eats", "eating", "eaten", "drank", "drinks", "drinking", "swallowed", "tasted"]),
    (Do::Make, &["built", "builds", "build", "building", "made", "makes", "make", "making", "created", "invented", "fixed", "repaired", "designed"]),
    (Do::Break, &["broke", "broken", "breaks", "crashed", "crashes", "smashed", "collapsed", "exploded", "sank", "sunk", "destroyed", "burst"]),
    (Do::Push, &["pushed", "pushes", "push", "pushing", "moved", "rolled", "kicked"]),
    (Do::Look, &["saw", "sees", "watched", "watches", "watching", "noticed", "spotted", "stared", "looked", "looks", "photographed"]),
    (Do::Come, &["came", "comes", "arrived", "arrives", "entered", "enters", "returned", "returns", "visited"]),
    (Do::Leave, &["leaves", "leave", "went", "departed", "vanished", "disappeared", "retired"]),
    (Do::Run, &["ran", "runs", "run", "running", "chased", "chases", "escaped", "escapes", "fled", "hurried", "rushed", "raced"]),
    (Do::Fall, &["fell", "slipped", "tripped", "fainted", "stumbled", "drowned"]),
    (Do::Sneak, &["hid", "hides", "hiding", "sneaked", "snuck", "crept", "spied", "smuggled"]),
];

const NOT: &[&str] = &["not", "never", "nobody", "nothing", "none", "no", "without", "didnt", "couldnt", "cannot", "cant", "wont", "wouldnt", "dont", "doesnt", "wasnt", "werent", "isnt", "arent", "hardly"];
const NOUN: &[&str] = &["a", "an", "the", "his", "her", "their", "its", "my", "your", "our", "this", "one", "first", "last", "long"];
const BE: &[&str] = &["was", "were", "been", "being", "is", "are", "be"];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Deed {
    pub what: Do,
    /// The word that says it.
    pub at: usize,
    /// "The cup was stolen": it is done to the thing, and nobody is seen doing it.
    pub passive: bool,
}

impl Deed {
    /// It needs a thing: somebody who takes nothing looks lost.
    pub fn needs_thing(&self) -> bool {
        !matches!(self.what, Do::Come | Do::Leave | Do::Run | Do::Fall | Do::Sneak)
    }
}

/// What is done in a sentence, if the table knows it. "words" are small letters only.
pub fn deed(words: &[String]) -> Option<Deed> {
    let word = |i: usize| words.get(i).map_or("", String::as_str);
    for at in 0..words.len() {
        let Some(what) = ACTS.iter().find(|a| a.1.contains(&word(at))).map(|a| a.0) else { continue };
        // "the run", "her find"
        if at > 0 && NOUN.contains(&word(at - 1)) {
            continue;
        }
        // nobody did it
        if (at.saturating_sub(3)..at).any(|i| NOT.contains(&word(i))) {
            return None;
        }
        // "fell in love", "fell asleep", "ran out of money", "took place", "found out"
        if matches!((word(at), word(at + 1)), ("fell", "in" | "asleep" | "for") | ("ran" | "run" | "runs", "out" | "for" | "a" | "the") | ("took" | "takes" | "take", "place" | "part" | "over" | "years" | "time") | ("found" | "find" | "finds", "out") | ("made" | "make" | "makes", "it" | "him" | "her" | "them" | "people" | "sure" | "sense") | ("went", "wrong" | "to" | "on")) {
            continue;
        }
        let ing = word(at).ends_with("ing");
        let passive = !ing && (at.saturating_sub(2)..at).any(|i| BE.contains(&word(i)));
        return Some(Deed { what, at, passive });
    }
    None
}

/// Where a thing belongs. Nothing hangs in the air that would not do so in life.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seat {
    /// Small enough for a hand.
    Hand,
    /// It stands on the ground beside the people.
    Ground,
    /// Larger than people: it stands behind them.
    Behind,
    Sky,
    /// A picture for a thought: a warning, an idea.
    Sign,
}

const BEHIND: &[&str] = &[
    "house", "house-with-garden", "houses", "derelict-house", "factory", "castle", "japanese-castle", "classical-building", "office-building", "school", "hospital", "bank", "church", "mosque", "synagogue", "hotel", "department-store", "stadium", "tent", "hut", "post-office", "ship",
    "passenger-ship", "sailboat", "ferry", "motor-boat", "canoe", "rowboat", "speedboat", "locomotive", "train", "railway-car", "metro", "tram", "bus", "ambulance", "fire-engine", "police-car", "taxi", "automobile", "sport-utility-vehicle", "delivery-truck", "articulated-lorry", "tractor", "racing-car", "volcano",
    "mountain", "snow-capped-mountain", "deciduous-tree", "evergreen-tree", "palm-tree", "statue-of-liberty", "tokyo-tower", "ferris-wheel", "roller-coaster", "desert-island", "building-construction", "manowar", "pirateship", "greenhouse", "insula", "paperhouse", "oldcar", "truck", "fountain",
    "cinema", "monorail", "tram-car", "cityscape", "bullet-train", "high-speed-train", "light-rail", "minibus", "pickup-truck", "trolleybus", "auto-rickshaw", "construction", "convenience-store", "japanese-post-office", "hindu-temple", "shinto-shrine", "circus-tent", "bridge-at-night", "mount-fuji",
    "desert", "national-park", "camping", "station", "mountain-railway", "suspension-railway", "oncoming-automobile", "oncoming-bus", "oncoming-taxi", "oncoming-police-car",
];
const GROUND: &[&str] = &[
    "barrel", "chest", "bench", "basin", "throne", "table", "window", "bed", "chair", "couch-and-lamp", "door", "ladder", "toilet", "bathtub", "shopping-cart", "oil-drum", "coffin", "wastebasket", "bicycle", "motorcycle", "motor-scooter", "manual-wheelchair", "motorized-wheelchair", "television",
    "computer", "desktop-computer", "tv", "amphora", "package", "parcel", "luggage", "wood", "rock", "brick", "anchor", "moai", "snowman", "christmas-tree", "potted-plant", "sheaf-of-rice", "wheat", "dentchair", "wellsign", "well", "column", "podium", "moviecam", "cannon", "closestool", "charger",
    "smallcage", "bigaxe", "grapebrick", "ammo", "washing-machine", "honey-pot", "robot", "slot-machine", "elevator", "file-cabinet", "printer", "wheel", "sled", "postbox", "headstone", "long-drum", "drum", "playground-slide", "bus-stop", "mirror", "seat", "hole", "cactus", "coral",
];
const SKY: &[&str] = &[
    "airplane", "small-airplane", "airplane-departure", "airplane-arrival", "helicopter", "rocket", "satellite", "flying-saucer", "sun", "sun-with-face", "cloud", "full-moon", "crescent-moon", "star", "glowing-star", "shooting-star", "comet", "parachute", "kite", "balloon", "rainbow", "tornado",
    "ringed-planet", "bird", "eagle", "dove", "butterfly", "honeybee", "bat", "globe-showing-americas", "globe-showing-europe-africa", "globe-showing-asia-australia",
];
const SIGN: &[&str] = &[
    "warning", "skull", "skull-and-crossbones", "light-bulb", "hourglass-not-done", "hourglass-done", "high-voltage", "snowflake", "chart-increasing", "chart-decreasing", "police-car-light", "brain", "fire", "water-wave", "droplet", "calendar", "red-heart", "broken-heart", "thought-balloon", "no-entry",
    "prohibited", "battery", "hundred-points", "collision", "dizzy", "zzz", "musical-notes", "musical-note", "trade-mark", "recycling-symbol", "radioactive", "biohazard",
];

pub fn seat(thing: &str) -> Seat {
    let name = thing.trim_start_matches("icon:");
    let one = |list: &[&str]| list.contains(&name);
    if one(BEHIND) {
        Seat::Behind
    } else if one(GROUND) || crate::stage::is_beast(thing) && !one(SKY) {
        Seat::Ground
    } else if one(SKY) {
        Seat::Sky
    } else if one(SIGN) {
        Seat::Sign
    } else {
        Seat::Hand
    }
}

/// Where the thing goes: "free" is the empty side of the stage, "c" between two people.
/// "card": words or a number stand at the top, so nothing may reach up there.
pub fn spot(thing: &str, free: &str, card: bool) -> String {
    let two = free == "c";
    match seat(thing) {
        Seat::Behind => format!("{free} z=-1 s={}", if card { 1.8 } else { 2.3 }),
        Seat::Ground | Seat::Hand => format!("{free} s={}", if two { 1.15 } else { 1.5 }),
        Seat::Sky if card => format!("{free}.mid s=1.1 float"),
        Seat::Sky => format!("{free}.air s=1.4 float"),
        Seat::Sign if two && card => "c.low s=0.9".into(),
        Seat::Sign if two => "c.air s=1.3".into(),
        Seat::Sign => format!("{free}.mid s=1.5"),
    }
}

/// Everything the rules need to know about one sentence.
pub struct Shot<'a> {
    pub deed: Option<&'a Deed>,
    /// The word at which it appears, and what it is.
    pub thing: Option<(usize, &'a str)>,
    /// Who does it ("a" or "b"), and somebody else on the stage.
    pub who: &'a str,
    pub other: Option<&'a str>,
    /// An animal has no hands.
    pub beast: bool,
    /// The empty side of the stage: "l", "r", or "c" between two people.
    pub free: &'a str,
    /// The name for a thing that stands on the stage.
    pub id: String,
    /// Number of words.
    pub len: usize,
    pub card: bool,
    /// The last sentence of its scene: who leaves need not come back.
    pub last: bool,
    /// Counts up, so that the same thing is not always shown in the same way.
    pub turn: usize,
    pub hammer: bool,
}

#[derive(Default, Debug, PartialEq)]
pub struct Play {
    /// (before which word, what happens); the number of words means: after the last one.
    pub cues: Vec<(usize, String)>,
    /// The thing stands on the stage under its own name.
    pub placed: Option<usize>,
    /// The deed gives the body its pose, so no other gesture may.
    pub posed: bool,
    /// Puts everything back at the start of the next sentence.
    pub undo: String,
}

impl Play {
    fn cue(&mut self, at: usize, text: String) {
        self.cues.push((at, text));
    }
    pub fn at(&self, word: usize) -> String {
        self.cues.iter().filter(|c| c.0 == word).fold(String::new(), |mut s, c| {
            let _ = write!(s, "{} ", c.1);
            s
        })
    }
}

/// The picture for a sentence: what the body does, and what happens to the thing.
pub fn play(s: &Shot) -> Play {
    let mut p = Play::default();
    let a = s.who;
    let id = &s.id;
    let Some((at, thing)) = s.thing else {
        body(s, &mut p);
        return p;
    };
    let hand = seat(thing) == Seat::Hand && !s.beast;
    let place = spot(thing, s.free, s.card);
    let grab = |pose: &str, size: f32| format!("{{{a} pose={pose} hold={thing} holds={size}; !pop gain=0.5}}");
    let deed = s.deed.filter(|d| d.needs_thing());
    // when both are said: the deed cannot happen before the thing is there
    let then = |d: &Deed| d.at.max(at + 1).min(s.len);
    let show = |p: &mut Play, how: &str| {
        p.placed = Some(at);
        p.cue(at, format!("{{+{thing}#{id} {place}{how}}} {{!pop gain=0.6}}"));
    };
    match deed.map(|d| (d.what, d)) {
        // nobody sees who does it: the thing is there, and then it is gone
        Some((Do::Steal, d)) if d.passive || s.beast || !hand => {
            show(&mut p, "");
            p.cue(then(d), format!("{{-{id} fade}} {{!whoosh gain=0.5}}"));
        }
        Some((Do::Break, d)) => {
            show(&mut p, "");
            p.cue(then(d), format!("{{{id} shake rot=14; !crash gain=0.5; cam shake}}"));
        }
        Some((Do::Make, d)) if !s.beast && !d.passive => {
            if s.hammer && d.at < at {
                p.cue(d.at, format!("{{{a} pose=tap hold=icon:hammer holds=0.6; !tap gain=0.6}}"));
                p.undo = format!("{{{a} -hold}} ");
                p.posed = true;
            }
            show(&mut p, " in=up");
        }
        Some((Do::Look, d)) => {
            if !s.beast {
                p.cue(d.at, format!("{{{a} pose=point}}"));
                p.posed = true;
            }
            show(&mut p, "");
            // near a large thing the people beside it would lose their heads
            if !s.card && seat(thing) != Seat::Behind {
                p.cue((at + 2).min(s.len), format!("{{cam zoom=1.5 on={id} dur=0.02}}"));
                p.undo = "{cam zoom=1 dur=0.02} ".into();
            }
        }
        Some((Do::Push, d)) if !hand && !d.passive && !s.beast => {
            p.cue(d.at.min(at), format!("{{{a} pose=reach}}"));
            show(&mut p, "");
            p.cue(then(d), format!("{{{id} >{} dur=1.2; !slide gain=0.5}}", if s.free == "l" { "ll" } else { "rr" }));
            p.posed = true;
        }
        Some((Do::Throw, d)) if !d.passive && !s.beast && matches!(seat(thing), Seat::Hand | Seat::Ground) => {
            let (from, to) = if a == "b" || s.free == "l" { ("cr.mid", "offl") } else { ("cl.mid", "offr") };
            p.cue(d.at.min(at), format!("{{{a} pose=reach}}"));
            p.placed = Some(at);
            p.cue(at, format!("{{+{thing}#{id} {from} s=0.9}}"));
            p.cue(then(d), format!("{{{id} >{to} arc dur=0.8; !whoosh gain=0.6}}"));
            p.posed = true;
        }
        Some((Do::Give, d)) if hand && !d.passive => {
            p.cue(at, grab("give", 0.75));
            p.undo = format!("{{{a} -hold}} ");
            p.posed = true;
            // and the other one has it now
            if let Some(b) = s.other.filter(|_| at + 2 < s.len) {
                p.cue((at + 3).min(s.len), format!("{{{a} -hold pose=stand; {b} pose=hold hold={thing} holds=0.75 face=happy}}"));
                p.undo = format!("{{{b} -hold}} ");
            }
        }
        Some((Do::Eat, d)) if hand && !d.passive => {
            p.cue(at, grab("drink", 0.6));
            p.undo = format!("{{{a} -hold}} ");
            p.posed = true;
        }
        Some((Do::Carry, _)) if !s.beast && matches!(seat(thing), Seat::Hand | Seat::Ground) && !crate::stage::is_beast(thing) => {
            p.cue(at, grab("carry", 0.95));
            p.undo = format!("{{{a} -hold}} ");
            p.posed = true;
        }
        Some((_, d)) if hand && !d.passive => {
            if d.at + 1 < at {
                p.cue(d.at, format!("{{{a} pose=reach}}"));
            }
            p.cue(at, grab("hold", 0.8));
            p.undo = format!("{{{a} -hold}} ");
            p.posed = true;
        }
        // nothing is done with it: somebody shows it
        None if hand && s.turn % 3 != 0 => {
            p.cue(at, grab(if s.turn % 3 == 1 { "hold" } else { "give" }, 0.8));
            p.undo = format!("{{{a} -hold}} ");
            p.posed = true;
            body(s, &mut p);
        }
        _ => {
            show(&mut p, if crate::stage::ANIMALS.contains(&thing) { " face=happy" } else { "" });
            body(s, &mut p);
        }
    }
    p
}

/// Deeds that need nothing but the body.
fn body(s: &Shot, p: &mut Play) {
    let Some(d) = s.deed.filter(|d| !d.needs_thing() && !d.passive) else { return };
    let a = s.who;
    let pose = |p: &mut Play, cue: String, undo: String| {
        // hands that hold something stay as they are
        if !p.posed {
            p.cue(d.at, cue);
            p.undo += &undo;
            p.posed = true;
        }
    };
    match d.what {
        Do::Run => {
            let still = if s.beast { "hop=0" } else { "pose=stand" };
            pose(p, if s.beast { format!("{{{a} hop; +speed on={a}}}") } else { format!("{{{a} pose=run; +speed on={a}}}") }, format!("{{-speed; {a} {still}}} "));
        }
        Do::Fall if !s.beast => pose(p, format!("{{{a} pose=kneel face=shock; !thud gain=0.6; cam shake}}"), format!("{{{a} pose=stand}} ")),
        Do::Sneak if !s.beast => pose(p, format!("{{{a} pose=sneak}}"), format!("{{{a} pose=stand}} ")),
        // the others stay on the stage, so it is not empty
        Do::Leave if s.last && s.other.is_some() => p.cue(s.len, format!("{{-{a} walk}}")),
        _ => {}
    }
}

/// Words that somebody says: after "she said," or in quotation marks, if they are few enough for
/// a bubble. The first word of them, and the text.
pub fn speech(words: &[&str]) -> Option<(usize, String)> {
    const SAY: &[&str] = &["said", "says", "asked", "asks", "shouted", "shouts", "answered", "answers", "replied", "yelled", "screamed", "whispered", "thought", "wrote", "told"];
    let quoted = words.iter().position(|w| w.starts_with(['"', '\u{201c}']));
    let said = words.iter().position(|w| w.ends_with([',', ':']) && SAY.contains(&crate::stage::bare(w).as_str())).map(|i| i + 1);
    let from = quoted.or(said)?;
    let end = if quoted.is_some() { words[from..].iter().position(|w| w.trim_end_matches(['.', ',', '!', '?']).ends_with(['"', '\u{201d}']) || w.ends_with(['"', '\u{201d}'])).map(|i| from + i + 1)? } else { words.len() };
    let text = words[from..end].join(" ").replace(['"', '\u{201c}', '\u{201d}', '*', '{', '}'], "");
    let text = text.trim_end_matches([',', ' ']).trim();
    if !(1..=8).contains(&(end - from)) || text.len() > 46 || text.is_empty() {
        return None;
    }
    let mut c = text.chars();
    let first: String = c.next().map(|x| x.to_uppercase().collect()).unwrap_or_default();
    Some((from, first + c.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<String> {
        s.split(' ').map(crate::stage::bare).collect()
    }
    fn shot<'a>(deed: Option<&'a Deed>, thing: Option<(usize, &'a str)>, len: usize) -> Shot<'a> {
        Shot { deed, thing, who: "a", other: Some("b"), beast: false, free: "c", id: "p1".into(), len, card: false, last: false, turn: 1, hammer: true }
    }
    fn all(p: &Play) -> String {
        p.cues.iter().map(|c| format!("{}:{} ", c.0, c.1)).collect()
    }

    #[test]
    fn a_thief_takes_the_crown_with_the_hand() {
        let w = words("Then she stole the crown at night");
        let d = deed(&w).unwrap();
        assert_eq!((d.what, d.at, d.passive), (Do::Steal, 2, false));
        let p = play(&shot(Some(&d), Some((4, "icon:crown")), w.len()));
        assert!(all(&p).contains("2:{a pose=reach}") && all(&p).contains("4:{a pose=hold hold=icon:crown"), "{p:?}");
        assert!(p.placed.is_none() && p.undo.contains("-hold"));
    }

    #[test]
    fn what_nobody_did_is_not_shown() {
        for t in ["Nobody ever stole the crown", "She did not steal it", "It was a long run", "They fell in love", "He found out"] {
            assert_eq!(deed(&words(t)), None, "{t}");
        }
    }

    #[test]
    fn a_stolen_cup_is_there_and_then_gone() {
        let w = words("In March the cup was stolen from a hall");
        let d = deed(&w).unwrap();
        assert!(d.passive);
        let p = play(&shot(Some(&d), Some((3, "icon:trophy")), w.len()));
        assert!(all(&p).contains("3:{+icon:trophy#p1 c") && all(&p).contains("5:{-p1 fade}"), "{p:?}");
    }

    #[test]
    fn a_gift_changes_hands() {
        let w = words("She gave a letter to the old king");
        let p = play(&shot(deed(&w).as_ref(), Some((3, "icon:envelope")), w.len()));
        assert!(all(&p).contains("3:{a pose=give hold=icon:envelope") && all(&p).contains("6:{a -hold pose=stand; b pose=hold"), "{p:?}");
        assert_eq!(p.undo, "{b -hold} ");
    }

    #[test]
    fn large_things_stand_behind_people_and_planes_fly() {
        assert!(spot("icon:factory", "c", false).starts_with("c z=-1"));
        assert!(spot("icon:airplane", "r", false).starts_with("r.air"));
        assert!(spot("barrel", "c", false).starts_with("c s="));
        assert_eq!(seat("icon:key"), Seat::Hand);
    }

    #[test]
    fn a_short_sentence_becomes_a_bubble() {
        let w = |s: &'static str| s.split(' ').collect::<Vec<_>>();
        assert_eq!(speech(&w("Ida said, only a donkey would think that.")), Some((2, "Only a donkey would think that.".into())));
        assert_eq!(speech(&w("He asked \"why me?\" and left.")), Some((2, "Why me?".into())));
        assert_eq!(speech(&w("She said, that the whole town had been wrong about it for many years.")), None);
        assert_eq!(speech(&w("She said nothing.")), None);
    }
}
