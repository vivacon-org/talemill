//! Channels and styles that are put away, brought back, and deleted for good.
use studio_app::archive::What;
use studio_domain::channel::Channel;
use studio_testkit::{CHANNEL, Kit};

const DAY: &str = "2026-12-26";

/// Three looks of our own: the user may have deleted any of those that come with the studio.
fn paint(s: &studio_app::Studio) {
    let dir = s.root.join("packs/styles");
    for id in ["red", "green", "blue"] {
        std::fs::write(dir.join(format!("{id}.toml")), format!("name = \"{id}\"\n")).unwrap();
    }
}

fn script(style: &str) -> studio_domain::script::Script {
    studio_domain::script::parse(&format!("title: One\n{style}---\n== paper\nHello there.\n")).unwrap()
}

#[test]
fn nothing_is_lost_in_the_archive_until_it_is_deleted_for_good() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    let other = s.save_channel(Channel { name: "Other".into(), kind: "quiz".into(), ..Default::default() }).unwrap().id;
    for c in [CHANNEL, &other] {
        s.save_script(c, "one", &script("")).unwrap();
    }
    let film = s.open_video(CHANNEL, "one").unwrap().film("tall");
    s.files.write(&film, &[0; 5000]).unwrap();

    assert!(s.delete_for_good(What::Channels, CHANNEL).unwrap_err().to_string().contains("only what is in the archive"));
    s.put_away(What::Channels, CHANNEL, DAY).unwrap();
    let item = |id: &str| s.items(What::Channels).into_iter().find(|i| i.id == id);
    let away = item(CHANNEL).unwrap();
    assert_eq!((away.since.as_str(), away.videos, away.bytes == 5000), (DAY, 1, true));
    assert_eq!(item(&other).unwrap().since, "");
    assert!(s.files.read(&film).unwrap().is_some() && s.read_script(CHANNEL, "one").is_ok());

    // out and in again, then really away: only this one
    s.put_away(What::Channels, CHANNEL, "").unwrap();
    assert!(s.delete_for_good(What::Channels, CHANNEL).is_err());
    s.put_away(What::Channels, CHANNEL, DAY).unwrap();
    s.delete_for_good(What::Channels, CHANNEL).unwrap();
    assert!(s.files.list("output/test").unwrap().is_empty() && item(CHANNEL).is_none() && s.read_script(CHANNEL, "one").is_err());
    assert!(s.read_script(&other, "one").is_ok());
    assert_eq!(s.archive(), Default::default());

    // no films, but enough to do it again: what it was like, and its story as a topic
    let past = s.past_channels().unwrap();
    assert_eq!((past.len(), past[0].channel.name.as_str(), past[0].videos), (1, "Test", 1));
    let t = s.topics("story").unwrap().remove(0);
    assert_eq!((t.topic.as_str(), t.origin.as_str(), t.spirit.contains("deadpan")), ("One", "Test", true));
    assert!(s.tell_again(t.id).unwrap_err().to_string().contains("no channel"));
    let new = s.save_channel(Channel { name: "Next".into(), ..Default::default() }).unwrap().id;
    let (c, v) = s.tell_again(t.id).unwrap();
    assert_eq!((c.as_str(), v.as_str(), s.read_script(&c, &v).unwrap().narration().as_str()), (new.as_str(), "one", "Hello there."));
    assert!(s.topics("story").unwrap().iter().all(|t| t.origin != "Test"), "it is told now");
}

#[test]
fn only_what_exists_goes_into_the_archive() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    paint(s);
    for (what, id, day) in [(What::Channels, "nobody", DAY), (What::Channels, "../test", DAY), (What::Styles, "../../channels/test/channel", DAY), (What::Styles, "sticker", DAY), (What::Styles, "red", "today")] {
        assert!(s.put_away(what, id, day).is_err(), "{id}");
        assert!(s.delete_for_good(what, id).is_err(), "{id}");
    }
    assert_eq!(s.archive(), Default::default());
}

