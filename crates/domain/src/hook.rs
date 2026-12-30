//! What makes somebody stop, click and stay: the title, the big words in the thumbnail, and the first
//! ten seconds, which people who make videos call the hook. Nine of ten views are won or lost there.
//! The user decides for every video whether it has a hook; the header of a script that begins
//! calmly says "hook: no".
use crate::kind::Kind;
use crate::review::plain;
use crate::script::Script;
use serde::{Deserialize, Serialize};

/// This long is the hook, and so many words are said in it.
pub const SECONDS: f32 = 10.0;
pub const WORDS: usize = 28;
/// The title of a video on a phone; what is longer is cut.
pub const TITLE: usize = 60;

/// The user wanted no hook.
pub fn calm(s: &Script) -> bool {
    s.get("hook") == "no"
}

/// Survival: something can be lost, or somebody has to get away.
const DANGER: &[&str] = &[
    "war", "wars", "fire", "flood", "flooded", "alive", "stuck", "lost", "lose", "loses", "losing", "save", "saved", "saves", "saving", "sank", "sink", "sinks", "sinking", "sunk", "burn", "burns", "burning", "burned",
    "shoot", "shoots", "shooting", "gun", "guns", "bomb", "bombs", "bitten", "shark", "sharks", "risk", "risked", "warned", "warning", "froze", "frozen", "freezing", "chased", "hunted", "fight", "fights", "fought", "wreck", "wrecked", "poison", "poisoned", "siege", "stranded",
];
const DANGERS: &[&str] = &["surviv", "escap", "trapp", "attack", "battl", "danger", "deadl", "doom", "disaster", "emergenc", "panic", "rescu", "storm", "explo", "collaps", "crash", "drown", "starv", "countdown", "erupt", "invad", "invasion", "shipwreck"];
/// Urgency alone: two of these are as good as one danger.
const HURRY: &[&str] = &[
    "last", "left", "only", "never", "nobody", "against", "before", "until", "alone", "without", "almost", "nearly", "impossible", "stop", "stops", "stopped", "wrong", "gone", "run", "runs", "running", "ran", "end", "ends", "ended",
    "broke", "breaks", "broken", "fell", "falls", "falling", "banned", "must", "now", "late", "chance", "vs", "versus", "vanished", "disappeared",
];
const DEAD_ENDS: &[[&str; 2]] = &[["no", "way"], ["way", "out"], ["no", "chance"], ["no", "time"], ["no", "help"], ["no", "exit"], ["too", "late"]];
const TIMES: &[&str] = &["second", "seconds", "minute", "minutes", "hour", "hours", "day", "days", "night", "nights", "mile", "miles"];

/// Is there survival or urgency in these words? It does not say whether they are good.
pub fn urgent(text: &str) -> bool {
    let w = plain(text);
    // plain() writes "nine" as 9
    let number = |t: &str| t.parse::<f32>().is_ok();
    let danger = w.iter().any(|x| DANGER.contains(&x.as_str()) || DANGERS.iter().any(|d| x.starts_with(d)));
    // "9 minutes left": so little time
    let clock = w.windows(2).any(|x| number(&x[0]) && TIMES.contains(&x[1].as_str()));
    let hurry = w.iter().filter(|x| HURRY.contains(&x.as_str())).collect::<std::collections::BTreeSet<_>>().len();
    let end = w.windows(2).any(|x| DEAD_ENDS.iter().any(|d| x == d));
    danger || clock || end || hurry > 1
}

/// Do the words of the first ten seconds hold somebody?
pub fn holds(sentences: &[String]) -> bool {
    urgent(&sentences.join(" ").split_whitespace().take(WORDS).collect::<Vec<_>>().join(" "))
}

/// Death sells no ads, and a title that shouts it is hidden from many people.
const NOT_IN_TITLES: &[&str] = &["dead", "die", "dies", "died", "death", "deaths", "kill", "kills", "killed", "killing", "murder", "murdered", "corpse", "corpses", "blood", "bloody", "suicide", "massacre", "naked", "nude"];

/// A title and the words of the thumbnail that belongs to it: "WE LOST|TO BIRDS".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Pitch {
    pub title: String,
    pub thumb: String,
}

