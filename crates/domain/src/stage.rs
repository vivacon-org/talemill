//! The auto-director: turns plain narration into a staged script, with rules
//! only. No AI, no tokens, and the same text always gives the same result.
//!
//! Input: the same header as a script, then scenes of plain sentences:
//!   [farm] farmer, emu
//!   In 1932 Australia went to war with birds. *THE BIRDS WON* The birds won.
//! The bracket line (place, then who) is optional. *TEXT* is shown on screen.
mod scene;

use crate::play::Shown;
use crate::script::{Args, Cue, Line, SceneSrc, Script};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub struct Words<'a> {
    /// Everything that can be put on stage, "icon:*" included.
    pub actors: &'a BTreeSet<String>,
    pub backgrounds: &'a BTreeSet<String>,
    /// Named characters of the packs.
    pub cast: &'a BTreeSet<String>,
}

const PLACES: &[(&str, &[&str])] = &[
    ("room style=lab", &["lab", "laboratory", "scientist", "scientists", "experiment", "surgery", "hospital", "factory"]),
    ("room style=palace", &["palace", "king", "queen", "castle", "royal", "emperor", "court"]),
    ("room style=bedroom", &["bedroom", "bed", "sleep", "asleep", "wake", "morning"]),
    ("room style=kitchen", &["kitchen", "cook", "cooking", "recipe", "breakfast", "dinner"]),
    ("room style=shop", &["shop", "store", "sell", "sold", "customers", "market"]),
    ("room style=cafe", &["restaurant", "cafe", "diner", "bar", "pub", "coffeehouse", "waiter"]),
    ("room style=class", &["classroom", "school", "class", "lesson", "exam", "homework"]),
    ("room style=thermae", &["thermae", "bathhouse"]),
    ("room style=hotel", &["hotel", "lobby", "elevator", "motel", "inn", "receptionist"]),
    ("room style=bath", &["bath", "bathroom", "toilet", "shower"]),
    ("room style=living", &["house", "home", "sofa", "television", "tv"]),
    ("room style=office", &["office", "government", "president", "boss", "company", "meeting", "law", "court"]),
    ("farm", &["farm", "farmer", "farmers", "field", "wheat", "crops", "village"]),
    ("reef", &["reef", "underwater", "aquarium", "seabed", "coral", "submarine"]),
    ("shore", &["lighthouse", "coast", "shore", "seaside", "cliff", "cliffs", "harbor"]),
    ("marsh", &["swamp", "marsh", "bog", "pond", "wetland", "leech", "leeches"]),
    ("sea", &["sea", "ocean", "water", "navy", "island"]),
    ("deck", &["ship", "deck", "pirate", "pirates", "sailor", "sailors", "boat"]),
    ("sky", &["sky", "plane", "airplane", "fly", "flying", "balloon", "air"]),
    ("cave", &["cave", "mine", "miners"]),
    ("sewer", &["sewer", "sewers", "tunnel", "underground"]),
    ("park", &["park", "forest", "tree", "trees", "garden", "woods"]),
    ("outback", &["desert", "war", "battle", "army", "soldiers", "australia"]),
    ("road", &["road", "car", "cars", "truck", "race", "drive", "railway", "mountain", "mountains", "hill", "hills", "camp", "valley"]),
    ("stadium", &["stadium", "olympics", "game", "sport", "crowd"]),
    ("city", &["city", "town", "street", "streets", "london", "paris", "york"]),
    ("tech", &["computer", "internet", "screen", "battery", "chip", "phone", "electric", "electricity"]),
    ("dark", &["space", "dark", "secret", "night"]),
    ("desk", &["letter", "report", "book", "document", "map", "plan"]),
];

const PEOPLE: &[(&str, &[&str])] = &[
    ("you", &["you", "man", "person", "guy", "people", "everyone", "friend"]),
    ("scientist", &["professor", "researcher", "chemist", "physicist", "scientists"]),
    ("engineer", &["inventor", "designer", "architect", "engineers"]),
    ("clerk", &["boss", "manager", "banker", "businessman", "lawyer"]),
    ("minister", &["politician", "government", "mayor", "senator"]),
    ("housewife", &["woman", "wife", "mother", "lady", "mom"]),
    ("agent", &["cia", "detective"]),
    ("police", &["cop", "policeman", "officer"]),
    ("soldier", &["soldiers", "army", "troops"]),
    ("farmer", &["farmers", "peasant"]),
    ("worker", &["workers", "builder", "miner"]),
    ("king", &["emperor", "prince"]),
    ("doctor", &["doctors", "nurse", "surgeon", "dentist"]),
    ("customer", &["buyer", "customers", "tourist"]),
    ("captain", &["pirate", "sailor"]),
    ("spy", &["thief", "robber", "burglar", "criminal", "stranger", "forger"]),
    ("striker", &["footballer", "forward", "player", "winger"]),
    ("keeper", &["goalkeeper", "goalie"]),
    ("composer", &["singer", "songwriter", "musician", "pianist"]),
    ("coder", &["programmer", "developer"]),
    ("official", &["referee", "umpire"]),
];

/// Words that call for a thing whose name is not the word itself.
const THINGS: &[(&str, &[&str])] = &[
    ("icon:money-bag", &["money", "rich", "fortune", "profit", "price"]),
    ("icon:coin", &["coin", "cent", "cents", "penny", "pennies"]),
    ("icon:light-bulb", &["idea", "invented", "invention", "clever"]),
    ("icon:mobile-phone", &["phone", "phones", "smartphone"]),
    ("icon:television", &["tv", "screen"]),
    ("icon:wilted-flower", &["dead", "death", "died"]),
    ("icon:skull", &["deadly", "killed"]),
    ("icon:hourglass-not-done", &["waited", "slowly", "hours", "weeks", "decades"]),
    ("icon:honey-pot", &["syrup", "honey", "molasses", "sugar", "sweet"]),
    ("icon:oil-drum", &["tank", "oil", "barrels"]),
    ("icon:camera", &["photo", "photos", "photograph", "photographs", "picture", "pictures", "camera", "cameras"]),
    ("icon:police-car-light", &["emergency", "arrested", "police"]),
    ("icon:classical-building", &["museum", "government", "bank"]),
    ("icon:house", &["houses", "home", "homes"]),
    ("icon:ambulance", &["hospital", "injured"]),
    ("icon:warning", &["danger", "dangerous", "warning"]),
    ("icon:crown", &["throne", "royal"]),
    ("icon:brain", &["brain", "smart"]),
    ("icon:pill", &["medicine", "drug", "drugs"]),
    ("icon:hamburger", &["burger", "burgers"]),
    ("icon:hot-beverage", &["coffee", "tea"]),
    ("icon:package", &["box", "package", "parcel"]),
    ("icon:factory", &["factories"]),
    ("icon:airplane", &["plane", "planes", "flight"]),
    ("icon:automobile", &["car", "cars"]),
    ("icon:ship", &["ship", "ships"]),
    ("icon:flying-saucer", &["ufo", "ufos", "saucer", "spaceship", "spaceships", "starship"]),
    ("icon:locomotive", &["train", "trains", "railway"]),
    ("icon:envelope", &["letter", "mail"]),
    ("icon:globe-showing-americas", &["world", "earth", "planet"]),
    ("icon:magnifying-glass-tilted-left", &["secret", "discovered", "searched"]),
    ("icon:shopping-cart", &["supermarket", "shopping"]),
    ("icon:battery", &["battery", "batteries"]),
    ("icon:high-voltage", &["electricity", "electric", "power"]),
    ("icon:snowflake", &["frozen", "ice", "snow"]),
    ("icon:chart-increasing", &["increase", "increased", "popular"]),
    ("gun", &["gun", "guns"]),
    ("cannon", &["cannon", "cannons"]),
];

