//! Stories that never happened: superpowers, visitors from space, somebody who is far too clever.
//! The user decides for every video whether it must be true, and says so openly in the end.
use crate::{IDEA, good, studio};
use anyhow::{Result, bail};
use std::sync::Arc;
use studio_app::audience::Audience;
use studio_app::write::How;
use studio_domain::library::Topic;
use studio_domain::plan::Ready;
use studio_domain::ports::FactSource;
use studio_domain::script::{Script, print};
use studio_domain::truth::Truth;
use studio_testkit::writer::{ScriptedWriter, ask};
use studio_testkit::{CHANNEL, Kit};

const TALE: &str = include_str!("../../../../tests/scripts/aliens-in-traffic.txt");
const ALIENS: &str = "aliens attack the Earth and get stuck in traffic";

/// Finds no article, and can invent.
fn teller() -> ScriptedWriter {
    // "own:" comes from the studio, not from the writer
    good().on(ask::CHOOSE, "NONE").on(ask::DRAFT, &TALE.replace("own: fiction\n", ""))
}

fn write(k: &Kit, topic: &str, truth: Truth) -> Result<(Script, Vec<String>)> {
    let (slug, warnings) = k.studio.write(topic, "", CHANNEL, &How { truth, ..Default::default() }, 3)?;
    Ok((k.studio.read_script(CHANNEL, &slug)?, warnings))
}

fn asked(k: &Kit, words: &str) -> Vec<String> {
    k.writer.as_ref().unwrap().asked(words)
}

#[test]
fn the_page_and_the_command_line_use_the_same_words() {
    for (t, word, ..) in studio_domain::truth::TRUTHS {
        assert_eq!(serde_json::to_string(&t).unwrap(), format!("\"{word}\""));
    }
}

/// An encyclopedia that nobody can reach.
struct Offline;

impl FactSource for Offline {
    fn search(&self, _: &str) -> Result<Vec<(String, String)>> {
        bail!("no network")
    }
    fn titles(&self, _: &[String]) -> Result<Vec<Option<String>>> {
        bail!("no network")
    }
    fn page(&self, _: &str) -> Result<Option<(String, String, String)>> {
        bail!("no network")
    }
}

#[test]
fn an_invented_story_asks_nobody_whether_it_is_true() {
    let k = studio(teller());
    let (s, warnings) = write(&k, ALIENS, Truth::Invented).unwrap();
    for (what, words) in [("a search", ask::SEARCH), ("a choice", ask::CHOOSE), ("a check", ask::CHECK), ("a repair", ask::REPAIR), ("a correction", ask::SMALL)] {
        assert!(asked(&k, words).is_empty(), "{what} makes no sense here");
    }
    assert!(warnings.is_empty(), "its names and numbers are no mistakes: {warnings:?}");
    let q = asked(&k, ask::DRAFT).remove(0);
    assert!(q.contains("Everything is made up") && q.contains(ALIENS), "{q}");
    assert!(!q.contains("FACTS"), "there are none: {q}");
    assert!(s.narration().contains("a clerk named Dora") && s.narration().contains("600 spaces"));

    // everybody can see that it is invented, and it needs no source
    assert_eq!((s.get("own"), s.sources.len()), ("fiction", 0));
    let slug = &k.studio.videos(CHANNEL).unwrap()[0];
    let e = k.studio.open_video(CHANNEL, slug).unwrap();
    let b = k.studio.plan(&e).unwrap();
    assert!(k.studio.publisher().description(&e, &b).contains("This story is invented."));
    let said: Vec<String> = k.studio.earning(&e, 80.0).into_iter().map(|n| n.text).collect();
    assert!(said.iter().any(|t| t.contains("invented story")) && !said.iter().any(|t| t.contains("No source") || t.contains("joke")), "{said:?}");
    let (actors, places) = k.studio.artist.vocabulary();
    let found = studio_domain::lint::lint(&e.script, &actors, &places);
    assert!(!found.iter().any(|f| f.message.contains("source")), "nothing asks for a source");
}

