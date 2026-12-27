//! Checks a script before any time is spent on voice or pictures.
use crate::script::{Cue, Script};

#[derive(Debug, Clone)]
pub struct Finding {
    pub level: Level,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warn,
}

fn live_ids(sc: &crate::script::SceneSrc) -> impl Iterator<Item = &str> {
    crate::edit::cues(sc).filter_map(|c| match c {
        Cue::Enter { id, .. } => Some(id.as_str()),
        _ => None,
    })
}

pub fn lint(s: &Script, actors: &[String], backgrounds: &[String]) -> Vec<Finding> {
    let mut f = vec![];
    let mut add = |level, message: String| f.push(Finding { level, message });
    for key in ["title", "music"] {
        if s.get(key).is_empty() {
            add(Level::Warn, format!("header has no '{key}'"));
        }
    }
    // jokes and invented stories claim nothing, so they need no source
    if s.sources.is_empty() && !crate::truth::claims_nothing(s.get("own")) {
        // an own story is its own source; a story from the internet is not
        add(if s.get("own").is_empty() { Level::Error } else { Level::Warn }, "no 'source:' line: every video needs a source for its facts".into());
    }
    let known = |k: &str| k == "text" || s.cast.contains_key(k) || actors.iter().any(|a| a == k);
    for (name, (kind, _)) in &s.cast {
        if !known(kind) {
            add(Level::Error, format!("cast '{name}' uses unknown kind '{kind}'"));
        }
    }
    let mut first_visual = 0usize;
    let mut seen_words = 0usize;
    for (n, sc) in s.scenes.iter().enumerate() {
        if !backgrounds.contains(&sc.bg) {
            add(Level::Error, format!("scene {} (line {}): unknown background '{}'", n + 1, sc.line_no, sc.bg));
        }
        let mut live: Vec<String> = vec![];
        let mut visit = |c: &Cue, add: &mut dyn FnMut(Level, String)| match c {
            Cue::Enter { id, kind, args } => {
                for k in ["hold", "holdl"] {
                    if let Some(p) = args.get(k).filter(|p| !known(p) && *p != "0" && *p != "none") {
                        add(Level::Error, format!("scene {} (line {}): '{id}' holds unknown prop '{p}'", n + 1, sc.line_no));
                    }
                }
                if !known(kind) {
                    add(Level::Error, format!("scene {} (line {}): unknown actor '{kind}'", n + 1, sc.line_no));
                }
                if let Some(animal) = args.get("missing") {
                    add(Level::Warn, format!("scene {} (line {}): nobody has drawn a {animal} yet, so its footprints stand there; choose another animal, or add a picture of one", n + 1, sc.line_no));
                }
                if let Some(on) = args.get("on").filter(|on| !live.contains(on)) {
                    add(Level::Error, format!("scene {} (line {}): '{id}' is attached to '{on}', which is not on stage", n + 1, sc.line_no));
                }
                live.push(id.clone());
            }
            Cue::Exit { id, .. } if id != "all" && id != "text" && !live.contains(id) => {
                add(Level::Error, format!("scene {} (line {}): '-{id}' is not on stage", n + 1, sc.line_no));
            }
            Cue::Change { id, .. } if !live.contains(id) => {
                add(Level::Error, format!("scene {} (line {}): '{id}' is not on stage", n + 1, sc.line_no));
            }
            _ => {}
        };
        for c in &sc.setup {
            visit(c, &mut add);
        }
        for l in &sc.lines {
            for w in &l.words {
                for c in &w.cues {
                    visit(c, &mut add);
                }
            }
            for c in &l.tail {
                visit(c, &mut add);
            }
            if !l.who.is_empty() && s.voice_of(sc, &l.who).is_none() && !live_ids(sc).any(|i| i == l.who) {
                add(Level::Warn, format!("scene {} (line {}): '{}' speaks but is not there and has no voice; the storyteller reads it", n + 1, sc.line_no, l.who));
            }
            let n_words = l.words.len();
            if n_words > 28 {
                add(Level::Warn, format!("long line ({n_words} words): '{}...'", l.caption_text().chars().take(40).collect::<String>()));
            }
            if n == 0 && first_visual == 0 && l.words.iter().any(|w| !w.cues.is_empty()) {
                first_visual = seen_words + 1;
            }
            seen_words += n_words;
        }
    }
    let line: String = s.scenes[0].lines.first().map(|l| l.caption_text()).unwrap_or_default();
    // the hook is the first sentence
    let first: String = line.split_inclusive(['.', '!', '?']).next().unwrap_or_default().to_string();
    if first.split_whitespace().count() > 16 {
        add(Level::Warn, format!("the hook is long ({} words); aim for 14 or fewer", first.split_whitespace().count()));
    }
    f
}
