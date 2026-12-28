//! What everybody shares, in the same file: channels, topics, videos, subtitles, small things, deeds.
use crate::{Say, Sqlite, run};
use anyhow::{Context, Error, Result, anyhow, ensure};
use rusqlite::{OptionalExtension, Row};
use serde_json::json;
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
    WHERE state = 'open' AND script = '' AND (excluded.script <> '' OR (spirit = '' AND excluded.spirit <> ''))
    RETURNING id";

fn add_topic(t: &Topic) -> Say {
    Say::new(ADD_TOPIC, json!([t.kind, t.topic, t.hook, t.spirit, t.origin, t.country, word(t.state), t.video, t.script, t.invented as u8]))
}

fn put_channel(c: &Channel) -> Result<Say> {
    Ok(Say::new(
        "INSERT INTO channels (id, name, kind, settings) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, kind = excluded.kind, settings = excluded.settings, changed_at = unixepoch()",
        json!([c.id, c.name, c.kind, settings(c)?]),
    ))
}

/// What a rule of the tables means for a person. Every other mistake stays what it is.
fn because(e: Error, rule: &str, why: impl FnOnce() -> String) -> Error {
    if format!("{e:#}").contains(rule) { anyhow!(why()) } else { e }
}
fn same_way(e: Error) -> Error {
    because(e, "channels.kind", || "another channel tells its stories in this way already".into())
}

