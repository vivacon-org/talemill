//! Gets the files that are too big for git: voice, models and music.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

#[derive(Deserialize)]
struct List {
    file: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    path: String,
    url: String,
    sha256: String,
    /// "writer": skipped with --no-writer. "painter", "moves", "vietnamese": only with
    /// --painter, --moves, --vietnamese.
    /// "small-listener": only with its button.
    #[serde(default)]
    only: String,
    /// For this kind of computer only: "macos-aarch64".
    #[serde(default)]
    on: String,
    /// It is an archive: these files of it are put beside "path".
    #[serde(default)]
    unzip: Vec<String>,
    /// How large it is; for the button that downloads it.
    #[serde(default)]
    mb: u64,
}

impl File {
    fn fits(&self) -> bool {
        self.on.is_empty() || self.on == format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
    }
    /// It is there, and it is the right one. An archive leaves a note about where its files come from.
    fn there(&self, root: &Path) -> Result<bool> {
        let to = root.join(&self.path);
        if self.unzip.is_empty() {
            return Ok(to.exists() && sum(&to)? == self.sha256);
        }
        let all = self.unzip.iter().all(|f| to.with_file_name(f).is_file());
        Ok(all && std::fs::read_to_string(to.with_extension("from")).is_ok_and(|s| s.trim() == self.sha256))
    }
    fn fetch(&self, root: &Path, say: Say) -> Result<()> {
        let to = root.join(&self.path);
        get(&self.url, &to, Some(&self.sha256), say)?;
        if !self.unzip.is_empty() {
            unpack(&to, &self.unzip)?;
            std::fs::write(to.with_extension("from"), &self.sha256)?;
            std::fs::remove_file(to)?;
        }
        Ok(())
    }
}

/// Hears how many MB are there, and of how many.
type Say<'a> = &'a dyn Fn(u64, u64);

/// Takes only the files that are wanted out of an archive, wherever they lie in it.
fn unpack(zip: &Path, wanted: &[String]) -> Result<()> {
    let mut all = zip::ZipArchive::new(std::fs::File::open(zip)?)?;
    let names: Vec<String> = all.file_names().filter_map(|n| Some(n.ok()?.to_string())).collect();
    for w in wanted {
        let name = names.iter().find(|n| n.rsplit('/').next() == Some(w)).with_context(|| format!("{w} is not in the archive"))?;
        let (mut from, to) = (all.by_name(name)?, zip.with_file_name(w));
        std::io::copy(&mut from, &mut std::fs::File::create(&to)?)?;
        #[cfg(unix)]
        std::fs::set_permissions(&to, std::os::unix::fs::PermissionsExt::from_mode(if w.contains(".txt") { 0o644 } else { 0o755 }))?;
    }
    Ok(())
}

fn list(root: &Path) -> Result<Vec<File>> {
    let list: List = toml::from_str(&std::fs::read_to_string(root.join("setup.toml"))?).context("setup.toml")?;
    Ok(list.file)
}

/// What only some people need. The painter and the Vietnamese voice come only if somebody wants them.
pub const PAINTER: &str = "painter";
pub const MOVES: &str = "moves";
pub const VIETNAMESE: &str = "vietnamese";
/// Everybody gets the first one; the second is quicker and makes more mistakes.
pub const LISTENER: &str = "listener";
pub const SMALL_LISTENER: &str = "small-listener";

fn extra(root: &Path, what: &str) -> Result<Vec<File>> {
    let all: Vec<File> = list(root)?.into_iter().filter(|f| f.only == what).collect();
    ensure!(!all.is_empty() && all.iter().all(File::fits), "there is no {what} for this kind of computer yet; it needs a Mac with an Apple chip");
    Ok(all)
}

/// How many GB it is, if it can work on this computer.
pub fn size(root: &Path, what: &str) -> Option<f32> {
    extra(root, what).ok().map(|all| all.iter().map(|f| f.mb).sum::<u64>() as f32 / 1000.0)
}

