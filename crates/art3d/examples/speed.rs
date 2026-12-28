//! How fast is it? Draws a real video the way the studio does it: [STYLE=anime3d] speed video.vs [pictures] [tall|wide] [scales, 1,0.5]
use anyhow::Result;
use rayon::prelude::*;
use std::time::Instant;
use studio_art::Theatre;
use studio_art3d::Both;
use studio_domain::compile::{LineTiming, compile};
use studio_domain::ports::Artist;
use studio_domain::script;
use studio_domain::storyboard::Aspect;

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut s = script::parse(&std::fs::read_to_string(&a[0])?)?;
    for (k, v) in script::parse_cast(&std::fs::read_to_string(root.join("packs/core/cast.txt"))?) {
        s.cast.entry(k).or_insert(v);
    }
    let id = std::env::var("STYLE").unwrap_or("toy3d".into());
    let mut style: studio_domain::style::Style = toml::from_str(&std::fs::read_to_string(root.join(format!("packs/styles/{id}.toml")))?)?;
    style.id = id;
    let lines: Vec<LineTiming> = s.scenes.iter().flat_map(|x| &x.lines).map(|l| {
        let n = l.words.len();
        LineTiming { duration: n as f32 * 0.34 + 0.2, words: (0..n).map(|i| (i as f32 * 0.34, i as f32 * 0.34 + 0.3)).collect(), ..Default::default() }
    }).collect();
    let b = compile(&s, &lines, &style);
    let n: usize = a.get(1).and_then(|n| n.parse().ok()).unwrap_or(240);
    let start = Instant::now();
    let both = Both::new(Theatre::load(&root)?, &root)?;
    both.gpu()?;
    println!("start: {:.0} ms", start.elapsed().as_secs_f32() * 1000.0);
    let at = |i: usize| i as f32 / n as f32 * b.duration;
    let sizes: Vec<f32> = a.get(3).map_or(vec![1.0, 0.5, 0.15, 0.1], |s| s.split(',').filter_map(|s| s.parse().ok()).collect());
    for aspect in [Aspect::Tall, Aspect::Wide].into_iter().filter(|x| a.get(2).is_none_or(|w| (w == "tall") == (*x == Aspect::Tall))) {
        // the first pictures also make the reliefs of the things
        (0..n).into_par_iter().try_for_each(|i| both.frame(&b, aspect, at(i), 0.1).map(|_| ()))?;
        for &scale in &sizes {
            let start = Instant::now();
            (0..n).into_par_iter().try_for_each(|i| both.frame(&b, aspect, at(i), scale).map(|_| ()))?;
            let many = start.elapsed().as_secs_f32() * 1000.0 / n as f32;
            let m = (n / 4).max(1);
            let mut one = vec![];
            for i in 0..m {
                let start = Instant::now();
                both.frame(&b, aspect, at(i * 4), scale)?;
                one.push(start.elapsed().as_secs_f32() * 1000.0);
            }
            one.sort_by(f32::total_cmp);
            println!("{aspect:?} {scale}: many at once {many:.1} ms a picture ({:.0} a second); one alone {:.1} ms, the fastest {:.1}, the slowest {:.1}", 1000.0 / many, one[m / 2], one[0], one[m - 1]);
        }
        let start = Instant::now();
        for i in 0..n {
            both.boxes(&b, aspect, at(i))?;
        }
        println!("{aspect:?} boxes only: {:.2} ms", start.elapsed().as_secs_f32() * 1000.0 / n as f32);
    }
    Ok(())
}
