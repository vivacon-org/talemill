//! Commands that look at a video before it is drawn.
use anyhow::Result;
use std::path::PathBuf;
use std::time::Instant;
use studio_app::Studio;
use studio_domain::lint::Level;
use studio_domain::storyboard::Aspect;

pub fn improve(s: &Studio, scripts: Vec<String>, look: bool) -> Result<()> {
        let both = [Aspect::Tall, Aspect::Wide];
    for f in scripts {
        let t = Instant::now();
        let e = s.find(&f)?;
        let p = match () {
            () if look => s.polish(&e, &both, &|_| true),
            () if e.channel.id.is_empty() => s.polish_file(f.as_ref(), &both, &|_| true),
            () => s.polish_video(&e.channel.id, &e.slug, &both, &|_| true),
        };
        match p {
            Ok(p) => {
                println!("{}: {} {} {:.1} s", e.slug, p.text(), p.record.text(), t.elapsed().as_secs_f32());
                p.open.iter().for_each(|o| println!("  open: {o}"));
            }
            Err(x) => println!("{}: {x:#}", e.slug),
        }
    }
    Ok(())
}

pub fn lint(s: &Studio, scripts: Vec<String>) -> Result<()> {
        let mut bad = 0;
    for f in scripts {
        match s.find(&f) {
            Ok(e) => {
                let l = s.lint(&e);
                println!("{}: {}", e.slug, if l.is_empty() { "ok".to_string() } else { format!("{} findings", l.len()) });
                for x in l {
                    bad += usize::from(x.level == Level::Error);
                    println!("  {} {}", if x.level == Level::Error { "ERROR" } else { "warn " }, x.message);
                }
            }
            Err(e) => {
                bad += 1;
                println!("ERROR {e:#}");
            }
        }
    }
    if bad > 0 {
        std::process::exit(1);
    }
    Ok(())
}

/// Before rendering: script, pace and picture, and only the findings.
pub fn check(s: &Studio, scripts: Vec<String>) -> Result<()> {
    for f in scripts {
        let e = s.find(&f)?;
        let b = s.plan(&e)?;
        for a in [Aspect::Tall, Aspect::Wide] {
            let r = s.check_plan(&e, &b, a)?;
            println!("{} {} {:.0}s: {:.0}", e.slug, a.name(), b.duration, r.score());
            for l in r.text().lines().filter(|l| l.contains("  look ") || l.contains("  FIX ")) {
                println!("{l}");
            }
        }
    }
    Ok(())
}

/// One picture with frames side by side.
pub struct Sheet {
    pub script: String,
    pub aspect: Aspect,
    pub times: Times,
    pub cols: usize,
    pub scale: f32,
    pub style: Option<String>,
    pub out: PathBuf,
}

pub enum Times {
    At(Vec<f32>),
    Every { every: f32, from: f32, to: f32 },
}

pub fn sheet(s: &Studio, x: Sheet) -> Result<()> {
    let mut b = s.plan(&s.find(&x.script)?)?;
    if let Some(name) = x.style {
        b.style = s.style(&name);
    }
    let times = match x.times {
        Times::At(t) => t,
        Times::Every { every, from, to } => (0..).map(|i| from + 0.6 + i as f32 * every).take_while(|t| *t < b.duration.min(to)).collect(),
    };
    s.sheet(&b, x.aspect, &times, x.cols, x.scale, &x.out)?;
    println!("{:.1}s video, {} frames -> {}", b.duration, times.len(), x.out.display());
    Ok(())
}
