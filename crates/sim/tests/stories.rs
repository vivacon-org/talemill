//! The stories that code writes: complete, short enough, every number from the experiment,
//! and not the same story ten times.
use std::collections::BTreeSet;
use studio_domain::lint::Level;
use studio_domain::storyboard::Aspect;
use studio_sim::idea::IDEAS;
use studio_sim::{Story, data, story, tell, understand};
use studio_testkit::Kit;

/// Only what is spoken: no header, no tags, no cues.
fn spoken(outline: &str) -> String {
    let body = outline.split_once("---\n").map_or("", |x| x.1);
    let lines: Vec<&str> = body.lines().filter(|l| !l.starts_with('[')).collect();
    lines.join(" ").replace("{cam moment} ", "")
}

fn sentences(t: &str) -> Vec<String> {
    t.split_inclusive(['.', '!', '?']).fold(vec![], |mut v: Vec<String>, s| {
        // "5.3 seconds" is no end of a sentence
        match v.last_mut() {
            Some(l) if l.ends_with('.') && !s.starts_with(' ') => l.push_str(s),
            _ => v.push(s.to_string()),
        }
        v
    }).into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// The words without the numbers: two stories that differ only in them are the same story.
fn bare(s: &str) -> Vec<String> {
    s.split_whitespace().map(|w| if w.starts_with(|c: char| c.is_ascii_digit()) { "#".into() } else { w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase() }).collect()
}

#[test]
fn the_books_can_be_read() {
    assert_eq!(data::mistakes(), Vec::<String>::new());
    assert_eq!(story::mistakes(), Vec::<String>::new());
    assert!(IDEAS.len() > 20);
}

#[test]
fn ideas_are_understood_by_rules() {
    for (idea, want) in [
        ("drop a piano from the Eiffel Tower on Mars", "fall what=piano from=eiffel on=mars"),
        ("What if you drop a penny from the Empire State Building?", "fall what=penny from=empire"),
        ("a cat falls 300 feet on Jupiter", "fall what=cat from=91.44 on=jupiter"),
        ("jump from an airplane without a parachute", "fall what=person from=plane"),
        ("Jump from an airliner with a parachute", "fall what=parachutist from=plane"),
        ("drop a feather and a hammer from the leaning tower of pisa on the moon", "fall what=feather|hammer from=pisa on=moon"),
        ("drop a bowling ball from 100 m on Earth, Mars and the Moon", "fall what=bowling from=100 on=earth|mars|moon"),
        ("fall from the highest cliff in the solar system", "fall what=person from=verona on=miranda"),
        ("throw a baseball on the moon", "throw what=baseball on=moon"),
        ("throw a ball around Deimos", "orbit on=deimos"),
        ("throw a baseball on Jupiter", "throw what=baseball on=jupiter"),
        ("bounce a basketball on mars", "bounce what=basketball on=mars"),
        ("dominoes that get bigger", "dominoes"),
        ("The elevator cable breaks in the Burj Khalifa", "lift from=burj"),
        ("dig a hole through the moon", "tunnel on=moon"),
        ("double pendulum", "chaos"),
        ("What if every domino was bigger than the last one?", "dominoes"),
        ("Fall through the Earth", "tunnel"),
        ("What if you fell through a hole in the Earth", "tunnel"),
        ("How high does a tennis ball bounce on top of a basketball", "tower"),
        ("Bouncy ball vs basketball", "bounce what=superball|basketball"),
        ("Drop a piano off a 10 story building", "fall what=piano from=30"),
        ("Two blocks and a wall find pi", "pi"),
    ] {
        let i = understand(idea).unwrap_or_else(|r| panic!("{idea}: {}", r.why));
        let mut a = i.args.clone();
        a.remove(i.experiment);
        let order = |k: &str| ["what", "from", "on"].iter().position(|x| *x == k);
        let mut v: Vec<_> = a.iter().collect();
        v.sort_by_key(|x| order(x.0));
        assert_eq!(v.iter().fold(i.experiment.to_string(), |s, (k, v)| format!("{s} {k}={v}")), want, "{idea}");
    }
}

#[test]
fn what_is_not_understood_is_said() {
    for (idea, word) in [("drop a sofa from the Eiffel Tower", "sofa"), ("drop a piano", "From where"), ("drop an elefant from the eiffel tower", "elephant"), ("bounce a cat", "bounces"), ("throw a ball around Jupiter", "Deimos"), ("the history of cheese", "history"), ("drop from the eiffel tower", "What do you want"), ("", "Type"), ("drop 3 cats from the Burj Khalifa", "number \"3\""), ("100 dominoes", "number \"100\""), ("kick a football on the Moon", "throw it"), ("dominoes as high as the Eiffel Tower", "not in this experiment"), ("drop a hammer and a feather in a vacuum", "From where"), ("drop a cat from verona rupes on mars", "nowhere else")] {
        let r = understand(idea).expect_err(idea);
        assert!(r.why.contains(word), "{idea}: {}", r.why);
        assert_eq!(r.ideas.len(), 3, "{idea}");
        for i in &r.ideas {
            assert!(understand(i).is_ok(), "{idea} offers \"{i}\", which is not understood either");
        }
    }
}

#[test]
fn a_slip_of_the_finger_keeps_its_capitals() {
    assert_eq!(understand("drop a piano from the Eifel Tower").unwrap_err().ideas[0], "Drop a piano from the Eiffel Tower");
    assert!(understand("Hammer and feather in a vacuum").unwrap_err().ideas[0].ends_with("without air"));
}

/// Nobody travels to Earth, and nobody compares it with itself.
#[test]
fn earth_is_not_a_strange_place() {
    for idea in ["Drop a cat from the Burj Khalifa", "Drop an elephant and a mouse from the Eiffel Tower", "Drop a bowling ball from Mount Everest"] {
        for seed in 1..=25 {
            let s = tell(idea, seed, &[]).unwrap().outline;
            for bad in ["Earth and Earth", "do it on Earth", "ask it on Earth", "is about Earth", "The place is Earth", "at home, on Earth", "Home again", "we are on Earth", "does on Earth", "happens on Earth"] {
                assert!(!s.contains(bad), "{idea} ({seed}): {bad}\n{s}");
            }
        }
    }
}

/// Every number in the story was given by the experiment or the data.
fn numbers_are_known(name: &str, s: &Story) {
    let known: BTreeSet<&str> = s.numbers.iter().flat_map(|n| n.0.split_whitespace()).map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).collect();
    let shown = s.outline.lines().filter(|l| ["title:", "thumb:", "about:"].iter().any(|h| l.starts_with(h))).collect::<Vec<_>>().join(" ");
    for w in format!("{} {}", spoken(&s.outline), shown.replace('|', " ")).split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| w.contains(|c: char| c.is_ascii_digit())) {
        assert!(known.contains(w), "{name}: where does {w} come from?");
    }
}

