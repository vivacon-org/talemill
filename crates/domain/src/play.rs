//! Stages the kinds of video in which people speak for themselves: side by side,
//! talks, phone chats and quizzes; and stories told with real pictures.
//! Rules only, like stage.rs: the same outline always gives the same script.
//!
//!   who: HIM = man | HER = woman
//!   ---
//!   [bedroom] Packing
//!   HIM (smug): Two shirts. One of them is clean.
//!   HER (worried): Nine outfits. The weather might change its mind.
//!   POINT: HIM
use crate::script::{Args, Cue, Script};
use crate::stage::{ANIMALS, MOODS, Words, bare, best_thing, header, person, place, split_sentences};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// A real picture for a scene.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    pub file: String,
    pub credit: String,
}

struct Role {
    /// As in the outline: "HIM".
    name: String,
    /// On stage: "him".
    id: String,
    /// The character, with changes: "leo top=red".
    spec: String,
}

struct Said {
    /// "HIM", "NARRATOR", "Q"... in capitals; empty = the storyteller.
    label: String,
    mood: String,
    text: String,
}

struct Round<'a> {
    place: &'a str,
    note: &'a str,
    lines: Vec<Said>,
}

const TELLER: &[&str] = &["NARRATOR", "VOICE", "TEXT", "TITLE"];
const SPECIAL: &[&str] = &["POINT", "Q", "A", "B", "C", "ANSWER", "WHY"];

/// "MIA (smug): I knew it." -> MIA, smug, I knew it.
fn labelled(line: &str, known: &[String]) -> Option<Said> {
    let (left, text) = line.split_once(':')?;
    let (name, mood) = match left.split_once('(') {
        Some((n, m)) => (n.trim(), m.trim_end_matches([')', ' '])),
        None => (left.trim(), ""),
    };
    let name = name.trim_matches(['*', '-', ' ']);
    let up = name.to_uppercase();
    // a name is short and in capitals, or it is one of the names of the header
    let is_name = !name.is_empty() && name.split_whitespace().count() <= 3 && name.len() <= 24 && (known.contains(&up) || name == up && name.chars().any(char::is_alphanumeric));
    is_name.then(|| Said { label: if TELLER.contains(&up.as_str()) { String::new() } else { up }, mood: mood.to_lowercase(), text: text.trim().to_string() })
}

fn rounds<'a>(outline: &'a str, known: &[String]) -> Vec<Round<'a>> {
    let body = outline.split_once("\n---").map_or(outline, |x| x.1);
    let mut out: Vec<Round> = vec![];
    for l in body.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("---")) {
        if let Some((p, note)) = l.strip_prefix('[').and_then(|r| r.split_once(']')) {
            out.push(Round { place: p.trim(), note: note.trim(), lines: vec![] });
            continue;
        }
        if out.is_empty() {
            out.push(Round { place: "", note: "", lines: vec![] });
        }
        if let Some(r) = out.last_mut() {
            r.lines.push(labelled(l, known).unwrap_or_else(|| Said { label: String::new(), mood: String::new(), text: l.to_string() }));
        }
    }
    out.retain(|r| r.lines.iter().any(|l| !l.text.is_empty()));
    out
}

fn head(outline: &str) -> &str {
    outline.split_once("\n---").map_or("", |x| x.0)
}

fn get<'a>(outline: &'a str, k: &str) -> &'a str {
    head(outline).lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(':'))).map(str::trim).unwrap_or("")
}

const WOMEN: &[&str] = &["mia", "zoe", "nora", "ruby"];
const MEN: &[&str] = &["leo", "dan", "theo", "max"];

/// The character for "young woman, sarcastic" that nobody plays yet.
fn character(desc: &str, i: usize, taken: &[String], v: &Words) -> String {
    if let Some(exact) = desc.trim().strip_prefix('=') {
        return exact.trim().into();
    }
    let words: Vec<String> = desc.split_whitespace().map(bare).collect();
    let free = |c: &str| !taken.iter().any(|t| t.split(' ').next() == Some(c));
    let any = |l: &[&str]| words.iter().any(|w| l.contains(&w.as_str()));
    if let Some(a) = words.iter().find(|w| ANIMALS.contains(&w.as_str())) {
        return format!("{a} voice={}", ["am_puck", "bf_emma", "af_sarah"][i % 3]);
    }
    // "you" and "man" are everybody
    if let Some(c) = words.iter().rev().find(|w| v.cast.contains(*w) && free(w) && *w != "you") {
        return c.clone();
    }
    let old = any(&["old", "elderly", "grandmother", "grandfather", "granny", "nan", "nana", "retired"]);
    let woman = any(&["woman", "girl", "she", "her", "female", "wife", "girlfriend", "mom", "mother", "mum", "sister", "lady", "daughter", "aunt", "grandmother", "granny", "nana", "queen"]);
    let man = any(&["man", "boy", "he", "him", "male", "husband", "boyfriend", "dad", "father", "brother", "guy", "son", "uncle", "grandfather"]);
    let first: &[&str] = match (old, woman, man) {
        (true, true, _) => &["grandma"],
        (true, _, _) => &["grandpa", "grandma"],
        _ => &[],
    };
    let pool = if woman || !man && i % 2 == 1 { WOMEN } else { MEN };
    // somebody with a job is dressed for it
    let job = person(desc, v).filter(|p| !words.is_empty() && !p.starts_with("person") && !["you", "housewife"].contains(&p.as_str()) && free(p));
    first.iter().copied().find(|c| free(c) && v.cast.contains(*c)).map(str::to_string).or(job).or_else(|| pool.iter().copied().find(|c| free(c) && v.cast.contains(*c)).map(str::to_string)).unwrap_or_else(|| "you".into())
}

