//! Subtitles in other languages, from the story to the files for the upload.
use crate::film::read_srt;
use crate::studio;
use studio_app::Episode;
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_domain::subtitle::{Language, language};
use studio_testkit::writer::{ScriptedWriter, ask};
use studio_testkit::{CHANNEL, Kit};

const STORY: &str = "title: A War Against Birds\nabout: The army lost it.\nown: 1\nmusic: none\n---\n== farm\n@ farmer#a l; emu#e r\nIn 1932, 20,000 emus marched into the wheat.\nThe birds won the war.\n\n== city\n@ farmer#a l\nNobody was surprised.\n";
const EMUS: &str = "In 1932, 20,000 emus marched into the wheat.";
const WON: &str = "The birds won the war.";
const SPANISH: &[(&str, &str)] = &[
    ("A War Against Birds", "Una guerra contra pájaros"),
    ("The army lost it.", "El ejército la perdió."),
    (EMUS, "En 1932, 20.000 emús entraron en el trigo."),
    (WON, "Los pájaros ganaron la guerra."),
    ("Nobody was surprised.", "Nadie se sorprendió."),
];

/// The English lines of a question, with their numbers.
fn lines(question: &str) -> Vec<(&str, &str)> {
    question.lines().filter_map(|l| { let (n, rest) = l.split_once(". (at most ")?; Some((n, rest.split_once(") ")?.1)) }).collect()
}

/// Knows the lines of a list, and says nothing about others.
fn dictionary(list: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> String {
    move |q| lines(q).into_iter().filter_map(|(n, en)| list.iter().find(|x| x.0 == en).map(|x| format!("{n} | {}", x.1))).collect::<Vec<_>>().join("\n")
}

fn translator() -> ScriptedWriter {
    ScriptedWriter::new().on_question(ask::TRANSLATE, dictionary(SPANISH))
}

fn es() -> &'static Language {
    language("es").unwrap()
}

fn open(k: &Kit, text: &str) -> (Episode, Storyboard) {
    let e = k.open("birds", text).unwrap();
    let b = k.studio.plan(&e).unwrap();
    (e, b)
}

fn asked(k: &Kit) -> Vec<String> {
    k.writer.as_ref().unwrap().asked(ask::TRANSLATE)
}

#[test]
fn a_story_gets_subtitles_in_another_language() {
    let k = studio(translator());
    let (e, b) = open(&k, STORY);
    k.studio.package(&e, &b).unwrap();
    assert!(!k.has(&e, "subtitles-es.srt"), "nobody asked for Spanish yet");
    assert_eq!(k.studio.untranslated(&e, &b, es()).unwrap(), 5);
    k.studio.translate(&e, &b, es(), &|_| true).unwrap();
    // everything in one question: three sentences, the title and the description
    assert_eq!(asked(&k).len(), 1);
    assert_eq!(lines(&asked(&k)[0]).iter().map(|l| l.1).collect::<Vec<_>>(), SPANISH.iter().map(|x| x.0).collect::<Vec<_>>());
    assert_eq!(k.studio.untranslated(&e, &b, es()).unwrap(), 0);
    k.studio.package(&e, &b).unwrap();
    let subs = read_srt(&k.text(&e, "subtitles-es.srt").unwrap());
    assert_eq!(subs.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), [SPANISH[2].1, SPANISH[3].1, SPANISH[4].1]);
    assert!(subs.windows(2).all(|w| w[0].to <= w[1].from), "two subtitles at the same time");
    // each comes with its own sentence
    let start = |w: &str| b.words.iter().find(|x| x.text == w).unwrap().start;
    for (s, first) in subs.iter().zip(["In", "The", "Nobody"]) {
        assert!((s.from - start(first)).abs() < 0.002, "\"{}\" comes at {} s", s.text, s.from);
    }
    let upload = k.text(&e, "upload-es.txt").unwrap();
    assert!(upload.contains("Una guerra contra pájaros") && upload.contains("El ejército la perdió.") && upload.contains("es-419"), "{upload}");
    // and a film with Spanish captions, next to the English one
    let spanish = k.studio.board_in(&e, &b, es()).unwrap();
    let said: Vec<&str> = spanish.words.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(said.join(" "), [SPANISH[2].1, SPANISH[3].1, SPANISH[4].1].join(" "));
    for x in [&b, &spanish] {
        k.studio.render(&e, x, Aspect::Tall, 0.25, &|_| true).unwrap();
    }
    assert!(k.has(&e, "birds-tall.mp4") && k.has(&e, "birds-tall-es.mp4"));
    // a language that is taken away takes its files along, and only those
    k.studio.library.remove_track(CHANNEL, "birds", "es").unwrap();
    k.studio.package(&e, &b).unwrap();
    assert!(!k.has(&e, "subtitles-es.srt") && !k.has(&e, "upload-es.txt") && k.has(&e, "upload.txt") && k.has(&e, "birds-tall-es.mp4"));
    let f = k.encoder.films();
    assert!(f[0].frames == f[1].frames && f[0].fingerprint != f[1].fingerprint, "the words in the picture are still English");
}

