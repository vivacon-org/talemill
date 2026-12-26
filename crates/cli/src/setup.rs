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
    /// "writer": skipped with --no-writer.
    #[serde(default)]
    only: String,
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
fn get(url: &str, to: &Path, sha: Option<&str>) -> Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = to.with_extension("part");
    let mut r = ureq::get(url).header("User-Agent", "video-studio/0.1 (setup)").config().timeout_connect(Some(Duration::from_secs(30))).build().call().with_context(|| url.to_string())?;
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
        if done - shown > 200_000_000 {
            shown = done;
            println!("    {} of {} MB", done / 1_000_000, size.unwrap_or(0) / 1_000_000);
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

pub fn run(root: &Path, writer: bool) -> Result<()> {
    let list: List = toml::from_str(&std::fs::read_to_string(root.join("setup.toml"))?).context("setup.toml")?;
    for f in list.file.iter().filter(|f| writer || f.only != "writer") {
        let to = root.join(&f.path);
        if to.exists() && sum(&to)? == f.sha256 {
            println!("have    {}", f.path);
            continue;
        }
        println!("getting {}", f.path);
        get(&f.url, &to, Some(&f.sha256))?;
    }
    let music = root.join("assets/music");
    let tracks: BTreeMap<String, Track> = serde_json::from_str(&std::fs::read_to_string(music.join("catalog.json"))?)?;
    let mut lost = vec![];
    for (id, t) in &tracks {
        let to = music.join(format!("{id}.mp3"));
        if !to.exists() {
            println!("getting music: {}", t.title);
            // one missing tune is no reason to stop; the studio offers only what is there
            if let Err(e) = get(&t.url, &to, None) {
                lost.push(format!("{}: {e:#}", t.title));
            }
        }
    }
    println!("music   {} of {} tracks", tracks.len() - lost.len(), tracks.len());
    for l in lost {
        println!("  missing {l}");
    }
    if writer {
        println!("giving the writer to Ollama (a few minutes the first time)");
        match writer_ollama::Ollama::new("studio-writer", "http://127.0.0.1:11434").install(&root.join("models/writer/gemma-4-12b-q4.gguf")) {
            Ok(new) => println!("{}   the writer", if new { "added" } else { "have " }),
            Err(e) => println!("  {e:#}\n  You can go on without it and write every story yourself, or run this again."),
        }
    }
    println!("ready");
    Ok(())
}
