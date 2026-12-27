//! Small, safe changes to a script, as an editor makes them. Pure functions, so
//! the browser and the server use the same ones.
use crate::script::{Args, Cue, Line, PAUSE, SceneSrc, Script, Word, narration};

/// Gives a line new words. Cues stay at their word; when that word is gone they
/// move to the next one that is left.
pub fn retext(line: &mut Line, text: &str) {
    let text = text.replace(['{', '}'], "");
    let mut new = narration(&text).unwrap_or_default();
    if new.words.is_empty() {
        let lost: Vec<Cue> = line.words.drain(..).flat_map(|w| w.cues).collect();
        line.tail.splice(0..0, lost);
        return;
    }
    let old = std::mem::take(&mut line.words);
    let pairs = matches(&old, &new.words);
    let mut from = 0;
    for (o, n) in pairs.iter().copied().chain([(old.len(), new.words.len())]) {
        // words between two matches: spread their cues over what replaced them
        let gap = o - from;
        let first = pairs.iter().rev().find(|p| p.0 < from.max(1) && p.0 < o).map_or(0, |p| p.1 + 1);
        for (k, w) in old[from..o].iter().enumerate() {
            let into = if n > first { first + k * (n - first) / gap.max(1) } else { n };
            match new.words.get_mut(into) {
                Some(t) => t.cues.extend(w.cues.iter().cloned()),
                None => line.tail.splice(0..0, w.cues.iter().cloned()).for_each(drop),
            }
        }
        if let (Some(w), Some(t)) = (old.get(o), new.words.get_mut(n)) {
            t.cues.extend(w.cues.iter().cloned());
            if t.say.is_none() && w.text == t.text {
                t.say = w.say.clone();
            }
            t.stress |= w.stress;
        }
        from = o + 1;
    }
    line.words = new.words;
}