fn cast(outline: &str, v: &Words) -> Vec<Role> {
    let listed = get(outline, "who");
    let mut names: Vec<(String, String)> = listed
        .split('|')
        .filter_map(|p| {
            let (n, d) = p.split_once(['=', ',']).unwrap_or((p, p));
            let n = n.trim().trim_matches('*').to_uppercase();
            (!n.is_empty() && !TELLER.contains(&n.as_str())).then(|| (n, d.trim().to_string()))
        })
        .collect();
    let known: Vec<String> = names.iter().map(|n| n.0.clone()).collect();
    for r in rounds(outline, &known) {
        for l in r.lines.iter().filter(|l| !l.label.is_empty() && !SPECIAL.contains(&l.label.as_str())) {
            if !names.iter().any(|n| n.0 == l.label) {
                names.push((l.label.clone(), l.label.to_lowercase()));
            }
        }
    }
    let mut out: Vec<Role> = vec![];
    for (i, (name, desc)) in names.into_iter().take(4).enumerate() {
        let taken: Vec<String> = out.iter().map(|r| r.spec.clone()).collect();
        // "HIM = man": the name itself often says enough
        let spec = character(&if desc.starts_with('=') { desc.clone() } else { format!("{} {desc}", name.to_lowercase()) }, i, &taken, v);
        let mut id: String = name.split_whitespace().map(bare).collect::<Vec<_>>().join("-");
        if id.is_empty() || ["cam", "all", "text", "dim", "point", "q"].contains(&id.as_str()) {
            id = format!("p{}", i + 1);
        }
        out.push(Role { name, id, spec });
    }
    out
}

/// How somebody looks who feels like this: face, pose, and the face of the one who listens.
fn act(mood: &str, text: &str, turn: usize) -> (&'static str, &'static str, &'static str) {
    const M: &[(&[&str], &str, &str, &str)] = &[
        (&["happy", "excited", "cheerful", "glad", "sweet", "love", "loving", "relieved"], "happy", "cheer", "happy"),
        (&["laughing", "amused", "joking", "teasing", "playful"], "grin", "hips", "tired"),
        (&["angry", "furious", "mad"], "angry", "cross", "worried"),
        (&["shouting", "yelling", "loud", "screaming"], "yell", "point", "shock"),
        (&["annoyed", "irritated", "impatient", "offended"], "angry", "hips", "sus"),
        (&["smug", "proud", "confident", "cool", "sure", "wise"], "smug", "hips", "tired"),
        (&["sarcastic", "dry", "deadpan", "flat", "ironic"], "tired", "cross", "worried"),
        (&["worried", "nervous", "anxious", "scared", "guilty", "careful"], "worried", "think", "sus"),
        (&["shocked", "surprised", "horrified", "amazed", "panicking", "panic"], "shock", "panic", "smug"),
        (&["sad", "disappointed", "hurt", "crying", "sorry"], "sad", "slump", "worried"),
        (&["confused", "puzzled", "lost", "unsure"], "sus", "shrug", "tired"),
        (&["suspicious", "doubtful", "sceptical", "skeptical"], "sus", "cross", "worried"),
        (&["tired", "bored", "sleepy", "exhausted", "done"], "tired", "slump", "neutral"),
        (&["thinking", "thoughtful", "curious", "wondering"], "sus", "think", "neutral"),
        (&["explaining", "serious", "calm", "neutral", "polite"], "neutral", "present", "neutral"),
    ];
    let of = |w: &str| M.iter().find(|m| m.0.contains(&w)).map(|m| (m.1, m.2, m.3));
    if let Some(x) = mood.split(|c: char| !c.is_alphabetic()).find_map(of) {
        return x;
    }
    let words: Vec<String> = text.split_whitespace().map(bare).collect();
    if let Some(m) = MOODS.iter().find(|m| words.iter().any(|w| m.0.contains(&w.as_str()))) {
        return (m.1, m.2.split(' ').next().unwrap_or("stand"), "neutral");
    }
    if text.trim_end().ends_with('?') {
        return ("sus", "shrug", "neutral");
    }
    if text.trim_end().ends_with('!') {
        return ("happy", "pointup", "sus");
    }
    [("neutral", "present", "neutral"), ("smug", "hips", "tired"), ("neutral", "pointup", "sus"), ("happy", "present", "neutral")][turn % 4]
}

