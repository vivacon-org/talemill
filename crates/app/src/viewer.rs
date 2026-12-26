//! Is it boring? Code cannot feel that, so somebody who knows nothing about the topic hears the
//! finished story, sentence by sentence, and says after each one whether they still want to
//! know what comes next. "prove" shows how far this viewer can be trusted: it hides dull
//! sentences in good stories and looks whether they are found.
use crate::{Episode, Studio};
use anyhow::{Context, Result, ensure};
use studio_domain::ports::Writer;
use studio_domain::viewer::{View, heard, read};

const SYSTEM: &str = "You are somebody on a couch who scrolls through videos on the phone. You know nothing about this topic. \
You are tired, spoiled and honest: most videos you leave after a few seconds. You only stay when you want to know what comes next, \
when something surprises you, or when you have to laugh. You are not polite and you never praise.";

/// So many sentences at once; a long video is heard in parts.
const AT_ONCE: usize = 40;

pub fn ask(all: &[String], from: usize, to: usize) -> String {
    let list = |r: &[String], n: usize| r.iter().enumerate().map(|(i, s)| format!("{}. {s}", n + i + 1)).collect::<Vec<_>>().join("\n");
    let before = &all[from.saturating_sub(AT_ONCE)..from];
    let known = if before.is_empty() { String::new() } else { format!("You heard this already:\n{}\n\n", list(before, from - before.len())) };
    format!(
        "{known}A voice tells you this video, one sentence after the other. You hear them in this order and do not know what comes.\n\n{}\n\n\
Write one line for every sentence, in this form:\nnumber | what goes through your head right then, at most 6 words | points\n\n\
Points: 3 = I laugh, or I cannot believe it. 2 = now I want to know what comes next. 1 = all right, but I would not miss it. 0 = boring, my thumb moves.\n\
A 3 is rare. Do not be kind.\n\nThen two more lines:\n\
LEAVE | the number of the sentence at which you would most likely scroll on | why, at most 10 words\n\
RETELL | the one thing you would tell a friend tomorrow, at most 12 words, or NOTHING",
        list(&all[from..to], from)
    )
}

/// Next to the video; a story that changed since then has to be heard again.
const KEPT: &str = "viewer.json";

impl Studio {
    pub fn watch(&self, e: &Episode) -> Result<View> {
        self.watch_while(e, &|| true)
    }

    /// The same, until "go_on" says no.
    pub fn watch_while(&self, e: &Episode, go_on: &dyn Fn() -> bool) -> Result<View> {
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        let all = heard(&e.script);
        ensure!(!all.is_empty(), "there is nothing to hear yet");
        let v = watch(writer.as_ref(), &all, go_on)?;
        std::fs::create_dir_all(&e.out)?;
        std::fs::write(e.out.join(KEPT), serde_json::to_string_pretty(&v)?)?;
        Ok(v)
    }

    /// What the viewer said the last time, if the story is still the same.
    pub fn watched(&self, e: &Episode) -> Option<View> {
        let v: View = serde_json::from_slice(&std::fs::read(e.out.join(KEPT)).ok()?).ok()?;
        v.felt.iter().map(|f| &f.text).eq(heard(&e.script).iter()).then_some(v)
    }
}

/// Lets somebody hear the whole story.
pub fn watch(writer: &dyn Writer, all: &[String], go_on: &dyn Fn() -> bool) -> Result<View> {
    let hear = |q: &str| writer.write_live(SYSTEM, q, &|_| go_on());
    let mut out = View::default();
    for from in (0..all.len()).step_by(AT_ONCE) {
        let to = (from + AT_ONCE).min(all.len());
        let q = ask(all, from, to);
        let v = match read(&hear(&q)?, all, from, to) {
            Some(v) => v,
            None => read(&hear(&q)?, all, from, to).ok_or_else(|| anyhow::anyhow!("the viewer did not answer in the form that was asked for"))?,
        };
        out.felt.extend(v.felt);
        out.leave = out.leave.or(v.leave);
        if out.retell.is_empty() {
            out.retell = v.retell;
        }
    }
    Ok(out)
}
