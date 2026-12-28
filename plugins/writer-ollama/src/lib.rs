//! Plug-in: writes text with a free model that runs on this computer (Ollama).
use anyhow::{Context, Result, bail};
use base64::{Engine, prelude::BASE64_STANDARD as STANDARD};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use studio_domain::ports::{Choice, Writer};

/// Models that write well enough for the studio: name, title, what to expect, size in GB.
/// "studio bench" measures them; docs/WRITERS.md has the numbers.
const GOOD: &[(&str, &str, &str, f32)] = &[
    ("studio-writer", "Gemma 4 12B", "came with the studio; the best free one", 7.2),
    ("gemma4:12b-nvfp4", "Gemma 4 12B for Apple chips", "about a quarter faster, invents more", 7.7),
];

/// Only the chip of a Mac can run it.
pub fn for_a_mac(model: &str) -> bool {
    model.ends_with("-nvfp4")
}

/// The models on this computer, read from the disk: Ollama need not run for it.
pub fn installed() -> Vec<String> {
    let own = std::env::var_os("OLLAMA_MODELS").map(PathBuf::from);
    on_disk(&own.unwrap_or_else(|| std::env::home_dir().unwrap_or_default().join(".ollama/models")))
}

fn on_disk(models: &Path) -> Vec<String> {
    let list = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok()).filter(|n| !n.starts_with('.')).collect::<Vec<_>>();
    let mut v = vec![];
    // Ollama 0.40 has two places: the old one, and a new one for what was made here
    for shelf in ["manifests/registry.ollama.ai/library", "manifests-v2/ollama.com/library"].map(|p| models.join(p)) {
        for m in list(&shelf) {
            v.extend(list(&shelf.join(&m)).into_iter().map(|t| if t == "latest" { m.clone() } else { format!("{m}:{t}") }));
        }
    }
    v.sort();
    v.dedup();
    v
}

/// To choose from: the good ones, and whatever else is there.
pub fn models() -> Vec<Choice> {
    let have = installed();
    let good = GOOD.iter().filter(|g| cfg!(target_os = "macos") || !for_a_mac(g.0)).map(|(id, title, about, gb)| {
        let about = if have.iter().any(|h| h == id) { about.to_string() } else { format!("{about}; {gb:.0} GB to download") };
        Choice { id: id.to_string(), title: title.to_string(), about, ..Default::default() }
    });
    let more = have.iter().filter(|h| !GOOD.iter().any(|g| g.0 == h.as_str())).map(|h| Choice { id: h.clone(), title: h.clone(), about: "yours".into(), ..Default::default() });
    good.chain(more).collect()
}

/// (what is missing, what the button to get it says); both empty = ready.
pub fn problem(model: &str) -> (String, String) {
    let there = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).chain(["/opt/homebrew/bin".into(), "/usr/local/bin".into()]).any(|d| d.join(format!("ollama{}", std::env::consts::EXE_SUFFIX)).is_file());
    let id = model.strip_suffix(":latest").unwrap_or(model);
    if !there {
        ("Ollama is not installed on this computer. Get it at ollama.com.".into(), String::new())
    } else if installed().iter().any(|m| m == id) {
        Default::default()
    } else if id == "studio-writer" {
        ("The writer is not set up yet: run ./run.sh setup once.".into(), String::new())
    } else {
        let gb = GOOD.iter().find(|g| g.0 == id).map_or(String::new(), |g| format!(", {:.0} GB", g.3));
        ("This model is not on this computer yet.".into(), format!("Download{gb}"))
    }
}

pub struct Ollama {
    model: String,
    url: String,
    /// The server, when this program had to start it; stopped at the end.
    server: Mutex<Option<Child>>,
}

impl Ollama {
    pub fn new(model: &str, url: &str) -> Self {
        Self { model: model.into(), url: url.trim_end_matches('/').into(), server: Mutex::new(None) }
    }

    fn awake(&self) -> bool {
        ureq::get(format!("{}/api/version", self.url)).config().timeout_global(Some(Duration::from_secs(2))).build().call().is_ok()
    }

