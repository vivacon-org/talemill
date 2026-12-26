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
    let other = s.save_channel(Channel { name: "Other".into(), ..Default::default() }).unwrap().id;
    let films = s.root.join("output").join(CHANNEL).join("one");
    for c in [CHANNEL, &other] {
        s.save_script(c, "one", &script("")).unwrap();
    }
    std::fs::create_dir_all(&films).unwrap();
    std::fs::write(films.join("one-tall.mp4"), [0; 5000]).unwrap();

    assert!(s.delete_for_good(What::Channels, CHANNEL).unwrap_err().to_string().contains("only what is in the archive"));
    s.put_away(What::Channels, CHANNEL, DAY).unwrap();
    let item = |id: &str| s.items(What::Channels).into_iter().find(|i| i.id == id);
    let away = item(CHANNEL).unwrap();
    assert_eq!((away.since.as_str(), away.videos, away.bytes > 5000), (DAY, 1, true));
    assert_eq!(item(&other).unwrap().since, "");
    assert!(films.join("one-tall.mp4").exists() && s.read_script(CHANNEL, "one").is_ok());

    // out and in again, then really away: only this one
    s.put_away(What::Channels, CHANNEL, "").unwrap();
    assert!(s.delete_for_good(What::Channels, CHANNEL).is_err());
    s.put_away(What::Channels, CHANNEL, DAY).unwrap();
    s.delete_for_good(What::Channels, CHANNEL).unwrap();
    assert!(!s.root.join("channels").join(CHANNEL).exists() && !films.exists() && item(CHANNEL).is_none());
    assert!(s.read_script(&other, "one").is_ok());
    assert_eq!(s.archive(), Default::default());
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
    assert!(!s.root.join("archive.toml").exists());
    // a file that somebody broke by hand is not overwritten
    std::fs::write(s.root.join("archive.toml"), "styles = 7").unwrap();
    assert!(s.put_away(What::Styles, "red", DAY).is_err());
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
    let look = || s.open(&s.video_file(CHANNEL, "one").unwrap()).unwrap().style.id;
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
    let id = |name: &str| k.studio.save_channel(Channel { name: name.into(), ..Default::default() }).unwrap().id;
    assert_eq!([id("Settings"), id("New")], ["settings-2", "new-2"]);
}
