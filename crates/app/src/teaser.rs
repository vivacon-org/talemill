//! A teaser for a long video: a Short that shows the beginning of its best chapter, stops right before
//! the surprise and sends people to the full video. The writer only says where to stop and what the
//! last words are; code cuts the scenes (domain/teaser.rs). Without a writer it still works.
use crate::draft::voice;
use crate::editor::lines;
use crate::wording::{clip, unusable};
use crate::Studio;
use anyhow::{Result, bail, ensure};
use studio_domain::hook::{Pitch, ask_title};
use studio_domain::kind::Kind;
use studio_domain::length::is_long;
use studio_domain::script::Script;
use studio_domain::stage::unsupported;
use studio_domain::teaser::{Cut, ENDS, End, cut, end, end_of, is_teaser, stops, usual_stop};

/// Where a teaser stops, and what is new in it.
struct Choice {
    chapter: usize,
    stop: usize,
    hook: String,
    end: End,
    cliff: String,
    pitch: Pitch,
}

impl Studio {
    /// The teasers that bring people to this video.
    pub fn teasers(&self, channel: &str, slug: &str) -> Vec<(String, Script)> {
        self.scripts(channel).into_iter().filter(|(_, s)| is_teaser(s) && s.get("full") == slug).collect()
    }

    /// The script of a new teaser. "how": how it stops (domain::teaser::ENDS), "" = in another way than
    /// the last ones. "say" hears what is done and answers false to stop.
    pub fn tease(&self, channel: &str, slug: &str, how: &str, say: &dyn Fn(&str) -> bool) -> Result<Script> {
        let long = self.read_script(channel, slug)?;
        ensure!(is_long(&long), "only a long video needs a teaser: this one is a Short itself");
        let mut parts = vec![];
        for x in long.scenes.iter().filter(|x| !x.include.is_empty()) {
            parts.push(self.read_script(channel, x.include.rsplit('/').next().unwrap_or("").trim())?);
        }
        if parts.is_empty() {
            parts = chapters(&long);
        }
        // every teaser of the same video shows something else, as long as there is something else
        let used: Vec<String> = self.teasers(channel, slug).into_iter().map(|t| t.1.narration()).collect();
        let fresh = |p: &Script| !used.iter().any(|u| p.scenes.iter().flat_map(|s| &s.lines).nth(1).is_some_and(|l| u.contains(&l.caption_text())));
        let mut open: Vec<usize> = (0..parts.len()).filter(|i| usual_stop(&parts[*i]).is_some() && fresh(&parts[*i])).collect();
        if open.is_empty() {
            open = (0..parts.len()).filter(|i| usual_stop(&parts[*i]).is_some()).collect();
        }
        ensure!(!open.is_empty(), "there is too little in this video for a teaser");
        ensure!(say("Looking for the moment to stop"), "stopped");
        let ends = match end(how) {
            Some(e) => vec![e],
            None if how.trim().is_empty() => self.other_ends(channel),
            None => bail!("a teaser cannot stop with \"{how}\"; choose one of these: {}", ENDS.map(|e| e.id).join(", ")),
        };
        let c = self.choose(&long, &parts, &open, &ends, say)?;
        let host = self.host(&self.channel(channel)?);
        let s = cut(&Cut { long: &long, slug, chapter: &parts[c.chapter], stop: c.stop, host: &host, hook: &c.hook, end: c.end, cliff: &c.cliff, pitch: &c.pitch })?;
        // the last words come from the studio, and the writer may have forgotten the language
        if long.get("language").is_empty() { Ok(s) } else { self.retell(&s, long.get("language"), long.get("voice"), say) }
    }

    /// Those with which the teasers of this channel stopped least often.
    fn other_ends(&self, channel: &str) -> Vec<End> {
        let told: Vec<&str> = self.scripts(channel).iter().map(|s| &s.1).filter(|s| is_teaser(s)).map(|s| end_of(s).id).collect();
        let mut all = ENDS.to_vec();
        all.sort_by_key(|e| told.iter().filter(|t| **t == e.id).count());
        all.truncate(3);
        all
    }

