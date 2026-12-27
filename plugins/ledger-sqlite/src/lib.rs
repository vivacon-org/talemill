//! The database of the studio in one file. SQLite is a part of the program: no server, no address,
//! no password. library.rs has what people make, this file the jobs and the posts.
//!
//! Every method is one or two statements without a dialogue between them, because Cloudflare D1
//! takes statements only in one packet. A plug-in for D1 can take over the SQL as it is.
mod library;

use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use studio_domain::ledger::{Job, Kept, Mark, Numbers, Post, STOPPED, Snapshot, Step, remote};
use studio_domain::ports::Ledger;

/// The tables, step by step. A file that was used once is never changed; a new one is added.
const MIGRATIONS: [(&str, &str); 3] = [
    ("0001_start.sql", include_str!("../../../migrations/0001_start.sql")),
    ("0002_library.sql", include_str!("../../../migrations/0002_library.sql")),
    ("0003_invented.sql", include_str!("../../../migrations/0003_invented.sql")),
];

/// Which of them were done. The table is the one of Cloudflare's own tools, so they go on from here.
const DONE: &str = "CREATE TABLE IF NOT EXISTS d1_migrations (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT UNIQUE, applied_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP NOT NULL)";

/// So many jobs that are over are still shown.
const SHOWN: u32 = 40;

/// So many copies of the last days are kept.
const COPIES: usize = 14;

pub struct Sqlite {
    db: Mutex<Connection>,
}

impl Sqlite {
    pub fn open(file: &Path) -> Result<Self> {
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d)?;
        }
        let ready = || -> Result<Connection> {
            let mut db = Connection::open(file)?;
            // somebody may look into the file with another program at the same time
            db.busy_timeout(Duration::from_secs(5))?;
            db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
            db.execute_batch("PRAGMA foreign_keys = ON")?;
            migrate(&mut db, file)?;
            Ok(db)
        };
        Ok(Self { db: Mutex::new(ready().with_context(|| file.display().to_string())?) })
    }

    /// A copy of today in this folder, unless there is one. It is the only thing that brings back
    /// what somebody deleted by mistake, because there are no files beside the database.
    pub fn copy_of_today(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        let db = self.db();
        let day: String = db.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
        let (copy, part) = (dir.join(format!("studio-{day}.db")), dir.join("part.db"));
        if copy.exists() {
            return Ok(());
        }
        let _ = std::fs::remove_file(&part);
        db.execute("VACUUM INTO ?1", [part.to_str().context("the name of the folder")?])?;
        std::fs::rename(&part, &copy)?;
        let mut all: Vec<_> = std::fs::read_dir(dir)?.flatten().map(|f| f.path()).filter(|f| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("studio-") && n.ends_with(".db"))).collect();
        all.sort();
        for old in all.iter().rev().skip(COPIES) {
            std::fs::remove_file(old)?;
        }
        Ok(())
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn migrate(db: &mut Connection, file: &Path) -> Result<()> {
    db.execute_batch(DONE)?;
    let done: Vec<String> = db.prepare("SELECT name FROM d1_migrations ORDER BY id")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    if let Some(new) = done.iter().find(|d| !MIGRATIONS.iter().any(|m| m.0 == *d)) {
        bail!("a newer version of the studio made this file ({new}); use that version");
    }
    for (name, sql) in MIGRATIONS.iter().filter(|m| !done.iter().any(|d| d == m.0)) {
        // what people typed in cannot be made again
        if !done.is_empty() {
            let copy = file.with_extension(format!("before-{}.db", &name[..4]));
            if !copy.exists() {
                db.execute("VACUUM INTO ?1", [copy.to_str().context("the name of the folder")?])?;
            }
        }
        let t = db.transaction()?;
        t.execute_batch(sql).with_context(|| name.to_string())?;
        t.execute("INSERT INTO d1_migrations (name) VALUES (?1)", [name])?;
        t.commit()?;
    }
    Ok(())
}

const MARKS: [(Mark, &str); 4] = [(Mark::Waiting, "waiting"), (Mark::Doing, "doing"), (Mark::Done, "done"), (Mark::Failed, "failed")];

fn steps_out(steps: &[Step]) -> String {
    let word = |m: Mark| MARKS.iter().find(|x| x.0 == m).map_or("waiting", |x| x.1);
    Value::from_iter(steps.iter().map(|s| json!({ "name": s.name, "mark": word(s.mark), "note": s.note, "seconds": s.seconds }))).to_string()
}