/// A sentence with *CARDS* taken out and put on the screen instead.
fn cards(sentence: &str, card: &str) -> String {
    let mut out = String::new();
    for (i, part) in sentence.split('*').enumerate() {
        let part = part.trim();
        if part.is_empty() {
        } else if i % 2 == 1 {
            let _ = write!(out, "{{\"{}\" {card}}} ", part.replace('"', "").trim_end_matches('.').to_uppercase());
        } else {
            let _ = write!(out, "{part} ");
        }
    }
    out.trim_end().to_string()
}

/// Everything that is said, in plain sentences.
fn spoken(rounds: &[Round]) -> String {
    rounds.iter().flat_map(|r| &r.lines).map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ")
}

const CUTS: [&str; 3] = ["slide", "whip", "tear"];

/// Outline -> script text, in the way the kind of video is staged.
pub fn play(way: &str, outline: &str, v: &Words, music: &[String], pictures: &[Option<Shown>]) -> Option<String> {
    let mut out = match way {
        "versus" | "talk" | "chat" | "quiz" | "photos" => header(&head(outline).lines().filter(|l| !l.starts_with("who:")).collect::<Vec<_>>().join("\n"), music),
        _ => return None,
    };
    let roles = cast(outline, v);
    let known: Vec<String> = roles.iter().map(|r| r.name.clone()).collect();
    let title = get(outline, "title").to_string();
    let rounds = rounds(outline, &known);
    match way {
        "versus" => versus(&mut out, &rounds, roles, v),
        "chat" => talk(&mut out, &rounds, &roles, v, true),
        "quiz" => quiz(&mut out, &rounds, &roles, &title, v),
        "photos" => photos(&mut out, &rounds, v, pictures),
        _ => talk(&mut out, &rounds, &roles, v, false),
    }
    Some(out)
}

fn versus(out: &mut String, rounds: &[Round], mut roles: Vec<Role>, v: &Words) {
    for (name, id, c) in [("HIM", "him", "leo"), ("HER", "her", "mia")] {
        if roles.len() < 2 && !roles.iter().any(|r| r.id == id) {
            roles.push(Role { name: name.into(), id: id.into(), spec: c.into() });
        }
    }
    roles.truncate(2);
    let all = spoken(rounds);
    let mut score = [0u32; 2];
    let mut shown = BTreeSet::new();
    let mut turn = 0;
    for (n, r) in rounds.iter().enumerate() {
        // "[kitchen / garage]" gives each side a place of its own
        let (l, rr) = r.place.split_once('/').unwrap_or((r.place, r.place));
        let text = if r.place.is_empty() { all.as_str() } else { r.note };
        let (l, rr) = (furnished(place(l, text, None, n, v), &roles[0].name), furnished(place(rr, text, None, n, v), &roles[1].name));
        let cut = if n == 0 { String::new() } else { format!(" cut={}", CUTS[n % 3]) };
        let _ = writeln!(out, "\n== split left=\"{l}\" right=\"{rr}\" a=\"{}\" b=\"{}\" score={}-{}{cut}", roles[0].name, roles[1].name, score[0], score[1]);
        let on: Vec<String> = roles.iter().enumerate().map(|(i, x)| { let (kind, args) = x.spec.split_once(' ').unwrap_or((&x.spec, "")); format!("{kind}#{} {} {args} face=neutral", x.id, ["l", "r"][i]) }).collect();
        let _ = writeln!(out, "@ {}; dim side=none", on.join("; "));
        let mut titled = r.note.is_empty();
        let mut card = false;
        let mut last: Option<usize> = None;
        for line in &r.lines {
            if line.label == "POINT" {
                let sides: Vec<usize> = (0..2).filter(|i| line.text.to_uppercase().contains(&roles[*i].name) || ["BOTH", "DRAW", "TIE"].iter().any(|b| line.text.to_uppercase().contains(b))).collect();
                for s in &sides {
                    score[*s] += 1;
                    let _ = writeln!(out, "{{+point#point{s} side={}; {} face=grin pose=cheer}}", ["l", "r"][*s], roles[*s].id);
                }
                if !sides.is_empty() {
                    let _ = writeln!(out, "{{!ding; dim side=none}} (0.7)\n");
                }
                continue;
            }
            let side = roles.iter().position(|x| x.name == line.label);
            for (k, s) in split_sentences(&line.text).iter().enumerate() {
                let mut cues: Vec<String> = vec![];
                if card {
                    cues.push("-text".into());
                    card = false;
                }
                if !titled {
                    // in one line, or it covers what is shown beside it
                    let n = r.note.chars().count();
                    let size = if n > 11 { format!(" s={:.2}", (11.5 / n as f32).max(0.6)) } else { String::new() };
                    cues.push(format!("\"{}\" c.top dy=130 quiet{size}", r.note.replace('"', "").to_uppercase()));
                    (titled, card) = (true, true);
                }
                match side {
                    Some(i) => {
                        if last != Some(i) {
                            cues.push(format!("dim side={}", ["r", "l"][i]));
                            cues.push(format!("cam zoom=1.14 on={}", roles[i].id));
                        }
                        let (face, pose, other) = act(&line.mood, s, turn);
                        cues.push(format!("{} face={face} pose={pose}", roles[i].id));
                        if k == 0 {
                            cues.push(format!("{} face={other}", roles[1 - i].id));
                        }
                        if let Some(t) = object(s, &shown, v) {
                            cues.push(format!("+{t}#thing{i} {} dy=150 s=0.8 float", ["ll.air", "rr.air"][i]));
                            shown.insert(t);
                        }
                    }
                    None if last.is_some() => cues.push("dim side=none; cam reset".into()),
                    // the storyteller opens: both show at once who they are
                    None if n == 0 => cues.push(format!("{} face={} pose={}", roles[turn % 2].id, ["smug", "sus", "happy", "grin"][turn % 4], ["hips", "cross", "present", "shrug"][turn % 4])),
                    None => {}
                }
                last = side;
                let who = side.map_or(String::new(), |i| format!("<{}> ", roles[i].id));
                let _ = writeln!(out, "{who}{{{}}} {}", cues.join("; "), cards(s, "c.top dy=130"));
                turn += 1;
            }
            out.push('\n');
        }
    }
}

