//! How a sentence is said. A mood stands before it in the script and a word that matters has a
//! mark: "(sad) The dog ^never came back." The voice acts it; people see it and can change it.
//! [direct] finds both in the story itself: no writer is asked, and the same story always gets the
//! same direction.
use crate::script::{Cue, Line, SceneSrc, Script};

/// The word in the script, its name for people, and when to use it.
pub const MOODS: &[(&str, &str, &str)] = &[
    ("lively", "Storytelling", "told with a natural up and down"),
    ("joy", "Joyful", "good news, something funny"),
    ("excited", "Excited", "action, big numbers, a race"),
    ("wow", "Amazed", "something nobody expects"),
    ("warm", "Warm", "kind, close, thankful"),
    ("sad", "Sad", "a loss, an end, a goodbye"),
    ("serious", "Serious", "danger, death, facts with weight"),
    ("tense", "Tense", "something is about to happen"),
    ("scary", "Horror", "low and slow, for the dark"),
    ("whisper", "Whisper", "a secret"),
    ("afraid", "Afraid", "a trembling voice"),
    ("angry", "Angry", "a quarrel, an order"),
    ("dry", "Dry", "a joke with a straight face"),
    ("curious", "Curious", "a question, a riddle"),
];

pub fn is_mood(id: &str) -> bool {
    MOODS.iter().any(|m| m.0 == id)
}

/// How something is said: a mood of [MOODS] or "", and which words matter, counted from 0.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manner {
    pub mood: String,
    pub stress: Vec<usize>,
}

impl Manner {
    /// Said as the voice says everything.
    pub fn plain(&self) -> bool {
        self.mood.is_empty() && self.stress.is_empty()
    }

    /// For the words that are spoken: a word that is shown as one can be said as several.
    pub fn of(l: &Line) -> Self {
        let (mut n, mut stress) = (0, vec![]);
        for w in &l.words {
            let many = w.say.as_deref().unwrap_or(&w.text).split_whitespace().count();
            if w.stress {
                stress.extend(n..n + many);
            }
            n += many;
        }
        Self { mood: l.mood.clone(), stress }
    }
}

/// What the writer thinks about a sentence: its mood and the one word that matters.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Thought {
    pub text: String,
    pub mood: String,
    pub word: String,
}

/// Words that speak for a mood.
const SIGNS: &[(&str, &[&str])] = &[
    ("joy", &["happy", "happily", "laughed", "laugh", "laughing", "won", "celebrate", "celebrated", "party", "finally", "hero", "saved", "smiled", "wedding", "free", "cheered", "birthday", "delicious", "champion", "lucky", "funny", "danced", "proud"]),
    ("excited", &["ran", "race", "racing", "faster", "fastest", "chase", "chased", "charged", "exploded", "explosion", "million", "millions", "billion", "billions", "huge", "giant", "launch", "launched", "jumped", "record", "rushed", "attack", "attacked", "fired"]),
    ("wow", &["impossible", "incredible", "unbelievable", "miracle", "discovered", "actually", "really", "worked", "invented", "amazing", "extraordinary", "genius", "magic"]),
    ("warm", &["friend", "friends", "together", "home", "mother", "thank", "thanked", "thanks", "gentle", "kind", "kindness", "hug", "hugged", "baby", "remember", "remembered", "care", "loved", "love", "family", "grateful"]),
    ("sad", &["died", "dies", "alone", "lost", "goodbye", "cried", "cry", "tears", "buried", "gone", "grief", "funeral", "empty", "forgotten", "forgot", "orphan", "widow", "sad", "sadly", "lonely", "mourned", "broken", "missed"]),
    ("serious", &["war", "killed", "soldiers", "disease", "plague", "prison", "poison", "starved", "victims", "danger", "dangerous", "disaster", "accident", "warning", "drowned", "dead", "death", "deaths", "murder", "destroyed", "wounded", "slaves"]),
    ("tense", &["waited", "waiting", "silence", "silent", "quiet", "slowly", "behind", "closer", "trapped", "footsteps", "hidden", "storm", "suddenly", "froze", "heard"]),
    ("scary", &["ghost", "ghosts", "blood", "monster", "scream", "screamed", "screaming", "grave", "graves", "haunted", "bones", "skeleton", "corpse", "corpses", "darkness", "shadow", "shadows", "nightmare", "demon", "witch", "curse", "cursed", "coffin", "crawled", "creature", "vanished"]),
    ("whisper", &["whispered", "whisper", "secret", "secretly", "secrets", "shh", "psst", "quietly"]),
    ("afraid", &["afraid", "scared", "terrified", "fear", "feared", "panic", "panicked", "shaking", "trembling", "nervous", "worried", "terror"]),
    ("angry", &["angry", "furious", "shouted", "yelled", "hate", "hated", "liar", "refused", "demanded", "rage", "outraged", "stop", "enough"]),
    ("dry", &["reasonable", "obviously", "apparently", "technically", "officially", "unfortunately", "somehow", "naturally", "paperwork", "budget", "meeting", "committee", "politely", "dignity", "embarrassing", "mistake", "mostly", "complaint", "report"]),
    ("curious", &["wonder", "wondered", "question", "guess", "imagine", "maybe", "mystery", "strange", "weird", "odd", "puzzle"]),
];

