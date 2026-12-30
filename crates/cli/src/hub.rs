//! The plug-ins that can be changed while the studio runs. They sit in slots that the
//! studio looks into for every new piece of work.
use crate::keys::Keys;
use crate::plugins::{unknown, writer};
use crate::settings::{self, Config};
use crate::setup;
use crate::standin::StandIn;
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use studio_app::clock::{Clock, Timed};
use studio_app::slot::Slot;
use studio_domain::ports::{Choice, FactSource, Library, Listener, Painter, Part, PictureSource, Plugs, Writer};

pub struct Hub {
    pub root: PathBuf,
    /// What is chosen on the page is kept here.
    db: Arc<dyn Library>,
    pub config: Mutex<Config>,
    pub clock: Arc<Clock>,
    pub listener: Slot<dyn Listener>,
    pub writer: Slot<dyn Writer>,
    pub translator: Slot<dyn Writer>,
    pub facts: Slot<dyn FactSource>,
    pub pictures: Slot<dyn PictureSource>,
    pub painter: Slot<dyn Painter>,
    /// Plug-in -> how far its download is, or why it failed.
    pub fetching: Arc<Mutex<BTreeMap<String, String>>>,
    pub keys: Keys,
    /// What the online services offer, and when they were asked.
    pub offers: Mutex<BTreeMap<String, (Instant, Vec<Choice>)>>,
}

pub const WRITERS: [&str; 7] = ["ollama", "claude", "gemini", "groq", "openrouter", "anthropic", "server"];

/// What setup.toml calls the listener that is chosen.
pub fn listener(c: &Config) -> &'static str {
    if c.whisper.model.contains("small") { setup::SMALL_LISTENER } else { setup::LISTENER }
}

/// Where Cloudflare makes a key that may only use the databases; the form is filled in already.
pub const KEYS_OF_D1: &str = "https://dash.cloudflare.com/profile/api-tokens?permissionGroupKeys=%5B%7B%22key%22%3A%22d1%22%2C%22type%22%3A%22edit%22%7D%5D&accountId=*&zoneId=all&name=Talemill";

/// The variable that may hold the key of a plug-in.
pub fn variable(id: &str) -> &'static str {
    if id == "d1" { "STUDIO_D1_KEY" } else { writer_server::service(id).map_or("STUDIO_WRITER_KEY", |s| s.variable) }
}

impl Hub {
    /// With the plug-ins that the settings name.
    pub fn new(root: &Path, c: &Config, db: Arc<dyn Library>) -> Result<Self> {
        let hub = Self {
            root: root.to_path_buf(),
            db,
            config: Mutex::new(c.clone()),
            clock: Arc::default(),
            listener: Slot::default(),
            writer: Slot::default(),
            translator: Slot::default(),
            facts: Slot::default(),
            pictures: Slot::default(),
            painter: Slot::default(),
            fetching: Arc::default(),
            keys: Keys::load(),
            offers: Mutex::default(),
        };
        for part in ["writer", "translator", "listener", "facts", "pictures", "painter"] {
            hub.fill(part, c)?;
        }
        Ok(hub)
    }

    pub fn config(&self) -> MutexGuard<'_, Config> {
        self.config.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn timed(&self, w: Option<Box<dyn Writer>>) -> Option<Arc<dyn Writer>> {
        w.map(|writer| Arc::new(Timed { writer, clock: self.clock.clone() }) as Arc<dyn Writer>)
    }

