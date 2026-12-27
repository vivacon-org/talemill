//! The screenplay format (`.vs` files): a header, then scenes of narration with
//! inline cues. See docs/SCRIPT-FORMAT.md.
use anyhow::{Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Args = BTreeMap<String, String>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Script {
    pub meta: Args,
    pub sources: Vec<String>,
    /// Characters defined by this script: name -> (base kind, args).
    pub cast: BTreeMap<String, (String, Args)>,
    pub scenes: Vec<SceneSrc>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneSrc {
    /// Another video whose scenes come here ('<< name'); the rest is then empty.
    pub include: String,
    pub bg: String,
    pub args: Args,
    pub setup: Vec<Cue>,
    pub lines: Vec<Line>,
    pub line_no: usize,
}

/// One spoken line, sent to the voice as one piece.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Who says it, with a voice of their own; empty = the storyteller.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub who: String,
    /// How it is said, one of acting::MOODS; empty = as the voice says everything.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mood: String,
    pub words: Vec<Word>,
    /// Silence after the line, in seconds.
    pub pause: f32,
    /// Cues after the last word.
    pub tail: Vec<Cue>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    /// What the voice should say when it differs from the caption.
    pub say: Option<String>,
    /// The voice gives it weight.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stress: bool,
    pub cues: Vec<Cue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Cue {
    Enter { id: String, kind: String, args: Args },
    Exit { id: String, args: Args },
    Change { id: String, args: Args },
    Camera(Args),
    Sfx { name: String, args: Args },
}

impl Script {
    pub fn get(&self, key: &str) -> &str {
        self.meta.get(key).map(String::as_str).unwrap_or("")
    }
    pub fn narration(&self) -> String {
        let lines = self.scenes.iter().flat_map(|s| &s.lines);
        lines.map(Line::caption_text).collect::<Vec<_>>().join(" ")
    }
}

impl Script {
    /// The voice of the one who speaks a line, if that is not the storyteller's:
    /// what the character on stage says, or what its cast entry says.
    /// "voice=main" is a character with the storyteller's voice.
    pub fn voice_of<'a>(&'a self, scene: &'a SceneSrc, who: &'a str) -> Option<&'a str> {
        self.own_voice(scene, who).filter(|v| *v != "main")
    }
    fn own_voice<'a>(&'a self, scene: &'a SceneSrc, who: &'a str) -> Option<&'a str> {
        if who.is_empty() {
            return None;
        }
        let on_stage = crate::edit::cues(scene).find_map(|c| match c {
            Cue::Enter { id, kind, args } if id == who => Some((kind.as_str(), args.get("voice"))),
            _ => None,
        });
        let (mut kind, own) = on_stage.unwrap_or((who, None));
        if let Some(v) = own {
            return Some(v);
        }
        for _ in 0..4 {
            let (base, args) = self.cast.get(kind)?;
            if let Some(v) = args.get("voice") {
                return Some(v);
            }
            if base == kind {
                return None;
            }
            kind = base;
        }
        None
    }
}

impl Line {
    pub fn caption_text(&self) -> String {
        self.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
    }
    pub fn spoken_text(&self) -> String {
        self.words.iter().map(|w| w.say.as_deref().unwrap_or(&w.text)).collect::<Vec<_>>().join(" ")
    }
}

/// Reads a shared cast file: one 'name = kind args' per line.
pub fn parse_cast(src: &str) -> Vec<(String, (String, Args))> {
    let lines = src.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    lines
        .filter_map(|l| {
            let (name, rest) = l.split_once('=')?;
            let mut toks = tokenize(rest);
            (!toks.is_empty()).then(|| (name.trim().to_string(), (toks.remove(0), to_args(&toks))))
        })
        .collect()
}

