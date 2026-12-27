//! Commands that make scripts: from a topic, from the user's words, or many writers for comparing.
use crate::plugins;
use anyhow::Result;
use std::path::{Path, PathBuf};
use studio_app::Studio;
use studio_domain::truth::Truth;

pub fn write(s: &Studio, topic: &str, spirit: &str, channel: &str, truth: Truth, rounds: usize) -> Result<()> {
    let (slug, warnings) = s.write(topic, spirit, channel, truth, rounds)?;
    println!("{channel}/{slug}");
    for x in warnings {
        println!("  check: {x}");
    }
    Ok(())
}

pub fn stage(s: &Studio, texts: Vec<PathBuf>, kind: &str) -> Result<()> {
        let kind = s.kind(kind);
    let say = |t: &str| {
        eprintln!("{t}");
        true
    };
    for t in texts {
        let out = t.with_extension("vs");
        anyhow::ensure!(!out.exists(), "{} exists; delete or rename it first", out.display());
        let text = std::fs::read_to_string(&t)?;
        // the channel.toml one folder above it gives voice, style and music
        let script = s.stage_as(&kind, &text, &s.near(&t), &[], &s.pictures_for(&text, &say)?)?;
        std::fs::write(&out, studio_domain::script::print(&script))?;
        println!("{}", out.display());
    }
    Ok(())
}

pub fn bench(s: &Studio, topic: String, writers: &[String], channel: &str, out: &Path) -> Result<()> {
        let c = s.channel(channel)?;
    let kind = s.kind(&c.kind);
    let facts = s.facts_of(&[topic.clone()])?;
    anyhow::ensure!(!facts.pages.is_empty(), "Wikipedia has no article '{topic}'");
    std::fs::create_dir_all(out)?;
    let mut scores = vec![];
    for w in writers {
        eprintln!("{w} writes...");
        let one = s.bench(w, plugins::other_writer(s, w)?, &topic, &facts, &c, &kind);
        std::fs::write(out.join(format!("{}.txt", w.replace([':', '/'], "-"))), &one.text)?;
        scores.push(one);
        // after each one, so that a stop in the middle loses nothing
        std::fs::write(out.join("scores.json"), serde_json::to_string_pretty(&scores)?)?;
    }
    println!("{}", studio_app::bench::table(&scores));
    Ok(())
}
