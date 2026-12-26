//! The words of the script format with the names people use for them, so that an
//! editor can offer choices instead of asking for code.

/// (word in the script, name for people)
pub type Named = (&'static str, &'static str);

pub const FACES: &[Named] = &[
    ("neutral", "Calm"), ("happy", "Happy"), ("grin", "Big grin"), ("smug", "Smug"), ("proud", "Proud"), ("sus", "Suspicious"), ("angry", "Angry"), ("yell", "Shouting"),
    ("shock", "Shocked"), ("worried", "Worried"), ("sad", "Sad"), ("tired", "Tired"), ("sick", "Sick"), ("crazy", "Crazy"), ("sleep", "Asleep"), ("dead", "Knocked out"),
];

pub const POSES: &[Named] = &[
    ("stand", "Standing"), ("hips", "Hands on hips"), ("point", "Pointing"), ("pointup", "Finger up"), ("cheer", "Cheering"), ("panic", "Panicking"), ("shrug", "Shrugging"),
    ("salute", "Saluting"), ("think", "Thinking"), ("facepalm", "Facepalm"), ("cross", "Arms crossed"), ("present", "Showing"), ("give", "Giving"), ("hold", "Holding"),
    ("reach", "Reaching"), ("wave", "Waving"), ("write", "Writing"), ("drink", "Drinking"), ("tap", "Knocking"), ("bow", "Bowing"), ("sneak", "Sneaking"), ("sit", "Sitting"),
    ("kneel", "Kneeling"), ("lie", "Lying down"), ("slump", "Exhausted"), ("walk", "Walking"), ("run", "Running"), ("strut", "Strutting"),
];

pub const WEAR: &[Named] = &[
    ("plain", "Shirt"), ("suit", "Suit"), ("lab", "Lab coat"), ("military", "Uniform"), ("vest", "Vest"), ("apron", "Apron"), ("dress", "Dress"), ("hoodie", "Hoodie"),
    ("stripes", "Striped shirt"), ("tank", "Sports shirt"), ("peasant", "Old peasant"), ("tunic", "Tunic"), ("toga", "Toga"), ("tudor", "Tudor"), ("robe", "Royal robe"), ("creature", "Round creature"),
];

pub const HATS: &[Named] = &[
    ("none", "No hat"), ("cap", "Cap"), ("bowler", "Bowler"), ("tophat", "Top hat"), ("fedora", "Fedora"), ("slouch", "Slouch hat"), ("helmet", "Helmet"), ("officer", "Officer cap"),
    ("crown", "Crown"), ("pirate", "Pirate"), ("bandana", "Bandana"), ("bonnet", "Bonnet"), ("nightcap", "Nightcap"), ("pith", "Explorer"), ("conical", "Cone hat"),
    ("roman", "Roman helmet"), ("laurel", "Laurel"), ("tudorcap", "Tudor cap"), ("party", "Party hat"), ("headphones", "Headphones"), ("halo", "Halo"),
];

pub const BEARDS: &[Named] = &[("none", "No beard"), ("stubble", "Stubble"), ("mustache", "Mustache"), ("handlebar", "Handlebar"), ("goatee", "Goatee"), ("full", "Full beard")];

pub const HAIRCUTS: &[Named] = &[("short", "Short"), ("side", "Side part"), ("slick", "Slicked back"), ("curly", "Curly"), ("wild", "Wild"), ("long", "Long"), ("wavy", "Wavy"), ("bun", "Bun"), ("bowl", "Bowl cut"), ("thin", "Thin"), ("bald", "Bald")];

/// Names of colours that work for clothes and hair.
pub const COLORS: &[Named] = &[
    ("red", "d64545"), ("orange", "e8833a"), ("yellow", "f2c14e"), ("green", "5b8c5a"), ("teal", "2a9d8f"), ("blue", "3f7cac"), ("navy", "2b3a67"), ("purple", "7d5ba6"),
    ("pink", "e59bb0"), ("brown", "7a5236"), ("khaki", "9a8f5c"), ("gray", "8d8d99"), ("black", "33303a"), ("white", "f4f4f0"), ("cream", "f3e7cf"),
];

/// Where a thing can stand or hang.
pub const SPOTS: &[Named] = &[("ll", "Far left"), ("l", "Left"), ("cl", "Left of middle"), ("c", "Middle"), ("cr", "Right of middle"), ("r", "Right"), ("rr", "Far right")];
pub const HEIGHTS: &[Named] = &[("", "On the ground"), ("low", "Low"), ("mid", "Middle"), ("air", "High"), ("top", "Top of the picture")];

