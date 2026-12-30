//! Compares writers on the same story, with code and not with another AI: how long they
//! take, how many mistakes the checks find, and how much of the text the facts do not know.
use crate::clock::Call;
use crate::Studio;
use crate::faults::find;
use crate::audience::Audience;
use crate::draft::Brief;
use crate::editor;
use crate::research::Facts;
use crate::wording::tidy;
use anyhow::Result;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::Instant;
use studio_domain::channel::Channel;
use studio_domain::kind::Kind;
use studio_domain::plan::Wish;
use studio_domain::ports::Writer;
use studio_domain::stage::sentences;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Score {
    pub writer: String,
    /// Story and scene ideas together.
    pub seconds: f32,
    pub story_seconds: f32,
    pub hint_seconds: f32,
    /// Answers it needed; every correction is one more.
    pub answers: usize,
    /// Mistakes in the very first draft, and in the text that was kept.
    pub first_mistakes: usize,
    pub mistakes: Vec<String>,
    /// Sentences that are not well told, in the first draft and in the end.
    #[serde(default)]
    pub craft: (usize, usize),
    /// Share of the first text that the facts do not know, 0 to 1.
    pub invented: f32,
    /// Share of the sentences with a usable scene idea.
    pub hints: f32,
    pub words: usize,
    /// Until the first letter, on average, and letters per second after it.
    pub first_letter: f32,
    pub speed: f32,
    pub text: String,
    pub error: String,
    pub calls: Vec<Call>,
}

impl Studio {
    /// Writes one story with this writer. The chosen writer is back in its place afterwards.
    pub fn bench(&self, name: &str, writer: Arc<dyn Writer>, idea: &str, facts: &Facts, channel: &Channel, kind: &Kind) -> Score {
        let before = self.writer.as_ref();
        self.writer.set(Some(writer));
        self.clock.take();
        let mut s = Score { writer: name.into(), ..Default::default() };
        if let Err(e) = self.bench_story(&mut s, idea, facts, channel, kind) {
            s.error = format!("{e:#}");
        }
        self.writer.set(before);
        s.calls = self.clock.take();
        s.answers = s.calls.len();
        let n = s.calls.len().max(1) as f32;
        s.first_letter = s.calls.iter().map(|c| c.first).sum::<f32>() / n;
        let writing: f32 = s.calls.iter().map(|c| c.seconds - c.first).sum();
        s.speed = s.calls.iter().map(|c| c.wrote).sum::<usize>() as f32 / writing.max(0.1);
        s
    }

    fn bench_story(&self, s: &mut Score, idea: &str, facts: &Facts, channel: &Channel, kind: &Kind) -> Result<()> {
        let start = Instant::now();
        let seen = FirstDraft::default();
        let draft = self.draft(&Brief { topic: idea, facts, wish: &Wish::default(), channel, kind, rounds: 3, before: &[] }, &seen)?;
        s.story_seconds = start.elapsed().as_secs_f32();
        let first = tidy(&seen.text());
        s.first_mistakes = find(&first, &facts.all(), kind).len();
        s.craft = (editor::craft(&first, kind).len(), editor::craft(&draft.text, kind).len());
        s.mistakes = draft.warnings;
        s.invented = draft.invented;
        let all = sentences(&draft.text);
        s.words = all.iter().map(|x| x.1.split_whitespace().count()).sum();
        if kind.play == "story" {
            let start = Instant::now();
            let h = self.hints(&draft.text, &|_| true);
            s.hint_seconds = start.elapsed().as_secs_f32();
            s.hints = h.iter().filter(|h| !h.pose.is_empty() || !h.thing.is_empty()).count() as f32 / h.len().max(1) as f32;
        }
        s.seconds = s.story_seconds + s.hint_seconds;
        s.text = draft.text;
        Ok(())
    }
}

/// Remembers the first draft: what was typed last before the second round began.
#[derive(Default)]
struct FirstDraft {
    rounds: Cell<usize>,
    latest: RefCell<String>,
    first: RefCell<Option<String>>,
}

impl FirstDraft {
    fn text(self) -> String {
        self.first.into_inner().unwrap_or_else(|| self.latest.into_inner())
    }
}

impl Audience for FirstDraft {
    fn note(&self, _: &str) -> bool {
        self.rounds.set(self.rounds.get() + 1);
        if self.rounds.get() == 2 {
            *self.first.borrow_mut() = Some(self.latest.borrow().clone());
        }
        true
    }
    fn typed(&self, text: &str) -> bool {
        *self.latest.borrow_mut() = text.to_string();
        true
    }
}

/// The scores side by side.
pub fn table(scores: &[Score]) -> String {
    let mut t = format!("{:<28}{:>8}{:>8}{:>8}{:>9}{:>9}{:>9}{:>10}{:>8}{:>10}{:>9}{:>9}\n", "writer", "total", "story", "scenes", "answers", "1st let.", "letters/s", "1st draft", "left", "invented", "hints", "craft");
    for s in scores {
        if !s.error.is_empty() {
            t += &format!("{:<28}  did not finish: {}\n", s.writer, s.error);
            continue;
        }
        t += &format!(
            "{:<28}{:>7.0}s{:>7.0}s{:>7.0}s{:>9}{:>8.1}s{:>9.0}{:>10}{:>8}{:>9.0}%{:>8.0}%{:>9}\n",
            s.writer, s.seconds, s.story_seconds, s.hint_seconds, s.answers, s.first_letter, s.speed, s.first_mistakes, s.mistakes.len(), s.invented * 100.0, s.hints * 100.0, format!("{} > {}", s.craft.0, s.craft.1)
        );
    }
    t + "\n1st draft: mistakes the checks find in the first text. left: what a person still has to look at.\ninvented: share of the first text that the facts do not know. hints: sentences with a usable scene idea.\ncraft: sentences that are not well told, in the first draft > in the end.\n"
}
