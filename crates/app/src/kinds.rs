//! Kinds of video (packs/kinds/*.toml), real pictures, and the payment rules.
use crate::{Episode, Studio};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::path::Path;
use studio_domain::channel::Channel;
use studio_domain::compile::{LineTiming, compile};
use studio_domain::earning::{Note, Other, earning};
use studio_domain::files;
use studio_domain::kind::Kind;
use studio_domain::library::records;
use studio_domain::play::{Shown, wanted_pictures};
use studio_domain::ports::Picture;
use studio_domain::script::Script;
use studio_domain::storyboard::Storyboard;
use studio_domain::truth::{FICTION, Truth};
use studio_domain::variety::{Print, beside};
use studio_domain::style::Style;
use studio_domain::teaser::is_teaser;

/// The ways of telling that come with the studio, in the order of the page. Each has one channel.
pub const WAYS: [&str; 11] = ["story", "how-it-works", "experiment", "versus", "talk", "chat", "then-now", "you-are-there", "countdown", "quiz", "photos"];

impl Studio {
    /// All kinds of video, the ones that come with the studio first.
    pub fn kinds(&self) -> Vec<Kind> {
        let files = std::fs::read_dir(self.root.join("packs/kinds")).into_iter().flatten().flatten().map(|f| f.path());
        let mut v: Vec<Kind> = files.filter(|f| f.extension().is_some_and(|e| e == "toml")).filter_map(|f| read(&f).map_err(|e| log::warn!("{e:#}")).ok()).collect();
        v.sort_by_key(|k| (WAYS.iter().position(|o| *o == k.id).unwrap_or(WAYS.len()), k.name.to_lowercase()));
        v
    }
    /// The kind with this name, or a told story.
    pub fn kind(&self, id: &str) -> Kind {
        let id = if crate::channels::safe(id).is_ok() { id } else { "story" };
        let file = |id: &str| read(&self.root.join("packs/kinds").join(format!("{id}.toml")));
        file(id).or_else(|_| file("story")).unwrap_or_default()
    }
    /// How a finished script was told. An invented story says so in its header.
    pub fn kind_of(&self, s: &Script) -> Kind {
        let kind = self.kind(s.get("kind"));
        if s.get("own") == FICTION { Kind { facts: "invented".into(), ..kind.with(Truth::Invented) } } else { kind }
    }

