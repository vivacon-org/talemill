//! The file keeps the promises.
#[macro_use]
mod promises;

use ledger_sqlite::Sqlite;
use std::path::Path;

fn open() -> Sqlite {
    Sqlite::open(Path::new(":memory:")).unwrap()
}

promises! {
    every_way_of_telling_has_one_channel
    two_people_do_not_write_over_each_other
    what_belongs_to_a_video_goes_and_comes_with_it
    a_channel_that_goes_leaves_its_topics
    a_topic_is_known_once_and_keeps_its_state
    the_same_deed_is_counted
    small_things_are_kept_by_name
    a_post_has_its_newest_numbers
    a_new_video_does_not_get_the_posts_of_an_old_one
    a_video_from_the_trash_gets_its_posts_back
    a_deleted_channel_takes_its_posts_and_jobs_along
}
