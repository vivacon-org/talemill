//! The archive: what the user does not want to see any more, but did not delete yet.
use crate::channel::Channel;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What can be put into the archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Channels,
    Styles,
}

/// By its id: since which day ("2026-12-26") something is in the archive.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Archive {
    pub channels: BTreeMap<String, String>,
    pub styles: BTreeMap<String, String>,
}

impl Archive {
    pub fn of(&self, what: What) -> &BTreeMap<String, String> {
        match what {
            What::Channels => &self.channels,
            What::Styles => &self.styles,
        }
    }
    pub fn of_mut(&mut self, what: What) -> &mut BTreeMap<String, String> {
        match what {
            What::Channels => &mut self.channels,
            What::Styles => &mut self.styles,
        }
    }
    pub fn has(&self, what: What, id: &str) -> bool {
        self.of(what).contains_key(id)
    }
}

/// A channel or a style in the settings, and what hangs on it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    /// The day it went into the archive; empty = it is in use.
    pub since: String,
    /// The videos of the channel, or the ones in this style.
    pub videos: usize,
    /// How much room the channel takes on the disk.
    pub bytes: u64,
    /// The channel itself, for its face.
    pub channel: Option<Channel>,
    /// Channels in use whose new videos get this style: (id, name).
    pub used_by: Vec<(String, String)>,
    /// It cannot be put away: the look that stands in for every other one.
    pub stays: bool,
}
