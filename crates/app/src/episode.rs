//! A script with everything around it: its channel, its look, its shared characters and the
//! names of its files.
use crate::Studio;
use crate::store::fnv;
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::path::Path;
use studio_domain::channel::Channel;
use studio_domain::compile::{LineTiming, compile};
use studio_domain::files;
use studio_domain::lint::{Finding, Level, lint};
use studio_domain::script::{self, Script};
use studio_domain::shots::{LOOKS, WORLD};
use studio_domain::storyboard::Storyboard;
use studio_domain::style::Style;

/// The long video that a Short brings people to.
#[derive(Debug, Clone, PartialEq)]
pub struct Full {
    pub title: String,
    /// Where it can be seen; empty = it was not posted yet.
    pub link: String,
}

/// A script, ready to be made.
pub struct Episode {
    pub slug: String,
    pub channel: Channel,
    pub style: Style,
    pub script: Script,
    /// The folder of its files, as the port "Files" knows it.
    pub place: String,
    /// It is a teaser or a chapter of this one.
    pub full: Option<Full>,
}

impl Episode {
    /// The name of one of its files.
    pub fn file(&self, name: &str) -> String {
        format!("{}/{name}", self.place)
    }
    /// The name of a film: "tall", "wide", "tall-es".
    pub fn film(&self, format: &str) -> String {
        self.file(&format!("{}-{format}.mp4", self.slug))
    }
}

impl Studio {
    /// A video of a channel.
    pub fn open_video(&self, channel: &str, slug: &str) -> Result<Episode> {
        let s = self.read_script(channel, slug).with_context(|| format!("{channel}/{slug}"))?;
        let full = Some(s.get("full")).filter(|f| !f.is_empty()).and_then(|f| self.full(channel, f));
        Ok(Episode { full, ..self.episode(slug, self.channel(channel)?, s)? })
    }

    /// None: it is not there any more.
    fn full(&self, channel: &str, slug: &str) -> Option<Full> {
        let title = self.read_script(channel, slug).ok()?.get("title").to_string();
        let posts = self.posts(channel, slug).unwrap_or_default();
        let link = posts.iter().rev().filter(|p| !p.link.is_empty()).max_by_key(|p| p.platform == "youtube").map_or(String::new(), |p| p.link.clone());
        Some(Full { title, link })
    }

    /// What somebody types: "channel/video", or a loose file.
    pub fn find(&self, name: &str) -> Result<Episode> {
        let file = Path::new(name);
        match name.split_once('/') {
            _ if file.is_file() => self.open(file),
            Some((c, v)) if !v.contains('/') && !v.ends_with(".vs") => self.open_video(c, v),
            _ => bail!("'{name}' is neither a video (channel/video) nor a file"),
        }
    }

    /// A script that is only a file: an example, a test. It belongs to no channel of the studio, but
    /// it looks as the channel.toml says that is one folder above it.
    pub fn open(&self, file: &Path) -> Result<Episode> {
        let read = |f: &Path| script::parse(&std::fs::read_to_string(f).with_context(|| f.display().to_string())?).with_context(|| f.display().to_string());
        let slug = files::plain(file.file_stem().and_then(|s| s.to_str()).unwrap_or("video"));
        self.complete(&slug, self.near(file), read(file)?, &|name| read(&file.with_file_name(format!("{name}.vs"))))
    }

    /// The settings that lie one folder above a loose file, or the normal ones.
    pub fn near(&self, file: &Path) -> Channel {
        let c = file.parent().and_then(Path::parent).and_then(|d| crate::channels::read_channel(&d.join("channel.toml")).ok()).unwrap_or_default();
        Channel { id: String::new(), ..self.dressed(c) }
    }

    /// Completes a script with what its channel and the packs know.
    pub fn episode(&self, slug: &str, channel: Channel, s: Script) -> Result<Episode> {
        let id = channel.id.clone();
        self.complete(slug, channel, s, &|name| self.read_script(&id, name))
    }

    /// A script as it is written down, with the scenes of the other videos that it shows.
    pub fn whole_script(&self, channel: &str, slug: &str) -> Result<Script> {
        let mut s = self.read_script(channel, slug)?;
        join(&mut s, &|name| self.read_script(channel, name))?;
        Ok(s)
    }

    fn complete(&self, slug: &str, channel: Channel, mut s: Script, other: &dyn Fn(&str) -> Result<Script>) -> Result<Episode> {
        join(&mut s, other)?;
        // shared characters; the script's own win
        for (name, def) in self.shared_cast() {
            s.cast.entry(name).or_insert(def);
        }
        // the voice of the channel may not speak the language of this one video
        let mut voice = channel.voice.clone();
        if s.get("voice").is_empty() && !(channel.language.is_empty() && s.get("language").is_empty()) {
            voice = Some(self.voice_for(s.get("language"), &voice, &voice)).filter(|v| !v.is_empty()).unwrap_or(voice);
        }
        for (k, v) in [("voice", voice), ("speed", channel.speed.to_string()), ("style", channel.style.clone())] {
            if s.get(k).is_empty() {
                s.meta.insert(k.into(), v);
            }
        }
        if channel.show_handle && !channel.handle.is_empty() && !s.meta.contains_key("watermark") {
            s.meta.insert("watermark".into(), channel.handle.clone());
        }
        let style = self.style(s.get("style"));
        let place = files::video(if channel.id.is_empty() { "misc" } else { &channel.id }, slug);
        Ok(Episode { slug: slug.into(), channel, style, script: s, place, full: None })
    }

