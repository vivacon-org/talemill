//! What makes people click and stay: the first ten seconds, the title, and a teaser that brings them
//! to a long video.
use crate::{ARTICLES, GOOD, IDEA, good, studio};
use studio_domain::length::format;
use studio_domain::storyboard::Aspect;
use studio_app::write::How;
use studio_testkit::writer::{ScriptedWriter, ask};
use studio_testkit::{CHANNEL, Kit};

const WAR: &str = "war-australia-lost-birds";

fn asked(k: &Kit, words: &str) -> Vec<String> {
    k.writer.as_ref().unwrap().asked(words)
}

/// A long video with two chapters.
fn long(k: &Kit) {
    k.studio.write(IDEA, "", CHANNEL, &How::default(), 3).unwrap();
    let line = "The rower pulled the boat through the cold water.";
    let other = format!("title: One Boat Against the Storm\nthumb: auto \"HOLD|ON\"\nown: 1\n---\n{}", format!("== sea\n@ you#a l\n{line}\n{line}\n\n").repeat(5));
    k.open("the-boat", &other).unwrap();
    k.open("lost-fights", &format!("title: Two Lost Fights\nlength: long\nown: 1\nthumb: auto \"NO|WAY\"\n---\n== rays\n@ you#a c\nTwo stories.\n\n<< {WAR}\n\n<< the-boat\n")).unwrap();
}

#[test]
fn the_user_decides_whether_a_video_has_a_hook() {
    for calm in [false, true] {
        let k = studio(good());
        k.studio.write(IDEA, "", CHANNEL, &How { calm, ..Default::default() }, 3).unwrap();
        let q = asked(&k, ask::DRAFT).remove(0);
        assert_eq!((q.contains("THE HOOK. Nine of ten"), q.contains("calmly, without a hook")), (!calm, calm), "{q}");
        assert!(q.contains("THE TITLE AND THE THUMB"), "a calm story needs people who click as well");
        let s = k.studio.read_script(CHANNEL, WAR).unwrap();
        assert_eq!(s.get("hook"), if calm { "no" } else { "" });
        // nobody checks for something that is not wanted
        let e = k.studio.open_video(CHANNEL, WAR).unwrap();
        let r = k.studio.check_plan(&e, &k.studio.plan(&e).unwrap(), Aspect::Tall).unwrap();
        assert_eq!(r.checks.iter().any(|c| c.name == "first 10 seconds"), !calm, "{}", r.text());
    }
}

#[test]
fn a_story_that_begins_too_slowly_gets_other_beginnings_to_choose_from() {
    let slow = GOOD.replacen("---\n", "---\n[city]\nThis is a story about a farm. It is a nice farm with a lot of wheat on it. People liked the farm, and the farm liked the people.\n\n", 1);
    let openings = |calm| {
        let k = studio(ScriptedWriter::good(ARTICLES, &slow).on(ask::EDIT, "NONE"));
        k.studio.write(IDEA, "", CHANNEL, &How { calm, ..Default::default() }, 1).unwrap();
        asked(&k, ask::EDIT).iter().filter(|q| q.contains("as if it happened right now, ")).count()
    };
    assert_eq!(openings(true), 0, "who wants a calm beginning gets no other one");
    assert!(openings(false) > 0);
}