    fn choose(&self, long: &Script, parts: &[Script], open: &[usize], ends: &[End], say: &dyn Fn(&str) -> bool) -> Result<Choice> {
        let kind = self.kind_of(long);
        // the last chapter is the one that the beginning of a long video promises
        let last = open[open.len() - 1];
        let own = |i: usize| Pitch::of(parts[i].get("title"), parts[i].get("thumb"));
        let mut c = Choice { chapter: last, stop: usual_stop(&parts[last]).unwrap_or(0), hook: String::new(), end: ends[0], cliff: ends[0].words.into(), pitch: own(last) };
        if let Some(w) = self.writer.as_ref() {
            match w.write_live(voice(&kind), &question(long, parts, open, ends), &|_| say("")) {
                Ok(answer) => read(&answer, parts, open, ends, &mut c),
                Err(e) if format!("{e:#}").ends_with("stopped") => return Err(e),
                Err(e) => log::warn!("the teaser is cut by the rules: {e:#}"),
            }
        }
        if !c.pitch.fits() || !c.pitch.urgent() {
            c.pitch = self.sharper(&parts[c.chapter], c.pitch, &kind, say)?;
        }
        Ok(c)
    }

    fn sharper(&self, chapter: &Script, now: Pitch, kind: &Kind, say: &dyn Fn(&str) -> bool) -> Result<Pitch> {
        if self.writer.as_ref().is_none() {
            return Ok(now);
        }
        match self.pitches(&chapter.narration(), &now, kind, &|| say("")) {
            Ok(all) => Ok(all.into_iter().next().unwrap_or(now)),
            Err(e) if format!("{e:#}").ends_with("stopped") => Err(e),
            Err(_) => Ok(now),
        }
    }
}

/// The chapters that are written into a long video itself; the whole of it, when it has none.
fn chapters(long: &Script) -> Vec<Script> {
    let mut out: Vec<Script> = vec![];
    for x in &long.scenes {
        let name = x.args.get("chapter");
        if name.is_some() || out.is_empty() {
            let mut s = Script { scenes: vec![], ..long.clone() };
            if let Some(n) = name {
                s.meta.insert("title".into(), n.clone());
            }
            if let Some(t) = x.args.get("tune") {
                s.meta.insert("music".into(), t.clone());
            }
            out.push(s);
        }
        let mut x = x.clone();
        // the marks are for the long video
        x.args.retain(|k, _| k != "chapter" && k != "tune");
        if let Some(s) = out.last_mut() {
            s.scenes.push(x);
        }
    }
    out
}

/// The number of every line, and the lines after which a teaser may stop.
fn numbers(parts: &[Script], open: &[usize]) -> Vec<(usize, usize, bool)> {
    parts
        .iter()
        .enumerate()
        .flat_map(|(i, p)| {
            let ok = if open.contains(&i) { stops(p) } else { vec![] };
            (0..p.scenes.iter().map(|s| s.lines.len()).sum()).map(move |l| (i, l, ok.contains(&l)))
        })
        .collect()
}