/// face, pose, sound
pub(crate) const MOODS: &[(&[&str], &str, &str, &str)] = &[
    (&["dance", "danced", "dancing", "dancers"], "crazy", "cheer hop", ""),
    (&["exhausted", "sweat", "swollen", "starved", "starving", "hungry", "hunger", "thirst", "weak", "sore"], "tired", "slump", ""),
    (&["cried", "crying", "begged", "screamed", "screaming", "help"], "shock", "panic", ""),
    (&["fear", "feared", "worried", "nervous", "warned"], "worried", "think", ""),
    (&["died", "dead", "killed", "buried", "funeral"], "sad", "bow", ""),
    (&["prayed", "pray", "praying", "apologized", "sorry"], "sad", "bow", ""),
    (&["slept", "asleep", "nap", "bored"], "sleep", "slump", ""),
    (&["wrote", "write", "writing", "signed", "measured", "counted"], "neutral", "write", ""),
    (&["drank", "drink", "drinking"], "happy", "drink", ""),
    (&["walked", "marched", "left"], "neutral", "walk", ""),
    (&["surprised", "suddenly", "shocked", "strange", "weird"], "shock", "shrug", ""),
    (&["scared", "afraid", "panic", "terrified", "horror", "attack", "attacked", "escape", "run", "ran"], "shock", "panic", ""),
    (&["angry", "furious", "hate", "hated", "fight", "yelled", "shouted"], "yell", "point", ""),
    (&["win", "won", "success", "successful", "worked", "celebrated", "perfect"], "happy", "cheer", "tada"),
    (&["lost", "failed", "fail", "disaster", "worse", "worst", "broke", "bankrupt"], "sad", "slump", "fail"),
    (&["love", "loved", "happy", "delicious", "beautiful"], "happy", "hips", ""),
    (&["think", "thought", "wondered", "believed", "guess", "plan", "planned", "decided"], "sus", "think", ""),
    (&["why", "how", "what", "nobody", "maybe"], "worried", "shrug", ""),
    (&["sick", "disgusting", "poison", "rotten", "smell", "smelled", "dirty"], "sick", "slump", "plop"),
    (&["pay", "paid", "sold", "buy", "bought", "dollars", "bounty"], "grin", "give", "cash"),
    (&["tired", "boring", "waited", "slow"], "tired", "slump", ""),
    (&["stupid", "mistake", "wrong", "problem", "oops"], "tired", "facepalm", "fail"),
    (&["law", "banned", "ban", "rule", "approved", "official"], "smug", "stamp", "stamp"),
    (&["exploded", "explosion", "bomb", "bombs", "boom", "burned", "fire"], "shock", "panic", "boom"),
];

/// Nobody should smile at these.
pub(crate) const GRIM: &[&str] = &["blood", "bleeding", "died", "dead", "death", "deaths", "killed", "victims", "victim", "hunger", "thirst", "exhausted", "collapsed", "plague", "disease", "pain", "suffered", "suffering", "wounded", "injured", "swollen", "crying", "cried", "punishment", "fear", "drowned", "trapped", "destroyed", "prison", "starved", "disaster", "sick", "poison"];

const STORM: &[&str] = &["storm", "hurricane", "gale", "shipwreck"];
/// These people are not on the shore but in a boat.
const ROWS: &[&str] = &["rowed", "rowing", "rowboat", "canoe", "raft", "oars", "paddled", "boat", "boats", "dinghy", "lifeboat"];

/// Somebody is in the water and somebody else can help.
const SAVES: &[&str] = &["help", "helped", "save", "saved", "saves", "rescue", "rescued", "rescues", "pulled", "pulls", "drowning", "overboard"];

/// Words of the table above whose picture says little; a real thing in the
/// same sentence is better.
const VAGUE: &[&str] = &["victims", "injured", "idea", "secret", "discovered", "searched", "world", "government", "smart", "clever", "popular", "grew", "increase", "danger", "dangerous", "warning", "price", "million", "rich", "home", "homes", "hours", "weeks", "decades", "slowly", "power", "screen", "royal", "dead", "death", "died", "killed", "deadly"];

/// Other names of the animals that can stand on the stage.
const SAME: &[(&str, &[&str])] = &[
    ("pigeon", &["bird", "birds", "dove", "feather"]),
    ("emu", &["bird", "birds", "ostrich", "feather"]),
    ("rat", &["mouse", "mice"]),
    ("dog", &["puppy", "wolf"]),
    ("cat", &["kitten", "cat-face"]),
];

/// Icon names that are also everyday words; showing them would only confuse.
const SKIP: &[&str] = &[
    "fly", "flies", "can", "fan", "bat", "seal", "duck", "swan", "ram", "ox", "bow", "crane", "saw", "bowl", "nut", "date", "map", "mask", "mark", "ice", "land", "head", "face", "hand", "hands", "eyes",
    "a", "i", "on", "up", "top", "back", "end", "soon", "free", "new", "ok", "cool", "sos", "id", "vs", "plus", "minus", "man", "woman", "person", "boy", "girl", "people", "old", "red", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eye", "hole", "link", "key", "leg", "foot", "ear", "nose", "mouth", "men", "comet", "japan", "loop", "divide", "multiply", "dash", "seat", "sun", "star", "name", "file", "pause", "play", "stop", "record", "nerd", "ring", "drop", "dizzy", "collision",
    "rose", "bear", "watch", "ring", "palm", "tie", "match", "spring", "rock", "jet", "wood", "hammer", "bell", "door", "label", "ladder", "nail", "pick", "party", "salt", "shell", "sign", "speaker", "stadium", "ticket", "toilet", "trunk", "volcano", "wheel", "window", "fog", "wave", "cook", "judge", "pilot", "student", "teacher", "singer", "artist", "baby", "angel", "genie", "elf", "fairy", "ninja", "hut", "house", "castle", "factory", "office", "bank", "hotel", "school", "church", "mosque", "bed", "chair", "mirror", "razor", "basket", "socks", "scarf", "coat", "dress", "jeans", "ribbon", "balloon", "bubbles", "herb", "seedling", "cloud", "rainbow", "tornado", "droplet", "fire", "sparkles", "coin", "receipt", "pen", "crayon", "folder", "calendar", "paperclip", "locked", "unlocked", "axe", "bomb", "shield", "chains", "hook", "toolbox", "magnet",
];

const COLD: &[&str] = &["snow", "snowy", "snowstorm", "blizzard", "blizzards", "ice", "icy", "frozen", "freezing", "arctic", "antarctic", "antarctica", "polar", "winter", "sled", "sleds", "sledge", "alaska", "siberia"];

/// Words that shake the picture: (words, cues). `A` stands for the actor.
const EFFECTS: &[(&[&str], &str)] = &[
    (&["exploded", "explosion", "burst", "blew", "bomb", "bombs"], "{+bang c text=\"BOOM\"} {cam shake} {!boom gain=0.7}"),
    (&["crashed", "collapsed", "crash", "smashed", "destroyed", "fell"], "{cam shake} {!crash gain=0.7}"),
    (&["fire", "burned", "burning", "flames"], "{+fire r w=360} {!fire gain=0.6}"),
    (&["wave", "flood", "flooded", "water", "rain", "poured"], "{+icon:water-wave#w c.low s=1.8 in=left} {!splash gain=0.6}"),
    (&["fast", "faster", "speed", "quickly", "raced", "flew"], "{!whoosh gain=0.6} {+speed on=A}"),
    (&["smell", "smelled", "stink", "stank", "rotten"], "{+stink on=A}"),
    (&["love", "loved"], "{+hearts on=A}"),
    (&["hot", "heat", "warm", "temperature"], "{+icon:thermometer#h r.mid s=1.5} {!pop gain=0.6}"),
    (&["crowd", "everyone", "thousands", "citizens", "customers", "fans"], "{+crowd#cr r of=person mixed n=6 w=420} {!crowd gain=0.4}"),
    (&["won", "victory", "celebrated", "party"], "{+confetti c}"),
];

/// What a helper proposes for one sentence. Every field may be empty or wrong;
/// only what exists is used, and the rules decide the rest.
#[derive(Default, Clone, Debug)]
pub struct Hint {
    pub who: String,
    pub face: String,
    pub pose: String,
    /// One thing to show, or "none".
    pub thing: String,
    /// How the voice says it, one of acting::MOODS, and the word it stresses.
    pub mood: String,
    pub word: String,
}

type Part<'a> = (Option<(&'a str, &'a str)>, &'a str);

/// The scenes of an outline: (place, who), text.
fn parts(outline: &str) -> Vec<Part<'_>> {
    let body = outline.split_once("\n---").map_or(outline, |x| x.1);
    let scenes = body.split("\n\n").map(str::trim).filter(|s| !s.is_empty() && !s.starts_with("---"));
    scenes
        .map(|sc| match sc.strip_prefix('[').and_then(|r| r.split_once(']')) {
            Some((place, rest)) => {
                let (who, text) = rest.split_once('\n').unwrap_or(("", rest));
                (Some((place, who.trim())), text.trim())
            }
            None => (None, sc),
        })
        .collect()
}

/// Every sentence with the people of its scene, in the order of the hints.
pub fn sentences(outline: &str) -> Vec<(String, String)> {
    parts(outline).into_iter().flat_map(|(tag, text)| split_sentences(text).into_iter().map(move |s| (tag.map_or("", |t| t.1).to_string(), s))).collect()
}

pub(crate) fn bare(w: &str) -> String {
    w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// "1932" and "(1932)" are years; "11:20", "1,200" and "$1500" are not.
fn year_of(w: &str) -> Option<u32> {
    let w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '$');
    if w.len() == 4 { w.parse().ok().filter(|y| (1000..2100).contains(y)) } else { None }
}

/// The first year that a text names.
pub fn year_in(text: &str) -> Option<u32> {
    text.split_whitespace().find_map(year_of)
}