impl Library for Sqlite {
    fn channels(&self) -> Result<Vec<Channel>> {
        let db = self.shared();
        let mut q = db.prepare("SELECT id, settings FROM channels ORDER BY name, id")?;
        let rows: Vec<(String, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        rows.into_iter().map(|(id, text)| channel(id, &text)).collect()
    }

    fn save_channel(&self, c: &Channel) -> Result<()> {
        self.say(&[put_channel(c)?]).map(|_| ()).map_err(same_way)
    }

    fn swap_channels(&self, a: &Channel, b: &Channel) -> Result<()> {
        // no two may have the same way, not even for a moment
        let apart = Say::new("UPDATE channels SET kind = '~' || id WHERE id IN (?1, ?2)", json!([a.id, b.id]));
        self.say(&[apart, put_channel(a)?, put_channel(b)?]).map(|_| ()).map_err(same_way)
    }

    fn retire_channel(&self, p: &Past, topics: &[Topic]) -> Result<()> {
        let c = &p.channel;
        let past = Say::new(
            "INSERT INTO past_channels (id, name, kind, about, spirit, settings, videos, removed_on, why)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, coalesce(nullif(?8, ''), date('now')), ?9)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, kind = excluded.kind, about = excluded.about, spirit = excluded.spirit,
               settings = excluded.settings, videos = excluded.videos, removed_on = excluded.removed_on, why = excluded.why",
            json!([c.id, c.name, c.kind, c.about, c.tone, settings(c)?, p.videos, p.removed_on, p.why]),
        );
        let gone = Say::new("DELETE FROM channels WHERE id = ?1", json!([c.id]));
        self.say(&[past].into_iter().chain(topics.iter().map(add_topic)).chain([gone]).collect::<Vec<_>>()).map(|_| ())
    }

    fn past_channels(&self) -> Result<Vec<Past>> {
        let db = self.shared();
        let mut q = db.prepare("SELECT id, settings, videos, removed_on, why FROM past_channels ORDER BY removed_on DESC, name")?;
        let rows: Vec<(String, String, i64, String, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
        rows.into_iter().map(|(id, text, videos, removed_on, why)| Ok(Past { channel: channel(id, &text)?, videos: videos as usize, removed_on, why })).collect()
    }

    fn videos(&self, channel: &str) -> Result<Vec<Written>> {
        let db = self.shared();
        let mut q = db.prepare("SELECT * FROM videos WHERE channel = ?1 AND removed_at IS NULL ORDER BY changed_at DESC, id DESC")?;
        Ok(q.query_map([channel], written)?.collect::<rusqlite::Result<_>>()?)
    }

    fn video(&self, channel: &str, slug: &str) -> Result<Option<Written>> {
        Ok(self.shared().query_row("SELECT * FROM videos WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL", [channel, slug], written).optional()?)
    }

    fn save_video(&self, w: &Written, seen: Option<u64>) -> Result<Option<u64>> {
        let done = match seen {
            Some(v) => self.tell(
                "UPDATE videos SET title = ?3, script = ?4, version = version + 1, changed_at = coalesce(nullif(?5, 0), unixepoch())
                 WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL AND version = ?6 RETURNING version",
                json!([w.channel, w.slug, w.title, w.script, w.changed_at, v]),
            ),
            None => self.tell(
                "INSERT INTO videos (channel, slug, title, script, changed_at) VALUES (?1, ?2, ?3, ?4, coalesce(nullif(?5, 0), unixepoch()))
                 ON CONFLICT (channel, slug) WHERE removed_at IS NULL DO UPDATE SET title = excluded.title, script = excluded.script,
                   version = version + 1, changed_at = excluded.changed_at RETURNING version",
                json!([w.channel, w.slug, w.title, w.script, w.changed_at]),
            ),
        };
        let done = done.map_err(|e| because(e, "FOREIGN KEY", || format!("the channel '{}' does not exist", w.channel)))?;
        Ok(done.first().and_then(|r| r[0].as_u64()))
    }

    fn trash_video(&self, channel: &str, slug: &str, when: u64) -> Result<bool> {
        Ok(!self.tell("UPDATE videos SET removed_at = ?3 WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL RETURNING id", json!([channel, slug, when]))?.is_empty())
    }

    fn restore_video(&self, channel: &str, slug: &str, when: u64) -> Result<bool> {
        let done = self.tell("UPDATE videos SET removed_at = NULL WHERE channel = ?1 AND slug = ?2 AND removed_at = ?3 RETURNING id", json!([channel, slug, when]));
        Ok(!done.map_err(|e| because(e, "UNIQUE", || "there is a new video with the same name now".into()))?.is_empty())
    }

    fn move_video(&self, channel: &str, slug: &str, to: &str) -> Result<bool> {
        let done = self.tell("UPDATE videos SET channel = ?3 WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL RETURNING id", json!([channel, slug, to]));
        let done = done.map_err(|e| because(e, "UNIQUE", || format!("'{to}' has a video with this name already")));
        Ok(!done.map_err(|e| because(e, "FOREIGN KEY", || format!("the channel '{to}' does not exist")))?.is_empty())
    }

    fn tracks(&self, channel: &str, slug: &str) -> Result<Vec<(Track, u64)>> {
        let db = self.shared();
        let mut q = db.prepare("SELECT s.track, s.changed_at FROM subtitles s JOIN videos v ON v.id = s.video_id WHERE v.channel = ?1 AND v.slug = ?2 AND v.removed_at IS NULL ORDER BY s.language")?;
        let rows: Vec<(String, i64)> = q.query_map([channel, slug], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        rows.into_iter().map(|(t, at)| Ok((serde_json::from_str(&t)?, at as u64))).collect()
    }

    fn save_track(&self, channel: &str, slug: &str, t: &Track, at: u64) -> Result<()> {
        let new = self.tell(
            "INSERT INTO subtitles (video_id, language, track, changed_at) SELECT id, ?3, ?4, coalesce(nullif(?5, 0), unixepoch()) FROM videos WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL
             ON CONFLICT (video_id, language) DO UPDATE SET track = excluded.track, changed_at = excluded.changed_at WHERE track <> excluded.track
             RETURNING language",
            json!([channel, slug, t.language, serde_json::to_string(t)?, at]),
        )?;
        // the same again changes nothing, and is no mistake
        ensure!(!new.is_empty() || self.video(channel, slug)?.is_some(), "this video does not exist any more");
        Ok(())
    }

    fn remove_track(&self, channel: &str, slug: &str, language: &str) -> Result<()> {
        self.tell("DELETE FROM subtitles WHERE language = ?3 AND video_id = (SELECT id FROM videos WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL)", json!([channel, slug, language])).map(|_| ())
    }

    fn note(&self, channel: &str, slug: &str, name: &str) -> Result<Option<String>> {
        let db = self.shared();
        let q = "SELECT n.value FROM notes n JOIN videos v ON v.id = n.video_id WHERE v.channel = ?1 AND v.slug = ?2 AND v.removed_at IS NULL AND n.name = ?3";
        Ok(db.query_row(q, [channel, slug, name], |r| r.get(0)).optional()?)
    }

    fn keep_note(&self, channel: &str, slug: &str, name: &str, value: &str) -> Result<()> {
        // a video that somebody removed in the meantime needs no notes
        self.tell(
            "INSERT INTO notes (video_id, name, value) SELECT id, ?3, ?4 FROM videos WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL
             ON CONFLICT (video_id, name) DO UPDATE SET value = excluded.value, changed_at = unixepoch()",
            json!([channel, slug, name, value]),
        )
        .map(|_| ())
    }

    fn topics(&self, kind: &str) -> Result<Vec<Topic>> {
        let db = self.shared();
        // a list does not need the scripts, only whether there is one
        let mut q = db.prepare(
            "SELECT id, kind, topic, hook, spirit, origin, country, invented, state, video, CASE WHEN script = '' THEN '' ELSE 'kept' END AS script
             FROM topics WHERE ?1 = '' OR kind = ?1 ORDER BY id DESC",
        )?;
        Ok(q.query_map([kind], topic)?.collect::<rusqlite::Result<_>>()?)
    }

    fn topic(&self, id: u64) -> Result<Option<Topic>> {
        Ok(self.shared().query_row("SELECT * FROM topics WHERE id = ?1", [id as i64], topic).optional()?)
    }

    fn add_topics(&self, all: &[Topic]) -> Result<usize> {
        // the first one of the list stays the first one on the page
        let new = self.say(&all.iter().rev().map(add_topic).collect::<Vec<_>>())?;
        Ok(new.iter().filter(|r| !r.is_empty()).count())
    }

    fn topic_is(&self, id: u64, state: State, video: &str) -> Result<()> {
        self.tell("UPDATE topics SET state = ?2, video = ?3, changed_at = unixepoch() WHERE id = ?1", json!([id, word(state), video])).map(|_| ())
    }

    fn records(&self, what: &str) -> Result<Vec<(String, String)>> {
        let db = self.shared();
        let mut q = db.prepare("SELECT id, value FROM records WHERE what = ?1 ORDER BY changed_at DESC, id")?;
        Ok(q.query_map([what], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    fn keep(&self, what: &str, id: &str, value: &str) -> Result<()> {
        self.tell(
            "INSERT INTO records (what, id, value) VALUES (?1, ?2, ?3) ON CONFLICT (what, id) DO UPDATE SET value = excluded.value, changed_at = unixepoch()",
            json!([what, id, value]),
        )
        .map(|_| ())
    }

    fn forget(&self, what: &str, id: &str) -> Result<()> {
        self.tell("DELETE FROM records WHERE what = ?1 AND id = ?2", json!([what, id])).map(|_| ())
    }

    fn choices(&self) -> Result<Vec<(String, String)>> {
        let db = self.db();
        let mut q = db.prepare("SELECT name, value FROM choices ORDER BY name")?;
        Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    fn choose(&self, name: &str, value: &str) -> Result<()> {
        let new = Say::new("INSERT INTO choices (name, value) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET value = excluded.value, changed_at = unixepoch()", json!([name, value]));
        run(&mut self.db(), &[new]).map(|_| ())
    }

    fn remember(&self, d: &Deed) -> Result<()> {
        let new = Say::new(
            "INSERT INTO deeds (who, what, channel, thing, times) SELECT ?1, ?2, ?3, ?4, 0 WHERE NOT EXISTS
             (SELECT 1 FROM deeds WHERE id = (SELECT max(id) FROM deeds WHERE who = ?1) AND what = ?2 AND channel = ?3 AND thing = ?4 AND at > unixepoch() - 1800)",
            json!([d.who, d.what, d.channel, d.thing]),
        );
        let once_more = Say::new("UPDATE deeds SET times = times + 1, at = unixepoch() WHERE id = (SELECT max(id) FROM deeds WHERE who = ?1)", json!([d.who]));
        self.say(&[new, once_more]).map(|_| ())
    }

    fn deeds(&self, n: u32) -> Result<Vec<Deed>> {
        let db = self.shared();
        let mut q = db.prepare("SELECT at, who, what, channel, thing, times FROM deeds ORDER BY at DESC, id DESC LIMIT ?1")?;
        let deed = |r: &Row| Ok(Deed { at: r.get::<_, i64>(0)? as u64, who: r.get(1)?, what: r.get(2)?, channel: r.get(3)?, thing: r.get(4)?, times: r.get(5)? });
        Ok(q.query_map([n], deed)?.collect::<rusqlite::Result<_>>()?)
    }
}
