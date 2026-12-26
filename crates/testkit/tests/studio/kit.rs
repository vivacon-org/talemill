//! The fakes themselves: a test is only worth something when they are right.
use std::path::{Path, PathBuf};
use studio_domain::ports::*;
use studio_domain::style::Style;
use studio_testkit::case::Case;
use studio_testkit::fakes::*;
use studio_testkit::picture::Picture;
use studio_testkit::writer::ScriptedWriter;
use studio_testkit::{Kit, list, project};

#[test]
fn the_voice_is_always_the_same() {
    let say = |t: &str, v: &str, s: f32| FakeVoice.speak(t, v, s).unwrap();
    let (a, b) = (say("one two three", "am_michael", 1.0), say("one two three", "am_michael", 1.0));
    assert_eq!((a.words.len(), &a.words, &a.samples), (3, &b.words, &b.samples));
    assert!(a.words.windows(2).all(|w| w[0].1 < w[1].0) && a.words[2].1 < a.samples.len() as f32 / a.sample_rate as f32);
    assert!(say("one two three", "am_michael", 2.0).samples.len() < a.samples.len() * 2 / 3, "faster is shorter");
    assert!(say("one two three", "af_heart", 1.0).samples != a.samples, "another person sounds different");
}

#[test]
fn the_writer_knows_a_question_by_its_words() {
    let w = ScriptedWriter::new().on("emus how many", "20,000").on("emus", "birds").then("still birds").fails("wheat", "no bread today");
    let ask = |q: &str| w.write("You are short.", q).map_err(|e| e.to_string());
    // the rule that was added last comes first
    assert_eq!(ask("How MANY emus came?").unwrap(), "birds");
    assert_eq!([ask("Emus?"), ask("Emus?")].map(Result::unwrap), ["still birds"; 2]);
    assert_eq!(ask("And the wheat?").unwrap_err(), "no bread today");
    let e = ask("What is a kangaroo?").unwrap_err();
    assert!(e.contains("no prepared answer") && e.contains("kangaroo"), "{e}");
    assert_eq!((w.asked("").len(), w.asked("emus").len(), w.unexpected().len()), (5, 3, 1));
}

#[test]
#[should_panic(expected = "the writer was asked something that the test does not know")]
fn an_unexpected_question_is_never_lost() {
    let k = Kit::written_by(ScriptedWriter::new()).unwrap();
    // the studio goes on without hints, so nobody would notice
    k.studio.hints("title: T\n---\n[farm] you\nHello there.\n", &|_| true);
}

#[test]
fn nothing_is_written_into_the_project() {
    let k = Kit::new().unwrap();
    let before = list(&project().join("packs/styles"));
    let root = k.studio.root.clone();
    assert!(!root.starts_with(project()));
    let s = k.studio.save_style(Style { id: "my-test".into(), name: "Test".into(), ..Default::default() }).unwrap();
    assert_eq!(k.studio.style(&s.id).name, "Test");
    assert_eq!(list(&project().join("packs/styles")), before);
    drop(k);
    assert!(!root.exists(), "a test leaves nothing behind");
}

#[test]
fn the_encoder_measures_what_it_gets() {
    let k = Kit::new().unwrap();
    let file = k.studio.root.join("film.mp4");
    let frame = |v: u8| Frame { width: 4, height: 2, rgba: [v, v, v, 255].repeat(8), boxes: vec![] };
    let film = |all: &[u8]| {
        let mut s = k.encoder.open(&file, (4, 2), 2, None).unwrap();
        assert!(k.encoder.probe(&file).is_err(), "it is not finished");
        all.iter().for_each(|v| s.push(&frame(*v)).unwrap());
        s.finish().unwrap();
        k.encoder.probe(&file).unwrap()
    };
    let m = film(&[0, 0, 90, 90, 90, 200]);
    assert_eq!((m.duration, m.width, m.height, m.black_seconds, m.longest_freeze), (3.0, 4, 2, 1.0, 1.0));
    film(&[0, 0, 90, 90, 200, 90]);
    let f = k.encoder.films();
    assert_ne!(f[0].fingerprint, f[1].fingerprint, "the order of the frames matters");
    assert!(k.encoder.open(&file, (3, 2), 2, None).is_err(), "real encoders refuse this too");
}

