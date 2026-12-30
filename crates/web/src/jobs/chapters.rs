//! One idea -> one long video: a single story in parts, or several stories when the user asked for them.
//! Either way it is one video in the list. Others come only from the switches: a teaser, and a Short from
//! every one of several stories.
use super::desk::{Desk, Telling};
use super::made::{WARNINGS, WRITER};
use super::make::{describe, described, retold, translate};
use super::steps::{CHAPTERS, LINKS, STORY, VOICE, WHOLE};
use super::worker::Next;
use crate::Server;
use crate::shelf::Shelf;
use anyhow::Result;
use studio_api::Order;
use studio_app::Studio;
use studio_app::topics::in_spirit;
use studio_domain::length::format;
use studio_domain::shots::is_painted;

pub fn write(s: &Server, d: &Desk, o: &Order) -> Result<Next> {
    let st = &s.studio;
    // the sources and the rules know English
    let o = &Order { idea: st.in_english(&o.idea), ..o.clone() };
    let new = !st.has_video(&o.channel, &o.slug)?;
    if new {
        script(st, &s.shelf, d, o)?;
    }
    if (retold(s, d, o)? || new) && !several(o) {
        // the same people in all parts, so they are described for the whole story at once
        describe(s, d, &st.open_video(&o.channel, &o.slug)?)?;
    }
    let e = st.open_video(&o.channel, &o.slug)?;
    d.step(VOICE)?;
    let (_, b) = s.shelf.plan(st, &e)?;
    if o.look_first {
        translate(s, d, &e, &b)?;
        return Ok(Next::default());
    }
    // the stories become Shorts, one after the other; each says where the full video is
    let mut shorts = vec![];
    if o.shorts {
        for x in st.read_script(&o.channel, &o.slug)?.scenes.iter().filter(|x| !x.include.is_empty()) {
            let slug = x.include.rsplit('/').next().unwrap_or("").trim();
            shorts.push((slug.to_string(), st.read_script(&o.channel, slug)?.get("title").to_string()));
        }
    }
    Ok(Next { formats: vec![format(&e.script)], shorts, teaser: o.teaser })
}

/// An order from before there was a choice goes on as it began: its chapters are in the list.
fn several(o: &Order) -> bool {
    o.several || o.ready.iter().any(|r| !r.slug.is_empty())
}

/// Writes the video, in parts because it is too long for one answer of the writer.
fn script(st: &Studio, shelf: &Shelf, d: &Desk, o: &Order) -> Result<()> {
    let mut channel = in_spirit(st.channel_as(&o.channel, &o.kind)?, &o.spirit);
    for (to, v) in [(&mut channel.style, &o.style), (&mut channel.voice, &o.voice)] {
        if !v.is_empty() {
            to.clone_from(v);
        }
    }
    let kind = st.kind(&channel.kind).with(o.truth).calm(o.calm).tension(&o.tension);
    // the looks of a channel take turns from video to video, not from chapter to chapter
    if o.style.is_empty() {
        let look = st.recipe(&channel, &kind).style;
        if !look.is_empty() {
            channel.style = look;
        }
    }
    channel.looks.clear();
    // a part that is written is spoken while the next one is being written
    let (warnings, mut script) = st.rehearse_in(&o.language, |voice| -> Result<_> {
        let to = Telling { desk: d, voice, stage: &|_| None };
        // the ready ones are there when the studio was closed, or when something failed after them
        let (script, mut warnings, more);
        if several(o) {
            d.step(CHAPTERS)?;
            let mut chapters;
            (chapters, warnings) = st.write_chapters(&o.idea, &channel, &kind, &o.wish.points, &o.ready, &to)?;
            // what gets its own video or its own paintings is told in its language now, the rest with the whole
            let now = !o.language.is_empty() && (o.shorts || is_painted(&st.style(&channel.style)));
            for c in &mut chapters {
                if now {
                    c.script = st.retell(&c.script, &o.language, &o.voice, &|t| d.note(t))?;
                }
                // every story has its own time and its own people
                c.script = described(st, shelf, d, &channel, std::mem::take(&mut c.script))?;
            }
            if o.shorts {
                st.save_chapters(&channel, &mut chapters, &o.slug)?;
            }
            d.step(LINKS)?;
            (script, more) = st.join_chapters(&o.idea, &channel, &kind, &chapters, &|| d.wanted())?;
        } else {
            d.step(STORY)?;
            let parts;
            (parts, warnings) = st.write_story(&o.idea, &channel, &kind, &o.wish, &o.ready, &to)?;
            d.step(WHOLE)?;
            (script, more) = st.join_story(&o.idea, &channel, &kind, &parts, &|| d.wanted())?;
        }
        warnings.extend(more);
        Ok((warnings, script))
    })?;
    if !o.captions.is_empty() {
        script.meta.insert("captions".into(), o.captions.clone());
    }
    if !o.music.is_empty() {
        script.meta.insert("music".into(), o.music.clone());
        // who chooses one music wants to hear that one, not another one in every part
        script.scenes.iter_mut().for_each(|x| drop(x.args.remove("tune")));
    }
    if o.teaser {
        // whoever looks first gets the teaser when the film is made
        script.meta.insert("teaser".into(), studio_domain::teaser::end(&o.teaser_end).map_or("yes", |e| e.id).into());
    }
    st.save_script(&o.channel, &o.slug, &script)?;
    st.topic_told(o.topic, &o.channel, &o.slug)?;
    let e = st.open_video(&o.channel, &o.slug)?;
    st.keep_note(&e, WARNINGS, &warnings)?;
    st.keep_note(&e, WRITER, &st.clock.take())
}

