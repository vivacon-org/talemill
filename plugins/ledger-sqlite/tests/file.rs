//! The file keeps the promises.
#[macro_use]
mod promises;

use ledger_sqlite::Sqlite;
use std::path::Path;
use studio_domain::ports::Library;

fn open() -> Sqlite {
    Sqlite::open(Path::new(":memory:")).unwrap()
}

/// Before 0004 the choices were shared with the team.
#[test]
fn old_choices_stay_on_this_computer() {
    let f = std::env::temp_dir().join(format!("studio-choices-{}.db", std::process::id()));
    let db = rusqlite::Connection::open(&f).unwrap();
    db.execute_batch(ledger_sqlite::DONE).unwrap();
    for (name, sql) in &ledger_sqlite::MIGRATIONS[..3] {
        db.execute_batch(sql).unwrap();
        db.execute("INSERT INTO d1_migrations (name) VALUES (?1)", [name]).unwrap();
    }
    db.execute_batch("INSERT INTO records (what, id, value) VALUES ('setting', 'plugins.writer', '\"claude\"'), ('style', 'my-red', '{}')").unwrap();
    drop(db);
    let l = Sqlite::open(&f).unwrap();
    assert_eq!(l.choices().unwrap(), [("plugins.writer".to_string(), "\"claude\"".to_string())]);
    assert!(l.records("setting").unwrap().is_empty() && l.records("style").unwrap().len() == 1);
    drop(l);
    for f in [f.clone(), f.with_extension("before-0004.db"), f.with_extension("db-wal"), f.with_extension("db-shm")] {
        let _ = std::fs::remove_file(f);
    }
}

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