#[test]
fn plugs_can_be_changed() {
    let p = FakePlugs::default();
    p.choose("writer", "none").unwrap();
    p.set("other", "model", "large").unwrap();
    assert!(p.choose("voice", "none").is_err() && p.choose("writer", "gpt").is_err() && p.set("other", "size", "1").is_err());
    let w = p.parts().into_iter().find(|x| x.id == "writer").unwrap();
    assert_eq!((w.chosen.as_str(), w.plugs[1].fields[0].value.as_str()), ("none", "large"));
}

// ---- comparing pictures ----

fn painted(change: impl Fn(usize, usize, [u8; 3]) -> [u8; 3]) -> Picture {
    let (width, height) = (180, 320);
    let rgb = (0..width * height).flat_map(|i| { let (x, y) = (i % width, i / width); change(x, y, [(x % 200) as u8, (y % 250) as u8, 90]) }).collect();
    Picture { width, height, rgb }.plain()
}

#[test]
fn a_picture_survives_its_file() {
    let k = Kit::new().unwrap();
    let (p, f) = (painted(|_, _, c| c), k.studio.root.join("p.png"));
    p.save(&f).unwrap();
    assert_eq!(Picture::read(&f).unwrap(), p);
}

#[test]
fn small_differences_are_forgiven_and_real_ones_are_not() {
    let old = painted(|_, _, c| c);
    let text = |new: &Picture| { let d = old.compare(new).unwrap(); if d.is_small() { String::new() } else { d.text() } };
    assert_eq!(text(&old), "");
    // another processor rounds a few points by one
    assert_eq!(text(&painted(|x, y, c| if (x * 7 + y) % 11 == 0 { c.map(|v| v + 1) } else { c })), "");
    let t = text(&painted(|x, y, c| if x < 30 && y < 40 { [255, 0, 0] } else { c }));
    assert!(t.contains("2.1 %") && t.contains("at the top left") && t.contains("x 0-17 %, y 0-13 %"), "{t}");
    let t = text(&painted(|x, y, c| if (85..95).contains(&x) && (155..165).contains(&y) { [255; 3] } else { c }));
    assert!(t.contains("in the middle"), "{t}");
    // everything a little darker is seen as well
    assert!(text(&painted(|_, _, c| c.map(|v| v.saturating_sub(4)))).contains("a little different"));
    assert!(old.compare(&Picture { width: 1, height: 1, rgb: vec![0; 3] }).is_none());
    assert_eq!(Picture::side_by_side(&old, &old).width, 180 * 3 + 12);
}

// ---- cases ----

#[test]
fn a_case_can_be_three_lines_long() {
    let c: Case = toml::from_str("script = \"a.txt\"\nshows = [\"1932\"]\npictures = [2, 2.5, \"7 wide\"]").unwrap();
    assert_eq!((c.score, c.kind.as_str(), c.pictures.len()), (80.0, "story", 3));
    assert!(toml::from_str::<Case>("skript = \"a.txt\"").is_err(), "a typing mistake is not ignored");
}

#[test]
fn every_style_has_two_golden_pictures() {
    let styles = list(&project().join("packs/styles"));
    // a style of the 3D engine is tested where that engine is (crates/art3d): every graphics
    // chip rounds a little differently
    let flat = |f: &&PathBuf| std::fs::read_to_string(f).is_ok_and(|t| !t.lines().any(|l| l.starts_with("engine")));
    let ids = styles.iter().filter(flat).filter_map(|s| s.file_stem()?.to_str()).filter(|s| !s.starts_with("my-"));
    let golden = list(&project().join("tests/golden"));
    let count = |s: &str| golden.iter().filter(|g| g.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("looks-{s}-")))).count();
    let missing: Vec<&str> = ids.filter(|s| count(s) < 2).collect();
    assert!(missing.is_empty(), "no golden pictures of {missing:?}: studio test looks --accept");
    let size: u64 = golden.iter().filter_map(|g| Path::new(g).metadata().ok()).map(|m| m.len()).sum();
    assert!(size < 4 << 20, "tests/golden has {size} bytes; keep it small");
}