    /// Changes when anything changes that can be seen or heard in the video.
    pub fn fingerprint(&self, e: &Episode) -> String {
        const ENGINE: u32 = 3;
        // characters that are not in the video, and settings of a style that
        // are not used, may change without making the video old
        let mut s = e.script.clone();
        let mut used: Vec<String> = s.scenes.iter().flat_map(|x| studio_domain::edit::cues(x).filter_map(|c| if let script::Cue::Enter { kind, .. } = c { Some(kind.clone()) } else { None }).chain(x.lines.iter().map(|l| l.who.clone()))).collect();
        for _ in 0..4 {
            let more: Vec<String> = used.iter().filter_map(|k| s.cast.get(k)).map(|x| x.0.clone()).filter(|k| !used.contains(k)).collect();
            used.extend(more);
        }
        s.cast.retain(|k, _| used.contains(k));
        let all = |s: &Style| serde_json::to_value(s).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
        let normal = all(&Style::default());
        let look: Vec<String> = all(&e.style).into_iter().filter(|(k, v)| normal.get(k) != Some(v) && !["id", "name", "about", "good_for"].contains(&k.as_str())).map(|(k, v)| format!("{k}={v}")).collect();
        format!("{:016x}", fnv(&format!("{ENGINE}|{}|{}", script::print(&s), look.join(";"))))
    }

    /// Two characters talking, to show what a style looks like.
    pub fn sample(&self, style: &Style) -> Result<Storyboard> {
        let mut s = script::parse("title: Sample\n---\n== city era=victorian\n@ major#a l face=smug pose=hips; queen#b r face=shock pose=shrug; label#t c.top text=\"THE PLAN\"\nThis is fine.\n")?;
        s.cast = self.shared_cast();
        let b = compile(&s, &[LineTiming { duration: 2.0, words: vec![(0.1, 0.6), (0.6, 1.1), (1.1, 1.9)], ..Default::default() }], style);
        Ok(self.placed(b, &Self::sample_place(style)))
    }

    /// A background with nobody on it.
    pub fn empty_place(&self, bg: &str, args: script::Args, style: &Style) -> Storyboard {
        let scenes = vec![studio_domain::storyboard::Scene { end: 9.0, bg: bg.into(), args, ..Default::default() }];
        Storyboard { duration: 9.0, scenes, style: style.clone(), ..Default::default() }
    }

    /// The characters of all packs.
    pub fn shared_cast(&self) -> BTreeMap<String, (String, script::Args)> {
        let dirs = std::fs::read_dir(self.root.join("packs")).into_iter().flatten().flatten();
        dirs.flat_map(|d| script::parse_cast(&std::fs::read_to_string(d.path().join("cast.txt")).unwrap_or_default())).collect()
    }

    pub fn lint(&self, e: &Episode) -> Vec<Finding> {
        let (a, b) = self.artist.vocabulary();
        let mut f = lint(&e.script, &a, &b);
        let look = e.script.get("style");
        if !look.is_empty() && self.style(look).id != look {
            f.push(Finding { level: Level::Warn, message: format!("there is no style '{look}', the normal one is used") });
        }
        let scenes = e.script.scenes.iter().filter_map(|s| s.args.get("tune").map(String::as_str));
        let wanted: std::collections::BTreeSet<&str> = std::iter::once(e.script.get("music")).chain(scenes).filter(|t| !t.is_empty()).collect();
        for t in wanted.into_iter().filter(|t| self.sounds.tune_file(t).is_none()) {
            f.push(Finding { level: Level::Warn, message: format!("the tune '{t}' is not in the library, another one plays") });
        }
        f
    }
}

/// Everybody of this kind who comes into the scene looks like this.
fn wear(sc: &mut script::SceneSrc, who: &str, looks: &str) {
    for c in sc.setup.iter_mut().chain(sc.lines.iter_mut().flat_map(|l| l.words.iter_mut().flat_map(|w| &mut w.cues).chain(&mut l.tail))) {
        if let script::Cue::Enter { kind, args, .. } = c && kind == who {
            args.entry(LOOKS.into()).or_insert(looks.into());
        }
    }
}

/// '<< name' puts all scenes of another video of the channel here, with its music, sources and
/// characters: that is how a long video is made.
pub(crate) fn join(s: &mut Script, other: &dyn Fn(&str) -> Result<Script>) -> Result<()> {
    let mut scenes = vec![];
    for sc in std::mem::take(&mut s.scenes) {
        if sc.include.is_empty() {
            scenes.push(sc);
            continue;
        }
        let name = sc.include.rsplit('/').next().unwrap_or("").trim();
        let mut other = other(name).with_context(|| format!("the video '{name}' that should come here"))?;
        if let Some(first) = other.scenes.first_mut() {
            first.args.insert("tune".into(), other.meta.get("music").cloned().unwrap_or_default());
            first.args.insert("chapter".into(), other.meta.get("title").cloned().unwrap_or_default());
        }
        s.sources.append(&mut other.sources);
        // every chapter has its own time and its own clothes: "you" are a baker in one and a pirate in the next
        if let Some(w) = other.meta.get(WORLD) {
            other.scenes.iter_mut().for_each(|x| { x.args.entry(WORLD.into()).or_insert(w.clone()); });
        }
        for (k, mut v) in other.cast {
            if let Some(looks) = v.1.remove(LOOKS) {
                other.scenes.iter_mut().for_each(|x| wear(x, &k, &looks));
            }
            s.cast.entry(k).or_insert(v);
        }
        scenes.extend(other.scenes.into_iter().filter(|s| s.include.is_empty()));
    }
    s.scenes = scenes;
    // the parts of one story have the same articles
    let mut named = std::collections::BTreeSet::new();
    s.sources.retain(|x| named.insert(x.clone()));
    Ok(())
}
