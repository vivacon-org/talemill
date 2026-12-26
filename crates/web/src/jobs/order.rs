//! An idea, or the user's own words -> a finished script with its voice.
use super::desk::{Desk, Telling};
use super::made::{IMPROVED, WARNINGS, WRITER};
use super::steps::{FACTS, PICTURES, PROOF, STORY, VOICE, WORKED, formats};
use super::worker::Next;
use super::make::{describe, translate};
use crate::Server;
use anyhow::Result;
use studio_api::Order;
use studio_app::draft::{Brief, Draft};
use studio_app::rehearsal::Rehearsal;
use studio_app::research::Facts;
use studio_app::topics::in_spirit;
use studio_app::{Studio, story};
use studio_domain::channel::Channel;
use studio_domain::improve::Record;
use studio_domain::kind::Kind;
use studio_domain::script::Script;

pub fn write(s: &Server, d: &Desk, o: &Order) -> Result<Next> {
    let st = &s.studio;
    let w = Writing { st, d, o, channel: in_spirit(st.channel(&o.channel)?, &o.spirit), kind: kind(st, o)? };
    let open = || st.open_video(&o.channel, &o.slug);
    let mut records = vec![];
    // the name was free when it was ordered: a video means that the studio was closed after the
    // writing, and a story is not paid for twice
    if !st.has_video(&o.channel, &o.slug)? {
        // the voice begins while the story is still being written
        let (script, draft) = st.rehearse(|voice| w.script(voice))?;
        st.save_script(&o.channel, &o.slug, &script)?;
        st.topic_told(o.topic, &o.channel, &o.slug)?;
        let e = open()?;
        st.keep_note(&e, WARNINGS, &draft.warnings)?;
        st.keep_note(&e, WRITER, &st.clock.take())?;
        records = draft.records;
    }
    let e = open()?;
    d.step(VOICE)?;
    st.speak_while(&e.script, &|| d.wanted())?;
    d.step(PROOF)?;
    let p = st.polish_video(&o.channel, &o.slug, &formats(&o.formats), &|t| d.note(t))?;
    st.keep_note(&e, IMPROVED, &records.iter().map(Record::text).chain([p.text()]).collect::<Vec<_>>())?;
    describe(s, d, &open()?)?;
    // is it boring? Without an answer the video is just as complete
    if st.writer.as_ref().is_some() {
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
    Ok(Next { formats: formats(&o.formats), ..Default::default() })
}

fn kind(st: &Studio, o: &Order) -> Result<Kind> {
    let kind = st.kind(&st.channel(&o.channel)?.kind);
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
        let mut draft = self.words(voice)?;
        d.step(PICTURES)?;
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
        if o.length == "quick" {
            script.meta.insert("length".into(), "quick".into());
        }
        if o.formats.len() == 1 {
            script.meta.insert("formats".into(), o.formats[0].clone());
        }
        Ok((script, draft))
    }

    /// The narration: worked out, written from facts, or the user's own.
    fn words(&self, voice: &Rehearsal) -> Result<Draft> {
        let (st, d, o, kind) = (self.st, self.d, self.o, &self.kind);
        if !o.text.trim().is_empty() {
            let text = story::outline(&o.idea, &o.text, !matches!(kind.play.as_str(), "story" | "photos"));
            return Ok(Draft { text: st.recipe(&self.channel, kind).dress(&text), ..Default::default() });
        }
        if kind.computed() {
            d.step(WORKED)?;
            let (text, warnings) = st.tell(&o.idea, &self.channel)?;
            return Ok(Draft { text: st.recipe(&self.channel, kind).dress(&text), warnings, ..Default::default() });
        }
        let facts = &self.facts()?;
        d.step(STORY)?;
        let to = Telling { desk: d, voice, stage: &|t| self.plain(t) };
        st.draft(&Brief { topic: &o.idea, facts, wish: &o.wish, channel: &self.channel, kind, rounds: 3 }, &to)
    }

    /// A joke or a made-up talk claims nothing.
    fn facts(&self) -> Result<Facts> {
        let (st, d, o) = (self.st, self.d, self.o);
        if self.kind.fun() {
            return Ok(Facts::default());
        }
        d.step(FACTS)?;
        let facts = if o.wish.pages.is_empty() { st.facts_for(&o.idea, &self.kind)? } else { st.facts_of(&o.wish.pages)? };
        let name = |title: &str| title.trim_start_matches("Wikipedia, ").split(" (CC").next().unwrap_or("").to_string();
        d.note(&facts.pages.iter().map(|p| name(&p.0)).collect::<Vec<_>>().join(", "));
        Ok(facts)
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