/// Is this animal, "dog" or "icon:goat", one that the text speaks about?
pub fn speaks_of(text: &str, kind: &str) -> bool {
    let beast = is_beast(kind);
    let kind = kind.strip_prefix("icon:").unwrap_or(kind);
    beast && text.split_whitespace().map(bare).any(|w| w == kind || w.strip_suffix('s') == Some(kind) || wild(&w) == Some(kind))
}

fn find<'t>(table: &'t [(&'t str, &'t [&'t str])], w: &str) -> Option<&'t str> {
    table.iter().find(|(_, k)| k.contains(&w)).map(|x| x.0)
}

fn thing(w: &str, v: &Words) -> Option<String> {
    if w.len() < 3 || SKIP.contains(&w) {
        return None;
    }
    if let Some(t) = find(THINGS, w).filter(|t| v.actors.contains(*t)) {
        return Some(t.into());
    }
    let one = w.strip_suffix("ies").map(|s| format!("{s}y")).or_else(|| w.strip_suffix('s').map(str::to_string)).unwrap_or_else(|| w.into());
    for n in [w.to_string(), one] {
        if SKIP.contains(&n.as_str()) || v.cast.contains(&n) {
            continue;
        }
        for k in [n.clone(), format!("icon:{n}")] {
            // drawings with a job of their own (cards, effects, diagrams) are not things
            let known = v.actors.contains(&k) && !crate::stage::NOT_THINGS.contains(&k.as_str());
            if known {
                return Some(k);
            }
        }
    }
    None
}

/// Whether a word of the text means this actor.
fn means(actor: &str, w: &str) -> bool {
    let kind = actor.split(' ').next().unwrap_or("");
    if let Some(k) = kind.strip_prefix("icon:") {
        return wild(w) == Some(k);
    }
    let one = w.strip_suffix('s').unwrap_or(w);
    kind == w || kind == one || find(PEOPLE, w).is_some_and(|p| p == kind || (p == "you" && kind == "person"))
}

/// Who acts: the one the sentence names, or after "she" and "they" the same
/// one as before, or else the other one.
fn doer(words: &[String], who: &[String], last: Option<usize>) -> usize {
    if let Some(i) = words.iter().find_map(|w| who.iter().position(|a| means(a, w))) {
        return i;
    }
    let first = words.first().map_or("", String::as_str);
    match last {
        Some(l) if ["he", "she", "they", "it", "his", "her", "their", "this", "and"].contains(&first) => l,
        Some(l) => (l + 1) % who.len(),
        None => 0,
    }
}

/// In a story about pigeons a "bird" is a pigeon.
fn native(t: String, zoo: &[&str]) -> String {
    let name = t.trim_start_matches("icon:");
    match SAME.iter().find(|(k, n)| zoo.contains(k) && n.contains(&name)) {
        Some((k, _)) => k.to_string(),
        None => t,
    }
}

/// Whether the thing already stands there as an actor.
fn twin(t: &str, who: &[String]) -> bool {
    who.iter().any(|a| {
        let kind = a.split(' ').next().unwrap_or("");
        t == kind || SAME.iter().any(|(k, n)| *k == kind && n.contains(&t.trim_start_matches("icon:")))
    })
}

/// The thing a hint asks for, and the word at which it appears.
fn hinted(name: &str, words: &[&str], v: &Words) -> Option<(usize, String)> {
    let name = name.trim().to_lowercase().replace([' ', '_'], "-");
    let one = name.strip_suffix('s').unwrap_or(&name);
    let known = |k: &str| v.actors.contains(k) && !NOT_THINGS.contains(&k);
    let t = [name.clone(), format!("icon:{name}"), one.to_string(), format!("icon:{one}")].into_iter().find(|k| known(k)).or_else(|| thing(&bare(name.rsplit('-').next()?), v))?;
    // when its word is spoken, or else a little after the start
    let stem: String = name.rsplit('-').next()?.chars().take(4).collect();
    let at = words.iter().position(|w| bare(w).starts_with(&stem)).unwrap_or((words.len() / 3).min(3));
    Some((at, t))
}

/// The word of a sentence that is best shown as a thing, and the thing.
pub(crate) fn best_thing(words: &[&str], who: &[String], shown: &BTreeSet<String>, zoo: &[&str], v: &Words) -> Option<(usize, String)> {
    let mut best: Option<(u32, usize, String)> = None;
    // In A Title Every Word Is Big: that says nothing about names
    let title = !words.iter().any(|w| w.len() > 3 && w.starts_with(char::is_lowercase));
    for (i, w) in words.iter().enumerate() {
        let b = bare(w);
        let cup = b == "world" && words.get(i + 1).is_some_and(|w| bare(w) == "cup") && v.actors.contains("icon:trophy");
        let found = if cup { Some("icon:trophy".to_string()) } else { thing(&b, v).map(|t| native(t, zoo)) };
        let Some(t) = found else { continue };
        // the second name of a person is no thing: "Annie Jump Cannon"
        let name = |w: &str| w.starts_with(char::is_uppercase) && w.len() > 1;
        if !title && i > 0 && name(w) && name(words[i - 1]) && !words[i - 1].ends_with(['.', '!', '?', ',']) && !t.starts_with("icon:") {
            continue;
        }
        if twin(&t, who) || shown.contains(&t) {
            continue;
        }
        let score = if VAGUE.contains(&b.as_str()) { 1 } else if t.starts_with("icon:") { 2 } else { 3 };
        if best.as_ref().is_none_or(|x| score > x.0) {
            best = Some((score, i, t));
        }
    }
    best.map(|x| (x.1, x.2))
}

/// The same thing as it looked in the time of our great-grandparents.
fn of_old(t: String, year: Option<u32>, v: &Words) -> String {
    let since = |y: u32| year.is_some_and(|x| x >= y);
    let new = match t.as_str() {
        // steam ships and buses are older than one thinks
        "icon:bus" if since(1915) => return t,
        "icon:ship" | "icon:passenger-ship" if since(1880) => return t,
        "icon:mobile-phone" | "phone" => "icon:telephone",
        "icon:oil-drum" => "barrel",
        "icon:camera-with-flash" => "icon:camera",
        "icon:e-mail" => "icon:envelope",
        "icon:automobile" | "icon:sport-utility-vehicle" | "icon:bus" | "icon:taxi" | "icon:police-car" | "icon:ambulance" | "icon:delivery-truck" => "oldcar",
        "icon:ship" | "icon:passenger-ship" => "manowar",
        "icon:airplane" => "icon:small-airplane",
        "icon:train" | "icon:high-speed-train" | "icon:bullet-train" | "icon:metro" | "icon:light-rail" => "icon:locomotive",
        "icon:police-car-light" => "icon:chains",
        "icon:desktop-computer" | "icon:laptop" => "computer",
        "icon:credit-card" => "icon:coin",
        _ => return t,
    };
    if v.actors.contains(new) { new.into() } else { t }
}

pub(crate) const NOT_THINGS: &[&str] = &[
    "text", "year", "label", "sign", "bubble", "count", "meter", "bar", "clock", "list", "chart", "newspaper", "note", "folder", "scoreboard", "tag", "person", "crowd", "dust", "smoke", "fire", "confetti", "money", "bang", "stars", "flies", "stink", "speed", "hearts", "sparks", "arrow", "ring", "cross", "check", "question", "steam", "notes", "dim", "point", "quiz", "battery", "seats", "chargecurve", "phonebat", "rgbmix", "subpixel", "lcd", "cones", "tvzoom", "block", "table", "column", "window", "truck", "oldcar", "taxi", "gun", "cannon", "phone", "tv",
];
pub(crate) const ANIMALS: &[&str] = &["emu", "rat", "cat", "bat", "pigeon", "dog"];
/// Animals without a drawn character: their picture plays the part. Small, middle, big.
const SMALL: &[&str] = &["mouse", "frog", "fish", "crab", "lobster", "squid", "snail", "butterfly", "ant", "spider", "honeybee", "shrimp", "oyster", "cricket", "beetle", "mosquito", "scorpion", "bird", "hedgehog", "baby-chick", "lizard", "snake", "jellyfish", "worm", "chipmunk", "hamster", "blackbird"];
const MIDDLE: &[&str] = &["octopus", "seal", "monkey", "pig", "goose", "duck", "parrot", "penguin", "goat", "ewe", "turtle", "owl", "eagle", "fox", "wolf", "rabbit", "chicken", "rooster", "otter", "beaver", "sloth", "kangaroo", "koala", "swan", "flamingo", "peacock", "turkey", "boar", "panda", "orangutan", "leopard", "dodo", "badger", "skunk", "raccoon", "dove", "donkey", "deer", "poodle", "ram"];
const BIG: &[&str] = &["horse", "elephant", "bear", "lion", "cow", "whale", "shark", "camel", "dolphin", "tiger", "zebra", "llama", "crocodile", "bison", "ox", "water-buffalo", "gorilla", "giraffe", "hippopotamus", "rhinoceros", "mammoth", "moose", "polar-bear", "t-rex", "sauropod"];

/// Their pictures show only the head: as big as a body it would be a giant.
const HEADS: &[&str] = &["bear", "polar-bear", "lion", "fox", "wolf", "panda", "koala", "frog", "raccoon", "moose", "boar", "chicken", "hamster"];

/// Animals that nobody has drawn yet, and who looks most like them.
const RELATIVES: &[(&str, &[&str])] = &[
    ("beaver", &["capybara", "marmot", "groundhog", "woodchuck", "nutria"]),
    ("chipmunk", &["squirrel"]),
    ("hamster", &["gerbil", "chinchilla"]),
    ("blackbird", &["crow", "raven", "rook", "magpie", "jackdaw", "starling"]),
    ("bird", &["sparrow", "canary", "canaries", "finch", "robin", "swallow", "nightingale", "hummingbird", "wren"]),
    ("eagle", &["vulture", "condor", "buzzard"]),
    ("swan", &["stork", "heron", "crane", "pelican"]),
    ("dove", &["seagull", "gull", "albatross"]),
    ("penguin", &["puffin"]),
    ("chicken", &["quail", "partridge"]),
    ("turkey", &["pheasant"]),
    ("seal", &["walrus", "walruses", "manatee"]),
    ("whale", &["orca", "narwhal"]),
    ("rabbit", &["hare", "bunny", "bunnies"]),
    ("frog", &["toad"]),
    ("turtle", &["tortoise", "terrapin"]),
    ("leopard", &["cheetah", "jaguar", "panther", "puma", "cougar", "lynx", "lynxes", "ocelot"]),
    ("lion", &["lioness", "lionesses"]),
    ("wolf", &["hyena", "coyote", "dingo", "dingoes"]),
    ("fox", &["jackal"]),
    ("otter", &["ferret", "weasel", "stoat", "mink", "marten", "mongoose", "meerkat"]),
    ("badger", &["wombat", "wolverine"]),
    ("raccoon", &["lemur"]),
    ("deer", &["reindeer", "elk", "stag", "antelope", "gazelle"]),
    ("bison", &["yak"]),
    ("llama", &["alpaca"]),
    ("camel", &["dromedary", "dromedaries"]),
    ("hedgehog", &["porcupine"]),
    ("boar", &["warthog", "tapir"]),
    ("fish", &["salmon", "trout", "herring", "cod", "eel", "piranha", "tuna", "goldfish", "carp", "sardine"]),
    ("butterfly", &["moth"]),
    ("honeybee", &["wasp", "hornet", "bumblebee"]),
    ("cricket", &["locust", "grasshopper"]),
    ("beetle", &["cockroach", "cockroaches", "termite", "flea", "louse", "lice"]),
    ("worm", &["maggot", "caterpillar", "centipede", "leech", "leeches"]),
    ("lizard", &["gecko", "iguana", "chameleon", "salamander", "newt", "axolotl"]),
    ("emu", &["ostrich", "ostriches", "rhea", "cassowary", "cassowaries"]),
    ("rat", &["rodent"]),
    ("cat", &["kitten", "tomcat"]),
    ("dog", &["puppy", "puppies", "hound", "greyhound", "terrier", "spaniel", "bulldog", "beagle", "collie", "sheepdog", "labrador", "retriever", "husky", "huskies", "mastiff", "rottweiler", "dachshund"]),
];
/// Animals that look like nothing in the studio: their footprints stand for them, and the check says so.
const STRANGE: &[&str] = &["armadillo", "anteater", "aardvark", "platypus", "platypuses", "pangolin", "starfish", "urchin", "opossum", "possum", "echidna", "okapi", "mole"];

/// How a dog looks when the story says what kind it is.
fn breed(words: &[String]) -> Option<&'static str> {
    let has = |w: &str| words.iter().any(|x| x == w || x.strip_suffix('s') == Some(w));
    let looks = [
        ("bernard", "dog s=1.45 top=b8693a trim=ffffff"),
        ("mastiff", "dog s=1.4 top=c9a06a trim=5a4538"),
        ("husky", "dog s=1.2 top=6d7683 trim=ffffff"),
        ("huskies", "dog s=1.2 top=6d7683 trim=ffffff"),
        ("collie", "dog s=1.15 top=b5652f trim=ffffff"),
        ("sheepdog", "dog s=1.15 top=3d3a44 trim=ffffff"),
        ("labrador", "dog s=1.2 top=e3c07a trim=f3dfae"),
        ("retriever", "dog s=1.2 top=d9a14f trim=f0cf94"),
        ("bulldog", "dog s=0.95 top=d8b48c trim=ffffff"),
        ("terrier", "dog s=0.85 top=efe6d8 trim=a8764a"),
        ("dachshund", "dog s=0.75 top=7a4a2c trim=b57b45"),
        ("greyhound", "dog s=1.15 top=8f8b93 trim=c9c4c9"),
    ];
    looks.iter().find(|x| has(x.0)).map(|x| x.1)
}

/// "sheep" -> "ewe", "wolves" -> "wolf": the picture of an animal.
fn wild(w: &str) -> Option<&'static str> {
    let w = w.to_lowercase();
    let single = w.strip_suffix('s').unwrap_or(&w);
    // without a drawing of its own, a close relative plays the part
    if let Some((k, _)) = RELATIVES.iter().find(|(k, n)| !ANIMALS.contains(k) && (n.contains(&w.as_str()) || n.contains(&single))) {
        return Some(*k);
    }
    let one = match w.as_str() {
        "sheep" | "lamb" => "ewe",
        "pony" | "ponies" | "mule" | "mules" | "stallion" | "mare" => if w.starts_with('m') && w.len() < 6 && w != "mare" { "donkey" } else { "horse" },
        "bee" | "bees" => "honeybee",
        "bull" | "bulls" => "ox",
        "hen" | "hens" => "chicken",
        "falcon" | "falcons" | "hawk" | "hawks" => "eagle",
        "alligator" => "crocodile",
        "ape" | "apes" | "baboon" | "baboons" | "chimp" | "chimpanzee" | "chimpanzees" => "monkey",
        "hippo" | "hippos" => "hippopotamus",
        "rhino" | "rhinos" => "rhinoceros",
        "buffalo" => "water-buffalo",
        "octopuses" => "octopus",
        "wolves" => "wolf",
        "mice" => "mouse",
        "geese" => "goose",
        "butterflies" => "butterfly",
        "donkeys" => "donkey",
        x => x.strip_suffix('s').filter(|o| [SMALL, MIDDLE, BIG].iter().any(|l| l.contains(o))).unwrap_or(x),
    };
    [SMALL, MIDDLE, BIG].iter().flat_map(|l| l.iter()).find(|x| **x == one).copied()
}

pub fn is_beast(kind: &str) -> bool {
    ANIMALS.contains(&kind) || kind.strip_prefix("icon:").is_some_and(|k| wild(k) == Some(k))
}

/// "Paul the Octopus", "a dog named Pickles": the name and what it is.
fn named_animals(text: &str) -> Vec<(String, String)> {
    let animal = |w: &str| ANIMALS.iter().find(|a| **a == w).copied().or_else(|| wild(w)).map(str::to_string);
    let raw: Vec<&str> = text.split_whitespace().collect();
    let low: Vec<String> = raw.iter().map(|w| bare(w)).collect();
    let name = |i: usize| raw.get(i).is_some_and(|w| w.trim_start_matches(['"', '*']).starts_with(char::is_uppercase)) && animal(&low[i]).is_none();
    let mut out: Vec<(String, String)> = vec![];
    for i in 1..low.len().saturating_sub(1) {
        let found = match low[i].as_str() {
            "the" if name(i - 1) => animal(&low[i + 1]).map(|a| (i - 1, a)),
            "named" | "called" if name(i + 1) => animal(&low[i - 1]).map(|a| (i + 1, a)),
            _ => None,
        };
        if let Some((n, a)) = found.filter(|f| low[f.0].len() > 2 && !["when", "then", "and", "but", "why", "how", "was", "did", "are"].contains(&low[f.0].as_str())) {
            out.push((low[n].clone(), a));
        }
    }
    out
}

pub(crate) fn place(name: &str, text: &str, year: Option<u32>, n: usize, v: &Words) -> String {
    let era = match year {
        Some(y) if y < 600 => "roman",
        Some(y) if y < 1700 => "medieval",
        Some(y) if y < 1900 => "victorian",
        Some(y) if y < 1950 => "1900",
        _ => "modern",
    };
    let full = |p: &str| if p == "city" { format!("city era={era}") } else { p.to_string() };
    if let Some(s) = crate::sky::scene(name.trim()) {
        return s;
    }
    let name = name.trim().to_lowercase();
    if !name.is_empty() {
        let first = name.split_whitespace().next().unwrap_or("");
        if v.backgrounds.contains(first) {
            return full(&name);
        }
        // "[kitchen night=1]"
        if ["bedroom", "kitchen", "living", "bath", "office", "shop", "lab", "palace", "cafe", "class", "thermae", "hotel"].contains(&first) {
            return format!("room style={name}");
        }
        if let Some(p) = name.split_whitespace().find_map(|w| find(PLACES, &bare(w))) {
            return full(p);
        }
    }
    // the place whose words are used most
    let words: Vec<String> = text.split_whitespace().map(bare).collect();
    let best = PLACES.iter().map(|(p, k)| (words.iter().filter(|w| k.contains(&w.as_str())).count(), *p)).max_by_key(|x| x.0);
    match best {
        Some((c, p)) if c > 0 => full(p),
        _ => ["paper", "rays color=teal", "dots", "city", "rays color=gold"].get(n % 5).map(|p| full(p)).unwrap_or_default(),
    }
}

pub(crate) fn person(name: &str, v: &Words) -> Option<String> {
    // from [again]: exactly this one
    if let Some(exact) = name.trim().strip_prefix('=') {
        return Some(exact.into());
    }
    let w: Vec<String> = name.split_whitespace().map(bare).collect();
    let last = w.last()?.clone();
    let title = w.iter().any(|x| ["mr", "mrs", "ms", "dr", "sir", "lord", "lady", "general", "captain"].contains(&x.as_str()));
    if let Some(dog) = breed(&w) {
        return Some(dog.into());
    }
    for (i, c) in w.iter().rev().enumerate() {
        if v.cast.contains(c) || ANIMALS.contains(&c.as_str()) {
            return Some(c.clone());
        }
        if let Some(a) = wild(c).map(|a| format!("icon:{a}")).filter(|a| i == 0 && !title && v.actors.contains(a)) {
            return Some(a);
        }
        let one = c.strip_suffix('s').unwrap_or(c);
        if let Some((k, _)) = RELATIVES.iter().find(|(k, n)| ANIMALS.contains(k) && !title && (n.contains(&c.as_str()) || n.contains(&one))) {
            return Some(k.to_string());
        }
        if i == 0 && !title && (STRANGE.contains(&c.as_str()) || STRANGE.contains(&one)) && v.actors.contains("icon:paw-prints") {
            return Some(format!("icon:paw-prints s=1.6 missing={one}"));
        }
        if let Some(p) = find(PEOPLE, c).filter(|p| v.cast.contains(*p)) {
            return Some(p.into());
        }
    }
    let one = last.strip_suffix('s').unwrap_or(&last);
    if v.cast.contains(one) || ANIMALS.contains(&one) {
        return Some(one.into());
    }
    // somebody nobody knows: the same word is the same person in every scene, another word is not
    let h = last.bytes().fold(7usize, |h, b| (h * 31 + b as usize) % 100_003);
    let (wear, top) = [("suit", "brown"), ("plain", "teal"), ("vest", "gold"), ("stripes", "purple"), ("hoodie", "red"), ("dress", "green"), ("plain", "orange"), ("suit", "blue"), ("dress", "pink")][h % 9];
    let hair = ["black", "brown", "ginger", "gray"][h / 9 % 4];
    let style = if wear == "dress" { ["long", "bun", "wavy"] } else { ["short", "side", "curly"] }[h / 36 % 3];
    Some(format!("person wear={wear} top={top} skin={} hair={hair} style={style}", h / 108 % 5))
}

/// In a story of ancient Rome nobody wears a suit, and nobody has a bathtub.
fn roman_dress(who: &str, v: &Words) -> String {
    let (name, rest) = who.split_once(' ').map_or((who, ""), |x| x);
    let new = match name {
        "you" => "romanyou",
        "king" => "emperor",
        "minister" | "president" | "judge" | "boss" => "senator",
        "soldier" | "soldier2" | "police" | "general" | "major" | "agent" => "legion",
        "housewife" | "customer" | "queen" | "mother" | "teacher" | "composer" | "farmer2" => "matrona",
        "scientist" | "doctor" | "clerk" | "engineer" | "salesman" | "official" => "tutor",
        "worker" | "farmer" | "coder" | "spy" | "gamer" => "baker",
        x => x,
    };
    if v.cast.contains(new) { format!("{new} {rest}").trim_end().to_string() } else { who.to_string() }
}
fn roman_place(bg: String) -> String {
    let name = bg.strip_prefix("room style=").map_or("", |r| r.split(' ').next().unwrap_or(""));
    match name {
        "bath" => bg.replacen("=bath", "=thermae", 1).replace(" furnished=1", ""),
        "office" | "living" => bg.replacen(name, "palace", 1).replace(" furnished=1", ""),
        "shop" | "class" | "cafe" | "lab" | "hotel" => "city era=roman".into(),
        _ => bg,
    }
}

/// "*YOU HAVE NO TIME* to bathe." -> the shown words are part of the sentence, so
/// they must be spoken too.
pub fn whole_sentences(body: &str) -> String {
    let named: BTreeSet<&str> = body.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| w.chars().next().is_some_and(char::is_uppercase) && w.chars().skip(1).any(char::is_lowercase)).collect();
    let mut out: Vec<String> = vec![];
    for line in body.lines() {
        let parts: Vec<&str> = line.split('*').collect();
        if parts.len() < 3 || parts.len() % 2 == 0 {
            out.push(line.to_string());
            continue;
        }
        let mut l = parts[0].to_string();
        for i in (1..parts.len()).step_by(2) {
            let (shown, after) = (parts[i], parts[i + 1]);
            let begun = !l.trim().is_empty() && !l.trim_end().ends_with(['.', '!', '?', ':', '"', ']', '*']);
            // the text is tidied again after every correction: words that follow already are not said twice
            let said = shown.split_whitespace().map(bare).eq(after.split_whitespace().take(shown.split_whitespace().count()).map(bare));
            let goes_on = !said && (after.trim_start().starts_with(|c: char| c.is_lowercase()) || begun);
            l += &format!("*{shown}*");
            if goes_on {
                let mut words: Vec<String> = shown.split_whitespace().map(|w| {
                    let low = w.to_lowercase();
                    let name = low.chars().take(1).flat_map(char::to_uppercase).chain(low.chars().skip(1)).collect::<String>();
                    // a name keeps its capital, but only if the text never writes it small
                    if named.contains(name.as_str()) && !body.split_whitespace().any(|x| bare(x) == low && x.starts_with(char::is_lowercase)) { name } else { low }
                }).collect();
                if let Some(w) = words.first_mut().filter(|_| !begun) {
                    *w = w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect();
                }
                l += &format!(" {}", words.join(" "));
            }
            l += after;
        }
        out.push(l);
    }
    out.join("\n") + "\n"
}

