//! What makes a video slow?
use anyhow::Result;
use std::time::Instant;
use studio_app::Studio;
use studio_app::film::Reel;
use studio_domain::storyboard::Aspect;

pub fn speed(s: &Studio, script: &str) -> Result<()> {
        let b = s.plan(&s.find(script)?)?;
    let t = Instant::now();
    let n = s.film_maker().draw_only(&b, Aspect::Tall, 20.0)?;
    println!("{n} frames in {:.1}s = {:.0} frames/s", t.elapsed().as_secs_f32(), n as f32 / t.elapsed().as_secs_f32());
    Ok(())
}

/// Every step of making a video, one after the other, so that the times do not mix.
pub fn profile(s: &Studio, script: &str, secs: f32) -> Result<()> {
    let e = s.find(script)?;
    let room = std::env::temp_dir().join(format!("video-studio-profile-{}", std::process::id()));
    std::fs::create_dir_all(&room)?;
    let mut rows: Vec<(&str, f32, String)> = vec![];
    let mut time = |name: &'static str, note: String, start: Instant| rows.push((name, start.elapsed().as_secs_f32(), note));
    let lines: Vec<(String, String)> = e.script.scenes.iter().flat_map(|x| x.lines.iter().map(move |l| (x, l))).map(|(x, l)| (l.spoken_text(), e.script.voice_of(x, &l.who).unwrap_or(e.script.get("voice")).to_string())).collect();
    let t = Instant::now();
    // past the cache: a new video has every sentence new
    let mut spoken = 0.0;
    for (text, voice) in &lines {
        let sp = s.voice.speak(text, if voice.is_empty() { "am_michael" } else { voice }, 1.1)?;
        spoken += sp.samples.len() as f32 / sp.sample_rate as f32;
    }
    time("voice", format!("{} sentences, {spoken:.0} s of speech", lines.len()), t);
    // once for the cache, which may be empty, and once for the clock
    s.board(&e)?;
    let t = Instant::now();
    let mut b = s.board(&e)?;
    let whole = b.duration;
    time("storyboard", "with the voice from the cache".into(), t);
    let t = Instant::now();
    let wav = room.join("sound.wav");
    s.sound_to(&b, &wav)?;
    time("sound mix", format!("{whole:.0} s"), t);
    let part = secs.min(whole);
    let up = whole / part;
    let t = Instant::now();
    let n = s.film_maker().draw_only(&b, Aspect::Tall, part)?;
    let draw = t.elapsed().as_secs_f32();
    time("drawing, tall", format!("{n} frames, {:.0} a second", n as f32 / draw), t);
    b.duration = part;
    let t = Instant::now();
    let film = s.film_maker().make(&Reel { dir: &room, slug: &e.slug, aspect: Aspect::Tall, scale: 1.0 }, &b, &wav, &|_| true)?;
    time("drawing + file, tall", format!("{part:.0} s; the file alone costs {:.1} s more than drawing", (t.elapsed().as_secs_f32() - draw).max(0.0)), t);
    let t = Instant::now();
    s.meter.probe(&film)?;
    time("measuring the file", String::new(), t);
    if let Some(l) = s.listener.as_ref() {
        let t = Instant::now();
        l.transcribe(&wav, e.script.get("language"))?;
        time("listening to it", format!("{whole:.0} s of sound"), t);
    }
    std::fs::remove_dir_all(room)?;
    println!("{}: {whole:.0} s\n", e.slug);
    for (name, secs, note) in &rows {
        println!("{name:<24}{secs:>7.1} s   {note}");
    }
    let get = |n: &str| rows.iter().find(|r| r.0 == n).map_or(0.0, |r| r.1);
    // the listener works while the films are drawn
    let films = 2.0 * get("drawing + file, tall") * up;
    println!("\nA whole new video, tall and wide, without the writer: about {:.0} s", get("voice") + get("storyboard") + get("sound mix") + films.max(get("listening to it")));
    println!("How long the writer took for a video: the note \"writer\" of the video in the database. To compare writers: studio bench");
    Ok(())
}
