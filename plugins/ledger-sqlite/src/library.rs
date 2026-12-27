//! What everybody shares, in the same file: channels, topics, videos, subtitles, small things, deeds.
use crate::Sqlite;
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, Row, params};
use studio_domain::channel::Channel;
use studio_domain::library::{Deed, Past, State, Topic, Written};
use studio_domain::ports::Library;
use studio_domain::subtitle::Track;

const STATES: [(State, &str); 3] = [(State::Open, "open"), (State::Made, "made"), (State::Dropped, "dropped")];

fn word(s: State) -> &'static str {
    STATES.iter().find(|x| x.0 == s).map_or("open", |x| x.1)
}

/// The id is a column of its own.
fn settings(c: &Channel) -> Result<String> {
    Ok(serde_json::to_string(&Channel { id: String::new(), ..c.clone() })?)
}

fn channel(id: String, text: &str) -> Result<Channel> {
    let c: Channel = serde_json::from_str(text).with_context(|| format!("the settings of the channel '{id}'"))?;
    Ok(Channel { id, ..c })
}

fn written(r: &Row) -> rusqlite::Result<Written> {
    let n = |k: &str| r.get::<_, i64>(k).map(|n| n as u64);
    Ok(Written { channel: r.get("channel")?, slug: r.get("slug")?, title: r.get("title")?, script: r.get("script")?, version: n("version")?, changed_at: n("changed_at")? })
}

fn topic(r: &Row) -> rusqlite::Result<Topic> {
    let state: String = r.get("state")?;
    Ok(Topic {
        id: r.get::<_, i64>("id")? as u64,
        kind: r.get("kind")?,
        topic: r.get("topic")?,
        hook: r.get("hook")?,
        spirit: r.get("spirit")?,
        origin: r.get("origin")?,
        country: r.get("country")?,
        invented: r.get("invented")?,
        state: STATES.iter().find(|s| s.1 == state).map_or(State::Open, |s| s.0),
        video: r.get("video")?,
        script: r.get("script")?,
    })
}

/// One that is known stays as it is, but what only the new one knows is not lost: a spirit, a script.
const ADD_TOPIC: &str = "INSERT INTO topics (kind, topic, hook, spirit, origin, country, state, video, script, invented)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
    ON CONFLICT (kind, topic) DO UPDATE SET hook = coalesce(nullif(excluded.hook, ''), hook), spirit = coalesce(nullif(excluded.spirit, ''), spirit),
      origin = excluded.origin, country = coalesce(nullif(excluded.country, ''), country), script = excluded.script, invented = excluded.invented, changed_at = unixepoch()
    WHERE state = 'open' AND script = '' AND (excluded.script <> '' OR (spirit = '' AND excluded.spirit <> ''))";

fn add_topic(db: &rusqlite::Connection, t: &Topic) -> rusqlite::Result<usize> {
    db.execute(ADD_TOPIC, params![t.kind, t.topic, t.hook, t.spirit, t.origin, t.country, word(t.state), t.video, t.script, t.invented])
}

fn put_channel(db: &Connection, c: &Channel) -> Result<()> {
    let done = db.execute(
        "INSERT INTO channels (id, name, kind, settings) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, kind = excluded.kind, settings = excluded.settings, changed_at = unixepoch()",
        params![c.id, c.name, c.kind, settings(c)?],
    );
    match done {
        Err(e) if e.to_string().contains("channels.kind") => bail!("another channel tells its stories in this way already"),
        done => Ok(done.map(|_| ())?),
    }
}