pub const ENTRANCES: &[Named] = &[("pop", "Pops up"), ("drop", "Falls from above"), ("walk", "Walks in"), ("run", "Runs in"), ("left", "Slides in from the left"), ("right", "Slides in from the right"), ("fade", "Fades in"), ("zoom", "Zooms in"), ("up", "Comes from below")];
pub const LEAVES: &[Named] = &[("", "Folds away"), ("walk", "Walks out"), ("run", "Runs out"), ("fade", "Fades out"), ("drop", "Falls down"), ("fly", "Flies away"), ("spin", "Spins away")];
pub const EXTRAS: &[Named] = &[("shake", "Shakes"), ("float", "Floats"), ("hop", "Hops"), ("pulse", "Pulses"), ("spin", "Spins"), ("flip", "Looks the other way")];
pub const CUTS: &[Named] = &[("", "Automatic"), ("cut", "Hard cut"), ("slide", "Slide"), ("whip", "Fast swipe"), ("tear", "Paper tear"), ("iris", "Closing circle")];

pub const ANIMALS: &[Named] = &[("emu", "Emu"), ("rat", "Rat"), ("cat", "Cat"), ("bat", "Bat"), ("pigeon", "Pigeon"), ("dog", "Dog")];

/// Things with words on them, and which of their arguments hold the words.
pub const CARDS: &[(&str, &str, &[(&str, &str, &str)])] = &[
    ("text", "Big words", &[("text", "Words", "WAIT, WHAT?")]),
    ("bubble", "Speech bubble", &[("text", "Words", "No.")]),
    ("label", "Label", &[("text", "Words", "DAY 1")]),
    ("sign", "Wooden sign", &[("text", "Words", "KEEP OUT")]),
    ("year", "Calendar year", &[("text", "Year", "1932")]),
    ("count", "Counting number", &[("n", "Number", "1000"), ("pre", "Before it", ""), ("suf", "After it", ""), ("text", "Small words below", "")]),
    ("list", "List", &[("text", "Title", "THE PLAN"), ("items", "Lines, with | between them", "one|two|three")]),
    ("newspaper", "Newspaper", &[("text", "Headline", "NOBODY SAW IT COMING"), ("paper", "Name of the paper", "THE DAILY REGRET")]),
    ("note", "Handwritten note", &[("text", "Words", "Dear diary...")]),
    ("folder", "Secret folder", &[("text", "Words", "THE PLAN"), ("stamp", "Stamp", "TOP SECRET")]),
    ("scoreboard", "Scoreboard", &[("a", "Left (name:points)", "BIRDS:1"), ("b", "Right (name:points)", "ARMY:0")]),
    ("chart", "Bar chart", &[("text", "Title", "HOW MANY"), ("items", "Bars (name:number|name:number)", "before:10|after:90")]),
    ("bar", "Progress bar", &[("text", "Words", "PATIENCE"), ("n", "How full, 0 to 100", "30")]),
    ("meter", "Needle meter", &[("text", "Words", "BAD IDEA METER"), ("n", "Where it points, 0 to 100", "80")]),
    ("clock", "Clock", &[("h", "Hour", "12")]),
    ("quiz", "Quiz card", &[("q", "Question", "How many hearts does an octopus have?"), ("a", "First answer", "One"), ("b", "Second answer", "Two"), ("c", "Third answer", "Three")]),
];

pub const EFFECTS: &[Named] = &[
    ("bang", "Bang!"), ("smoke", "Smoke"), ("fire", "Fire"), ("dust", "Dust"), ("sparks", "Sparks"), ("stars", "Stars"), ("confetti", "Confetti"), ("money", "Money rain"), ("hearts", "Hearts"),
    ("flies", "Flies"), ("stink", "Bad smell"), ("steam", "Steam"), ("notes", "Music notes"), ("speed", "Speed lines"), ("arrow", "Red arrow"), ("ring", "Red circle"), ("cross", "Red cross"), ("check", "Check mark"), ("question", "Question mark"),
];