pub fn parse(src: &str) -> Result<Script> {
    let mut s = Script::default();
    let mut in_header = true;
    for (i, raw) in src.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim();
        if line.starts_with('#') {
            continue;
        }
        if in_header {
            if line == "---" {
                in_header = false;
            } else if !line.is_empty() {
                let (k, v) = line.split_once(':').ok_or_else(|| anyhow!("line {n}: header needs 'key: value'"))?;
                let (k, v) = (k.trim(), v.trim());
                match k {
                    "source" => s.sources.push(v.to_string()),
                    "cast" => {
                        let (name, rest) = v.split_once('=').ok_or_else(|| anyhow!("line {n}: cast needs 'name = kind args'"))?;
                        let mut toks = tokenize(rest);
                        if toks.is_empty() {
                            bail!("line {n}: cast needs a kind");
                        }
                        let kind = toks.remove(0);
                        s.cast.insert(name.trim().to_string(), (kind, to_args(&toks)));
                    }
                    _ => {
                        s.meta.insert(k.to_string(), v.to_string());
                    }
                }
            }
            continue;
        }
        if let Some(name) = line.strip_prefix("<<") {
            s.scenes.push(SceneSrc { include: name.trim().to_string(), line_no: n, ..Default::default() });
            continue;
        }
        if let Some(h) = line.strip_prefix("==") {
            let mut toks = tokenize(h);
            if toks.is_empty() {
                bail!("line {n}: a scene needs a background, like '== street night'");
            }
            let bg = toks.remove(0);
            s.scenes.push(SceneSrc { bg, args: to_args(&toks), line_no: n, ..Default::default() });
            continue;
        }
        if line.is_empty() {
            // a blank line breathes a little longer
            if let Some(l) = s.scenes.last_mut().and_then(|sc| sc.lines.last_mut()) {
                l.pause = l.pause.max(BREATH);
            }
            continue;
        }
        let scene = s.scenes.last_mut().ok_or_else(|| anyhow!("line {n}: text before the first '== background' scene"))?;
        if let Some(c) = line.strip_prefix('@') {
            for part in split_cues(c) {
                // "person#a l; a face=sad": the second one changes who is there already
                let who = part.split_whitespace().next().unwrap_or("");
                let there = scene.setup.iter().any(|c| matches!(c, Cue::Enter { id, .. } if id == who));
                scene.setup.push(cue(&part, !there).map_err(|e| anyhow!("line {n}: {e}"))?);
            }
            continue;
        }
        // "<mia> No." is said by mia
        let (who, line) = match line.strip_prefix('<').and_then(|r| r.split_once('>')) {
            Some((w, rest)) if !w.trim().is_empty() && !w.trim().contains(' ') => (w.trim(), rest.trim()),
            _ => ("", line),
        };
        let mut parsed = narration(line).map_err(|e| anyhow!("line {n}: {e}"))?;
        parsed.who = who.into();
        if parsed.words.is_empty() {
            // cues or a pause on their own line belong to the line before
            match scene.lines.last_mut() {
                Some(prev) => {
                    prev.tail.extend(parsed.tail);
                    prev.pause += parsed.pause;
                }
                None => scene.setup.extend(parsed.tail),
            }
        } else {
            scene.lines.push(parsed);
        }
    }
    if s.scenes.is_empty() {
        bail!("the script has no scenes ('== background')");
    }
    Ok(s)
}

/// Silence after a line, and after a line that is followed by a blank one.
pub const PAUSE: f32 = 0.12;
pub const BREATH: f32 = 0.32;

pub fn narration(line: &str) -> Result<Line> {
    let mut out = Line { pause: PAUSE, ..Default::default() };
    let mut pending: Vec<Cue> = vec![];
    let mut rest = line.trim_start();
    // "(sad) It never came back." is said sadly
    if let Some((m, r)) = rest.strip_prefix('(').and_then(|r| r.split_once(')')).filter(|x| crate::acting::is_mood(x.0.trim())) {
        out.mood = m.trim().into();
        rest = r;
    }
    while !rest.is_empty() {
        rest = rest.trim_start();
        if let Some(r) = rest.strip_prefix('{') {
            let end = r.find('}').ok_or_else(|| anyhow!("'{{' without '}}'"))?;
            for p in split_cues(&r[..end]) {
                pending.push(cue(&p, false)?);
            }
            rest = &r[end + 1..];
        } else if let Some((secs, r)) = pause(rest) {
            out.pause = secs;
            rest = r;
        } else if !rest.is_empty() {
            let end = rest.find(|c: char| c.is_whitespace() || c == '{').unwrap_or(rest.len());
            let tok = &rest[..end];
            rest = &rest[end..];
            // ^word : the voice gives it weight
            let (stress, tok) = tok.strip_prefix('^').filter(|t| !t.is_empty()).map_or((false, tok), |t| (true, t));
            // word~spoken : show one thing, say another ('_' is a space)
            let (text, say) = match tok.split_once('~') {
                Some((a, b)) => {
                    let tail: String = b.chars().rev().take_while(|c| ".,!?;:".contains(*c)).collect::<Vec<_>>().into_iter().rev().collect();
                    (format!("{a}{tail}"), Some(b.replace('_', " ")))
                }
                None => (tok.to_string(), None),
            };
            out.words.push(Word { text, say, stress, cues: std::mem::take(&mut pending) });
        }
    }
    out.tail = pending;
    Ok(out)
}

