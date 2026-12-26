//! Everything a script can use.
use anyhow::Result;
use std::path::Path;

pub fn list(root: &Path, filter: Option<&str>) -> Result<()> {
    let t = studio_art::Theatre::load(root)?;
    let (a, b) = studio_domain::ports::Artist::vocabulary(&t);
    let keep = |v: Vec<String>| v.into_iter().filter(|n| filter.is_none_or(|f| n.contains(f))).collect::<Vec<_>>().join(" ");
    println!("ACTORS AND PROPS\n{}\n\nBACKGROUNDS\n{}\n\nSOUNDS\n{}", keep(a.into_iter().filter(|n| !n.starts_with("icon:")).collect()), keep(b), keep(studio_audio::sfx::NAMES.iter().map(|s| s.to_string()).collect()));
    if filter.is_some() {
        println!("\nICONS\n{}", keep(t.icon_names().into_iter().map(|n| format!("icon:{n}")).collect()));
    }
    Ok(())
}