/// What a face says about the voice behind it.
const LOOKS: &[(&str, &str)] = &[
    ("happy", "joy"), ("grin", "joy"), ("smug", "dry"), ("proud", "joy"), ("sus", "curious"), ("angry", "angry"), ("yell", "angry"), ("shock", "wow"),
    ("worried", "afraid"), ("sad", "sad"), ("tired", "dry"), ("crazy", "excited"),
];

/// Words that never carry the weight of a sentence.
const SMALL: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "so", "of", "to", "in", "on", "at", "by", "for", "from", "with", "as", "is", "are", "was", "were", "be", "been", "it", "its", "he", "she", "they", "them",
    "his", "her", "their", "him", "you", "your", "i", "we", "us", "our", "my", "me", "that", "this", "these", "those", "there", "had", "has", "have", "did", "do", "does", "would", "could", "will", "can", "then",
    "than", "into", "out", "up", "down", "about", "who", "which", "what", "when", "if", "one", "some", "just", "said", "got", "get", "because",
];
const ABSOLUTE: &[&str] = &["never", "nobody", "nothing", "none", "no", "every", "everyone", "everybody", "all", "only", "always", "ever", "impossible", "zero", "exactly", "first", "last", "most", "worst", "best", "twice", "alive", "still"];
const NUMBERS: &[&str] = &["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "twelve", "twenty", "thirty", "forty", "fifty", "hundred", "thousand", "million", "billion", "half"];

fn bare(w: &str) -> String {
    w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

fn at(mood: &str) -> usize {
    MOODS.iter().position(|m| m.0 == mood).unwrap_or(0)
}

/// Points for every mood.
type Points = [f32; MOODS.len()];

/// Faces in a line: of the one who speaks, or of anybody when the storyteller speaks.
fn faces<'a>(l: &'a Line) -> impl Iterator<Item = &'a str> {
    l.words.iter().flat_map(|w| &w.cues).chain(&l.tail).filter_map(|c| match c {
        Cue::Enter { id, args, .. } | Cue::Change { id, args } if l.who.is_empty() || *id == l.who => args.get("face").map(String::as_str),
        _ => None,
    })
}

fn weigh(l: &Line, dark: bool) -> Points {
    let mut p = [0.0; MOODS.len()];
    let words: Vec<String> = l.words.iter().map(|w| bare(&w.text)).collect();
    for (mood, signs) in SIGNS {
        // one hard word makes no hard story: the war against the birds is funny
        let each = if *mood == "serious" { 0.7 } else { 1.0 };
        p[at(mood)] += each * words.iter().filter(|w| signs.contains(&w.as_str())).count().min(2) as f32;
    }
    // somebody who speaks looks as they sound; the people a storyteller talks about often do not
    let mut seen: Vec<&str> = faces(l).filter_map(|f| LOOKS.iter().find(|x| x.0 == f)).map(|x| x.1).collect();
    seen.sort_unstable();
    seen.dedup();
    for mood in seen {
        p[at(mood)] += if l.who.is_empty() { 0.55 } else { 1.1 };
    }
    let text = l.caption_text();
    let end = text.trim_end_matches(['"', '\u{201d}', ')', '\'']);
    if end.ends_with('?') {
        p[at("curious")] += 1.3;
    } else if end.ends_with('!') {
        p[at(if dark { "angry" } else { "excited" })] += 0.8;
        p[at("joy")] += if dark { 0.0 } else { 0.4 };
    } else if end.ends_with("...") || end.ends_with('\u{2026}') {
        p[at("tense")] += 1.0;
    }
    if dark {
        for (mood, k) in [("joy", 0.4), ("excited", 0.6), ("dry", 0.6)] {
            p[at(mood)] *= k;
        }
        for (mood, more) in [("serious", 0.35), ("tense", 0.3), ("sad", 0.25)] {
            p[at(mood)] += more;
        }
    }
    p
}