    pub fn find_pictures(&self, words: &str) -> Result<Vec<Picture>> {
        let source = self.pictures.as_ref().context("no plug-in for pictures is set up in studio.toml")?;
        // the same question again within a month needs no answer from outside
        let words = words.trim().to_lowercase();
        let file = self.root.join(".cache/pictures").join(format!("{}.json", crate::channels::slug(&words, 12)));
        let fresh = file.metadata().and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() < 30 * 86400));
        if let Some(v) = fresh.then(|| std::fs::read(&file).ok()).flatten().and_then(|b| serde_json::from_slice(&b).ok()) {
            return Ok(v);
        }
        let found = source.find(&words)?;
        std::fs::create_dir_all(self.root.join(".cache/pictures"))?;
        std::fs::write(file, serde_json::to_vec(&found)?)?;
        Ok(found)
    }
    /// Gets a picture and keeps it. The database knows who made it and why it is free. Answers its
    /// file name.
    pub fn take_picture(&self, p: &Picture) -> Result<String> {
        let name = crate::channels::slug(p.id.rsplit_once('.').map_or(p.id.as_str(), |x| x.0).trim_start_matches("File:"), 8);
        let there = self.files.list(files::PICTURES)?;
        let known = ["jpg", "png"].map(|e| format!("{name}.{e}")).into_iter().find(|f| there.iter().any(|t| t.name == files::picture(f)));
        if let Some(f) = known {
            return Ok(f);
        }
        let bytes = self.pictures.as_ref().context("no plug-in for pictures is set up in studio.toml")?.fetch(p)?;
        self.keep_picture(&name, &bytes, p)
    }
    /// Saves a picture, also one of the user.
    pub fn keep_picture(&self, name: &str, bytes: &[u8], p: &Picture) -> Result<String> {
        let kind = if bytes.starts_with(&[0xff, 0xd8]) { "jpg" } else if bytes.starts_with(b"\x89PNG") { "png" } else { "" };
        ensure!(!kind.is_empty(), "only JPEG and PNG pictures can be used");
        let file = format!("{}.{kind}", crate::channels::safe(name)?);
        self.files.write(&files::picture(&file), bytes)?;
        self.library.keep(records::PICTURES, &file, &serde_json::to_string(p)?)?;
        Ok(file)
    }
    fn picture_notes(&self) -> BTreeMap<String, Picture> {
        let all = self.library.records(records::PICTURES).unwrap_or_else(|e| { log::warn!("{e:#}"); vec![] });
        all.into_iter().filter_map(|(file, text)| Some((file, serde_json::from_str(&text).ok()?))).collect()
    }
    pub fn picture_note(&self, file: &str) -> Option<Picture> {
        self.picture_notes().remove(file)
    }

    /// Finds a free picture for every scene of an outline that asks for one.
    pub fn pictures_for(&self, outline: &str, say: &dyn Fn(&str) -> bool) -> Result<Vec<Option<Shown>>> {
        self.new_pictures_for(outline, &[], say)
    }

    /// The same for a part of a long video. "seen": the pictures of the parts before it; one of them
    /// comes again only where nothing else is found.
    pub(crate) fn new_pictures_for(&self, outline: &str, seen: &[String], say: &dyn Fn(&str) -> bool) -> Result<Vec<Option<Shown>>> {
        let wanted = wanted_pictures(outline);
        // a drawn story can do without a picture, so a doubtful one stays out
        let sure = wanted.len() * 2 < outline.split_once("\n---").map_or("", |x| x.1).split("\n\n").count();
        let mut used: Vec<String> = vec![];
        let mut out = vec![];
        for (i, w) in wanted.iter().enumerate() {
            ensure!(say(&format!("Real pictures: {} of {}", i + 1, wanted.len())), "stopped");
            // fewer words find more: "Eiffel Tower construction 1888" -> "Eiffel Tower"
            let words: Vec<&str> = w.split_whitespace().collect();
            let (mut found, mut again) = (None, None);
            // "E.P. Evans" would find every Evans there is: one word is no name of anybody
            let short = words.iter().filter(|w| years(w).is_empty() && w.chars().filter(|c| c.is_alphabetic()).count() > 2 && !w.contains('.')).count() < 2;
            let tries = if sure { vec![words.len()] } else { vec![words.len(), words.len().div_ceil(2).max(2)] };
            for n in tries.into_iter().filter(|_| !(sure && short)) {
                let hits = self.find_pictures(&words[..n.min(words.len())].join(" ")).map_err(|e| log::warn!("{w}: {e:#}")).unwrap_or_default();
                // a picture of 1900 must not stand for 1889
                // every word of the search is in the title: not only the family has the same name
                let named = |p: &Picture| crate::wording::about(w, &p.title) >= 0.99 || crate::wording::about(&words.iter().filter(|w| years(w).is_empty()).copied().collect::<Vec<_>>().join(" "), &p.title) >= 0.99;
                let (year, free) = (years(w), |p: &&Picture| !used.contains(&p.id) && (!sure || named(p)));
                let other = |p: &Picture| { let y = years(&p.title); !year.is_empty() && !y.is_empty() && y.iter().all(|y| !year.contains(y)) };
                let new = |p: &&Picture| free(p) && !seen.contains(&p.id);
                let best = hits.iter().filter(new).find(|p| years(&p.title).iter().any(|y| year.contains(y)));
                if let Some(p) = best.or(hits.iter().filter(new).find(|p| !other(p))).cloned() {
                    found = Some(p);
                    break;
                }
                again = again.or(hits.iter().filter(free).find(|p| !other(p)).cloned());
            }
            out.push(found.or(again).and_then(|p| {
                let file = self.take_picture(&p).map_err(|e| log::warn!("{e:#}")).ok()?;
                used.push(p.id.clone());
                Some(Shown { file, credit: credit(&p) })
            }));
        }
        Ok(out)
    }

    /// A search found these pictures and nobody looked at them yet. In a video that is made of
    /// pictures everybody sees that; in a drawn story it has to be said.
    pub fn look_at(&self, kind: &Kind, pictures: &[Option<Shown>]) -> Vec<String> {
        let title = |s: &Shown| self.picture_note(&s.file).map_or(s.file.clone(), |p| p.title);
        pictures.iter().flatten().filter(|_| kind.play == "story").map(|s| format!("A real picture is in this story: \"{}\". Does it show what the sentences say?", title(s))).collect()
    }

    /// All pictures that are kept, the newest first.
    pub fn kept_pictures(&self) -> Vec<(String, Picture)> {
        let all = self.files.list(files::PICTURES).unwrap_or_else(|e| { log::warn!("{e:#}"); vec![] });
        let mut v: Vec<(u64, String)> = all.into_iter().filter_map(|f| Some((f.changed, f.name.rsplit_once('/')?.1.to_string()))).filter(|f| f.1.ends_with(".jpg") || f.1.ends_with(".png")).collect();
        v.sort_by(|a, b| b.cmp(a));
        let mut about = self.picture_notes();
        v.into_iter().map(|(_, f)| (about.remove(&f).unwrap_or_default(), f)).map(|(p, f)| (f, p)).collect()
    }

    /// One moment that shows what a kind of video looks like, made from its example.
    pub fn kind_sample(&self, kind: &Kind, style: &Style) -> Result<(Storyboard, f32)> {
        let show = self.kept_pictures().into_iter().last().map(|(file, p)| Shown { credit: credit(&p), file });
        let pictures: Vec<Option<Shown>> = wanted_pictures(&kind.example).iter().map(|_| show.clone()).collect();
        let mut s = self.stage_as(kind, &kind.example, &Channel::default(), &[], &pictures)?;
        s.cast = self.shared_cast();
        // no voice is needed for a picture: every word takes a third of a second
        let lines: Vec<LineTiming> = s.scenes.iter().flat_map(|x| &x.lines).map(|l| {
            let n = l.words.len();
            LineTiming { duration: n as f32 * 0.34 + 0.2, words: (0..n).map(|i| (i as f32 * 0.34, i as f32 * 0.34 + 0.3)).collect(), ..Default::default() }
        }).collect();
        let b = compile(&s, &lines, style);
        // the second person has just started to talk
        let talk = |n: usize| b.scenes.iter().find_map(|x| x.said.iter().filter(|l| !l.who.is_empty()).nth(n).map(|l| l.start + 0.8));
        let at = match kind.play.as_str() {
            "quiz" => b.scenes.iter().find(|x| x.actors.iter().any(|a| a.kind == "quiz")).map(|x| x.end - 1.2),
            // both sides, before the camera goes to one of them
            "versus" => Some(1.3),
            "chat" => talk(4),
            _ => talk(1),
        }
        .unwrap_or(2.2);
        Ok((b, at))
    }

    /// What the payment rules of the platforms say about this video.
    pub fn earning(&self, e: &Episode, seconds: f32) -> Vec<Note> {
        let mut others = vec![];
        // the chapters of a long video are videos of their own
        let parts: Vec<&String> = e.script.scenes.iter().filter_map(|x| x.args.get("chapter")).collect();
        for (_, s) in self.scripts(&e.channel.id).into_iter().filter(|s| s.0 != e.slug) {
            // a long video that shows other videos repeats them on purpose, and so does a teaser
            if s.scenes.iter().any(|x| !x.include.is_empty()) || is_teaser(&s) || parts.iter().any(|p| *p == s.get("title")) {
                continue;
            }
            others.push(Other { title: s.get("title").into(), words: s.narration(), kind: s.get("kind").into(), style: s.get("style").into() });
        }
        let kind = self.kind_of(&e.script);
        let mut out = earning(&e.script, seconds, &kind, &others, &e.channel);
        // what somebody notices who sees the last videos one after the other
        let shared = if is_teaser(&e.script) { vec![] } else { beside(&Print::of(&e.script, &e.channel).chosen(&kind), &self.prints(&e.channel, &e.slug)) };
        const PATTERN: &str = "YouTube looks at the whole channel: does it feel repetitive after several videos in a row? Its spam policy names \"the exact same background music\" as a sign of mass production.";
        out.extend(shared.into_iter().map(|(ok, text)| Note { ok, text, why: PATTERN.into() }));
        out.sort_by_key(|n| n.ok);
        out
    }
}