fn spoken(x: &SceneSrc) -> bool {
    x.include.is_empty() && x.lines.iter().any(|l| !l.words.is_empty())
}

/// The words of a script, to direct them again. Places and people stay as they are:
/// they are chosen in the editor. "shared": the named characters of the packs.
pub fn again(old: &Script, shared: &BTreeMap<String, (String, Args)>) -> String {
    const LOOK: [&str; 10] = ["wear", "top", "skin", "hair", "style", "hat", "beard", "glasses", "fat", "medals"];
    let scenes: Vec<String> = old.scenes.iter().filter(|x| spoken(x)).map(|x| {
        let place = ["style", "era", "color"].iter().filter_map(|k| x.args.get(*k).map(|v| format!(" {k}={v}"))).fold(x.bg.clone(), |a, b| a + &b);
        let mut who: Vec<String> = vec![];
        for c in crate::edit::cues(x) {
            let Cue::Enter { kind, args, id } = c else { continue };
            if kind == "person" || ANIMALS.contains(&kind.as_str()) || (is_beast(kind) && ["a", "b"].contains(&id.as_str())) || old.cast.contains_key(kind) || shared.contains_key(kind) {
                let look = LOOK.iter().filter_map(|k| args.get(*k).map(|v| if v.is_empty() || v == "1" { format!(" {k}") } else { format!(" {k}={v}") })).fold(format!("={kind}"), |a, b| a + &b);
                if !who.contains(&look) {
                    who.push(look);
                }
            }
        }
        who.truncate(2);
        let words: Vec<String> = x.lines.iter().map(|l| l.caption_text()).collect();
        format!("[{place}] {}\n{}", who.join(", "), words.join("\n"))
    }).collect();
    let hand = if old.get("hand").is_empty() { String::new() } else { format!("hand: {}\n", old.get("hand")) };
    format!("title: {}\n{hand}---\n{}\n", old.get("title"), scenes.join("\n\n"))
}

