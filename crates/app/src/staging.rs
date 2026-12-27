//! Plain narration -> a script with places, people and music. No AI: the rules decide.
use crate::Studio;
use crate::wording::strip_stars;
use anyhow::Result;
use std::collections::BTreeSet;
use studio_domain::acting::{self, Thought};
use studio_domain::channel::Channel;
use studio_domain::edit::name_texts;
use studio_domain::kind::Kind;
use studio_domain::play::{Shown, play};
use studio_domain::script::{Script, parse};
use studio_domain::stage::{Hint, Words, direct, sentences};

impl Studio {
    /// Plain narration -> staged script. Without hints it needs no AI at all.
    pub fn stage(&self, outline: &str, channel: &Channel, hints: &[Hint]) -> Result<Script> {
        self.stage_as(&self.kind("story"), outline, channel, hints, &[])
    }

    /// The same for any kind of video; "pictures": one for every scene that asks for one.
    pub fn stage_as(&self, kind: &Kind, outline: &str, channel: &Channel, hints: &[Hint], pictures: &[Option<Shown>]) -> Result<Script> {
        let (actors, backgrounds) = self.artist.vocabulary();
        let (actors, backgrounds): (BTreeSet<_>, BTreeSet<_>) = (actors.into_iter().collect(), backgrounds.into_iter().collect());
        let cast = self.shared_cast().into_keys().collect();
        let music = self.tunes_for(channel);
        let words = Words { actors: &actors, backgrounds: &backgrounds, cast: &cast };
        let mut s = parse(&play(&kind.play, outline, &words, &music, pictures).unwrap_or_else(|| direct(outline, &words, &music, hints, pictures)))?;
        if kind.id != "story" {
            s.meta.insert("kind".into(), kind.id.clone());
        }
        if kind.fun() && s.get("own").is_empty() {
            s.meta.insert("own".into(), kind.own().into());
        }
        if kind.calm {
            s.meta.insert("hook".into(), "no".into());
        }
        // who made a real picture is said in the description
        for x in &s.scenes {
            if let Some(p) = x.args.get("file").and_then(|f| self.picture_note(f)) {
                let line = format!("Picture: \"{}\", {} {}", p.title, crate::kinds::credit(&p), p.page);
                if !s.sources.contains(&line) {
                    s.sources.push(line);
                }
            }
        }
        name_texts(&mut s);
        // how the voice says it: the ideas of the writer, and the rules wherever there are none
        let thoughts: Vec<Thought> = if hints.is_empty() { vec![] } else { sentences(outline).into_iter().zip(hints).map(|((_, text), h)| Thought { text: strip_stars(&text), mood: h.mood.clone(), word: h.word.clone() }).collect() };
        acting::direct(&mut s, &thoughts);
        for (k, v) in [("voice", channel.voice.clone()), ("speed", channel.speed.to_string()), ("style", channel.style.clone()), ("tags", channel.tags.clone())] {
            if s.get(k).is_empty() && !v.is_empty() {
                s.meta.insert(k.into(), v);
            }
        }
        Ok(s)
    }
}