/// A scene at night, in a storm, or in which people die.
fn is_dark(sc: &SceneSrc) -> bool {
    let place = std::iter::once(sc.bg.as_str()).chain(sc.args.iter().flat_map(|(k, v)| [k.as_str(), v.as_str()]));
    let night = place.flat_map(|p| p.split(' ')).any(|p| ["storm", "graveyard", "cave", "dungeon", "cell", "haunted", "crypt"].contains(&p));
    let grim = sc.lines.iter().flat_map(|l| &l.words).filter(|w| SIGNS.iter().any(|(m, s)| ["serious", "scary"].contains(m) && s.contains(&bare(&w.text).as_str()))).count();
    night || grim > 1
}

/// The mood with the most points, if it is clear enough.
fn clear(p: &Points) -> Option<&'static str> {
    let best = (0..p.len()).max_by(|a, b| p[*a].total_cmp(&p[*b]).then(b.cmp(a)))?;
    (p[best] >= 1.0).then(|| MOODS[best].0)
}

/// The words that matter: one, or two in a long sentence that are not neighbours.
fn heavy(l: &Line, mood: &str) -> Vec<usize> {
    let signs = SIGNS.iter().find(|s| s.0 == mood).map_or(&[][..], |s| s.1);
    let cards: Vec<String> = l.words.iter().flat_map(|w| &w.cues).chain(&l.tail).filter_map(|c| match c {
        Cue::Enter { kind, args, .. } if kind == "text" => args.get("text"),
        _ => None,
    }).flat_map(|t| t.split_whitespace().map(bare)).collect();
    let words: Vec<String> = l.words.iter().map(|w| bare(&w.text)).collect();
    let last = words.iter().rposition(|w| !w.is_empty() && !SMALL.contains(&w.as_str()));
    let mut points: Vec<(usize, f32)> = words.iter().enumerate().filter(|(_, w)| !w.is_empty()).map(|(i, w)| {
        let is = |list: &[&str]| list.contains(&w.as_str());
        let mut p = 0.0;
        if is(ABSOLUTE) {
            p += 1.2;
        }
        if w.chars().any(|c| c.is_ascii_digit()) || is(NUMBERS) {
            p += 1.0;
        }
        if is(signs) {
            p += 1.0;
        }
        if cards.contains(w) && !is(SMALL) {
            p += 1.0;
        }
        if last == Some(i) {
            p += 0.6;
        }
        // "but the birds": what comes after it is the news
        if i > 0 && ["not", "but"].contains(&words[i - 1].as_str()) && !is(SMALL) {
            p += 0.5;
        }
        (i, p)
    }).filter(|x| x.1 >= 1.0).collect();
    // of two that are worth the same the later one: people listen to the end
    points.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.0.cmp(&a.0)));
    let mut out: Vec<usize> = vec![];
    for (i, _) in points {
        if out.len() < if words.len() > 9 { 2 } else { 1 } && out.iter().all(|o| o.abs_diff(i) > 2) {
            out.push(i);
        }
    }
    out.sort_unstable();
    out
}

