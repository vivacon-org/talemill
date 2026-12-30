//! A finished script in another language. The story is written, checked and staged in English, because all
//! rules know English words; then somebody tells it again, sentence by sentence. This says what has to be
//! told, what a good answer looks like, and puts it back so that everything still happens at its word. No
//! AI here: a plug-in tells, app/retell.rs asks it.
use crate::album::Tongue;
use crate::catalog::CARDS;
use crate::script::{Args, Cue, Line, Script, Word};
use crate::subtitle::{ENGLISH, language, mistakes};
use std::collections::BTreeMap;

/// Where the words are seen or heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Title,
    About,
    Tags,
    /// Big words on the thumbnail, with " / " between the two rows.
    Thumb,
    /// The name of a part of a long video, in its description.
    Part,
    /// Said by a voice.
    Said,
    /// Written in the picture.
    Shown,
}

/// Something to tell in the other language. A "{2}" in it marks the word at which something happens.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Piece {
    pub place: Place,
    /// Who says it; "" = the storyteller, or nobody.
    pub who: String,
    pub text: String,
}

/// Cards whose words come from the studio when the script has none.
const ALWAYS: [(&str, &str); 2] = [("newspaper", "paper"), ("folder", "stamp")];

impl Tongue {
    /// Is this text in this language already? Only the letters say it, so a name alone belongs to both.
    pub fn has(&self, text: &str) -> bool {
        const ONLY: &str = "ăđơưạảấầẩẫậắằẳẵặẹẻẽếềểễệịỉĩọỏốồổỗộớờởỡợụủũứừửữựỳỵỷỹ";
        const ALSO: &str = "àáâãèéêìíòóôõùúý";
        const SMALL: [&str; 24] = ["the", "a", "an", "of", "and", "to", "is", "was", "in", "on", "at", "it", "he", "she", "they", "his", "her", "for", "with", "that", "but", "are", "were", "not"];
        let low = text.to_lowercase();
        let vietnamese = low.contains(|c| ONLY.contains(c)) || low.contains(|c| ALSO.contains(c)) && !low.split(|c: char| !c.is_alphanumeric()).any(|w| SMALL.contains(&w));
        vietnamese == (self.code == "vi")
    }
}

/// Everything that is not in this language yet, in the order of the video, each only once.
pub fn open(s: &Script, to: &Tongue) -> Vec<Piece> {
    let mut out: Vec<Piece> = vec![];
    visit(&mut s.clone(), &mut |p| {
        // a number, a year and a score are the same everywhere
        if p.text.chars().any(char::is_alphabetic) && !to.has(&bare(&p.text)) && !out.contains(p) {
            out.push(p.clone());
        }
        None
    });
    out
}

/// Puts the answers where the words were.
pub fn put(s: &mut Script, told: &BTreeMap<Piece, String>) {
    visit(s, &mut |p| told.get(p).filter(|t| !t.trim().is_empty()).cloned());
}

/// The same for words that were there before the script: "own" knows them by what they became in English.
pub fn put_own(s: &mut Script, own: &BTreeMap<String, String>) {
    visit(s, &mut |p| own.get(&key(&p.text)).cloned());
}