/// Places: (background with options, name).
pub const PLACES: &[Named] = &[
    ("paper", "Plain paper"), ("dots", "Dotted paper"), ("rays", "Sun rays"), ("dark", "Spotlight"), ("desk", "Desk"), ("map", "World map"), ("blueprint", "Blueprint"), ("tech", "Circuit board"),
    ("city", "City today"), ("city era=victorian", "Victorian street"), ("city era=1900", "Street in 1900"), ("city era=roman", "Ancient Rome"), ("city era=hanoi", "Old Hanoi"), ("roof", "Roof"), ("road", "Road"), ("park", "Park"),
    ("farm", "Farm"), ("outback", "Desert"), ("stadium", "Stadium"), ("stadium grass=1", "Soccer stadium"), ("sea", "Sea"), ("sea open=1 storm=1", "Sea in a storm"), ("shore", "Lighthouse"), ("shore storm=1", "Lighthouse in a storm"), ("marsh", "Swamp"), ("reef", "Under water"), ("deck", "Ship deck"), ("sky", "Sky"), ("cave", "Cave"), ("sewer", "Sewer"), ("cellar", "Cellar"),
    ("room", "Room"), ("room style=bedroom", "Bedroom"), ("room style=living", "Living room"), ("room style=kitchen", "Kitchen"), ("room style=bath", "Bathroom"), ("room style=office", "Office"),
    ("room style=cafe furnished=1", "Restaurant"), ("room style=class furnished=1", "Classroom"), ("city era=medieval", "Medieval town"), ("room style=thermae", "Roman bath"), ("room style=hotel", "Hotel"),
    ("split a=THIS b=THAT", "Split screen"), ("chat title=MOM", "Phone chat"), ("room style=lab", "Laboratory"), ("room style=palace", "Palace"), ("room style=shop", "Shop"), ("room style=attic", "Attic"),
    ("globe day=172 mark=\"Paris|Singapore\"", "Turning Earth, day and night"), ("daylight day=172 mark=\"Paris|Singapore\"", "Sunrise and sunset"), ("orbit show=all names=1", "The planets"), ("orbit show=earth forces=1", "Earth around the sun"),
    ("orbit show=seasons", "The four seasons"), ("orbit show=cannon", "Newton's cannon"), ("moon run=1", "The moon in one month"), ("river at=0", "River: the mountain"), ("river at=0.42", "River: the valley"), ("river at=1", "River: the sea"),
    ("fall on=\"Earth|Moon|Jupiter\"", "Falling on three worlds"), ("fall show=feather", "Feather and ball"), ("fall show=lift", "Floating in a falling lift"), ("fall show=cat", "How a cat lands on its feet"), ("fall show=sheet", "Bent space"),
    ("curve show=car", "Speed is a slope"), ("curve show=coaster", "Roller coaster and its slope"), ("curve show=zoom", "Zoom into a curve"), ("wheel show=pi", "Pi: a wheel rolls"), ("wheel show=sine", "A wheel draws a wave"), ("double show=paper", "Fold paper to the Moon"), ("double show=chess", "Rice on a chessboard"), ("chance", "Balls and luck"), ("swing", "Dancing pendulums"),
    ("traffic", "Traffic jam out of nothing"), ("birthday people=23", "Same birthday"),
    ("sim fall=1 what=piano from=eiffel", "Experiment: something falls"), ("sim fall=1 what=\"piano|feather\" from=pisa", "Experiment: two things fall"), ("sim dominoes=1 n=13 grow=1.5", "Experiment: dominoes that grow"), ("sim throw=1 what=baseball on=\"earth|moon\"", "Experiment: how far does it fly?"),
    ("sim bounce=1 what=\"superball|basketball\"", "Experiment: bouncing balls"), ("sim chaos=1", "Experiment: two double pendulums"), ("sim pi=1", "Experiment: blocks count pi"), ("sim lift=1 jump=3.12928", "Experiment: the falling elevator"), ("sim tunnel=1", "Experiment: a tunnel through the Earth"),
    ("sim stack=1 n=5", "Experiment: a leaning stack of books"), ("sim race=1", "Experiment: the fastest slide"), ("sim cradle=1", "Experiment: Newton's cradle"), ("sim orbit=1 on=deimos", "Experiment: throw a ball into orbit"), ("sim galton=1", "Experiment: balls and pegs"),
    ("kick show=bend", "The bending free kick"), ("kick show=spin", "Why a spinning ball turns"), ("kick show=angles", "How far a ball flies"), ("pitch show=team f=4-3-3", "Soccer team 4-3-3"), ("pitch show=offside", "Offside"), ("pitch show=pass", "Passing"),
    ("wave show=string", "A string sings"), ("wave show=octave", "Three octaves"), ("wave show=chord", "Notes that fit"), ("wave show=clash", "Notes that fight"), ("city era=medieval", "Old town, 1300"),
    ("river show=all", "River: the whole way"), ("river show=cycle", "River: rain and clouds"), ("map river=\"nile\" lon=32 lat=16 span=44", "Rivers on the map"),
];
pub const WEATHER: &[Named] = &[("night", "Night"), ("dusk", "Evening"), ("dawn", "Morning"), ("rain", "Rain"), ("snow", "Snow"), ("fog", "Fog"), ("dust", "Dusty")];