impl Library for Sqlite {
    fn channels(&self) -> Result<Vec<Channel>> {
        let db = self.db();
        let mut q = db.prepare("SELECT id, settings FROM channels ORDER BY name, id")?;
        let rows: Vec<(String, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        rows.into_iter().map(|(id, text)| channel(id, &text)).collect()
    }

    fn save_channel(&self, c: &Channel) -> Result<()> {
        put_channel(&self.db(), c)
    }

    fn swap_channels(&self, a: &Channel, b: &Channel) -> Result<()> {
        let mut db = self.db();
        let t = db.transaction()?;
        // no two may have the same way, not even for a moment
        t.execute("UPDATE channels SET kind = '~' || id WHERE id IN (?1, ?2)", params![a.id, b.id])?;
        put_channel(&t, a)?;
        put_channel(&t, b)?;
        Ok(t.commit()?)
    }

    fn retire_channel(&self, p: &Past, topics: &[Topic]) -> Result<()> {
        let c = &p.channel;
        let mut db = self.db();
        let t = db.transaction()?;
        t.execute(
            "INSERT INTO past_channels (id, name, kind, about, spirit, settings, videos, removed_on, why)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, coalesce(nullif(?8, ''), date('now')), ?9)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, kind = excluded.kind, about = excluded.about, spirit = excluded.spirit,
               settings = excluded.settings, videos = excluded.videos, removed_on = excluded.removed_on, why = excluded.why",
            params![c.id, c.name, c.kind, c.about, c.tone, settings(c)?, p.videos as i64, p.removed_on, p.why],
        )?;
        for x in topics {
            add_topic(&t, x)?;
        }
        t.execute("DELETE FROM channels WHERE id = ?1", [&c.id])?;
        Ok(t.commit()?)
    }

    fn past_channels(&self) -> Result<Vec<Past>> {
        let db = self.db();
        let mut q = db.prepare("SELECT id, settings, videos, removed_on, why FROM past_channels ORDER BY removed_on DESC, name")?;
        let rows: Vec<(String, String, i64, String, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
        rows.into_iter().map(|(id, text, videos, removed_on, why)| Ok(Past { channel: channel(id, &text)?, videos: videos as usize, removed_on, why })).collect()
    }

    fn videos(&self, channel: &str) -> Result<Vec<Written>> {
        let db = self.db();
        let mut q = db.prepare("SELECT * FROM videos WHERE channel = ?1 AND removed_at IS NULL ORDER BY changed_at DESC, id DESC")?;
        Ok(q.query_map([channel], written)?.collect::<rusqlite::Result<_>>()?)
    }

    fn video(&self, channel: &str, slug: &str) -> Result<Option<Written>> {
        Ok(self.db().query_row("SELECT * FROM videos WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL", [channel, slug], written).optional()?)
    }

    fn save_video(&self, w: &Written, seen: Option<u64>) -> Result<Option<u64>> {
        let (seen, at) = (seen.map(|v| v as i64), w.changed_at as i64);
        let db = self.db();
        let new = db
            .query_row(
                "UPDATE videos SET title = ?3, script = ?4, version = version + 1, changed_at = coalesce(nullif(?5, 0), unixepoch())
                 WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL AND (?6 IS NULL OR version = ?6) RETURNING version",
                params![w.channel, w.slug, w.title, w.script, at, seen],
                |r| r.get::<_, i64>(0),
            )
            .optional()?;
        if new.is_some() || seen.is_some() {
            return Ok(new.map(|v| v as u64));
        }
        db.execute(
            "INSERT INTO videos (channel, slug, title, script, changed_at) VALUES (?1, ?2, ?3, ?4, coalesce(nullif(?5, 0), unixepoch()))",
            params![w.channel, w.slug, w.title, w.script, at],
        )
        .with_context(|| format!("the channel '{}' does not exist", w.channel))?;
        Ok(Some(1))
    }

    fn trash_video(&self, channel: &str, slug: &str, when: u64) -> Result<bool> {
        Ok(self.db().execute("UPDATE videos SET removed_at = ?3 WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL", params![channel, slug, when as i64])? > 0)
    }

    fn restore_video(&self, channel: &str, slug: &str, when: u64) -> Result<bool> {
        let done = self.db().execute("UPDATE videos SET removed_at = NULL WHERE channel = ?1 AND slug = ?2 AND removed_at = ?3", params![channel, slug, when as i64]);
        match done {
            Err(e) if e.to_string().contains("UNIQUE") => bail!("there is a new video with the same name now"),
            done => Ok(done? > 0),
        }
    }

    fn move_video(&self, channel: &str, slug: &str, to: &str) -> Result<bool> {
        let done = self.db().execute("UPDATE videos SET channel = ?3 WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL", [channel, slug, to]);
        match done {
            Err(e) if e.to_string().contains("UNIQUE") => bail!("'{to}' has a video with this name already"),
            done => Ok(done.with_context(|| format!("the channel '{to}' does not exist"))? > 0),
        }
    }

    fn tracks(&self, channel: &str, slug: &str) -> Result<Vec<(Track, u64)>> {
        let db = self.db();
        let mut q = db.prepare("SELECT s.track, s.changed_at FROM subtitles s JOIN videos v ON v.id = s.video_id WHERE v.channel = ?1 AND v.slug = ?2 AND v.removed_at IS NULL ORDER BY s.language")?;
        let rows: Vec<(String, i64)> = q.query_map([channel, slug], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        rows.into_iter().map(|(t, at)| Ok((serde_json::from_str(&t)?, at as u64))).collect()
    }

    fn save_track(&self, channel: &str, slug: &str, t: &Track, at: u64) -> Result<()> {
        let n = self.db().execute(
            "INSERT INTO subtitles (video_id, language, track, changed_at) SELECT id, ?3, ?4, coalesce(nullif(?5, 0), unixepoch()) FROM videos WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL
             ON CONFLICT (video_id, language) DO UPDATE SET track = excluded.track, changed_at = excluded.changed_at WHERE track <> excluded.track",
            params![channel, slug, t.language, serde_json::to_string(t)?, at as i64],
        )?;
        // the same again changes nothing, and is no mistake
        if n == 0 && self.video(channel, slug)?.is_none() { bail!("this video does not exist any more") } else { Ok(()) }
    }

    fn remove_track(&self, channel: &str, slug: &str, language: &str) -> Result<()> {
        self.db().execute("DELETE FROM subtitles WHERE language = ?3 AND video_id = (SELECT id FROM videos WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL)", [channel, slug, language])?;
        Ok(())
    }

    fn note(&self, channel: &str, slug: &str, name: &str) -> Result<Option<String>> {
        let db = self.db();
        let q = "SELECT n.value FROM notes n JOIN videos v ON v.id = n.video_id WHERE v.channel = ?1 AND v.slug = ?2 AND v.removed_at IS NULL AND n.name = ?3";
        Ok(db.query_row(q, [channel, slug, name], |r| r.get(0)).optional()?)
    }

    fn keep_note(&self, channel: &str, slug: &str, name: &str, value: &str) -> Result<()> {
        // a video that somebody removed in the meantime needs no notes
        self.db().execute(
            "INSERT INTO notes (video_id, name, value) SELECT id, ?3, ?4 FROM videos WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL
             ON CONFLICT (video_id, name) DO UPDATE SET value = excluded.value, changed_at = unixepoch()",
            [channel, slug, name, value],
        )?;
        Ok(())
    }

    fn topics(&self, kind: &str) -> Result<Vec<Topic>> {
        let db = self.db();
        // a list does not need the scripts, only whether there is one
        let mut q = db.prepare(
            "SELECT id, kind, topic, hook, spirit, origin, country, invented, state, video, CASE WHEN script = '' THEN '' ELSE 'kept' END AS script
             FROM topics WHERE ?1 = '' OR kind = ?1 ORDER BY id DESC",
        )?;
        Ok(q.query_map([kind], topic)?.collect::<rusqlite::Result<_>>()?)
    }

    fn topic(&self, id: u64) -> Result<Option<Topic>> {
        Ok(self.db().query_row("SELECT * FROM topics WHERE id = ?1", [id as i64], topic).optional()?)
    }

    fn add_topics(&self, all: &[Topic]) -> Result<usize> {
        let mut db = self.db();
        let t = db.transaction()?;
        // the first one of the list stays the first one on the page
        let mut new = 0;
        for x in all.iter().rev() {
            new += add_topic(&t, x)?;
        }
        t.commit()?;
        Ok(new)
    }

    fn topic_is(&self, id: u64, state: State, video: &str) -> Result<()> {
        self.db().execute("UPDATE topics SET state = ?2, video = ?3, changed_at = unixepoch() WHERE id = ?1", params![id as i64, word(state), video])?;
        Ok(())
    }

    fn records(&self, what: &str) -> Result<Vec<(String, String)>> {
        let db = self.db();
        let mut q = db.prepare("SELECT id, value FROM records WHERE what = ?1 ORDER BY changed_at DESC, id")?;
        Ok(q.query_map([what], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    fn keep(&self, what: &str, id: &str, value: &str) -> Result<()> {
        self.db().execute(
            "INSERT INTO records (what, id, value) VALUES (?1, ?2, ?3) ON CONFLICT (what, id) DO UPDATE SET value = excluded.value, changed_at = unixepoch()",
            [what, id, value],
        )?;
        Ok(())
    }

    fn forget(&self, what: &str, id: &str) -> Result<()> {
        self.db().execute("DELETE FROM records WHERE what = ?1 AND id = ?2", [what, id])?;
        Ok(())
    }

    fn remember(&self, d: &Deed) -> Result<()> {
        let db = self.db();
        let same = db.execute(
            "UPDATE deeds SET times = times + 1, at = unixepoch()
             WHERE id = (SELECT max(id) FROM deeds WHERE who = ?1) AND what = ?2 AND channel = ?3 AND thing = ?4 AND at > unixepoch() - 1800",
            [&d.who, &d.what, &d.channel, &d.thing],
        )?;
        if same == 0 {
            db.execute("INSERT INTO deeds (who, what, channel, thing) VALUES (?1, ?2, ?3, ?4)", [&d.who, &d.what, &d.channel, &d.thing])?;
        }
        Ok(())
    }

    fn deeds(&self, n: u32) -> Result<Vec<Deed>> {
        let db = self.db();
        let mut q = db.prepare("SELECT at, who, what, channel, thing, times FROM deeds ORDER BY at DESC, id DESC LIMIT ?1")?;
        let deed = |r: &Row| Ok(Deed { at: r.get::<_, i64>(0)? as u64, who: r.get(1)?, what: r.get(2)?, channel: r.get(3)?, thing: r.get(4)?, times: r.get(5)? });
        Ok(q.query_map([n], deed)?.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn open() -> Sqlite {
        Sqlite::open(Path::new(":memory:")).unwrap()
    }
    fn way(id: &str, kind: &str) -> Channel {
        Channel { id: id.into(), name: id.to_uppercase(), kind: kind.into(), ..Default::default() }
    }
    fn text(slug: &str, script: &str) -> Written {
        Written { channel: "c".into(), slug: slug.into(), title: "T".into(), script: script.into(), ..Default::default() }
    }

    #[test]
    fn every_way_of_telling_has_one_channel() {
        let l = open();
        l.save_channel(&way("c", "story")).unwrap();
        assert!(l.save_channel(&way("d", "story")).unwrap_err().to_string().contains("already"));
        l.save_channel(&way("d", "quiz")).unwrap();
        assert!(l.save_channel(&way("d", "story")).is_err(), "nor can it become one");
        // the same channel again is a change
        l.save_channel(&Channel { tone: "dry".into(), ..way("c", "story") }).unwrap();
        assert_eq!(l.channels().unwrap(), [Channel { tone: "dry".into(), ..way("c", "story") }, way("d", "quiz")]);
        // two can swap, but nobody can take what a third one has
        l.swap_channels(&way("c", "quiz"), &way("d", "story")).unwrap();
        assert_eq!(l.channels().unwrap(), [way("c", "quiz"), way("d", "story")]);
        l.save_channel(&way("e", "talk")).unwrap();
        assert!(l.swap_channels(&way("c", "talk"), &way("d", "quiz")).is_err());
        assert_eq!(l.channels().unwrap(), [way("c", "quiz"), way("d", "story"), way("e", "talk")], "all or nothing");
    }

    #[test]
    fn two_people_do_not_write_over_each_other() {
        let l = open();
        l.save_channel(&way("c", "story")).unwrap();
        assert_eq!(l.save_video(&text("v", "one"), None).unwrap(), Some(1));
        assert_eq!(l.save_video(&text("v", "two"), Some(1)).unwrap(), Some(2));
        assert_eq!(l.save_video(&text("v", "late"), Some(1)).unwrap(), None);
        assert_eq!(l.video("c", "v").unwrap().unwrap().script, "two");
        // the studio itself does not ask
        assert_eq!(l.save_video(&text("v", "three"), None).unwrap(), Some(3));
        assert!(l.save_video(&Written { channel: "nobody".into(), ..text("v", "") }, None).is_err());
        // the one that was changed last comes first
        for (slug, at) in [("old", 100), ("older", 50)] {
            l.save_video(&Written { changed_at: at, ..text(slug, "x") }, None).unwrap();
        }
        assert_eq!(l.videos("c").unwrap().iter().map(|w| w.slug.as_str()).collect::<Vec<_>>(), ["v", "old", "older"]);
    }

    #[test]
    fn what_belongs_to_a_video_goes_and_comes_with_it() {
        let l = open();
        l.save_channel(&way("c", "story")).unwrap();
        l.save_channel(&way("d", "quiz")).unwrap();
        l.save_video(&text("v", "one"), None).unwrap();
        let t = Track { language: "vi".into(), ..Default::default() };
        l.save_track("c", "v", &t, 0).unwrap();
        l.keep_note("c", "v", "made", "{\"key\":\"1\"}").unwrap();
        let there = |c: &str| (l.video(c, "v").unwrap().is_some(), l.tracks(c, "v").unwrap().len(), l.note(c, "v", "made").unwrap().is_some());
        assert!(l.trash_video("c", "v", 7).unwrap() && !l.trash_video("c", "v", 8).unwrap());
        assert_eq!(there("c"), (false, 0, false));
        assert!(l.save_track("c", "v", &t, 0).is_err());
        // a new one with this name has nothing of the old one, and is not pushed away by it
        l.save_video(&text("v", "new"), None).unwrap();
        assert_eq!(there("c"), (true, 0, false));
        assert!(l.restore_video("c", "v", 7).unwrap_err().to_string().contains("same name"));
        l.trash_video("c", "v", 9).unwrap();
        assert!(l.restore_video("c", "v", 7).unwrap() && !l.restore_video("c", "v", 7).unwrap());
        assert_eq!((there("c"), l.video("c", "v").unwrap().unwrap().script.as_str()), ((true, 1, true), "one"));
        assert!(l.move_video("c", "v", "d").unwrap() && l.move_video("d", "v", "nobody").is_err());
        assert_eq!((there("c"), there("d")), ((false, 0, false), (true, 1, true)));
    }

    #[test]
    fn a_channel_that_goes_leaves_its_topics() {
        let l = open();
        l.save_channel(&way("c", "story")).unwrap();
        l.save_video(&text("v", "one"), None).unwrap();
        l.save_track("c", "v", &Track { language: "vi".into(), ..Default::default() }, 0).unwrap();
        let t = Topic { kind: "story".into(), topic: "Emu War".into(), spirit: "deadpan".into(), origin: "C".into(), script: "one".into(), ..Default::default() };
        let p = Past { channel: way("c", "story"), videos: 1, removed_on: "2026-12-26".into(), why: "one way, one channel".into() };
        l.retire_channel(&p, std::slice::from_ref(&t)).unwrap();
        let rows = |table: &str| l.db().query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(["channels", "videos", "subtitles"].map(rows), [0; 3]);
        assert_eq!(l.past_channels().unwrap(), [p]);
        let all = l.topics("story").unwrap();
        assert_eq!((all.len(), all[0].script.as_str(), all[0].spirit.as_str()), (1, "kept", "deadpan"));
        assert_eq!(l.topic(all[0].id).unwrap().unwrap(), Topic { id: all[0].id, ..t });
        // its place is free for another one
        l.save_channel(&way("new", "story")).unwrap();
    }

    #[test]
    fn a_topic_is_known_once_and_keeps_its_state() {
        let l = open();
        let t = |topic: &str| Topic { kind: "story".into(), topic: topic.into(), ..Default::default() };
        assert_eq!(l.add_topics(&[t("A"), t("B")]).unwrap(), 2);
        assert_eq!(l.topics("").unwrap().iter().map(|t| t.topic.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        let a = l.topics("story").unwrap()[0].id;
        l.topic_is(a, State::Made, "c/v").unwrap();
        assert_eq!(l.add_topics(&[t("A"), t("C")]).unwrap(), 1);
        let a = l.topic(a).unwrap().unwrap();
        assert_eq!((a.state, a.video.as_str()), (State::Made, "c/v"));
        assert!(l.topics("quiz").unwrap().is_empty() && l.topic(99).unwrap().is_none());
        // what only the new one knows is taken over, but nothing that was made or has a script
        let more = |topic: &str, script: &str| Topic { spirit: "dry".into(), script: script.into(), origin: "Old".into(), ..t(topic) };
        assert_eq!(l.add_topics(&[more("A", "x"), more("B", ""), more("C", "x")]).unwrap(), 2);
        assert_eq!(l.add_topics(&[more("B", ""), more("C", "y")]).unwrap(), 0);
        let all = l.topics("story").unwrap();
        let get = |n: &str| l.topic(all.iter().find(|t| t.topic == n).unwrap().id).unwrap().unwrap();
        assert_eq!([get("A").script, get("B").spirit, get("C").script], ["", "dry", "x"]);
        // an invented one stays invented
        l.add_topics(&[Topic { invented: true, ..t("D") }]).unwrap();
        let all = l.topics("story").unwrap();
        assert!(all[0].invented && !all[1].invented && l.topic(all[0].id).unwrap().unwrap().invented);
    }

    #[test]
    fn the_same_deed_is_counted() {
        let l = open();
        let d = |who: &str, what: &str| Deed { who: who.into(), what: what.into(), channel: "c".into(), thing: "v".into(), ..Default::default() };
        for x in [d("Ann", "changed"), d("Ann", "changed"), d("Bob", "changed"), d("Ann", "changed"), d("Ann", "drew"), d("Ann", "changed")] {
            l.remember(&x).unwrap();
        }
        let all: Vec<(String, String, u32)> = l.deeds(10).unwrap().into_iter().map(|d| (d.who, d.what, d.times)).collect();
        let is = |who: &str, what: &str, n| all.contains(&(who.to_string(), what.to_string(), n));
        assert!(all.len() == 4 && is("Ann", "changed", 3) && is("Ann", "changed", 1) && is("Bob", "changed", 1) && is("Ann", "drew", 1), "{all:?}");
    }

    #[test]
    fn small_things_are_kept_by_name() {
        let l = open();
        l.keep("style", "my-red", "{}").unwrap();
        l.keep("style", "my-red", "{\"a\":1}").unwrap();
        l.keep("setting", "plugins.writer", "\"claude\"").unwrap();
        assert_eq!(l.records("style").unwrap(), [("my-red".to_string(), "{\"a\":1}".to_string())]);
        assert!(l.keep("style", "x", "no json").is_err());
        l.forget("style", "my-red").unwrap();
        assert!(l.records("style").unwrap().is_empty() && l.records("setting").unwrap().len() == 1);
    }
}
