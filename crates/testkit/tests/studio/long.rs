//! A long video of one story: it is about what was asked for, from its beginning to its end.
use crate::{IDEA, good, studio};
use std::cell::RefCell;
use studio_app::audience::Audience;
use studio_app::long::Chapter;
use studio_domain::plan::{Ready, Wish};
use studio_domain::script::{Script, print};
use studio_domain::truth::Truth;
use studio_testkit::writer::{ScriptedWriter, ask};
use studio_testkit::{CHANNEL, Kit};

const MORE: &str = r#""a documentary of ten minutes tells this story""#;
const MARK: &str = r#""which of these paragraphs make this story deeper""#;
const PLAN: &str = r#""plan the whole story before anybody writes it""#;
const SHORT: &str = r#""the video is too short""#;
const BESIDE: &str = r#""write what stands beside it on youtube""#;

fn plan(n: usize) -> String {
    let what = ["The farmers ask Sir George Pearce for soldiers", "Major Meredith gets two Lewis guns and 10,000 bullets", "The gun on the truck cannot catch the birds"];
    format!("QUESTION | Can two guns stop 20,000 birds?\n{}", (1..=n).map(|i| format!("{i}. **Day {i}** | {}\n", what[(i - 1) % 3])).collect::<String>())
}

fn teller(parts: usize) -> ScriptedWriter {
    good()
        .on(MORE, "STORY | Emu\nBACKGROUND | Wheat | how farmers grow wheat\nSTORY | Nothing at all\nSEARCH | emu war")
        .on(MARK, "1, 2")
        .on(PLAN, &plan(parts))
        .on(SHORT, "NONE")
        .on(BESIDE, "title: Two Guns Against 20,000 Birds\nabout: One war. The birds won it.\ntags: emu, war\nthumb: NO WAY|OUT")
        .on(ask::PITCH, "The Army Lost Everything | NO WAY | OUT\nBEST | 1")
}

fn asked(k: &Kit, words: &str) -> Vec<String> {
    k.writer.as_ref().unwrap().asked(words)
}

fn told(k: &Kit, wish: &Wish, ready: &[Ready], to: &dyn Audience) -> (Vec<Chapter>, Vec<String>) {
    k.studio.write_story(IDEA, &k.channel().unwrap(), &k.studio.kind("story"), wish, ready, to).unwrap()
}

fn joined(k: &Kit, parts: &[Chapter]) -> Script {
    k.studio.join_story(IDEA, &k.channel().unwrap(), &k.studio.kind("story"), parts, &|| true).unwrap().0
}

#[test]
fn a_long_video_tells_the_one_story_that_was_asked_for() {
    let k = studio(teller(8));
    let to = |_: &str| true;
    let (parts, _) = told(&k, &Wish::default(), &[], &to);
    assert_eq!(parts.iter().map(|p| p.script.get("title").to_string()).collect::<Vec<_>>(), (1..=8).map(|i| format!("Day {i}")).collect::<Vec<_>>());
    // nobody looks for other stories, and every part knows the whole and its own place in it
    assert!(asked(&k, "documented events").is_empty());
    let q = asked(&k, ask::DRAFT);
    assert_eq!(q.len(), 8);
    for (i, q) in q.iter().enumerate() {
        assert!(q.contains(&format!("THIS IS PART {} OF 8 OF ONE LONG VIDEO", i + 1)) && q.contains(IDEA) && q.contains(&format!("{}. Day {}: ", i + 1, i + 1)), "{q}");
        assert_eq!((q.contains("THE HOOK."), q.contains("HOW THIS PART BEGINS")), (i == 0, i > 0), "only the first one opens the video");
        assert_eq!((q.contains("The story is not over"), q.contains("The last sentence is the last one of the video")), (i < 7, i == 7), "only the last one ends it");
        assert_eq!((q.contains("These words come right before yours"), q.contains("This was told before")), (i > 0, i > 1));
        assert!(q.contains("Can two guns stop 20,000 birds?"), "the question holds all parts together");
    }

    // one script: nothing is included, nobody counts stories, and the marks are the names of the plan
    let s = joined(&k, &parts);
    assert!(k.studio.videos(CHANNEL).unwrap().is_empty(), "the parts are no videos");
    assert!(s.scenes.iter().all(|x| x.include.is_empty()) && !s.narration().contains("stories"));
    let marks: Vec<&String> = s.scenes.iter().filter_map(|x| x.args.get("chapter")).collect();
    assert_eq!((marks.len(), marks[0].as_str(), marks[7].as_str()), (8, "Day 1", "Day 8"));
    assert_eq!((s.get("length"), s.get("title"), s.get("own"), s.get("shape")), ("long", "Two Guns Against 20,000 Birds", "", ""));
    assert_eq!(s.sources.iter().filter(|x| x.contains("\"Emu War\"")).count(), 1, "every article once: {:?}", s.sources);

    // it survives the list, and YouTube gets its marks from the first second on
    k.studio.save_script(CHANNEL, "long", &s).unwrap();
    let e = k.studio.open_video(CHANNEL, "long").unwrap();
    assert_eq!(e.script.narration(), s.narration());
    let text = k.studio.publisher().description(&e, &k.studio.plan(&e).unwrap());
    assert!(text.contains("\n0:00 Day 1\n") && !text.contains("Intro"), "{text}");
    // another title is about the story, not about eight of them
    k.studio.titles(&e, &|| true).unwrap();
    assert!(!asked(&k, ask::PITCH).pop().unwrap().contains("stories one after the other"));
}