fn steps_in(text: &str) -> Vec<Step> {
    let all: Vec<Value> = serde_json::from_str(text).unwrap_or_default();
    let word = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    all.iter().map(|v| Step { name: word(v, "name"), mark: MARKS.iter().find(|m| v["mark"] == m.1).map_or(Mark::Waiting, |m| m.0), note: word(v, "note"), seconds: v["seconds"].as_f64().unwrap_or(0.0) as f32 }).collect()
}

fn kept(r: &Row) -> rusqlite::Result<Kept> {
    let state: String = r.get("state")?;
    let error: String = r.get("error")?;
    let job = Job {
        id: r.get::<_, i64>("id")? as u64,
        channel: r.get("channel")?,
        slug: r.get("slug")?,
        title: r.get("title")?,
        steps: steps_in(&r.get::<_, String>("steps")?),
        over: !matches!(state.as_str(), "waiting" | "doing"),
        error: if state == "stopped" { STOPPED.into() } else { error },
        seconds: r.get("seconds")?,
        ..Default::default()
    };
    Ok(Kept { job, work: r.get::<_, Option<String>>("work")?.unwrap_or_default(), doing: state == "doing", tries: r.get("tries")? })
}

fn post(r: &Row) -> rusqlite::Result<Post> {
    let day: Option<String> = r.get("day")?;
    let numbers = |day| -> rusqlite::Result<Numbers> {
        Ok(Numbers { day, views: r.get("views")?, likes: r.get("likes")?, comments: r.get("comments")?, shares: r.get("shares")?, followers: r.get("followers")?, minutes: r.get("minutes")?, kept: r.get("kept")?, cents: r.get("cents")? })
    };
    Ok(Post {
        id: r.get::<_, i64>("id")? as u64,
        channel: r.get("channel")?,
        slug: r.get("slug")?,
        platform: r.get("platform")?,
        aspect: r.get("aspect")?,
        language: r.get("language")?,
        link: r.get("link")?,
        posted_on: r.get("posted_on")?,
        was: Snapshot {
            title: r.get("title")?,
            kind: r.get("kind")?,
            style: r.get("style")?,
            voice: r.get("voice")?,
            music: r.get("music")?,
            seconds: r.get("length")?,
            score: r.get("score")?,
            made_from: r.get("made_from")?,
            told: serde_json::from_str(&r.get::<_, String>("told")?).unwrap_or_default(),
        },
        numbers: day.map(numbers).transpose()?,
    })
}

impl Ledger for Sqlite {
    fn jobs(&self) -> Result<Vec<Kept>> {
        let db = self.db();
        let mut q = db.prepare(
            "SELECT j.*, (SELECT json_group_array(json_object('name', name, 'mark', mark, 'note', note, 'seconds', seconds) ORDER BY place) FROM job_steps WHERE job_id = j.id) AS steps
             FROM jobs j
             WHERE hidden = 0 AND (state IN ('waiting', 'doing') OR id IN (SELECT id FROM jobs WHERE hidden = 0 AND ended_at IS NOT NULL ORDER BY id DESC LIMIT ?1))
             ORDER BY id",
        )?;
        Ok(q.query_map([SHOWN], kept)?.collect::<rusqlite::Result<_>>()?)
    }

    fn last_job(&self) -> Result<u64> {
        Ok(self.db().query_row("SELECT coalesce(max(id), 0) FROM jobs", [], |r| r.get::<_, i64>(0))? as u64)
    }

    fn keep_job(&self, k: &Kept) -> Result<()> {
        let (j, state) = (&k.job, k.state());
        let mut db = self.db();
        let t = db.transaction()?;
        t.execute(
            "INSERT INTO jobs (id, channel, slug, title, state, work, tries, error, seconds, ended_at)
             VALUES (?1, ?2, ?3, ?4, ?5, nullif(?6, ''), ?7, ?8, ?9, CASE WHEN ?10 THEN unixepoch() END)
             ON CONFLICT (id) DO UPDATE SET title = excluded.title, state = excluded.state, work = excluded.work, tries = excluded.tries,
               error = excluded.error, seconds = excluded.seconds, ended_at = CASE WHEN ?10 THEN coalesce(ended_at, excluded.ended_at) END",
            params![j.id as i64, j.channel, j.slug, j.title, state, k.work, k.tries, if state == "failed" { &j.error } else { "" }, j.seconds, j.over],
        )?;
        t.execute("DELETE FROM job_steps WHERE job_id = ?1", [j.id as i64])?;
        t.execute(
            "INSERT INTO job_steps (job_id, place, name, mark, note, seconds)
             SELECT ?1, key, value ->> 'name', value ->> 'mark', value ->> 'note', value ->> 'seconds' FROM json_each(?2)",
            params![j.id as i64, steps_out(&j.steps)],
        )?;
        Ok(t.commit()?)
    }

