//! Channels, their videos and the looks. Channels and videos are in the database, which everybody
//! shares; the looks that come with the studio are small text files: packs/styles/<id>.toml
use crate::Studio;
use crate::kinds::WAYS;
use crate::topics::STUDIO;
use anyhow::{Context, Result, bail, ensure};
use std::path::{Path, PathBuf};
use studio_domain::channel::Channel;
use studio_domain::files;
use studio_domain::library::{OTHERS, Topic, Written, records};
use studio_domain::script::{self, Script};
use studio_domain::style::Style;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Names of folders and files come from outside: letters, digits and '-' only.
pub fn safe(id: &str) -> Result<&str> {
    let ok = !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok { Ok(id) } else { bail!("'{id}' is not a valid name") }
}

/// "The CIA's Spy Cat!" -> "cia-s-spy-cat"
pub fn slug(t: &str, words: usize) -> String {
    // letters without their accents: "Phi vụ đầu tư" -> "phi-vu-dau-tu"
    let s: String = t.to_lowercase().nfd().filter(|c| !is_combining_mark(*c)).map(|c| if c == 'đ' { 'd' } else { c }).map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let all: Vec<&str> = s.split('-').filter(|p| !p.is_empty()).collect();
    let good: Vec<&str> = all.iter().copied().filter(|p| !["the", "a", "an", "of", "why", "how", "s", "in", "on", "is", "was", "and", "to"].contains(p)).take(words).collect();
    let v = if good.is_empty() { all.into_iter().take(words).collect() } else { good };
    if v.is_empty() { "video".into() } else { v.join("-").chars().take(60).collect::<String>().trim_matches('-').to_string() }
}

/// Writes a file in one step, so a crash never leaves half of it.
pub fn save(file: &Path, text: &str) -> Result<()> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = file.with_extension("part");
    std::fs::write(&part, text)?;
    std::fs::rename(&part, file).with_context(|| file.display().to_string())
}

