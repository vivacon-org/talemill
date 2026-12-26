//! From a script to the files.
use crate::{GOOD, IDEA, good, studio};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use studio_app::Episode;
use studio_app::production::Watch;
use studio_domain::ports::Artist;
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_testkit::{CHANNEL, Kit, case, fingerprint, sound};

/// A few seconds with two scenes, people, words, sounds and a pause.
const SHORT: &str = "title: Short\nown: 1\nmusic: none\nstyle: sticker\n---\n== city\n@ major#a l face=smug\n{\"HELLO\" c.top; !ding} Hello there, major. (0.4)\n\n== farm\n@ emu#e r\nThe {e hop} emu says nothing.\n";

pub struct Sub {
    pub from: f32,
    pub to: f32,
    pub text: String,
}

pub fn read_srt(f: &Path) -> Vec<Sub> {
    let t = std::fs::read_to_string(f).unwrap();
    let time = |t: &str| t.trim().replace(',', ".").split(':').fold(0.0, |s, p| s * 60.0 + p.parse::<f32>().unwrap());
    t.trim()
        .split("\n\n")
        .enumerate()
        .map(|(i, b)| {
            let l: Vec<&str> = b.lines().collect();
            assert_eq!(l[0], (i + 1).to_string(), "the numbers go up by one");
            let (a, z) = l[1].split_once(" --> ").unwrap();
            Sub { from: time(a), to: time(z), text: l[2..].join(" ") }
        })
        .collect()
}

/// All files of a video, as 'studio build' makes them.
fn build(k: &Kit, e: &Episode, scale: f32) -> Storyboard {
    let s = &k.studio;
    let b = s.plan(e).unwrap();
    let wav = s.sound(e, &b).unwrap();
    s.package(e, &b).unwrap();
    for a in [Aspect::Tall, Aspect::Wide] {
        s.render(e, &b, a, scale, &wav, &|_| true).unwrap();
    }
    b
}

#[test]
fn an_idea_becomes_files() {
    let k = studio(good());
    let (slug, _) = k.studio.write(IDEA, "", CHANNEL, 3).unwrap();
    let e = k.studio.open_video(CHANNEL, &slug).unwrap();
    let b = build(&k, &e, 0.1);
    let slug = &e.slug;
    let mut files = k.files(&format!("output/{CHANNEL}/{slug}"));
    files.sort();
    let film = |a: &str| format!("{slug}-{a}.mp4");
    let mut want: Vec<String> = ["captions.srt", "sound.wav", "storyboard.json", "thumbnail-tall.jpg", "thumbnail-wide.jpg", "upload.txt"].map(String::from).into();
    want.extend([film("tall"), film("wide")]);
    want.sort();
    assert_eq!(files, want, "all files, and nothing half finished");
    // the films have every frame, in the right size
    let films = k.encoder.films();
    assert_eq!(films.iter().map(|f| (f.width, f.height)).collect::<Vec<_>>(), [(108, 192), (192, 108)]);
    assert!(films.iter().all(|f| f.frames == (b.duration * 10.0) as usize && f.black == 0), "{films:?}");
    assert_eq!(k.encoder.images().iter().map(|i| i.1).collect::<Vec<_>>(), [(1920, 1080), (1080, 1920)]);
    // the review has nothing to fix, except that the test draws a small film
    for a in [Aspect::Tall, Aspect::Wide] {
        let r = k.studio.check(&e, &b, a).unwrap();
        let bad: Vec<&str> = r.checks.iter().filter(|c| c.score <= 0.0).map(|c| c.name.as_str()).collect();
        assert_eq!(bad, ["size"], "{}", r.text());
        assert!(e.out.join(format!("report-{}.txt", a.name())).exists());
    }
    let upload = std::fs::read_to_string(e.out.join("upload.txt")).unwrap();
    for part in ["The War Australia Lost to Birds", "emu war", "https://en.wikipedia.org/wiki/Emu_War", "computer voice"] {
        assert!(upload.contains(part), "upload.txt has no {part}:\n{upload}");
    }
}

