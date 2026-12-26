//! Commands that make the files of a video, or measure them.
use anyhow::Result;
use std::path::Path;
use std::time::{Instant, UNIX_EPOCH};
use studio_app::{Episode, Studio};
use studio_app::production::Watch;
use studio_domain::files::Source;
use studio_domain::script::Script;
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_domain::subtitle::{mistakes, spoken};

/// The formats that the user wants and the script allows.
pub fn formats(tall: bool, wide: bool, script: &Script) -> Vec<Aspect> {
    let only = script.get("formats");
    let chosen = |a: Aspect| tall == wide || if a == Aspect::Tall { tall } else { wide };
    [Aspect::Tall, Aspect::Wide].into_iter().filter(|a| chosen(*a) && (only.is_empty() || only.contains(a.name()))).collect()
}

/// Where somebody finds a file.
fn find(s: &Studio, name: &str) -> Result<String> {
    Ok(match s.files.source(name, None)? {
        Some(Source::Here(f)) => f.display().to_string(),
        Some(Source::Link(l)) => l,
        None => format!("{name} is not there"),
    })
}

/// Says what is being done, on the terminal.
struct Steps(Instant);

impl Watch for Steps {
    fn painting(&self, what: &str, done: usize, all: usize) -> bool {
        super::paint::tell(self.0, what, done, all)
    }
    fn drawing(&self, a: Aspect) -> Result<()> {
        println!("{:>5.1} s  drawing {}", self.0.elapsed().as_secs_f32(), a.name());
        Ok(())
    }
    fn checking(&self) -> Result<()> {
        println!("{:>5.1} s  checking", self.0.elapsed().as_secs_f32());
        Ok(())
    }
}

pub fn build(s: &Studio, scripts: Vec<String>, tall: bool, wide: bool, draft: bool) -> Result<()> {
    for f in scripts {
        let t = Instant::now();
        let e = s.find(&f)?;
        println!("{}", e.slug);
        let b = s.plan(&e)?;
        let formats = formats(tall, wide, &e.script);
        let reports = s.produce(&e, &b, &formats, if draft { 0.5 } else { 1.0 }, &Steps(t))?;
        println!("{:>5.1} s  done: {:.0} s of video", t.elapsed().as_secs_f32(), b.duration);
        for (a, r) in formats.iter().zip(&reports) {
            println!("         {} score {:.0} -> {}", a.name(), r.score(), find(s, &e.film(a.name()))?);
        }
        if !draft {
            studio_web::note_made(s, &e, s.fingerprint(&e), &formats.into_iter().zip(reports).collect::<Vec<_>>())?;
        }
    }
    Ok(())
}

pub fn package(s: &Studio, scripts: Vec<String>, out: Option<&Path>) -> Result<()> {
    for f in scripts {
        let e = s.find(&f)?;
        let b = s.plan(&e)?;
        s.thumbnails(&e, &b)?;
        for name in ["thumbnail-tall.jpg", "thumbnail-wide.jpg"] {
            println!("{}", find(s, &e.file(name))?);
        }
        match out {
            Some(dir) => write_papers(s, &e, &b, dir)?,
            None => println!("\n{}", s.publisher().upload_text(&e, &b)),
        }
    }
    Ok(())
}

/// The words of a video as files, for somebody who uploads without the page. The studio does not
/// read them again.
fn write_papers(s: &Studio, e: &Episode, b: &Storyboard, dir: &Path) -> Result<()> {
    let dir = dir.join(&e.slug);
    std::fs::create_dir_all(&dir)?;
    for (name, text) in s.papers(e, b)? {
        std::fs::write(dir.join(&name), text)?;
        println!("{}", dir.join(&name).display());
    }
    Ok(())
}

pub fn subtitles(s: &Studio, scripts: Vec<String>, to: &[String], video: bool, out: Option<&Path>) -> Result<()> {
    let say = |t: &str| {
        if !t.is_empty() {
            eprintln!("  {t}");
        }
        true
    };
    for f in scripts {
        let e = s.find(&f)?;
        let b = s.plan(&e)?;
        for code in to {
            let lang = studio_app::subtitles::known(code)?;
            let track = s.translate(&e, &b, lang, &say)?;
            let said = spoken(&b);
            let look: Vec<String> = said.iter().flat_map(|x| mistakes(&x.text, track.of(&x.text).map_or("", |p| &p.to), x.end - x.start, lang).into_iter().map(move |m| format!("  look: \"{}\" {m}", x.text))).collect();
            println!("{} in {}: {} lines, {} to look at", e.slug, lang.english, said.len(), look.len());
            look.iter().for_each(|l| println!("{l}"));
            if video {
                let words = s.board_in(&e, &b, lang)?;
                println!("{}", find(s, &s.render(&e, &words, Aspect::Tall, 1.0, &|_| true)?)?);
            }
        }
        if let Some(dir) = out {
            write_papers(s, &e, &b, dir)?;
        }
    }
    Ok(())
}

/// Measures finished films again.
pub fn check(s: &Studio, scripts: Vec<String>) -> Result<()> {
    for f in scripts {
        let e = s.find(&f)?;
        let b = s.plan(&e)?;
        let written = if e.channel.id.is_empty() { std::fs::metadata(&f)?.modified()?.duration_since(UNIX_EPOCH)?.as_secs() } else { s.written(&e.channel.id, &e.slug)?.changed_at };
        let there = s.files.list(&e.place)?;
        let (mut reports, mut old) = (vec![], false);
        for a in [Aspect::Tall, Aspect::Wide] {
            if let Some(film) = there.iter().find(|f| f.name == e.film(a.name())) {
                let r = s.check(&e, &b, a)?;
                println!("== {} {}\n{}", e.slug, a.name(), r.text());
                old |= film.changed < written;
                reports.push((a, r));
            }
        }
        // the script changed after the drawing: the video stays marked as old
        if !reports.is_empty() && !old {
            studio_web::note_made(s, &e, s.fingerprint(&e), &reports)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_script_and_the_user_choose_the_formats() {
        let s = |f: &str| {
            let mut s = Script::default();
            s.meta.insert("formats".into(), f.into());
            s
        };
        let (t, w) = (Aspect::Tall, Aspect::Wide);
        assert_eq!(formats(false, false, &s("")), [t, w]);
        assert_eq!(formats(true, true, &s("")), [t, w]);
        assert_eq!(formats(true, false, &s("")), [t]);
        assert_eq!(formats(false, false, &s("wide")), [w]);
        assert_eq!(formats(true, false, &s("wide")), []);
    }
}
