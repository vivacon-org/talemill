//! Many moments of a real video on one sheet, without a voice: every word takes the same time.
//! [STYLE=anime3d] moments out.png video.vs tall 6 0.25 [seconds,seconds,... or a number of moments; thumb = its thumbnail]
use anyhow::{Context, Result};
use studio_art::Theatre;
use studio_art3d::Both;
use studio_domain::compile::{LineTiming, compile};
use studio_domain::ports::Artist;
use studio_domain::script;
use studio_domain::storyboard::Aspect;

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut s = script::parse(&std::fs::read_to_string(&a[1])?)?;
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
    let aspect = if a[2] == "tall" { Aspect::Tall } else { Aspect::Wide };
    let (cols, k): (usize, f32) = (a[3].parse()?, a[4].parse()?);
    let times: Vec<f32> = match a.get(5) {
        Some(t) if t == "thumb" => vec![0.0],
        Some(t) if t.contains(',') => t.split(',').filter_map(|t| t.parse().ok()).collect(),
        n => { let n: usize = n.and_then(|n| n.parse().ok()).unwrap_or(24); (0..n).map(|i| (i as f32 + 0.5) / n as f32 * b.duration).collect() }
    };
    let both = Both::new(Theatre::load(&root)?, &root)?;
    let mut sheet: Vec<u8> = vec![];
    let rows = times.len().div_ceil(cols);
    let (mut w, mut h) = (0, 0);
    for (i, t) in times.iter().enumerate() {
        let start = std::time::Instant::now();
        let f = if a.get(5).is_some_and(|x| x == "thumb") { both.thumbnail(&b, aspect, k)? } else { both.frame(&b, aspect, *t, k)? };
        (w, h) = (f.width as usize, f.height as usize);
        sheet.resize(w * cols * h * rows * 4, 0);
        let (x, y) = (i % cols * w, i / cols * h);
        for l in 0..h {
            let to = ((y + l) * w * cols + x) * 4;
            sheet[to..to + w * 4].copy_from_slice(&f.rgba[l * w * 4..(l + 1) * w * 4]);
        }
        let sc = b.scenes.iter().rev().find(|s| s.start <= *t).context("a scene")?;
        let who: Vec<String> = sc.actors.iter().filter(|a| a.enter <= *t && a.exit.is_none_or(|e| e > *t)).map(|a| format!("{}:{}", a.kind, a.args.get("at").map_or("", String::as_str))).collect();
        println!("{i:2} {t:6.2}s {:4.0} ms {} {:?} | {}", start.elapsed().as_secs_f32() * 1000.0, sc.bg, sc.args, who.join(" "));
    }
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&a[0])?), (w * cols) as u32, (h * rows) as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header()?.write_image_data(&sheet)?;
    Ok(())
}
