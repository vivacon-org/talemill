//! Films in a painted style: a painter makes the pictures, the studio moves them.
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use studio_app::Episode;
use studio_app::production::Watch;
use studio_app::slot::Slot;
use studio_art3d::Both;
use studio_domain::painting::{PLACE, orders};
use studio_domain::ports::{Painter, Writer};
use studio_domain::script::Args;
use studio_domain::shots::{Size, order};
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_paint::Painting;
use studio_testkit::fakes::FakePainter;
use studio_testkit::writer::ScriptedWriter;
use studio_testkit::{CHANNEL, Kit};

const STORY: &str = "title: The Rower
style: painted-anime
source: the test
---
== sea storm
@ rower#a l face=worried; soldier#b r face=shock pose=panic
The rower looks at the {cam shake} waves, then at the black sky, and then at the waves again. A soldier calls for help in the cold black water.

== shore
@ rower#a c face=happy
{cam see=\"The rower stands next to a white lighthouse\" shot=close} She brings him home to the old white lighthouse.
";
const TALL: &[Aspect] = &[Aspect::Tall];

/// A studio with the real engine for painted films and a painter that needs no model.
fn studio(writer: Option<ScriptedWriter>) -> (Kit, Arc<FakePainter>) {
    let mut k = writer.map_or_else(Kit::new, Kit::written_by).unwrap();
    let p = Arc::new(FakePainter::default());
    k.studio.painter = Slot::from(p.clone() as Arc<dyn Painter>);
    fresh(&mut k);
    (k, p)
}

/// An engine that has seen no picture yet.
fn fresh(k: &mut Kit) {
    k.studio.artist = Box::new(Painting::new(Both::new(k.new_artist().unwrap(), &k.studio.root).unwrap(), k.far.clone()));
}

fn asked(p: &FakePainter) -> usize {
    p.asked.lock().unwrap().len() + p.moved.lock().unwrap().len()
}

fn painted(k: &Kit, e: &Episode) -> Vec<String> {
    k.kept(e).into_iter().filter(|f| f.starts_with("painted/")).collect()
}

#[derive(Default)]
struct Watcher {
    seen: Mutex<Vec<String>>,
    /// How many pictures may be painted.
    most: Option<usize>,
}

impl Watch for Watcher {
    fn painting(&self, what: &str, done: usize, _: usize) -> bool {
        let mut seen = self.seen.lock().unwrap();
        if !what.is_empty() && seen.last().is_none_or(|l| l != what) {
            seen.push(what.into());
        }
        self.most.is_none_or(|m| done < m)
    }
    fn drawing(&self, a: Aspect) -> anyhow::Result<()> {
        self.seen.lock().unwrap().push(a.name().into());
        Ok(())
    }
}

#[test]
fn the_pictures_are_painted_once_and_only_what_changed_again() {
    for style in ["painted-anime", "painted-tv", "painted-comic"] {
        let (k, p) = studio(None);
        let text = STORY.replace("painted-anime", style);
        let e = k.open("rower", &text).unwrap();
        let b = k.studio.plan(&e).unwrap();
        let w = Watcher::default();
        k.studio.produce(&e, &b, TALL, 0.1, &w).unwrap();
        let n = asked(&p);
        assert_eq!(n, orders(&b, TALL, &BTreeSet::new()).len(), "{style}");
        let seen = w.seen.lock().unwrap().clone();
        assert_eq!((seen[0].as_str(), seen.last().unwrap().as_str()), ("How the rower looks", "tall"), "{style}: {seen:?}");
        assert!(k.has(&e, "rower-tall.mp4") && k.has(&e, "thumbnail-tall.jpg") && !k.has(&e, "thumbnail-wide.jpg"));
        // whoever is in a picture was shown to the painter
        let portrait = k.read(&e, painted(&k, &e).iter().find(|f| f.contains("/who-")).unwrap()).unwrap();
        assert!(p.asked.lock().unwrap().iter().any(|w| w.large > 0 && w.like.contains(&portrait)), "{style}");

        k.studio.produce(&e, &b, TALL, 0.1, &()).unwrap();
        assert_eq!(asked(&p), n, "{style}: nothing is painted twice");

        // "Draw again" for the last picture
        let before = painted(&k, &e);
        let mut s = k.studio.read_script(CHANNEL, "rower").unwrap();
        order(&mut s, b.shots.last().unwrap().word, &Args::from([("take".into(), "1".into())]));
        k.studio.save_script(CHANNEL, "rower", &s).unwrap();
        let e = k.studio.open_video(CHANNEL, "rower").unwrap();
        let b = k.studio.plan(&e).unwrap();
        let new = k.studio.paint_shot(&b, b.shots.len() - 1, TALL, &|_, _, _| true).unwrap();
        assert!((1..=2).contains(&new), "{style}: {new}");
        k.studio.produce(&e, &b, TALL, 0.1, &()).unwrap();
        let after = painted(&k, &e);
        assert_eq!(after.len(), before.len(), "{style}: the old picture is thrown away");
        assert!(after != before);
    }
}

#[test]
fn people_move_in_drawings_of_their_own() {
    let (mut k, p) = studio(None);
    let e = k.open("rower", &STORY.replace("painted-anime", "painted-tv")).unwrap();
    let b = k.studio.plan(&e).unwrap();
    // the pictures of the other style are the same; only the drawings are new
    let only: Vec<_> = orders(&b, TALL, &BTreeSet::new()).into_iter().filter(|o| o.moves).collect();
    assert_eq!(only.len(), b.shots.iter().filter(|s| !s.who.is_empty()).count());
    k.studio.paint(&b, TALL, &|_, _, _| true).unwrap();
    let moved = p.moved.lock().unwrap().clone();
    assert_eq!(moved.len(), only.len());
    let read = |f: &str| k.read(&e, &format!("painted/{f}")).unwrap();
    assert!(moved[0].picture == read(&only[0].like[0]), "it begins with the picture of the shot");
    let list = only.iter().find(|o| o.like.len() == 2).unwrap();
    assert!(moved.iter().any(|m| m.words == list.words && m.shows == list.shows && m.like == read(&list.like[1])), "somebody alone keeps their face");
    assert_eq!(read(&list.file), b"0 1 1 2");
    // black, red, and white until the shot ends
    fresh(&mut k);
    let shot = b.shots.iter().find(|s| list.about.ends_with(&s.see)).unwrap();
    let at = |age: f32| {
        let f = k.studio.artist.frame(&b, Aspect::Tall, shot.start + age, 0.2).unwrap();
        let i = ((f.height / 3 * f.width + f.width / 2) * 4) as usize;
        [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2]].map(|v| v > 127)
    };
    assert_eq!([at(0.05), at(0.3), at(shot.end - shot.start - 0.05)], [[false; 3], [true, false, false], [true; 3]]);
    // without its drawings the film is made of the picture, and a card never waits for drawings
    let before = p.moved.lock().unwrap().len();
    k.studio.paint_sample(&k.studio.style("painted-tv"), &|_, _, _| true).unwrap();
    assert_eq!(p.moved.lock().unwrap().len(), before);
}