impl Pitch {
    pub fn of(title: &str, thumb: &str) -> Self {
        // '2.5 "WHY?|THE TRUTH"': the moment stays where it is
        let words = thumb.split_once('"').map_or(thumb, |t| t.1).trim_end_matches('"');
        Self { title: title.trim().into(), thumb: words.trim().into() }
    }
    pub fn urgent(&self) -> bool {
        urgent(&format!("{} {}", self.title, self.thumb.replace('|', " ")))
    }
    /// Short enough to be read at once, and nothing in it that costs the ads.
    pub fn fits(&self) -> bool {
        let parts: Vec<&str> = self.thumb.split('|').map(str::trim).collect();
        let n = self.title.split_whitespace().count();
        n > 1
            && self.title.chars().count() <= TITLE
            && !self.title.contains(['|', '{', '}', '"'])
            // nobody trusts a title that shouts
            && self.title.chars().any(char::is_lowercase)
            && parts.len() < 3
            && parts.iter().all(|p| !p.is_empty() && p.chars().count() < 25 && p.split_whitespace().count() < 5)
            && !plain(&format!("{} {}", self.title, self.thumb.replace('|', " "))).iter().any(|w| NOT_IN_TITLES.contains(&w.as_str()))
    }
    /// Every number in it is a number of the story.
    pub fn honest(&self, story: &str) -> bool {
        let known = plain(story);
        // "One last chance" counts nothing
        plain(&format!("{} {}", self.title, self.thumb.replace('|', " "))).iter().all(|w| w == "1" || w.parse::<f32>().is_err() || known.contains(w))
    }
    /// Puts it into the header of a script. The moment of the thumbnail stays.
    pub fn put(&self, s: &mut Script) {
        let old = s.get("thumb").trim();
        let at = old.split_once(' ').filter(|x| x.1.trim_start().starts_with('"')).map_or("auto", |x| x.0).to_string();
        s.meta.insert("title".into(), self.title.clone());
        s.meta.insert("thumb".into(), format!("{at} \"{}\"", self.thumb));
    }
}

/// Where everything in the story has to come from.
pub fn from(kind: &Kind) -> &'static str {
    if kind.fun() { "in this story" } else { "in the FACTS" }
}

/// What the writer hears about the beginning of a video.
pub fn ask(kind: &Kind) -> String {
    let opens = kind.opens();
    if kind.goes_on() {
        return "HOW THIS PART BEGINS: in the middle of the story, because the viewer has seen the parts before it. This takes the place of everything above about a hook, about scene 1 and about the first sentence. Sentence 1 tells what happens next. No greeting, no new introduction, no question to the viewer, and nothing that was told already.\n".into();
    }
    if kind.calm {
        let own = if opens.is_empty() { String::new() } else { format!("Sentence 1 still starts with \"{opens}\", because every video of this kind does.\n") };
        return format!("HOW THIS ONE BEGINS: calmly, without a hook. This takes the place of everything above about a hook and about the first sentence. Begin where the story begins: the place, the time, the person, and then one thing after the other, in the order in which it happened. No question to the viewer, no promise, and nothing from later in the story.\n{own}");
    }
    let mut t = format!(
        "THE HOOK. Nine of ten people decide in the first {SECONDS:.0} seconds whether they stay. That is the first {WORDS} words, and every one of them must earn its place:\n- Sentence 1 throws us into the most dangerous or the strangest moment of the whole story, as if it happened right now. At most 12 words, no greeting, no background.\n- Sentence 2 says what is at stake: what somebody loses if this goes wrong, or how little time, money or luck is left.\n"
    );
    if !opens.is_empty() {
        t += &format!("- Sentence 1 starts with \"{opens}\", because every video of this kind does: we wake up in the middle of that moment.\n");
    }
    if kind.words.1 > 110 {
        t += "- Sentence 3 opens a question that only the end of the video answers. Do not answer it before.\n- Only then go back and tell how it came to this.\n";
    }
    if !matches!(kind.play.as_str(), "story" | "photos") {
        t += "- Keep the form of above: whoever speaks first says it, in the middle of the trouble.\n";
    }
    t + &format!("All of it must really be {}. A small everyday story has a small danger, told as if the world were ending.\n", from(kind))
}

