//! A writer with prepared answers.
use anyhow::{Result, anyhow, bail};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use studio_domain::ports::Writer;

/// Words by which the questions of the studio are recognised, in any order. When a prompt
/// changes so much that they are gone, only this list has to change, not every test.
pub mod ask {
    /// Which searches could find the story?
    pub const SEARCH: &str = "searches encyclopedia";
    /// Which of the articles are about the idea?
    pub const CHOOSE: &str = "which articles numbers";
    /// The narration, for the first time.
    pub const DRAFT: &str = "format title: thumb: topic:";
    /// The narration again, with a list of its mistakes.
    pub const AGAIN: &str = "last draft fix problems complete narration";
    /// Only new sentences for the wrong ones.
    pub const SMALL: &str = "last draft fix problems fits between its neighbours. do not send the whole text";
    /// Which sentences are not in the articles?
    pub const CHECK: &str = "facts narration compare every sentence";
    /// New sentences for the invented ones.
    pub const REPAIR: &str = "facts narration write a new sentence delete";
    /// Better sentences for what is true but not well told.
    pub const EDIT: &str = "facts editor of this story open | best |";
    /// Somebody hears the story for the first time.
    pub const VIEW: &str = "phone thumb leave | retell |";
    /// Another title, with survival and urgency in it.
    pub const PITCH: &str = "title thumbnail that is too weak pairs best |";
    /// Where a teaser of a long video stops, and its last words.
    pub const TEASER: &str = "make a teaser for it stop | cliff |";
    /// What does a video teach that many people watched?
    pub const LEARN: &str = "the words of the video why | step | story |";
    /// Who acts, and how?
    pub const HINTS: &str = "who: face: pose: thing:";
    /// Lines for the subtitles in another language, and the ones that were wrong once more.
    pub const TRANSLATE: &str = "translate these lines number translation";
    pub const TRANSLATE_AGAIN: &str = "translate these lines your last answer";
}

type Answer = Box<dyn Fn(&str) -> Result<String> + Send + Sync>;

struct Rule {
    words: Vec<String>,
    answers: Vec<Answer>,
    used: AtomicUsize,
}

#[derive(Default)]
pub struct ScriptedWriter {
    rules: Vec<Rule>,
    asked: Mutex<Vec<String>>,
    unexpected: Mutex<Vec<String>>,
}

impl ScriptedWriter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Does everything right: finds the articles with these names, writes this narration,
    /// and finds nothing wrong in it. A test changes one of these answers with "on".
    pub fn good(articles: &'static [&'static str], narration: &str) -> Self {
        Self::new()
            .on(ask::SEARCH, &articles.join("\n"))
            .on_question(ask::CHOOSE, move |q| {
                // "2. Emu War: a war against birds"
                let number = |a: &&str| q.lines().find(|l| l.contains(&format!(". {a}: "))).and_then(|l| l.split('.').next()).map(String::from);
                articles.iter().filter_map(number).collect::<Vec<_>>().join(", ")
            })
            .on(ask::DRAFT, narration)
            .on(ask::CHECK, "NONE")
            .on(ask::HINTS, "1 | nobody | happy | hips | none")
    }

    /// The answer to every question that has all these words; what stands in "quotes" has to be
    /// there exactly so. The rule that was added last comes first, so a test can change one
    /// answer of a writer that is good otherwise.
    pub fn on(self, words: &str, answer: &str) -> Self {
        let a = answer.to_string();
        self.on_question(words, move |_| a.clone())
    }
    /// The same, when the answer depends on the question.
    pub fn on_question(self, words: &str, answer: impl Fn(&str) -> String + Send + Sync + 'static) -> Self {
        self.rule(words, Box::new(move |q| Ok(answer(q))))
    }
    /// This question makes the writer fail.
    pub fn fails(self, words: &str, why: &str) -> Self {
        let why = why.to_string();
        self.rule(words, Box::new(move |_| Err(anyhow!("{why}"))))
    }
    /// What the rule before answers the next time. The last answer is given again and again.
    pub fn then(mut self, answer: &str) -> Self {
        let a = answer.to_string();
        if let Some(r) = self.rules.last_mut() {
            r.answers.push(Box::new(move |_| Ok(a.clone())));
        }
        self
    }
    fn rule(mut self, words: &str, a: Answer) -> Self {
        self.rules.push(Rule { words: split(words), answers: vec![a], used: AtomicUsize::new(0) });
        self
    }

    /// All questions so far that have these words; "" = all.
    pub fn asked(&self, words: &str) -> Vec<String> {
        let w = split(words);
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|q| has(q, &w)).cloned().collect()
    }
    /// The questions that no rule knows.
    pub fn unexpected(&self) -> Vec<String> {
        self.unexpected.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

fn split(words: &str) -> Vec<String> {
    let part = |(i, p): (usize, &str)| if i % 2 == 1 { vec![p.to_lowercase()] } else { p.split_whitespace().map(str::to_lowercase).collect() };
    words.split('"').enumerate().flat_map(part).collect()
}

fn has(question: &str, words: &[String]) -> bool {
    let q = question.to_lowercase();
    words.iter().all(|w| q.contains(w))
}

impl Writer for ScriptedWriter {
    fn name(&self) -> &str {
        "scripted"
    }
    fn write(&self, system: &str, prompt: &str) -> Result<String> {
        self.write_live(system, prompt, &|_| true)
    }
    fn look(&self, system: &str, prompt: &str, pictures: &[Vec<u8>], seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.write_live(system, &format!("{prompt}\n(looks at {} pictures)", pictures.len()), seen)
    }
    /// The answer grows like the one of a real writer, and stops when nobody wants more.
    fn write_live(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        let q = format!("{system}\n\n{prompt}");
        let push = |l: &Mutex<Vec<String>>| l.lock().unwrap_or_else(|e| e.into_inner()).push(q.clone());
        push(&self.asked);
        let Some(r) = self.rules.iter().rev().find(|r| has(&q, &r.words)) else {
            push(&self.unexpected);
            bail!("no prepared answer belongs to this question: {}", prompt.chars().take(300).collect::<String>());
        };
        let n = r.used.fetch_add(1, Relaxed).min(r.answers.len() - 1);
        let answer = r.answers[n](&q)?;
        let mut shown = String::new();
        for (i, c) in answer.chars().enumerate() {
            shown.push(c);
            if i % 40 == 39 && !seen(&shown) {
                bail!("stopped");
            }
        }
        if !seen(&answer) {
            bail!("stopped");
        }
        Ok(answer)
    }
}
