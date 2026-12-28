//! What the studio expects of its database, wherever it is: the file here, and D1 of Cloudflare
//! (plugins/ledger-d1) keep the same promises. `crate::open` gives an empty one.
use ledger_sqlite::Sqlite;
use studio_domain::channel::Channel;
use studio_domain::ledger::{Job, Kept, Numbers, Post, Snapshot, Step};
use studio_domain::library::{Deed, Past, State, Topic, Written};
use studio_domain::ports::{Ledger, Library};
use studio_domain::subtitle::Track;

macro_rules! promises {
    ($($name:ident)*) => { $(#[test] fn $name() { promises::$name(&open()); })* };
}

fn way(id: &str, kind: &str) -> Channel {
    Channel { id: id.into(), name: id.to_uppercase(), kind: kind.into(), ..Default::default() }
}
fn text(slug: &str, script: &str) -> Written {
    Written { channel: "c".into(), slug: slug.into(), title: "T".into(), script: script.into(), ..Default::default() }
}

pub fn every_way_of_telling_has_one_channel(l: &Sqlite) {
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

pub fn two_people_do_not_write_over_each_other(l: &Sqlite) {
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

pub fn what_belongs_to_a_video_goes_and_comes_with_it(l: &Sqlite) {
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

pub fn a_channel_that_goes_leaves_its_topics(l: &Sqlite) {
    l.save_channel(&way("c", "story")).unwrap();
    l.save_video(&text("v", "one"), None).unwrap();
    l.save_track("c", "v", &Track { language: "vi".into(), ..Default::default() }, 0).unwrap();
    let t = Topic { kind: "story".into(), topic: "Emu War".into(), spirit: "deadpan".into(), origin: "C".into(), script: "one".into(), ..Default::default() };
    let p = Past { channel: way("c", "story"), videos: 1, removed_on: "2026-12-26".into(), why: "one way, one channel".into() };
    l.retire_channel(&p, std::slice::from_ref(&t)).unwrap();
    let rows = |table: &str| l.ask(&format!("SELECT count(*) FROM {table}")).unwrap()[0][0].as_i64().unwrap();
    assert_eq!(["channels", "videos", "subtitles"].map(rows), [0; 3]);
    assert_eq!(l.past_channels().unwrap(), [p]);
    let all = l.topics("story").unwrap();
    assert_eq!((all.len(), all[0].script.as_str(), all[0].spirit.as_str()), (1, "kept", "deadpan"));
    assert_eq!(l.topic(all[0].id).unwrap().unwrap(), Topic { id: all[0].id, ..t });
    // its place is free for another one
    l.save_channel(&way("new", "story")).unwrap();
}

pub fn a_topic_is_known_once_and_keeps_its_state(l: &Sqlite) {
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

pub fn the_same_deed_is_counted(l: &Sqlite) {
    let d = |who: &str, what: &str| Deed { who: who.into(), what: what.into(), channel: "c".into(), thing: "v".into(), ..Default::default() };
    for x in [d("Ann", "changed"), d("Ann", "changed"), d("Bob", "changed"), d("Ann", "changed"), d("Ann", "drew"), d("Ann", "changed")] {
        l.remember(&x).unwrap();
    }
    let all: Vec<(String, String, u32)> = l.deeds(10).unwrap().into_iter().map(|d| (d.who, d.what, d.times)).collect();
    let is = |who: &str, what: &str, n| all.contains(&(who.to_string(), what.to_string(), n));
    assert!(all.len() == 4 && is("Ann", "changed", 3) && is("Ann", "changed", 1) && is("Bob", "changed", 1) && is("Ann", "drew", 1), "{all:?}");
}

pub fn small_things_are_kept_by_name(l: &Sqlite) {
    l.keep("style", "my-red", "{}").unwrap();
    l.keep("style", "my-red", "{\"a\":1}").unwrap();
    l.keep("picture", "a.jpg", "{}").unwrap();
    assert_eq!(l.records("style").unwrap(), [("my-red".to_string(), "{\"a\":1}".to_string())]);
    assert!(l.keep("style", "x", "no json").is_err());
    l.forget("style", "my-red").unwrap();
    assert!(l.records("style").unwrap().is_empty() && l.records("picture").unwrap().len() == 1);
}

pub fn the_choice_of_plug_ins_wins_by_name(l: &Sqlite) {
    l.choose("plugins.writer", "\"claude\"").unwrap();
    l.choose("plugins.writer", "\"gemini\"").unwrap();
    assert_eq!(l.choices().unwrap(), [("plugins.writer".to_string(), "\"gemini\"".to_string())]);
    assert!(l.choose("plugins.writer", "no json").is_err());
}

fn at(link: &str) -> Post {
    let was = Snapshot { title: "T".into(), style: "comic".into(), seconds: Some(80.5), score: Some(97.0), told: [("opening".to_string(), "question".to_string())].into(), ..Default::default() };
    Post { channel: "c".into(), slug: "v".into(), platform: "youtube".into(), aspect: "tall".into(), language: "en".into(), link: link.into(), posted_on: "2026-12-20".into(), was, ..Default::default() }
}

pub fn a_post_has_its_newest_numbers(l: &Sqlite) {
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
    assert_eq!(l.ask("SELECT days FROM results ORDER BY id LIMIT 1").unwrap()[0][0], 7);
    assert!(l.count(99, &day("", Some(1), None)).is_err());
    assert!(l.count(id, &day("yesterday", Some(1), None)).is_err() && l.count(id, &day("2026-02-30", Some(1), None)).is_err());
    assert!(l.count(id, &day("", Some(-1), None)).is_err());
}

pub fn a_new_video_does_not_get_the_posts_of_an_old_one(l: &Sqlite) {
    l.add_post(&at("https://youtu.be/abc")).unwrap();
    assert_eq!(l.posted("c").unwrap(), ["v"]);
    l.video_removed("c", "v").unwrap();
    assert!(l.posted("c").unwrap().is_empty() && l.posts("c", "v").unwrap().is_empty());
    assert_eq!(l.ask("SELECT count(*) FROM results").unwrap()[0][0], 1, "its numbers still count");
}

pub fn a_video_from_the_trash_gets_its_posts_back(l: &Sqlite) {
    l.add_post(&at("https://youtu.be/abc")).unwrap();
    l.video_removed("c", "v").unwrap();
    let when = l.ask("SELECT removed_at FROM posts").unwrap()[0][0].as_u64().unwrap();
    l.video_back("c", "v", when - 500).unwrap();
    assert!(l.posted("c").unwrap().is_empty(), "that was another video with this name");
    l.video_back("c", "v", when - 1).unwrap();
    assert_eq!(l.posted("c").unwrap(), ["v"]);
}

pub fn a_deleted_channel_takes_its_posts_and_jobs_along(l: &Sqlite) {
    let mine = l.add_post(&at("https://youtu.be/abc")).unwrap();
    l.count(mine, &Numbers { views: Some(5), ..Default::default() }).unwrap();
    l.add_post(&Post { channel: "other".into(), ..at("https://youtu.be/def") }).unwrap();
    for (id, channel) in [(1, "c"), (2, "other")] {
        l.keep_job(&Kept { job: Job { id, channel: channel.into(), over: true, steps: vec![Step { name: "Draw".into(), ..Default::default() }], ..Default::default() }, ..Default::default() }).unwrap();
    }
    l.channel_deleted("c").unwrap();
    let rows = |table: &str| l.ask(&format!("SELECT count(*) FROM {table}")).unwrap()[0][0].as_i64().unwrap();
    assert_eq!([rows("posts"), rows("numbers"), rows("jobs"), rows("job_steps")], [1, 0, 1, 1]);
    assert_eq!(l.posted("other").unwrap(), ["v"]);
}
