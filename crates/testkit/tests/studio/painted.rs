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
    p.asked.lock().unwrap().len()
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
    for style in ["painted-anime", "painted-comic"] {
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
    for style in ["painted-anime", "sticker", "anime"] {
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
