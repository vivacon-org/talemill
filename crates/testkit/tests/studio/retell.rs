//! A story that is told in Vietnamese: written and staged in English, then told again with everything at its word.
use crate::{GOOD, good, studio};
use studio_domain::album::tongue;
use studio_domain::edit::cues;
use studio_domain::lint::Level;
use studio_domain::script::{Cue, Script, parse, print};
use studio_domain::storyboard::Aspect;
use studio_domain::subtitle::language;
use studio_testkit::writer::{ScriptedWriter, ask};
use studio_testkit::{CHANNEL, Kit};

/// The questions of the one who tells it again, and those that come back.
const TELL: &str = r#""tell these texts in vietnamese""#;
const AGAIN: &str = r#""tell these texts in vietnamese" "your last answer""#;

/// The texts of a question with their numbers.
fn texts(q: &str) -> Vec<(&str, &str)> {
    q.lines()
        .filter_map(|l| {
            let (n, rest) = l.split_once(". (")?;
            n.parse::<usize>().ok()?;
            Some((n, rest.split_once(") ")?.1))
        })
        .collect()
}

/// "The {1} army ran." -> "Đã {1} đi đi.": numbers and marks stay, as in a good answer.
fn vietnamese(t: &str) -> String {
    let word = |w: &str| {
        if w == "/" || w.starts_with('{') || w.chars().any(|c| c.is_ascii_digit()) {
            return w.replace(',', ".").trim_end_matches('.').to_string();
        }
        let end: String = w.chars().rev().take_while(|c| !c.is_alphanumeric() && *c != '"').collect::<Vec<_>>().into_iter().rev().collect();
        format!("đã{end}")
    };
    t.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

fn told(q: &str) -> String {
    let list: Vec<String> = texts(q).into_iter().map(|(n, t)| format!("{n} | {}", vietnamese(t))).collect();
    format!("CALL | the army | quân đội\n{}", list.join("\n"))
}

fn staged(k: &Kit) -> Script {
    let mut s = k.studio.stage(GOOD, &k.channel().unwrap(), &[]).unwrap();
    s.sources.push("test".into());
    s
}

fn asked(k: &Kit, words: &str) -> Vec<String> {
    k.writer.as_ref().unwrap().asked(words)
}

#[test]
fn a_story_is_told_in_vietnamese() {
    let k = studio(good().on_question(TELL, told));
    let en = staged(&k);
    k.studio.save_script(CHANNEL, "emus", &en).unwrap();
    k.studio.retell_video(CHANNEL, "emus", "vi", "", &|_| true).unwrap();
    let vi = k.studio.read_script(CHANNEL, "emus").unwrap();
    assert_eq!((vi.get("language"), vi.get("voice"), vi.get("speed")), ("vi", "vi_truc_ly", "1.05"));
    let to = tongue("vi");
    for l in vi.scenes.iter().flat_map(|s| &s.lines).filter(|l| !l.words.is_empty()) {
        assert!(to.has(&l.caption_text()), "\"{}\" is still English", l.caption_text());
    }
    assert!(to.has(vi.get("title")) && to.has(vi.get("thumb")), "{} {}", vi.get("title"), vi.get("thumb"));
    // the same scenes, the same people and things, and each of them once
    assert_eq!(vi.scenes.len(), en.scenes.len());
    for (a, b) in en.scenes.iter().zip(&vi.scenes) {
        let list = |s| cues(s).map(|c| match c { Cue::Enter { kind, .. } => kind.clone(), c => format!("{:?}", std::mem::discriminant(c)) }).collect::<Vec<_>>();
        assert_eq!((list(a), &a.bg, a.lines.len()), (list(b), &b.bg, b.lines.len()));
    }
    assert_eq!(parse(&print(&vi)).unwrap(), vi, "it can be written down and read again");
    // it is a video like all others
    let e = k.studio.open_video(CHANNEL, "emus").unwrap();
    let bad: Vec<String> = k.studio.lint(&e).into_iter().filter(|f| f.level == Level::Error).map(|f| f.message).collect();
    assert!(bad.is_empty(), "{bad:?}");
    let b = k.studio.plan(&e).unwrap();
    assert!(k.studio.publisher().description(&e, &b).contains("\nNguồn:\n- test"), "the words of the studio are Vietnamese too");
    // English subtitles are offered now, Vietnamese ones are not
    assert!(k.studio.translate(&e, &b, language("en").unwrap(), &|_| false).unwrap_err().to_string().contains("stopped"));
    // a second time there is nothing left to tell
    let n = asked(&k, TELL).len();
    k.studio.retell_video(CHANNEL, "emus", "vi", "", &|_| true).unwrap();
    assert_eq!(asked(&k, TELL).len(), n);
}

#[test]
fn a_bad_answer_is_asked_for_again() {
    // forgets the second text once
    let k = studio(good().on_question(TELL, |q| told(q).lines().filter(|l| !l.starts_with("2 |")).collect::<Vec<_>>().join("\n")).on_question(AGAIN, told));
    let vi = k.studio.retell(&staged(&k), "vi", "", &|_| true).unwrap();
    let again = asked(&k, AGAIN);
    assert!(!again.is_empty() && texts(&again[0]).len() == 1 && again[0].contains("is missing"), "only what was wrong: {again:?}");
    assert!(again[0].contains("the army = quân đội"), "everybody keeps their name");
    assert!(vi.scenes.iter().flat_map(|s| &s.lines).filter(|l| !l.words.is_empty()).all(|l| tongue("vi").has(&l.caption_text())));
    // a voice that speaks half of it in English is worse than no video
    let k = studio(good().on(TELL, "I would rather not."));
    let e = k.studio.retell(&staged(&k), "vi", "", &|_| true).unwrap_err().to_string();
    assert!(e.contains("could not be told in Vietnamese"), "{e}");
    let k = studio(good().on_question(TELL, told));
    assert!(k.studio.retell(&staged(&k), "vi", "", &|_| false).unwrap_err().to_string().contains("stopped"));
}

#[test]
fn own_words_stay_as_they_were_written() {
    const OWN: &str = "title: Chú chó giữ thư\nown: 1\n---\n[1 | city]\nMột chú chó ngủ trên túi thư.\nNó không cho ai đến gần.\n\n[2 | farm]\nThế là nó được đi tàu hỏa.\n";
    const ENGLISH: [(&str, &str); 4] = [("Chú chó giữ thư", "The Dog Who Guarded the Mail"), ("Một chú chó ngủ trên túi thư.", "A dog slept on a mail bag."), ("Nó không cho ai đến gần.", "It let nobody come near."), ("Thế là nó được đi tàu hỏa.", "So it was allowed on the train.")];
    let w = ScriptedWriter::new().on_question(r#""tell these texts in english""#, |q| texts(q).into_iter().filter_map(|(n, t)| Some(format!("{n} | {}", ENGLISH.iter().find(|x| x.0 == t)?.1))).collect::<Vec<_>>().join("\n")).on(ask::HINTS, "1 | nobody | happy | hips | none");
    let k = studio(w);
    let (english, own) = k.studio.outline_in_english(OWN, &|_| true).unwrap();
    assert!(english.contains("[1 | city]\nA dog slept on a mail bag.\nIt let nobody come near.\n"), "{english}");
    let mut s = k.studio.stage(&english, &k.channel().unwrap(), &[]).unwrap();
    assert!(cues(&s.scenes[0]).any(|c| matches!(c, Cue::Enter { kind, .. } if kind.contains("dog"))), "the rules have seen the dog");
    k.studio.own_words(&mut s, &own);
    assert_eq!(s.narration(), "Một chú chó ngủ trên túi thư. Nó không cho ai đến gần. Thế là nó được đi tàu hỏa.");
    assert_eq!(s.get("title"), "Chú chó giữ thư");
    // English words need nobody
    assert_eq!(k.studio.outline_in_english("title: X\n---\nThe dog ran.\n", &|_| true).unwrap().1.len(), 0);
}

#[test]
fn an_order_says_at_once_what_is_missing() {
    let k = Kit::new().unwrap();
    assert!(k.studio.ready_to_tell("").is_ok());
    assert!(k.studio.ready_to_tell("vi").unwrap_err().to_string().contains("Nobody is there"));
    assert!(k.studio.ready_to_tell("xx").is_err());
    // the idea is looked for in English articles
    let k = studio(ScriptedWriter::new().on(r#""say this idea for a video in english""#, "The war Australia lost to birds"));
    assert_eq!(k.studio.in_english("Cuộc chiến nước Úc thua chim"), "The war Australia lost to birds");
    assert_eq!(k.studio.in_english("the emu war"), "the emu war");
    assert_eq!(asked(&k, "").len(), 1);
}

#[test]
fn a_channel_can_have_its_own_language_and_captions() {
    let k = Kit::new().unwrap();
    let mut c = k.channel().unwrap();
    (c.language, c.voice) = ("vi".into(), "vi_truc_ly".into());
    k.studio.save_channel(c).unwrap();
    assert_eq!(k.channel().unwrap().language, "vi");
    // an English video in it does not get the Vietnamese voice
    let text = "title: Birds\nown: 1\nmusic: none\n---\n== city\nThe birds won the war.\n";
    let e = k.open("english", text).unwrap();
    assert!(!e.script.get("voice").starts_with("vi_"), "{}", e.script.get("voice"));
    let e = k.open("viet", &text.replace("own: 1", "own: 1\nlanguage: vi")).unwrap();
    assert_eq!(e.script.get("voice"), "vi_truc_ly");
    // the words stand in the picture as the script says
    let shown = |more: &str| {
        let e = k.open("captions", &text.replace("own: 1", &format!("own: 1{more}"))).unwrap();
        let b = k.studio.plan(&e).unwrap();
        [Aspect::Tall, Aspect::Wide].map(|a| {
            let with = |b| k.studio.artist.frame(b, a, 1.2, 0.25).unwrap().rgba;
            let mut none = b.clone();
            none.words.clear();
            with(&b) != with(&none)
        })
    };
    assert_eq!([shown(""), shown("\ncaptions: on"), shown("\ncaptions: off")], [[true, false], [true, true], [false, false]]);
}
