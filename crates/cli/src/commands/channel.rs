//! Commands about a whole channel: does it look like a factory, and what could come next?
use anyhow::Result;
use studio_app::Studio;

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

pub fn ideas(s: &Studio, channel: &str) -> Result<()> {
    let c = s.channel(channel)?;
    let (have, used) = s.told(&c.id);
    for i in s.ideas(&c, &s.kind(&c.kind), &have, &used)? {
        println!("{}\n    {}", i.topic, i.hook);
    }
    Ok(())
}