fn letters(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Gives every line a mood and the words that matter, from the words, the faces, the place and what
/// was said before. "thoughts" of a writer come first, in the order of the story. A line that has
/// a mood or a mark already keeps both.
pub fn direct(s: &mut Script, thoughts: &[Thought]) {
    let thoughts: Vec<(String, &Thought)> = thoughts.iter().map(|t| (letters(&t.text), t)).collect();
    let (mut next, mut hook) = (0, true);
    for sc in &mut s.scenes {
        let dark = is_dark(sc);
        let mut before: Option<(String, Points)> = None;
        let mut long = 0;
        for l in &mut sc.lines {
            let text = letters(&l.caption_text());
            if text.is_empty() {
                continue;
            }
            // the writer reads sentences; a line can be half of one
            let thought = thoughts.iter().enumerate().skip(next).take(6).find(|(_, t)| !t.0.is_empty() && (t.0.contains(&text) || text.contains(&t.0)));
            if let Some((i, _)) = thought {
                next = i;
            }
            let thought = thought.map(|x| x.1.1);
            let mut p = weigh(l, dark);
            if std::mem::take(&mut hook) {
                for m in ["excited", "wow", "curious"] {
                    p[at(m)] += 0.5;
                }
            }
            // "So they asked for something reasonable. Machine guns.": few words after many are the joke
            let words = l.words.len();
            if !dark && words <= 3 && long > 7 && l.who.is_empty() {
                p[at("dry")] += 0.8;
            }
            long = words;
            // a feeling does not end with the sentence
            if let Some((_, old)) = before.as_ref().filter(|b| b.0 == l.who) {
                p.iter_mut().zip(old).for_each(|(p, old)| *p += 0.3 * old.min(2.0));
            }
            let marked = !l.mood.is_empty() || l.words.iter().any(|w| w.stress);
            if !marked {
                let mood = thought.map(|t| t.mood.as_str()).filter(|m| is_mood(m)).or_else(|| clear(&p)).unwrap_or("lively");
                let word = thought.map(|t| bare(&t.word)).filter(|w| !w.is_empty()).and_then(|w| l.words.iter().rposition(|x| bare(&x.text) == w));
                let words = word.map_or_else(|| heavy(l, mood), |w| vec![w]);
                l.mood = mood.into();
                for i in words {
                    l.words[i].stress = true;
                }
            }
            before = Some((l.who.clone(), p));
        }
    }
}

/// The voice reads again as if nobody had told it anything.
pub fn undirected(s: &mut Script) {
    for l in s.scenes.iter_mut().flat_map(|x| &mut x.lines) {
        l.mood.clear();
        l.words.iter_mut().for_each(|w| w.stress = false);
    }
}

/// Does anybody act in this script?
pub fn is_directed(s: &Script) -> bool {
    s.scenes.iter().flat_map(|x| &x.lines).any(|l| !l.mood.is_empty() || l.words.iter().any(|w| w.stress))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{parse, print};

    fn story(body: &str) -> Script {
        let mut s = parse(&format!("title: T\n---\n{body}")).unwrap();
        direct(&mut s, &[]);
        s
    }

    fn moods(s: &Script) -> Vec<&str> {
        s.scenes.iter().flat_map(|x| &x.lines).map(|l| l.mood.as_str()).collect()
    }

    #[test]
    fn the_voice_feels_what_happens() {
        let s = story("== street\nIn 1932, Australia went to war with birds.\nThe dog waited alone at the empty station.\nHe never came back.\n\n== cave\nSomething crawled out of the darkness.\nWho was there?\n\n== farm\nThey ran faster than a million soldiers!\nTechnically, that was a mistake.\nPeople ate bread.\n");
        assert_eq!(moods(&s), ["lively", "sad", "lively", "scary", "curious", "excited", "dry", "lively"]);
        assert_eq!(story("== street\nGoodbye, she cried.\nHe was gone, alone.\nThe door was open.\n").scenes[0].lines[2].mood, "lively", "a feeling ends when nothing feeds it");
    }

    #[test]
    fn the_word_that_matters_gets_the_weight() {
        let s = story("== street\nHe never came back.\nThey paid 9 dollars for a rat, and nobody in the whole town asked why.\nPeople ate bread.\n");
        let text = print(&s);
        for part in ["He ^never came back.", "^9 dollars for a rat, and ^nobody in the", "People ate bread."] {
            assert!(text.contains(part), "{part}: {text}");
        }
    }

    #[test]
    fn a_joke_is_told_with_a_straight_face() {
        let s = story("== farm\nSo the farmers asked the government for something reasonable.\nMachine guns.\nPeople ate bread and butter.\n");
        assert_eq!(moods(&s), ["dry", "dry", "lively"]);
    }

    #[test]
    fn people_sound_as_they_look() {
        let s = story("== street\n@ mia l; dan r\n<mia> {mia face=angry; dan face=sad} Give me the keys.\n<dan> {dan face=worried} Which keys do you mean, darling.\n");
        assert_eq!(moods(&s), ["angry", "afraid"]);
    }

    #[test]
    fn the_writer_and_the_user_know_better() {
        let mut s = parse("title: T\n---\n== street\nThe birds won.\n(angry) The king died alone.\nIt was a long and very cold winter.\n").unwrap();
        let thought = |text: &str, mood: &str, word: &str| Thought { text: text.into(), mood: mood.into(), word: word.into() };
        direct(&mut s, &[thought("The birds *WON*.", "dry", "Won."), thought("The king died alone.", "sad", "alone"), thought("It was a long and very cold winter.", "blue", "summer")]);
        assert_eq!(moods(&s), ["dry", "angry", "lively"]);
        assert!(print(&s).contains("(dry) The birds ^won.") && print(&s).contains("(angry) The king died alone."), "{}", print(&s));
        undirected(&mut s);
        assert!(!is_directed(&s) && !print(&s).contains(['^', '(']));
    }

    #[test]
    fn a_word_said_as_two_has_the_weight_of_both() {
        let s = parse("title: T\n---\n== street\n(sad) The ^Nobel~no_bell ^prize.\n").unwrap();
        assert_eq!(Manner::of(&s.scenes[0].lines[0]), Manner { mood: "sad".into(), stress: vec![1, 2, 3] });
    }
}
