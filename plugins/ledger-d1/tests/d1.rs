//! D1 keeps the same promises as the file, and the copies of several computers stay the same.
#[macro_use]
#[path = "../../ledger-sqlite/tests/promises/mod.rs"]
mod promises;
mod cloudflare;

use cloudflare::{Cloudflare, KEY};
use ledger_d1::{D1, Place};
use ledger_sqlite::Sqlite;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::SeqCst;
use studio_domain::channel::Channel;
use studio_domain::ledger::{Job, Kept, Numbers, Post};
use studio_domain::library::{Deed, Topic, Written};
use studio_domain::ports::{Ledger, Library};

promises! {
    every_way_of_telling_has_one_channel
    two_people_do_not_write_over_each_other
    what_belongs_to_a_video_goes_and_comes_with_it
    a_channel_that_goes_leaves_its_topics
    a_topic_is_known_once_and_keeps_its_state
    the_same_deed_is_counted
    small_things_are_kept_by_name
    the_choice_of_plug_ins_wins_by_name
    a_post_has_its_newest_numbers
    a_new_video_does_not_get_the_posts_of_an_old_one
    a_video_from_the_trash_gets_its_posts_back
    a_deleted_channel_takes_its_posts_and_jobs_along
}

fn open() -> Sqlite {
    computer(&Cloudflare::new(), Path::new(":memory:"), 0)
}

/// A computer of the team that looks for news every so many seconds.
fn computer(c: &Cloudflare, file: &Path, every: u64) -> Sqlite {
    with_key(c, file, every, KEY).unwrap()
}
fn with_key(c: &Cloudflare, file: &Path, every: u64, key: &str) -> anyhow::Result<Sqlite> {
    let place = Place { account: "a".into(), database: "d".into(), key: key.into(), every };
    Sqlite::copy_of(Box::new(D1::at(c.url.clone(), place)?), file)
}

fn empty(p: &Place) {
    let url = format!("https://api.cloudflare.com/client/v4/accounts/{}/d1/database/{}/raw", p.account, p.database);
    let sql = ["channels", "topics", "past_channels", "records", "deeds", "posts"].map(|t| format!("DELETE FROM {t}")).join("; ");
    studio_net::post(url).header("Authorization", format!("Bearer {}", p.key)).send_json(serde_json::json!({ "sql": sql })).unwrap();
}

/// The same at the real Cloudflare, in a database that has nothing in it and is thrown away:
/// STUDIO_D1_TEST=account/database STUDIO_D1_KEY=... cargo test --release -p ledger-d1 -- --ignored --nocapture
#[test]
#[ignore = "needs a database at Cloudflare"]
fn the_real_cloudflare_keeps_them_too() {
    let place = std::env::var("STUDIO_D1_TEST").unwrap();
    let (account, database) = place.split_once('/').unwrap();
    let place = Place { account: account.into(), database: database.into(), key: std::env::var("STUDIO_D1_KEY").unwrap(), every: 0 };
    let open = || ledger_d1::open(place.clone(), Path::new(":memory:")).unwrap();
    let first = open();
    assert_eq!(first.ask("SELECT count(*) FROM videos").unwrap()[0][0], 0, "this database is in use");
    macro_rules! each {
        ($($name:ident)*) => { $({
            let start = std::time::Instant::now();
            promises::$name(&open());
            println!("{:5.1} s  {}", start.elapsed().as_secs_f32(), stringify!($name));
            empty(&place);
        })* };
    }
    each! {
        every_way_of_telling_has_one_channel
        two_people_do_not_write_over_each_other
        what_belongs_to_a_video_goes_and_comes_with_it
        a_channel_that_goes_leaves_its_topics
        a_topic_is_known_once_and_keeps_its_state
        the_same_deed_is_counted
        small_things_are_kept_by_name
        the_choice_of_plug_ins_wins_by_name
        a_post_has_its_newest_numbers
        a_new_video_does_not_get_the_posts_of_an_old_one
        a_video_from_the_trash_gets_its_posts_back
        a_deleted_channel_takes_its_posts_and_jobs_along
    }
    let (ann, bob) = (open(), open());
    fill(&ann);
    assert_eq!(all(&ann), all(&bob));
    let start = std::time::Instant::now();
    ann.save_video(&video("v1", "again"), None).unwrap();
    let saved = start.elapsed();
    assert_eq!(bob.video("c", "v1").unwrap().unwrap().script, "again");
    println!("saving {saved:.2?}, reading what is new {:.2?}", start.elapsed() - saved);
    // the packet is much larger than any other
    let r = Room::new("real");
    let file = Sqlite::open(&r.file()).unwrap();
    empty(&place);
    fill(&file);
    file.save_video(&video("long", &"a word ".repeat(200_000)), None).unwrap();
    let was = all(&file);
    drop(file);
    let start = std::time::Instant::now();
    assert_eq!(all(&ledger_d1::open(place.clone(), &r.file()).unwrap()), was);
    println!("moving in {:.2?}", start.elapsed());
    assert_eq!(all(&open()), was);
    empty(&place);
}

