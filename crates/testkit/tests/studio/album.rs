//! "My pictures": from the pictures of the user to a video.
use crate::studio;
use studio_app::album::Shots;
use studio_domain::album::Page;
use studio_domain::ports::PictureSource;
use studio_domain::storyboard::Aspect;
use studio_testkit::Kit;
use studio_testkit::fakes::FakePictures;
use studio_testkit::writer::ScriptedWriter;

/// Words by which the question about pictures is recognised.
const LOOK: &str = "looks at 2 pictures";
const WORDS: &str = "title: Phi vụ lỗ vốn nhất năm\nabout: Ba mẹ mua đồ chơi, con chọn cái thùng.\ntags: gia đình, hài\nthumb: NONE\nmood: funny\n---\n[1 | 50,40]\nBa mẹ mua hẳn một bộ đồ chơi thật xịn cho con. Ai cũng hồi hộp chờ con khen.\n\n[2 | 50,60]\nMột tiếng sau, con chỉ chơi với cái thùng giấy.";

/// Two pictures of the user in the store.
fn pictures(k: &Kit) -> Vec<Page> {
    ["own-one-1", "own-two-2"].iter().map(|n| Page { file: k.studio.keep_picture(n, &FakePictures.fetch(&Default::default()).unwrap(), &Default::default()).unwrap(), ..Default::default() }).collect()
}

#[test]
fn pictures_become_a_video() {
    let k = studio(ScriptedWriter::new().on(LOOK, WORDS));
    let pages = pictures(&k);
    let o = Shots { pages: &pages, language: "vi", credit: "@somebody", ..Default::default() };
    let s = k.studio.tell_pictures(&o, &k.channel().unwrap(), &|_| true).unwrap();
    assert_eq!((s.get("voice"), s.get("credit"), s.get("length"), s.get("style")), ("vi_truc_ly", "@somebody", "quick", "modern"));
    assert!(!s.get("music").is_empty());
    let e = k.open("own", &studio_domain::script::print(&s)).unwrap();
    let b = k.studio.plan(&e).unwrap();
    assert_eq!(b.scenes.len(), 2);
    k.studio.thumbnails(&e, &b, &[Aspect::Tall]).unwrap();
    k.studio.render(&e, &b, Aspect::Tall, 0.1, &|_| true).unwrap();
    // the listener is told the language; and nobody asks for a translation into its own language
    let c = k.studio.check(&e, &b, Aspect::Tall).unwrap().checks.into_iter().find(|c| c.name == "voice understood").unwrap();
    assert!(c.score == 1.0 && c.target.contains("10%"), "{c:?}");
    assert_eq!(k.listener.language.lock().unwrap().as_str(), "vi");
    assert!(k.studio.languages_of(&e).iter().all(|l| l.code != "vi"));
    let text = String::from_utf8(k.studio.papers(&e, &b).unwrap().into_iter().find(|p| p.0 == "upload.txt").unwrap().1.into()).unwrap();
    assert!(text.contains("Tranh: @somebody") && text.contains("giọng máy tính"), "{text}");
}

#[test]
fn a_writer_that_forgets_a_picture_is_asked_again() {
    let half = WORDS.split("\n\n[2").next().unwrap();
    let k = studio(ScriptedWriter::new().on(LOOK, half).then(WORDS));
    let pages = pictures(&k);
    let o = Shots { pages: &pages, language: "vi", ..Default::default() };
    k.studio.tell_pictures(&o, &k.channel().unwrap(), &|_| true).unwrap();
    let asked = k.writer.as_ref().unwrap().asked(LOOK);
    assert_eq!(asked.len(), 2);
    assert!(asked[1].contains("picture 2"), "it hears what was wrong");
}

#[test]
fn own_words_need_no_writer() {
    let k = Kit::new().unwrap();
    let mut pages = pictures(&k);
    let o = |p: &[Page]| k.studio.tell_pictures(&Shots { pages: p, ..Default::default() }, &k.channel().unwrap(), &|_| true);
    assert!(o(&pages).unwrap_err().to_string().contains("Nobody is there to write"));
    pages[0].text = "We bought the best toys.".into();
    pages[1].text = "He took the box.".into();
    let s = o(&pages).unwrap();
    assert_eq!(s.narration(), "We bought the best toys. He took the box.");
    assert_eq!(s.get("language"), "");
}

#[test]
fn what_cannot_work_is_said_at_once() {
    let k = studio(ScriptedWriter::new());
    let pages = pictures(&k);
    let why = |o: Shots| k.studio.ready_for_pictures(&o).unwrap_err().to_string();
    assert!(why(Shots::default()).contains("at least one"));
    assert!(why(Shots { pages: &vec![pages[0].clone(); 13], ..Default::default() }).contains("at most 12"));
    assert!(why(Shots { pages: &[Page { file: "own-gone.png".into(), ..Default::default() }], ..Default::default() }).contains("not there"));
    assert!(why(Shots { pages: &pages, style: "painted-anime", ..Default::default() }).contains("paints every picture"));
    assert!(why(Shots { pages: &pages, language: "xx", ..Default::default() }).contains("does not speak"));
}
