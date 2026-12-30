//! An idea, or the user's own words -> a finished script with its voice.
use super::desk::{Desk, Telling};
use super::made::{IMPROVED, WARNINGS, WRITER};
use super::steps::{FACTS, LOOK, PICTURES, PROOF, STORY, VOICE, WORKED};
use super::worker::Next;
use super::make::{describe, retold, translate};
use crate::Server;
use anyhow::Result;
use studio_api::Order;
use studio_app::album::Shots;
use studio_app::draft::{Brief, Draft};
use studio_app::rehearsal::Rehearsal;
use studio_app::topics::in_spirit;
use studio_app::{Studio, story};
use studio_domain::channel::Channel;
use studio_domain::improve::Record;
use studio_domain::kind::Kind;
use studio_domain::length::format;
use studio_domain::script::Script;

pub fn write(s: &Server, d: &Desk, o: &Order) -> Result<Next> {
    let st = &s.studio;
    // the sources, the rules and the pictures know English; the title of the user's own words stays theirs
    let o = &Order { idea: if o.text.trim().is_empty() && o.pictures.is_empty() { st.in_english(&o.idea) } else { o.idea.clone() }, ..o.clone() };
    let w = Writing { st, d, o, channel: in_spirit(st.channel_as(&o.channel, &o.kind)?, &o.spirit), kind: kind(st, o)? };
    let open = || st.open_video(&o.channel, &o.slug);
    let mut records = vec![];
    // the name was free when it was ordered: a video means that the studio was closed after the
    // writing, and a story is not paid for twice
    if !st.has_video(&o.channel, &o.slug)? {
        // the voice begins while the story is still being written
        let (mut script, draft) = st.rehearse_in(&o.language, |voice| w.script(voice))?;
        if !o.captions.is_empty() {
            script.meta.insert("captions".into(), o.captions.clone());
        }
        st.save_script(&o.channel, &o.slug, &script)?;
        st.topic_told(o.topic, &o.channel, &o.slug)?;
        let e = open()?;
        st.keep_note(&e, WARNINGS, &draft.warnings)?;
        st.keep_note(&e, WRITER, &st.clock.take())?;
        records = draft.records;
    }
    retold(s, d, o)?;
    let e = open()?;
    d.step(VOICE)?;
    st.speak_while(&e.script, &|| d.wanted())?;
    let one = format(&e.script);
    // the pictures of the user stay as they are: nobody puts anything into them
    let own = !o.pictures.is_empty();
    if !own {
        d.step(PROOF)?;
        let p = st.polish_video(&o.channel, &o.slug, &[one], &|t| d.note(t))?;
        st.keep_note(&e, IMPROVED, &records.iter().map(Record::text).chain([p.text()]).collect::<Vec<_>>())?;
        describe(s, d, &open()?)?;
    }
    // is it boring? Without an answer the video is just as complete
    if !own && st.writer.as_ref().is_some() {
        d.note("Somebody hears the story for the first time");
        let _ = st.watch_while(&open()?, &|| d.wanted());
        d.go_on()?;
    }
    if o.look_first {
        let e = open()?;
        let (_, b) = s.shelf.plan(st, &e)?;
        translate(s, d, &e, &b)?;
        return Ok(Next::default());
    }
    // the subtitles are translated while the video is drawn
    Ok(Next { formats: vec![one], ..Default::default() })
}

/// What is ordered with the user's own pictures.
pub fn shots(o: &Order) -> Shots<'_> {
    Shots { pages: &o.pictures, idea: &o.idea, language: &o.language, credit: &o.credit, style: &o.style, voice: &o.voice, music: &o.music }
}

/// The words for the pictures while they grow, without the form around them.
fn heard(answer: &str) -> String {
    let words = answer.split_once("\n---").map_or("", |x| x.1).lines().filter(|l| !l.trim_start().starts_with(['[', '-']));
    words.collect::<Vec<_>>().join("\n").trim().to_string()
}

fn kind(st: &Studio, o: &Order) -> Result<Kind> {
    let kind = st.kind(&st.channel_as(&o.channel, &o.kind)?.kind).with(o.truth).calm(o.calm).tension(&o.tension);
    Ok(if o.length == "quick" { studio_domain::length::quick(&kind) } else { kind })
}

