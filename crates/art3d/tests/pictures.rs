//! Real pictures. Without a graphics chip these tests say so and pass.
use rayon::prelude::*;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use studio_art::Theatre;
use studio_art3d::Both;
use studio_art3d::gpu::Quality;
use studio_domain::compile::{LineTiming, compile};
use studio_domain::ports::{Artist, Frame};
use studio_domain::script;
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_domain::style::Style;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn engine() -> Both {
    Both::new(Theatre::load(&root()).unwrap(), &root()).unwrap()
}
static ONE: LazyLock<Both> = LazyLock::new(engine);
static SAID: Mutex<bool> = Mutex::new(false);

fn chip() -> Option<&'static Both> {
    let e = ONE.gpu().err()?;
    if !std::mem::replace(&mut *SAID.lock().unwrap(), true) {
        eprintln!("skipped: {e}");
    }
    None
}
fn both() -> Option<&'static Both> {
    if ONE.gpu().is_ok() { Some(&ONE) } else { chip() }
}

fn style(engine: &str) -> Style {
    Style { engine: engine.into(), ..Default::default() }
}
/// The toys and the drawn people.
fn looks() -> [Style; 2] {
    [style("3d"), toml::from_str(&std::fs::read_to_string(root().join("packs/styles/anime3d.toml")).unwrap()).unwrap()]
}
/// A storyboard from the body of a script; every word takes the same time.
fn board(body: &str, style: &Style) -> Storyboard {
    let mut s = script::parse(&format!("title: Test\n---\n{body}")).unwrap();
    for (k, v) in script::parse_cast(&std::fs::read_to_string(root().join("packs/core/cast.txt")).unwrap()) {
        s.cast.entry(k).or_insert(v);
    }
    let lines: Vec<LineTiming> = s.scenes.iter().flat_map(|x| &x.lines).map(|l| {
        let n = l.words.len();
        LineTiming { duration: n as f32 * 0.34 + 0.2, words: (0..n).map(|i| (i as f32 * 0.34, i as f32 * 0.34 + 0.3)).collect(), ..Default::default() }
    }).collect();
    compile(&s, &lines, style)
}
/// How much two pictures differ, 0..255 in the mean.
fn apart(a: &Frame, b: &Frame) -> f32 {
    a.rgba.iter().zip(&b.rgba).map(|(x, y)| x.abs_diff(*y) as f32).sum::<f32>() / a.rgba.len() as f32
}

const STORY: &str = "== room style=living cut=cut\n@ general#a l; king#b r\nThis is my room and you are not a guest.\n> walk#c person c in=walk\nNow we are three.\n\n== farm cut=slide\n@ emu#e l; leo#d r\nLook at that bird over there.\n";

#[test]
fn the_same_moment_is_the_same_picture_in_any_order_and_from_any_thread() {
    let Some(both) = both() else { return };
    for (look, aspect) in looks().iter().flat_map(|l| [(l, Aspect::Tall), (l, Aspect::Wide)]) {
        let b = board(&STORY.replace("> walk#c person c in=walk\n", ""), look);
        let times: Vec<f32> = (0..24).map(|i| i as f32 * b.duration / 24.0).collect();
        let one: Vec<Frame> = times.iter().map(|t| both.frame(&b, aspect, *t, 0.25).unwrap()).collect();
        // backwards, many at once, mixed with another size, and by a new engine
        let other = engine();
        let many: Vec<(usize, Frame)> = (0..times.len()).rev().collect::<Vec<_>>().into_par_iter().map(|i| {
            both.frame(&b, aspect, times[i], 0.1).unwrap();
            (i, if i % 2 == 0 { both } else { &other }.frame(&b, aspect, times[i], 0.25).unwrap())
        }).collect();
        for (i, f) in many {
            assert!(f.rgba == one[i].rgba, "{aspect:?} at {}: {} apart", times[i], apart(&f, &one[i]));
            assert_eq!(f.boxes, one[i].boxes);
        }
    }
}

#[test]
fn other_styles_are_drawn_by_the_flat_engine_bit_by_bit() {
    let (both, flat) = (&*ONE, Theatre::load(&root()).unwrap());
    let b = board(&STORY.replace("> walk#c person c in=walk\n", ""), &style(""));
    for aspect in [Aspect::Tall, Aspect::Wide] {
        for t in [0.3, 2.0, b.duration - 0.5] {
            let (x, y) = (both.frame(&b, aspect, t, 0.3).unwrap(), flat.frame(&b, aspect, t, 0.3).unwrap());
            assert!(x.rgba == y.rgba && x.boxes == y.boxes);
        }
        assert!(both.thumbnail(&b, aspect, 0.3).unwrap().rgba == flat.thumbnail(&b, aspect, 0.3).unwrap().rgba);
    }
}