/// The old lines (pauses, how a word is said) with what happens in the new ones.
fn onto(old: &[Line], new: Vec<Line>) -> Vec<Line> {
    let same = old.iter().flat_map(|l| &l.words).map(|w| &w.text).eq(new.iter().flat_map(|l| &l.words).map(|w| &w.text));
    if !same {
        return new; // the words were cut in another way
    }
    let mut at: Vec<Vec<Cue>> = vec![];
    let mut late: Vec<Cue> = vec![]; // after the last word of a line = with the next word
    for l in new {
        for mut w in l.words {
            late.append(&mut w.cues);
            at.push(std::mem::take(&mut late));
        }
        late = l.tail;
    }
    let mut at = at.into_iter();
    let mut lines = old.to_vec();
    for l in &mut lines {
        l.tail.clear();
        for w in &mut l.words {
            w.cues = at.next().unwrap_or_default();
        }
    }
    if let Some(l) = lines.last_mut() {
        l.tail = late;
    }
    lines
}

/// Puts what [again] left out back in its place: the header, scenes without words, and
/// other videos that are shown inside this one. None if the scenes do not match.
pub fn put_back(old: Script, new: Script) -> Option<Script> {
    if old.scenes.iter().filter(|x| spoken(x)).count() != new.scenes.len() {
        return None;
    }
    let mut fresh = new.scenes.into_iter();
    let scenes = old.scenes.into_iter().map(|x| match if spoken(&x) { fresh.next() } else { None } {
        // a real picture was chosen for its words
        Some(_) if x.bg == "photo" => x,
        Some(f) => SceneSrc { lines: onto(&x.lines, f.lines), setup: f.setup, ..x },
        None => x,
    }).collect();
    let mut cast = new.cast;
    cast.extend(old.cast);
    Some(Script { scenes, cast, meta: old.meta, sources: old.sources })
}