/// Things of everyday life. A told story leaves many of these words alone; in
/// a scene at home they are what it is about.
const EVERYDAY: &[(&str, &[&str])] = &[
    ("icon:cooking", &["pan", "pans", "fry", "frying"]),
    ("icon:spaghetti", &["lasagna", "pasta", "noodles"]),
    ("icon:fork-and-knife-with-plate", &["dinner", "lunch", "dish", "dishes"]),
    ("icon:key", &["key", "keys", "lock", "locked"]),
    ("icon:socks", &["sock", "socks"]),
    ("icon:dress", &["dress", "outfit", "outfits", "clothes"]),
    ("icon:t-shirt", &["shirt", "shirts"]),
    ("icon:jeans", &["pants", "jeans", "trousers"]),
    ("icon:running-shoe", &["shoe", "shoes", "sneakers"]),
    ("icon:lotion-bottle", &["shampoo", "lotion", "sunscreen"]),
    ("icon:luggage", &["suitcase", "suitcases", "luggage", "bag", "bags"]),
    ("icon:handbag", &["purse", "handbag"]),
    ("icon:bed", &["bed", "sleep", "sleeping", "nap"]),
    ("icon:alarm-clock", &["alarm", "late", "early", "minutes"]),
    ("icon:door", &["door", "doors"]),
    ("icon:chair", &["chair"]),
    ("icon:couch-and-lamp", &["couch", "sofa"]),
    ("icon:toilet", &["toilet", "bathroom"]),
    ("icon:shower", &["shower"]),
    ("icon:broom", &["cleaning", "sweep"]),
    ("icon:basket", &["laundry"]),
    ("icon:wastebasket", &["trash", "garbage"]),
    ("icon:popcorn", &["snack", "snacks", "popcorn"]),
    ("icon:pizza", &["pizza"]),
    ("icon:birthday-cake", &["birthday"]),
    ("icon:wrapped-gift", &["gift", "gifts", "present"]),
    ("icon:robot", &["robot"]),
    ("icon:crescent-moon", &["moon", "midnight"]),
    ("icon:thumbs-up", &["thumb", "thumbs"]),
    ("icon:credit-card", &["pay", "card"]),
    ("icon:receipt", &["bill", "receipt", "rent"]),
    ("icon:pill", &["sick", "fever", "cold", "medicine"]),
    ("icon:thermometer", &["thermostat", "temperature"]),
    ("icon:laptop", &["computer", "laptop", "email"]),
    ("icon:bar-chart", &["meeting", "report"]),
    ("icon:dog-face", &["walkies"]),
    ("icon:baby", &["baby"]),
    ("icon:hot-beverage", &["coffee", "tea"]),
    ("icon:wine-glass", &["wine"]),
    ("icon:umbrella", &["weather", "rain", "umbrella"]),
    ("icon:compass", &["directions"]),
    ("icon:hammer-and-wrench", &["fix", "repair", "tools"]),
    ("icon:ice", &["ice"]),
    ("icon:horse", &["horse", "horses"]),
    ("icon:snowflake", &["snow", "winter", "freezer"]),
    ("icon:cheese-wedge", &["cheese"]),
    ("icon:dollar-banknote", &["dollars"]),
    ("icon:selfie", &["selfie"]),
    ("icon:bouquet", &["flowers"]),
    ("icon:ring", &["wedding", "married"]),
    ("icon:potted-plant", &["plant", "plants"]),
    ("icon:pot-of-food", &["pot", "soup"]),
    ("icon:speech-balloon", &["message", "messages"]),
    ("icon:telephone-receiver", &["call", "called"]),
];

/// A room with furniture; "1850" and "THEN" get old furniture.
fn furnished(place: String, side: &str) -> String {
    if !place.starts_with("room ") || place.contains("furnished") {
        return place;
    }
    let old = side == "THEN" || side.trim_end_matches('S').parse::<u32>().is_ok_and(|y| (1000..1940).contains(&y));
    format!("{place} furnished={}", if old { "old" } else { "1" })
}

