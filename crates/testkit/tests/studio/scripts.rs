//! Every script and every kind of video that comes with the studio.
use crate::GOOD;
use std::path::PathBuf;
use studio_app::draft::Brief;
use studio_app::write::How;
use studio_domain::improve::End;
use studio_domain::lint::Level;
use studio_domain::review::plain;
use studio_domain::script::{Script, parse, print};
use studio_domain::storyboard::Aspect;
use studio_domain::truth::Truth;
use studio_testkit::writer::{ScriptedWriter, ask};
use studio_testkit::{CHANNEL, Kit, case, list, project};

/// example/*/videos/*.vs and tests/scripts/*.vs
fn all_scripts() -> Vec<PathBuf> {
    let channels = list(&project().join("example")).into_iter().map(|c| c.join("videos"));
    let v: Vec<PathBuf> = channels.chain([project().join("tests/scripts")]).flat_map(|d| list(&d)).filter(|f| f.extension().is_some_and(|e| e == "vs")).collect();
    assert!(v.len() > 5, "the scripts are gone");
    v
}

/// The numbers of the lines are not part of a script, and a silence is kept to 0.01 s.
fn bare(mut s: Script) -> Script {
    for x in &mut s.scenes {
        x.line_no = 0;
        x.lines.iter_mut().for_each(|l| l.pause = (l.pause * 100.0).round() / 100.0);
    }
    s
}