#[test]
fn every_experiment_tells_a_whole_story() {
    let k = Kit::new().unwrap();
    let kind = k.studio.kind("experiment");
    assert_eq!(kind.id, "experiment");
    let mut seen = BTreeSet::new();
    let mut bad: Vec<String> = vec![];
    for (n, idea) in IDEAS.iter().enumerate() {
        for seed in 1..=2 {
            let s = tell(idea, seed, &[]).unwrap_or_else(|r| panic!("{idea}: {}", r.why));
            seen.insert(s.experiment);
            numbers_are_known(idea, &s);
            let mut say = |t: String| bad.push(format!("{idea} ({seed}): {t}"));
            s.faults.iter().for_each(|f| say(f.clone()));
            let script = k.studio.stage_as(&kind, &s.outline, &k.channel().unwrap(), &[], &[]).unwrap();
            let e = k.open(&format!("story-{n}-{seed}"), &studio_domain::script::print(&script)).unwrap();
            for f in k.studio.lint(&e) {
                if f.level == Level::Error { say(f.message) }
            }
            let b = k.studio.plan(&e).unwrap();
            // the voice of the tests is slow
            if !(66.0..=108.0).contains(&b.duration) { say(format!("{:.0} seconds", b.duration)) }
            for a in [Aspect::Tall, Aspect::Wide] {
                let r = k.studio.check_plan(&e, &b, a).unwrap();
                if r.score() < 80.0 { say(format!("{:.0} points", r.score())) }
                r.checks.iter().filter(|c| c.score <= 0.0).for_each(|c| say(format!("FIX {}: {}, better {}", c.name, c.value, c.target)));
            }
        }
    }
    assert_eq!(seen.len(), studio_sim::EXPERIMENTS.len(), "an experiment has no idea in the kind: {seen:?}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The studio corrects the plan of every new video before it is drawn. The moment of an
/// experiment and its clock must not move by that.
#[test]
fn corrections_keep_the_moment() {
    let k = Kit::new().unwrap();
    let kind = k.studio.kind("experiment");
    let mut seen = BTreeSet::new();
    let mut changed = 0;
    for (n, idea) in IDEAS.iter().enumerate() {
        let s = tell(idea, 7, &[]).unwrap();
        if !seen.insert(s.experiment) {
            continue;
        }
        let script = k.studio.stage_as(&kind, &s.outline, &k.channel().unwrap(), &[], &[]).unwrap();
        let e = k.open(&format!("polish-{n}"), &studio_domain::script::print(&script)).unwrap();
        let p = k.studio.polish(&e, &[Aspect::Tall, Aspect::Wide], &|_| true).unwrap();
        println!("{idea}: {:.0} -> {:.0} {:?}", p.before, p.after, p.done);
        changed += usize::from(!p.done.is_empty());
        assert!(p.after >= p.before);
        assert_eq!(p.script.narration(), e.script.narration(), "{idea}");
        let sims = |s: &studio_domain::script::Script| s.scenes.iter().filter(|x| x.bg == "sim").map(|x| x.args.clone()).collect::<Vec<_>>();
        assert_eq!(sims(&p.script), sims(&e.script), "{idea}: an experiment was changed");
        let text = studio_domain::script::print(&p.script);
        assert_eq!(text.matches("cam moment").count(), s.outline.matches("cam moment").count(), "{idea}");
        // the script goes through a file and comes back
        let again = k.open(&format!("polished-{n}"), &text).unwrap();
        let (old, new) = (k.studio.plan(&e).unwrap(), k.studio.plan(&again).unwrap());
        let hits = |b: &studio_domain::storyboard::Storyboard| b.scenes.iter().filter(|x| x.bg == "sim").map(|x| (x.args.get("hit").cloned(), format!("{:.1}", x.end - x.start))).collect::<Vec<_>>();
        // the last pause of a scene may become longer or shorter, its moment stays
        for ((a, x), (b, y)) in hits(&old).iter().zip(&hits(&new)) {
            let v = |t: &Option<String>| t.as_ref().and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0);
            assert!((v(a) - v(b)).abs() < 0.35, "{idea}: the moment moved from {a:?} to {b:?}");
            assert!((x.parse::<f64>().unwrap() - y.parse::<f64>().unwrap()).abs() < 1.5, "{idea}: a scene of {x} s has {y} s");
        }
        // it comes with its word
        for x in new.scenes.iter().filter(|x| x.bg == "sim" && x.args.contains_key("hit")) {
            let hit = x.start + x.args["hit"].parse::<f32>().unwrap();
            let near = new.words.iter().min_by(|a, b| (a.start - hit).abs().total_cmp(&(b.start - hit).abs())).unwrap();
            // a cue comes a tenth of a second before its word
            assert!((near.start - hit).abs() < 0.13, "{idea}: \"{}\" begins at {:.2}, the moment is at {hit:.2}", near.text, near.start);
        }
    }
    assert!(changed > 2, "nothing was corrected: this test proves nothing");
}

/// 200 stories: every sentence begins as a sentence begins, and the first one says what the
/// video is about.
#[test]
fn sentences_begin_with_a_capital_letter() {
    let mut told = 0;
    let mut seconds = vec![];
    for seed in 1..=(200 / IDEAS.len() as u64 + 1) {
        for idea in IDEAS.iter() {
            let s = tell(idea, 100 + seed, &[]).unwrap_or_else(|r| panic!("{idea}: {}", r.why));
            for x in sentences(&spoken(&s.outline)) {
                let first = x.chars().find(|c| c.is_alphanumeric());
                assert!(first.is_none_or(|c| c.is_ascii_digit() || c.is_uppercase()), "{idea} ({seed}): {x}");
            }
            seconds.push(s.seconds);
            told += 1;
        }
    }
    assert!(told >= 200);
    seconds.sort_by(f64::total_cmp);
    println!("{told} stories, {:.0} to {:.0} seconds, one in ten under {:.0} or over {:.0}", seconds[0], seconds[told - 1], seconds[told / 10], seconds[told * 9 / 10]);
}

/// Sentences of more than five words that stand in more than one story.
fn twice(stories: &[String]) -> Vec<String> {
    let mut all: BTreeSet<Vec<String>> = BTreeSet::new();
    let mut out = vec![];
    for s in stories {
        let mine: BTreeSet<Vec<String>> = sentences(s).iter().map(|x| bare(x)).filter(|w| w.len() > story::SAME).collect();
        out.extend(mine.iter().filter(|w| all.contains(*w)).map(|w| w.join(" ")));
        all.extend(mine);
    }
    out
}

/// As in a channel: every new video knows the words of the ones before.
fn channel(ideas: &[&str]) -> Vec<String> {
    let mut told: Vec<String> = vec![];
    for (n, i) in ideas.iter().enumerate() {
        let used: Vec<&str> = told.iter().map(String::as_str).collect();
        let s = tell(i, n as u64 + 1, &used).unwrap_or_else(|r| panic!("{i}: {}", r.why));
        told.push(spoken(&s.outline));
    }
    told
}

#[test]
fn ten_videos_do_not_repeat_each_other() {
    let ideas: Vec<&str> = IDEAS.iter().take(10).map(String::as_str).collect();
    let told = channel(&ideas);
    assert_eq!(twice(&told), Vec::<String>::new());
    for (i, a) in told.iter().enumerate() {
        for b in &told[i + 1..] {
            let k = studio_domain::earning::alike(a, b);
            assert!(k < 0.18, "{:.0}% the same:\n{a}\n\n{b}", k * 100.0);
        }
    }
}

/// The hardest case: the same experiment ten times, with another thing in another place.
#[test]
fn ten_falls_do_not_repeat_each_other() {
    let told = channel(&[
        "drop a piano from the eiffel tower on mars", "drop a cat from the burj khalifa", "drop a penny from the empire state building", "drop a watermelon from the leaning tower of pisa on jupiter", "drop a bowling ball from 500 feet",
        "jump from an airliner with a parachute", "drop a car from the burj khalifa on the moon", "drop an elephant from niagara falls", "drop an egg from 2 miles on titan", "drop a cow from the empire state building on venus",
    ]);
    let again = twice(&told);
    assert_eq!(again, Vec::<String>::new());
    let worst = told.iter().enumerate().flat_map(|(i, a)| told[i + 1..].iter().map(|b| studio_domain::earning::alike(a, b))).fold(0f32, f32::max);
    println!("the two falls that are most alike share {:.0}% of their runs of four words", worst * 100.0);
    assert!(worst < 0.18, "{:.0}%", worst * 100.0);
}