/// What the writer hears about the title and the thumbnail. "from": where the danger has to be.
pub fn ask_title(from: &str) -> String {
    format!(
        "THE TITLE AND THE THUMB decide whether anybody clicks. Both must feel like survival and urgency:\n- Who has to survive, escape or save something, against what, and how little is left: seconds, miles, one last chance.\n- Strong, simple words, and the most frightening number of the story if it has one. The feeling, from other stories: \"9 Minutes to Save the Dinner\", \"One Boat Against 40 Storms\", \"9 MINUTES|LEFT\", \"70 MILES|TO GO\".\n- The thumb says something else than the title, and one look is enough to read it.\n- The danger must really be {from}; never promise what does not come, and do not tell how it ends. No death, no blood.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survival_and_urgency_can_be_seen() {
        for yes in ["The War Australia Lost to Birds", "9 Minutes to Save the Dinner", "He Had Nine Minutes", "The Last Man Left", "Nobody Could Stop It", "They Escaped at Night", "NO WAY OUT", "Too Late", "NO WAY OUT BEFORE THE STORM"] {
            assert!(urgent(yes), "{yes}");
        }
        for no in ["The Alarm Clock Was a Person", "8 Jobs Nobody Has Today 8 WORST JOBS IN HISTORY", "5 Inventions Nobody Planned", "How He Packs", "Why Paris Gets Sunsets at 10 PM", "", "A Warm Day in Rome"] {
            assert!(!urgent(no), "{no}");
        }
        // only the first ten seconds count
        let s = |t: &str| t.split_inclusive('.').map(|x| x.trim().to_string()).collect::<Vec<_>>();
        assert!(holds(&s("Birds came. The army lost a war.")));
        assert!(!holds(&s(&format!("{} The army lost a war.", "Birds came to the farm.".repeat(6)))));
    }

    #[test]
    fn a_title_that_costs_the_ads_does_not_fit() {
        let p = |t: &str, w: &str| Pitch::of(t, w).fits();
        assert!(p("One Town Against 20,000 Birds", "WE LOST|TO BIRDS") && p("Two words", "HELP"));
        for (t, w) in [("The King Is Dead", "RUN|NOW"), ("One", "RUN|NOW"), ("RUN FOR IT", "RUN|NOW"), ("Two words", ""), ("Two words", "A|"), ("Two words", "A|B|C"), ("30,000 People | 16 Toilets", "RUN|NOW"), ("Two words", "ONE TWO THREE FOUR FIVE"), (&"long ".repeat(13), "A|B")] {
            assert!(!p(t, w), "{t} {w}");
        }
    }

    #[test]
    fn a_title_invents_no_numbers() {
        let story = "The army sent two guns and 10,000 bullets. It had nine days.";
        let p = |t: &str, w: &str| Pitch::of(t, w).honest(story);
        assert!(p("9 Days Against the Birds", "2 GUNS|10,000 BULLETS") && p("One Last Chance", "NINE DAYS"));
        assert!(!p("9 Minutes Left", "3 GUNS") && !p("Eleven Hours Left", "RUN|NOW"));
    }

    #[test]
    fn the_moment_of_the_thumbnail_stays() {
        for (old, new) in [("2.5 \"WHY?|THE TRUTH\"", "2.5 \"RUN|NOW\""), ("auto \"A|B\"", "auto \"RUN|NOW\""), ("20 YEARS|LEFT", "auto \"RUN|NOW\""), ("", "auto \"RUN|NOW\"")] {
            let mut s = Script::default();
            s.meta.insert("thumb".into(), old.into());
            Pitch { title: "One Way Out".into(), thumb: "RUN|NOW".into() }.put(&mut s);
            assert_eq!((s.get("title"), s.get("thumb")), ("One Way Out", new));
        }
        assert_eq!(Pitch::of("T", "2.5 \"WHY?|THE TRUTH\"").thumb, "WHY?|THE TRUTH");
        assert_eq!(Pitch::of("T", "20 YEARS|LEFT").thumb, "20 YEARS|LEFT");
    }

    #[test]
    fn the_user_decides_about_the_hook() {
        let k = Kind::default();
        assert!(ask(&k).contains("THE HOOK") && ask(&k).contains("only the end of the video answers") && ask(&k).contains("in the FACTS"));
        let quick = crate::length::quick(&k);
        assert!(!ask(&quick).contains("Sentence 3"), "ten seconds are half of a very short one");
        let calm = ask(&k.clone().calm(true));
        assert!(calm.contains("without a hook") && !calm.contains("THE HOOK"));
        assert!(ask_title(from(&k)).contains("survival and urgency"));
        let you = Kind { id: "you-are-there".into(), ..Default::default() };
        assert!([you.clone(), you.calm(true)].iter().all(|k| ask(k).contains("starts with \"You wake up\"")) && !ask(&k).contains("wake up"));
    }
}
