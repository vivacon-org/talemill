//! What the studio found out about a video: from which script its films were made, what a person
//! should check, whether somebody was bored. It is in the database, beside the script.
use crate::{Episode, Studio};
use anyhow::Result;
use serde::{Serialize, de::DeserializeOwned};

impl Studio {
    /// A script that is only a loose file has its notes beside its films.
    pub fn keep_note(&self, e: &Episode, name: &str, what: &impl Serialize) -> Result<()> {
        if !e.channel.id.is_empty() {
            return self.library.keep_note(&e.channel.id, &e.slug, name, &serde_json::to_string(what)?);
        }
        self.files.write(&e.file(&format!("{name}.json")), &serde_json::to_vec(what)?)
    }

    pub fn note<T: DeserializeOwned>(&self, e: &Episode, name: &str) -> Option<T> {
        if !e.channel.id.is_empty() {
            return serde_json::from_str(&self.library.note(&e.channel.id, &e.slug, name).ok()??).ok();
        }
        serde_json::from_slice(&self.files.read(&e.file(&format!("{name}.json"))).ok()??).ok()
    }
}