#[test]
fn a_lost_number_is_asked_for_again() {
    const WRONG: &[(&str, &str)] = &[SPANISH[0], SPANISH[1], (EMUS, "En 1932, 2.000 emús entraron en el trigo."), SPANISH[3], SPANISH[4]];
    let k = studio(ScriptedWriter::new().on_question(ask::TRANSLATE, dictionary(WRONG)).on_question(ask::TRANSLATE_AGAIN, dictionary(SPANISH)));
    let (e, b) = open(&k, STORY);
    let t = k.studio.translate(&e, &b, es(), &|_| true).unwrap();
    let q = asked(&k);
    assert_eq!(q.len(), 2);
    assert_eq!(lines(&q[1]), [("1", EMUS)], "only the wrong line comes again");
    assert!(q[1].contains("lost the number 20000"), "{}", q[1]);
    assert_eq!(t.of(EMUS).unwrap().to, SPANISH[2].1);
}

#[test]
fn the_words_of_the_user_stay() {
    const MINE: &str = "¡Ganaron los emús, claro!";
    let k = studio(translator());
    let (e, b) = open(&k, STORY);
    // also when they were there before the translator
    k.studio.correct(&e, es(), WON, MINE).unwrap();
    k.studio.translate(&e, &b, es(), &|_| true).unwrap();
    assert!(lines(&asked(&k)[0]).iter().all(|l| l.1 != WON), "nobody has to translate it");
    k.studio.correct(&e, es(), "A War Against Birds", "Emús 1, Ejército 0").unwrap();
    let t = k.studio.translate(&e, &b, es(), &|_| true).unwrap();
    assert_eq!(asked(&k).len(), 1, "there was nothing new to translate");
    let p = t.of(WON).unwrap();
    assert!(p.to == MINE && p.own && t.title.to == "Emús 1, Ejército 0", "{t:?}");
    k.studio.package(&e, &b).unwrap();
    assert!(k.text(&e, "subtitles-es.srt").unwrap().contains(MINE));
    // an emptied line is given back to the translator
    k.studio.correct(&e, es(), WON, " ").unwrap();
    assert_eq!(k.studio.translate(&e, &b, es(), &|_| true).unwrap().of(WON).unwrap().to, SPANISH[3].1);
}

#[test]
fn only_a_changed_sentence_is_translated_again() {
    const NEW: &[(&str, &str)] = &[("Nobody was very surprised.", "A nadie le sorprendió mucho.")];
    let k = studio(translator());
    let (e, b) = open(&k, STORY);
    k.studio.translate(&e, &b, es(), &|_| true).unwrap();
    let (e, b) = open(&k, &STORY.replace("Nobody was surprised.", NEW[0].0));
    assert_eq!(k.studio.untranslated(&e, &b, es()).unwrap(), 1);
    assert!(format!("{:#}", k.studio.board_in(&e, &b, es()).unwrap_err()).contains("1 lines are not translated"));
    // the writer of this test does not know the new sentence: another one takes over
    let new = std::sync::Arc::new(ScriptedWriter::new().on_question(ask::TRANSLATE, dictionary(NEW)));
    k.studio.translator.set(Some(new.clone()));
    let t = k.studio.translate(&e, &b, es(), &|_| true).unwrap();
    let q = new.asked("");
    assert_eq!((q.len(), lines(&q[0])), (1, vec![("1", NEW[0].0)]));
    assert_eq!((t.line.len(), t.of(EMUS).unwrap().to.as_str(), t.line[2].to.as_str()), (3, SPANISH[2].1, NEW[0].1));
}

#[test]
fn a_translation_that_does_not_work_leaves_nothing() {
    let no = studio(ScriptedWriter::new().on(ask::TRANSLATE, "Of course! Here is your translation."));
    let broken = studio(ScriptedWriter::new().fails(ask::TRANSLATE, "the model does not answer"));
    let (stopped, off) = (studio(translator()), studio(translator()));
    off.studio.translator.set(None);
    for (k, go, message) in [(&no, true, "did not follow the form"), (&broken, true, "the model does not answer"), (&stopped, false, "stopped"), (&off, true, "switched off")] {
        let (e, b) = open(k, STORY);
        let x = k.studio.translate(&e, &b, es(), &|_| go).unwrap_err();
        assert!(format!("{x:#}").contains(message), "{x:#}");
        assert!(k.studio.tracks_of(CHANNEL, "birds").is_empty(), "{message}");
        k.studio.package(&e, &b).unwrap();
        assert!(!k.has(&e, "subtitles-es.srt") && k.has(&e, "captions.srt"));
    }
    assert!(k_error(&off).contains("Japanese"), "letters that cannot be drawn are refused");
}

fn k_error(k: &Kit) -> String {
    let (e, b) = open(k, STORY);
    assert_eq!(e.channel.id, CHANNEL);
    format!("{:#}", k.studio.board_in(&e, &b, language("ja").unwrap()).unwrap_err())
}