/// "l", "r.air" or "0.3,0.5" -> place on the stage: x = 0 is the middle, y = 0
/// the ground, up is negative.
pub fn slot(tall: bool, s: &str) -> (f32, f32) {
    if let Some((a, b)) = s.split_once(',') {
        let (a, b): (f32, f32) = (a.parse().unwrap_or(0.0), b.parse().unwrap_or(0.0));
        let (half, up) = reach(tall);
        return (a * half, -b * up);
    }
    let (x, y) = s.split_once('.').unwrap_or((s, "ground"));
    let pick = |t: f32, w: f32| if tall { t } else { w };
    let x = match x {
        "ll" => pick(-400.0, -760.0),
        "l" => pick(-290.0, -470.0),
        "cl" => pick(-150.0, -230.0),
        "cr" => pick(150.0, 230.0),
        "r" => pick(290.0, 470.0),
        "rr" => pick(400.0, 760.0),
        _ => 0.0,
    };
    let y = match y {
        "floor" => 60.0,
        "low" => -170.0,
        "mid" => pick(-430.0, -360.0),
        "air" => pick(-690.0, -540.0),
        "top" => pick(-920.0, -690.0),
        _ => 0.0,
    };
    (x, y)
}

fn reach(tall: bool) -> (f32, f32) {
    if tall { (470.0, 980.0) } else { (860.0, 800.0) }
}

/// The free place "0.3,0.5" that is moved by (dx, dy) pixels from a slot.
/// Closer to the ground than "snap" means on the ground. "wide": how wide a thing is that
/// is always drawn whole; its place must say where it is drawn, because the camera looks there.
pub fn moved(tall: bool, from: &str, dx: f32, dy: f32, snap: f32, wide: f32) -> String {
    let ((x, y), (half, up)) = (slot(tall, from), reach(tall));
    let y = y + dy;
    let y = if y.abs() < snap { 0.0 } else { y };
    let (x, screen) = (x + dx, if tall { 1080.0 } else { 1920.0 });
    let side = ((screen - wide) / 2.0 - 12.0f32).max(0.0);
    let x = if wide > 0.0 && x.abs() < screen * 0.45 { x.clamp(-side, side) } else { x };
    format!("{:.2},{:.2}", (x / half).clamp(-1.6, 1.6), (-y / up).clamp(-0.3, 1.1)).replace("-0.00", "0.00")
}

/// Background and options of an entry of PLACES.
pub fn place(entry: &str) -> (String, crate::script::Args) {
    let (bg, rest) = entry.split_once(' ').unwrap_or((entry, ""));
    let mut args = crate::script::Args::new();
    let mut rest = rest.trim();
    while let Some((k, r)) = rest.split_once('=') {
        // a value in quotes may have spaces: mark="New York|Paris"
        let (v, r) = match r.strip_prefix('"').and_then(|q| q.split_once('"')) {
            Some(x) => x,
            None => r.split_once(' ').unwrap_or((r, "")),
        };
        args.insert(k.trim().to_string(), v.to_string());
        rest = r.trim_start();
    }
    (if bg.is_empty() { "paper".into() } else { bg.into() }, args)
}

/// Something that can be set on a moving drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Knob {
    /// The argument of the place.
    pub key: &'static str,
    pub label: &'static str,
    /// (value, name for people); nothing = a switch.
    pub options: Vec<(String, String)>,
    /// How many can be chosen; more than 1 are kept as "a|b|c".
    pub most: usize,
}