/// A text by its letters alone, however it is written.
pub fn key(t: &str) -> String {
    bare(t).chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// How many words, or letters in the picture, an answer may have so that the video keeps its rhythm.
pub fn room(p: &Piece, to: &Tongue) -> usize {
    let (words, letters) = (bare(&p.text).split_whitespace().count(), bare(&p.text).chars().count());
    match p.place {
        // every syllable of Vietnamese is a word
        Place::Said if to.code == "vi" => words * 8 / 5 + 3,
        Place::Said => words + 3,
        Place::Title => 70,
        Place::About => 400,
        Place::Tags => 300,
        Place::Part => 50,
        Place::Thumb | Place::Shown => letters * 7 / 5 + 6,
    }
}

/// What is wrong with an answer, for whoever has to write it again.
pub fn wrong(p: &Piece, answer: &str, to: &Tongue) -> Vec<String> {
    let plain = bare(answer);
    if plain.is_empty() {
        return vec!["is missing".into()];
    }
    let lang = language(to.code).unwrap_or(&ENGLISH);
    let mut out = mistakes(&bare(&p.text), &plain, 0.0, lang);
    let (most, n) = (room(p, to), if p.place == Place::Said { plain.split_whitespace().count() } else { plain.chars().count() });
    if n > most {
        out.push(format!("is too long: {n} {}, at most {most}", if p.place == Place::Said { "words" } else { "letters" }));
    }
    // a name, a single word or a sound may be the same in both
    if out.is_empty() && !to.has(&plain) && (p.place == Place::Said && plain.split_whitespace().count() > 5 || matches!(p.place, Place::Title | Place::About)) {
        out.push(format!("is not {}", to.english));
    }
    let lost: Vec<String> = marks(&p.text).into_iter().filter(|m| !marks(answer).contains(m)).map(|m| format!("{{{m}}}")).collect();
    if !lost.is_empty() {
        out.push(format!("lost the mark {}", lost.join(" ")));
    }
    out
}

/// The text without its marks.
pub fn bare(t: &str) -> String {
    tokens(t).into_iter().filter(|x| mark(x).is_none()).collect::<Vec<_>>().join(" ")
}

fn marks(t: &str) -> Vec<usize> {
    tokens(t).iter().filter_map(|x| mark(x)).collect()
}

fn mark(t: &str) -> Option<usize> {
    t.strip_prefix('{')?.strip_suffix('}')?.trim().parse().ok()
}

/// Words and marks; "{1}con" are two of them, and a comma alone belongs to the word before it.
fn tokens(t: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in t.replace('{', " {").replace('}', "} ").split_whitespace() {
        let sign = !w.starts_with('{') && w.chars().all(|c| matches!(c, '.' | ',' | '!' | '?' | ':' | ';' | '\u{2026}' | '\u{201d}'));
        match out.iter().rposition(|x| mark(x).is_none()).filter(|_| sign) {
            Some(i) => out[i] += w,
            None => out.push(w.into()),
        }
    }
    out
}

/// Without what would mean something to the script.
fn clean(t: &str) -> String {
    let t = t.replace(['<', '>', '^', '~', '*', '(', ')', '[', ']', '|', '"', '\u{201c}', '\u{201d}'], "");
    t.trim_start_matches(['#', '=', '@', '-', ' ']).to_string()
}

/// Shows every text of the script to "f" and takes what it answers instead.
fn visit(s: &mut Script, f: &mut dyn FnMut(&Piece) -> Option<String>) {
    let mut ask = |place: Place, who: &str, text: &str| f(&Piece { place, who: who.into(), text: text.into() });
    for (k, place) in [("title", Place::Title), ("series", Place::Title), ("about", Place::About), ("tags", Place::Tags)] {
        if let Some(v) = s.meta.get_mut(k).filter(|v| !v.is_empty())
            && let Some(new) = ask(place, "", v)
        {
            *v = new.replace('\n', " ");
        }
    }
    // auto "NO WAY|OUT"
    if let Some(v) = s.meta.get_mut("thumb")
        && let Some((when, rest)) = v.clone().split_once('"')
        && let Some(new) = ask(Place::Thumb, "", &rest.trim_end_matches('"').replace('|', " / "))
    {
        let new = clean(&new).to_uppercase();
        *v = format!("{when}\"{}\"", new.split('/').map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("|"));
    }
    for x in &mut s.scenes {
        if let Some(v) = x.args.get_mut("chapter")
            && let Some(new) = ask(Place::Part, "", v)
        {
            *v = clean(&new);
        }
        // the two sides of a split screen, the name in a chat
        let own: &[&str] = match x.bg.as_str() { "split" => &["a", "b"], "chat" => &["title"], _ => &[] };
        for k in own {
            shown(&mut x.args, k, "", &mut ask);
        }
        x.setup.iter_mut().for_each(|c| card(c, &mut ask));
        for l in &mut x.lines {
            for c in l.words.iter_mut().flat_map(|w| &mut w.cues).chain(&mut l.tail) {
                card(c, &mut ask);
            }
            if l.words.is_empty() {
                continue;
            }
            let text = marked(l);
            if let Some(new) = ask(Place::Said, &l.who, &text) {
                say(l, &new);
            }
        }
    }
}

fn card(c: &mut Cue, ask: &mut dyn FnMut(Place, &str, &str) -> Option<String>) {
    match c {
        Cue::Enter { id, kind, args } => {
            for (k, usual) in CARDS.iter().find(|x| x.0 == kind.as_str()).map_or(&[][..], |x| x.2).iter().map(|x| (x.0, x.2)) {
                shown(args, k, if ALWAYS.contains(&(kind.as_str(), k)) { usual } else { "" }, ask);
            }
            // big words are known by what they say; one word is a name that others may use, so it stays
            if id.starts_with("text:") && id.contains(' ') {
                *id = format!("text:{}", args.get("text").map_or("", String::as_str));
            }
        }
        Cue::Change { args, .. } => shown(args, "text", "", ask),
        _ => {}
    }
}

/// One argument with words for the eye: "one|two" are two texts, and "birds:12" is a text with a number.
fn shown(args: &mut Args, key: &str, usual: &str, ask: &mut dyn FnMut(Place, &str, &str) -> Option<String>) {
    let Some(v) = args.get(key).cloned().or_else(|| (!usual.is_empty()).then(|| usual.into())) else { return };
    let mut changed = false;
    let parts: Vec<String> = v
        .split('|')
        .map(|p| {
            let (words, number) = match p.rsplit_once(':') {
                Some((a, b)) if !b.is_empty() && b.chars().all(|c| c.is_ascii_digit() || c == '.') => (a, &p[a.len()..]),
                _ => (p, ""),
            };
            let Some(new) = ask(Place::Shown, "", words) else { return p.to_string() };
            changed = true;
            let new = clean(&new).replace(';', ",");
            // big letters stay big
            let loud = !words.chars().any(char::is_lowercase);
            format!("{}{number}", if loud { new.to_uppercase() } else { new }.trim())
        })
        .collect();
    if changed {
        args.insert(key.into(), parts.join("|"));
    }
}

/// What is said, with a mark at every word at which something happens. The first word needs none.
fn marked(l: &Line) -> String {
    let mut n = 0;
    let words: Vec<String> = l
        .words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i == 0 || w.cues.is_empty() {
                return w.text.clone();
            }
            n += 1;
            format!("{{{n}}} {}", w.text)
        })
        .collect();
    words.join(" ")
}

