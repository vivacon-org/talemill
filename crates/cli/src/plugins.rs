//! The composition root: builds the studio from the plug-ins that studio.toml names.
use crate::hub::{Hub, variable};
use crate::keys::Keys;
use crate::settings::{self, Config};
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::sync::Arc;
use studio_app::Studio;
use studio_app::clock::{Clock, Timed};
use studio_domain::ports::{Ledger, Voice, Writer};

pub fn unknown<T>(part: &str, x: &str) -> Result<T> {
    bail!("studio.toml: no {part} plug-in is called '{x}'")
}

/// A writer by its name in studio.toml; "ollama:model" takes another model.
pub fn writer(c: &Config, keys: &Keys, id: &str) -> Result<Option<Box<dyn Writer>>> {
    let (id, model) = id.split_once(':').map_or((id, None), |(a, b)| (a, Some(b.to_string())));
    Ok(Some(match id {
        "ollama" => Box::new(writer_ollama::Ollama::new(&model.unwrap_or(c.ollama.model.clone()), &c.ollama.url)),
        "claude" => Box::new(writer_claude::Claude::new(&model.unwrap_or(c.claude.model.clone()))),
        "server" => Box::new(writer_server::Server::new(&c.server.url, &model.unwrap_or(c.server.model.clone()), keys.get(id, variable(id)))),
        "none" => return Ok(None),
        x => {
            let Some(s) = writer_server::service(x) else { return unknown("writer", x) };
            let model = model.or(c.clone().online(x).map(|o| o.model.clone())).unwrap_or_default();
            Box::new(writer_server::Server::at(s, &model, keys.get(x, s.variable)))
        }
    }))
}

/// A writer that is not the chosen one, for comparing: "ollama:qwen3.5:9b", "claude:haiku".
pub fn other_writer(root: &Path, id: &str, clock: Arc<Clock>) -> Result<Arc<dyn Writer>> {
    let writer = writer(&settings::read(root)?, &Keys::load(), id)?.context("'none' writes nothing")?;
    Ok(Arc::new(Timed { writer, clock }))
}

fn encoder(c: &Config) -> Result<Arc<encoder_ffmpeg::Ffmpeg>> {
    let v = &c.video;
    match c.plugins.encoder.as_str() {
        "ffmpeg" => Ok(Arc::new(encoder_ffmpeg::Ffmpeg::new(&v.codec, &v.preset, v.quality)?)),
        x => unknown("encoder", x),
    }
}

fn voice(root: &Path, c: &Config) -> Result<Box<dyn Voice>> {
    match c.plugins.voice.as_str() {
        "kokoro" => Ok(Box::new(voice_kokoro::Kokoro::load(&root.join(&c.kokoro.dir), c.kokoro.threads)?)),
        x => unknown("voice", x),
    }
}

/// The studio with its memory, for the page. A command needs none, so it also works without.
pub fn open_studio(root: &Path) -> Result<Studio> {
    let c = settings::read(root)?;
    let ledger: Option<Arc<dyn Ledger>> = match c.plugins.ledger.as_str() {
        "sqlite" => Some(Arc::new(ledger_sqlite::Sqlite::open(&root.join(&c.sqlite.file))?)),
        "none" => None,
        x => return unknown("ledger", x),
    };
    Ok(Studio { ledger, ..studio(root)? })
}

pub fn studio(root: &Path) -> Result<Studio> {
    let c = settings::read(root)?;
    let (encoder, mixer, hub) = (encoder(&c)?, Arc::new(studio_audio::Mixer::load(&root.join("assets"))?), Hub::new(root, &c)?);
    Ok(Studio {
        fps: c.video.fps,
        voice: voice(root, &c)?,
        listener: hub.listener.clone(),
        writer: hub.writer.clone(),
        translator: hub.translator.clone(),
        facts: hub.facts.clone(),
        pictures: hub.pictures.clone(),
        clock: hub.clock.clone(),
        teller: Some(Arc::new(studio_sim::Lab)),
        plugs: Box::new(hub),
        artist: Box::new(studio_art3d::Both::new(studio_art::Theatre::load(root)?, root)?),
        mixer: mixer.clone(),
        sounds: mixer,
        encoder: encoder.clone(),
        images: encoder.clone(),
        meter: encoder,
        ledger: None,
        root: root.to_path_buf(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::WRITERS;

    #[test]
    fn a_writer_can_be_named_with_its_model() {
        let (mut c, keys) = (Config::default(), Keys::at("/nowhere/keys.toml".into()));
        let name = |c: &Config, id: &str| writer(c, &keys, id).unwrap().unwrap().name().to_string();
        assert_eq!(name(&c, "ollama:qwen3.5:9b"), "qwen3.5:9b");
        assert_eq!(name(&c, "claude"), "sonnet");
        assert_eq!(name(&c, "gemini"), "Gemini");
        assert_eq!(name(&c, "openrouter:z-ai/glm-5.3:free"), "z-ai/glm-5.3:free");
        c.groq.model = "qwen/qwen3.8-27b".into();
        assert_eq!(name(&c, "groq"), "qwen/qwen3.8-27b");
        assert!(writer(&c, &keys, "none").unwrap().is_none());
        assert!(writer(&c, &keys, "gpt").is_err());
        // every service of the table has a place in studio.toml and on the page
        for s in &writer_server::SERVICES {
            assert!(c.online(s.id).is_some() && WRITERS.contains(&s.id), "{}", s.id);
        }
    }
}