/// Something to show for a sentence that was not there yet.
fn object(s: &str, shown: &BTreeSet<String>, v: &Words) -> Option<String> {
    let words: Vec<&str> = s.split_whitespace().collect();
    let home = words.iter().find_map(|w| {
        let w = bare(w);
        EVERYDAY.iter().find(|(i, l)| l.contains(&w.as_str()) && v.actors.contains(*i) && !shown.contains(*i)).map(|x| x.0.to_string())
    });
    home.or_else(|| best_thing(&words, &[], shown, &[], v).map(|x| x.1))
}

fn talk(out: &mut String, rounds: &[Round], roles: &[Role], v: &Words, phone: bool) {
    let all = spoken(rounds);
    let mut shown = BTreeSet::new();
    let mut turn = 0;
    for (n, r) in rounds.iter().enumerate() {
        // everybody who says something here, or is named after the place
        let note = r.note.to_uppercase();
        let mut here: Vec<&Role> = roles.iter().filter(|x| r.lines.iter().any(|l| l.label == x.name) || note.split(',').any(|w| w.trim() == x.name)).collect();
        here.truncate(3);
        if here.is_empty() {
            here = roles.iter().take(2).collect();
        }
        let low = r.place.to_lowercase();
        let on_phone = ["chat", "phone", "message", "text"].iter().any(|w| low.contains(w));
        let chat = phone && (low.is_empty() || on_phone);
        let low = if on_phone && !chat { String::new() } else { low };
        let cut = if n == 0 { "" } else if chat { " cut=slide" } else { [" cut=slide", " cut=whip", " cut=iris"][n % 3] };
        if chat {
            // the one who holds the phone: ME, or the one named last
            let me = here.iter().position(|x| x.name == "ME").unwrap_or(here.len() - 1);
            let with: Vec<&str> = here.iter().enumerate().filter(|(i, _)| *i != me).map(|(_, x)| x.name.as_str()).collect();
            let _ = writeln!(out, "\n== chat title=\"{}\" me={}{cut}", if with.is_empty() { "Me" } else { &with[0] }, here[me].id);
            here.rotate_left(me + 1); // the owner of the phone stands on the right
        } else {
            let _ = writeln!(out, "\n== {}{cut}", furnished(place(&low, &all, None, n, v), ""));
        }
        let spots: &[&str] = match here.len() {
            1 => &["cl"],
            2 => &["l", "r"],
            _ => &["ll", "c", "rr"],
        };
        let on: Vec<String> = here.iter().zip(spots).map(|(x, at)| { let (kind, args) = x.spec.split_once(' ').unwrap_or((&x.spec, "")); format!("{kind}#{} {at} {args} face=neutral", x.id) }).collect();
        let _ = writeln!(out, "@ {}", on.join("; "));
        let mut last: Option<usize> = None;
        let mut close = false;
        let mut thing = false;
        for (i, line) in r.lines.iter().enumerate() {
            let me = here.iter().position(|x| x.name == line.label);
            let parts = split_sentences(&line.text);
            for (k, s) in parts.iter().enumerate() {
                let mut cues: Vec<String> = vec![];
                let end = i + 1 == r.lines.len() && k + 1 == parts.len();
                let short = s.split_whitespace().count() <= 4;
                if thing {
                    cues.push("-thing".into());
                    thing = false;
                }
                if let Some(m) = me {
                    let (face, pose, other) = act(&line.mood, s, turn);
                    cues.push(format!("{} face={face} pose={pose}", here[m].id));
                    if k == 0 {
                        for o in here.iter().enumerate().filter(|(o, _)| *o != m).map(|x| x.1) {
                            cues.push(format!("{} face={other}", o.id));
                        }
                    }
                    if !chat {
                        // a dry answer is worth a close look
                        if end && short {
                            cues.push(format!("cam zoom=1.55 on={}", here[m].id));
                            close = true;
                        } else if last != Some(m) {
                            if close && turn % 3 == 0 {
                                cues.push("cam reset".into());
                                close = false;
                            } else if turn > 0 {
                                cues.push(format!("cam zoom={} on={}", ["1.24", "1.34"][turn % 2], here[m].id));
                                close = true;
                            }
                        }
                        if let Some(t) = object(s, &shown, v).filter(|_| here.len() == 2 && !s.contains('*')) {
                            cues.push(format!("+{t}#thing c.air float"));
                            shown.insert(t);
                            thing = true;
                        }
                    }
                } else if close {
                    cues.push("cam reset".into());
                    close = false;
                }
                last = me;
                let who = me.map_or(String::new(), |m| format!("<{}> ", here[m].id));
                let cue = if cues.is_empty() { String::new() } else { format!("{{{}}} ", cues.join("; ")) };
                let rest = if chat { "(0.6)" } else if end && short { "(0.7)" } else { "" };
                let _ = writeln!(out, "{who}{cue}{} {rest}", cards(s, "c.top"));
                turn += 1;
            }
            if !chat {
                out.push('\n');
            }
        }
    }
}

