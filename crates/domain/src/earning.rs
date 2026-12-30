//! Will a video earn money? What code can see of the payment rules of YouTube,
//! TikTok and Meta (read in December 2026; docs/EARNING.md has the sources).
//! It is a help, not a promise: people at the platforms decide.
use crate::channel::Channel;
use crate::kind::Kind;
use crate::review::plain;
use crate::script::Script;
use crate::teaser::is_teaser;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub ok: bool,
    pub text: String,
    /// The rule behind it, in plain words.
    pub why: String,
}

/// Another video of the same channel.
#[derive(Debug, Clone, Default)]
pub struct Other {
    pub title: String,
    pub words: String,
    pub kind: String,
    pub style: String,
}

/// Every run of four words.
fn runs(t: &str) -> BTreeSet<String> {
    let w = plain(t);
    w.windows(4).map(|x| x.join(" ")).collect()
}

/// How much of the shorter text is also in the other one, 0-1.
pub fn alike(a: &str, b: &str) -> f32 {
    let (a, b) = (runs(a), runs(b));
    let least = a.len().min(b.len());
    if least < 12 { 0.0 } else { a.intersection(&b).count() as f32 / least as f32 }
}

const GROUPS: &[&str] = &["women", "woman", "girls", "girl", "men", "man", "boys", "boy", "wives", "husbands", "blondes", "asians", "blacks", "whites", "muslims", "christians", "jews", "gays", "immigrants", "foreigners", "americans", "australians"];
const INSULTS: &[&str] = &["stupid", "dumb", "ugly", "fat", "useless", "hysterical", "trash", "idiots", "worthless", "inferior", "psycho", "bimbo", "loser", "losers", "whore", "slut"];
const ROUGH: &[&str] = &["fuck", "fucking", "shit", "bitch", "bastard", "asshole", "dick", "porn", "sex", "sexy", "rape", "suicide", "cocaine", "heroin", "meth", "gore"];
const ADVICE: &[&str] = &["symptoms", "diagnosis", "diagnose", "cure", "dose", "medication", "vaccine", "invest", "investing", "investment", "stocks", "crypto", "bitcoin", "mortgage", "lawsuit", "election", "vote", "voters", "abortion"];

/// A joke that puts a whole group down, in the sentence where it happens.
pub fn unkind(text: &str) -> Option<String> {
    text.split_inclusive(['.', '!', '?']).find_map(|s| {
        let w = plain(s);
        let has = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
        (has(GROUPS) && has(INSULTS)).then(|| s.trim().to_string())
    })
}

/// Somebody has no clothes on. An old article may say so, but no video of the studio tells or shows it.
pub fn bare(text: &str) -> bool {
    const ALONE: &[&str] = &["nude", "nudes", "nudity", "undress", "undressed", "undresses", "undressing", "unclothed", "topless"];
    const CLOTHES: &[&str] = &["clothes", "clothing", "garments"];
    const OFF: &[&str] = &["strip", "strips", "stripped", "stripping", "take", "takes", "took", "taking", "pull", "pulls", "pulled"];
    let w = plain(text);
    let has = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
    // what the naked eye sees, and an animal with a strange name
    let naked = w.iter().enumerate().any(|(i, x)| x == "naked" && !w.get(i + 1).is_some_and(|n| ["eye", "eyes", "mole"].contains(&n.as_str())));
    let none = w.windows(2).any(|x| ["no", "without"].contains(&x[0].as_str()) && CLOTHES.contains(&x[1].as_str()));
    naked || none || has(ALONE) || (has(CLOTHES) && has(OFF) && has(&["off", "strip", "strips", "stripped", "stripping"]))
}

/// Words that claim research where there is none.
pub fn claims(text: &str) -> Vec<String> {
    const C: &[&str] = &["study", "studies", "scientists", "researchers", "research", "percent", "statistics", "proven", "survey", "experts", "statistically", "scientifically"];
    let mut v: Vec<String> = plain(text).into_iter().filter(|w| C.contains(&w.as_str())).collect();
    v.sort();
    v.dedup();
    v
}