    fn start(&self) -> Result<()> {
        if self.awake() {
            return Ok(());
        }
        let child = Command::new("ollama")
            .arg("serve")
            // it would keep every conversation on the disk for a day, up to a tenth of the disk; the
            // studio never goes back to one, and what is in the memory is as fast without that
            .env("OLLAMA_KV_CACHE_DISK_SIZE", "0")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("Ollama is not installed: ollama.com")?;
        *self.server.lock().unwrap() = Some(child);
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(250));
            if self.awake() {
                return Ok(());
            }
        }
        bail!("Ollama did not start")
    }

    /// Downloads the model; "say" hears how far it is.
    pub fn pull(&self, say: &dyn Fn(&str)) -> Result<()> {
        self.start()?;
        let mut r = ureq::post(format!("{}/api/pull", self.url)).config().http_status_as_error(false).build().send_json(json!({ "model": self.model, "stream": true }))?;
        let mut done = false;
        for line in BufReader::new(r.body_mut().as_reader()).lines() {
            let v: Value = serde_json::from_str(&line?)?;
            if let Some(e) = v["error"].as_str() {
                bail!("{e}");
            }
            done = v["status"] == "success";
            match (v["completed"].as_f64(), v["total"].as_f64().filter(|t| *t > 1e8)) {
                (Some(c), Some(t)) => say(&format!("{:.0}% of {:.1} GB", c / t * 100.0, t / 1e9)),
                _ if !done => say("almost there"),
                _ => {}
            }
        }
        if done { Ok(()) } else { bail!("the download ended too early; try again, it goes on where it stopped") }
    }

    /// Gives a model file to Ollama under the name of this writer; false = it was there.
    /// Starts Ollama for this when it does not run.
    pub fn install(&self, file: &Path) -> Result<bool> {
        self.start()?;
        let have: Value = ureq::get(format!("{}/api/tags", self.url)).call()?.body_mut().read_json()?;
        let known = |m: &Value| m["name"].as_str().is_some_and(|n| n.split(':').next() == Some(self.model.as_str()));
        if have["models"].as_array().is_some_and(|m| m.iter().any(known)) {
            return Ok(false);
        }
        let list = file.with_file_name("Modelfile");
        std::fs::write(&list, format!("FROM {}\n", file.display()))?;
        let o = Command::new("ollama").args(["create", &self.model, "-f"]).arg(&list).env("OLLAMA_HOST", &self.url).output()?;
        if !o.status.success() {
            bail!("Ollama did not take the writer: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("no reason given"));
        }
        Ok(true)
    }
}

impl Drop for Ollama {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Writer for Ollama {
    /// Ollama itself waits five minutes, and just then the painter needs the memory.
    fn rest(&self) {
        if self.awake() {
            // no question and no time: the model leaves as soon as it has nothing to write
            let bye = json!({ "model": self.model, "keep_alive": 0 });
            if let Err(e) = ureq::post(format!("{}/api/generate", self.url)).config().timeout_global(Some(Duration::from_secs(5))).build().send_json(&bye) {
                log::debug!("{} stays in the memory: {e}", self.model);
            }
        }
    }

    fn stop(&self) {
        if let Some(mut c) = self.server.lock().ok().and_then(|mut s| s.take()) {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    fn name(&self) -> &str {
        &self.model
    }

    fn write(&self, system: &str, prompt: &str) -> Result<String> {
        self.write_live(system, prompt, &|_| true)
    }

    fn write_live(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.look(system, prompt, &[], seen)
    }

    fn look(&self, system: &str, prompt: &str, pictures: &[Vec<u8>], seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.start()?;
        let mut user = json!({ "role": "user", "content": prompt });
        if !pictures.is_empty() {
            user["images"] = pictures.iter().map(|p| STANDARD.encode(p)).collect();
        }
        let body = json!({
            "model": self.model,
            "stream": true,
            "think": false,
            "messages": [{ "role": "system", "content": system }, user],
            "options": { "num_ctx": 12288, "num_predict": 1600, "temperature": 0.8 },
        });
        let mut r = ureq::post(format!("{}/api/chat", self.url)).config().http_status_as_error(false).timeout_global(Some(Duration::from_secs(1500))).build().send_json(&body)?;
        let mut text = String::new();
        // one JSON object per line, each with the next few letters
        for line in BufReader::new(r.body_mut().as_reader()).lines() {
            let v: Value = serde_json::from_str(&line?)?;
            if let Some(e) = v["error"].as_str() {
                bail!("{e} (get the model as described in README, \"Set up\")");
            }
            text += v["message"]["content"].as_str().unwrap_or_default();
            // leaving here closes the connection, and the model stops
            if !seen(&text) {
                bail!("stopped");
            }
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_models_in_both_places_of_ollama() {
        let d = std::env::temp_dir().join(format!("studio-ollama-{}", std::process::id()));
        for f in ["manifests/registry.ollama.ai/library/gemma4/12b", "manifests-v2/ollama.com/library/studio-writer/latest", "manifests-v2/ollama.com/library/gemma4/12b"] {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), "{}").unwrap();
        }
        let found = on_disk(&d);
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(found, ["gemma4:12b", "studio-writer"]);
    }
}
