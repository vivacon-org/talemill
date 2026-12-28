//! The composition root: builds the studio from the plug-ins that studio.toml names.
use crate::hub::{Hub, variable};
use crate::keys::Keys;
use crate::settings::{self, Config};
use crate::voices::Voices;
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::sync::Arc;
use studio_app::Studio;
use studio_app::clock::Timed;
use studio_domain::ports::{Files, Voice, Writer};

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
pub fn other_writer(s: &Studio, id: &str) -> Result<Arc<dyn Writer>> {
    let clock = s.clock.clone();
    let writer = writer(&settings::chosen(&s.root, s.library.as_ref())?, &Keys::load(), id)?.context("'none' writes nothing")?;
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
    let main: Box<dyn Voice> = match c.plugins.voice.as_str() {
        "kokoro" => Box::new(voice_kokoro::Kokoro::load(&root.join(&c.kokoro.dir), c.kokoro.threads)?),
        x => return unknown("voice", x),
    };
    // it may be missing; then it has no voices and says how to get them
    Ok(Box::new(Voices { main, vietnamese: voice_vieneu::Vieneu::new(&root.join(&c.vieneu.dir), c.vieneu.threads) }))
}

/// The database: what everybody shares, and the memory of the studio.
pub fn database(root: &Path, c: &Config) -> Result<Arc<ledger_sqlite::Sqlite>> {
    let file = root.join(&c.sqlite.file);
    Ok(Arc::new(match c.plugins.ledger.as_str() {
        "sqlite" => ledger_sqlite::Sqlite::open(&file)?,
        // the file is then the copy on this computer
        "d1" => ledger_d1::open(d1(c, &Keys::load()), &file)?,
        x => return unknown("database", x),
    }))
}

/// Where the database at Cloudflare is, with the key of this computer.
pub fn d1(c: &Config, keys: &Keys) -> ledger_d1::Place {
    ledger_d1::Place { account: c.d1.account.clone(), database: c.d1.database.clone(), key: keys.get("d1", variable("d1")).unwrap_or_default(), every: c.d1.every }
}

/// Where films and real pictures are kept. A bucket of S3 or R2 would be one line more (docs/FILES.md).
pub fn files(root: &Path, c: &Config) -> Result<Arc<dyn Files>> {
    match c.plugins.files.as_str() {
        // without the "." the paths are easier to read
        "folder" if c.folder.dir == "." => Ok(Arc::new(files_folder::Folder::new(root.to_path_buf()))),
        "folder" => Ok(Arc::new(files_folder::Folder::new(root.join(&c.folder.dir)))),
        x => unknown("files", x),
    }
}

pub fn studio(root: &Path) -> Result<Studio> {
    // the file says where the database is, the database what was chosen on the page
    let c = settings::read(root)?;
    let db = database(root, &c)?;
    // a copy that cannot be made is no reason to stay closed
    if let Err(e) = db.copy_of_today(&root.join("data/backups")) {
        log::warn!("No copy of the database today: {e:#}");
    }
    let c = settings::chosen(root, db.as_ref())?;
    let files = files(root, &c)?;
    let (encoder, mixer, hub) = (encoder(&c)?, Arc::new(studio_audio::Mixer::load(&root.join("assets"))?), Hub::new(root, &c, db.clone())?);
    Ok(Studio {
        fps: c.video.fps,
        voice: voice(root, &c)?,
        listener: hub.listener.clone(),
        writer: hub.writer.clone(),
        translator: hub.translator.clone(),
        facts: hub.facts.clone(),
        pictures: hub.pictures.clone(),
        clock: hub.clock.clone(),
        painter: hub.painter.clone(),
        teller: Some(Arc::new(studio_sim::Lab)),
        plugs: Box::new(hub),
        artist: Box::new(studio_paint::Painting::new(studio_art3d::Both::new(studio_art::Theatre::load(root)?.with_pictures(files.clone()), root)?, files.clone())),
        files,
        mixer: mixer.clone(),
        sounds: mixer,
        encoder: encoder.clone(),
        images: encoder.clone(),
        meter: encoder,
        library: db.clone(),
        ledger: Some(db),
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