fn quiz(out: &mut String, rounds: &[Round], roles: &[Role], title: &str, v: &Words) {
    let topic = object(title, &BTreeSet::new(), v);
    let host = roles.first().map_or("theo", |r| r.spec.as_str());
    let (kind, args) = host.split_once(' ').unwrap_or((host, ""));
    let paper = ["rays color=teal", "dots", "rays color=gold", "tech", "rays color=purple"];
    let mut number = 0;
    let mut turn = 0;
    for (n, r) in rounds.iter().enumerate() {
        let of = |k: &str| r.lines.iter().find(|l| l.label == k).map(|l| l.text.trim().trim_end_matches('.').replace('"', "")).unwrap_or_default();
        let (q, a, b, c) = (of("Q"), of("A"), of("B"), of("C"));
        let cut = if n == 0 { String::new() } else { format!(" cut={}", ["slide", "whip"][n % 2]) };
        let bg = if q.is_empty() && !r.place.is_empty() && !r.place.to_lowercase().contains("quiz") { place(r.place, &r.note.to_lowercase(), None, n, v) } else { paper[n % paper.len()].to_string() };
        let _ = writeln!(out, "\n== {bg}{cut}");
        // what it is about; in a wide video the card needs the room
        let about = object(&q, &BTreeSet::new(), v).or(topic.clone()).map_or(String::new(), |t| {
            // an animal is taller than an icon: bigger, and the answers cover its head
            let size = if t.starts_with("icon:") { 1.5 } else { 1.0 };
            format!("; {t}#topic {}", if q.is_empty() { "c.air s=1.3 float".to_string() } else { format!("r s={size} only=tall") })
        });
        let _ = writeln!(out, "@ {kind}#host {} {args} voice=main face=happy pose=hips{about}", if q.is_empty() { "c" } else { "l" });
        let tell = |out: &mut String, t: &str, turn: &mut usize| {
            for s in split_sentences(t) {
                let (face, pose, _) = act("", &s, *turn);
                *turn += 1;
                // the voice must hear where a sentence ends
                let end = if s.ends_with(|c: char| c.is_alphanumeric()) { "." } else { "" };
                let _ = writeln!(out, "<host> {{host face={face} pose={pose}}} {}{end}", cards(&s, "c.top"));
            }
        };
        if q.is_empty() || a.is_empty() || b.is_empty() {
            for l in &r.lines {
                tell(out, &l.text, &mut turn);
            }
            continue;
        }
        number += 1;
        for l in r.lines.iter().take_while(|l| l.label != "Q") {
            tell(out, &l.text, &mut turn);
        }
        let answers: Vec<&String> = [&a, &b, &c].into_iter().filter(|x| !x.is_empty()).collect();
        let args: String = answers.iter().enumerate().map(|(i, t)| format!(" {}=\"{t}\"", ["a", "b", "c"][i])).collect();
        let _ = writeln!(out, "<host> {{+quiz#q c.top n={number} q=\"{q}\"{args}; host face=sus pose=pointup}} {q}{}", if q.ends_with('?') { "" } else { "?" });
        let last = answers.len() - 1;
        let read: Vec<String> = answers.iter().enumerate().map(|(i, t)| format!("{{q opt={}; !tick}} {}{t}{}", i + 1, if i == last { "Or " } else { "" }, if i == last { "?" } else { "," })).collect();
        let _ = writeln!(out, "<host> {}", read.join(" "));
        let _ = writeln!(out, "{{q go=3; host face=sus pose=think}} (3.1)\n");
        let right = of("ANSWER").to_uppercase();
        let i = right.chars().next().and_then(|c| "ABC".find(c)).filter(|_| right.len() <= 2 || !right.chars().nth(1).is_some_and(char::is_alphabetic)).or_else(|| answers.iter().position(|t| right.contains(&t.to_uppercase()))).unwrap_or(0).min(last);
        let _ = writeln!(out, "<host> {{q show={}; !ding; host face=grin pose=cheer}} {}!", i + 1, answers[i].trim_end_matches(['.', '!']));
        tell(out, &of("WHY"), &mut turn);
        for l in r.lines.iter().skip_while(|l| l.label != "WHY").skip(1) {
            tell(out, &l.text, &mut turn);
        }
    }
}

fn photos(out: &mut String, rounds: &[Round], v: &Words, pictures: &[Option<Shown>]) {
    // no free picture was found: another one of the same story, but never the
    // same twice in a row
    let mut pictures = pictures.to_vec();
    let near = |p: &[Option<Shown>], i: usize, file: &str| [i.wrapping_sub(1), i + 1].iter().any(|k| p.get(*k).is_some_and(|x| x.as_ref().is_some_and(|x| x.file == file)));
    for i in 0..pictures.len() {
        if pictures[i].is_none() {
            pictures[i] = pictures.iter().flatten().find(|p| !near(&pictures, i, &p.file)).cloned();
        }
    }
    let mut next = pictures.iter();
    let all = spoken(rounds);
    let mut last_year = String::new();
    for (n, r) in rounds.iter().enumerate() {
        let cut = if n == 0 { String::new() } else { format!(" cut={}", ["cut", "slide", "iris"][n % 3]) };
        let shown = if r.place.to_lowercase().starts_with("photo") { next.next().cloned().flatten() } else { None };
        match &shown {
            Some(p) => frame(out, p, n, &cut),
            // not one picture was found: a drawn place
            None => {
                let _ = writeln!(out, "\n== {}{cut}\n@ you#a l face=neutral pose=present", place(r.place.trim_start_matches("photo").trim_start_matches(':'), &all, None, n, v));
            }
        }
        let all: Vec<String> = r.lines.iter().flat_map(|l| split_sentences(&l.text)).collect();
        said(out, n, shown.is_some(), &all, &mut last_year);
    }
}