/// Remembers what was done, and says stop at one point.
struct Watcher {
    seen: std::sync::Mutex<Vec<String>>,
    stop: &'static str,
}

impl Watcher {
    fn at(&self, what: &str) -> anyhow::Result<()> {
        self.seen.lock().unwrap().push(what.into());
        anyhow::ensure!(what != self.stop, "stopped");
        Ok(())
    }
}

impl Watch for Watcher {
    fn drawing(&self, a: Aspect) -> anyhow::Result<()> {
        self.at(a.name())
    }
    fn progress(&self, _: f32) -> bool {
        self.stop != "frame"
    }
    fn checking(&self) -> anyhow::Result<()> {
        self.at("check")
    }
}

#[test]
fn a_production_makes_everything_and_listens_only_once() {
    let k = Kit::new().unwrap();
    let e = k.open("short", SHORT).unwrap();
    let b = k.studio.plan(&e).unwrap();
    let both = [Aspect::Tall, Aspect::Wide];
    let w = Watcher { seen: Default::default(), stop: "" };
    let reports = k.studio.produce(&e, &b, &both, 0.1, &w).unwrap();
    assert_eq!(*w.seen.lock().unwrap(), ["tall", "wide", "check"]);
    assert_eq!(k.listener.times.load(Relaxed), 1);
    // the same files and the same reports as one step after the other
    for (a, r) in both.iter().zip(&reports) {
        let film = e.out.join(format!("short-{}.mp4", a.name()));
        assert!(film.exists() && e.out.join(format!("report-{}.txt", a.name())).exists());
        assert_eq!(r.text(), k.studio.check(&e, &b, *a).unwrap().text());
    }
    for f in ["captions.srt", "sound.wav", "thumbnail-tall.jpg", "thumbnail-wide.jpg", "upload.txt"] {
        assert!(e.out.join(f).exists(), "{f} is missing");
    }
    // stopping ends it at every point, and leaves no half film
    for stop in ["tall", "frame", "wide", "check"] {
        std::fs::remove_dir_all(&e.out).unwrap();
        let x = k.studio.produce(&e, &b, &both, 0.1, &Watcher { seen: Default::default(), stop }).unwrap_err();
        assert!(format!("{x:#}").ends_with("stopped"), "{stop}: {x:#}");
        assert_eq!(e.out.join("short-tall.mp4").exists(), matches!(stop, "wide" | "check"), "{stop}");
        assert!(k.files(&format!("output/{CHANNEL}/short")).iter().all(|f| !f.contains("part")), "{stop}");
    }
}

#[test]
fn the_voice_speaks_while_the_story_is_written() {
    let k = Kit::new().unwrap();
    let e = k.open("short", SHORT).unwrap();
    let other = k.open("other", &SHORT.replace("Hello there", "Good night")).unwrap();
    let spoken = || k.files(".cache/voice").iter().filter(|f| f.ends_with(".wav")).count();
    // two chapters, one after the other: three sentences, one of them twice
    k.studio.rehearse(|r| {
        r.next(e.script.clone());
        r.next(other.script.clone());
        for _ in 0..500 {
            if spoken() == 3 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });
    assert_eq!(spoken(), 3);
    k.studio.speak(&e.script).unwrap();
    assert_eq!(spoken(), 3, "nothing is spoken twice");
    // the work decides when it is over, also when it fails or breaks
    assert_eq!(k.studio.rehearse(|_| 7), 7);
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| k.studio.rehearse(|_| panic!("on purpose")))).is_err());
}