    /// Puts the plug-in that the settings name into the slot of this part.
    fn fill(&self, part: &str, c: &Config) -> Result<()> {
        match part {
            "writer" | "standin" => {
                let first = self.timed(writer(c, &self.keys, &c.plugins.writer)?);
                let second = if c.plugins.standin == c.plugins.writer { None } else { self.timed(writer(c, &self.keys, &c.plugins.standin)?) };
                self.writer.set(match (first, second) {
                    (Some(first), Some(second)) => Some(Arc::new(StandIn { first, second })),
                    (first, _) => first,
                });
                if c.plugins.translator == "same" {
                    self.translator.set(self.writer.as_ref());
                }
            }
            "translator" if c.plugins.translator == "same" => self.translator.set(self.writer.as_ref()),
            "translator" => self.translator.set(self.timed(writer(c, &self.keys, &c.plugins.translator)?)),
            "listener" => self.listener.set(match c.plugins.listener.as_str() {
                // without the model the check simply has one line less
                "whisper" => Some(c.whisper.at(&self.root)).filter(|w| w.ready()).map(|w| Arc::new(w) as _),
                "none" => None,
                x => return unknown(part, x),
            }),
            "facts" => self.facts.set(match c.plugins.facts.as_str() {
                "wikipedia" => Some(Arc::new(source_wikipedia::Wikipedia)),
                "books" => Some(Arc::new(source_wikisource::WithOldBooks(source_wikipedia::Wikipedia))),
                "review" => Some(Arc::new(self.review(source_wikipedia::Wikipedia))),
                "all" => Some(Arc::new(self.review(source_wikisource::WithOldBooks(source_wikipedia::Wikipedia)))),
                "none" => None,
                x => return unknown(part, x),
            }),
            "pictures" => self.pictures.set(match c.plugins.pictures.as_str() {
                "commons" => Some(Arc::new(pictures_commons::Commons)),
                "none" => None,
                x => return unknown(part, x),
            }),
            "painter" => self.painter.set(match c.plugins.painter.as_str() {
                // it says itself what it still needs
                "sdcpp" => Some(Arc::new(painter_sdcpp::Sdcpp::new(&self.root.join(&c.sdcpp.dir), &self.root.join(".cache/work")))),
                "none" => None,
                x => return unknown(part, x),
            }),
            _ => bail!("this part cannot be changed while the studio runs"),
        }
        Ok(())
    }

    pub fn review<S>(&self, other: S) -> source_review::WithReview<S> {
        source_review::WithReview::new(other, self.root.join(".cache/review.json"))
    }

    /// The parts that this plug-in does now get it with its new settings.
    fn refill(&self, plug: &str, c: &Config) -> Result<()> {
        for (part, by) in [("writer", &c.plugins.writer), ("standin", &c.plugins.standin), ("translator", &c.plugins.translator), ("listener", &c.plugins.listener)] {
            if by == plug {
                self.fill(part, c)?;
            }
        }
        Ok(())
    }

    fn note(&self, section: &str, name: &str, value: &str) -> Result<()> {
        settings::note(self.db.as_ref(), section, name, value)
    }
}

impl Plugs for Hub {
    fn parts(&self) -> Vec<Part> {
        self.list()
    }

    fn choose(&self, part: &str, plug: &str) -> Result<()> {
        let found = self.parts().into_iter().find(|p| p.id == part).context("there is no such part")?;
        ensure!((plug == "none" && found.optional) || found.plugs.iter().any(|p| p.id == plug), "'{plug}' cannot do this");
        let mut c = self.config().clone();
        let p = &mut c.plugins;
        *match part {
            "writer" => &mut p.writer,
            "translator" => &mut p.translator,
            "standin" => &mut p.standin,
            "facts" => &mut p.facts,
            "pictures" => &mut p.pictures,
            "listener" => &mut p.listener,
            "painter" => &mut p.painter,
            _ => bail!("there is only one plug-in for this so far"),
        } = plug.into();
        self.fill(part, &c)?;
        *self.config() = c;
        self.note("plugins", part, plug)
    }