pub fn earning(s: &Script, seconds: f32, kind: &Kind, others: &[Other], channel: &Channel) -> Vec<Note> {
    let mut out: Vec<Note> = vec![];
    let mut add = |ok: bool, text: String, why: &str| out.push(Note { ok, text, why: why.into() });
    let words = s.narration();

    // ---- original ----
    const TEMPLATE: &str = "YouTube does not pay for videos made from a template with little change, or for the same people in the same situation with the same ending again and again. A series is fine when every video tells something new.";
    let twin = others.iter().map(|o| (alike(&words, &o.words), o)).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 > 0.18);
    match twin {
        _ if is_teaser(s) => add(true, "It repeats a chapter of the full video on purpose: it is a teaser. It earns little itself; it brings people to the long one.".into(), TEMPLATE),
        Some((k, o)) => add(false, format!("{:.0}% of the words are also in \"{}\". Tell it in a new way.", k * 100.0, o.title), TEMPLATE),
        None => add(true, "The words are new: no other video of this channel says the same.".into(), TEMPLATE),
    }
    let open = |t: &str| plain(t).into_iter().take(4).collect::<Vec<_>>().join(" ");
    let first = open(&words);
    if let Some(o) = others.iter().find(|o| !first.is_empty() && open(&o.words) == first) {
        add(false, format!("It opens with the same words as \"{}\".", o.title), TEMPLATE);
    }
    let end = |t: &str| t.trim().trim_end_matches(['.', '!', '?']).rsplit(['.', '!', '?']).next().map(|x| plain(x).join(" ")).unwrap_or_default();
    if let Some(o) = others.iter().find(|o| end(&o.words).split(' ').count() > 2 && end(&o.words) == end(&words)) {
        add(false, format!("It ends with the same sentence as \"{}\".", o.title), TEMPLATE);
    }
    let same = others.iter().take(6).filter(|o| o.kind == s.get("kind") && o.style == s.get("style")).count();
    if same >= 6 {
        add(false, "The last six videos have the same kind and the same look. Mix in another kind now and then.".into(), TEMPLATE);
    }

    // ---- a story, told by somebody ----
    const VALUE: &str = "YouTube names picture slideshows and scrolling text \"with minimal or no narrative, commentary, or educational value\" as videos it does not pay for.";
    let count = words.split_whitespace().count();
    if count < 60 {
        add(false, format!("Only {count} words are spoken. Give it a real story, a surprise or an explanation."), VALUE);
    } else {
        add(true, "There is a story and a voice, not only pictures or text.".into(), VALUE);
    }
    if kind.play == "chat" && s.scenes.iter().all(|x| x.bg == "chat") {
        add(false, "The whole video is a phone screen. Add a scene in a room, or somebody who comments on it.".into(), VALUE);
    }

    // ---- people who come back ----
    const BACK: &str = "Somebody who follows you sees the next video too. YouTube pays a channel only from 1,000 subscribers on, and nobody subscribes without a reason.";
    let late: Vec<String> = { let w = plain(&words); w[w.len() - w.len() / 3..].to_vec() };
    let asks = late.iter().any(|w| ["subscribe", "follow", "next", "tomorrow", "episode", "series", "channel"].contains(&w.as_str()));
    if s.get("length") != "quick" && count >= 60 {
        if asks { add(true, "It gives a reason to come back.".into(), BACK) } else { add(false, "Nothing in it says why somebody should come back. Say in a few words what the next video is about.".into(), BACK) }
    }

    // ---- truth ----
    const SOURCES: &str = "Made-up facts cost trust, and misleading videos lose their ads.";
    if kind.invented() {
        add(true, "It is an invented story, and the description says so.".into(), SOURCES);
    } else if kind.fun() {
        let c = claims(&words);
        if c.is_empty() { add(true, "It is clearly a joke and claims no facts.".into(), SOURCES) } else { add(false, format!("It is a joke, but it sounds like research: {}. Take that out.", c.join(", ")), SOURCES) }
    } else if s.sources.is_empty() && s.get("pictures") == crate::album::OWN {
        add(true, "It tells what your own pictures show; that needs no source.".into(), SOURCES);
    } else if s.sources.is_empty() {
        add(false, "No source is named. Add where the facts come from.".into(), SOURCES);
    } else {
        add(true, format!("{} named; they stand in the description.", if s.sources.len() == 1 { "One source is".into() } else { format!("{} sources are", s.sources.len()) }), SOURCES);
    }
    const EXPERT: &str = "YouTube does not pay for computer-made persons who speak as experts about health, law, money or politics.";
    let advice: BTreeSet<String> = plain(&words).into_iter().filter(|w| ADVICE.contains(&w.as_str())).collect();
    if advice.len() >= 2 {
        add(false, format!("It touches a delicate subject ({}). Tell a story about it, but give no advice.", advice.into_iter().collect::<Vec<_>>().join(", ")), EXPERT);
    }

    // ---- kind ----
    const FRIENDLY: &str = "Advertisers avoid videos with insults, strong language or shock, so they earn little or nothing.";
    let rough: BTreeSet<String> = plain(&words).into_iter().filter(|w| ROUGH.contains(&w.as_str())).collect();
    if let Some(x) = unkind(&words) {
        add(false, format!("This sentence puts a whole group down: \"{x}\" Joke about the habit, not about the people."), FRIENDLY);
    }
    if rough.is_empty() { add(true, "No strong language.".into(), FRIENDLY) } else { add(false, format!("Strong words: {}.", rough.into_iter().collect::<Vec<_>>().join(", ")), FRIENDLY) }

    // ---- length ----
    const LENGTH: &str = "TikTok pays only for videos longer than one minute. A tall video of up to three minutes is a Short on YouTube, and 1,000 views of a Short earn about a tenth of what 1,000 views of a long video earn. Instagram does not show Reels over three minutes to new people. Ads in the middle of a YouTube video need eight minutes.";
    if seconds < 61.0 && s.get("length") == "quick" {
        add(true, format!("{seconds:.0} seconds: good to be found on Shorts and Reels. TikTok pays nothing for it, so mix it with longer ones."), LENGTH);
    } else if seconds < 61.0 {
        add(false, format!("It is {seconds:.0} seconds long. TikTok pays only from one minute on."), LENGTH);
    } else if seconds > 180.0 && seconds < 480.0 {
        add(true, format!("{seconds:.0} seconds: too long for a Short, too short for ads in the middle. Put it on YouTube as a normal video."), LENGTH);
    } else {
        add(true, format!("{seconds:.0} seconds: long enough for TikTok{}.", if seconds <= 180.0 { " and short enough for Shorts and Reels, which bring new people. The money on YouTube comes from long videos" } else { ", and with room for ads in the middle on YouTube" }), LENGTH);
    }

    // ---- pictures and audience ----
    const LABEL: &str = "YouTube asks for the label \"altered or synthetic\" only when something looks real but is not. The label does not lower what you earn.";
    if s.get("pictures") == crate::album::OWN {
        add(true, "The pictures are your own. Publish only what you made yourself, or what its maker allows you to use.".into(), LABEL);
    } else if s.scenes.iter().any(|x| x.bg == "photo") {
        let drawn = s.scenes.iter().filter(|x| x.bg == "photo").count() * 2 < s.scenes.len();
        add(true, format!("{} real, free to use and shown as they are. No AI label is needed for them.", if drawn { "The story is clearly drawn, and the photos in it are" } else { "The pictures are" }), LABEL);
        if s.scenes.iter().any(|x| x.bg == "photo" && x.args.get("credit").is_none_or(String::is_empty)) {
            add(false, "A picture has no credit. Write down who made it and why it is free.".into(), LABEL);
        }
    } else {
        add(true, "Everything is clearly drawn, so YouTube needs no AI label.".into(), LABEL);
    }
    let about = format!("{} {} {}", channel.about, channel.tags, s.get("tags")).to_lowercase();
    if ["for kids", "for children", "toddler", "nursery", "preschool"].iter().any(|k| about.contains(k)) {
        add(false, "It looks like a video for children. Those get no personal ads and earn much less.".into(), "Videos made for kids are shown without personalised ads and without comments.");
    }
    out.sort_by_key(|n| n.ok);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_a_copy_and_an_insult() {
        let a = "The king had a man whose only job was to sit by the royal toilet and talk with him every single morning before breakfast.";
        assert!(alike(a, a) > 0.99);
        assert!(alike(a, "Soap opera is called that because soap companies paid for the shows that ran on the radio in the afternoon for housewives.") < 0.05);
        assert!(unkind("Women are stupid.").is_some());
        assert!(unkind("He packs two shirts. That plan is stupid.").is_none());
        assert_eq!(claims("Studies say 90% of men forget."), ["percent", "studies"]);
    }
    #[test]
    fn everybody_is_dressed() {
        for yes in ["Stark naked, you climb the narrow flues.", "You strip off your clothes in front of the fireplace.", "He took his clothes off.", "They worked without clothes.", "STARK NAKED", "The model is nude."] {
            assert!(bare(yes), "{yes}");
        }
        for no in ["You see it with the naked eye.", "The naked mole rat feels no pain.", "A strip of land.", "You take the clothes to the river.", "The train takes off.", "Your clothes are wet.", ""] {
            assert!(!bare(no), "{no}");
        }
    }
    #[test]
    fn says_what_is_wrong_first() {
        let s = crate::script::parse("title: X\nown: fun\n---\n== paper\nToo short.\n").unwrap();
        let k = Kind { facts: "none".into(), ..Default::default() };
        let n = earning(&s, 20.0, &k, &[], &Channel::default());
        assert!(!n[0].ok && n.iter().any(|x| x.text.contains("20 seconds")));
        let mine = crate::script::parse("title: X\npictures: own\n---\n== photo file=\"own-1.png\"\nHe took the box.\n").unwrap();
        let n2 = earning(&mine, 27.0, &Kind::default(), &[], &Channel::default());
        assert!(!n2.iter().any(|x| x.text.contains("No source")) && n2.iter().any(|x| x.text.contains("your own")));
        let told = |end: &str| crate::script::parse(&format!("title: X\nsource: S\n---\n== paper\n{}{end}\n", "The king walked to the river again. ".repeat(10))).unwrap();
        let back = |end: &str| earning(&told(end), 70.0, &Kind::default(), &[], &Channel::default()).into_iter().find(|n| n.text.contains("come back")).unwrap().ok;
        assert!(back("Next time he takes a boat.") && !back("He was wet."));
        assert!(n.last().unwrap().ok);
    }
}
