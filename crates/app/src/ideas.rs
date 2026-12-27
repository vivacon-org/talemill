//! What could the next video be about, and how could it begin?
use crate::Studio;
use crate::draft::voice;
use crate::wording::clean_name;
use anyhow::{Context, Result, bail};
use studio_domain::channel::{Channel, Idea};
use studio_domain::kind::Kind;
use studio_domain::plan::{Thoughts, Wish};
use studio_domain::ports::Writer;
use studio_domain::stage::unsupported;

impl Studio {
    /// True stories that fit a channel and that Wikipedia knows.
    /// "used": the sources of the videos that exist already.
    pub fn ideas(&self, channel: &Channel, kind: &Kind, have: &[String], used: &str) -> Result<Vec<Idea>> {
        if kind.computed() {
            return self.computed_ideas(kind, have);
        }
        let writer = self.writer.as_ref().context("no writer plug-in is set up")?;
        if kind.invented() {
            return self.tales(writer.as_ref(), channel, kind, have);
        }
        if kind.fun() {
            return self.situations(writer.as_ref(), channel, kind, have);
        }
        let source = self.facts.as_ref().context("no fact source plug-in is set up")?;
        // a model names the same famous twenty stories again and again; people have collected better ones
        let turn = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as usize);
        let wonders: Vec<(String, String)> = source.wonders(turn).unwrap_or_default().into_iter().filter(|w| !used.contains(&format!("\"{}\"", w.0))).collect();
        let list: Vec<String> = wonders.iter().enumerate().map(|(i, w)| format!("#{} {}: {}", i + 1, w.0, w.1)).collect();
        let (from, form) = if list.is_empty() { (String::new(), "exact Wikipedia article name") } else { (format!("\n\nSTRANGE THINGS THAT PEOPLE COLLECTED\n{}\n\nTake at least 8 from this list, those that fit the channel and tell a story with somebody who does something.", list.join("\n")), "#number from the list, or an exact Wikipedia article name") };
        let ask = format!(
            "A video channel needs ideas.\nCHANNEL: {}\nKINDS OF STORIES: {}\nALREADY MADE: {}{from}\n\nName 12 real, documented topics that have their own Wikipedia article and make people say 'wait, what?'. Prefer less known ones. No wars with many victims, no living persons, no crimes, nothing about sex.\nOne per line in exactly this form:\n{form} | the surprising question or claim of the video, under 60 characters",
            if channel.about.is_empty() { &channel.name } else { &channel.about },
            channel.topics.join("; "),
            have.join("; ")
        );
        // "#12", "12." or "#12 Emu War" -> the name in the list
        let listed = |t: &str| {
            let n: String = t.trim().trim_start_matches(['*', '-', ' ']).strip_prefix('#')?.chars().take_while(char::is_ascii_digit).collect();
            Some(wonders.get(n.parse::<usize>().ok()?.checked_sub(1)?)?.0.clone())
        };
        let text = writer.write("You know unusual true stories from history, science and everyday technology. You never invent topics.", &ask)?;
        let all: Vec<(String, String)> = text
            .lines()
            .filter_map(|l| l.split_once('|'))
            .map(|(t, h)| (listed(t).unwrap_or_else(|| clean_name(t)), h.trim().trim_matches(['"', '*', ' ', '.']).to_string()))
            .filter(|(t, _)| !t.is_empty() && t.len() < 160 && !t.contains(['|', '#', '<', '[']))
            .take(20)
            .collect();
        // only what can be looked up is an idea; the rest may be invented
        let names: Vec<String> = all.iter().map(|x| x.0.clone()).collect();
        let titles = if names.is_empty() { vec![] } else { source.titles(&names)? };
        let mut out: Vec<Idea> = vec![];
        for (title, (_, hook)) in titles.into_iter().zip(all) {
            let Some(topic) = title else { continue };
            if !used.contains(&format!("\"{topic}\"")) && !out.iter().any(|i| i.topic == topic) {
                out.push(Idea { topic, hook });
            }
        }
        out.truncate(8);
        if out.is_empty() {
            bail!("No good ideas this time. Try again.");
        }
        Ok(out)
    }

    /// Ideas for videos that only need everyday life, no encyclopedia.
    fn situations(&self, writer: &dyn Writer, channel: &Channel, kind: &Kind, have: &[String]) -> Result<Vec<Idea>> {
        let ask = format!(
            "A video channel needs ideas.\nCHANNEL: {}\nTHE KIND OF VIDEO: {} {}\nGOOD IDEAS WERE: {}\nALREADY MADE: {}\n\nName 10 new ideas: everyday situations that almost everybody knows and laughs about. Kind jokes about habits, never about bodies, brains, races, religions or politics. No real persons, no brands.\nOne per line in exactly this form:\nthe situation in 3 to 9 words | why people will send it to a friend, under 60 characters",
            if channel.about.is_empty() { &channel.name } else { &channel.about },
            kind.name,
            kind.about,
            kind.topics.join("; "),
            have.join("; ")
        );
        let text = writer.write("You write short, kind comedy about everyday life for an American audience.", &ask)?;
        proposals(&text, have)
    }

    /// Ideas for stories that never happened. They come from the writer alone: what people wrote
    /// on the internet belongs to them.
    fn tales(&self, writer: &dyn Writer, channel: &Channel, kind: &Kind, have: &[String]) -> Result<Vec<Idea>> {
        let ask = format!(
            "A video channel needs ideas for invented stories.\nHOW IT TALKS: {}\nTHE KIND OF VIDEO: {} {}\nGOOD IDEAS WERE: {}\nALREADY MADE: {}\n\nName 10 new ideas that make people say 'wait, what?': somebody has a power, a visitor comes from space, somebody is far too clever, time or nature breaks one of its rules. In each one a single thing is impossible, and it leads to a very human problem that nobody expects. Really different ones, not the same power or visitor twice. Everything is made up: no real persons or companies, nothing from films, comics, books or games, no victims, nothing about sex, religion or politics.\nOne per line in exactly this form:\nthe story in 5 to 14 words | the sentence that makes people stop scrolling, under 60 characters",
            channel.tone,
            kind.name,
            kind.about,
            kind.topics.join("; "),
            have.join("; ")
        );
        proposals(&writer.write(voice(kind), &ask)?, have)
    }

    /// First sentences and an order for the story, made only from what the user chose.
    pub fn think(&self, topic: &str, channel: &Channel, kind: &Kind, wish: &Wish) -> Result<Thoughts> {
        let writer = self.writer.as_ref().context("The writer (Ollama) is switched off. Write the first sentence and the points yourself.")?;
        let (known, made_up) = ([wish.facts.join("\n- "), wish.own.join("\n- ")].join("\n- "), kind.invented());
        let facts = if known.trim_matches(['\n', '-', ' ']).is_empty() { String::new() } else { format!("\n\nFACTS\n- {known}") };
        let ask = format!(
            "A short video for the channel \"{}\"{}. The kind of video: {}\nTOPIC: {topic}{facts}\n\nFirst write 5 lines that start with OPEN: and give the very first sentence that the voice says. Each has at most 12 words and makes people stay: one tells the strangest {} at once, one is a question, one says something that sounds impossible{}, one speaks to the viewer as \"you\", one is a dry joke. No greetings, never \"did you know\" or \"you won't believe\".\nThen write 6 to 8 lines that start with POINT: and give the order of the story. Each is one step in at most 12 words. Every step needs the one before it. The surprise comes first, the turning point in the middle, a quiet joke at the end.\n{}Nothing else.",
            channel.name,
            if made_up || channel.about.is_empty() { String::new() } else { format!(" ({})", channel.about) },
            kind.about,
            if made_up { "moment" } else { "fact" },
            if made_up { "" } else { " but is true" },
            if facts.is_empty() { "" } else { "Use only the FACTS. Invent no names, numbers or events.\n" }
        );
        let answer = writer.write(voice(kind), &ask)?;
        let clean = |l: &str| l.replace('\u{2019}', "'").replace(['\u{201c}', '\u{201d}'], "\"").trim().trim_matches(['"', '*', ' ']).to_string();
        let get = |k: &str| -> Vec<String> {
            answer.lines().filter_map(|l| l.trim().trim_start_matches(|c: char| !c.is_alphabetic()).strip_prefix(k)?.trim_start_matches(['*', ' ']).strip_prefix(':')).map(clean).filter(|l| l.split_whitespace().count() > 1).collect()
        };
        // a proposal with a number that no source knows would be repeated in the story
        let all = format!("{known} {topic}");
        let mut openings = get("OPEN");
        openings.retain(|o| o.split_whitespace().count() < 18 && (facts.is_empty() || unsupported(o, &all).is_empty()));
        let points: Vec<String> = get("POINT").into_iter().take(10).collect();
        if openings.is_empty() && points.is_empty() {
            bail!("The writer had no good proposal. Try again, or write it yourself.");
        }
        Ok(Thoughts { openings, points })
    }
}

/// "the idea | why anybody would watch it", line by line: what is no idea, or was made already, stays out.
fn proposals(text: &str, have: &[String]) -> Result<Vec<Idea>> {
    let mut out: Vec<Idea> = vec![];
    for (t, h) in text.lines().filter_map(|l| l.split_once('|')) {
        let i = Idea { topic: clean_name(t), hook: h.trim().trim_matches(['"', '*', ' ', '.']).to_string() };
        if (2..=14).contains(&i.topic.split_whitespace().count()) && studio_domain::earning::unkind(&i.topic).is_none() && !have.contains(&i.topic) && !out.contains(&i) {
            out.push(i);
        }
    }
    out.truncate(8);
    if out.is_empty() {
        bail!("No good ideas this time. Try again.");
    }
    Ok(out)
}
