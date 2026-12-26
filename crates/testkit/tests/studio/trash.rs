//! A video that was thrown away comes back as it was.
use studio_domain::catalog::name_of;
use studio_testkit::{CHANNEL, Kit};

#[test]
fn a_video_comes_back_from_the_trash_with_everything() {
    let k = Kit::new().unwrap();
    let s = &k.studio;
    let script = studio_domain::script::parse("title: Gone\n---\n== paper\nHello there.\n").unwrap();
    s.save_script(CHANNEL, "gone", &script).unwrap();
    let (subs, films) = (s.root.join("channels").join(CHANNEL).join("subtitles"), s.root.join("output").join(CHANNEL).join("gone"));
    for d in [&subs, &films] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(subs.join("gone.vi.toml"), "language = \"vi\"\n").unwrap();
    std::fs::write(films.join("gone-tall.mp4"), "film").unwrap();
    let there = || [s.video_file(CHANNEL, "gone").unwrap().exists(), subs.join("gone.vi.toml").exists(), films.join("gone-tall.mp4").exists()];

    let name = s.throw_away(CHANNEL, "gone").unwrap();
    assert_eq!(there(), [false; 3]);
    assert!(s.throw_away(CHANNEL, "gone").is_err(), "it is not there any more");

    // a new video with this name is never overwritten
    s.save_script(CHANNEL, "gone", &script).unwrap();
    assert!(s.bring_back(CHANNEL, &name).unwrap_err().to_string().contains("same name"));
    std::fs::remove_file(s.video_file(CHANNEL, "gone").unwrap()).unwrap();

    assert_eq!(s.bring_back(CHANNEL, &name).unwrap(), "gone");
    assert_eq!(there(), [true; 3]);
    assert!(s.bring_back(CHANNEL, &name).is_err(), "only once");
    for bad in ["../../etc-1", "gone", "gone-x", ""] {
        assert!(s.bring_back(CHANNEL, bad).is_err(), "{bad}");
    }
}

#[test]
fn a_second_farmer_has_a_readable_name() {
    assert_eq!([name_of("farmer2"), name_of("icon:pizza"), name_of("pie-chart")], ["Farmer 2", "Pizza", "Pie chart"]);
}