#[test]
fn a_style_in_the_archive_takes_no_turn_but_older_videos_keep_it() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    paint(s);
    s.save_channel(Channel { style: "red".into(), looks: vec!["green".into(), "blue".into()], ..k.channel().unwrap() }).unwrap();
    s.save_script(CHANNEL, "one", &script("style: red\n")).unwrap();
    let next = || s.recipe(&s.channel(CHANNEL).unwrap(), &s.kind("")).style;
    let red = || s.items(What::Styles).into_iter().find(|i| i.id == "red");
    assert_eq!(red().unwrap().used_by, [(CHANNEL.to_string(), "Test".to_string())]);
    for id in ["red", "green"] {
        s.put_away(What::Styles, id, DAY).unwrap();
        assert_ne!(next(), id);
    }
    assert_eq!(next(), "blue", "the only look that is left");
    let i = red().unwrap();
    assert_eq!((i.since.as_str(), i.videos, i.used_by.len()), (DAY, 1, 0));
    let look = || s.open_video(CHANNEL, "one").unwrap().style.id;
    assert_eq!(look(), "red");

    // with every look in the archive the channel stays as it is, and the archive says so
    s.put_away(What::Styles, "blue", DAY).unwrap();
    assert_eq!((next().as_str(), red().unwrap().used_by.len()), ("", 1));

    for id in ["red", "blue"] {
        s.delete_for_good(What::Styles, id).unwrap();
    }
    assert!(red().is_none());
    assert_eq!((look().as_str(), s.channel(CHANNEL).unwrap().style.as_str()), ("sticker", "green"));
    s.delete_for_good(What::Styles, "green").unwrap();
    assert_eq!(s.channel(CHANNEL).unwrap().style, "sticker", "the normal look stands in");
}

#[test]
fn no_channel_gets_the_address_of_a_page() {
    let k = Kit::new().unwrap();
    let id = |name: &str, kind: &str| k.studio.save_channel(Channel { name: name.into(), kind: kind.into(), ..Default::default() }).unwrap().id;
    assert_eq!([id("Settings", "quiz"), id("New", "chat")], ["settings-2", "new-2"]);
}

#[test]
fn every_way_of_telling_has_one_channel() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    let new = |name: &str, kind: &str| s.save_channel(Channel { name: name.into(), kind: kind.into(), ..Default::default() });
    let no = new("Second", "story").unwrap_err().to_string();
    assert!(no.contains("Told story") && no.contains("\"Test\""), "{no}");
    // a way that nobody knows is a told story, so it is taken too
    assert!(new("Third", "opera").is_err());
    new("Riddles", "quiz").unwrap();
    assert!(s.save_channel(Channel { kind: "quiz".into(), ..k.channel().unwrap() }).is_err());
    // in the order of the ways, not of the names
    new("A chat", "chat").unwrap();
    assert_eq!(s.channels().into_iter().map(|c| c.name).collect::<Vec<_>>(), ["Test", "A chat", "Riddles"]);
}

#[test]
fn two_channels_swap_their_ways() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    let quiz = s.save_channel(Channel { name: "Riddles".into(), kind: "quiz".into(), ..Default::default() }).unwrap();
    s.save_script(CHANNEL, "one", &script("")).unwrap();
    let way = |id: &str| s.channel(id).unwrap().kind;
    // the way of the other one, and everything else that was changed on the page
    s.swap_ways(Channel { kind: "quiz".into(), about: "Now with questions".into(), ..k.channel().unwrap() }).unwrap();
    assert_eq!((way(CHANNEL).as_str(), way(&quiz.id).as_str()), ("quiz", "story"));
    assert_eq!(s.channel(CHANNEL).unwrap().about, "Now with questions");
    assert_eq!(s.open_video(CHANNEL, "one").unwrap().script.get("title"), "One");
    // a free way needs no swap, and nobody loses theirs
    s.swap_ways(Channel { kind: "chat".into(), ..k.channel().unwrap() }).unwrap();
    assert_eq!((way(CHANNEL).as_str(), way(&quiz.id).as_str()), ("chat", "story"));
}

#[test]
fn one_video_is_told_in_another_way() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    let usual = k.channel().unwrap().kind;
    assert_eq!(s.channel_as(CHANNEL, "").unwrap().kind, usual, "nothing chosen: as always here");
    let other = s.channel_as(CHANNEL, "quiz").unwrap();
    assert_eq!((other.id.as_str(), other.kind.as_str()), (CHANNEL, "quiz"));
    assert_eq!(s.channel(CHANNEL).unwrap().kind, usual, "the channel stays as it is");
    assert!(s.channel_as(CHANNEL, "opera").is_err());
}
