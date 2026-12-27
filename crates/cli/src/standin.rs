//! A writer with another one behind it: when the first cannot answer (its free limit is used
//! up, the internet is gone), the second one goes on, and the work is not lost.
use anyhow::Result;
use std::sync::Arc;
use studio_domain::ports::Writer;

pub struct StandIn {
    pub first: Arc<dyn Writer>,
    pub second: Arc<dyn Writer>,
}

impl Writer for StandIn {
    fn name(&self) -> &str {
        self.first.name()
    }
    fn rest(&self) {
        self.first.rest();
        self.second.rest();
    }
    fn stop(&self) {
        self.first.stop();
        self.second.stop();
    }
    fn write(&self, system: &str, prompt: &str) -> Result<String> {
        self.write_live(system, prompt, &|_| true)
    }
    fn write_live(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.both(seen, &|w| w.write_live(system, prompt, seen))
    }
    fn write_well(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.both(seen, &|w| w.write_well(system, prompt, seen))
    }
    fn look(&self, system: &str, prompt: &str, pictures: &[Vec<u8>], seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.both(seen, &|w| w.look(system, prompt, pictures, seen))
    }
}

impl StandIn {
    fn both(&self, seen: &dyn Fn(&str) -> bool, ask: &dyn Fn(&dyn Writer) -> Result<String>) -> Result<String> {
        match ask(self.first.as_ref()) {
            Err(e) if !format!("{e:#}").ends_with("stopped") => {
                log::warn!("{e:#} The stand-in {} goes on.", self.second.name());
                anyhow::ensure!(seen(&format!("({e:#} The stand-in {} goes on.)", self.second.name())), "stopped");
                // both failed: the first reason is the one to do something about
                ask(self.second.as_ref()).map_err(|second| if format!("{second:#}").ends_with("stopped") { second } else { e.context(format!("The stand-in writer could not help either ({second:#}). The writer says")) })
            }
            r => r,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;

    struct Says(&'static str);
    impl Writer for Says {
        fn name(&self) -> &str {
            "somebody"
        }
        fn write(&self, _: &str, _: &str) -> Result<String> {
            match self.0.strip_prefix('!') {
                Some(e) => bail!("{e}"),
                None => Ok(self.0.into()),
            }
        }
    }

    #[test]
    fn the_second_one_goes_on() {
        let ask = |a, b| StandIn { first: Arc::new(Says(a)), second: Arc::new(Says(b)) }.write("", "");
        assert_eq!(ask("mine", "other").unwrap(), "mine");
        assert_eq!(ask("!used up", "other").unwrap(), "other");
        assert_eq!(ask("!stopped", "other").unwrap_err().to_string(), "stopped", "a stop of the user is a stop");
        let e = format!("{:#}", ask("!used up", "!no model").unwrap_err());
        assert!(e.contains("no model") && e.contains("used up"), "{e}");
    }
}