fn pause(s: &str) -> Option<(f32, &str)> {
    let r = s.strip_prefix('(')?;
    let end = r.find(')')?;
    Some((r[..end].parse().ok()?, &r[end + 1..]))
}

fn split_cues(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut q) = (vec![], String::new(), false);
    for c in s.chars() {
        match c {
            '"' => {
                q = !q;
                cur.push(c)
            }
            ';' if !q => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// Splits on spaces and keeps "quoted text" (also after key=) together.
fn tokenize(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut q, mut any) = (vec![], String::new(), false, false);
    for c in s.chars() {
        match c {
            '"' => {
                q = !q;
                any = true;
                if q && cur.is_empty() {
                    cur.push('"')
                }
            }
            c if c.is_whitespace() && !q => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            _ => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

const SLOT_X: &[&str] = &["ll", "l", "cl", "c", "cr", "r", "rr"];

pub fn is_slot(t: &str) -> bool {
    let x = t.split('.').next().unwrap_or("");
    SLOT_X.contains(&x) || (t.contains(',') && t.split(',').all(|p| p.parse::<f32>().is_ok()))
}

fn to_args(toks: &[String]) -> Args {
    let mut a = Args::new();
    for t in toks {
        if let Some(txt) = t.strip_prefix('"') {
            a.insert("text".into(), txt.into());
        } else if let Some(slot) = t.strip_prefix('>') {
            a.insert("to".into(), slot.into());
        } else if let Some((k, v)) = t.split_once('=') {
            a.insert(k.into(), v.trim_start_matches('"').into());
        } else if is_slot(t) {
            a.insert("at".into(), t.clone());
        } else {
            a.insert(t.clone(), "1".into());
        }
    }
    a
}

fn cue(s: &str, setup: bool) -> Result<Cue> {
    let mut toks = tokenize(s);
    if toks.is_empty() {
        bail!("empty cue");
    }
    let head = toks.remove(0);
    if let Some(name) = head.strip_prefix('!') {
        return Ok(Cue::Sfx { name: name.into(), args: to_args(&toks) });
    }
    if head == "cam" {
        return Ok(Cue::Camera(to_args(&toks)));
    }
    if let Some(id) = head.strip_prefix('-') {
        return Ok(Cue::Exit { id: id.into(), args: to_args(&toks) });
    }
    let enter = head.strip_prefix('+').map(str::to_string).or_else(|| (setup || head.starts_with('"')).then(|| head.clone()));
    if let Some(spec) = enter {
        // "TEXT" alone is a text card
        if let Some(t) = spec.strip_prefix('"') {
            let mut args = to_args(&toks);
            args.insert("text".into(), t.into());
            let id = args.remove("id").unwrap_or_else(|| format!("text:{t}"));
            return Ok(Cue::Enter { id, kind: "text".into(), args });
        }
        let (kind, id) = match spec.split_once('#') {
            Some((k, i)) => (k.to_string(), i.to_string()),
            None => (spec.clone(), spec.clone()),
        };
        return Ok(Cue::Enter { id, kind, args: to_args(&toks) });
    }
    if toks.is_empty() {
        bail!("cue '{s}' does nothing; use +{head}, -{head} or {head} key=value");
    }
    Ok(Cue::Change { id: head, args: to_args(&toks) })
}

// ---- writing it back ----

/// The script as text. parse(print(s)) gives s again (comments are not kept).
pub fn print(s: &Script) -> String {
    const FIRST: [&str; 10] = ["title", "series", "about", "tags", "style", "voice", "speed", "music", "thumb", "formats"];
    let mut o = String::new();
    let one = |v: &str| v.replace(['\n', '\r'], " ");
    for k in FIRST.iter().filter(|k| s.meta.get(**k).is_some_and(|v| !v.is_empty())) {
        o += &format!("{k}: {}\n", one(&s.meta[*k]));
    }
    for (k, v) in s.meta.iter().filter(|(k, v)| !FIRST.contains(&k.as_str()) && !v.is_empty()) {
        o += &format!("{k}: {}\n", one(v));
    }
    for v in &s.sources {
        o += &format!("source: {}\n", one(v));
    }
    for (name, (kind, args)) in &s.cast {
        o += &format!("cast: {name} = {kind}{}\n", args_text(args, true));
    }
    o += "---\n";
    for sc in &s.scenes {
        if !sc.include.is_empty() {
            o += &format!("<< {}\n\n", sc.include);
            continue;
        }
        o += &format!("== {}{}\n", sc.bg, args_text(&sc.args, true));
        if !sc.setup.is_empty() {
            o += &format!("@ {}\n", sc.setup.iter().map(|c| cue_text(c, true)).collect::<Vec<_>>().join("; "));
        }
        for (i, l) in sc.lines.iter().enumerate() {
            if !l.who.is_empty() {
                o += &format!("<{}> ", l.who);
            }
            if !l.mood.is_empty() {
                o += &format!("({}) ", l.mood);
            }
            for w in &l.words {
                if !w.cues.is_empty() {
                    o += &format!("{{{}}} ", w.cues.iter().map(|c| cue_text(c, false)).collect::<Vec<_>>().join("; "));
                }
                if w.stress {
                    o.push('^');
                }
                match &w.say {
                    Some(say) => {
                        let bare = w.text.trim_end_matches(['.', ',', '!', '?', ';', ':']);
                        o += &format!("{bare}~{} ", say.replace(' ', "_"));
                    }
                    None => o += &format!("{} ", w.text),
                }
            }
            if !l.tail.is_empty() {
                o += &format!("{{{}}} ", l.tail.iter().map(|c| cue_text(c, false)).collect::<Vec<_>>().join("; "));
            }
            // a blank line means BREATH; every other silence is written down
            let last = i + 1 == sc.lines.len();
            if l.pause != PAUSE && l.pause != BREATH {
                o += &format!("({})", (l.pause * 100.0).round() / 100.0);
            }
            o = o.trim_end().to_string();
            o += if l.pause >= BREATH || last && l.pause != PAUSE { "\n\n" } else { "\n" };
        }
    }
    o.trim_end().to_string() + "\n"
}

fn clean(v: &str) -> String {
    v.replace('"', "\u{201d}").replace('{', "(").replace('}', ")").replace(['\n', '\r'], " ")
}

fn args_text(a: &Args, text_too: bool) -> String {
    let mut o = String::new();
    if let Some(at) = a.get("at") {
        o += &if is_slot(at) { format!(" {at}") } else { format!(" at={at}") };
    }
    if let Some(to) = a.get("to") {
        o += &format!(" >{to}");
    }
    for (k, v) in a.iter().filter(|(k, _)| !matches!(k.as_str(), "at" | "to")) {
        if k == "text" && !text_too {
            continue;
        }
        let plain = !v.is_empty() && !v.contains(|c: char| c.is_whitespace() || matches!(c, '"' | ';' | '{' | '}'));
        o += &if v == "1" && !k.contains('=') { format!(" {k}") } else if plain { format!(" {k}={v}") } else { format!(" {k}=\"{}\"", clean(v)) };
    }
    o
}

/// One cue as it stands between the braces.
pub fn cue_text(c: &Cue, setup: bool) -> String {
    match c {
        Cue::Enter { id, kind, args } if kind == "text" => {
            let text = clean(args.get("text").map(String::as_str).unwrap_or(""));
            let id = if *id == format!("text:{text}") { String::new() } else { format!(" id={id}") };
            format!("\"{text}\"{}{id}", args_text(args, false))
        }
        Cue::Enter { id, kind, args } => {
            let id = if id == kind { String::new() } else { format!("#{id}") };
            format!("{}{kind}{id}{}", if setup { "" } else { "+" }, args_text(args, true))
        }
        Cue::Exit { id, args } => format!("-{id}{}", args_text(args, true)),
        Cue::Change { id, args } => format!("{id}{}", args_text(args, true)),
        Cue::Camera(args) => format!("cam{}", args_text(args, true)),
        Cue::Sfx { name, args } => format!("!{name}{}", args_text(args, true)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opening_can_change_who_is_there() {
        let a = parse("title: T\n---\n== street\n@ worker#b r face=neutral\n{b face=sad pose=stand; \"OIL\" c.top}\nIt was key.\n").unwrap();
        assert!(matches!(&a.scenes[0].setup[1], Cue::Change { id, .. } if id == "b"));
        assert_eq!(parse(&print(&a)).unwrap().scenes[0].setup, a.scenes[0].setup);
    }

    #[test]
    fn a_line_says_how_it_is_said() {
        let a = parse("title: T\n---\n== street\n(sad) The dog {!pop} ^never came back.\n<mia> (angry) ^Nobel~no_bell! (0.6)\n(maybe) It was me ^ or 2^2.\n").unwrap();
        let l = &a.scenes[0].lines;
        assert_eq!((l[0].mood.as_str(), l[0].caption_text().as_str()), ("sad", "The dog never came back."));
        assert_eq!(l[0].words.iter().map(|w| w.stress).collect::<Vec<_>>(), [false, false, true, false, false]);
        assert_eq!((l[1].who.as_str(), l[1].mood.as_str(), l[1].words[0].stress, l[1].spoken_text().as_str()), ("mia", "angry", true, "no bell!"));
        // only a mood is a mood, and only a word has weight
        assert_eq!((l[2].mood.as_str(), l[2].caption_text().as_str()), ("", "(maybe) It was me ^ or 2^2."));
        assert_eq!(parse(&print(&a)).unwrap().scenes[0].lines, a.scenes[0].lines);
    }

    #[test]
    fn prints_what_it_read() {
        let src = "title: T\nsource: x\ncast: bob = person hat=bowler\n---\n<< a/b\n\n== street night\n@ bob l; \"HI THERE\" c.top\nIn {+emu#e r s=1.2; !pop gain=0.5} 1932, Heneage~henidge, came. {-e run; cam shake}\nTwo. (0.5)\n\nThree {e >c.top pose=up; +note#n c text=\"a; b\"} four.\n== paper\nEnd.\n";
        let a = parse(src).unwrap();
        let text = print(&a);
        let mut b = parse(&text).unwrap();
        for (x, y) in b.scenes.iter_mut().zip(&a.scenes) {
            x.line_no = y.line_no;
        }
        assert_eq!(a, b, "{text}");
    }

    #[test]
    fn parses_words_cues_and_pauses() {
        let s = parse("title: T\ncast: bob = person hat=bowler\n---\n== street night\n@ bob l; \"HI THERE\" c.top\nIn {+emu#e r s=1.2; !pop} 1932, war. (0.5)\n").unwrap();
        assert_eq!(s.cast["bob"].0, "person");
        let sc = &s.scenes[0];
        assert_eq!(sc.args["night"], "1");
        assert_eq!(sc.setup.len(), 2);
        let l = &sc.lines[0];
        assert_eq!(l.caption_text(), "In 1932, war.");
        assert_eq!(l.words[1].cues.len(), 2);
        assert_eq!(l.pause, 0.5);
        assert!(matches!(&l.words[1].cues[0], Cue::Enter { id, kind, args } if id == "e" && kind == "emu" && args["at"] == "r" && args["s"] == "1.2"));
    }

    #[test]
    fn spoken_form_differs_from_caption() {
        let s = parse("t: x\n---\n== paper\nMeet Heneage~henidge, now.\n").unwrap();
        let l = &s.scenes[0].lines[0];
        assert_eq!(l.caption_text(), "Meet Heneage, now.");
        assert_eq!(l.spoken_text(), "Meet henidge, now.");
    }
}
