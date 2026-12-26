//! What every plug-in for files must do, wherever the files are. A new one (S3, R2) is added to
//! "stores" and has to keep the same promises.
use crate::film::SHORT;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use studio_domain::files::{FILMS, Source, trash, video};
use studio_domain::ports::Files;
use studio_domain::storyboard::Aspect;
use studio_testkit::fakes::FarFiles;
use studio_testkit::{CHANNEL, Kit};

struct Room(PathBuf);

impl Room {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("studio-files-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed)));
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stores(r: &Room) -> [(&'static str, Box<dyn Files>); 2] {
    [("folder", Box::new(files_folder::Folder::new(r.0.join("kept")))), ("far", Box::new(FarFiles::default()))]
}

fn names(f: &dyn Files, folder: &str) -> Vec<String> {
    f.list(folder).unwrap().into_iter().map(|f| f.name).collect()
}

#[test]
fn a_file_comes_back_as_it_was() {
    let r = Room::new();
    let (film, copy) = (r.0.join("film.mp4"), r.0.join("copy.mp4"));
    for (which, f) in stores(&r) {
        let name = &format!("{}/war-tall.mp4", video("birds", "war"));
        assert!(f.read(name).unwrap().is_none() && !f.take(name, &copy).unwrap() && f.source(name, None).unwrap().is_none(), "{which}");
        assert!(f.list(FILMS).unwrap().is_empty(), "{which}: nobody has to make a folder first");
        for text in ["old", "the new film"] {
            std::fs::write(&film, text).unwrap();
            f.put(name, &film).unwrap();
        }
        assert!(film.exists(), "{which}: what was given is still there");
        assert_eq!(f.read(name).unwrap().unwrap(), b"the new film", "{which}");
        assert!(f.take(name, &copy).unwrap() && std::fs::read(&copy).unwrap() == b"the new film", "{which}");
        // whoever changes the copy does not change what is kept
        std::fs::write(&copy, "mine").unwrap();
        std::fs::write(&film, "mine").unwrap();
        let all = f.list(FILMS).unwrap();
        assert_eq!((all.len(), all[0].name.as_str(), all[0].bytes, f.read(name).unwrap().unwrap().len()), (1, name.as_str(), 12, 12), "{which}");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        assert!(now.abs_diff(all[0].changed) < 60, "{which}");
        match f.source(name, Some("war.mp4")).unwrap().unwrap() {
            Source::Here(p) => assert_eq!(std::fs::read(p).unwrap(), b"the new film"),
            Source::Link(l) => assert!(!f.site().is_empty() && l.starts_with(f.site()) && l.contains("war.mp4"), "{l}"),
        }
        assert!(f.put(name, &r.0.join("nothing")).is_err(), "{which}");
        assert_eq!(f.read(name).unwrap().unwrap(), b"the new film", "{which}: what went wrong changes nothing");
    }
}

#[test]
fn a_folder_moves_and_goes_as_one() {
    let r = Room::new();
    for (which, f) in stores(&r) {
        let (war, longer) = (video("birds", "war"), video("birds", "war-two"));
        for n in [format!("{war}/a.txt"), format!("{war}/more/b.txt"), format!("{longer}/a.txt")] {
            f.write(&n, b"x").unwrap();
        }
        let away = format!("{}/war-1", trash("birds"));
        f.rename(&war, &away).unwrap();
        assert_eq!(names(&*f, &away), [format!("{away}/a.txt"), format!("{away}/more/b.txt")], "{which}");
        assert!(names(&*f, &war).is_empty(), "{which}");
        assert_eq!(names(&*f, &longer).len(), 1, "{which}: a name that begins alike is another folder");
        f.rename(&war, &video("birds", "peace")).unwrap();
        // never over something else
        assert!(f.rename(&away, &longer).is_err() && names(&*f, &away).len() == 2, "{which}");

        f.remove(&format!("{away}/a.txt")).unwrap();
        assert_eq!(names(&*f, &away).len(), 1, "{which}");
        f.write(&format!("{war}/a.txt"), b"x").unwrap();
        f.remove(&war).unwrap();
        f.remove(&war).unwrap();
        assert_eq!(names(&*f, &video("birds", "war-two")).len(), 1, "{which}");
        assert_eq!(names(&*f, FILMS).len(), 2, "{which}: the trash is a part of it");
    }
}

#[test]
fn nobody_gets_out_of_the_store_or_empties_it() {
    let r = Room::new();
    std::fs::write(r.0.join("secret"), "key").unwrap();
    for (which, f) in stores(&r) {
        f.write("output/a/b.txt", b"x").unwrap();
        for bad in ["../secret", "output/../../secret", "/etc/hosts", "output//a", ""] {
            assert!(f.read(bad).is_err() && f.write(bad, b"x").is_err() && f.list(bad).is_err() && f.remove(bad).is_err() && f.source(bad, None).is_err(), "{which}: {bad}");
            assert!(f.rename("output/a", bad).is_err() && f.rename(bad, "output/c").is_err() && f.take(bad, &r.0.join("t")).is_err(), "{which}: {bad}");
        }
        assert!(f.remove(FILMS).is_err() && f.rename(FILMS, "output/x").is_err() && f.write(FILMS, b"x").is_err(), "{which}");
        assert_eq!(names(&*f, FILMS), ["output/a/b.txt"], "{which}");
    }
    assert_eq!(std::fs::read(r.0.join("secret")).unwrap(), b"key");
}

/// The other tests use a store without paths. With a real folder the same files must be there, where
/// people look for them.
#[test]
fn a_folder_has_the_same_files_in_the_place_that_people_know() {
    let mut k = Kit::new().unwrap();
    let make = |k: &Kit| {
        let e = k.open("short", SHORT).unwrap();
        let b = k.studio.plan(&e).unwrap();
        k.studio.produce(&e, &b, &[Aspect::Wide], 0.1, &()).unwrap();
        e
    };
    let e = make(&k);
    let far = k.kept(&e);
    assert!(far.contains(&"short-wide.mp4".to_string()));
    let on_disk = |k: &Kit| (k.files("output"), k.files("pictures"), k.files(".cache/work"));
    assert_eq!(on_disk(&k), Default::default(), "nothing goes past the store, and no work lies around");

    k.studio.files = std::sync::Arc::new(files_folder::Folder::new(k.studio.root.clone()));
    // the listener looks for the storyboard in the other store: it hears what a test tells it
    *k.listener.hears.lock().unwrap() = Some("Hello".into());
    make(&k);
    let near: Vec<String> = far.iter().map(|f| format!("{CHANNEL}/short/{f}")).collect();
    assert_eq!(on_disk(&k), (near, vec![], vec![]));
}