/// Counts how often it was sent to rest.
#[derive(Default)]
struct Tired(std::sync::atomic::AtomicUsize);
impl Writer for Tired {
    fn name(&self) -> &str {
        "tired"
    }
    fn write(&self, _: &str, _: &str) -> anyhow::Result<String> {
        anyhow::bail!("tired")
    }
    fn rest(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

#[test]
fn the_others_make_room_for_the_painter() {
    let (mut k, _) = studio(None);
    let writer = Arc::new(Tired::default());
    k.studio.writer = Slot::from(writer.clone() as Arc<dyn Writer>);
    let rested = || writer.0.load(std::sync::atomic::Ordering::Relaxed);
    let e = k.open("rower", STORY).unwrap();
    let b = k.studio.plan(&e).unwrap();
    k.studio.produce(&e, &b, TALL, 0.1, &()).unwrap();
    assert_eq!(rested(), 1);
    k.studio.produce(&e, &b, TALL, 0.1, &()).unwrap();
    assert_eq!(rested(), 1, "nothing had to be painted");
}

#[test]
fn after_a_rest_everything_looks_the_same() {
    let (k, _) = studio(None);
    for style in ["painted-anime", "painted-tv", "sticker", "anime"] {
        let e = k.open(&format!("rower-{style}"), &STORY.replace("painted-anime", style)).unwrap();
        let b = k.studio.plan(&e).unwrap();
        k.studio.paint(&b, TALL, &|_, _, _| true).unwrap();
        let look = || [0.5, 6.0].map(|t| k.studio.artist.frame(&b, Aspect::Tall, t, 0.2).unwrap().rgba);
        let before = look();
        k.studio.rest();
        assert!(before == look(), "{style}");
    }
}

#[test]
fn a_stopped_painting_goes_on_where_it_was() {
    let (k, p) = studio(None);
    let e = k.open("rower", STORY).unwrap();
    let b = k.studio.plan(&e).unwrap();
    let x = k.studio.produce(&e, &b, TALL, 0.1, &Watcher { most: Some(3), ..Default::default() }).unwrap_err();
    assert!(format!("{x:#}").ends_with("stopped"), "{x:#}");
    assert_eq!((asked(&p), k.has(&e, "rower-tall.mp4")), (3, false));
    k.studio.paint(&b, TALL, &|_, _, _| true).unwrap();
    assert_eq!(asked(&p), orders(&b, TALL, &BTreeSet::new()).len());
}

#[test]
fn before_it_is_painted_the_preview_shows_who_is_there() {
    let (mut k, _) = studio(None);
    let e = k.open("rower", STORY).unwrap();
    let b = k.studio.plan(&e).unwrap();
    let look = |k: &Kit, b: &Storyboard| k.studio.artist.frame(b, Aspect::Tall, 1.0, 0.2).unwrap().rgba;
    let sketch = look(&k, &b);
    k.studio.paint(&b, TALL, &|_, _, _| true).unwrap();
    fresh(&mut k);
    assert!(look(&k, &b) != sketch);

    // without a painter it says what is missing, and where to get it
    k.studio.painter = Slot::default();
    let e = k.open("other", STORY).unwrap();
    assert!(k.studio.ready_for(&e.style).is_err() && k.studio.ready_for(&k.studio.style("sticker")).is_ok());
    let x = k.studio.produce(&e, &k.studio.plan(&e).unwrap(), TALL, 0.1, &()).unwrap_err();
    assert!(format!("{x:#}").contains("needs a painter"), "{x:#}");
}

#[test]
fn every_video_has_its_own_pictures_and_other_styles_have_none() {
    let (k, p) = studio(None);
    let place = |slug: &str, text: &str| k.studio.plan(&k.open(slug, text).unwrap()).unwrap().meta.get(PLACE).cloned();
    let (a, b) = (place("one", STORY), place("two", STORY));
    assert!(a.is_some() && a != b, "{a:?} {b:?}");
    let e = k.open("flat", &STORY.replace("painted-anime", "sticker")).unwrap();
    let b = k.studio.plan(&e).unwrap();
    assert!(b.meta.get(PLACE).is_none() && b.shots.is_empty());
    k.studio.produce(&e, &b, TALL, 0.1, &()).unwrap();
    assert_eq!((asked(&p), painted(&k, &e).len()), (0, 0));
}

/// Nobody in an old story wears a hoodie.
#[test]
fn the_writer_says_when_it_is_and_how_people_look_there() {
    let answer = "WORLD | the coast of England in 1838, wooden boats, oil lamps, stone cottages\nLOOK | the rower | a young woman with a brown braid, wearing a long blue wool dress and a grey shawl\nLOOK | the soldier | a man with a black moustache, wearing a red wool coat with brass buttons\nLOOK | the queen | nobody has asked for a queen here\nELSEWHERE | 3 | a harbour town in Holland, brick houses\n1 | wide | The rower sits in a small boat between high black waves\n2 | close | the soldier shouts for help in the dark cold water";
    let (k, _) = studio(Some(ScriptedWriter::new().on("cut into numbered pictures", answer)));
    let plan = || k.studio.plan(&k.studio.open_video(CHANNEL, "rower").unwrap()).unwrap();
    let e = k.open("rower", STORY).unwrap();
    let ask = |all: bool| {
        let new = k.studio.imagine(&e, &k.studio.read_script(CHANNEL, "rower").unwrap(), &plan(), all, &|_| true).unwrap();
        k.studio.save_script(CHANNEL, "rower", &new).unwrap();
        new
    };
    ask(true);
    let b = plan();
    let words = |n: usize| b.shots[n].who.iter().map(|f| f.look.as_str()).collect::<Vec<_>>().join("; ");
    assert!(words(0).contains("a grey shawl") && words(1).contains("brass buttons"), "{} / {}", words(0), words(1));
    assert!(b.shots[0].world.contains("England in 1838") && b.shots[2].world.contains("Holland"), "{:?}", b.shots[2]);
    let all = orders(&b, TALL, &Default::default());
    assert!(all.iter().filter(|o| o.file.starts_with("who-")).count() == 2 && all.iter().any(|o| o.words.contains("oil lamps") && o.words.contains("a grey shawl")));
    // the voice of the one who is dressed stays, and what is known is not asked for again
    ask(false);
    let asked = k.writer.as_ref().unwrap().asked("cut into numbered pictures");
    assert!(asked[0].contains("WORLD | ") && asked.len() == 1, "all pictures have their words: {}", asked.len());
}

#[test]
fn the_writer_says_what_the_pictures_show() {
    let answer = "1 | wide | The rower sits in a small boat between high black waves\n2 | close | the soldier shouts for help in the dark cold water\nThat was all.\n9 | wide | a picture that nobody asked for at all";
    let (k, _) = studio(Some(ScriptedWriter::new().on("cut into numbered pictures", answer)));
    let e = k.open("rower", STORY).unwrap();
    let (raw, b) = (k.studio.read_script(CHANNEL, "rower").unwrap(), k.studio.plan(&e).unwrap());
    let new = k.studio.imagine(&e, &raw, &b, false, &|_| true).unwrap();
    k.studio.save_script(CHANNEL, "rower", &new).unwrap();
    let b = k.studio.plan(&k.studio.open_video(CHANNEL, "rower").unwrap()).unwrap();
    let see: Vec<&str> = b.shots.iter().map(|s| s.see.as_str()).collect();
    assert_eq!(see, ["The rower sits in a small boat between high black waves", "the soldier shouts for help in the dark cold water", "The rower stands next to a white lighthouse"], "own words stay");
    assert_eq!((b.shots[1].size, b.shots[1].who.len()), (Size::Close, 1));
    // the question knows the people and the words, but not the picture that has its words already
    let q = &k.writer.as_ref().unwrap().asked("cut into numbered pictures")[0];
    assert!(q.contains("- the soldier: ") && q.contains("The rower looks at the waves,") && !q.contains("lighthouse stands"), "{q}");
}