    fn set(&self, plug: &str, field: &str, value: &str) -> Result<()> {
        let value = value.trim();
        if field == "key" {
            ensure!(plug == "server" || plug == "d1" || writer_server::service(plug).is_some(), "this plug-in has no key");
            self.keys.set(plug, value)?;
            self.offers.lock().unwrap_or_else(|e| e.into_inner()).remove(plug);
            // a writer that is at work gets the new key
            let c = self.config().clone();
            return self.refill(plug, &c);
        }
        ensure!(value.len() < 200 && !value.chars().any(char::is_control), "this value cannot be used");
        let mut c = self.config().clone();
        *match (plug, field) {
            ("ollama", "model") => &mut c.ollama.model,
            ("claude", "model") => &mut c.claude.model,
            ("server", "model") => &mut c.server.model,
            ("server", "url") => &mut c.server.url,
            ("whisper", "model") => &mut c.whisper.model,
            ("whisper", "takes") => &mut c.whisper.takes,
            (p, "model") => &mut c.online(p).context("there is no such setting")?.model,
            _ => bail!("there is no such setting"),
        } = value.into();
        ensure!(plug != "claude" || writer_claude::Claude::models().iter().any(|m| m.id == value), "Claude has no model '{value}'");
        ensure!(plug != "whisper" || self.ears(&c).iter().any(|f| f.id == field && f.options.iter().any(|o| o.id == value)), "the listener has no such choice");
        ensure!(field != "url" || value.starts_with("http://") || value.starts_with("https://"), "an address starts with http:// or https://");
        self.refill(plug, &c)?;
        *self.config() = c;
        self.note(plug, field, value)
    }

    fn test(&self, part: &str, plug: &str) -> Result<String> {
        self.trial(part, plug)
    }

    fn fetch(&self, plug: &str) -> Result<()> {
        let c = self.config().clone();
        type Job = Box<dyn FnOnce(&dyn Fn(&str)) -> Result<()> + Send>;
        let job: Job = match plug {
            "ollama" => {
                ensure!(!writer_ollama::problem(&c.ollama.model).1.is_empty(), "it is there already");
                Box::new(move |say| writer_ollama::Ollama::new(&c.ollama.model, &c.ollama.url).pull(say))
            }
            "sdcpp" => {
                let dir = self.root.join(&c.sdcpp.dir);
                // the painter first, and then what makes its people move
                let what = if !painter_sdcpp::Sdcpp::missing(&dir).is_empty() { setup::PAINTER } else { setup::MOVES };
                ensure!(what == setup::PAINTER || !painter_sdcpp::Sdcpp::missing_moves(&dir).is_empty(), "it is there already");
                let root = self.root.clone();
                Box::new(move |say| setup::get_extra(&root, what, say))
            }
            "vieneu" => {
                ensure!(!voice_vieneu::Vieneu::new(&self.root.join(&c.vieneu.dir), 1).ready(), "it is there already");
                let root = self.root.clone();
                Box::new(move |say| setup::get_extra(&root, setup::VIETNAMESE, say))
            }
            "whisper" => {
                let (root, ear, slot) = (self.root.clone(), c.whisper.at(&self.root), self.listener.clone());
                ensure!(!ear.ready(), "it is there already");
                Box::new(move |say| {
                    setup::get_extra(&root, listener(&c), say)?;
                    // it listens from now on
                    if c.plugins.listener == "whisper" {
                        slot.set(Some(Arc::new(ear)));
                    }
                    Ok(())
                })
            }
            _ => bail!("this plug-in has nothing to download"),
        };
        let (list, plug) = (self.fetching.clone(), plug.to_string());
        {
            let mut l = list.lock().unwrap_or_else(|e| e.into_inner());
            ensure!(l.get(&plug).is_none_or(|t| t.starts_with("It did not work")), "a download is running already");
            l.insert(plug.clone(), "starting".into());
        }
        std::thread::spawn(move || {
            let put = |t: Option<String>| {
                let mut l = list.lock().unwrap_or_else(|e| e.into_inner());
                match t {
                    Some(t) => l.insert(plug.clone(), t),
                    None => l.remove(&plug),
                };
            };
            let r = job(&|t| put(Some(t.into())));
            put(r.err().map(|e| format!("It did not work: {e:#}")));
        });
        Ok(())
    }
}