/// The years that are named in a text.
fn years(t: &str) -> Vec<&str> {
    t.split(|c: char| !c.is_ascii_digit()).filter(|w| w.len() == 4 && (w.starts_with('1') || w.starts_with("20"))).collect()
}

/// "Lewis Hine, public domain"
pub fn credit(p: &Picture) -> String {
    let who: String = p.author.chars().take(48).collect();
    let free = if p.licence.is_empty() { "own picture".to_string() } else { p.licence.clone() };
    if who.trim().is_empty() { free } else { format!("{}, {free}", who.trim()) }
}

fn read(f: &Path) -> Result<Kind> {
    let mut k: Kind = toml::from_str(&std::fs::read_to_string(f)?).with_context(|| f.display().to_string())?;
    k.id = f.file_stem().and_then(|n| n.to_str()).unwrap_or("").to_string();
    // packs/kinds/story.toml -> packs/tales/story.toml; a way without this file only tells what is true
    let tale = f.parent().and_then(Path::parent).map(|packs| packs.join("tales").join(format!("{}.toml", k.id)));
    if let Some(t) = tale.filter(|t| t.exists()) {
        k.tale = Some(Box::new(invented(&k, &t)?));
    }
    Ok(k)
}

/// What is different when the story is invented; everything else stays as in the way of telling.
#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Tale {
    about: String,
    hint: String,
    topics: Vec<String>,
    shapes: Vec<String>,
    system: String,
    rules: String,
    example: String,
}

fn invented(k: &Kind, f: &Path) -> Result<Kind> {
    let t: Tale = toml::from_str(&std::fs::read_to_string(f)?).with_context(|| f.display().to_string())?;
    Ok(Kind { facts: "invented".into(), about: t.about, hint: t.hint, topics: t.topics, shapes: t.shapes, system: t.system, rules: t.rules, example: t.example, ..k.clone() })
}