/// The longest common run of words: pairs of (old, new) positions.
fn matches(a: &[Word], b: &[Word]) -> Vec<(usize, usize)> {
    let key = |w: &Word| w.text.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let (a, b): (Vec<_>, Vec<_>) = (a.iter().map(key).collect(), b.iter().map(key).collect());
    let mut t = vec![vec![0u16; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            t[i][j] = if a[i] == b[j] { t[i + 1][j + 1] + 1 } else { t[i + 1][j].max(t[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if t[i + 1][j] >= t[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// Every cue of a scene in order: the setup, then each line's words and tail.
pub fn cues(sc: &SceneSrc) -> impl Iterator<Item = &Cue> {
    sc.setup.iter().chain(sc.lines.iter().flat_map(|l| l.words.iter().flat_map(|w| &w.cues).chain(&l.tail)))
}

/// Text cards without a name cannot be changed later: give them one.
pub fn name_texts(s: &mut Script) {
    for sc in &mut s.scenes {
        let mut n = cues(sc).filter(|c| matches!(c, Cue::Enter { .. })).count();
        let all = sc.setup.iter_mut().chain(sc.lines.iter_mut().flat_map(|l| l.words.iter_mut().flat_map(|w| &mut w.cues).chain(&mut l.tail)));
        for c in all {
            if let Cue::Enter { id, .. } = c {
                if id.starts_with("text:") {
                    n += 1;
                    *id = format!("t{n}");
                }
            }
        }
    }
}

/// A name for a new thing that nothing in the scene uses yet.
pub fn free_id(sc: &SceneSrc, kind: &str) -> String {
    let base: String = kind.rsplit(':').next().unwrap_or(kind).chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect();
    let base = if base.is_empty() || base.parse::<f32>().is_ok() { "x".to_string() } else { base };
    let taken = |id: &str| matches!(id, "all" | "text" | "cam") || cues(sc).any(|c| matches!(c, Cue::Enter { id: i, .. } if i == id));
    if !taken(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}{n}")).find(|i| !taken(i)).unwrap_or(base)
}

/// Removes a thing and everything that was said about it.
pub fn remove_id(sc: &mut SceneSrc, gone: &str) {
    let keep = |c: &Cue| match c {
        Cue::Enter { id, args, .. } => id != gone && args.get("on").is_none_or(|o| o != gone),
        Cue::Exit { id, .. } | Cue::Change { id, .. } => id != gone,
        Cue::Camera(a) => a.get("on").is_none_or(|o| o != gone),
        Cue::Sfx { .. } => true,
    };
    sc.setup.retain(keep);
    for l in &mut sc.lines {
        l.words.iter_mut().for_each(|w| w.cues.retain(keep));
        l.tail.retain(keep);
    }
}

/// Cuts a sentence in two before the given word.
pub fn split_line(sc: &mut SceneSrc, line: usize, word: usize) {
    let Some(l) = sc.lines.get_mut(line) else { return };
    let word = word.min(l.words.len());
    let rest = Line { who: l.who.clone(), mood: l.mood.clone(), words: l.words.split_off(word), pause: l.pause, tail: std::mem::take(&mut l.tail) };
    l.pause = PAUSE;
    sc.lines.insert(line + 1, rest);
}

/// Puts a sentence behind the one before it.
pub fn join_line(sc: &mut SceneSrc, line: usize) {
    if line == 0 || line >= sc.lines.len() {
        return;
    }
    let mut l = sc.lines.remove(line);
    let before = &mut sc.lines[line - 1];
    let tail = std::mem::take(&mut before.tail);
    match l.words.first_mut() {
        Some(w) => drop(w.cues.splice(0..0, tail)),
        None => l.tail.splice(0..0, tail).for_each(drop),
    }
    before.words.append(&mut l.words);
    before.tail = l.tail;
    before.pause = l.pause;
}

/// Removes a sentence; what happens in it moves to the next one, so nothing
/// that is still used disappears.
pub fn remove_line(sc: &mut SceneSrc, line: usize) {
    if line >= sc.lines.len() {
        return;
    }
    let l = sc.lines.remove(line);
    let lost: Vec<Cue> = l.words.into_iter().flat_map(|w| w.cues).chain(l.tail).filter(|c| !matches!(c, Cue::Sfx { .. } | Cue::Camera(_))).collect();
    if let Some(w) = sc.lines.get_mut(line).and_then(|n| n.words.first_mut()) {
        w.cues.splice(0..0, lost).for_each(drop);
    } else if let Some(b) = line.checked_sub(1).and_then(|p| sc.lines.get_mut(p)) {
        b.tail.extend(lost);
    }
}

/// Everything on stage after the cues before a line: what the next scene needs
/// when a scene is cut there.
fn standing(sc: &SceneSrc, line: usize) -> Vec<Cue> {
    let mut on: Vec<Cue> = vec![];
    let before = sc.setup.iter().chain(sc.lines[..line].iter().flat_map(|l| l.words.iter().flat_map(|w| &w.cues).chain(&l.tail)));
    for c in before {
        match c {
            Cue::Enter { id, .. } => {
                on.retain(|x| !matches!(x, Cue::Enter { id: i, .. } if i == id));
                on.push(c.clone());
            }
            Cue::Exit { id, .. } => on.retain(|x| !matches!(x, Cue::Enter { id: i, .. } if i == id || id == "all")),
            Cue::Change { id, args } => {
                for x in &mut on {
                    if let Cue::Enter { id: i, args: a, .. } = x {
                        if i == id {
                            a.extend(args.iter().filter(|(k, _)| k.as_str() != "to").map(|(k, v)| (k.clone(), v.clone())));
                            if let Some(to) = args.get("to").filter(|t| !t.starts_with("off")) {
                                a.insert("at".into(), to.clone());
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    on
}

/// Cuts a scene in two before a line; everybody stays where they are.
pub fn split_scene(s: &mut Script, scene: usize, line: usize) {
    let Some(sc) = s.scenes.get_mut(scene).filter(|sc| line > 0 && line < sc.lines.len()) else { return };
    let setup = standing(sc, line);
    let lines = sc.lines.split_off(line);
    let mut args = sc.args.clone();
    args.retain(|k, _| !matches!(k.as_str(), "cut" | "tune" | "chapter"));
    let new = SceneSrc { bg: sc.bg.clone(), args, setup, lines, ..Default::default() };
    s.scenes.insert(scene + 1, new);
}

/// Adds the words of a scene to the one before; its things come along.
pub fn join_scene(s: &mut Script, scene: usize) {
    if scene == 0 || scene >= s.scenes.len() || !s.scenes[scene].include.is_empty() || !s.scenes[scene - 1].include.is_empty() {
        return;
    }
    let mut sc = s.scenes.remove(scene);
    let before = &mut s.scenes[scene - 1];
    // things of the second scene come in with its first word
    let clear = Cue::Exit { id: "all".into(), args: Args::from([("cut".to_string(), "1".to_string())]) };
    let mut cues = vec![clear];
    cues.append(&mut sc.setup);
    match sc.lines.first_mut().and_then(|l| l.words.first_mut()) {
        Some(w) => drop(w.cues.splice(0..0, cues)),
        None => return,
    }
    before.lines.append(&mut sc.lines);
}

/// The cues at one moment of a scene: before the first word, at a word, or
/// after the last word of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Moment {
    #[default]
    Start,
    Word(usize, usize),
}

pub fn at(sc: &SceneSrc, m: Moment) -> &[Cue] {
    match m {
        Moment::Start => &sc.setup,
        Moment::Word(l, w) => sc.lines.get(l).map_or(&[], |l| l.words.get(w).map_or(l.tail.as_slice(), |w| w.cues.as_slice())),
    }
}

pub fn at_mut(sc: &mut SceneSrc, m: Moment) -> Option<&mut Vec<Cue>> {
    match m {
        Moment::Start => Some(&mut sc.setup),
        Moment::Word(l, w) => {
            let l = sc.lines.get_mut(l)?;
            if w < l.words.len() { Some(&mut l.words[w].cues) } else { Some(&mut l.tail) }
        }
    }
}

/// Forgets what later cues of a scene say about one property of a thing, so
/// that its first look counts for the whole scene.
pub fn forget(sc: &mut SceneSrc, of: &str, key: &str) {
    for l in &mut sc.lines {
        for v in l.words.iter_mut().map(|w| &mut w.cues).chain([&mut l.tail]) {
            for c in v.iter_mut() {
                if let Cue::Change { id, args } = c {
                    if id == of {
                        args.remove(key);
                    }
                }
            }
            v.retain(|c| !matches!(c, Cue::Change { args, .. } if args.is_empty()));
        }
    }
}

/// Changes a thing at a moment. At the start, or at the moment it appears, its
/// first look changes; later, a change is written down at that word.
pub fn adjust(sc: &mut SceneSrc, m: Moment, want: &str, f: impl FnOnce(&mut Args)) {
    let here = at(sc, m).iter().any(|c| matches!(c, Cue::Enter { id, .. } if id == want));
    if m == Moment::Start || here {
        let list = if here { at_mut(sc, m) } else { None };
        let found = match list {
            Some(v) => v.iter_mut().find_map(|c| match c {
                Cue::Enter { id, args, .. } if id == want => Some(args),
                _ => None,
            }),
            None => entry_args(sc, want),
        };
        if let Some(a) = found {
            f(a);
        }
        return;
    }
    let Some(v) = at_mut(sc, m) else { return };
    if !v.iter().any(|c| matches!(c, Cue::Change { id, .. } if id == want)) {
        v.push(Cue::Change { id: want.into(), args: Args::new() });
    }
    for c in v.iter_mut() {
        if let Cue::Change { id, args } = c {
            if id == want {
                f(args);
                break;
            }
        }
    }
    v.retain(|c| !matches!(c, Cue::Change { args, .. } if args.is_empty()));
}

/// The arguments with which a thing comes on stage.
pub fn entry_args<'a>(sc: &'a mut SceneSrc, want: &str) -> Option<&'a mut Args> {
    let all = sc.setup.iter_mut().chain(sc.lines.iter_mut().flat_map(|l| l.words.iter_mut().flat_map(|w| &mut w.cues).chain(&mut l.tail)));
    all.into_iter().find_map(|c| match c {
        Cue::Enter { id, args, .. } if id == want => Some(args),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::cue_text;

    fn shown(l: &Line) -> String {
        l.words.iter().map(|w| format!("{}{}", w.cues.iter().map(|c| format!("{{{}}}", cue_text(c, false))).collect::<String>(), w.text)).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn cues_stay_with_their_words() {
        let mut l = narration("In {+emu r} 1932, Australia {!boom} went to war.").unwrap();
        retext(&mut l, "Back in 1932, all of Australia went to war.");
        assert_eq!(shown(&l), "Back in {+emu r}1932, all of Australia {!boom}went to war.");
        retext(&mut l, "Then the army marched off.");
        assert_eq!(l.words.iter().map(|w| w.cues.len()).sum::<usize>() + l.tail.len(), 2);
    }

    #[test]
    fn cutting_and_joining_keeps_everybody() {
        let mut s = crate::script::parse("t: x\n---\n== farm\n@ emu#e l\nOne {+cat#c r} two.\nThree {e >c face=angry} four.\nFive {-c} six.\n").unwrap();
        split_scene(&mut s, 0, 2);
        assert_eq!(s.scenes.len(), 2);
        let ids: Vec<_> = s.scenes[1].setup.iter().map(|c| cue_text(c, true)).collect();
        assert_eq!(ids, ["emu#e c face=angry", "cat#c r"]);
        join_scene(&mut s, 1);
        assert_eq!(s.scenes[0].lines.len(), 3);
        let sc = &mut s.scenes[0];
        join_line(sc, 1);
        assert_eq!(sc.lines[0].words.len(), 4);
        split_line(sc, 0, 2);
        assert_eq!((sc.lines[0].caption_text(), sc.lines[1].caption_text()), ("One two.".into(), "Three four.".into()));
        remove_line(sc, 1);
        assert!(cues(sc).any(|c| matches!(c, Cue::Change { id, .. } if id == "e")));
    }

    #[test]
    fn a_change_is_written_where_it_happens() {
        let mut sc = SceneSrc { setup: vec![Cue::Enter { id: "e".into(), kind: "emu".into(), args: Args::new() }], lines: vec![narration("A b c.").unwrap()], ..Default::default() };
        adjust(&mut sc, Moment::Word(0, 1), "e", |a| drop(a.insert("face".into(), "sad".into())));
        assert!(matches!(&sc.lines[0].words[1].cues[0], Cue::Change { id, args } if id == "e" && args["face"] == "sad"));
        adjust(&mut sc, Moment::Start, "e", |a| drop(a.insert("face".into(), "happy".into())));
        assert_eq!(entry_args(&mut sc, "e").unwrap()["face"], "happy");
        adjust(&mut sc, Moment::Word(0, 1), "e", |a| a.clear());
        assert!(sc.lines[0].words[1].cues.is_empty());
    }

    #[test]
    fn new_things_get_free_names() {
        let mut sc = SceneSrc { lines: vec![narration("A {+emu r} b {emu pose=up} c {-emu} d.").unwrap()], ..Default::default() };
        assert_eq!(free_id(&sc, "emu"), "emu2");
        remove_id(&mut sc, "emu");
        assert_eq!(cues(&sc).count(), 0);
    }
}
