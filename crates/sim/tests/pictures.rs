//! The drawings of all experiments (crates/art/src/lab.rs): no label may lie on another one,
//! on the clock or on a figure, and none may be cut off, in tall and in wide.
use studio_domain::compile::{LineTiming, compile};
use studio_domain::script::parse;
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_testkit::Kit;

const SCENES: &[&str] = &[
    "fall what=piano from=eiffel on=mars hit=5 slow=8", "fall what=cat from=burj hit=4 slow=8", "fall what=piano from=eiffel on=jupiter hit=5 slow=8", "fall what=person from=verona on=miranda hit=5", "fall what=parachutist from=plane hit=5",
    "fall what=penny from=table hit=3 slow=8", "swing on=moon|earth hit=6", "tower on=moon hit=2 slow=4", "throw what=baseball on=moon|jupiter|mars hit=5", "race on=moon hit=4", "wave n=20 hit=6", "galton rows=12 hit=5", "galton balls=40 rows=8 hit=5", "fall what=whale from=plane on=venus hit=4", "fall what=piano|feather from=pisa hit=5", "fall what=cat|person|elephant from=pisa hit=5", "fall what=cat from=burj on=earth|moon|jupiter hit=5",
    "dominoes hit=6 rest=1", "dominoes grow=2 n=6 hit=4", "throw what=baseball on=earth|moon hit=5 rest=1", "throw what=golfball on=earth|mars|moon hit=5", "throw what=cow on=earth hit=4", "throw what=golfball on=moon|earth hit=4",
    "orbit on=deimos hit=6", "orbit on=phobos hit=4", "bounce what=superball|basketball hit=1.5 rest=6", "bounce what=superball hit=2", "bounce what=superball on=moon hit=2", "galton hit=5", "chaos hit=4", "chaos n=20 gap=0.001 hit=5",
    "wave hit=6", "wave on=moon hit=6", "cradle hit=2", "cradle up=3 hit=2", "cradle heavy=4 hit=2", "swing hit=6", "swing on=earth|moon hit=6", "race hit=4", "race same=1 hit=4", "stack n=5 hit=5", "stack n=5 more=0.04 hit=4",
    "pi digits=3 hit=6", "pi digits=1 hit=3", "pi digits=4 hit=5", "tower hit=2 slow=4", "tower ideal=3 hit=2 slow=4", "lift from=empire jump=3.12928 hit=5 slow=8", "lift from=burj on=moon jump=3 hit=5", "tunnel hit=5", "tunnel on=moon hit=5", "tunnel to=paris-tokyo hit=5",
];

fn board(k: &Kit, scene: &str) -> Storyboard {
    let s = parse(&format!("title: X\n---\n== sim {scene}\nword\n")).unwrap();
    let mut b = compile(&s, &[LineTiming { duration: 9.0, words: vec![(8.7, 8.9)], ..Default::default() }], &k.studio.style("sticker"));
    b.words.clear();
    b
}

fn area(r: &[f32; 4]) -> f32 {
    (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0)
}

fn cross(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    area(&[a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])])
}

#[test]
fn no_label_lies_on_anything() {
    let k = Kit::new().unwrap();
    let mut bad: Vec<String> = vec![];
    for scene in SCENES {
        let b = board(&k, scene);
        for aspect in [Aspect::Tall, Aspect::Wide] {
            let mut told = 0;
            // the captions begin here; in wide there are none
            let low = if aspect == Aspect::Tall { 1402.0 } else { 1080.0 };
            for i in 0..18 {
                let t = i as f32 * 0.5 + 0.1;
                let f = k.studio.artist.frame(&b, aspect, t, 0.1).unwrap();
                let (w, h) = (f.width as f32 * 10.0, f.height as f32 * 10.0);
                let words: Vec<_> = f.boxes.iter().filter(|b| b.0.starts_with("text/")).collect();
                assert!(!words.is_empty(), "{scene}: nothing to read at {t}");
                let mut say = |what: String| { told += 1; if told < 4 { bad.push(format!("{scene} | {} | {t:.1} s: {what}", aspect.name())) } };
                for (n, a) in words.iter().enumerate() {
                    if a.1[0] < w * 0.015 || a.1[2] > w * 0.985 || a.1[1] < h * 0.02 {
                        say(format!("{} is too close to the side: {:.0} to {:.0} of {w}", a.0, a.1[0], a.1[2]));
                    }
                    if a.1[3] > low {
                        say(format!("{} is where the captions are: {:.0}", a.0, a.1[3]));
                    }
                    for b in &words[n + 1..] {
                        if cross(&a.1, &b.1) > 0.04 * area(&a.1).min(area(&b.1)) {
                            say(format!("{} lies on {}", b.0, a.0));
                        }
                    }
                    for b in f.boxes.iter().filter(|b| b.0.starts_with("figure/")) {
                        if cross(&a.1, &b.1) > 0.08 * area(&a.1).min(area(&b.1)) {
                            say(format!("{} lies on {}", a.0, b.0));
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} problems\n{}", bad.len(), bad.join("\n"));
}

/// The same moment again, after other moments and by another art engine: the same picture.
#[test]
fn a_picture_depends_on_nothing_but_its_time() {
    let k = Kit::new().unwrap();
    let new = k.new_artist().unwrap();
    use studio_domain::ports::Artist;
    for scene in SCENES.iter().step_by(4) {
        let b = board(&k, scene);
        let times = [0.4, 3.9, 5.2, 8.0];
        let one: Vec<_> = times.iter().map(|t| k.studio.artist.frame(&b, Aspect::Tall, *t, 0.15).unwrap().rgba).collect();
        let two: Vec<_> = times.iter().rev().map(|t| new.frame(&b, Aspect::Tall, *t, 0.15).unwrap().rgba).collect();
        assert!(one.iter().eq(two.iter().rev()), "{scene}");
    }
}
