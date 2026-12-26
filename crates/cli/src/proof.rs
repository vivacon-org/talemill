//! 'studio test': proves the videos of tests/cases with code, without an AI.
use anyhow::Result;
use std::path::Path;
use std::time::Instant;
use studio_testkit::case;

/// A short table for people. Answers whether everything is right.
pub fn run(root: &Path, only: &str, accept: bool) -> Result<bool> {
    let t = Instant::now();
    let proof = case::run(root, only, accept)?;
    let rows = &proof.rows;
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let wide = rows.iter().map(|r| r.name.len()).max().unwrap_or(0);
    for r in rows {
        let mut facts: Vec<String> = [r.facts.clone()].into_iter().filter(|f| !f.is_empty()).collect();
        if r.pictures > 0 {
            facts.push(format!("{} picture{}", r.pictures, s(r.pictures)));
        }
        if r.taken > 0 {
            facts.push(format!("{} taken as new", r.taken));
        }
        println!("{} {:<wide$}  {}", if r.problems.is_empty() { "ok  " } else { "FAIL" }, r.name, facts.join(", "));
        for p in &r.problems {
            println!("       {p}");
        }
    }
    for f in &proof.unused {
        if accept {
            std::fs::remove_file(f)?;
        }
        println!("{} belongs to no case{}", f.display(), if accept { ": removed" } else { "; studio test --accept removes it" });
    }
    let failed = rows.iter().filter(|r| !r.problems.is_empty()).count();
    let pictures: usize = rows.iter().map(|r| r.pictures).sum();
    println!("\n{} case{}, {pictures} picture{}, {} in {:.1} s", rows.len(), s(rows.len()), s(pictures), if failed == 0 { "all right".to_string() } else { format!("{failed} FAILED") }, t.elapsed().as_secs_f32());
    Ok(failed == 0)
}