pub(crate) fn seed_of(title: &str) -> usize {
    title.bytes().fold(7usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize))
}

/// The header of a script, from the header of an outline.
pub(crate) fn header(head: &str, music: &[String]) -> String {
    let get = |k: &str| head.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(':'))).map(str::trim).unwrap_or("");
    let mut out = String::new();
    for l in head.lines().filter(|l| !l.trim().is_empty()) {
        if let Some(t) = l.strip_prefix("thumb:") {
            let t = t.trim();
            // '2.5 "WHY?|THE TRUTH"' says when; '10 PM|STILL LIGHT' does not
            let timed = t.split_once(' ').is_some_and(|x| (x.0 == "auto" || x.0.parse::<f32>().is_ok()) && x.1.trim_start().starts_with('"'));
            let _ = if timed { writeln!(out, "thumb: {t}") } else { writeln!(out, "thumb: auto \"{}\"", t.trim_matches('"').to_uppercase()) };
        } else {
            let _ = writeln!(out, "{}", l.trim_end());
        }
    }
    let seed = seed_of(get("title"));
    if get("music").is_empty() && !music.is_empty() {
        let _ = writeln!(out, "music: {}", music[seed % music.len()]);
    }
    out.push_str("---\n");
    out
}

/// "hints": one for every entry of [sentences], or none at all. "pictures": one for every
/// scene that asks for a real one, "[photo: Ida Lewis 1869]".
pub fn direct(outline: &str, v: &Words, music: &[String], hints: &[Hint], pictures: &[Option<Shown>]) -> String {
    let out = scene::act_out(outline, v, music, hints, pictures);
    // the oil of the Romans did not come in a steel barrel, and visitors from space do not swim here
    if is_roman(outline) {
        out.replace("icon:oil-drum", "icon:amphora")
    } else if v.actors.contains("icon:flying-saucer") && parts(outline).iter().any(|s| s.0.is_some_and(|t| t.1.to_lowercase().contains("alien"))) {
        ["icon:passenger-ship", "icon:ship", "manowar"].iter().fold(out, |o, s| o.replace(&format!("+{s}#"), "+icon:flying-saucer#"))
    } else {
        out
    }
}

fn is_roman(outline: &str) -> bool {
    let told = parts(outline);
    told.iter().flat_map(|s| s.1.split_whitespace()).filter(|w| ["roman", "romans", "rome", "pompeii"].contains(&bare(w).as_str())).count() > 2
}

/// "[photo: Ida Lewis 1869]"
pub(crate) fn real(place: &str) -> bool {
    place.trim_start().to_lowercase().starts_with("photo")
}

/// How close, and how quickly: what the camera does in a sentence that shows nothing else.
/// (zoom, seconds), or None when it stays where it is. "lively" is the first way there was;
/// the others are in variety.rs.
fn nearer(hand: &str, at: usize, beast: bool) -> Option<(f32, f32)> {
    Some(match (hand, beast) {
        ("calm", _) if at % 3 != 2 => ([1.18, 1.26][at % 2], 3.2),
        ("near", false) if at % 3 != 0 => ([1.75, 1.5, 1.95][at % 3], 0.02),
        ("near", true) if at % 3 != 0 => (1.4, 0.02),
        ("wide", _) if at % 2 == 1 => (1.34, 2.2),
        ("calm" | "near" | "wide", _) => return None,
        _ if at % 2 != 0 => return None,
        // a slow move, for a sentence that says something quietly
        (_, false) if at / 2 % 3 == 0 => (1.3, 2.5),
        (_, true) => (1.35, 0.02),
        _ => (1.75, 0.02),
    })
}

/// Who is in the water does not cross the arms or smile: every gesture becomes a call for help.
fn in_need(line: &str, who: &str) -> String {
    let start = format!("{who} ");
    let mut turn = line.len();
    line.split_inclusive(['{', ';', '}']).map(|part| {
        let cue = part.trim_start();
        if !cue.starts_with(&start) || !(cue.contains("face=") || cue.contains("pose=")) {
            return part.to_string();
        }
        turn += 1;
        let end = part.chars().last().filter(|c| ";}".contains(*c)).map(String::from).unwrap_or_default();
        let lead = &part[..part.len() - cue.len()];
        format!("{lead}{who} {}{end}", ["face=shock pose=panic", "face=worried pose=wave"][turn % 2])
    }).collect()
}

/// A scene that is a drawing: it moves by itself, so there are only words and
/// a few quiet sounds. Answers the number of sentences.
/// "miles": the story counts in miles, so the drawing does too.
fn drawing(out: &mut String, set: &str, text: &str, (n, all): (usize, usize), miles: bool) -> usize {
    let cut = if n + 1 == all { "iris" } else { ["slide", "whip"][n % 2] };
    // the first picture must move at once
    let early = [("fall show=lift", 2.3), ("wave", 1.3), ("kick", 0.5), ("fall", 0.5), ("double", 0.8), ("curve", 0.6), ("traffic", 4.0), ("birthday", 1.6)].iter().find(|x| set.starts_with(x.0)).map(|x| format!(" from={}", x.1)).filter(|_| n == 0).unwrap_or_default();
    let miles = if miles && (["curve", "fall", "traffic"].iter().any(|d| set.starts_with(d))) { " mph=1" } else { "" };
    let _ = writeln!(out, "\n== {set}{early}{miles}{}", if n == 0 { String::new() } else { format!(" cut={cut}") });
    let sentences = split_sentences(text);
    // some of them can be heard
    let sound = [("wave show=string", "string"), ("wave show=octave", "octave"), ("wave show=chord", "chord"), ("wave show=clash", "clash"), ("pitch", "whistle"), ("kick show=bend", "crowd"), ("river", "bubbles")].iter().find(|x| set.starts_with(x.0)).map(|x| format!("{{!{} gain={}}} ", x.1, if x.1 == "bubbles" || x.1 == "crowd" { 0.25 } else { 0.4 })).unwrap_or_default();
    for (k, s) in sentences.iter().enumerate() {
        let finale = n + 1 == all && k + 1 == sentences.len();
        let mut line = String::new();
        let mut rest = s.as_str();
        if k == 0 {
            line += &sound;
        }
        // *SHOWN, NOT SPOKEN*
        while let Some((before, (shown, after))) = rest.split_once('*').and_then(|(b, r)| Some((b, r.split_once('*')?))) {
            let _ = write!(line, "{}{{\"{}\" {} stamp}} {{!stamp gain=0.6}} ", before.trim_start(), shown.replace('"', "").to_uppercase(), if set.starts_with("river at=") { "c.top" } else { "0,0.03 s=0.72" });
            rest = after.trim_start_matches(['.', '!', ',']);
        }
        let spoken = rest.trim();
        if finale {
            let (a, b) = spoken.rsplit_once(' ').unwrap_or(("", spoken));
            let _ = write!(line, "{{!hush gain=0.6}} (0.2) {a} {{!rimshot}} {b}");
        } else {
            line += spoken;
        }
        let _ = writeln!(out, "{}", line.trim());
    }
    sentences.len()
}

