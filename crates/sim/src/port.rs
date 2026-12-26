//! The physics engine as a part of the studio.
use anyhow::{Result, bail};
use studio_domain::ports::{Teller, Told};

pub struct Lab;

impl Teller for Lab {
    fn tell(&self, idea: &str, seed: u64, used: &[String]) -> Result<Told> {
        let used: Vec<&str> = used.iter().map(String::as_str).collect();
        match crate::tell(idea, seed, &used) {
            Ok(s) => Ok(Told { outline: s.outline, faults: s.faults }),
            Err(r) if r.ideas.is_empty() => bail!("{}", r.why),
            Err(r) => bail!("{} Try: {}", r.why, r.ideas.join(" / ")),
        }
    }
    fn ideas(&self, near: &str, n: usize) -> Vec<String> {
        crate::idea::near(near, n)
    }
}
