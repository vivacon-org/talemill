//! Is a story boring? A viewer who knows nothing about it says where they would leave.
use anyhow::{Context, Result};
use std::path::PathBuf;
use studio_app::{Studio, viewer};
use studio_domain::viewer::heard;

pub fn watch(s: &Studio, scripts: Vec<PathBuf>) -> Result<()> {
    for f in scripts {
        let e = s.open(&f)?;
        let v = s.watch(&e)?;
        println!("{}", e.slug);
        for (i, f) in v.felt.iter().enumerate() {
            println!("  {} {:>3}. {}   ({})", ["....", "|...", "||..", "|||."][f.points as usize], i + 1, f.text, f.thought);
        }
        if let Some((n, why)) = &v.leave {
            println!("  would leave at {}: {why}", n + 1);
        }
        for (a, b) in v.dull() {
            println!("  too long without anything new: {} to {}", a + 1, b + 1);
        }
        println!("  would tell a friend: {}\n", if v.retell.is_empty() { "nothing" } else { &v.retell });
    }
    Ok(())
}

/// Sentences that are true of everything and interest nobody.
const DULL: [[&str; 3]; 4] = [
    ["The matter was discussed at several meetings.", "Different people had different opinions about it.", "Some time passed, and the work continued."],
    ["This happened in a region with several towns.", "The weather was normal for the season.", "Documents from the period mention it."],
    ["A number of offices were involved.", "Each of them had certain tasks.", "Reports were written and stored."],
    ["There was also some background to this.", "It had several reasons.", "Some of them were more important than others."],
];

/// How far can this viewer be trusted? The same good stories with three dull sentences hidden in them.
pub fn prove(s: &Studio, scripts: Vec<PathBuf>) -> Result<()> {
    let writer = s.writer.as_ref().context("no writer plug-in is set up")?;
    let n = scripts.len();
    let (mut lower, mut marked, mut left) = (0, 0, 0);
    println!("{:<40}{:>12}{:>12}{:>9}{:>8}", "story", "dull points", "the others", "marked", "leaves");
    for (k, f) in scripts.into_iter().enumerate() {
        let e = s.open(&f)?;
        let mut all = heard(&e.script);
        let at = all.len() * [2, 3, 1][k % 3] / 5 + 1;
        all.splice(at..at, DULL[k % DULL.len()].map(String::from));
        let v = viewer::watch(writer.as_ref(), &all, &|| true)?;
        let mean = |dull: bool| {
            let p: Vec<f32> = v.felt.iter().enumerate().filter(|(i, _)| (at..at + 3).contains(i) == dull).map(|x| f32::from(x.1.points)).collect();
            p.iter().sum::<f32>() / p.len().max(1) as f32
        };
        let found = v.dull().iter().any(|(a, b)| *a < at + 3 && *b >= at);
        // whoever leaves at the sentence after them left because of them
        let leaves = v.leave.as_ref().is_some_and(|l| (at..at + 4).contains(&l.0));
        lower += usize::from(mean(true) < mean(false));
        marked += usize::from(found);
        left += usize::from(leaves);
        println!("{:<40}{:>12.1}{:>12.1}{:>9}{:>8}", e.slug, mean(true), mean(false), if found { "yes" } else { "no" }, if leaves { "yes" } else { "no" });
    }
    println!("\nOf {n} stories: the dull sentences got fewer points in {lower}, were marked in {marked}, made the viewer leave in {left}.");
    Ok(())
}
