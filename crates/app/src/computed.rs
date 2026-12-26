//! Stories that nobody writes: the physics engine works out what happens and tells it.
use crate::Studio;
use crate::store::fnv;
use anyhow::{Context, Result};
use studio_domain::channel::{Channel, Idea};
use studio_domain::kind::Kind;

impl Studio {
    /// The story of an idea, in the format of the writer, and what is not perfect in it.
    pub fn tell(&self, idea: &str, channel: &Channel) -> Result<(String, Vec<String>)> {
        let teller = self.teller.as_ref().context("the physics engine is not built in")?;
        // no sentence twice in one channel
        let mut used = vec![];
        for slug in self.videos(&channel.id).unwrap_or_default() {
            if let Ok(s) = self.read_script(&channel.id, &slug)
                && self.kind(s.get("kind")).computed()
            {
                used.push(s.narration());
            }
        }
        // the same idea a second time is told in another way
        let t = teller.tell(idea, fnv(&idea.to_lowercase()).wrapping_add(used.len() as u64), &used)?;
        Ok((t.outline, t.faults))
    }

    /// Ideas for such a kind: the ones that work and that this channel does not have yet.
    pub(crate) fn computed_ideas(&self, kind: &Kind, have: &[String]) -> Result<Vec<Idea>> {
        let teller = self.teller.as_ref().context("the physics engine is not built in")?;
        let old = |t: &str| have.iter().any(|h| h.eq_ignore_ascii_case(t));
        // the number of ideas so far turns the list, so that asking again shows others
        let near = format!("{} {}", kind.id, have.len());
        Ok(teller.ideas(&near, 200).into_iter().filter(|t| !old(t)).take(8).map(|topic| Idea { topic, ..Default::default() }).collect())
    }
}