fn question(long: &Script, parts: &[Script], open: &[usize], ends: &[End]) -> String {
    let mut told = String::new();
    let mut at = usize::MAX;
    let said: Vec<Vec<String>> = parts.iter().map(|p| p.scenes.iter().flat_map(|s| &s.lines).map(|l| l.caption_text()).collect()).collect();
    for (n, (i, l, may)) in numbers(parts, open).into_iter().enumerate() {
        if at != i {
            told += &format!("\nCHAPTER: {}\n", parts[i].get("title"));
            at = i;
        }
        told += &format!("{}{}. {}\n", if may { "*" } else { "" }, n + 1, said[i][l]);
    }
    // one way is an order; several are a choice
    let (how, form) = match ends {
        [e] => (format!("- It stops {}.\n", e.ask), ""),
        _ => (format!("- END is the way it stops, one of these words, the one that fits this chapter best:\n{}", ends.iter().map(|e| format!("  {}: {}.\n", e.id, e.ask)).collect::<String>()), "END |\n"),
    };
    format!(
        "THE TEXT OF A LONG VIDEO, \"{}\", with a number before every sentence:\n{}\nMake a teaser for it: a Short of 30 seconds whose only job is that people want to see the full video. It shows one chapter from its first sentence on and stops right before the surprise. Then somebody says two short sentences that leave everybody hanging.\n{how}- STOP is the number of the last sentence that is shown: the one after which nobody can stop watching. Choose the chapter whose beginning grips most. Only the sentences with a * are possible.\n- HOOK is one sentence with at most 12 words for the very first second: the most dangerous or the strangest thing of this chapter.\n- CLIFF is two sentences with at most 22 words together: the last words, as this way to stop wants them. What they leave open must not be in the sentences that are shown, so never stop after a surprise, only before it.\nNo name and no number that is not in this chapter.\n\n{}\nFill in this form, line by line, and write nothing else:\n{form}STOP |\nHOOK |\nCLIFF |\nTITLE |\nTHUMB | 2 to 4 words | 1 to 3 words",
        long.get("title"),
        clip(&told, 16_000),
        ask_title("in this chapter")
    )
}