struct Writing<'a> {
    st: &'a Studio,
    d: &'a Desk<'a>,
    o: &'a Order,
    channel: Channel,
    kind: Kind,
}

impl Writing<'_> {
    fn script(&self, voice: &Rehearsal) -> Result<(Script, Draft)> {
        let (st, d, o) = (self.st, self.d, self.o);
        if !o.pictures.is_empty() {
            d.step(LOOK)?;
            return Ok((st.tell_pictures(&shots(o), &self.channel, &|t| d.typed(&heard(t)))?, Draft::default()));
        }
        let mut draft = self.words(voice)?;
        d.step(PICTURES)?;
        // own words in another language: the rules look for places and things in the English ones
        let mut own = Default::default();
        if !o.text.trim().is_empty() {
            (draft.text, own) = st.outline_in_english(&draft.text, &|t| d.note(t))?;
            // they are wanted in English
            if o.language.is_empty() {
                own.clear();
            }
        }
        // only a told story needs ideas for its pictures; the other kinds bring theirs
        let hints = if self.kind.play == "story" && !self.kind.computed() {
            // the words are fixed now, so all of them can be spoken
            if let Some(s) = self.plain(&draft.text) {
                voice.instead(s);
            }
            st.hints(&draft.text, &|t| d.note(t))
        } else {
            vec![]
        };
        let pictures = st.pictures_for(&draft.text, &|t| d.note(t))?;
        draft.warnings.extend(st.look_at(&self.kind, &pictures));
        d.go_on()?;
        let mut script = st.stage_as(&self.kind, &draft.text, &self.channel, &hints, &pictures)?;
        self.dress(&mut script);
        st.own_words(&mut script, &own);
        if o.length == "quick" {
            script.meta.insert("length".into(), "quick".into());
        }
        Ok((script, draft))
    }

    /// The narration: worked out, written from facts, invented, or the user's own.
    fn words(&self, voice: &Rehearsal) -> Result<Draft> {
        let (st, d, o, kind) = (self.st, self.d, self.o, &self.kind);
        if !o.text.trim().is_empty() {
            let text = story::outline(&o.idea, &o.text, !matches!(kind.play.as_str(), "story" | "photos"));
            return Ok(Draft { text: st.recipe(&self.channel, kind).dress(&text), ..Default::default() });
        }
        if kind.computed() {
            d.step(WORKED)?;
            let (text, warnings) = st.tell(&o.idea, &self.channel)?;
            let text = st.pitched(&text, kind, &|| d.wanted())?;
            return Ok(Draft { text: st.recipe(&self.channel, kind).dress(&text), warnings, ..Default::default() });
        }
        // a joke or an invented story claims nothing
        if !kind.fun() {
            d.step(FACTS)?;
        }
        let on = st.basis(&o.idea, kind, &o.wish.pages)?;
        let name = |title: &str| title.trim_start_matches("Wikipedia, ").split(" (CC").next().unwrap_or("").to_string();
        match &on.note {
            Some(_) => d.note("I found nothing, so I invent the story"),
            None => d.note(&on.facts.pages.iter().map(|p| name(&p.0)).collect::<Vec<_>>().join(", ")),
        };
        d.step(STORY)?;
        let to = Telling { desk: d, voice, stage: &|t| self.plain(t) };
        let mut draft = st.draft(&Brief { topic: &o.idea, facts: &on.facts, wish: &o.wish, channel: &self.channel, kind: &on.kind, rounds: 3, before: &[] }, &to)?;
        draft.warnings.splice(0..0, on.note);
        Ok(draft)
    }

    /// The words with their voices and without any staging: enough to speak them.
    fn plain(&self, text: &str) -> Option<Script> {
        let mut s = self.st.stage_as(&self.kind, text, &self.channel, &[], &[]).ok()?;
        self.dress(&mut s);
        self.st.episode(&self.o.slug, self.channel.clone(), s).ok().map(|e| e.script)
    }

    /// What the user chose for this one video.
    fn dress(&self, script: &mut Script) {
        for (k, v) in [("style", &self.o.style), ("voice", &self.o.voice), ("music", &self.o.music)] {
            if !v.is_empty() {
                script.meta.insert(k.into(), v.clone());
            }
        }
    }
}