#[test]
fn a_story_that_is_too_small_stays_short_and_the_user_hears_it() {
    let k = studio(teller(3));
    let to = |_: &str| true;
    let (parts, warnings) = told(&k, &Wish::default(), &[], &to);
    assert_eq!((parts.len(), asked(&k, SHORT).len()), (3, 1), "it is asked once whether there is more");
    assert!(warnings[0].contains("so the video is shorter than 10") && warnings[0].contains("Several stories"), "{warnings:?}");
    // there was more to tell: it comes before the end
    let k = studio(teller(3).on(SHORT, "The ambush | More than 1,000 emus walk toward a dam near the soldiers\nDay 3 | this one is there already"));
    let (parts, _) = told(&k, &Wish::default(), &[], &to);
    assert_eq!(parts.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["Day 1", "Day 2", "The ambush", "Day 3"]);
    // nothing can be planned: no video of something else
    let k = studio(teller(3).on(PLAN, "I would rather tell you about cats."));
    let no = k.studio.write_story(IDEA, &k.channel().unwrap(), &k.studio.kind("story"), &Wish::default(), &[], &to).err().unwrap();
    assert!(no.to_string().contains("too little about this for a long video"), "{no:#}");
    assert_eq!(asked(&k, PLAN).len(), 2);
}

#[test]
fn the_wishes_of_the_user_are_in_the_part_where_they_belong() {
    let k = studio(teller(3));
    let wish = Wish { opening: "Two guns are not enough.".into(), own: vec!["My uncle drove the truck behind the birds.".into()], points: vec!["The farmers ask".into(), "The truck".into()], ..Default::default() };
    let (parts, _) = told(&k, &wish, &[], &|_: &str| true);
    let q = asked(&k, PLAN).remove(0);
    assert!(q.contains("THE ORDER THAT THE USER WANTS") && q.contains("2. The truck") && q.contains("- My uncle drove"), "{q}");
    let has = |w: &str| asked(&k, ask::DRAFT).iter().map(|q| q.contains(w)).collect::<Vec<_>>();
    assert_eq!(has("- My uncle drove"), [false, false, true]);
    assert_eq!(has("word for word: Two guns are not enough."), [true, false, false]);
    assert!(parts[0].script.narration().starts_with("Two guns are not enough."));
}

#[derive(Default)]
struct Keeper(RefCell<Vec<Ready>>);
impl Audience for Keeper {
    fn note(&self, _: &str) -> bool {
        true
    }
    fn kept(&self, part: Ready) {
        self.0.borrow_mut().push(part);
    }
}

#[test]
fn a_story_that_was_stopped_goes_on_with_the_same_plan() {
    let k = studio(teller(4));
    let first = Keeper::default();
    let (all, _) = told(&k, &Wish::default(), &[], &first);
    let ready = first.0.take();
    assert!(ready.len() == 4 && ready.iter().all(|r| r.slug.is_empty() && r.plan.len() == 5 && r.plan[0].starts_with("QUESTION | ")), "the question of the story is kept with its parts");
    let (drafts, plans, again) = (asked(&k, ask::DRAFT).len(), asked(&k, PLAN).len(), Keeper::default());
    let (told, _) = told(&k, &Wish::default(), &ready[..2], &again);
    assert_eq!((told.len(), again.0.borrow().len()), (4, 2));
    assert_eq!((asked(&k, ask::DRAFT).len() - drafts, asked(&k, PLAN).len() - plans), (2, 0), "what is written is not written again");
    assert!((0..2).all(|i| print(&told[i].script) == print(&all[i].script)));
}

#[test]
fn an_invented_long_video_is_one_story_too() {
    let names = ["The ship", "The road", "The ticket", "The letter", "The museum", "The return", "The bill", "The end"];
    let chapters: String = names.iter().map(|n| format!("{n} of Dora | Dora meets the aliens again and it gets worse\n")).collect();
    let tale = include_str!("../../../../tests/scripts/aliens-in-traffic.txt").replace("own: fiction\n", "");
    let k = studio(teller(8).on(ask::CHOOSE, "NONE").on(ask::DRAFT, &tale).on("needs chapters. turns everything around.", &chapters));
    let (s, c) = (&k.studio, k.channel().unwrap());
    let kind = s.kind("story").with(Truth::Invented);
    let (parts, _) = s.write_story("aliens against Dora", &c, &kind, &Wish::default(), &[], &|_: &str| true).unwrap();
    assert!(parts.len() == 8 && parts.iter().all(|p| p.invented), "the end is told too");
    let (long, _) = s.join_story("aliens against Dora", &c, &kind, &parts, &|| true).unwrap();
    assert!(long.get("own") == "fiction" && long.sources.is_empty() && asked(&k, MORE).is_empty());
}
