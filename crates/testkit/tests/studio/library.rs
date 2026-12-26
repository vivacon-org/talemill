//! The database is the truth: two people, moved videos, folders with text files.
use crate::{GOOD, IDEA, good, studio};
use studio_domain::channel::Channel;
use studio_domain::library::{OTHERS, State, Topic};
use studio_domain::script::{Script, parse, print};
use studio_testkit::writer::ask;
use studio_testkit::{CHANNEL, Kit, list, project};

fn script(words: &str) -> Script {
    parse(&format!("title: One\n---\n== paper\n{words}\n")).unwrap()
}

#[test]
fn nobody_writes_over_somebody_else() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    let first = s.save_script(CHANNEL, "one", &script("Hello there.")).unwrap();
    let second = s.save_script_after(CHANNEL, "one", &script("Hello Ann."), Some(first)).unwrap();
    assert_eq!(s.save_script_after(CHANNEL, "one", &script("Hello Bob."), Some(first)).unwrap_err().to_string(), OTHERS);
    // saving what is there already is no conflict: the page does it when it opens
    assert_eq!(s.save_script_after(CHANNEL, "one", &script("Hello Ann."), Some(first)).unwrap(), second);
    assert_eq!(s.read_script(CHANNEL, "one").unwrap().narration(), "Hello Ann.");
    for bad in ["../one", "", "a/b"] {
        assert!(s.save_script(CHANNEL, bad, &script("x")).is_err() && s.has_video(bad, "one").is_err(), "{bad}");
    }
}

#[test]
fn a_moved_video_looks_and_sounds_as_before() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    s.save_channel(Channel { voice: "bf_emma".into(), style: "chalk".into(), ..k.channel().unwrap() }).unwrap();
    let to = s.save_channel(Channel { name: "Lists".into(), kind: "countdown".into(), ..Default::default() }).unwrap().id;
    s.save_script(CHANNEL, "one", &script("Hello there.")).unwrap();
    let e = s.open_video(CHANNEL, "one").unwrap();
    s.keep_note(&e, "made", &serde_json::json!({ "key": s.fingerprint(&e), "check": {} })).unwrap();
    std::fs::create_dir_all(&e.out).unwrap();
    std::fs::write(e.out.join("one-tall.mp4"), "film").unwrap();
    s.move_video(CHANNEL, "one", &to).unwrap();
    let new = s.open_video(&to, "one").unwrap();
    assert_eq!((new.style.id.as_str(), new.script.get("voice"), new.script.get("kind")), ("chalk", "bf_emma", "countdown"));
    assert!(new.out.join("one-tall.mp4").exists() && !e.out.exists() && s.videos(CHANNEL).unwrap().is_empty());
    assert_eq!(s.note::<serde_json::Value>(&new, "made").unwrap()["key"], s.fingerprint(&new), "the film is not old");
    assert!(s.move_video(&to, "one", "nobody").is_err() && s.has_video(&to, "one").unwrap());
}

#[test]
fn a_topic_waits_until_somebody_tells_it() {
    let k = studio(good());
    let (s, c) = (&k.studio, k.channel().unwrap());
    let t = |topic: &str, spirit: &str| Topic { topic: topic.into(), spirit: spirit.into(), ..Default::default() };
    // a new channel has something to begin with
    let given = s.topics("story").unwrap().len();
    assert!(given > 3);
    s.add_topic(&c, t(&format!("  {}", IDEA), "like a war report\n from the kitchen")).unwrap();
    s.add_topic(&c, t("Wheat", "")).unwrap();
    assert!(s.add_topic(&c, t("Wheat", "")).is_err() && s.add_topic(&c, t(" ", "x")).is_err());
    assert_eq!(s.topics("story").unwrap()[1].spirit, "like a war report from the kitchen");
    s.drop_topic(s.topics("story").unwrap()[0].id).unwrap();

    let (slug, _) = s.write(IDEA, "", CHANNEL, 3).unwrap();
    assert!(k.writer.as_ref().unwrap().asked(ask::DRAFT)[0].contains("like a war report from the kitchen"), "the writer hears the spirit");
    assert_eq!(s.topics("story").unwrap().len(), given);
    let all = s.library.topics("story").unwrap();
    assert_eq!((all[0].state, all[1].state, all[1].video.as_str()), (State::Dropped, State::Made, format!("{CHANNEL}/{slug}").as_str()));
}

#[test]
fn the_examples_fill_an_empty_studio_and_go_out_again() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    // the channel of the tests tells stories, as one of the examples does
    s.retire(CHANNEL, "").unwrap();
    s.bring(&project().join("example")).unwrap();
    let (channels, kinds) = (s.channels(), s.kinds());
    assert_eq!(channels.iter().map(|c| &c.kind).collect::<Vec<_>>(), kinds.iter().map(|k| &k.id).collect::<Vec<_>>(), "one channel for each way of telling");
    for c in &channels {
        assert!(!s.videos(&c.id).unwrap().is_empty(), "{} shows nothing", c.name);
        assert!(!s.topics(&c.kind).unwrap().is_empty(), "{} has no topic", c.name);
        for (v, x) in s.scripts(&c.id) {
            assert_eq!(s.kind(x.get("kind")).id, c.kind, "{}/{v}", c.id);
        }
    }
    // a second time changes nothing
    let count = |s: &studio_app::Studio| (s.library.topics("").unwrap().len(), s.past_channels().unwrap().len(), s.channels().iter().map(|c| s.videos(&c.id).unwrap().len()).sum::<usize>());
    let before = count(s);
    let _ = s.bring(&project().join("example"));
    assert_eq!(count(s), before);

    // out as text, and into another studio: nothing is different there
    let out = s.root.join("copy");
    s.hand_out(&out).unwrap();
    assert!(s.hand_out(&out).is_err(), "never over something else");
    let other = Kit::new().unwrap();
    let o = &other.studio;
    o.retire(CHANNEL, "").unwrap();
    o.bring(&out).unwrap();
    assert_eq!(o.channels(), channels);
    assert_eq!(count(o), before);
    for c in &channels {
        for v in s.videos(&c.id).unwrap() {
            assert_eq!(o.written(&c.id, &v).unwrap().script, s.written(&c.id, &v).unwrap().script);
            assert_eq!(o.tracks_of(&c.id, &v).len(), s.tracks_of(&c.id, &v).len());
        }
    }
}

#[test]
fn a_folder_whose_way_is_taken_becomes_topics() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    let d = s.root.join("in/old-tales");
    std::fs::create_dir_all(d.join("videos")).unwrap();
    std::fs::write(d.join("channel.toml"), "name = \"Old tales\"\ntone = \"like a grandmother\"\n").unwrap();
    std::fs::write(d.join("topics.toml"), "[[topic]]\ntopic = \"The third tale\"\n").unwrap();
    std::fs::write(d.join("videos/first.vs"), print(&s.stage(GOOD, &k.channel().unwrap(), &[]).unwrap())).unwrap();
    s.bring(&d).unwrap();
    assert_eq!((s.channels().len(), s.past_channels().unwrap()[0].channel.name.as_str()), (1, "Old tales"));
    let mut t = s.topics("story").unwrap();
    t.retain(|t| t.origin != "studio");
    assert!(t.len() == 2 && t.iter().any(|t| t.topic == "The third tale") && t.iter().any(|t| t.spirit.contains("grandmother") && !t.script.is_empty()), "{t:?}");
    assert!(s.bring(&s.root.join("packs")).is_err(), "nothing to bring");
    assert!(list(&s.root.join("output")).is_empty());
}