/// What can be set on this drawing. "now": what its "show" says.
pub fn knobs(bg: &str, now: &str) -> Vec<Knob> {
    let one = |key, label, l: &[Named]| Knob { key, label, options: l.iter().map(|(v, n)| (v.to_string(), n.to_string())).collect(), most: 1 };
    let many = |key, label, names: Vec<&str>, most| Knob { key, label, options: names.into_iter().map(|n| (n.to_string(), n[..1].to_uppercase() + &n[1..])).collect(), most };
    let flag = |key, label| Knob { key, label, options: vec![], most: 0 };
    let show = |l: &[Named]| one("show", "What it shows", l);
    let day = one("day", "Time of the year", &[("80", "March"), ("172", "June"), ("266", "September"), ("355", "December")]);
    let cities = |most| many("mark", "Cities", crate::sky::CITIES.iter().map(|c| c.name).collect(), most);
    match bg {
        "globe" => vec![day, cities(3), flag("tilt", "Show how the Earth leans")],
        "daylight" => vec![day, cities(4)],
        "orbit" => vec![show(&[("all", "All planets"), ("earth", "The Earth"), ("seasons", "The four seasons"), ("cannon", "Newton's cannon")])],
        "moon" => vec![one("age", "The moon", &[("0.0", "New moon"), ("7.4", "Half moon"), ("14.8", "Full moon"), ("22.1", "Last quarter")]), flag("run", "Let a whole month pass")],
        "river" => {
            let mut v = vec![show(&[("all", "The whole way"), ("cycle", "Rain and clouds"), ("", "One part")])];
            if now.is_empty() {
                v.push(one("at", "Which part", &[("0", "Mountain"), ("0.22", "Streams"), ("0.42", "Valley"), ("0.66", "City"), ("1", "Sea")]));
            }
            v
        }
        "map" => vec![many("river", "Rivers", crate::sky::RIVERS.iter().map(|r| r.0).collect(), 5)],
        "fall" => {
            let mut v = vec![show(&[("", "Different worlds"), ("feather", "Feather and ball"), ("lift", "A falling elevator"), ("cat", "A falling cat"), ("sheet", "Bent space")])];
            if now.is_empty() {
                v.push(many("on", "Worlds", crate::physics::WORLDS.iter().map(|w| w.0).collect(), 4));
            }
            v
        }
        "curve" => vec![show(&[("car", "Speed of a car"), ("coaster", "Roller coaster"), ("zoom", "Zoom in")]), flag("mph", "Miles per hour")],
        "kick" => vec![show(&[("bend", "The bending free kick"), ("spin", "Air around the ball"), ("angles", "How far it flies")])],
        "pitch" => {
            let mut v = vec![show(&[("team", "A team"), ("offside", "Offside"), ("pass", "Passing")])];
            if now == "team" || now.is_empty() {
                v.push(one("f", "Formation", &[("4-3-3", "4-3-3"), ("4-4-2", "4-4-2"), ("3-5-2", "3-5-2"), ("4-2-3-1", "4-2-3-1"), ("5-3-2", "5-3-2")]));
            }
            v
        }
        "wave" => vec![show(&[("string", "A string"), ("octave", "The same note, higher"), ("chord", "Notes that fit"), ("clash", "Notes that fight")])],
        "wheel" => vec![show(&[("pi", "A wheel rolls out pi"), ("sine", "A wheel draws a wave")])],
        "traffic" => vec![flag("mph", "Miles per hour")],
        "birthday" => vec![one("people", "How many people", &[("10", "10"), ("23", "23"), ("40", "40"), ("70", "70")])],
        "double" => vec![show(&[("paper", "Fold paper"), ("chess", "Rice on a chessboard")])],
        _ => vec![],
    }
}

/// The part of the world map that shows all these rivers.
pub fn river_view(names: &str) -> Option<String> {
    crate::sky::scene(&format!("map {}", names.replace('|', " ")))
}

pub const PAUSES: &[(f32, &str)] = &[(crate::script::PAUSE, "No pause"), (crate::script::BREATH, "Short breath"), (0.6, "Pause"), (1.0, "Long pause")];

/// The name for people of a script word, or the word itself made readable.
pub fn name_of(kind: &str) -> String {
    // the one who stands for the person who watches
    if let Some(n) = [("you", "Viewer"), ("romanyou", "Roman viewer"), ("pirateyou", "Viewer on a ship")].iter().find(|n| n.0 == kind) {
        return n.1.to_string();
    }
    if let Some(n) = [("dim", "Light on one side"), ("point", "A point for one side")].iter().find(|n| n.0 == kind) {
        return n.1.to_string();
    }
    let lists = [ANIMALS, EFFECTS];
    if let Some(n) = lists.iter().flat_map(|l| l.iter()).find(|n| n.0 == kind) {
        return n.1.to_string();
    }
    if let Some(c) = CARDS.iter().find(|c| c.0 == kind) {
        return c.1.to_string();
    }
    let mut w = kind.trim_start_matches("icon:").replace(['-', '_'], " ");
    // the second farmer: "farmer2"
    let end = w.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if (1..w.len()).contains(&end) && !w[..end].ends_with(' ') {
        w.insert(end, ' ');
    }
    let mut c = w.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pulled_thing_stays_whole_in_the_picture() {
        // someone may leave the picture, a wide thing is held at the side
        assert_eq!(moved(true, "l", -168.0, 0.0, 45.0, 0.0), "-0.97,0.00");
        assert_eq!(moved(true, "l", -168.0, 0.0, 45.0, 480.0), "-0.61,0.00");
        assert_eq!(moved(true, "c", 47.0, -490.0, 45.0, 480.0), "0.10,0.50");
        // far away means: out of the picture
        assert_eq!(moved(true, "c", 700.0, 0.0, 45.0, 480.0), "1.49,0.00");
    }
}