/// Gives a line the new words. What happens at a mark happens there; without its mark it happens as far
/// into the sentence as before. The order never changes: a thing cannot leave before it came.
fn say(l: &mut Line, new: &str) {
    let all = tokens(&clean(new));
    let mut words: Vec<Word> = vec![];
    let mut found: BTreeMap<usize, usize> = BTreeMap::new();
    for t in all {
        match mark(&t) {
            Some(m) => drop(found.entry(m).or_insert(words.len())),
            None if t.contains(['{', '}']) => {}
            None => words.push(Word { text: t, ..Default::default() }),
        }
    }
    if words.is_empty() {
        return;
    }
    let (old, len) = (std::mem::take(&mut l.words), words.len());
    let far = old.len().max(1);
    let mut groups: Vec<Vec<Cue>> = vec![];
    let mut spots: Vec<usize> = vec![];
    for (i, w) in old.into_iter().enumerate() {
        if i == 0 {
            words[0].cues = w.cues;
        } else if !w.cues.is_empty() {
            groups.push(w.cues);
            spots.push(found.get(&groups.len()).copied().unwrap_or(i * len / far).min(len - 1));
        }
    }
    spots.sort_unstable();
    for (at, cues) in spots.into_iter().zip(groups) {
        words[at].cues.extend(cues);
    }
    l.words = words;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::album::tongue;
    use crate::script::{parse, print};

    const STORY: &str = "title: The Dog Who Rode the Mail\nabout: A dog.\ntags: dog, mail\nthumb: auto \"NO WAY|OUT\"\n---\n== city chapter=\"The first day\"\n@ clerk#a l; dog#b r; \"ALIVE\" c.top\n(warm) {a face=happy} A clerk brings {+year#y c.top text=1888; !pop} his ^dog {b hop} to work. {-y}\n{-text:ALIVE; \"JOB|DONE\" c.top; +count#n c n=500 text=MILES} Owney~oh_nee sleeps.\n<a> No!\n\n== paper\n@ newspaper#p c text=\"DOG GONE\"; list#l r text=\"The plan\" items=\"one bone|two bones\"; scoreboard#s l a=BIRDS:1 b=ARMY:0\nThe end.\n";

    fn told(p: &Piece) -> String {
        match (p.place, p.text.as_str()) {
            (Place::Said, "A clerk brings {1} his dog {2} to work.") => "Một nhân viên dắt {2}chú chó {1} đi làm .".into(),
            (Place::Said, "Owney sleeps.") => "(Chú) Owney ngủ khì.".into(),
            (Place::Said, _) => "Hết rồi.".into(),
            (Place::Thumb, _) => "hết / đường".into(),
            (_, t) => format!("đã {}", t.to_lowercase()),
        }
    }

    #[test]
    fn the_story_is_told_again_and_everything_happens_at_its_word() {
        let (vi, mut s) = (tongue("vi"), parse(STORY).unwrap());
        let all = open(&s, vi);
        let places = |p: Place| all.iter().filter(|x| x.place == p).map(|x| x.text.as_str()).collect::<Vec<_>>();
        assert_eq!(places(Place::Said), ["A clerk brings {1} his dog {2} to work.", "Owney sleeps.", "No!", "The end."]);
        assert_eq!(places(Place::Shown), ["ALIVE", "JOB", "DONE", "MILES", "DOG GONE", "THE DAILY REGRET", "The plan", "one bone", "two bones", "BIRDS", "ARMY"], "1888 is a year everywhere");
        assert_eq!((places(Place::Thumb), places(Place::Part)), (vec!["NO WAY / OUT"], vec!["The first day"]));
        assert_eq!(all.iter().find(|p| p.text == "No!").unwrap().who, "a");
        put(&mut s, &all.iter().map(|p| (p.clone(), told(p))).collect());
        let text = print(&s);
        for part in ["title: đã the dog who rode the mail", "thumb: auto \"HẾT|ĐƯỜNG\"", "chapter=\"đã the first day\"", "\"ĐÃ ALIVE\" c.top id=text:ALIVE", "{-text:ALIVE;", "\"ĐÃ JOB|ĐÃ DONE\"", "text=1888", "text=\"ĐÃ MILES\"", "paper=\"ĐÃ THE DAILY REGRET\"", "items=\"đã one bone|đã two bones\"", "a=\"ĐÃ BIRDS:1\"", "Chú Owney ngủ khì."] {
            assert!(text.contains(part), "{part} in {text}");
        }
        // the marks changed places, but the year still comes before the dog hops
        assert!(text.contains("(warm) {a face=happy} Một nhân viên dắt {+year#y c.top text=1888; !pop} chú chó {b hop} đi làm. {-y}"), "{text}");
        // what is there needs nobody any more, and the script can be read again
        assert_eq!(open(&s, vi), vec![]);
        let again = parse(&text).unwrap();
        assert_eq!((again.narration(), again.scenes[0].lines[1].words[0].cues.len()), (s.narration(), 3));
        // and back: only what is not English is asked for
        assert!(open(&s, tongue("")).iter().any(|p| p.text.starts_with("Một nhân viên")));
        assert_eq!(open(&parse(STORY).unwrap(), tongue("")), vec![]);
    }

    #[test]
    fn a_lost_mark_happens_as_far_into_the_sentence() {
        let mut s = parse("title: T\n---\n== city\nOne two three {!pop} four five.\n").unwrap();
        put(&mut s, &BTreeMap::from([(Piece { place: Place::Said, who: String::new(), text: "One two three {1} four five.".into() }, "một hai ba bốn năm sáu bảy tám chín mười.".into())]));
        assert_eq!(s.scenes[0].lines[0].words.iter().position(|w| !w.cues.is_empty()), Some(6));
    }

    #[test]
    fn knows_a_bad_answer() {
        let vi = tongue("vi");
        let p = |place, text: &str| Piece { place, who: String::new(), text: text.into() };
        let said = p(Place::Said, "After 143,000 miles the dog {1} loses his job.");
        assert_eq!(wrong(&said, "Sau 143.000 dặm, chú chó {1} mất việc.", vi), Vec::<String>::new());
        let bad = |a: &str, why: &str| assert!(wrong(&said, a, vi).iter().any(|w| w.contains(why)), "{a}: {:?}", wrong(&said, a, vi));
        bad("", "missing");
        bad("Sau nhiều dặm, chú chó {1} mất việc.", "lost the number 143000");
        bad("Sau 143.000 dặm, chú chó mất việc.", "lost the mark {1}");
        bad(&format!("Sau 143.000 dặm {{1}} {}", "rồi lại ".repeat(12)), "too long");
        bad("After 143,000 miles the dog {1} loses his job.", "still English");
        assert_eq!(wrong(&p(Place::Said, "Owney."), "Owney.", vi), Vec::<String>::new(), "a name is a name");
        assert_eq!(wrong(&p(Place::Shown, "TOP SECRET"), "TUYỆT MẬT", vi), Vec::<String>::new());
    }

    #[test]
    fn the_letters_say_which_language_it_is() {
        let (en, vi) = (tongue(""), tongue("vi"));
        for t in ["Con chó lên tàu.", "Sau 5 năm, nó về nhà.", "KHÔNG"] {
            assert!(vi.has(t) && !en.has(t), "{t}");
        }
        for t in ["The dog rides the train.", "The café is closed.", "TOP SECRET", "Owney"] {
            assert!(en.has(t) && !vi.has(t), "{t}");
        }
    }
}