/// The sentences of a scene with a picture: every one looks at another part of it.
fn said(out: &mut String, n: usize, shown: bool, sentences: &[String], last_year: &mut String) {
    for (k, s) in sentences.iter().enumerate() {
        let year = s.split_whitespace().map(bare).find(|w| w.len() == 4 && w.parse::<u32>().is_ok_and(|y| (1000..2100).contains(&y)));
        let mut cues = vec![];
        if let Some(y) = year.filter(|y| y != last_year && !s.contains('*')) {
            cues.push(format!("+year#year c.top text={y}"));
            *last_year = y;
        }
        if shown && k > 0 {
            cues.push(if k % 2 == 1 { format!("cam zoom=1.{}", 16 + n % 3 * 5) } else { "cam reset".into() });
        }
        let cue = if cues.is_empty() { String::new() } else { format!("{{{}}} ", cues.join("; ")) };
        let _ = writeln!(out, "{cue}{}", cards(s, "c.top"));
    }
}

/// A real picture in the middle of a drawn story.
pub(crate) fn picture(out: &mut String, p: &Shown, n: usize, cut: &str, sentences: &[String], last_year: &mut String) {
    let cut = if cut.is_empty() { String::new() } else { format!(" cut={cut}") };
    frame(out, p, n, &cut);
    said(out, n, true, sentences, last_year);
}

fn frame(out: &mut String, p: &Shown, n: usize, cut: &str) {
    let _ = writeln!(out, "\n== photo file=\"{}\" credit=\"{}\" move={}{cut}", p.file, p.credit.replace('"', "'"), ["in", "left", "out", "right"][n % 4]);
}

/// The searches for real pictures an outline asks for, in order.
pub fn wanted_pictures(outline: &str) -> Vec<String> {
    let all = rounds(outline, &[]);
    all.iter().filter(|r| r.place.to_lowercase().starts_with("photo")).map(|r| r.place.split_once(':').map_or("", |x| x.1).trim().to_string()).collect()
}

/// The names in the header, in capitals.
fn names(outline: &str) -> Vec<String> {
    get(outline, "who").split('|').map(|p| p.split(['=', ',']).next().unwrap_or("").trim().trim_matches('*').to_uppercase()).filter(|n| !n.is_empty()).collect()
}

/// The names in an outline that speak, for the check of a draft.
pub fn speakers(outline: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for r in rounds(outline, &names(outline)) {
        for l in r.lines {
            if !l.label.is_empty() && !v.contains(&l.label) {
                v.push(l.label);
            }
        }
    }
    v
}

/// What is spoken in an outline, without names, moods and answers.
pub fn plain_text(outline: &str) -> String {
    spoken(&rounds(outline, &names(outline)).into_iter().map(|r| Round { lines: r.lines.into_iter().filter(|l| !matches!(l.label.as_str(), "POINT" | "ANSWER")).collect(), ..r }).collect::<Vec<_>>())
}

/// How many scenes an outline has.
pub fn count(outline: &str) -> usize {
    rounds(outline, &[]).len()
}