/// Takes from the answer what can be used; the rest stays as the rules chose it.
fn read(answer: &str, parts: &[Script], open: &[usize], ends: &[End], c: &mut Choice) {
    let get = |k: &str| lines(answer, k).into_iter().next().unwrap_or_default().replace('\u{2019}', "'");
    let all = numbers(parts, open);
    let wanted = get("STOP").split(|c: char| !c.is_ascii_digit()).find_map(|p| p.parse::<usize>().ok()).and_then(|n| all.get(n.checked_sub(1)?).copied());
    // a sentence without a star: the nearest one of the same chapter that has one
    let near = |(i, l, _): (usize, usize, bool)| all.iter().filter(|x| x.0 == i && x.2).min_by_key(|x| x.1.abs_diff(l)).map(|x| (i, x.1));
    // the other lines belong to the chapter that was chosen, so without one they are worth nothing
    let Some(at) = wanted.and_then(near) else { return unusable("the teaser", answer) };
    (c.chapter, c.stop) = at;
    let story = parts[c.chapter].narration();
    let words = |t: &str| t.split_whitespace().count();
    let (hook, cliff) = (get("HOOK"), get("CLIFF"));
    if (3..=14).contains(&words(&hook)) && unsupported(&hook, &story).is_empty() {
        c.hook = if hook.ends_with(['.', '!', '?']) { hook } else { hook + "." };
    }
    if (4..=30).contains(&words(&cliff)) && unsupported(&cliff, &story).is_empty() {
        let said = end(get("END").split(|x: char| !x.is_alphabetic()).next().unwrap_or("")).filter(|e| ends.contains(e));
        // who forgets the word but asks a question has said it too
        let asked = ENDS.into_iter().take(1).find(|e| ends.contains(e) && cliff.contains('?'));
        c.end = said.or(asked).unwrap_or(ends[0]);
        // without a question nobody needs the answer
        c.cliff = if c.end.id != "question" || cliff.trim_end().ends_with('?') { cliff } else { format!("{}. What happens now?", cliff.trim_end().trim_end_matches(['.', '!'])) };
    }
    let thumb = get("THUMB").split('|').map(|w| w.trim().to_uppercase()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("|");
    let p = Pitch::of(&get("TITLE").replace('"', "").split('|').map(str::trim).collect::<Vec<_>>().join(", "), &thumb.replace('"', ""));
    c.pitch = if p.fits() && p.honest(&story) { p } else { Pitch::of(parts[c.chapter].get("title"), parts[c.chapter].get("thumb")) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_domain::script::parse;

    fn part(title: &str) -> Script {
        let line = "The army drove to the farm with guns.\n";
        parse(&format!("title: {title}\nthumb: auto \"OLD|WORDS\"\n---\n{}", format!("== city\n{line}{line}\n").repeat(5))).unwrap()
    }

    #[test]
    fn a_long_video_has_its_chapters_in_its_own_script() {
        let long = parse("title: Long\nmusic: a\n---\n== city chapter=\"The start\" tune=b\nOne two.\n\n== farm\nThree four.\n\n== sea chapter=\"The end\"\nFive six.\n").unwrap();
        let all = chapters(&long);
        assert_eq!(all.iter().map(|s| (s.get("title"), s.get("music"), s.scenes.len())).collect::<Vec<_>>(), [("The start", "b", 2), ("The end", "a", 1)]);
        assert!(all.iter().flat_map(|s| &s.scenes).all(|x| x.args.is_empty()), "a teaser has no chapters");
        let whole = chapters(&parse("title: Long\n---\n== city\nOne two.\n\n== farm\nThree.\n").unwrap());
        assert_eq!((whole.len(), whole[0].scenes.len()), (1, 2));
    }

    #[test]
    fn the_writer_chooses_where_it_stops() {
        let parts = [part("One"), part("Two")];
        let q = question(&parse("title: Long\n---\n== city\nHi.\n").unwrap(), &parts, &[1], &ENDS[..3]);
        assert!(q.contains("CHAPTER: Two") && q.contains("\n1. The army") && q.contains("\n*16. The army") && !q.contains("*5."), "the first one has a teaser already: {q}");
        let choose = |a: &str| {
            let mut c = Choice { chapter: 1, stop: 8, hook: String::new(), end: ENDS[0], cliff: ENDS[0].words.into(), pitch: Pitch::default() };
            read(a, &parts, &[0, 1], &ENDS, &mut c);
            c
        };
        let c = choose("STOP | 6\nHOOK | The army ran out of time.\nCLIFF | One night was left.\nTITLE | \"One Night Left on the Farm\"\nTHUMB | no way | out");
        assert_eq!((c.chapter, c.stop, c.hook.as_str(), c.cliff.as_str()), (0, 5, "The army ran out of time.", "One night was left. What happens now?"));
        assert_eq!(c.pitch, Pitch { title: "One Night Left on the Farm".into(), thumb: "NO WAY|OUT".into() });
        // it says how it stops, and only a question has to be one
        let c = choose("END | Twist.\nSTOP | 6\nCLIFF | Everybody trusted the trucks. That was wrong.");
        assert_eq!((c.end.id, c.cliff.as_str()), ("twist", "Everybody trusted the trucks. That was wrong."));
        assert!(q.contains("END is the way it stops") && q.contains("  feeling: right before") && !q.contains("  danger:"));
        let one = question(&parse("title: Long\n---\n== city\nHi.\n").unwrap(), &parts, &[1], &ENDS[4..]);
        assert!(one.contains("- It stops at the moment when the danger arrives") && !one.contains("END |"), "{one}");
        // an impossible place, invented numbers and names, no answer at all
        let c = choose("STOP | 11\nHOOK | In 1850 General Custer came.\nCLIFF | Who told Napoleon about the 700 guns?\nTITLE | 99 Hours Left\nTHUMB | RUN|NOW");
        assert_eq!((c.chapter, c.stop, c.hook.as_str(), c.cliff.as_str(), c.pitch.title.as_str()), (1, 4, "", ENDS[0].words, "Two"));
        assert_eq!(choose("Sorry.").stop, 8);
        assert_eq!(choose("STOP | 300\nCLIFF | One night was left. Who won?").cliff, ENDS[0].words, "these words belong to nothing");
    }
}
