//! Channels, their videos and the styles, as folders and small text files:
//!   channels/<id>/channel.toml   channels/<id>/videos/<slug>.vs
//!   packs/styles/<id>.toml
use crate::Studio;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use studio_domain::channel::Channel;
use studio_domain::script::{self, Script};
use studio_domain::style::Style;

/// Names of folders and files come from outside: letters, digits and '-' only.
pub fn safe(id: &str) -> Result<&str> {
    let ok = !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok { Ok(id) } else { bail!("'{id}' is not a valid name") }
}

/// "The CIA's Spy Cat!" -> "cia-s-spy-cat"
pub fn slug(t: &str, words: usize) -> String {
    let s: String = t.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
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
    fn channel_dir(&self, id: &str) -> Result<PathBuf> {
        Ok(self.root.join("channels").join(safe(id)?))
    }
    pub(crate) fn read_channel(&self, dir: &Path) -> Result<Channel> {
        let mut c: Channel = toml::from_str(&std::fs::read_to_string(dir.join("channel.toml"))?).with_context(|| dir.join("channel.toml").display().to_string())?;
        c.id = dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        // a style that was deleted for good
        let there = |s: &str| self.root.join("packs/styles").join(format!("{s}.toml")).exists();
        c.keep_looks(there);
        if !there(&c.style) {
            c.style = Style::default().id;
        }
        Ok(c)
    }
    pub fn channel(&self, id: &str) -> Result<Channel> {
        self.read_channel(&self.channel_dir(id)?)
    }
    pub fn channels(&self) -> Vec<Channel> {
        let dirs = std::fs::read_dir(self.root.join("channels")).into_iter().flatten().flatten();
        let mut v: Vec<Channel> = dirs.filter_map(|d| self.read_channel(&d.path()).ok()).collect();
        v.sort_by(|a, b| (a.name.to_lowercase(), &a.id).cmp(&(b.name.to_lowercase(), &b.id)));
        v
    }
    /// Saves a channel; a new one gets its id from its name.
    pub fn save_channel(&self, mut c: Channel) -> Result<Channel> {
        if c.name.trim().is_empty() {
            bail!("a channel needs a name");
        }
        if c.id.is_empty() {
            let base = slug(&c.name, 4);
            // pages of the studio have these addresses
            let taken = |i: &String| ["new", "settings", "plug-ins"].contains(&i.as_str()) || self.root.join("channels").join(i).exists();
            c.id = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|i| !taken(i)).unwrap_or(base);
        }
        let dir = self.channel_dir(&c.id)?;
        std::fs::create_dir_all(dir.join("videos"))?;
        save(&dir.join("channel.toml"), &toml::to_string_pretty(&Channel { id: String::new(), ..c.clone() })?)?;
        Ok(c)
    }

    pub fn video_file(&self, channel: &str, slug: &str) -> Result<PathBuf> {
        Ok(self.channel_dir(channel)?.join("videos").join(format!("{}.vs", safe(slug)?)))
    }
    /// The videos of a channel, the one changed last first.
    pub fn videos(&self, channel: &str) -> Result<Vec<String>> {
        let dir = self.channel_dir(channel)?.join("videos");
        let mut v: Vec<(std::time::SystemTime, String)> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|e| e == "vs"))
            .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path().file_stem()?.to_str()?.to_string())))
            .collect();
        v.sort_by(|a, b| b.cmp(a));
        Ok(v.into_iter().map(|x| x.1).collect())
    }
    pub fn read_script(&self, channel: &str, slug: &str) -> Result<Script> {
        script::parse(&std::fs::read_to_string(self.video_file(channel, slug)?).with_context(|| format!("there is no video '{slug}'"))?)
    }
    pub fn save_script(&self, channel: &str, slug: &str, s: &Script) -> Result<()> {
        // the page saves when it opens, to get the plan: a file that says the same already stays
        // as somebody wrote it
        if self.read_script(channel, slug).is_ok_and(|old| old == *s) {
            return Ok(());
        }
        save(&self.video_file(channel, slug)?, &script::print(s))
    }
    /// A file name no video of the channel has yet.
    pub fn free_slug(&self, channel: &str, title: &str) -> Result<String> {
        let base = slug(title, 5);
        for n in 1.. {
            let s = if n == 1 { base.clone() } else { format!("{base}-{n}") };
            if !self.video_file(channel, &s)?.exists() {
                return Ok(s);
            }
        }
        Ok(base)
    }

    /// All styles; the ones that come with the studio first.
    pub fn styles(&self) -> Vec<Style> {
        let files = std::fs::read_dir(self.root.join("packs/styles")).into_iter().flatten().flatten().map(|f| f.path());
        let mut v: Vec<Style> = files.filter(|f| f.extension().is_some_and(|e| e == "toml")).filter_map(|f| self.read_style(&f).map_err(|e| eprintln!("{e:#}")).ok()).collect();
        const ORDER: [&str; 18] = [
            "sticker", "toy3d", "doodle", "modern", "comic", "chalk", "film", "blueprint", "pixel", "clay", "papercut", "watercolour", "whiteboard", "neon", "noir", "shadow", "engraving", "documentary",
        ];
        v.sort_by_key(|s| (ORDER.iter().position(|o| *o == s.id).unwrap_or(ORDER.len()), s.name.to_lowercase()));
        v
    }
    fn read_style(&self, f: &Path) -> Result<Style> {
        let mut s: Style = toml::from_str(&std::fs::read_to_string(f)?).with_context(|| f.display().to_string())?;
        s.id = f.file_stem().and_then(|n| n.to_str()).unwrap_or("").to_string();
        Ok(s)
    }
    /// The style with this name, or the normal one.
    pub fn style(&self, id: &str) -> Style {
        safe(id).ok().and_then(|id| self.read_style(&self.root.join("packs/styles").join(format!("{id}.toml"))).ok()).unwrap_or_default()
    }
    /// Saves a style of the user; the ones that come with the studio stay as they are.
    pub fn save_style(&self, mut s: Style) -> Result<Style> {
        if !s.id.starts_with("my-") {
            let base = format!("my-{}", slug(&s.name, 3));
            s.id = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|i| !self.root.join("packs/styles").join(format!("{i}.toml")).exists()).unwrap_or(base);
        }
        save(&self.root.join("packs/styles").join(format!("{}.toml", safe(&s.id)?)), &toml::to_string_pretty(&s)?)?;
        Ok(s)
    }
}