#[test]
fn everything_a_script_can_name_is_drawn() {
    let Some(both) = both() else { return };
    let (kinds, places) = both.vocabulary();
    let look = &looks()[0];
    for (bg, look) in places.iter().flat_map(|p| looks().map(|l| (p, l))) {
        let b = board(&format!("== {bg} cut=cut\n@ leo#a l\nThis is it.\n"), &look);
        for aspect in [Aspect::Tall, Aspect::Wide] {
            let f = both.frame(&b, aspect, 0.8, 0.1).unwrap();
            let (lo, hi) = f.rgba.chunks_exact(4).map(|p| p[0] as u32 + p[1] as u32 + p[2] as u32).fold((765, 0), |(a, z), v| (a.min(v), z.max(v)));
            assert!(hi - lo > 60, "{bg}: an empty picture");
        }
    }
    // some effects are short, some are small
    let moments = [0.25, 0.8];
    let empty = moments.map(|t| both.frame(&board("== paper cut=cut\nThis is it.\n", look), Aspect::Wide, t, 0.2).unwrap());
    let missing: Vec<String> = kinds.into_par_iter().filter(|kind| {
        let b = board(&format!("== paper cut=cut\n@ {kind}#a c text=\"Hello\" side=both\nThis is it.\n"), look);
        !moments.iter().zip(&empty).any(|(t, e)| {
            let f = both.frame(&b, Aspect::Wide, *t, 0.2).unwrap();
            f.rgba.iter().zip(&e.rgba).filter(|(x, y)| x.abs_diff(**y) > 20).count() > 20
        })
    }).collect();
    assert!(missing.is_empty(), "nothing to see: {missing:?}");
}

#[test]
fn a_general_a_king_and_a_doctor_are_three_people() {
    let Some(both) = both() else { return };
    for look in looks() {
        let all: Vec<Frame> = ["general", "king", "doctor"].iter().map(|k| both.frame(&board(&format!("== paper cut=cut\n@ {k}#a c\nThis is it.\n"), &look), Aspect::Tall, 0.8, 0.2).unwrap()).collect();
        for (i, j) in [(0, 1), (0, 2), (1, 2)] {
            assert!(apart(&all[i], &all[j]) > 4.0, "{i} {j}: {}", apart(&all[i], &all[j]));
        }
    }
}

#[test]
fn the_drawn_people_wear_and_feel_everything() {
    let Some(both) = both() else { return };
    let [toys, look] = looks();
    let one = |args: &str, look: &Style| both.frame(&board(&format!("== paper cut=cut\n@ person#a c {args}\nThis is it.\n"), look), Aspect::Tall, 0.8, 0.12).unwrap();
    let plain = one("", &look);
    assert!(apart(&plain, &one("", &toys)) > 10.0, "this is the old look");
    use studio_domain::catalog::*;
    let kinds = [("wear", WEAR), ("hat", HATS), ("beard", BEARDS), ("style", HAIRCUTS), ("face", FACES), ("pose", POSES)];
    let same: Vec<String> = kinds.iter().flat_map(|(k, all)| all.iter().map(move |n| format!("{k}={}", n.0))).collect::<Vec<_>>().into_par_iter()
        .filter(|a| one(a, &look).rgba == plain.rgba).collect();
    // what a person has anyway changes nothing
    assert!(same.len() <= kinds.len(), "no difference: {same:?}");
}

#[test]
fn the_plan_can_be_measured_without_drawing() {
    let Some(both) = both() else { return };
    for (look, aspect) in looks().iter().flat_map(|l| [(l, Aspect::Tall), (l, Aspect::Wide)]) {
        let b = board(STORY.replace("> walk#c person c in=walk\n", "").as_str(), look);
        let (w, h) = aspect.size();
        for i in 0..20 {
            let t = i as f32 * b.duration / 20.0;
            let boxes = both.boxes(&b, aspect, t).unwrap();
            assert_eq!(boxes, both.frame(&b, aspect, t, 0.1).unwrap().boxes);
            for (n, r) in boxes.iter().filter(|x| x.0.starts_with("actor/")) {
                assert!(r[0] < r[2] && r[1] < r[3] && r[0] > -0.1 * w as f32 && r[2] < 1.1 * w as f32 && r[3] < h as f32, "{aspect:?} {t} {n}: {r:?}");
            }
        }
    }
}

#[test]
fn a_thumbnail_is_not_an_ordinary_moment() {
    let Some(both) = both() else { return };
    let mut b = board("== room style=palace cut=cut\n@ king#a l; general#b r\nThis is my palace.\n", &style("3d"));
    b.meta.insert("thumb".into(), "1.0 \"BAD|KING\"".into());
    for aspect in [Aspect::Tall, Aspect::Wide] {
        assert!(apart(&both.thumbnail(&b, aspect, 0.25).unwrap(), &both.frame(&b, aspect, 1.0, 0.25).unwrap()) > 6.0);
    }
}

/// Fine patterns make large rings when they are finer than the picture. A picture drawn twice as
/// large has none; both made small must be the same.
#[test]
fn fine_patterns_make_no_rings() {
    let Some(both) = both() else { return };
    let b = board("== room style=living cut=cut\n@ leo#a l; king#b r\nThis is my room.\n", &style("3d"));
    let q = Quality::FULL;
    let fine = engine().with_quality(q);
    let small = |f: &Frame, n: usize| -> Vec<f32> {
        let (w, h) = (f.width as usize / n, f.height as usize / n);
        (0..w * h).map(|i| {
            let (x, y) = (i % w * n, i / w * n);
            (0..n * n).map(|k| f.rgba[((y + k / n) * f.width as usize + x + k % n) * 4 + 1] as f32).sum::<f32>() / (n * n) as f32
        }).collect()
    };
    let _ = both;
    let (one, two) = (fine.frame(&b, Aspect::Wide, 1.0, 0.5).unwrap(), fine.frame(&b, Aspect::Wide, 1.0, 1.0).unwrap());
    let (x, y) = (small(&one, 6), small(&two, 12));
    let far = x.iter().zip(&y).map(|(a, b)| (a - b).powi(2)).sum::<f32>() / x.len() as f32;
    println!("rings: {:.2} of 255", far.sqrt());
    assert!(far.sqrt() < 2.5, "{}", far.sqrt());
}