/// The words of a talk or a comparison, to direct them again (see stage::again).
pub fn again(old: &Script, shared: &BTreeMap<String, (String, Args)>) -> String {
    let mut who: Vec<(String, String)> = vec![];
    let mut scenes = vec![];
    for x in old.scenes.iter().filter(|x| x.include.is_empty() && x.lines.iter().any(|l| !l.words.is_empty())) {
        for c in crate::edit::cues(x) {
            let Cue::Enter { id, kind, args } = c else { continue };
            let alive = kind == "person" || ANIMALS.contains(&kind.as_str()) || old.cast.contains_key(kind) || shared.contains_key(kind);
            if alive && !who.iter().any(|w| w.0 == *id) {
                let look: String = args.iter().filter(|(k, _)| !["face", "pose", "at", "to", "talk", "flip"].contains(&k.as_str())).map(|(k, v)| if v == "1" { format!(" {k}") } else { format!(" {k}={v}") }).collect();
                who.push((id.clone(), format!("{kind}{look}")));
            }
        }
        let place = match x.bg.as_str() {
            "split" => format!("{} / {}", x.args.get("left").map_or("paper", String::as_str), x.args.get("right").map_or("paper", String::as_str)),
            "chat" => "chat".into(),
            bg => ["style", "era", "color"].iter().filter_map(|k| x.args.get(*k).map(|v| format!(" {k}={v}"))).fold(bg.to_string(), |a, b| a + &b),
        };
        let lines: Vec<String> = x.lines.iter().map(|l| if l.who.is_empty() { format!("NARRATOR: {}", l.caption_text()) } else { format!("{}: {}", l.who.to_uppercase(), l.caption_text()) }).collect();
        scenes.push(format!("[{place}]\n{}", lines.join("\n")));
    }
    let who: Vec<String> = who.into_iter().map(|(id, spec)| format!("{}=={spec}", id.to_uppercase())).collect();
    format!("title: {}\nwho: {}\n---\n{}\n", old.get("title"), who.join(" | "), scenes.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{parse, print};

    fn with<T>(f: impl FnOnce(&Words) -> T) -> T {
        let set = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        let (actors, cast) = (set(&["person", "cat", "dog", "icon:suitcase", "icon:pizza"]), set(&["leo", "mia", "zoe", "dan", "theo", "grandma", "clerk", "you"]));
        let backgrounds = set(&["room", "split", "chat", "paper", "photo", "rays", "dots", "city"]);
        f(&Words { actors: &actors, backgrounds: &backgrounds, cast: &cast })
    }

    #[test]
    fn two_sides_speak_with_their_own_voice() {
        let o = "title: Packing\nthumb: HIM|HER\nwho: HIM = man | HER = woman\n---\n[bedroom] Packing\nNARRATOR: One weekend.\nHIM (smug): Two shirts and a suitcase.\nHER (worried): Nine outfits.\nPOINT: HIM\n\n[kitchen] Leaving\nHER: Ready!\n";
        let t = with(|v| play("versus", o, v, &[], &[])).unwrap();
        let s = parse(&t).unwrap();
        assert_eq!(s.scenes.len(), 2);
        assert_eq!(s.scenes[0].bg, "split");
        assert_eq!(s.scenes[0].args["left"], "room style=bedroom furnished=1");
        assert_eq!(s.scenes[1].args["score"], "1-0");
        let who: Vec<&str> = s.scenes[0].lines.iter().map(|l| l.who.as_str()).collect();
        assert_eq!(who, ["", "him", "her"]);
        assert!(t.contains("leo#him l") && t.contains("mia#her r") && t.contains("+icon:suitcase"));
        assert!(!s.meta.contains_key("who"));
        assert_eq!(parse(&print(&s)).unwrap().scenes[0].lines, s.scenes[0].lines);
    }
    #[test]
    fn a_chat_shows_the_phone_and_a_talk_a_place() {
        let o = "title: Dinner\nwho: MOM = grandma | DAN = young man\n---\n[chat]\nMOM: Did you eat?\nDAN: Yes.\n\n[kitchen]\nNARRATOR: He had not.\n";
        let s = parse(&with(|v| play("chat", o, v, &[], &[])).unwrap()).unwrap();
        assert_eq!((s.scenes[0].bg.as_str(), s.scenes[1].bg.as_str()), ("chat", "room"));
        assert_eq!((s.scenes[0].args["me"].as_str(), s.scenes[0].args["title"].as_str()), ("dan", "MOM"));
        let s = parse(&with(|v| play("talk", o, v, &[], &[])).unwrap()).unwrap();
        assert_ne!(s.scenes[0].bg, "chat");
    }
    #[test]
    fn a_question_has_time_and_the_right_answer() {
        let o = "title: Quiz\n---\n[quiz]\nQ: Which animal cannot jump?\nA: Kangaroo\nB: Elephant\nC: Cat\nANSWER: B\nWHY: It keeps a foot on the ground.\n";
        let t = with(|v| play("quiz", o, v, &[], &[])).unwrap();
        let s = parse(&t).unwrap();
        assert!(t.contains("q show=2") && t.contains("go=3"));
        assert!(s.scenes[0].lines[1].pause > 3.0);
        assert!(s.narration().contains("Elephant! It keeps a foot"), "{}", s.narration());
    }
    #[test]
    fn a_missing_picture_becomes_a_drawn_place() {
        let o = "title: X\n---\n[photo: old bridge 1890]\nIn 1890 there was a bridge.\n\n[photo: moon]\nThen the moon.\n";
        assert_eq!(wanted_pictures(o), ["old bridge 1890", "moon"]);
        let pics = [Some(Shown { file: "a.jpg".into(), credit: "Somebody".into() }), None];
        let s = parse(&with(|v| play("photos", o, v, &[], &pics)).unwrap()).unwrap();
        assert_eq!(s.scenes[0].bg, "photo");
        assert_ne!(s.scenes[1].bg, "photo");
    }
    #[test]
    fn a_talk_can_be_directed_again() {
        let o = "title: T\nwho: MIA = woman | DAN = man\n---\n[kitchen]\nMIA (angry): Who ate the pizza?\nDAN: What pizza?\n";
        with(|v| {
            let s = parse(&play("talk", o, v, &[], &[]).unwrap()).unwrap();
            let t = parse(&play("talk", &again(&s, &[("mia".to_string(), ("person".to_string(), Args::new())), ("dan".to_string(), ("person".to_string(), Args::new()))].into()), v, &[], &[]).unwrap()).unwrap();
            assert_eq!(s.narration(), t.narration());
            assert_eq!(s.scenes[0].bg, t.scenes[0].bg);
            assert_eq!(t.scenes[0].lines[1].who, "dan");
        });
    }
}
