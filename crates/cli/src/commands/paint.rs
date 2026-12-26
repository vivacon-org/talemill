//! The pictures of painted styles, before a film is made of them.
use super::film::formats;
use anyhow::{Result, ensure};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
use studio_app::Studio;
use studio_domain::shots::is_painted;

pub struct Wish {
    pub scripts: Vec<String>,
    pub tall: bool,
    pub wide: bool,
    pub describe: bool,
    pub look: bool,
    pub styles: bool,
}

/// One line for every picture; it is asked many times while one is painted.
pub fn tell(from: Instant, what: &str, done: usize, all: usize) -> bool {
    static LAST: AtomicUsize = AtomicUsize::new(usize::MAX);
    if LAST.swap(done, Relaxed) != done && !what.is_empty() {
        println!("{:>5.1} s  painting {} of {all}: {what}", from.elapsed().as_secs_f32(), done + 1);
    }
    true
}

pub fn paint(s: &Studio, w: &Wish) -> Result<()> {
    let t = Instant::now();
    if w.styles {
        for style in s.styles().into_iter().filter(is_painted) {
            println!("{}", style.name);
            s.paint_sample(&style, &|what, done, all| tell(t, what, done, all))?;
        }
    }
    for f in &w.scripts {
        let mut e = s.find(f)?;
        ensure!(is_painted(&e.style), "{}: the style \"{}\" is drawn by the studio, nothing has to be painted", e.slug, e.style.name);
        if w.describe {
            let (b, say) = (s.plan(&e)?, |t: &str| { eprintln!("  {t}"); true });
            if e.channel.id.is_empty() {
                let raw = studio_domain::script::parse(&std::fs::read_to_string(f)?)?;
                std::fs::write(f, studio_domain::script::print(&s.imagine(&e, &raw, &b, false, &say)?))?;
            } else {
                let raw = s.read_script(&e.channel.id, &e.slug)?;
                s.save_script(&e.channel.id, &e.slug, &s.imagine(&e, &raw, &b, false, &say)?)?;
            }
            e = s.find(f)?;
        }
        let b = s.plan(&e)?;
        let formats = formats(w.tall, w.wide, &e.script);
        println!("{}: {} shots, {} pictures to paint", e.slug, b.shots.len(), s.unpainted(&b, &formats)?.len());
        if w.look {
            for x in &b.shots {
                println!("{:>5.1} s {:>4.1} s  {:?}{}: {}\n                 \"{}\"", x.start, x.end - x.start, x.size, if x.told { "" } else { " (by rule)" }, x.see, x.said);
            }
            continue;
        }
        let n = s.paint(&b, &formats, &|what, done, all| tell(t, what, done, all))?;
        println!("{:>5.1} s  {n} new pictures in {}/painted", t.elapsed().as_secs_f32(), e.place);
    }
    Ok(())
}
