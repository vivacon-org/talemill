//! Everything around the film: thumbnails, captions, and the text to paste when it is uploaded. Only
//! the thumbnails are kept; the words come from the script each time, so they are never old.
use crate::Episode;
use crate::store::Workroom;
use anyhow::Result;
use studio_domain::ports::{Artist, Files, ImageFiles, SoundMixer};
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_domain::truth::FICTION;

pub struct Publisher<'a> {
    pub artist: &'a dyn Artist,
    pub images: &'a dyn ImageFiles,
    pub mixer: &'a dyn SoundMixer,
    pub files: &'a dyn Files,
}

impl Publisher<'_> {
    pub fn thumbnails(&self, e: &Episode, b: &Storyboard, formats: &[Aspect], room: &Workroom) -> Result<()> {
        for a in formats {
            let name = format!("thumbnail-{}.jpg", a.name());
            self.images.save_image(&self.artist.thumbnail(b, *a, 1.0)?, &room.file(&name))?;
            self.files.put(&e.file(&name), &room.file(&name))?;
        }
        Ok(())
    }

    /// Title, description and tags, ready to paste.
    pub fn upload_text(&self, e: &Episode, b: &Storyboard) -> String {
        let s = &e.script;
        format!("TITLE\n{}\n\nDESCRIPTION\n{}\n\nTAGS\n{}\n", s.get("title"), self.description(e, b), s.get("tags"))
    }

    pub fn description(&self, e: &Episode, b: &Storyboard) -> String {
        let s = &e.script;
        let mut t = format!("{}\n", s.get("about"));
        if let Some(f) = &e.full {
            t += &format!("\nWatch the full video: {}\n{}", f.title, if f.link.is_empty() { String::new() } else { format!("{}\n", f.link) });
        }
        // nobody shall believe it: that is the price for telling what no source knows
        if s.get("own") == FICTION {
            t += if s.sources.is_empty() { "\nThis story is invented. Its people and events are not real.\n" } else { "\nSome of this is invented. What is true has its source below.\n" };
        }
        let marks: Vec<_> = b.scenes.iter().filter_map(|s| s.args.get("chapter").map(|c| (s.start as u32, c))).collect();
        if !marks.is_empty() {
            t += "\n0:00 Intro\n";
            for (at, name) in marks {
                t += &format!("{}:{:02} {name}\n", at / 60, at % 60);
            }
        }
        if !s.sources.is_empty() {
            t += "\nSources:\n";
            for x in &s.sources {
                t += &format!("- {x}\n");
            }
        }
        // only music whose licence asks for it; the library that comes with the studio does not
        let credits = self.mixer.credits(b);
        if !credits.is_empty() {
            t += &format!("\nMusic:\n{}\n", credits.join("\n"));
        }
        let real = b.scenes.iter().any(|s| s.bg == "photo");
        let own = s.get("pictures") == studio_domain::album::OWN;
        if own && !s.get("credit").is_empty() {
            t += &format!("\n{}: {}", if s.get("language") == "vi" { "Tranh" } else { "Pictures" }, s.get("credit"));
        }
        // the licence of the voices wants everybody to know that nobody speaks here
        t += if own {
            if s.get("language") == "vi" { "\nGiọng đọc trong video là giọng máy tính." } else { "\nThe narration is a computer voice." }
        } else if real {
            "\nThe narration is a computer voice. The pictures are real and free to use."
        } else if studio_domain::shots::is_painted(&b.style) {
            "\nThe voices are computer voices. The pictures are painted by an AI model, and the animation is made with code."
        } else {
            "\nThe voices are computer voices and the animation is made with code."
        };
        if !e.channel.footer.is_empty() {
            t += &format!("\n\n{}", e.channel.footer);
        }
        t
    }
}

/// The words of the story as a subtitle file, in the language in which it is told.
pub fn captions(b: &Storyboard) -> String {
    let stamp = |t: f32| {
        let ms = (t * 1000.0) as u64;
        format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
    };
    let (mut out, mut n, mut from) = (String::new(), 0, 0);
    for (i, w) in b.words.iter().enumerate() {
        let (part, next) = (&b.words[from..=i], b.words.get(i + 1));
        let len: usize = part.iter().map(|w| w.text.len() + 1).sum();
        if next.is_none() || (w.breaks && len > 24) || len > 60 || w.text.ends_with(['.', '!', '?']) {
            n += 1;
            let text = part.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            // a player shows two captions at once when one is still there as the next one comes
            let end = next.map_or(w.end + 0.1, |x| x.start.min(w.end + 0.1));
            out += &format!("{n}\n{} --> {}\n{text}\n\n", stamp(part[0].start), stamp(end));
            from = i + 1;
        }
    }
    out
}