struct Room(PathBuf);
impl Room {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("studio-d1-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn file(&self) -> PathBuf {
        self.0.join("studio.db")
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn channel(id: &str, kind: &str) -> Channel {
    Channel { id: id.into(), name: id.into(), kind: kind.into(), ..Default::default() }
}
fn video(slug: &str, script: &str) -> Written {
    Written { channel: "c".into(), slug: slug.into(), title: "It's \"fine\"".into(), script: script.into(), ..Default::default() }
}

/// Everything that the team shares, as one text.
fn all(l: &Sqlite) -> String {
    ["channels", "videos", "subtitles", "notes", "topics", "past_channels", "records", "deeds", "posts", "numbers"].map(|t| format!("{t}: {:?}", l.ask(&format!("SELECT * FROM {t} ORDER BY 1, 2")).unwrap())).join("\n")
}

/// Something in every table.
fn fill(l: &Sqlite) {
    l.save_channel(&channel("c", "story")).unwrap();
    l.save_channel(&channel("d", "quiz")).unwrap();
    for n in 0..5 {
        l.save_video(&video(&format!("v{n}"), "Line one\nT\u{1ea1}m bi\u{1ec7}t \u{1f44b}"), None).unwrap();
        l.keep_note("c", &format!("v{n}"), "made", "{\"score\": 97.5}").unwrap();
    }
    l.save_track("c", "v1", &studio_domain::subtitle::Track { language: "vi".into(), ..Default::default() }, 0).unwrap();
    l.add_topics(&[Topic { kind: "story".into(), topic: "Emu War".into(), ..Default::default() }]).unwrap();
    l.keep("style", "my-red", "{}").unwrap();
    l.remember(&Deed { who: "Ann".into(), what: "changed".into(), ..Default::default() }).unwrap();
    let id = l.add_post(&Post { channel: "c".into(), slug: "v1".into(), platform: "youtube".into(), aspect: "tall".into(), posted_on: "2026-12-20".into(), ..Default::default() }).unwrap();
    l.count(id, &Numbers { day: "2026-12-21".into(), views: Some(5), kept: Some(61.5), ..Default::default() }).unwrap();
}

#[test]
fn what_one_computer_writes_the_other_one_reads() {
    let c = Cloudflare::new();
    let (ann, bob) = (computer(&c, Path::new(":memory:"), 0), computer(&c, Path::new(":memory:"), 0));
    fill(&ann);
    assert_eq!(all(&ann), all(&bob));
    assert!(all(&bob).contains("97.5") && all(&bob).contains("Emu War"));
    // both changed the same video: the second one is told, and nothing is lost
    assert_eq!(bob.save_video(&video("v1", "of Bob"), Some(1)).unwrap(), Some(2));
    assert_eq!(ann.save_video(&video("v1", "of Ann"), Some(1)).unwrap(), None);
    assert_eq!(ann.video("c", "v1").unwrap().unwrap().script, "of Bob");
    // a row that changes keeps what hangs on it, a channel that goes takes everything along
    assert!(bob.note("c", "v1", "made").unwrap().is_some() && ann.tracks("c", "v1").unwrap().len() == 1);
    ann.swap_channels(&channel("c", "quiz"), &channel("d", "story")).unwrap();
    assert_eq!(all(&ann), all(&bob));
    ann.retire_channel(&studio_domain::library::Past { channel: channel("c", "quiz"), ..Default::default() }, &[]).unwrap();
    assert!(bob.videos("c").unwrap().is_empty() && bob.ask("SELECT * FROM notes").unwrap().is_empty());
    assert_eq!(all(&ann), all(&bob));
    // one who comes later gets everything
    assert_eq!(all(&computer(&c, Path::new(":memory:"), 0)), all(&ann));
}

#[test]
fn another_computer_chooses_its_own_plug_ins() {
    let (c, r) = (Cloudflare::new(), Room::new("choices"));
    let here = Sqlite::open(&r.file()).unwrap();
    fill(&here);
    here.choose("plugins.writer", "\"claude\"").unwrap();
    drop(here);
    let place = Place { database: "d".into(), ..Default::default() };
    assert!(!ledger_d1::is_copy(&place, &r.file()) && !ledger_d1::is_copy(&place, &r.0.join("none.db")));
    let (ann, bob) = (computer(&c, &r.file(), 0), computer(&c, Path::new(":memory:"), 0));
    bob.choose("plugins.writer", "\"gemini\"").unwrap();
    assert_eq!((ann.choices().unwrap()[0].1.as_str(), bob.choices().unwrap()[0].1.as_str()), ("\"claude\"", "\"gemini\""));
    assert_eq!(c.db.lock().unwrap().query_row("SELECT count(*) FROM choices", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    assert!(ledger_d1::is_copy(&place, &r.file()));
}

#[test]
fn it_says_how_much_is_there() {
    let c = Cloudflare::new();
    let d = || D1::at(c.url.clone(), Place { key: KEY.into(), ..Default::default() }).unwrap();
    assert_eq!(d().holds().unwrap(), (0, 0), "without tables there is nothing");
    fill(&computer(&c, Path::new(":memory:"), 0));
    assert_eq!(d().holds().unwrap(), (2, 5));
    c.gone.store(true, SeqCst);
    assert!(d().holds().is_err(), "no answer does not mean that it is empty");
}

#[test]
fn a_page_does_not_ask_cloudflare_for_every_word() {
    let c = Cloudflare::new();
    let l = computer(&c, Path::new(":memory:"), 60);
    fill(&l);
    let before = c.packets.load(SeqCst);
    for _ in 0..50 {
        l.channels().unwrap();
        l.videos("c").unwrap();
    }
    assert_eq!(c.packets.load(SeqCst), before);
    // a change and its news are one packet
    l.save_video(&video("v1", "new"), None).unwrap();
    assert_eq!((c.packets.load(SeqCst), l.video("c", "v1").unwrap().unwrap().script.as_str()), (before + 1, "new"));
}

#[test]
fn looking_for_news_reads_no_whole_table() {
    // Cloudflare counts every row that a question touches
    let c = Cloudflare::new();
    fill(&computer(&c, Path::new(":memory:"), 0));
    let db = c.db.lock().unwrap();
    for (tab, keys) in [("videos", "id"), ("notes", "video_id, name"), ("records", "what, id"), ("deeds", "id"), ("numbers", "post_id, day")] {
        let parts = if keys.contains(',') { "key ->> 0, key ->> 1" } else { "key ->> 0" };
        let sql = format!("EXPLAIN QUERY PLAN SELECT * FROM {tab} WHERE ({keys}) IN (SELECT {parts} FROM changes WHERE n > 1 AND tab = '{tab}')");
        let plan: Vec<String> = db.prepare(&sql).unwrap().query_map([], |r| r.get(3)).unwrap().map(Result::unwrap).collect();
        assert!(!plan.iter().any(|p| p.starts_with("SCAN")), "{tab}: {plan:?}");
    }
}

#[test]
fn the_file_moves_in_once_and_nothing_is_lost() {
    let (c, r) = (Cloudflare::new(), Room::new("moves"));
    let old = Sqlite::open(&r.file()).unwrap();
    fill(&old);
    // more than Cloudflare takes in one piece
    old.save_video(&video("long", &"a word ".repeat(200_000)), None).unwrap();
    old.save_video(&video("longer", &"a word ".repeat(200_000)), None).unwrap();
    old.keep_job(&Kept { job: Job { id: 7, over: true, ..Default::default() }, ..Default::default() }).unwrap();
    let was = all(&old);
    drop(old);
    let l = computer(&c, &r.file(), 0);
    assert_eq!(all(&l), was);
    assert_eq!(all(&computer(&c, Path::new(":memory:"), 0)), was, "Cloudflare has it all");
    assert_eq!((l.last_job().unwrap(), c.db.lock().unwrap().query_row("SELECT count(*) FROM jobs", [], |r| r.get::<_, i64>(0)).unwrap()), (7, 0), "the jobs stay here");
    drop(l);
    assert_eq!(all(&Sqlite::open(&r.0.join("studio.before-d1-1.db")).unwrap()), was);
    // the next time there is nothing to move
    drop(computer(&c, &r.file(), 0));
    assert!(!r.0.join("studio.before-d1-2.db").exists());
    // another computer with things of its own takes over what the team has, and keeps a copy of the old ones
    let s = Room::new("other");
    let other = Sqlite::open(&s.file()).unwrap();
    other.save_channel(&channel("mine", "chat")).unwrap();
    drop(other);
    assert_eq!(all(&computer(&c, &s.file(), 0)), was);
    assert_eq!(Sqlite::open(&s.0.join("studio.before-d1-1.db")).unwrap().channels().unwrap()[0].id, "mine");
}

#[test]
fn without_the_internet_people_read_but_do_not_write() {
    let (c, r) = (Cloudflare::new(), Room::new("offline"));
    let l = computer(&c, &r.file(), 0);
    fill(&l);
    let was = all(&l);
    c.gone.store(true, SeqCst);
    assert_eq!(all(&l), was);
    assert!(l.save_video(&video("v1", "lost"), None).unwrap_err().to_string().contains("cannot be reached"));
    assert_eq!(all(&l), was, "what was not saved is not shown");
    drop(l);
    // it opens, but a computer that never had a copy has nothing to show
    let l = computer(&c, &r.file(), 0);
    assert_eq!(all(&l), was);
    assert!(with_key(&c, Path::new(":memory:"), 0, KEY).is_err());
    c.gone.store(false, SeqCst);
    l.save_video(&video("v1", "kept"), None).unwrap();
    assert_eq!(computer(&c, Path::new(":memory:"), 0).video("c", "v1").unwrap().unwrap().script, "kept");
}

#[test]
fn a_computer_that_missed_too_much_gets_everything_again() {
    let c = Cloudflare::new();
    let (ann, bob) = (computer(&c, Path::new(":memory:"), 0), computer(&c, Path::new(":memory:"), 0));
    fill(&ann);
    c.db.lock().unwrap().execute("DELETE FROM changes WHERE n < (SELECT max(n) FROM changes)", []).unwrap();
    assert_eq!(all(&bob), all(&ann));
    // somebody brought the state of yesterday back
    c.db.lock().unwrap().execute_batch("DELETE FROM videos WHERE slug = 'v2'; DELETE FROM changes").unwrap();
    assert!(bob.video("c", "v2").unwrap().is_none() && bob.video("c", "v3").unwrap().is_some());
}

#[test]
fn a_wrong_key_and_a_newer_studio_are_named() {
    let c = Cloudflare::new();
    let e = |r: anyhow::Result<Sqlite>| format!("{:#}", r.err().unwrap());
    assert!(e(with_key(&c, Path::new(":memory:"), 0, "wrong")).contains("does not accept the key"));
    assert!(e(with_key(&c, Path::new(":memory:"), 0, "")).contains("needs its key"));
    drop(computer(&c, Path::new(":memory:"), 0));
    c.db.lock().unwrap().execute("INSERT INTO d1_migrations (name) VALUES ('0099_later.sql')", []).unwrap();
    assert!(e(with_key(&c, Path::new(":memory:"), 0, KEY)).contains("newer version"));
    assert!(D1::new(Place { account: "../x".into(), database: "d".into(), key: KEY.into(), every: 5 }).is_err());
}