#[test]
fn a_missing_article_stops_only_a_story_that_must_be_true() {
    let k = studio(teller());
    let no = format!("{:#}", write(&k, ALIENS, Truth::Only).unwrap_err());
    assert!(no.contains("I found no article") && no.contains("choose \"Invented\""), "{no}");
    assert!(asked(&k, ask::DRAFT).is_empty());

    let (s, warnings) = write(&k, ALIENS, Truth::Found).unwrap();
    assert_eq!(s.get("own"), "fiction");
    assert!(warnings.len() == 1 && warnings[0].contains("I found nothing about this, so I invented the story"), "{warnings:?}");
}

#[test]
fn nobody_can_look_it_up_and_the_video_is_made_anyway() {
    let mut k = studio(teller());
    k.studio.facts = studio_app::slot::Slot::from(Arc::new(Offline) as Arc<dyn FactSource>);
    assert!(format!("{:#}", write(&k, IDEA, Truth::Only).unwrap_err()).contains("no network"));
    let (s, warnings) = write(&k, IDEA, Truth::Found).unwrap();
    assert_eq!(s.get("own"), "fiction");
    assert!(warnings[0].contains("(no network)"), "the user hears that nobody could look: {warnings:?}");
    // and for an invented story it does not matter at all
    assert!(write(&k, IDEA, Truth::Invented).unwrap().1.is_empty());
}

#[test]
fn what_is_found_is_told_as_it_was() {
    let (a, b) = (studio(good()), studio(good()));
    let (only, found) = (write(&a, IDEA, Truth::Only).unwrap(), write(&b, IDEA, Truth::Found).unwrap());
    assert_eq!(only, found, "a true story is the same true story");
    assert!(found.0.get("own").is_empty() && found.0.sources.len() == 2);
    assert_eq!(asked(&b, ask::CHECK).len(), 1, "and it is checked");
    // a check that breaks costs only the story that must be true
    let k = studio(good().fails(ask::CHECK, "the model fell asleep"));
    assert!(write(&k, IDEA, Truth::Only).is_err());
    let (s, warnings) = write(&k, IDEA, Truth::Found).unwrap();
    assert!(s.narration().contains("10,000 bullets") && warnings.iter().any(|w| w.contains("the model fell asleep")), "{warnings:?}");
}

#[test]
fn a_way_that_only_tells_the_truth_stays_strict() {
    let k = studio(teller());
    let s = &k.studio;
    let tales: Vec<String> = s.kinds().into_iter().filter(|k| k.tale.is_some()).map(|k| k.id).collect();
    assert_eq!(tales, ["story", "you-are-there", "countdown"]);
    for id in &tales {
        let t = s.kind(id).with(Truth::Invented);
        assert!(t.invented() && t.fun() && t.id == *id && !t.rules.contains("FACTS") && !t.about.contains("true"), "{id}");
        assert!(!t.hint.is_empty() && t.topics.len() > 4 && t.instead().is_none(), "{id}");
        assert_eq!(s.kind(id).with(Truth::Only).facts, s.kind(id).facts);
    }
    // a quiz with invented answers would be a lie
    for t in [Truth::Found, Truth::Invented] {
        let quiz = s.kind("quiz").with(t);
        assert!(!quiz.fun() && quiz.instead().is_none());
        assert!(s.basis(ALIENS, &s.kind("how-it-works").with(t), &[]).is_err());
    }
}

#[test]
fn a_topic_remembers_that_it_is_invented() {
    let k = studio(teller().on("ideas for invented stories", "A dentist can stop time for 4 seconds | He uses all of them for parking\n**Aliens return a lost umbrella** | It was mine\nno line of the form"));
    let (s, c) = (&k.studio, k.channel().unwrap());
    let all = s.find_topics(&c, Truth::Invented).unwrap();
    let new: Vec<&Topic> = all.iter().filter(|t| t.invented).collect();
    assert_eq!(new.iter().map(|t| t.topic.as_str()).collect::<std::collections::BTreeSet<_>>(), ["A dentist can stop time for 4 seconds", "Aliens return a lost umbrella"].into());
    assert!(asked(&k, "Wikipedia").is_empty());
    // whoever tells it does not need to say it again
    let (told, _) = write(&k, "aliens return a lost umbrella", Truth::Only).unwrap();
    assert_eq!(told.get("own"), "fiction");
    // a person can add one too, and it is still known when its channel is gone
    s.add_topic(&c, Topic { topic: "A cat is elected".into(), invented: true, ..Default::default() }).unwrap();
    s.retire(CHANNEL, "").unwrap();
    let left = s.library.topics("story").unwrap();
    for t in ["A cat is elected", "Aliens Attacked and Met Traffic"] {
        assert!(left.iter().any(|x| x.topic == t && x.invented), "{t}: {left:?}");
    }
}

