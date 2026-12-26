//! Subtitles in other languages. A plug-in translates; plain code decides what is asked,
//! checks every line, and asks again for the ones that are wrong. The result is a small
//! text file per language, which the user can change:
//!   channels/<channel>/subtitles/<video>.<language>.toml
use crate::channels::{safe, save};
use crate::{Episode, Studio};
use anyhow::{Context, Result, bail, ensure};
use std::path::PathBuf;
use studio_domain::storyboard::Storyboard;
use studio_domain::subtitle::{LANGUAGES, Language, Pair, Spoken, Track, in_language, language, mistakes, numbered, room, spoken, srt, subtitles};

/// Lines that are asked for in one question.
const BATCH: usize = 16;

pub fn known(code: &str) -> Result<&'static Language> {
    language(code).with_context(|| format!("the studio does not know the language '{code}'"))
}

impl Studio {
    fn track_dir(&self, channel: &str) -> Result<PathBuf> {
        Ok(self.root.join("channels").join(safe(channel).context("only videos of a channel have subtitles in other languages")?).join("subtitles"))
    }
    pub(crate) fn track_file(&self, channel: &str, slug: &str, lang: &Language) -> Result<PathBuf> {
        Ok(self.track_dir(channel)?.join(format!("{}.{}.toml", safe(slug)?, lang.code)))
    }
    /// The files of a video in all languages, to move or copy them with it.
    pub fn track_files(&self, channel: &str, slug: &str) -> Vec<(&'static Language, PathBuf)> {
        LANGUAGES.iter().filter_map(|l| Some((l, self.track_file(channel, slug, l).ok()?))).filter(|f| f.1.exists()).collect()
    }
    /// The languages of a video: the ones it has, and the ones its channel always wants.
    pub fn languages_of(&self, e: &Episode) -> Vec<&'static Language> {
        let have = self.track_files(&e.channel.id, &e.slug);
        LANGUAGES.iter().filter(|l| have.iter().any(|h| h.0.code == l.code) || (!e.channel.id.is_empty() && e.channel.subtitles.iter().any(|c| c == l.code))).collect()
    }
    pub fn track(&self, e: &Episode, lang: &Language) -> Result<Track> {
        let file = self.track_file(&e.channel.id, &e.slug, lang)?;
        if !file.exists() {
            return Ok(Track { language: lang.code.into(), ..Default::default() });
        }
        toml::from_str(&std::fs::read_to_string(&file)?).with_context(|| file.display().to_string())
    }
    fn save_track(&self, e: &Episode, lang: &Language, t: &Track) -> Result<()> {
        let head = format!("# {} subtitles. Change what stands after \"to\"; own = true keeps a line as you wrote it.\n", lang.english);
        save(&self.track_file(&e.channel.id, &e.slug, lang)?, &(head + &toml::to_string_pretty(t)?))
    }
    pub fn remove_track(&self, e: &Episode, lang: &Language) -> Result<()> {
        let file = self.track_file(&e.channel.id, &e.slug, lang)?;
        if file.exists() {
            std::fs::remove_file(file)?;
        }
        Ok(())
    }

    /// The user's own words for one line, the title or the description.
    pub fn correct(&self, e: &Episode, lang: &Language, en: &str, to: &str) -> Result<()> {
        let mut t = self.track(e, lang)?;
        let to = to.split_whitespace().collect::<Vec<_>>().join(" ");
        ensure!(to.chars().count() < 2000, "this is too long for a subtitle");
        // an emptied line is translated again the next time
        let new = Pair { en: en.into(), own: !to.is_empty(), to };
        if en == e.script.get("title") {
            t.title = new;
        } else if en == e.script.get("about") {
            t.about = new;
        } else {
            match t.line.iter_mut().find(|p| p.en == en) {
                Some(p) => *p = new,
                None => t.line.push(new),
            }
        }
        self.save_track(e, lang, &t)
    }

    /// How many lines, with title and description, have no translation yet.
    pub fn untranslated(&self, e: &Episode, b: &Storyboard, lang: &Language) -> Result<usize> {
        let t = self.track(e, lang)?;
        let lines = spoken(b).iter().filter(|s| t.of(&s.text).is_none()).count();
        Ok(lines + [("title", &t.title), ("about", &t.about)].iter().filter(|(k, p)| !e.script.get(k).is_empty() && (p.to.is_empty() || p.en != e.script.get(k))).count())
    }

    /// Translates what is new or changed; everything else stays as it is.
    /// "say" hears how far it is and answers false to stop.
    pub fn translate(&self, e: &Episode, b: &Storyboard, lang: &Language, say: &dyn Fn(&str) -> bool) -> Result<Track> {
        let old = self.track(e, lang)?;
        let said = spoken(b);
        let mut t = Track { language: lang.code.into(), ..Default::default() };
        // the title and the description are read, not heard: they have all the time
        let mut todo: Vec<Spoken> = vec![];
        for (k, old, new) in [("title", &old.title, &mut t.title), ("about", &old.about, &mut t.about)] {
            let en = e.script.get(k);
            if old.en == en {
                *new = old.clone();
            }
            if !en.is_empty() && new.to.is_empty() {
                todo.push(Spoken { text: en.into(), start: 0.0, end: if k == "title" { 3.5 } else { 60.0 } });
            }
        }
        let extra = todo.len();
        for s in &said {
            if t.line.iter().any(|p| p.en == s.text) {
                continue;
            }
            match old.of(&s.text) {
                Some(p) => t.line.push(p.clone()),
                None => {
                    t.line.push(Pair { en: s.text.clone(), ..Default::default() });
                    todo.push(s.clone());
                }
            }
        }
        if todo.is_empty() {
            self.save_track(e, lang, &t)?;
            return Ok(t);
        }
        let story: String = said.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
        // what is there already shows how names are written and how the story is told
        let known: Vec<Pair> = t.line.iter().filter(|p| !p.to.is_empty()).cloned().collect();
        let done = self.ask_all(&todo, &story, &known, lang, say)?;
        for (i, (s, to)) in todo.iter().zip(done).enumerate() {
            let p = Pair { en: s.text.clone(), to, own: false };
            if i < extra {
                *(if s.text == e.script.get("title") { &mut t.title } else { &mut t.about }) = p;
            } else if let Some(x) = t.line.iter_mut().find(|x| x.en == p.en) {
                *x = p;
            }
        }
        self.save_track(e, lang, &t)?;
        Ok(t)
    }

    /// One translation for every line; empty where the translator had none.
    fn ask_all(&self, todo: &[Spoken], story: &str, known: &[Pair], lang: &Language, say: &dyn Fn(&str) -> bool) -> Result<Vec<String>> {
        let w = self.translator.as_ref().context("The translator is switched off. Choose one under Settings, Plug-ins.")?;
        let system = format!(
            "You translate the subtitles of short, funny, true videos from English into {}. You write like a native speaker who tells a friend a story: short and natural, never word for word. You keep every fact, every name, every number in digits, and the joke. A name is always written the same way, and the storyteller speaks the same way in all lines.",
            lang.english
        );
        let secs = |s: &Spoken| s.end - s.start;
        let ask = |list: &[(usize, String)], before: &[String]| {
            let lines: Vec<String> = list.iter().enumerate().map(|(n, (i, why))| format!("{}. (at most {} letters{why}) {}", n + 1, room(secs(&todo[*i]), lang), todo[*i].text)).collect();
            let before = if before.is_empty() { String::new() } else { format!("ALREADY TRANSLATED: write names and speak in the same way\n{}\n\n", before.join("\n")) };
            format!("THE WHOLE STORY, only so that you understand it\n{story}\n\n{before}Translate these lines into {}. The number of letters is the most that people can read in the time.\nAnswer with one line for each, in exactly this form, and nothing else:\nnumber | translation\n\n{}", lang.english, lines.join("\n"))
        };
        let mut out = vec![String::new(); todo.len()];
        let all: Vec<usize> = (0..todo.len()).collect();
        let mut before: Vec<String> = known.iter().map(|p| format!("{} = {}", p.en, p.to)).collect();
        for part in all.chunks(BATCH) {
            before.drain(..before.len().saturating_sub(BATCH));
            // everything once, then only what is wrong, once more
            let mut list: Vec<(usize, String)> = part.iter().map(|i| (*i, String::new())).collect();
            for round in 0..2 {
                if !say(&format!("{}: {} of {} lines{}", lang.name, part[0], todo.len(), if round > 0 { ", correcting" } else { "" })) {
                    bail!("stopped");
                }
                let answer = numbered(&w.write_live(&system, &ask(&list, &before), &|_| say(""))?, list.len());
                for ((i, _), to) in list.iter().zip(answer) {
                    let Some(to) = to else { continue };
                    let bad = |t: &str| mistakes(&todo[*i].text, t, secs(&todo[*i]), lang).len();
                    if bad(&to) < bad(&out[*i]) || out[*i].is_empty() {
                        out[*i] = to;
                    }
                }
                list = part.iter().map(|i| (*i, mistakes(&todo[*i].text, &out[*i], secs(&todo[*i]), lang))).filter(|x| !x.1.is_empty()).map(|(i, m)| (i, format!("; your last answer {}", m.join(" and ")))).collect();
                if list.is_empty() {
                    break;
                }
            }
            before.extend(part.iter().filter(|i| !out[**i].is_empty()).map(|i| format!("{} = {}", todo[*i].text, out[*i])));
        }
        ensure!(out.iter().any(|t| !t.is_empty()), "The translator did not follow the form. Try again, or choose another one under Settings, Plug-ins.");
        Ok(out)
    }

    /// The subtitles of a video in a language, as a file for YouTube.
    pub fn srt_in(&self, e: &Episode, b: &Storyboard, lang: &Language) -> Result<String> {
        Ok(srt(&subtitles(&spoken(b), &self.track(e, lang)?, lang)))
    }

    /// The same video with the words in the picture in another language.
    pub fn board_in(&self, e: &Episode, b: &Storyboard, lang: &Language) -> Result<Storyboard> {
        ensure!(lang.drawable(), "the studio has no letters to draw {} into the picture; use the subtitle file", lang.english);
        let open = self.untranslated(e, b, lang)?;
        ensure!(open == 0, "{open} lines are not translated into {} yet", lang.english);
        Ok(in_language(b, &self.track(e, lang)?, lang))
    }

    /// Everything to upload in the other languages, next to the video. Without AI: it
    /// uses only what is translated already.
    pub fn package_languages(&self, e: &Episode, b: &Storyboard) -> Result<()> {
        for l in LANGUAGES.iter() {
            for f in [format!("subtitles-{}.srt", l.code), format!("upload-{}.txt", l.code)] {
                let _ = std::fs::remove_file(e.out.join(f));
            }
        }
        for (lang, _) in self.track_files(&e.channel.id, &e.slug) {
            let t = self.track(e, lang)?;
            std::fs::write(e.out.join(format!("subtitles-{}.srt", lang.code)), self.srt_in(e, b, lang)?)?;
            std::fs::write(e.out.join(format!("upload-{}.txt", lang.code)), format!("LANGUAGE\n{} ({})\n\nTITLE\n{}\n\nDESCRIPTION\n{}\n", lang.english, lang.tag, t.title.to, t.about.to))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_file_can_be_read_again() {
        let p = |en: &str, to: &str, own| Pair { en: en.into(), to: to.into(), own };
        let t = Track { language: "es".into(), title: p("The Emu War", "La guerra", false), about: Pair::default(), line: vec![p("It failed.", "Fracasó: \"nada\".", true), p("Why?", "", false)] };
        let text = toml::to_string_pretty(&t).unwrap();
        assert_eq!(toml::from_str::<Track>(&text).unwrap(), t);
        assert_eq!(text.matches("own").count(), 1, "only the user's lines say it: {text}");
    }
}