#[test]
fn a_title_without_urgency_is_written_again() {
    let weak = GOOD.lines().map(|l| if l.starts_with("title:") { "title: A Walk With Birds" } else if l.starts_with("thumb:") { "thumb: HELLO|BIRDS" } else { l }).collect::<Vec<_>>().join("\n");
    let pairs = "A Nice Farm | GOOD | DAY\nThe Army Lost Everything | NO WAY | OUT\n77 Hours Left | RUN | NOW\nBEST | 3";
    let titled = |w: ScriptedWriter| {
        let k = studio(w);
        let (slug, _) = k.studio.write(IDEA, "", CHANNEL, &How::default(), 3).unwrap();
        let s = k.studio.read_script(CHANNEL, &slug).unwrap();
        (s.get("title").to_string(), s.get("thumb").to_string(), asked(&k, ask::PITCH).len())
    };
    let (title, thumb, n) = titled(ScriptedWriter::good(ARTICLES, &weak).on(ask::PITCH, pairs));
    assert_eq!((title.as_str(), n), ("The Army Lost Everything", 1), "the one with a number that nobody knows is not taken");
    assert!(thumb.ends_with("\"NO WAY|OUT\""), "{thumb}");
    // nothing better: the old one is a title too
    assert_eq!(titled(ScriptedWriter::good(ARTICLES, &weak).fails(ask::PITCH, "no answer")).0, "A Walk With Birds");
    // a good one costs no question
    assert_eq!(titled(good()).2, 0);
}

#[test]
fn a_teaser_stops_before_the_surprise_and_leads_to_the_long_video() {
    let answer = "STOP | 6\nHOOK | The army ran out of time.\nCLIFF | The birds did not run away. So who won?\nTITLE | The Army Had No Chance\nTHUMB | NO WAY | OUT";
    let k = studio(good().on(ask::TEASER, answer));
    long(&k);
    let s = &k.studio;
    let t = s.tease(CHANNEL, "lost-fights", "", &|_| true).unwrap();
    assert_eq!((t.get("title"), t.get("full"), t.get("length"), format(&t)), ("The Army Had No Chance", "lost-fights", "quick", Aspect::Tall));
    let story = s.read_script(CHANNEL, WAR).unwrap().narration();
    let told = t.narration();
    let shown = told.split(" The birds did not run away.").next().unwrap();
    assert!(story.starts_with(shown) || story.contains(shown.split_once(". ").unwrap().1), "{told}");
    assert!(shown.len() < story.len() / 2 && told.contains("So who won?") && told.contains("full video"), "{told}");
    s.save_script(CHANNEL, "teaser-lost-fights", &t).unwrap();

    // it is a video like all others, and its description names the long one
    s.polish_video(CHANNEL, "teaser-lost-fights", &[Aspect::Tall], &|_| true).unwrap();
    let e = s.open_video(CHANNEL, "teaser-lost-fights").unwrap();
    let b = s.plan(&e).unwrap();
    assert!(s.lint(&e).iter().all(|l| l.level != studio_domain::lint::Level::Error), "{:?}", s.lint(&e).iter().map(|l| &l.message).collect::<Vec<_>>());
    assert!((12.0..45.0).contains(&b.duration), "{} s", b.duration);
    assert!(s.publisher().description(&e, &b).contains("Watch the full video: Two Lost Fights"));
    let notes = s.earning(&e, b.duration);
    assert!(notes.iter().any(|n| n.ok && n.text.contains("on purpose")), "{notes:#?}");

    // and the long one is no copy of its own chapters
    let whole = s.open_video(CHANNEL, "lost-fights").unwrap();
    assert!(s.earning(&whole, 600.0).iter().any(|n| n.ok && n.text.contains("The words are new")));

    // the next one shows another chapter, also when the writer has no idea
    assert_eq!(s.teasers(CHANNEL, "lost-fights").iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["teaser-lost-fights"]);
    let second = s.tease(CHANNEL, "lost-fights", "", &|_| true).unwrap();
    assert!(second.narration().contains("The rower pulled the boat"), "{}", second.narration());
    // stopping it stops it, and a Short needs no teaser
    assert!(s.tease(CHANNEL, "lost-fights", "", &|_| false).is_err());
    assert!(s.tease(CHANNEL, WAR, "", &|_| true).err().unwrap().to_string().contains("only a long video"));
}

#[test]
fn a_teaser_needs_no_writer() {
    let mut k = studio(good());
    long(&k);
    k.studio.writer = Default::default();
    let t = k.studio.tease(CHANNEL, "lost-fights", "", &|_| true).unwrap();
    assert_eq!(t.get("title"), "One Boat Against the Storm", "the last chapter is what the beginning promises");
    assert!(t.narration().contains("How does this end?"));
}