#[cfg(test)]
mod tests {
    use super::super::queue::{Hand, Jobs, Work};
    use super::*;
    use studio_domain::truth::Truth;
    use studio_testkit::writer::{ScriptedWriter, ask};
    use studio_testkit::{CHANNEL, Kit};

    const GOOD: &str = include_str!("../../../../tests/scripts/emu-war.txt");
    const TALE: &str = include_str!("../../../../tests/scripts/aliens-in-traffic.txt");
    const IDEA: &str = "the war Australia lost to birds";

    /// Somebody orders a long video; the names in the list afterwards, and what the writer was asked.
    fn ordered(several: bool, shorts: bool) -> (Kit, Vec<String>) {
        let plan: String = (1..=8).map(|n| format!("Day {n} | The army drives to the farm and the emus run away again\n")).collect();
        let w = ScriptedWriter::good(&["Emu War", "Emu"], GOOD)
            .on(r#""a documentary of ten minutes tells this story""#, "STORY | Emu")
            .on(r#""which of these paragraphs make this story deeper""#, "1, 2")
            .on(r#""plan the whole story before anybody writes it""#, &plan)
            .on(r#""the video is too short""#, "NONE")
            .on(r#""write what stands beside it on youtube""#, "title: The Army Ran Out of Time\nabout: One war. Two guns.\ntags: emu, war\nthumb: NO WAY|OUT")
            .on("write the words that hold them together", "title: Three Escapes\nabout: Three stories.\ntags: a, b\nthumb: NO WAY|OUT\nINTRO: The army ran. The birds came. Wait for the last one.\nEND: The birds won.")
            .on(ask::PITCH, "The Army Lost Everything | NO WAY | OUT\nBEST | 1");
        // the test kit knows too few true stories for a long video of several, so these are invented
        let names = ["The ship of Dora", "The road of Dora", "The ticket of Dora", "The end of Dora"];
        let chapters: String = names.iter().map(|n| format!("{n} | Dora meets the aliens again and it gets worse\n")).collect();
        let w = if several { w.on(ask::CHOOSE, "NONE").on(ask::DRAFT, TALE).on(r#""an invented story of ten minutes needs chapters""#, &chapters) } else { w };
        let truth = if several { Truth::Invented } else { Truth::default() };
        let k = Kit::written_by(w).unwrap();
        let o = Order { truth, channel: CHANNEL.into(), slug: "ten-minutes".into(), idea: IDEA.into(), length: "long".into(), several, shorts, ..Default::default() };
        let jobs = Jobs::default();
        jobs.add(Work::Order(o.clone()), "Ten minutes");
        script(&k.studio, &Shelf::new(&k.studio.root), &Desk::new(&jobs, &jobs.take(Hand::Writer)), &o).unwrap();
        let list = k.studio.videos(CHANNEL).unwrap();
        (k, list)
    }

    #[test]
    fn one_order_is_one_video_about_what_was_asked_for() {
        let (k, list) = ordered(false, false);
        assert_eq!(list, ["ten-minutes"], "nothing else is in the list");
        let s = k.studio.read_script(CHANNEL, "ten-minutes").unwrap();
        assert!(s.scenes.iter().all(|x| x.include.is_empty()) && s.get("teaser").is_empty(), "and nothing else will be made");
        let q = k.writer.as_ref().unwrap().asked(ask::DRAFT);
        assert!(q.len() >= 8 && q.iter().all(|q| q.contains(&format!("All parts together tell one story: {IDEA}"))), "{}", q.len());
    }

    #[test]
    fn several_stories_are_one_video_too() {
        let (k, list) = ordered(true, false);
        assert_eq!(list, ["ten-minutes"]);
        let s = k.studio.read_script(CHANNEL, "ten-minutes").unwrap();
        assert_eq!(s.scenes.iter().filter(|x| x.args.contains_key("chapter")).count(), 4);
        // only who wants Shorts gets more videos
        let (k, list) = ordered(true, true);
        assert_eq!(list.len(), 5, "{list:?}");
        assert!(list.iter().filter(|v| *v != "ten-minutes").all(|v| k.studio.read_script(CHANNEL, v).unwrap().get("full") == "ten-minutes"));
    }
}