/// A long video: a frame, chapters, and the story again and again.
fn novelist() -> ScriptedWriter {
    let names = ["The ship", "The road", "The ticket", "The letter", "The museum", "The return", "The bill", "The end"];
    let chapters: String = names.iter().map(|n| format!("{n} of Dora | Dora meets the aliens again and it gets worse\n")).collect();
    teller()
        .on("needs chapters. turns everything around.", &chapters)
        .on("video of ten minutes needs chapters documented", "Nothing at all | never happened")
        .on("write the words that hold them together", "title: Dora and the Aliens\nabout: Two sentences. Here they are.\ntags: a, b\nthumb: DORA|WINS\nINTRO: The aliens came on a Monday. Dora was at work. Wait for the last part.\nEND: Nobody thanked her. She did not expect it.")
        .on(ask::PITCH, "The Aliens Lost Everything | NO WAY | OUT\nBEST | 1")
}

#[test]
fn a_long_video_can_be_one_invented_story() {
    let to = |_: &str| true;
    for truth in [Truth::Invented, Truth::Found] {
        let k = studio(novelist());
        let (s, c) = (&k.studio, k.channel().unwrap());
        let kind = s.kind("story").with(truth);
        let (chapters, warnings) = s.write_chapters("aliens against Dora", &c, &kind, &[], &[], &to).unwrap();
        assert!(chapters.len() >= 6 && chapters.iter().all(|c| c.invented));
        assert_eq!(warnings.iter().filter(|w| w.contains("so I invented the story")).count(), usize::from(truth == Truth::Found), "{warnings:?}");
        let (long, _) = s.join_chapters("aliens against Dora", &c, &kind, &chapters, &|| true).unwrap();
        assert_eq!((long.get("own"), long.get("title")), ("fiction", "The Aliens Lost Everything"), "the first title had no danger in it");
        let q = asked(&k, ask::DRAFT).pop().unwrap();
        assert!(q.contains("their names and the rules of this world stay") && q.contains("Dora meets the aliens again"), "{q}");
        assert!(!asked(&k, "write the words that hold them together")[0].contains("curious, true"));
    }
    // only what must be true ends here
    let k = studio(novelist());
    let kind = k.studio.kind("story");
    let no = k.studio.write_chapters("aliens against Dora", &k.channel().unwrap(), &kind, &[], &[], &to).err().unwrap();
    assert!(no.to_string().contains("too few true stories"), "{no:#}");
}

const HOLD: &str = "write the words that hold them together";

#[test]
fn a_bad_answer_does_not_cost_the_chapters() {
    let to = |_: &str| true;
    let long = |w: ScriptedWriter| {
        let k = studio(w);
        let c = k.channel().unwrap();
        let kind = k.studio.kind("story").with(Truth::Invented);
        let chapters = k.studio.write_chapters("aliens against Dora", &c, &kind, &[], &[], &to).unwrap().0;
        let r = k.studio.join_chapters("aliens against Dora", &c, &kind, &chapters, &|| true).unwrap();
        (k, chapters.len(), r)
    };
    // it is asked for once more, and told what was wrong
    let (k, _, (s, warnings)) = long(novelist().on(HOLD, "Sure! I would love to.").then("Title: Dora Escapes\nIntro:\nThe aliens came on a Monday.\nDora ran."));
    assert!(s.narration().contains("The aliens came on a Monday. Dora ran.") && warnings.is_empty(), "{warnings:?}");
    let asked = asked(&k, HOLD);
    assert!(asked.len() == 2 && asked[1].contains("could not be read"));
    // the writer never finds the form, or does not answer at all: simple words, and the video is complete
    for w in [novelist().on(HOLD, "Sure! I would love to."), novelist().fails(HOLD, "the limit is used up")] {
        let (_, n, (s, warnings)) = long(w);
        assert_eq!(s.scenes.iter().filter(|x| x.args.contains_key("chapter")).count(), n);
        assert!(s.narration().contains(&format!("Here are {n} stories, one after the other. Stay for the last one.")), "{}", s.narration());
        assert!(warnings.len() == 1 && warnings[0].contains("change them as you like"), "{warnings:?}");
        assert!(!s.get("title").is_empty() && !s.get("about").is_empty() && !s.get("tags").is_empty());
    }
    // a stop is a stop
    let k = studio(novelist());
    let (c, kind) = (k.channel().unwrap(), k.studio.kind("story").with(Truth::Invented));
    let chapters = k.studio.write_chapters("aliens against Dora", &c, &kind, &[], &[], &to).unwrap().0;
    assert!(k.studio.join_chapters("aliens against Dora", &c, &kind, &chapters, &|| false).unwrap_err().to_string().ends_with("stopped"));
}