/// Three ways to keep people in a story: one of them by itself, those that the user wants, or none.
#[test]
fn the_user_decides_what_keeps_people_in_a_story() {
    let write = |tension: &str, story: &str| {
        let k = studio(ScriptedWriter::good(ARTICLES, story));
        let (_, warnings) = k.studio.write(IDEA, "", CHANNEL, &How { tension: tension.into(), ..Default::default() }, 1).unwrap();
        (asked(&k, ask::DRAFT).remove(0), k.studio.read_script(CHANNEL, WAR).unwrap(), warnings)
    };
    let head = |line: &str| GOOD.replacen("\n---", &format!("\n{line}\n---"), 1);
    // by itself: the writer chooses between two and says which
    let (q, s, _) = write("", &head("tension: falls"));
    assert!(q.contains("WHAT KEEPS PEOPLE WATCHING") && q.contains("Choose the ONE that fits best") && q.contains("Invent nothing for it"), "{q}");
    assert_eq!((s.get("tension"), s.get("thing")), ("falls", ""));
    // the user wants one
    let (q, s, _) = write("knows", GOOD);
    assert!(q.contains("This story has:") && q.contains("the viewer knows more than") && !q.contains("umbrella"), "{q}");
    assert_eq!(s.get("tension"), "knows");
    // nobody asks for anything
    let (q, s, _) = write("none", GOOD);
    assert!(!q.contains("WHAT KEEPS PEOPLE WATCHING"));
    assert_eq!(s.get("tension"), "none");
    // a thing that comes back is counted, and not only claimed
    let (_, s, w) = write("thing", &head("thing: birds"));
    assert_eq!((s.get("tension"), s.get("thing")), ("thing", "birds"));
    assert!(!w.iter().any(|w| w.contains("comes back three times")));
    let (_, s, w) = write("thing", &head("thing: umbrella"));
    assert_eq!(s.get("thing"), "");
    assert!(w.iter().any(|w| w.contains("comes back three times")), "{w:?}");
    let (_, s, _) = write("", &head("tension: thing\nthing: umbrella"));
    assert_eq!(s.get("tension"), "", "what is not there is not written down");
}

#[test]
fn a_teaser_stops_as_the_user_wants_it() {
    let answer = "END | twist\nSTOP | 6\nHOOK | The army ran out of time.\nCLIFF | Everybody trusted the soldiers. That was wrong.\nTITLE | The Army Had No Chance\nTHUMB | NO WAY | OUT";
    let k = studio(good().on(ask::TEASER, answer));
    long(&k);
    let s = &k.studio;
    let t = s.tease(CHANNEL, "lost-fights", "", &|_| true).unwrap();
    assert_eq!(t.get("stops"), "twist");
    let told = t.narration();
    assert!(told.contains("That was wrong.") && !told.contains("What happens now?") && !told.contains("answer"), "{told}");
    s.save_script(CHANNEL, "teaser-lost-fights", &t).unwrap();
    // the next one may choose only among the others
    s.tease(CHANNEL, "lost-fights", "", &|_| true).unwrap();
    let q = asked(&k, ask::TEASER);
    assert!(q[0].contains("  twist: ") && q[1].contains("END is the way") && !q[1].contains("  twist: "), "{}", q[1]);
    // the user says how, and then the writer has no choice
    let t = s.tease(CHANNEL, "lost-fights", "danger", &|_| true).unwrap();
    assert_eq!(t.get("stops"), "danger");
    assert!(asked(&k, ask::TEASER)[2].contains("when the danger arrives") && !asked(&k, ask::TEASER)[2].contains("END |"));
    assert!(s.tease(CHANNEL, "lost-fights", "banana", &|_| true).unwrap_err().to_string().contains("twist"));
}