/// Gets all files of one of them.
pub fn get_extra(root: &Path, what: &str, say: &dyn Fn(&str)) -> Result<()> {
    let all = extra(root, what)?;
    let total: u64 = all.iter().map(|f| f.mb).sum();
    let mut before = 0;
    for f in &all {
        if !f.there(root)? {
            f.fetch(root, &|mb, _| say(&format!("{:.1} of {:.1} GB", (before + mb) as f32 / 1000.0, total as f32 / 1000.0)))?;
        }
        before += f.mb;
    }
    Ok(())
}

#[derive(Deserialize)]
struct Track {
    title: String,
    url: String,
}

fn sum(f: &Path) -> Result<String> {
    let mut f = std::fs::File::open(f)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Downloads next to the target and renames at the end, so that a half file
/// never looks like a whole one.
fn get(url: &str, to: &Path, sha: Option<&str>, say: Say) -> Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = to.with_extension("part");
    let mut r = ureq::get(url).header("User-Agent", "talemill/0.1 (setup)").config().timeout_connect(Some(Duration::from_secs(30))).build().call().with_context(|| url.to_string())?;
    let size: Option<u64> = r.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok());
    let mut body = r.body_mut().as_reader();
    let mut out = std::fs::File::create(&part)?;
    let mut hash = Sha256::new();
    let (mut buf, mut done, mut shown) = (vec![0u8; 1 << 20], 0u64, 0u64);
    loop {
        let n = body.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        hash.update(&buf[..n]);
        done += n as u64;
        if done - shown > 20_000_000 {
            shown = done;
            say(done / 1_000_000, size.unwrap_or(0) / 1_000_000);
        }
    }
    drop(out);
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let whole = done > 1000 && size.is_none_or(|s| s == done) && sha.is_none_or(|s| s == got);
    if !whole {
        let _ = std::fs::remove_file(&part);
    }
    ensure!(whole, "{url}: the file is incomplete or not the expected one, so it was not kept");
    std::fs::rename(part, to)?;
    Ok(())
}

/// Says on the terminal how far a large file is.
fn told(mb: u64, all: u64) {
    if mb / 200 != mb.saturating_sub(21) / 200 {
        println!("    {mb} of {all} MB");
    }
}

/// What somebody asked for besides the usual.
pub struct Wish {
    pub writer: bool,
    pub painter: bool,
    pub moves: bool,
    pub vietnamese: bool,
}

pub fn run(root: &Path, w: &Wish) -> Result<()> {
    // nobody moves without the painter
    let painter = w.painter || w.moves;
    if painter {
        extra(root, PAINTER)?;
    }
    for f in list(root)?.iter().filter(|f| match f.only.as_str() { "writer" => w.writer, PAINTER => painter, MOVES => w.moves, VIETNAMESE => w.vietnamese, SMALL_LISTENER => false, _ => true }) {
        if f.there(root)? {
            println!("have    {}", f.path);
            continue;
        }
        println!("getting {}", f.path);
        f.fetch(root, &told)?;
    }
    let music = root.join("assets/music");
    let tracks: BTreeMap<String, Track> = serde_json::from_str(&std::fs::read_to_string(music.join("catalog.json"))?)?;
    let mut lost = vec![];
    for (id, t) in &tracks {
        let to = music.join(format!("{id}.mp3"));
        if !to.exists() {
            println!("getting music: {}", t.title);
            // one missing tune is no reason to stop; the studio offers only what is there
            if let Err(e) = get(&t.url, &to, None, &told) {
                lost.push(format!("{}: {e:#}", t.title));
            }
        }
    }
    println!("music   {} of {} tracks", tracks.len() - lost.len(), tracks.len());
    for l in lost {
        println!("  missing {l}");
    }
    if w.writer {
        println!("giving the writer to Ollama (a few minutes the first time)");
        match writer_ollama::Ollama::new("studio-writer", "http://127.0.0.1:11434").install(&root.join("models/writer/gemma-4-12b-q4.gguf")) {
            Ok(new) => println!("{}   the writer", if new { "added" } else { "have " }),
            Err(e) => println!("  {e:#}\n  You can go on without it and write every story yourself, or run this again."),
        }
    }
    println!("ready");
    Ok(())
}