/// Remembers the chapters that are ready.
#[derive(Default)]
struct Keeper(std::cell::RefCell<Vec<Ready>>);
impl Audience for Keeper {
    fn note(&self, _: &str) -> bool {
        true
    }
    fn kept(&self, chapter: Ready) {
        self.0.borrow_mut().push(chapter);
    }
}

#[test]
fn whoever_begins_again_goes_on_after_the_ready_chapters() {
    let k = studio(novelist());
    let (s, c) = (&k.studio, k.channel().unwrap());
    let kind = s.kind("story").with(Truth::Invented);
    let mine = ["Dora and the ship | it lands", "Dora and the road | it is closed", "Dora and the bill | it is long", "Dora and the end | it is late"].map(String::from);
    let first = Keeper::default();
    let (all, _) = s.write_chapters("aliens against Dora", &c, &kind, &mine, &[], &first).unwrap();
    let ready = first.0.take();
    assert_eq!(ready.iter().map(|r| r.script.clone()).collect::<Vec<_>>(), all.iter().map(|c| print(&c.script)).collect::<Vec<_>>());
    assert_eq!(ready[0].topic, "Dora and the ship");
    assert!(s.videos(CHANNEL).unwrap().is_empty(), "a chapter is no video in the list");
    // two were ready: only the other two are written
    let (before, again) = (asked(&k, ask::DRAFT).len(), Keeper::default());
    let (told, _) = s.write_chapters("aliens against Dora", &c, &kind, &mine, &ready[..2], &again).unwrap();
    assert_eq!((told.len(), again.0.borrow().len(), asked(&k, ask::DRAFT).len() - before), (4, 2, 2));
    assert!((0..2).all(|i| print(&told[i].script) == print(&all[i].script)));
    assert!(told[0].invented && told[0].seconds > 5.0);
    // all were ready: nobody is asked
    let before = asked(&k, "").len();
    assert_eq!(s.write_chapters("aliens against Dora", &c, &kind, &mine, &ready, &Keeper::default()).unwrap().0.len(), 4);
    assert_eq!(asked(&k, "").len(), before);
}

#[test]
fn a_chapter_that_nobody_knows_is_invented_between_true_ones() {
    let k = studio(novelist().on(ask::DRAFT, crate::GOOD).then(&TALE.replace("own: fiction\n", "")));
    let (s, c) = (&k.studio, k.channel().unwrap());
    let mine = ["Emu War", "Dora and the aliens | they get a ticket", "Dora again | the bill"].map(String::from);
    let to = |_: &str| true;
    let (chapters, warnings) = s.write_chapters("wars that went wrong", &c, &s.kind("story").with(Truth::Found), &mine, &[], &to).unwrap();
    assert_eq!(chapters.iter().map(|c| c.invented).collect::<Vec<_>>(), [false, true, true]);
    assert_eq!(warnings.iter().filter(|w| w.contains("so I invented the story")).count(), 2, "{warnings:?}");
    let (long, _) = s.join_chapters("wars that went wrong", &c, &s.kind("story"), &chapters, &|| true).unwrap();
    s.save_script(CHANNEL, "long", &long).unwrap();
    let e = s.open_video(CHANNEL, "long").unwrap();
    let text = s.publisher().description(&e, &s.plan(&e).unwrap());
    assert!(text.contains("Some of this is invented.") && text.contains("\"Emu War\""), "{text}");
}