/// The point at this place ends no sentence: "J. M. Elben agrees.", "Mail train No. 14". But "Plan B." does.
pub fn goes_on(words: &[&str], at: usize, begins: bool) -> bool {
    let next = words.get(at + 1).copied().unwrap_or("");
    let short = match words[at].trim_start_matches(['"', '(', '*']) {
        "No." | "Nos." => next.starts_with(|c: char| c.is_ascii_digit()),
        "Prof." | "Capt." | "Gen." | "Col." | "Lt." | "Sgt." | "Rev." | "Mt." | "Ft." | "vs." => !next.is_empty(),
        _ => false,
    };
    let one = |i: usize| words.get(i).is_some_and(|w| w.len() == 2 && w.starts_with(|c: char| c.is_ascii_uppercase()) && w.ends_with('.'));
    short || one(at) && !next.is_empty() && (begins || one(at + 1) || at > 0 && one(at - 1))
}

/// "*ALIVE. AGAIN.* He had an accident.": words that are shown stay whole, and with the sentence they belong to.
fn shown(cur: &[&str], next: &[&str]) -> bool {
    let stars = |l: &[&str]| l.iter().map(|w| w.matches('*').count()).sum::<usize>();
    let n = stars(cur);
    n % 2 == 1 && stars(&next[..next.len().min(6)]) > 0 || n == 2 && !next.is_empty() && cur[0].starts_with('*') && cur[cur.len() - 1].ends_with('*')
}

pub(crate) fn split_sentences(t: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur: Vec<&str> = vec![];
    let words: Vec<&str> = t.split_whitespace().collect();
    for (i, w) in words.iter().copied().enumerate() {
        cur.push(w);
        let end = w.trim_end_matches(['"', '*', ')']);
        // "E.P. Evans" is one name
        let letters = end.len() >= 4 && end.split_terminator('.').all(|p| p.len() == 1 && p.starts_with(char::is_uppercase));
        let short = letters || goes_on(&words, i, cur.len() == 1) || shown(&cur, &words[i + 1..]) || ["Mr.", "Mrs.", "Dr.", "St."].contains(&end);
        if end.ends_with(['.', '!', '?']) && !short {
            out.push(cur.join(" "));
            cur.clear();
        }
    }
    if !cur.is_empty() {
        out.push(cur.join(" "));
    }
    out
}