#[test]
fn captions_fit_the_voice() {
    let k = Kit::new().unwrap();
    let s = k.studio.stage(GOOD, &k.channel().unwrap(), &[]).unwrap();
    let mut e = k.open("captions", &studio_domain::script::print(&s)).unwrap();
    e.script.sources.push("test".into());
    let b = k.studio.plan(&e).unwrap();
    assert_eq!(case::captions(&e.script, &b), Vec::<String>::new());
    // every word lies inside the sound of its own sentence
    let timing = k.studio.speak(&e.script).unwrap();
    let mut words = b.words.iter();
    for (clip, t) in b.voice.iter().zip(&timing) {
        for _ in &t.words {
            let w = words.next().unwrap();
            assert!(w.start >= clip.at && w.end <= clip.at + t.duration, "\"{}\" is shown while something else is said", w.text);
        }
    }
    assert!(words.next().is_none());
    k.studio.package(&e, &b).unwrap();
    let subs = read_srt(&e.out.join("captions.srt"));
    assert_eq!(subs.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" "), e.script.narration(), "no word is lost");
    assert!(subs.iter().all(|s| s.from < s.to && s.to <= b.duration), "every caption has its time");
}

#[test]
fn a_story_may_end_without_a_full_stop() {
    let k = Kit::new().unwrap();
    let e = k.open("open-end", "title: T\nown: 1\n---\n== paper\nThe birds won. Nobody knew why\n").unwrap();
    k.studio.package(&e, &k.studio.plan(&e).unwrap()).unwrap();
    let subs = read_srt(&e.out.join("captions.srt"));
    assert_eq!(subs.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["The birds won.", "Nobody knew why"]);
}

/// YouTube shows two captions at once, one above the other, when they overlap.
#[test]
fn captions_in_the_file_do_not_overlap() {
    let k = Kit::new().unwrap();
    let e = k.open("overlap", "title: T\nown: 1\n---\n== paper\nThis sentence is so long, with a comma in the middle, that it needs more than one caption.\nAnd here is another one.\n").unwrap();
    let b = k.studio.plan(&e).unwrap();
    k.studio.package(&e, &b).unwrap();
    let subs = read_srt(&e.out.join("captions.srt"));
    assert!(subs.len() >= 3);
    for w in subs.windows(2) {
        assert!(w[0].to <= w[1].from + 0.0011, "\"{}\" is still there at {:.3} s when \"{}\" comes at {:.3} s", w[0].text, w[0].to, w[1].text, w[1].from);
    }
}

#[test]
fn a_word_that_is_said_in_another_way_keeps_its_time() {
    let k = Kit::new().unwrap();
    let e = k.open("say", "title: T\nown: 1\n---\n== paper\nIn 1932~nineteen_thirty_two birds won.\n").unwrap();
    let b = k.studio.plan(&e).unwrap();
    assert_eq!(b.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["In", "1932", "birds", "won."]);
    let long = |i: usize| b.words[i].end - b.words[i].start;
    assert!(long(1) > 2.5 * long(0), "three spoken words take the time of three");
    assert_eq!(case::captions(&e.script, &b), Vec::<String>::new());
}

#[test]
fn an_old_film_stays_when_the_new_one_is_stopped() {
    let k = Kit::new().unwrap();
    let e = k.open("stop", SHORT).unwrap();
    let b = build(&k, &e, 0.1);
    let film = e.out.join("stop-tall.mp4");
    let old = std::fs::read(&film).unwrap();
    let count = AtomicUsize::new(0);
    let r = k.studio.render(&e, &b, Aspect::Tall, 0.2, &e.out.join("sound.wav"), &|_| count.fetch_add(1, Relaxed) < 1);
    assert!(format!("{:#}", r.unwrap_err()).ends_with("stopped"));
    assert_eq!(count.load(Relaxed), 2, "it goes on after somebody said stop");
    assert_eq!(std::fs::read(&film).unwrap(), old);
}

#[test]
fn the_sound_has_the_volume_of_the_platforms() {
    let k = Kit::new().unwrap();
    let s = k.studio.stage(GOOD, &k.channel().unwrap(), &[]).unwrap();
    let mut e = k.open("sound", &studio_domain::script::print(&s)).unwrap();
    e.script.sources.push("test".into());
    let b = k.studio.plan(&e).unwrap();
    let m = sound::measure(&k.studio.sound(&e, &b).unwrap()).unwrap();
    assert!((m.seconds - b.duration).abs() < 0.05, "{m:?}");
    assert!((-15.0..=-13.0).contains(&m.loudness) && m.peak <= -0.9, "{m:?}");
    // the same script gives the same sound, bit by bit
    let first = std::fs::read(e.out.join("sound.wav")).unwrap();
    k.studio.sound(&e, &b).unwrap();
    assert!(first == std::fs::read(e.out.join("sound.wav")).unwrap(), "mixing twice gave two different sounds");
}

