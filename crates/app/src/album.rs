//! "My pictures": from the pictures of the user to a script. A writer that can look at them tells their
//! story; with a line for every picture nobody has to.
use crate::Studio;
use anyhow::{Context, Result, bail, ensure};
use studio_domain::acting;
use studio_domain::album::{MOODS, MOST, Page, SYSTEM, question, read, script, speaks, told, tongue};
use studio_domain::channel::Channel;
use studio_domain::files;
use studio_domain::length::{QUICK, estimate};
use studio_domain::ports::Choice;
use studio_domain::script::{Script, parse};
use studio_domain::shots::is_painted;

/// A writer sees enough at this size, and more would only cost time.
const LONGEST: u32 = 1024;
/// So often it may correct its form.
const ROUNDS: usize = 3;

/// The look that changes nothing in a picture: no grain, no lamp, no paper over it.
pub const AS_THEY_ARE: &str = "modern";

/// What the user wants to have made of the pictures.
#[derive(Debug, Clone, Copy, Default)]
pub struct Shots<'a> {
    pub pages: &'a [Page],
    /// What they are about; may be empty.
    pub idea: &'a str,
    /// "" = English, "vi" = Vietnamese.
    pub language: &'a str,
    /// Who made them, for the description.
    pub credit: &'a str,
    /// "" = the pictures as they are.
    pub style: &'a str,
    pub voice: &'a str,
    pub music: &'a str,
}

impl Studio {
    /// Says at once what would stop the work later.
    pub fn ready_for_pictures(&self, o: &Shots) -> Result<()> {
        ensure!(!o.pages.is_empty(), "add at least one picture first");
        ensure!(o.pages.len() <= MOST, "at most {MOST} pictures fit into one video");
        ensure!(o.language == tongue(o.language).code, "the studio does not speak this language yet");
        ensure!(!is_painted(&self.style(o.style)), "This look paints every picture anew. For your own pictures choose another one.");
        for p in o.pages {
            ensure!(self.picture_note(&p.file).is_some(), "the picture '{}' is not there any more; add it again", p.file);
        }
        ensure!(self.voice.voices().iter().any(|v| speaks(v, o.language)), "The voice for {} is not on this computer yet. Get it under Settings, Plug-ins, Vietnamese voice (0.4 GB, free).", tongue(o.language).name);
        ensure!(self.writer.is_some() || told(o.pages).is_some(), "Nobody is there to write. Choose a writer under Settings, Plug-ins, or write a line for every picture yourself.");
        Ok(())
    }

    /// A voice for this language: the wanted one, or the one that fits the mood.
    fn voice_in(&self, language: &str, wanted: &str, mood: &str) -> String {
        let all: Vec<Choice> = self.voice.voices().into_iter().filter(|v| speaks(v, language)).collect();
        if all.iter().any(|v| v.id == wanted) {
            return wanted.into();
        }
        // an English video has the voice of its channel
        if language.is_empty() {
            return String::new();
        }
        all.iter().find(|v| v.tags.iter().any(|t| t == mood)).or(all.first()).map(|v| v.id.clone()).unwrap_or_default()
    }

    /// Music with the mood of the pictures, or music of the channel.
    fn music_in(&self, channel: &Channel, mood: &str, seed: &str) -> String {
        let tag = MOODS.iter().find(|m| m.0 == mood).map_or("", |m| m.1);
        let fits: Vec<String> = self.sounds.tunes().into_iter().filter(|t| t.tags.iter().any(|x| x == tag)).map(|t| t.id).collect();
        let all = if fits.is_empty() { self.tunes_for(channel) } else { fits };
        let n = seed.bytes().fold(7usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize));
        if all.is_empty() { String::new() } else { all[n % all.len()].clone() }
    }

    /// Pictures -> script. "say" hears the words while they grow and answers false to stop.
    pub fn tell_pictures(&self, o: &Shots, channel: &Channel, say: &dyn Fn(&str) -> bool) -> Result<Script> {
        self.ready_for_pictures(o)?;
        let album = match told(o.pages) {
            Some(a) => a,
            None => self.look_at_pictures(o, say)?,
        };
        let (voice, music) = (self.voice_in(o.language, o.voice, &album.mood), if o.music.is_empty() { self.music_in(channel, &album.mood, &album.pages[0].text) } else { o.music.into() });
        let mut s = parse(&script(&album, o.idea, o.language, &[("voice", &voice), ("music", &music), ("credit", o.credit), ("style", if o.style.is_empty() { AS_THEY_ARE } else { o.style })]))?;
        // the rules for feelings know English words only
        if o.language.is_empty() {
            acting::direct(&mut s, &[]);
        }
        if estimate(&s) <= QUICK.to + 5.0 {
            s.meta.insert("length".into(), QUICK.id.into());
        }
        // how a channel speaks belongs to its own language
        let speed = if o.language.is_empty() { channel.speed.to_string() } else { String::new() };
        for (k, v) in [("voice", channel.voice.clone()), ("speed", speed), ("tags", channel.tags.clone())] {
            if s.get(k).is_empty() && !v.is_empty() {
                s.meta.insert(k.into(), v);
            }
        }
        Ok(s)
    }

    fn look_at_pictures(&self, o: &Shots, say: &dyn Fn(&str) -> bool) -> Result<studio_domain::album::Album> {
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        let mut seen = vec![];
        for p in o.pages {
            let bytes = self.files.read(&files::picture(&p.file))?.with_context(|| format!("the picture '{}' is not there any more", p.file))?;
            seen.push(self.images.smaller(&bytes, LONGEST)?);
        }
        let ask = question(o.pages, o.idea, o.language);
        let mut why = String::new();
        for _ in 0..ROUNDS {
            let again = if why.is_empty() { String::new() } else { format!("\n\nYour last answer was not right: {why} Write the whole answer once more, in the form above.") };
            let answer = writer.look(SYSTEM, &(ask.clone() + &again), &seen, say)?;
            match read(&answer, o.pages, o.language) {
                Ok(a) => return Ok(a),
                Err(e) => {
                    log::warn!("The words for the pictures: {e}");
                    why = e;
                }
            }
        }
        bail!("The writer did not find words for all pictures. {why} Try again, or write them yourself.")
    }
}