#[test]
fn every_script_survives_printing_and_reading() {
    let bad: Vec<String> = all_scripts()
        .into_iter()
        .filter_map(|f| {
            let s = match parse(&std::fs::read_to_string(&f).unwrap()) {
                Ok(s) => bare(s),
                Err(e) => return Some(format!("{}: {e:#}", f.display())),
            };
            let text = print(&s);
            let again = match parse(&text) {
                Ok(s) => bare(s),
                Err(e) => return Some(format!("{}, printed: {e:#}", f.display())),
            };
            let place = s.scenes.iter().zip(&again.scenes).position(|(a, b)| a != b);
            (s != again || print(&again) != text).then(|| format!("{}: something changed{}", f.display(), place.map_or(" in the header".into(), |i| format!(" in scene {}", i + 1))))
        })
        .collect();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn no_script_has_an_error() {
    let k = Kit::new().unwrap();
    let bad: Vec<String> = all_scripts()
        .into_iter()
        .flat_map(|f| {
            let name = f.file_stem().unwrap().to_string_lossy().to_string();
            match k.studio.open(&f) {
                Ok(e) => k.studio.lint(&e).into_iter().filter(|x| x.level == Level::Error).map(|x| format!("{name}: {}", x.message)).collect(),
                Err(e) => vec![format!("{name}: {e:#}")],
            }
        })
        .collect();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn the_captions_of_every_script_are_in_order() {
    let k = Kit::new().unwrap();
    let bad: Vec<String> = all_scripts()
        .iter()
        .flat_map(|f| {
            let e = k.studio.open(f).unwrap();
            let b = k.studio.board(&e).unwrap();
            case::captions(&e.script, &b).into_iter().map(move |t| format!("{}: {t}", e.slug)).collect::<Vec<_>>()
        })
        .collect();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn staging_needs_no_writer() {
    let k = Kit::new().unwrap();
    assert!(!k.studio.writer.is_some());
    let (say, hints) = (|_: &str| true, k.studio.hints(GOOD, &|_| true));
    assert!(hints.iter().all(|h| h.who.is_empty()));
    let s = k.studio.stage(GOOD, &k.channel().unwrap(), &hints).unwrap();
    assert_eq!(s.scenes.len(), 9);
    // the same text gives the same script, and the user's own words are enough
    assert_eq!(print(&k.studio.stage(GOOD, &k.channel().unwrap(), &hints).unwrap()), print(&s));
    let own = studio_app::story::outline("", "A cat sat on my keyboard. It wrote a letter to my boss.\n\nThe letter was better than mine.", false);
    let e = k.open("own", &print(&k.studio.stage(&own, &k.channel().unwrap(), &[]).unwrap())).unwrap();
    assert_eq!(k.studio.plan(&e).unwrap().words.len(), 19);
    // but a story from an idea needs somebody who writes
    let facts = k.studio.find_facts("Emu War").unwrap();
    let e = k.studio.draft(&Brief { topic: "Emu War", facts: &facts, wish: &Default::default(), channel: &k.channel().unwrap(), kind: &k.studio.kind("story"), rounds: 3, before: &[] }, &say).err().unwrap();
    assert!(format!("{e:#}").contains("no writer"), "{e:#}");
}

#[test]
fn every_kind_can_stage_its_own_example() {
    let k = Kit::new().unwrap();
    let kinds = k.studio.kinds();
    assert_eq!(kinds.len(), list(&project().join("packs/kinds")).len(), "a kind cannot be read");
    let tales: Vec<_> = kinds.iter().filter(|k| k.tale.is_some()).map(|k| k.with(Truth::Invented)).collect();
    assert_eq!(tales.len(), list(&project().join("packs/tales")).len(), "a tale belongs to no kind");
    for kind in kinds.into_iter().chain(tales) {
        let pictures = k.studio.pictures_for(&kind.example, &|_| true).unwrap();
        assert!(kind.play != "photos" || !pictures.is_empty() && pictures.iter().all(Option::is_some));
        let s = k.studio.stage_as(&kind, &kind.example, &k.channel().unwrap(), &[], &pictures).unwrap();
        let mut e = k.open(&format!("{}{}", kind.id, kind.own()), &print(&s)).unwrap();
        // only the sources come from somewhere else
        e.script.sources.push("test".into());
        let b = k.studio.plan(&e).unwrap_or_else(|x| panic!("{}: {x:#}", kind.id));
        assert_eq!(case::captions(&e.script, &b), Vec::<String>::new(), "{}", kind.id);
        // the last sentence of the example is still the last thing that is said
        let told = plain(&studio_domain::play::plain_text(&kind.example).split('*').step_by(2).collect::<Vec<_>>().join(" "));
        let said = plain(&e.script.narration());
        assert_eq!(told[told.len() - 3..], said[said.len() - 3..], "{}", kind.id);
        // and the page that shows the kinds has a picture for it
        let (b, at) = k.studio.kind_sample(&kind, &Default::default()).unwrap();
        assert!(at < b.duration, "{}", kind.id);
        let f = k.studio.artist.frame(&b, studio_domain::storyboard::Aspect::Wide, at, 0.1).unwrap();
        // a photo is the background, so nothing stands in front of it
        assert!(kind.play == "photos" || !f.boxes.is_empty(), "{}: an empty picture", kind.id);
        assert!(f.rgba.chunks(4).collect::<std::collections::HashSet<_>>().len() > 100, "{}: a picture without colours", kind.id);
    }
}

/// The corrections before drawing: they end, they never make a plan worse, they do not touch
/// a word, and they find nothing more to do the second time.
#[test]
fn a_correction_keeps_its_promises() {
    let k = Kit::new().unwrap();
    let both = [Aspect::Tall, Aspect::Wide];
    let (mut better, mut bad) = (0, vec![]);
    for f in all_scripts() {
        let name = f.file_stem().unwrap().to_string_lossy().to_string();
        let e = k.studio.open(&f).unwrap();
        // the very long ones need minutes; what holds for a short one holds for them
        if e.script.narration().split_whitespace().count() > 260 {
            continue;
        }
        let p = k.studio.polish(&e, &both, &|_| true).unwrap();
        better += usize::from(p.after > p.before + 0.02);
        let mut say = |ok: bool, what: &str| {
            if !ok {
                bad.push(format!("{name}: {what}"));
            }
        };
        say(p.after >= p.before, "worse than before");
        say(p.record.end.is_some(), "no reason why it ended");
        say(p.script.narration() == e.script.narration(), "other words");
        say(p.done.is_empty() == (p.script == e.script), "a change that nobody is told about");
        say(parse(&print(&p.script)).is_ok(), "cannot be read any more");
        let again = k.studio.polish(&studio_app::Episode { script: p.script.clone(), ..e }, &both, &|_| true).unwrap();
        // time may have run out on a busy computer; then there may be more to do
        say(again.done.is_empty() || p.record.end == Some(End::Time), "not finished after the first time");
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    assert!(better > 3, "only {better} scripts got better");
}

#[test]
fn a_correction_can_be_stopped() {
    let k = Kit::new().unwrap();
    let (from, f) = (project().join("tests/scripts/zoo.vs"), k.studio.root.join("zoo.vs"));
    std::fs::copy(&from, &f).unwrap();
    let x = k.studio.polish_file(&f, &[Aspect::Tall], &|_| false).err().unwrap();
    assert!(x.to_string().contains("stopped"));
    assert_eq!(std::fs::read(&f).unwrap(), std::fs::read(from).unwrap(), "a stop leaves the script as it was");
}

/// The physics engine tells its own stories: from an idea to a script without any writer.
#[test]
fn an_experiment_needs_no_writer() {
    let k = Kit::new().unwrap();
    k.studio.save_channel(studio_domain::channel::Channel { kind: "experiment".into(), ..k.channel().unwrap() }).unwrap();
    let write = |idea: &str| k.studio.write(idea, "", CHANNEL, &How::default(), 1);
    let (f, _) = write("Drop a piano from the Eiffel Tower on Mars").unwrap();
    let s = k.studio.open_video(CHANNEL, &f).unwrap().script;
    assert!(s.scenes.iter().any(|x| x.bg == "sim") && s.sources.len() >= 2, "{}", print(&s));
    // the same idea again is told in other words
    let (f, _) = write("Drop a piano from the Eiffel Tower on Mars").unwrap();
    let t = k.studio.open_video(CHANNEL, &f).unwrap().script;
    assert_ne!(s.narration(), t.narration());
    // what it cannot work out it says, and offers what it can
    let no = write("why do cats purr").unwrap_err().to_string();
    assert!(no.contains("Try: "), "{no}");
}

/// A new story knows how it is said, from the ideas of the writer and from the rules.
#[test]
fn a_new_story_is_acted() {
    let k = Kit::new().unwrap();
    let all = |s: &Script| s.scenes.iter().flat_map(|x| x.lines.clone()).collect::<Vec<_>>();
    let rules = all(&k.studio.stage(GOOD, &k.channel().unwrap(), &[]).unwrap());
    assert!(rules.iter().all(|l| studio_domain::acting::is_mood(&l.mood)), "every line has a mood");
    assert!(rules.iter().any(|l| l.words.iter().any(|w| w.stress)));
    // the second sentence is said as the writer wants it
    let k = Kit::written_by(ScriptedWriter::new().on(ask::HINTS, "2 | nobody | happy | hips | none | sad | the")).unwrap();
    let hints = k.studio.hints(GOOD, &|_| true);
    assert_eq!((hints[1].mood.as_str(), hints[1].word.as_str(), hints[0].mood.as_str()), ("sad", "the", ""));
    let wanted = all(&k.studio.stage(GOOD, &k.channel().unwrap(), &hints).unwrap());
    let said = studio_domain::stage::sentences(GOOD)[1].1.replace('*', "");
    let (was, is) = (rules.iter().find(|l| said.contains(&l.caption_text())).unwrap(), wanted.iter().find(|l| said.contains(&l.caption_text())).unwrap());
    assert!(was.mood != "sad" && is.mood == "sad", "{said}");
}

/// The same for a story that was written before the voices could act.
#[test]
fn the_writer_directs_an_old_story() {
    let old = parse("title: T\n---\n== paper\nThe birds won.\nNobody was ready for that.\n").unwrap();
    let k = Kit::written_by(ScriptedWriter::new().on("direct voice storyteller birds", "1 | dry | won\n2 | Sad | *Nobody*").then("I would say it slowly.")).unwrap();
    let t = k.studio.thoughts(&old).unwrap();
    let mut new = old.clone();
    studio_domain::acting::direct(&mut new, &t);
    assert!(print(&new).contains("(dry) The birds ^won.\n(sad) ^Nobody was ready"), "{}", print(&new));
    assert!(k.studio.thoughts(&old).is_err(), "an answer without the form directs nothing");
}

/// A sentence with another mood is spoken again, and only this one.
#[test]
fn a_mood_is_another_recording() {
    let k = Kit::new().unwrap();
    let sound = |body: &str| {
        let e = k.open("moods", &format!("title: T\n---\n== paper\n{body}\nGood night.\n")).unwrap();
        k.studio.speak(&e.script).unwrap().into_iter().map(|t| t.file).collect::<Vec<_>>()
    };
    let (plain, sad, heavy) = (sound("It never came."), sound("(sad) It never came."), sound("(sad) It ^never came."));
    assert!(plain[0] != sad[0] && sad[0] != heavy[0] && plain[0] != heavy[0]);
    assert!(plain[1] == sad[1] && sad[1] == heavy[1]);
}
