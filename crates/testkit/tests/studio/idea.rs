//! From an idea to a script.
use crate::{GOOD, IDEA, good, studio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use studio_app::audience::Audience;
use studio_app::draft::Brief;
use studio_domain::plan::Wish;
use studio_domain::script::print;
use studio_app::write::How;
use studio_testkit::writer::{ScriptedWriter, ask};
use studio_testkit::{CHANNEL, Kit};

/// Idea -> script, as 'studio write' does it. Answers the text of the script.
fn write(k: &Kit) -> anyhow::Result<(String, Vec<String>)> {
    let (slug, warnings) = k.studio.write(IDEA, "", CHANNEL, &How::default(), 3)?;
    Ok((k.studio.written(CHANNEL, &slug)?.script, warnings))
}

fn asked(k: &Kit, words: &str) -> usize {
    k.writer.as_ref().unwrap().asked(words).len()
}

/// The number that a sentence has in the question of the second reading.
fn number(question: &str, part: &str) -> Option<String> {
    let list = question.split("one numbered sentence per line:").nth(1)?;
    list.lines().find(|l| l.contains(part)).and_then(|l| l.split('.').next()).map(String::from)
}

#[test]
fn a_good_answer_goes_through_in_one_round() {
    let k = studio(good());
    let (script, warnings) = write(&k).unwrap();
    // nothing was asked again; the hints come for 24 sentences at a time
    assert_eq!([ask::SEARCH, ask::CHOOSE, ask::DRAFT, ask::CHECK, ask::REPAIR, ask::HINTS].map(|w| asked(&k, w)), [1, 1, 1, 1, 0, 2]);
    assert_eq!(asked(&k, ""), 6);
    assert!(warnings.is_empty(), "{warnings:?}");
    let s = k.studio.read_script(CHANNEL, "war-australia-lost-birds").unwrap();
    assert_eq!(print(&s), script);
    assert_eq!((s.get("title"), s.scenes.len()), ("The War Australia Lost to Birds", 9));
    // both articles are named as sources, and the one about wheat is not
    assert_eq!(s.sources.len(), 2, "{:?}", s.sources);
    assert!(s.sources[0].contains("\"Emu War\"") && s.sources[1].contains("\"Emu\""), "{:?}", s.sources);
    // what the writer wrote is what is said, without the words that are only shown
    let told: Vec<&str> = GOOD.split("---").nth(1).unwrap().lines().filter(|l| !l.starts_with('[')).collect();
    let spoken: String = told.join(" ").split('*').step_by(2).collect();
    assert_eq!(s.narration().split_whitespace().collect::<Vec<_>>(), spoken.split_whitespace().collect::<Vec<_>>());
    assert!(script.contains("\"THE BIRDS WON\""));
}

#[test]
fn saving_without_a_change_leaves_the_script_alone() {
    let k = studio(good());
    write(&k).unwrap();
    let slug = "war-australia-lost-birds";
    // the same script, but not the way the studio would print it
    let was = k.studio.written(CHANNEL, slug).unwrap();
    let mine = was.script.clone() + "\n\n";
    k.studio.library.save_video(&studio_domain::library::Written { script: mine.clone(), ..was }, None).unwrap();
    let mut s = k.studio.read_script(CHANNEL, slug).unwrap();
    k.studio.save_script(CHANNEL, slug, &s).unwrap();
    assert_eq!(k.studio.written(CHANNEL, slug).unwrap().script, mine);
    s.meta.insert("title".into(), "Another title".into());
    k.studio.save_script(CHANNEL, slug, &s).unwrap();
    assert_eq!(k.studio.read_script(CHANNEL, slug).unwrap().get("title"), "Another title");
}

#[test]
fn a_first_viewer_says_where_it_is_boring() {
    // sentences 4 to 6 say nothing to this viewer
    let feel = |q: &str| {
        let n = q.lines().filter(|l| l.split_once(". ").is_some_and(|x| x.0.parse::<usize>().is_ok())).count();
        (1..=n).map(|i| format!("{i} | hm | {}\n", if (4..=6).contains(&i) { 0 } else { 2 })).collect::<String>() + "LEAVE | 5 | nothing happens\nRETELL | Birds won a war."
    };
    let k = studio(good().on_question(ask::VIEW, feel));
    write(&k).unwrap();
    let e = k.studio.open_video(CHANNEL, "war-australia-lost-birds").unwrap();
    assert_eq!(k.studio.watched(&e), None, "nobody has heard it yet");
    let v = k.studio.watch(&e).unwrap();
    assert_eq!((v.dull(), v.leave.as_ref().map(|l| l.0), v.retell.as_str()), (vec![(3, 5)], Some(4), "Birds won a war."));
    let q = k.writer.as_ref().unwrap().asked(ask::VIEW).remove(0);
    assert!(!q.contains(&e.script.get("title").to_string()), "the viewer must not know what it is about: {q}");
    // kept, until the words change
    assert_eq!(k.studio.watched(&e), Some(v));
    let mut other = k.studio.open_video(CHANNEL, "war-australia-lost-birds").unwrap();
    other.script.scenes[0].lines[0].words[0].text = "Suddenly".into();
    assert_eq!(k.studio.watched(&other), None);
}

#[test]
fn the_writer_gets_the_articles_and_the_rules() {
    let k = studio(good());
    write(&k).unwrap();
    let q = k.writer.as_ref().unwrap().asked(ask::DRAFT).remove(0);
    for part in ["Lewis guns and 10,000 bullets", "second tallest living bird", IDEA, "5 to 12 words per sentence"] {
        assert!(q.contains(part), "the writer never read \"{part}\"");
    }
    assert!(!q.contains("Fertile Crescent"), "the article about wheat does not belong to the story");
}

/// The number of a sentence in the question for small corrections.
fn small_number(question: &str, part: &str) -> String {
    question.lines().find(|l| l.contains(part) && l.starts_with(|c: char| c.is_ascii_digit())).and_then(|l| l.split('.').next()).unwrap_or("0").to_string()
}

/// A writer that corrects one sentence: "from" becomes "to".
fn corrects(w: ScriptedWriter, from: &'static str, to: &'static str) -> ScriptedWriter {
    w.on_question(ask::SMALL, move |q| {
        let old = q.lines().find(|l| l.contains(from) && l.starts_with(|c: char| c.is_ascii_digit())).and_then(|l| l.split_once(". ")).map(|x| x.1.to_string()).unwrap_or_default();
        format!("{} | {}", small_number(q, from), old.replace(from, to))
    })
}

#[test]
fn only_the_sentence_with_an_invented_number_is_written_again() {
    let k = studio(corrects(good().on(ask::DRAFT, &GOOD.replace("10,000 bullets", "45,000 bullets")), "45,000", "10,000"));
    let (script, _) = write(&k).unwrap();
    let again = k.writer.as_ref().unwrap().asked(ask::SMALL);
    assert_eq!((again.len(), asked(&k, ask::DRAFT), asked(&k, ask::AGAIN)), (1, 1, 0), "one small question, no second draft");
    let list = again[0].split("Fix these problems").nth(1).unwrap();
    assert!(list.contains("not in the FACTS") && list.contains("45000") && list.contains("(sentence "), "{list}");
    assert!(script.contains("10,000") && !script.contains("45,000"), "the corrected text must be used");
    // everything else is what it was
    let clean = studio(good());
    assert_eq!(script, write(&clean).unwrap().0);
}

#[test]
fn an_invented_name_is_sent_back() {
    let k = studio(corrects(good().on(ask::DRAFT, &GOOD.replace("Major Meredith", "Major Thunderbolt")), "Thunderbolt", "Meredith"));
    let (script, _) = write(&k).unwrap();
    assert!(k.writer.as_ref().unwrap().asked(ask::SMALL)[0].contains("Thunderbolt"));
    assert!(script.contains("Meredith") && !script.contains("Thunderbolt"));
}

#[test]
fn a_correction_with_a_new_mistake_is_not_taken() {
    // first a worse sentence, then none that helps: the whole text is asked for once
    let k = studio(corrects(good().on(ask::DRAFT, &GOOD.replace("10,000 bullets", "45,000 bullets")), "45,000", "99,000").on(ask::AGAIN, GOOD));
    let (script, _) = write(&k).unwrap();
    assert!(!script.contains("99,000") && script.contains("10,000"));
    assert_eq!((asked(&k, ask::SMALL), asked(&k, ask::AGAIN)), (1, 1));
}

#[test]
fn a_writer_that_never_learns_does_not_get_a_fourth_chance() {
    let bad = GOOD.replace("10,000 bullets", "45,000 bullets");
    let k = studio(good().on(ask::DRAFT, &bad).on(ask::SMALL, "I think it is fine."));
    let (_, warnings) = write(&k).unwrap();
    // the draft, a small correction that is none, the same draft again
    assert_eq!((asked(&k, ask::SMALL), asked(&k, ask::AGAIN)), (1, 1));
    assert!(warnings.iter().any(|w| w.contains("45000")), "the user hears about what is left: {warnings:?}");
}

#[test]
fn the_next_story_hears_about_the_last_mistakes() {
    let bad = GOOD.replace("10,000 bullets", "45,000 bullets");
    let k = studio(corrects(good().on(ask::DRAFT, &bad), "45,000", "10,000"));
    for _ in 0..3 {
        write(&k).unwrap();
    }
    let q = k.writer.as_ref().unwrap().asked(ask::DRAFT);
    assert!(!q[0].contains("MISTAKES OF YOUR LAST DRAFTS") && q[2].contains("names and numbers that are not in the FACTS"));
}

#[test]
fn every_question_about_a_story_begins_with_the_same_facts() {
    let k = studio(corrects(liar().on(ask::REPAIR, &format!("1 | {TRUTH}")), "x", "y"));
    write(&k).unwrap();
    let w = k.writer.as_ref().unwrap();
    let all: Vec<String> = [ask::DRAFT, ask::CHECK, ask::REPAIR].iter().flat_map(|a| w.asked(a)).collect();
    assert_eq!(all.len(), 4);
    let facts = all[0].find("Write the narration for one video").unwrap();
    assert!(facts > 1000 && all.iter().all(|q| q[..facts] == all[0][..facts]), "a writer reads the facts only once when the beginning is the same");
}

/// The second reading finds a sentence that has no wrong number and no wrong name.
const LIE: &str = "The emus had a secret plan.";
const TRUTH: &str = "The emus just ran away.";

fn liar() -> ScriptedWriter {
    good().on(ask::DRAFT, &GOOD.replace("The birds split into small groups and ran.", LIE)).on_question(ask::CHECK, |q| number(q, LIE).map_or("NONE".into(), |n| format!("{n} | a secret plan")))
}

#[test]
fn a_sentence_that_the_facts_do_not_know_is_replaced() {
    let k = studio(liar().on(ask::REPAIR, &format!("1 | {TRUTH}")));
    let (_, warnings) = write(&k).unwrap();
    let told = k.studio.read_script(CHANNEL, "war-australia-lost-birds").unwrap().narration();
    assert!(told.contains(TRUTH) && !told.contains(LIE), "{told}");
    // only this one was written again, and the new one was read again too
    assert_eq!((asked(&k, ask::REPAIR), asked(&k, ask::CHECK)), (1, 2));
    let second = k.writer.as_ref().unwrap().asked(ask::CHECK).remove(1);
    let list = second.split("one numbered sentence per line:").nth(1).unwrap();
    assert!(list.contains(&format!("1. {TRUTH}")) && !list.contains("\n2. "), "what was right is not read again: {list}");
    assert!(k.writer.as_ref().unwrap().asked(ask::REPAIR)[0].contains("a secret plan"));
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn what_stays_invented_is_told_to_the_user() {
    let k = studio(liar().on(ask::REPAIR, &format!("1 | {LIE}")));
    let (_, warnings) = write(&k).unwrap();
    assert!(warnings.len() == 1 && warnings[0].contains(LIE), "{warnings:?}");
}

#[test]
fn a_bad_answer_gives_a_clear_message_and_no_half_script() {
    let no_scenes = GOOD.split_inclusive("---\n").next().unwrap();
    for (what, w, message) in [
        ("nonsense", good().on(ask::DRAFT, "Sure! I would love to help you with that."), "did not follow the format"),
        ("nothing", good().on(ask::DRAFT, ""), "did not follow the format"),
        ("only a header", good().on(ask::DRAFT, no_scenes), "no scenes"),
        ("an error", good().fails(ask::DRAFT, "the model does not answer"), "the model does not answer"),
        ("an error while checking", good().fails(ask::CHECK, "the model fell asleep"), "the model fell asleep"),
    ] {
        let k = studio(w);
        let e = write(&k).map(|x| x.0).expect_err(what);
        assert!(format!("{e:#}").contains(message), "{what}: {e:#}");
        assert!(k.studio.videos(CHANNEL).unwrap().is_empty(), "{what} left something behind");
    }
}

#[test]
fn no_article_no_story() {
    for w in [good().on(ask::CHOOSE, "NONE"), good().on(ask::CHOOSE, "I am not sure.")] {
        let k = studio(w);
        let e = write(&k).unwrap_err();
        assert!(format!("{e:#}").contains("I found no article"), "{e:#}");
        assert_eq!(asked(&k, ask::DRAFT), 0, "without facts nothing is written");
    }
}

#[test]
fn hints_move_the_actors_and_a_missing_answer_does_not_matter() {
    let k = studio(good().on(ask::HINTS, "1 | general | crazy | facepalm | none\n2 | nobody | singing | flying | xyzzy\nblah"));
    let (script, _) = write(&k).unwrap();
    let first = script.split("---").nth(1).unwrap().lines().find(|l| l.contains("1932,")).unwrap();
    assert!(first.contains("face=crazy") && first.contains("b "), "{first}");
    assert!(!script.contains("singing") && !script.contains("xyzzy"), "only what exists is used");
    let k = studio(good().fails(ask::HINTS, "too tired"));
    assert!(write(&k).is_ok(), "the rules can do it alone");
}

/// Everything in it is true, but three sentences in a row begin with "they".
fn flat() -> String {
    GOOD.replace("The birds won.", "They came at night. They came in rows. They won.")
}

#[test]
fn the_editor_is_only_asked_when_something_is_not_well_told() {
    let k = studio(good());
    write(&k).unwrap();
    assert_eq!(asked(&k, "editor of this story"), 0, "a good story costs nothing");

    let answer = |q: &str| format!("{} | So the birds won.\nOPEN | Australia once lost a war to birds.\nOPEN | In 1850 birds won a war.\nBEST | 1", small_number(q, "They won."));
    let k = studio(good().on(ask::DRAFT, &flat()).on_question(ask::EDIT, answer));
    let (script, _) = write(&k).unwrap();
    let told = studio_domain::script::parse(&script).unwrap().narration();
    assert!(told.starts_with("Australia once lost a war to birds. They came at night. They came in rows. So the birds won."), "{told}");
    // the new sentences are read against the articles like all others
    let checks = k.writer.as_ref().unwrap().asked(ask::CHECK);
    assert!(checks.len() == 2 && checks[1].contains("1. So the birds won.\n2. Australia once lost a war to birds.\n\nCompare"));

    // and what the articles do not know is not taken, only that
    let k = studio(good().on(ask::DRAFT, &flat()).on_question(ask::EDIT, answer).on(ask::CHECK, "NONE").then("2 | once lost"));
    let told = studio_domain::script::parse(&write(&k).unwrap().0).unwrap().narration();
    assert!(told.starts_with("In 1932, Australia went to war with birds. They came at night. They came in rows. So the birds won."), "{told}");

    // what the user wrote stays, and nobody is asked for something else
    let k = studio(good().on(ask::DRAFT, &flat()).on("editor of this story", "BEST | 1\nOPEN | Australia once lost a war to birds."));
    let facts = k.studio.find_facts(IDEA).unwrap();
    let wish = Wish { opening: "Guess who won this war.".into(), ..Default::default() };
    let d = k.studio.draft(&Brief { topic: IDEA, facts: &facts, wish: &wish, channel: &k.channel().unwrap(), kind: &k.studio.kind("story"), rounds: 3, before: &[] }, &|_: &str| true).unwrap();
    assert!(d.text.contains("Guess who won this war.") && asked(&k, ask::EDIT) == 0 && asked(&k, "editor of this story") == 1);

    // an editor that is ill does not cost the story
    let k = studio(good().on(ask::DRAFT, &flat()).fails(ask::EDIT, "too tired"));
    assert!(write(&k).unwrap().0.contains("They came in rows."));
}

#[test]
fn a_story_that_lost_its_last_joke_gets_a_new_one() {
    const LAST: &str = "It earned the place.";
    assert!(GOOD.trim_end().ends_with(LAST), "the story ends with something else now");
    let w = good()
        .on(ask::DRAFT, &GOOD.replace(LAST, "It paid for the place with a secret gold mine."))
        .on_question(ask::CHECK, |q| number(q, "a secret gold mine").map_or("NONE".into(), |n| format!("{n} | a secret gold mine")))
        .on(ask::REPAIR, "1 | DELETE")
        .on("editor of this story", "BEST | 0\nEND | Nobody asked for a second war.");
    let (script, warnings) = write(&studio(w)).unwrap();
    let told = studio_domain::script::parse(&script).unwrap().narration();
    assert!(told.trim_end().ends_with("Australia. Nobody asked for a second war."), "{told}");
    // the user hears what nobody could check
    assert!(warnings.iter().any(|w| w.contains("stays as a joke") && w.contains("Nobody asked for a second war.")), "{warnings:?}");
}

/// Listens to the scenes that are ready while the story is being written.
struct Hearer(std::sync::Mutex<Vec<usize>>);

impl Audience for Hearer {
    fn note(&self, _: &str) -> bool {
        true
    }
    fn scenes(&self, text: &str) {
        self.0.lock().unwrap().push(text.matches("\n[").count());
    }
}

#[test]
fn every_scene_is_handed_on_as_soon_as_it_is_complete() {
    let k = studio(good());
    let facts = k.studio.find_facts(IDEA).unwrap();
    let to = Hearer(Default::default());
    k.studio.draft(&Brief { topic: IDEA, facts: &facts, wish: &Wish::default(), channel: &k.channel().unwrap(), kind: &k.studio.kind("story"), rounds: 3, before: &[] }, &to).unwrap();
    // one more each time while it grows, and in the end the whole story
    assert_eq!(to.0.into_inner().unwrap(), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
}

/// Says stop after some messages.
struct Counter {
    most: usize,
    came: AtomicUsize,
}

impl Audience for Counter {
    fn note(&self, _: &str) -> bool {
        self.came.fetch_add(1, Relaxed) < self.most
    }
    fn typed(&self, text: &str) -> bool {
        self.note(text)
    }
}

/// A draft for somebody who says stop after "n" messages. Answers how many came.
fn stop_after(draft: &str, n: usize) -> (usize, anyhow::Result<String>) {
    // a story that needs every kind of question
    let w = liar().on(ask::REPAIR, &format!("1 | {TRUTH}")).on(ask::EDIT, "BEST | 0").on(ask::DRAFT, draft);
    let k = studio(w);
    let count = Counter { most: n, came: AtomicUsize::new(0) };
    let facts = k.studio.find_facts(IDEA).unwrap();
    let d = k.studio.draft(&Brief { topic: IDEA, facts: &facts, wish: &Wish::default(), channel: &k.channel().unwrap(), kind: &k.studio.kind("story"), rounds: 3, before: &[] }, &count);
    (count.came.load(Relaxed), d.map(|d| d.text))
}

#[test]
fn stopping_works_at_every_moment_of_the_writing() {
    // as long as one studio is open, the others share its art engine
    let _open = Kit::new().unwrap();
    let draft = flat().replace("The birds split into small groups and ran.", LIE);
    let (all, done) = stop_after(&draft, usize::MAX);
    assert!(done.unwrap().contains(TRUTH) && all > 20);
    for n in 0..all {
        let (came, r) = stop_after(&draft, n);
        let e = r.expect_err(&format!("stopped after {n} of {all}, and it went on"));
        assert!(format!("{e:#}").ends_with("stopped"), "{e:#}");
        assert_eq!(came, n + 1, "it did not stop at once");
    }
}

#[test]
fn ideas_are_only_what_can_be_looked_up() {
    let k = studio(ScriptedWriter::new().on("channel needs ideas", "1. **Emu War** | Australia fought birds\nMoon Cheese Riot | never happened\nWheat | grass that won\nno line of the form"));
    let kind = k.studio.kind("story");
    let ideas = k.studio.ideas(&k.channel().unwrap(), &kind, &[], "Wikipedia, \"Wheat\"").unwrap();
    assert_eq!(ideas.iter().map(|i| (i.topic.as_str(), i.hook.as_str())).collect::<Vec<_>>(), [("Emu War", "Australia fought birds")], "invented topics and used ones are no ideas");
}

#[test]
fn a_new_version_of_a_sentence_brings_no_new_numbers() {
    let k = studio(ScriptedWriter::new().on("rewrite only this sentence", "1. Two guns came along.\n2. In 1987 came two guns.\nHe sent two guns."));
    let new = k.studio.rewrite("He sent two guns.", "funnier", "The minister said yes. He sent two guns.").unwrap();
    assert_eq!(new, ["Two guns came along."]);
}
