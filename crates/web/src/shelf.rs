//! Worked-out storyboards, by key, in memory and in .cache/plans, so that
//! pictures and sound of a plan can be asked for at any time.
use anyhow::{Context, Result};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use studio_app::{Episode, Studio};
use studio_domain::painting::PLACE;
use studio_domain::storyboard::Storyboard;

pub struct Shelf {
    dir: PathBuf,
    near: Mutex<VecDeque<(String, Arc<Storyboard>)>>,
    /// One sound is mixed at a time; the second asker finds it ready.
    mixing: Mutex<()>,
}

impl Shelf {
    pub fn new(root: &Path) -> Self {
        let dir = root.join(".cache/plans");
        let _ = std::fs::create_dir_all(&dir);
        // a new version of the program may draw and time things differently
        let now = std::env::current_exe().and_then(|e| e.metadata()?.modified()).map(|t| format!("{t:?}")).unwrap_or_default();
        let mark = dir.join("made-by");
        if std::fs::read_to_string(&mark).ok().as_deref() != Some(&now) {
            for (d, k) in [(&dir, "wav"), (&dir, "json"), (&root.join(".cache/posters"), "jpg")] {
                prune(d, k, 0);
            }
            let _ = std::fs::write(&mark, now);
        }
        prune(&dir, "wav", 12);
        prune(&dir, "json", 200);
        // spoken sentences; about 0.2 MB each, and quickly spoken again
        for k in ["wav", "json"] {
            prune(&root.join(".cache/voice"), k, 5000);
        }
        Self { dir, near: Mutex::default(), mixing: Mutex::new(()) }
    }

    fn file(&self, key: &str, kind: &str) -> Result<PathBuf> {
        anyhow::ensure!(key.len() == 16 && key.chars().all(|c| c.is_ascii_hexdigit()), "wrong key");
        Ok(self.dir.join(format!("{key}.{kind}")))
    }

    /// The storyboard of a video; worked out when it is new.
    pub fn plan(&self, studio: &Studio, e: &Episode) -> Result<(String, Arc<Storyboard>)> {
        let key = studio.fingerprint(e);
        // two videos with the same words share a plan, but not their painted pictures
        if let Ok(b) = self.get(&key).and_then(|b| { anyhow::ensure!(b.meta.get(PLACE).is_none_or(|p| *p == e.place)); Ok(b) }) {
            return Ok((key, b));
        }
        let b = Arc::new(studio.board(e)?);
        std::fs::write(self.file(&key, "json")?, serde_json::to_vec(&*b)?)?;
        self.keep(&key, &b);
        Ok((key, b))
    }

    pub fn get(&self, key: &str) -> Result<Arc<Storyboard>> {
        if let Some(x) = self.near.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|x| x.0 == key) {
            return Ok(x.1.clone());
        }
        let raw = std::fs::read(self.file(key, "json")?).context("this preview is too old; change something or reload the page")?;
        let b: Arc<Storyboard> = Arc::new(serde_json::from_slice(&raw)?);
        self.keep(key, &b);
        Ok(b)
    }

    fn keep(&self, key: &str, b: &Arc<Storyboard>) {
        let mut near = self.near.lock().unwrap_or_else(|e| e.into_inner());
        near.push_front((key.to_string(), b.clone()));
        near.truncate(24);
    }

    pub fn sound(&self, studio: &Studio, key: &str) -> Result<PathBuf> {
        let wav = self.file(key, "wav")?;
        let _one = self.mixing.lock().unwrap_or_else(|e| e.into_inner());
        if !wav.exists() {
            let b = self.get(key)?;
            let part = self.dir.join(format!("{key}.part.wav"));
            studio.sound_to(&b, &part)?;
            std::fs::rename(&part, &wav)?;
            prune(&self.dir, "wav", 12);
        }
        Ok(wav)
    }
}

/// Keeps the newest files of a kind.
pub fn prune(dir: &Path, kind: &str, keep: usize) {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == kind))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    v.sort_by(|a, b| b.cmp(a));
    for (_, f) in v.into_iter().skip(keep) {
        let _ = std::fs::remove_file(f);
    }
}