impl Studio {
    /// A style that was deleted for good is not the look of a channel any more.
    pub(crate) fn dressed(&self, mut c: Channel) -> Channel {
        let there = |s: &str| self.has_style(s);
        c.keep_looks(there);
        if !there(&c.style) {
            c.style = Style::default().id;
        }
        c
    }
    pub fn channel(&self, id: &str) -> Result<Channel> {
        let all = self.library.channels()?;
        let c = all.into_iter().find(|c| c.id == id).with_context(|| format!("there is no channel '{id}'"))?;
        Ok(self.dressed(c))
    }
    /// One for each way of telling, in the order of the ways.
    pub fn channels(&self) -> Vec<Channel> {
        let mut v = self.library.channels().unwrap_or_else(|e| { log::warn!("{e:#}"); vec![] });
        v.sort_by_key(|c| (WAYS.iter().position(|w| *w == c.kind).unwrap_or(WAYS.len()), c.name.to_lowercase()));
        v.into_iter().map(|c| self.dressed(c)).collect()
    }
    /// Saves a channel; a new one gets its id from its name.
    pub fn save_channel(&self, mut c: Channel) -> Result<Channel> {
        ensure!(!c.name.trim().is_empty(), "a channel needs a name");
        let kind = self.kind(&c.kind);
        c.kind = kind.id;
        let all = self.library.channels()?;
        if let Some(o) = all.iter().find(|o| o.kind == c.kind && o.id != c.id) {
            bail!("every way of telling has one channel, and \"{}\" has \"{}\" already: change that one, or choose another way", kind.name, o.name);
        }
        if c.id.is_empty() {
            let base = slug(&c.name, 4);
            // pages of the studio have these addresses
            let taken = |i: &String| ["new", "settings", "plug-ins", "history"].contains(&i.as_str()) || all.iter().any(|o| o.id == *i);
            c.id = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|i| !taken(i)).unwrap_or(base);
        }
        safe(&c.id)?;
        self.library.save_channel(&c)?;
        // whoever has a new channel wants something to begin with
        if !all.iter().any(|o| o.id == c.id) {
            let first: Vec<Topic> = kind.topics.iter().map(|t| Topic { kind: c.kind.clone(), topic: t.clone(), origin: STUDIO.into(), ..Default::default() }).collect();
            self.library.add_topics(&first)?;
        }
        Ok(c)
    }

    /// Saves a channel that tells in the way of another one from now on: that one gets the way it had.
    /// Every way keeps its one channel, and the topics stay with their way.
    pub fn swap_ways(&self, mut c: Channel) -> Result<Channel> {
        c.kind = self.kind(&c.kind).id;
        let all = self.library.channels()?;
        let was = all.iter().find(|o| o.id == c.id).context("only a channel that is there can swap its way of telling")?;
        let Some(other) = all.iter().find(|o| o.kind == c.kind && o.id != c.id) else { return self.save_channel(c) };
        ensure!(!c.name.trim().is_empty(), "a channel needs a name");
        self.library.swap_channels(&c, &Channel { kind: was.kind.clone(), ..other.clone() })?;
        Ok(c)
    }
    /// The channel for one video that is told in another way than the others; "" = as always.
    pub fn channel_as(&self, id: &str, kind: &str) -> Result<Channel> {
        let c = self.channel(id)?;
        if kind.is_empty() {
            return Ok(c);
        }
        ensure!(self.kind(kind).id == kind, "there is no way of telling '{kind}'");
        Ok(Channel { kind: kind.into(), ..c })
    }

    /// The videos of a channel, the one changed last first.
    pub fn videos(&self, channel: &str) -> Result<Vec<String>> {
        Ok(self.library.videos(channel)?.into_iter().map(|w| w.slug).collect())
    }
    /// The same with their scripts, as far as they can be read.
    pub fn scripts(&self, channel: &str) -> Vec<(String, Script)> {
        let all = self.library.videos(channel).unwrap_or_else(|e| { log::warn!("{e:#}"); vec![] });
        all.into_iter().filter_map(|w| Some((w.slug, script::parse(&w.script).ok()?))).collect()
    }
    pub fn has_video(&self, channel: &str, slug: &str) -> Result<bool> {
        Ok(self.library.video(safe(channel)?, safe(slug)?)?.is_some())
    }
    /// A video as it is written down, with its version.
    pub fn written(&self, channel: &str, slug: &str) -> Result<Written> {
        self.library.video(safe(channel)?, safe(slug)?)?.with_context(|| format!("there is no video '{slug}'"))
    }
    pub fn read_script(&self, channel: &str, slug: &str) -> Result<Script> {
        script::parse(&self.written(channel, slug)?.script)
    }
    /// Answers the version that is saved now.
    pub fn save_script(&self, channel: &str, slug: &str, s: &Script) -> Result<u64> {
        self.save_script_after(channel, slug, s, None)
    }
    /// "seen" is the version that was changed: what somebody else saved since then is not lost.
    pub fn save_script_after(&self, channel: &str, slug: &str, s: &Script, seen: Option<u64>) -> Result<u64> {
        // the page saves when it opens, to get the plan: a script that says the same already stays
        // as somebody wrote it
        if let Some(w) = self.library.video(safe(channel)?, safe(slug)?)?
            && script::parse(&w.script).is_ok_and(|old| old == *s)
        {
            return Ok(w.version);
        }
        let w = Written { channel: channel.into(), slug: slug.into(), title: s.get("title").into(), script: script::print(s), ..Default::default() };
        self.library.save_video(&w, seen)?.context(OTHERS)
    }
    /// A name no video of the channel has yet.
    pub fn free_slug(&self, channel: &str, title: &str) -> Result<String> {
        let (base, have) = (slug(title, 5), self.videos(channel)?);
        Ok((1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|s| !have.contains(s)).unwrap_or(base))
    }
    /// To the channel of another way of telling, with everything that belongs to it. It looks and
    /// sounds as before.
    pub fn move_video(&self, channel: &str, slug: &str, to: &str) -> Result<()> {
        let (from, new) = (self.channel(channel)?, self.channel(to)?);
        ensure!(!self.has_video(to, slug)?, "'{to}' has a video with this name already");
        let before = self.fingerprint(&self.open_video(channel, slug)?);
        let mut s = pinned(self.read_script(channel, slug)?, &from);
        // a script that says nothing is a told story
        if new.kind == "story" { s.meta.remove("kind") } else { s.meta.insert("kind".into(), new.kind) };
        self.save_script(channel, slug, &s)?;
        ensure!(self.library.move_video(channel, slug, to)?, "there is no video '{slug}'");
        self.films_go(&files::video(channel, slug), &files::video(to, slug))?;
        // the films show the same as before, so they are not old now
        let e = self.open_video(to, slug)?;
        if let Some(mut made) = self.note::<serde_json::Value>(&e, "made")
            && made["key"] == before
        {
            made["key"] = self.fingerprint(&e).into();
            self.keep_note(&e, "made", &made)?;
        }
        Ok(())
    }

    fn style_file(&self, id: &str) -> PathBuf {
        self.root.join("packs/styles").join(format!("{id}.toml"))
    }
    /// The looks that somebody made on the page.
    fn own_styles(&self) -> Vec<Style> {
        let all = self.library.records(records::STYLES).unwrap_or_else(|e| { log::warn!("{e:#}"); vec![] });
        all.into_iter().filter_map(|(id, text)| Some(Style { id, ..serde_json::from_str(&text).ok()? })).collect()
    }
    fn has_style(&self, id: &str) -> bool {
        safe(id).is_ok() && (self.style_file(id).exists() || self.own_styles().iter().any(|s| s.id == id))
    }
    /// All styles; the ones that come with the studio first.
    pub fn styles(&self) -> Vec<Style> {
        let files = std::fs::read_dir(self.root.join("packs/styles")).into_iter().flatten().flatten().map(|f| f.path());
        let mut v: Vec<Style> = files.filter(|f| f.extension().is_some_and(|e| e == "toml")).filter_map(|f| read_style(&f).map_err(|e| log::warn!("{e:#}")).ok()).collect();
        v.extend(self.own_styles());
        const ORDER: [&str; 22] = [
            "painted-anime", "painted-tv", "painted-comic",
            "sticker", "toy3d", "anime3d", "doodle", "modern", "comic", "chalk", "film", "blueprint", "pixel", "clay", "papercut", "watercolour", "whiteboard", "neon", "noir", "shadow", "engraving", "documentary",
        ];
        v.sort_by_key(|s| (ORDER.iter().position(|o| *o == s.id).unwrap_or(ORDER.len()), s.name.to_lowercase()));
        v
    }
    /// The style with this name, or the normal one.
    pub fn style(&self, id: &str) -> Style {
        if safe(id).is_err() {
            return Style::default();
        }
        read_style(&self.style_file(id)).ok().or_else(|| self.own_styles().into_iter().find(|s| s.id == id)).unwrap_or_default()
    }
    /// Saves a style of the user; the ones that come with the studio stay as they are.
    pub fn save_style(&self, mut s: Style) -> Result<Style> {
        if !s.id.starts_with("my-") {
            let base = format!("my-{}", slug(&s.name, 3));
            s.id = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|i| !self.has_style(i)).unwrap_or(base);
        }
        self.library.keep(records::STYLES, safe(&s.id)?, &serde_json::to_string(&s)?)?;
        Ok(s)
    }
    /// One that came with the studio is a file, one of the page is in the database.
    pub(crate) fn delete_style(&self, id: &str) -> Result<()> {
        let f = self.style_file(safe(id)?);
        if f.exists() {
            std::fs::remove_file(f)?;
        }
        self.library.forget(records::STYLES, id)
    }
}

/// The script with everything it had from its channel, so that it looks and sounds the same elsewhere.
pub(crate) fn pinned(mut s: Script, c: &Channel) -> Script {
    for (k, v) in [("voice", c.voice.clone()), ("speed", c.speed.to_string()), ("style", c.style.clone())] {
        if s.get(k).is_empty() {
            s.meta.insert(k.into(), v);
        }
    }
    s
}

/// The settings of a channel that somebody wrote as a file: example/<channel>/channel.toml
pub(crate) fn read_channel(f: &Path) -> Result<Channel> {
    toml::from_str(&std::fs::read_to_string(f)?).with_context(|| f.display().to_string())
}

fn read_style(f: &Path) -> Result<Style> {
    let mut s: Style = toml::from_str(&std::fs::read_to_string(f)?).with_context(|| f.display().to_string())?;
    s.id = f.file_stem().and_then(|n| n.to_str()).unwrap_or("").to_string();
    Ok(s)
}