#[test]
fn the_listener_finds_a_wrong_word() {
    let k = Kit::new().unwrap();
    let e = k.open("ear", SHORT).unwrap();
    let b = build(&k, &e, 0.1);
    let heard = |k: &Kit| k.studio.check(&e, &b, Aspect::Tall).unwrap().checks.into_iter().find(|c| c.name == "voice understood").unwrap();
    assert_eq!(heard(&k).score, 1.0);
    *k.listener.hears.lock().unwrap() = Some("Hello there, mayor. The emu says something.".into());
    let c = heard(&k);
    assert!(c.score < 0.5 && c.value.contains("major>mayor") && c.value.contains("nothing>something"), "{}", c.value);
}

/// Tall and wide have the same sound; listening is slow.
#[test]
fn both_formats_are_listened_to_once() {
    let k = Kit::new().unwrap();
    let e = k.open("once", SHORT).unwrap();
    let b = build(&k, &e, 0.1);
    k.studio.render(&e, &b, Aspect::Wide, 0.1, &e.out.join("sound.wav"), &|_| true).unwrap();
    let r = k.studio.check_all(&e, &b, &[Aspect::Tall, Aspect::Wide]).unwrap();
    assert_eq!((r.len(), k.listener.times.load(std::sync::atomic::Ordering::Relaxed)), (2, 1));
}

/// Many cores draw many frames, in any order. The film must be the same every time.
#[test]
fn the_same_script_gives_the_same_film() {
    let film = || {
        let mut k = Kit::new().unwrap();
        k.studio.artist = Box::new(k.new_artist().unwrap());
        let e = k.open("same", SHORT).unwrap();
        build(&k, &e, 0.25);
        k.encoder.films().iter().map(|f| (f.frames, f.fingerprint)).collect::<Vec<_>>()
    };
    assert_eq!(film(), film());
}

/// A frame depends only on the storyboard and the time, not on what was drawn before.
#[test]
fn a_frame_does_not_depend_on_the_frames_before() {
    there_and_back(SHORT, 10.0);
}

/// The same while the camera moves; every frame of a real video.
#[test]
fn a_moving_camera_does_not_need_the_frames_before() {
    there_and_back("title: T\nown: 1\n---\n== room\n@ farmer#a l; emu#e r\nHe looks {cam on=a zoom=1.22} at the bird. {cam reset} It looks back.\n", 30.0);
}

fn there_and_back(script: &str, fps: f32) {
    let k = Kit::new().unwrap();
    let e = k.open("order", script).unwrap();
    let b = k.studio.board(&e).unwrap();
    let times: Vec<f32> = (0..(b.duration * fps) as usize).map(|i| i as f32 / fps).collect();
    let (one, two) = (k.new_artist().unwrap(), k.new_artist().unwrap());
    let draw = |a: &dyn Artist, t: f32| a.frame(&b, Aspect::Tall, t, 0.25).unwrap().rgba;
    let there: Vec<Vec<u8>> = times.iter().map(|t| draw(&one, *t)).collect();
    let back: Vec<Vec<u8>> = times.iter().rev().map(|t| draw(&two, *t)).collect();
    let far = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
    let bad: Vec<String> = times.iter().zip(there.iter().zip(back.iter().rev())).filter(|(_, (a, b))| fingerprint(0, a) != fingerprint(0, b)).map(|(t, (a, b))| format!("{t} s: by {} of 255", far(a, b))).collect();
    assert!(bad.is_empty(), "{} of {} frames are different: {}", bad.len(), times.len(), bad.join(", "));
}