/// The numbers and names in the narration that the sources do not contain.
pub fn unsupported(narration: &str, facts: &str) -> Vec<String> {
    let known: BTreeSet<String> = crate::review::plain(facts).into_iter().collect();
    let mut out: Vec<String> = crate::review::plain(narration).into_iter().filter(|w| w.parse::<u64>().is_ok_and(|n| n > 12) && !known.contains(w)).collect();
    let mut start = true;
    for w in narration.split_whitespace() {
        let b = bare(w);
        let name = w.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_uppercase) && b.len() > 3 && !w.chars().filter(|c| c.is_alphabetic()).all(char::is_uppercase);
        let stem = b.strip_suffix('s').unwrap_or(&b);
        if name && !start && !known.contains(&b) && !known.contains(stem) {
            out.push(w.trim_matches(|c: char| !c.is_alphanumeric()).to_string());
        }
        start = w.ends_with(['.', '!', '?', ']', ':', '*', '"']);
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animals_play_themselves() {
        assert_eq!(wild("wolves"), Some("wolf"));
        assert_eq!(wild("mules"), Some("donkey"));
        assert_eq!(wild("mare"), Some("horse"));
        assert_eq!(wild("baboon"), Some("monkey"));
        assert_eq!(wild("king"), None);
        assert!(is_beast("icon:octopus") && !is_beast("icon:trophy"));
        assert_eq!(named_animals("title: Paul the Octopus\nA dog named Pickles ran."), [("paul".to_string(), "octopus".to_string()), ("pickles".into(), "dog".into())]);
        assert!(named_animals("Then the horse ran. In Rome the cat slept.").iter().all(|x| x.0 != "then"));
    }
    #[test]
    fn who_rows_sits_in_a_boat() {
        let (a, b, c) = (set(&["person", "rowboat"]), set(&["shore", "sea", "deck", "city"]), set(&["rower", "soldier"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let s = direct("title: T\n---\n[shore] rower, soldier\nThe storm turned over a boat. She ran out, and she rowed.\n\n[shore] rower\nShe looked at the rocks.\n\n[city] rower\nA lady should not row a boat.", &v, &["m".into()], &[], &[]);
        let scenes: Vec<&str> = s.split("\n== ").collect();
        assert!(scenes[1].starts_with("sea open=1 storm=1") && scenes[1].contains("; rowboat#boat c") && !scenes[1].contains("pose=run"), "{s}");
        assert!(scenes[2].starts_with("shore") && !scenes[2].contains("rowboat"), "{s}");
        assert!(!scenes[3].contains("rowboat#boat"), "{s}");
        let s = direct("title: T\n---\n[shore] rower, soldier\nA snowstorm, and a soldier in the water. Only she can help.\n\n[city] rower\nShe went home.", &v, &["m".into()], &[], &[]);
        assert!(s.contains("== sea open=1 storm=1 snow") && s.contains("soldier#b r") && s.contains("bust dy=40") && s.contains("rowboat#boat cl"), "{s}");
        assert_eq!(in_need("{a face=grin} So {b face=happy pose=cross; cam punch} he {b -hold} swam.", "b").matches("b face=happy").count(), 0);
    }
    #[test]
    fn shown_words_inside_a_sentence_are_spoken() {
        assert_eq!(whole_sentences("*YOU HAVE NO TIME* to bathe twice."), "*YOU HAVE NO TIME* You have no time to bathe twice.\n");
        assert_eq!(whole_sentences("Then the cup *VANISHED IN LONDON*. London slept."), "Then the cup *VANISHED IN LONDON* vanished in London. London slept.\n");
        assert_eq!(whole_sentences("*THE BIRDS WON* The birds won."), "*THE BIRDS WON* The birds won.\n");
        assert_eq!(whole_sentences("It ends. *#5 THE GLUE* Number five."), "It ends. *#5 THE GLUE* Number five.\n");
        for t in ["Emus are weak against *A FENCE*.", "*YOU HAVE NO TIME* to bathe twice.", "They were like *INVINCIBLE TANKS* on the ground."] {
            let once = whole_sentences(t);
            assert_eq!(whole_sentences(&once), once, "tidied twice is the same");
        }
    }
    fn set(x: &[&str]) -> BTreeSet<String> {
        x.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn old_stories_have_old_things() {
        let (a, b, c) = (set(&["icon:mobile-phone", "icon:telephone", "cannon", "person"]), set(&["room", "paper", "city", "marsh", "shore"]), set(&["clerk", "you", "worker"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let text = "title: T\n---\n[office] clerk\nThe boy at the company answers the phone. In 1878 that was new.\n\n[river] clerk\nShe stands there. Her name was Annie Jump Cannon and nobody knew.\n\n[shore] clerk\nA storm came.\n\n[office] clerk\nToday everybody in the world has a phone.";
        let s = direct(text, &v, &["m".into()], &[], &[]);
        // the old phone for the old story, the new one for today, and both in the hand
        assert!(s.contains("hold=icon:telephone") && s.contains("hold=icon:mobile-phone"), "{s}");
        assert!(!s.contains("+cannon") && s.contains("== marsh") && s.contains("== shore storm=1"), "{s}");
        let opening = s.lines().find(|l| l.contains("answers")).unwrap();
        assert!(opening.contains("{cam on=a zoom=1.15}"), "{opening}");
        // the main person stays in every scene
        assert_eq!(s.matches("@ clerk#a").count() + s.matches("{+clerk#a").count(), 4, "{s}");
    }
    #[test]
    fn a_clock_is_no_year_and_an_alien_has_no_sails() {
        for (w, y) in [("1932,", Some(1932)), ("(1850)", Some(1850)), ("11:20,", None), ("1,200", None), ("$1500", None), ("600", None)] {
            assert_eq!(year_of(w), y, "{w}");
        }
        let (a, b, c) = (set(&["person", "icon:ship", "manowar", "icon:flying-saucer"]), set(&["city", "road"]), set(&["alien", "clerk"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let s = direct("title: T\n---\n[road] alien\nAt 11:20 the ship lands.\n\n[city] alien, clerk\nThe ship needs 1,200 spaces.", &v, &[], &[], &[]);
        assert!(s.contains("city era=modern") || s.contains("era=modern"), "{s}");
        assert!(s.contains("+icon:flying-saucer#") && !s.contains("manowar") && !s.contains("icon:ship"), "{s}");
        // without them a ship is a ship
        let s = direct("title: T\n---\n[road] clerk\nThe ship lands.", &v, &[], &[], &[]);
        assert!(s.contains("+icon:ship#"), "{s}");
    }
    #[test]
    fn a_title_has_things_too() {
        let (a, b, c) = (set(&["emu", "cannon"]), set(&[]), set(&[]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let find = |t: &str| best_thing(&t.split(' ').collect::<Vec<_>>(), &[], &BTreeSet::new(), &[], &v).map(|x| x.1);
        assert_eq!(find("2 Questions About Emus").as_deref(), Some("emu"));
        assert_eq!(find("Her name was Annie Jump Cannon"), None);
    }
    #[test]
    fn two_people_both_stay_in_the_opening() {
        let (a, b, c) = (set(&["person"]), set(&["farm"]), set(&["farmer", "clerk"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let s = direct("title: T\n---\n[farm] farmer, clerk\nThey both wanted the same field that year.", &v, &[], &[], &[]);
        assert!(s.contains("{cam zoom=1.1}") && !s.contains("zoom=1.15"), "{s}");
    }
    #[test]
    fn stages_plain_text() {
        let (a, b, c) = (set(&["icon:banana", "person", "rat"]), set(&["farm", "room", "paper", "city"]), set(&["farmer", "you"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let s = direct("title: T\n---\n[farm] farmer, rat\nIn 1932 a farmer lost 20,000 yellow bananas. *OH NO*  But he won.", &v, &["m".into()], &[], &[]);
        assert!(s.contains("== farm"));
        assert!(s.contains("text=1932"));
        assert!(s.contains("{\"OH NO\" c.top stamp}"));
        let parsed = crate::script::parse(&s).unwrap();
        assert_eq!(parsed.scenes.len(), 1);
    }
    #[test]
    fn a_speed_is_not_shown_as_a_distance() {
        let (a, b, c) = (set(&["person"]), set(&["farm"]), set(&["farmer"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let s = direct("title: T\n---\n[farm] farmer\nIt lands at 110 miles an hour.\n\n[farm] farmer\nHe walked 110 miles in an hour.", &v, &[], &[], &[]);
        assert!(s.contains("n=110 text=\"MPH\"") && s.contains("n=110 text=\"MILES\""), "{s}");
    }
    #[test]
    fn directing_again_keeps_people_places_and_other_videos() {
        let (a, b, c) = (set(&["person", "emu", "scoreboard"]), set(&["farm", "city"]), set(&["farmer", "you"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let old = crate::script::parse("title: T\ncast: chief = person wear=suit\nsource: S\n---\n== city era=roman\n@ scoreboard#s c.top\n{+chief#q l} One thing {+person#r r wear=toga skin=3} happened~hap_pend today. (0.7)\n\n<< emu-war\n\n== farm night tune=x\n@ emu#e l\nThe bird won again.").unwrap();
        let text = again(&old, &BTreeMap::new());
        assert!(text.contains("[city era=roman] =chief, =person wear=toga skin=3\n"), "{text}");
        let new = crate::script::parse(&direct(&text, &v, &[], &[], &[])).unwrap();
        let s = crate::script::print(&put_back(old, new).unwrap());
        assert!(s.contains("chief#a") && s.contains("person#b") && s.contains("wear=toga"), "{s}");
        assert!(s.contains("<< emu-war") && s.contains("source: S") && s.contains("emu#a"), "{s}");
        assert!(s.contains("== farm night tune=x"), "{s}");
        assert!(s.contains("happened~hap_pend") && s.contains("(0.7)"), "{s}");
    }
    #[test]
    fn cold_stories_get_snow() {
        let (a, b, c) = (set(&["person", "dog"]), set(&["city", "sea", "room"]), set(&["doctor", "you"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let s = direct("title: T\n---\n[city] doctor\nThe sleds left Alaska in a blizzard at minus 50 degrees. It was a 674-mile relay for them.\n\n[room] doctor, dog\nInside it was better for him.", &v, &[], &[], &[]);
        assert!(s.contains("== city era=modern snow") && s.contains("pre=\"-\"") && !s.contains("room snow") && s.contains("text=\"MILES\""), "{s}");
        assert!(direct("title: T\n---\n[sea] doctor\nHe sailed home.", &v, &[], &[], &[]).contains("== deck"));
    }
    #[test]
    fn the_right_one_acts() {
        let (a, b, c) = (set(&["icon:banana", "person", "pigeon", "icon:bird", "icon:ambulance", "icon:shoe"]), set(&["city"]), set(&["doctor", "minister", "you"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let s = direct("title: T\n---\n[city] minister, doctor\nThe doctors had an idea about this. They told the victims to dance. The government cried for more help today.\n\n[city] pigeon\nEvery single one of these birds carried bananas.\n\n[city] you\nAll of the poor victims wore red shoes.", &v, &[], &[], &[]);
        assert!(s.contains("{b face=crazy pose=cheer hop} dance"), "{s}");
        assert!(s.contains("{a face=shock pose=panic} cried"), "{s}");
        assert!(!s.contains("icon:bird") && s.contains("icon:banana"), "{s}");
        assert!(!s.contains("icon:ambulance") && s.contains("icon:shoe"), "{s}");
    }
    #[test]
    fn hints_are_used_only_when_they_exist() {
        let (a, b, c) = (set(&["icon:camera", "icon:light-bulb", "person", "pigeon", "icon:bird"]), set(&["city"]), set(&["agent", "king"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let text = "title: T\n---\n[city] king, agent\nHe looked at the machine for a long hour. The birds were not impressed by any of it.\n\n[city] pigeon\nPigeons again.";
        assert_eq!(sentences(text).len(), 3);
        assert_eq!(sentences(text)[0].0, "king, agent");
        let h = |who: &str, face: &str, pose: &str, thing: &str| Hint { who: who.into(), face: face.into(), pose: pose.into(), thing: thing.into(), ..Default::default() };
        let s = direct(text, &v, &[], &[h("agent", "shock", "reach", "Camera"), h("nobody", "blue", "fly", "bird")], &[]);
        assert!(s.contains("{b pose=reach face=shock}") && s.contains("+icon:camera#p1"), "{s}");
        assert!(!s.contains("blue") && !s.contains("pose=fly") && !s.contains("icon:bird") && s.contains("+pigeon#p2"), "{s}");
    }
    #[test]
    fn shown_words_with_a_point_inside_are_not_spoken() {
        let (a, b, c) = (set(&["person"]), set(&["city", "road"]), set(&["clerk", "you"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let s = crate::script::parse(&direct("title: T\n---\n[city] clerk\nThe news comes. *ALIVE. AGAIN.* Owney had an accident.", &v, &["m".into()], &[], &[])).unwrap();
        assert!(!s.narration().to_lowercase().contains("again") && !s.narration().contains('*') && s.narration().contains("Owney had an accident."), "{}", s.narration());
    }

    #[test]
    fn a_part_without_a_year_knows_when_it_happens() {
        let (a, b, c) = (set(&["icon:train", "icon:locomotive", "person"]), set(&["city", "road"]), set(&["clerk", "you"]));
        let v = Words { actors: &a, backgrounds: &b, cast: &c };
        let hints = [Hint { thing: "train".into(), ..Default::default() }];
        let told = |head: &str| direct(&format!("title: T\n{head}---\n[city] clerk\nThe train leaves."), &v, &["m".into()], &hints, &[]);
        assert!(told("when: 1893\n").contains("city era=victorian") && !told("when: 1893\n").contains("icon:train"), "{}", told("when: 1893\n"));
        assert!(told("").contains("city era=modern"));
        assert!(speaks_of("Two Dogs and a Goat", "dog") && speaks_of("Two Dogs and a Goat", "icon:goat") && !speaks_of("Two Dogs and a Goat", "cat") && !speaks_of("A Person", "person"));
    }

    #[test]
    fn the_letters_of_a_name_end_no_sentence() {
        assert_eq!(split_sentences("J. M. Elben, a mail clerk, agrees. He asks E.P. Evans. So the clerk J. M. Elben waits."), ["J. M. Elben, a mail clerk, agrees.", "He asks E.P. Evans.", "So the clerk J. M. Elben waits."]);
        assert_eq!(split_sentences("It was plan B. Nobody had a plan C."), ["It was plan B.", "Nobody had a plan C."]);
        assert_eq!(split_sentences("Mail train No. 14 races east. Is he dead? No. He sleeps."), ["Mail train No. 14 races east.", "Is he dead?", "No.", "He sleeps."]);
        assert_eq!(split_sentences("The news comes. *ALIVE. AGAIN.* Owney had an accident. *THE END*"), ["The news comes.", "*ALIVE. AGAIN.* Owney had an accident.", "*THE END*"]);
        assert_eq!(split_sentences("One * star. And a sentence."), ["One * star.", "And a sentence."]);
    }

    #[test]
    fn finds_made_up_facts() {
        assert_eq!(unsupported("In 1932 the Major shot 700 emus near Perth.", "In 1932 a major shot emus"), ["700", "Perth"]);
    }
}
