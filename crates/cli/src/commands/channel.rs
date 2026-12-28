//! Commands about whole channels: which there are, what could come next, and how they come and go.
use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};
use studio_app::Studio;
use studio_domain::truth::Truth;

/// A studio without channels begins with the examples.
pub fn begin(s: &Studio) -> Result<()> {
    let example = s.root.join("example");
    if s.library.channels()?.is_empty() && s.past_channels()?.is_empty() && example.exists() {
        eprintln!("The database is empty, so the studio begins with the folder example/:");
        s.bring(&example)?.iter().for_each(|t| eprintln!("  {t}"));
    }
    Ok(())
}

pub fn channels(s: &Studio) -> Result<()> {
    for c in s.channels() {
        println!("{:<20}{:<20}{:>4} videos {:>4} topics   {}", s.kind(&c.kind).name, c.id, s.videos(&c.id)?.len(), s.topics(&c.kind)?.len(), c.name);
    }
    let past = s.past_channels()?;
    if !past.is_empty() {
        println!("\nRemoved; their topics and scripts are on the list of the way they told in:");
    }
    for p in past {
        println!("{:<20}{:<20}{:>4} videos   {}   {}", s.kind(&p.channel.kind).name, p.channel.id, p.videos, p.removed_on, p.channel.name);
    }
    Ok(())
}

pub fn topics(s: &Studio, only: Option<&str>) -> Result<()> {
    for c in s.channels().iter().filter(|c| only.is_none_or(|o| o == c.id)) {
        println!("{} ({})", c.name, s.kind(&c.kind).name);
        for t in s.topics(&c.kind)? {
            let place = if t.country.is_empty() { String::new() } else { format!(", for {}", t.country) };
            println!("  {:>4}  {}   [{}{place}{}]", t.id, t.topic, if t.invented { format!("{}, invented", t.origin) } else { t.origin.clone() }, if t.script.is_empty() { "" } else { ", script kept: studio again" });
            for x in [&t.hook, &t.spirit].into_iter().filter(|x| !x.is_empty()) {
                println!("        {x}");
            }
        }
    }
    Ok(())
}

pub fn learn(s: &Studio, words: &Path, channel: &str, truth: Truth, many: usize, keep: bool) -> Result<()> {
    let c = s.channel(channel)?;
    let l = s.learn(&c, &std::fs::read_to_string(words)?, truth, many)?;
    println!("Why people stay:");
    l.why.iter().for_each(|w| println!("  {w}"));
    println!("What they feel, one after the other:");
    l.steps.iter().for_each(|x| println!("  {}: {}", x.feels, x.does));
    println!("Other stories that pull in the same way:");
    for t in l.stories {
        println!("  {}   {}", t.topic, t.hook);
        if keep {
            s.add_topic(&c, t)?;
        }
    }
    Ok(())
}

pub fn again(s: &Studio, topic: u64) -> Result<()> {
    let (channel, slug) = s.tell_again(topic)?;
    println!("{channel}/{slug}");
    Ok(())
}

pub fn import(s: &Studio, folders: &[PathBuf]) -> Result<()> {
    for f in folders {
        s.bring(f)?.iter().for_each(|t| println!("{t}"));
    }
    Ok(())
}

pub fn export(s: &Studio, folder: &Path) -> Result<()> {
    s.hand_out(folder)?;
    println!("{}", folder.display());
    Ok(())
}

pub fn give(s: &Studio, video: &str, to: &str) -> Result<()> {
    let (channel, slug) = video.split_once('/').context("say which video: channel/video")?;
    s.move_video(channel, slug, to)?;
    println!("{to}/{slug}");
    Ok(())
}

pub fn retire(s: &Studio, channel: &str, why: &str) -> Result<()> {
    ensure!(s.channels().len() > 1, "this is the last channel");
    println!("{} topics stay on the list; the films are deleted", s.retire(channel, why)?);
    Ok(())
}

pub fn variety(s: &Studio, only: Option<&str>) -> Result<()> {
    for c in s.channels().iter().filter(|c| only.is_none_or(|o| o == c.id)) {
        let v = s.variety(c);
        if v.habits.is_empty() {
            println!("{}: {} videos, too few to have habits\n", c.name, v.videos);
            continue;
        }
        println!("{}: {:.0} of 100 for variety in the last {} videos", c.name, v.score, v.videos);
        for h in &v.habits {
            let times = if h.times > 0 { format!("{} of {}", h.times, h.of) } else { String::new() };
            println!("  {} {:<15} {:>8}  {}", if h.ok { "ok " } else { "!! " }, h.what, times, h.value);
            if !h.advice.is_empty() {
                println!("      {}", h.advice);
            }
        }
        println!();
    }
    Ok(())
}

pub fn ideas(s: &Studio, channel: &str, truth: Truth) -> Result<()> {
    s.find_topics(&s.channel(channel)?, truth)?;
    topics(s, Some(channel))
}