    fn hide_job(&self, id: u64) -> Result<()> {
        self.db().execute("UPDATE jobs SET hidden = 1 WHERE id = ?1", [id as i64])?;
        Ok(())
    }

    fn posts(&self, channel: &str, slug: &str) -> Result<Vec<Post>> {
        let db = self.db();
        let mut q = db.prepare("SELECT *, seconds AS length FROM results WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL ORDER BY posted_on, id")?;
        Ok(q.query_map([channel, slug], post)?.collect::<rusqlite::Result<_>>()?)
    }

    fn posted(&self, channel: &str) -> Result<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare("SELECT DISTINCT slug FROM posts WHERE channel = ?1 AND removed_at IS NULL")?;
        Ok(q.query_map([channel], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    fn add_post(&self, p: &Post) -> Result<u64> {
        let w = &p.was;
        let id = self.db().query_row(
            "INSERT INTO posts (channel, slug, platform, aspect, language, link, remote, posted_on, title, kind, style, voice, music, seconds, score, made_from, told)
             VALUES (?1, ?2, ?3, ?4, coalesce(nullif(?5, ''), 'en'), ?6, ?7, coalesce(nullif(?8, ''), date('now')), ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
             ON CONFLICT (platform, remote) DO NOTHING RETURNING id",
            params![p.channel, p.slug, p.platform, p.aspect, p.language, p.link, remote(&p.platform, &p.link), p.posted_on, w.title, w.kind, w.style, w.voice, w.music, w.seconds, w.score, w.made_from, serde_json::to_string(&w.told)?],
            |r| r.get::<_, i64>(0),
        );
        Ok(id.optional()?.context("this address is saved already")? as u64)
    }

    fn remove_post(&self, id: u64) -> Result<()> {
        self.db().execute("DELETE FROM posts WHERE id = ?1", [id as i64])?;
        Ok(())
    }

    fn count(&self, post: u64, n: &Numbers) -> Result<()> {
        let rows = self.db().execute(
            "INSERT INTO numbers (post_id, day, views, likes, comments, shares, followers, minutes, kept, cents)
             SELECT id, coalesce(nullif(?2, ''), date('now')), ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10 FROM posts WHERE id = ?1
             ON CONFLICT (post_id, day) DO UPDATE SET views = coalesce(excluded.views, views), likes = coalesce(excluded.likes, likes),
               comments = coalesce(excluded.comments, comments), shares = coalesce(excluded.shares, shares), followers = coalesce(excluded.followers, followers),
               minutes = coalesce(excluded.minutes, minutes), kept = coalesce(excluded.kept, kept), cents = coalesce(excluded.cents, cents)",
            params![post as i64, n.day, n.views, n.likes, n.comments, n.shares, n.followers, n.minutes, n.kept, n.cents],
        )?;
        ensure!(rows == 1, "this post does not exist any more");
        Ok(())
    }

    fn video_removed(&self, channel: &str, slug: &str) -> Result<()> {
        self.db().execute("UPDATE posts SET removed_at = unixepoch() WHERE channel = ?1 AND slug = ?2 AND removed_at IS NULL", [channel, slug])?;
        Ok(())
    }

    fn video_back(&self, channel: &str, slug: &str, when: u64) -> Result<()> {
        // moving the films may take a moment; posts of an older video with this name stay away
        self.db().execute("UPDATE posts SET removed_at = NULL WHERE channel = ?1 AND slug = ?2 AND removed_at BETWEEN ?3 AND ?3 + 60", params![channel, slug, when as i64])?;
        Ok(())
    }

    fn channel_deleted(&self, channel: &str) -> Result<()> {
        // numbers and steps go with their rows
        let db = self.db();
        db.execute("DELETE FROM posts WHERE channel = ?1", [channel])?;
        db.execute("DELETE FROM jobs WHERE channel = ?1", [channel])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Room(PathBuf);
    impl Room {
        fn new(name: &str) -> Self {
            let d = std::env::temp_dir().join(format!("studio-ledger-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            Self(d)
        }
        fn open(&self) -> Sqlite {
            Sqlite::open(&self.0.join("data/studio.db")).unwrap()
        }
    }
    impl Drop for Room {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn job(id: u64, over: bool, error: &str) -> Kept {
        let step = |name: &str, mark, seconds| Step { name: name.into(), mark, note: "it's \"fine\"".into(), seconds };
        let steps = vec![step("Voice", Mark::Done, 1.5), step("Film", if over { Mark::Done } else { Mark::Doing }, 0.0)];
        Kept { job: Job { id, channel: "c".into(), slug: "v".into(), title: "T".into(), steps, over, error: error.into(), seconds: 2.5, ..Default::default() }, work: "{\"a\":1}".into(), doing: !over, tries: 1 }
    }

    fn at(link: &str) -> Post {
        let was = Snapshot { title: "T".into(), style: "comic".into(), seconds: Some(80.5), score: Some(97.0), told: [("opening".to_string(), "question".to_string())].into(), ..Default::default() };
        Post { channel: "c".into(), slug: "v".into(), platform: "youtube".into(), aspect: "tall".into(), language: "en".into(), link: link.into(), posted_on: "2026-12-20".into(), was, ..Default::default() }
    }

    #[test]
    fn the_folder_and_the_program_know_the_same_tables() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migrations");
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|n| n.ends_with(".sql")).collect();
        names.sort();
        assert_eq!(names, MIGRATIONS.map(|m| m.0));
        // what Cloudflare D1 refuses
        for (name, sql) in MIGRATIONS {
            let code: String = sql.lines().map(|l| l.split("--").next().unwrap_or("")).collect::<Vec<_>>().join("\n").to_uppercase();
            for no in ["BEGIN", "COMMIT", "PRAGMA", "ATTACH", "VACUUM"] {
                assert!(!code.contains(no), "{name}: {no}");
            }
        }
    }

    #[test]
    fn jobs_are_there_again_after_the_studio_was_closed() {
        let r = Room::new("jobs");
        let kept = [job(1, true, ""), job(2, true, "no sound"), job(3, true, STOPPED), job(4, false, "")];
        {
            let l = r.open();
            assert_eq!((l.last_job().unwrap(), l.jobs().unwrap().len()), (0, 0));
            for k in &kept {
                l.keep_job(k).unwrap();
            }
        }
        let l = r.open();
        assert_eq!(l.jobs().unwrap(), kept);
        // the same job again is not a second one; a step that came in between keeps its place
        let mut k = kept[3].clone();
        k.job.steps.insert(1, Step { name: "Words".into(), ..Default::default() });
        (k.doing, k.work) = (false, String::new());
        l.keep_job(&k).unwrap();
        assert_eq!(l.jobs().unwrap()[3], k);
        l.hide_job(2).unwrap();
        assert_eq!(l.jobs().unwrap().iter().map(|k| k.job.id).collect::<Vec<_>>(), [1, 3, 4]);
        assert_eq!(l.last_job().unwrap(), 4, "a number is never given twice");
        // old ones are not shown, but one that waits always is
        for id in 5..60 {
            l.keep_job(&job(id, true, "")).unwrap();
        }
        let ids: Vec<u64> = l.jobs().unwrap().iter().map(|k| k.job.id).collect();
        assert_eq!((ids.len(), ids[0], ids[1]), (41, 4, 20));
        let n: i64 = l.db().query_row("SELECT count(*) FROM jobs", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 59, "nothing is lost for the statistics");
    }

    #[test]
    fn a_post_has_its_newest_numbers() {
        let r = Room::new("posts");
        let l = r.open();
        let id = l.add_post(&at("https://youtu.be/abc")).unwrap();
        assert_eq!(l.posts("c", "v").unwrap(), [Post { id, ..at("https://youtu.be/abc") }]);
        // the same video by its other address
        assert!(l.add_post(&at("https://www.youtube.com/watch?v=abc")).unwrap_err().to_string().contains("saved already"));
        // without an address there may be several
        let more = l.add_post(&at("")).unwrap();
        l.add_post(&at("")).unwrap();
        l.remove_post(more).unwrap();
        assert_eq!(l.posts("c", "v").unwrap().len(), 2);

        let day = |day: &str, views, likes| Numbers { day: day.into(), views, likes, ..Default::default() };
        l.count(id, &day("2026-12-27", Some(500), Some(9))).unwrap();
        l.count(id, &day("2026-12-22", Some(100), None)).unwrap();
        assert_eq!(l.posts("c", "v").unwrap()[0].numbers, Some(day("2026-12-27", Some(500), Some(9))), "a day that comes later does not hide a newer one");
        l.count(id, &day("2026-12-27", Some(650), None)).unwrap();
        assert_eq!(l.posts("c", "v").unwrap()[0].numbers, Some(day("2026-12-27", Some(650), Some(9))), "what is not known stays");
        let days: i64 = l.db().query_row("SELECT days FROM results WHERE id = ?1", [id as i64], |r| r.get(0)).unwrap();
        assert_eq!(days, 7);
        assert!(l.count(99, &day("", Some(1), None)).is_err());
        assert!(l.count(id, &day("yesterday", Some(1), None)).is_err() && l.count(id, &day("2026-02-30", Some(1), None)).is_err());
        assert!(l.count(id, &day("", Some(-1), None)).is_err());
    }

    #[test]
    fn a_new_video_does_not_get_the_posts_of_an_old_one() {
        let r = Room::new("gone");
        let l = r.open();
        l.add_post(&at("https://youtu.be/abc")).unwrap();
        assert_eq!(l.posted("c").unwrap(), ["v"]);
        l.video_removed("c", "v").unwrap();
        assert!(l.posted("c").unwrap().is_empty() && l.posts("c", "v").unwrap().is_empty());
        let n: i64 = l.db().query_row("SELECT count(*) FROM results", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1, "its numbers still count");
    }

    #[test]
    fn a_video_from_the_trash_gets_its_posts_back() {
        let r = Room::new("back");
        let l = r.open();
        l.add_post(&at("https://youtu.be/abc")).unwrap();
        l.video_removed("c", "v").unwrap();
        let when: i64 = l.db().query_row("SELECT removed_at FROM posts", [], |r| r.get(0)).unwrap();
        l.video_back("c", "v", when as u64 - 500).unwrap();
        assert!(l.posted("c").unwrap().is_empty(), "that was another video with this name");
        l.video_back("c", "v", when as u64 - 1).unwrap();
        assert_eq!(l.posted("c").unwrap(), ["v"]);
    }

    #[test]
    fn a_deleted_channel_takes_its_posts_and_jobs_along() {
        let r = Room::new("deleted");
        let l = r.open();
        let mine = l.add_post(&at("https://youtu.be/abc")).unwrap();
        l.count(mine, &Numbers { views: Some(5), ..Default::default() }).unwrap();
        l.add_post(&Post { channel: "other".into(), ..at("https://youtu.be/def") }).unwrap();
        for (id, channel) in [(1, "c"), (2, "other")] {
            l.keep_job(&Kept { job: Job { id, channel: channel.into(), over: true, steps: vec![Step { name: "Draw".into(), ..Default::default() }], ..Default::default() }, ..Default::default() }).unwrap();
        }
        l.channel_deleted("c").unwrap();
        let rows = |table: &str| l.db().query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!([rows("posts"), rows("numbers"), rows("jobs"), rows("job_steps")], [1, 0, 1, 1]);
        assert_eq!(l.posted("other").unwrap(), ["v"]);
    }

    #[test]
    fn there_is_a_copy_of_every_day_but_not_for_ever() {
        let r = Room::new("copies");
        let (l, dir) = (r.open(), r.0.join("copies"));
        std::fs::create_dir_all(&dir).unwrap();
        for n in 1..=20 {
            std::fs::write(dir.join(format!("studio-2020-01-{n:02}.db")), "old").unwrap();
        }
        std::fs::write(dir.join("mine.db"), "not ours").unwrap();
        l.add_post(&at("")).unwrap();
        l.copy_of_today(&dir).unwrap();
        l.copy_of_today(&dir).unwrap();
        let mut all: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        all.sort();
        assert_eq!((all.len(), all[0].as_str(), all[1].as_str()), (COPIES + 1, "mine.db", "studio-2020-01-08.db"));
        assert_eq!(Sqlite::open(&dir.join(&all[COPIES])).unwrap().posted("c").unwrap(), ["v"]);
    }

    #[test]
    fn a_file_of_a_newer_studio_is_left_alone() {
        let r = Room::new("newer");
        r.open().db().execute("INSERT INTO d1_migrations (name) VALUES ('0099_later.sql')", []).unwrap();
        let e = Sqlite::open(&r.0.join("data/studio.db")).err().unwrap();
        assert!(format!("{e:#}").contains("newer version"), "{e:#}");
    }
}
