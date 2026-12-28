//! How well can the voices be understood? Whisper listens to every line of a text.
//! cargo run --release -p voice-vieneu --example clear -- vi_truc_ly,vi_hai_dang 3 lines.txt [folder for the sounds]
use std::path::{Path, PathBuf};
use std::time::Instant;
use studio_domain::acting::Manner;
use studio_domain::ports::{Listener, Voice};
use studio_domain::review::misheard;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (takes, text) = (a[1].parse::<u32>()?, std::fs::read_to_string(&a[2])?);
    let dir = a.get(3).map_or_else(std::env::temp_dir, PathBuf::from);
    std::fs::create_dir_all(&dir)?;
    let v = voice_vieneu::Vieneu::new(Path::new("models/vieneu"), 4);
    let ear = asr_whisper::Whisper::new(Path::new("models/whisper/ggml-large-v3-turbo-q5_0.bin"), takes);
    let said = |t: &str| v.said(t, "").unwrap_or_default();
    for voice in a[0].split(',') {
        let (mut first, mut kept, mut long, mut words, mut spoke, mut heard, mut n) = (0.0, 0.0, 0.0, 0, 0.0, 0.0, 0);
        for (i, t) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
            let mut best = (f32::MAX, String::new());
            for take in 0..takes {
                let start = Instant::now();
                let s = v.again(t, voice, 1.0, &Manner::default(), take)?;
                spoke += start.elapsed().as_secs_f32();
                let file = dir.join(format!("{voice}-{i:02}-{take}.wav"));
                let mut w = hound::WavWriter::create(&file, hound::WavSpec { channels: 1, sample_rate: s.sample_rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int })?;
                for x in &s.samples {
                    w.write_sample((x.clamp(-1.0, 1.0) * 32767.0) as i16)?;
                }
                w.finalize()?;
                let start = Instant::now();
                let (wrong, bad) = misheard(&said(t), &said(&ear.transcribe(&file, "vi")?));
                heard += start.elapsed().as_secs_f32();
                if take == 0 {
                    first += wrong;
                    long += s.samples.len() as f32 / s.sample_rate as f32;
                    words += said(t).len();
                }
                if wrong < best.0 {
                    best = (wrong, bad.into_iter().map(|b| b.1).collect::<Vec<_>>().join(" "));
                }
                if best.0 <= 0.05 {
                    break;
                }
            }
            if best.0 > 0.0 {
                println!("    {:>3.0}% of line {}: {}", best.0 * 100.0, i + 1, best.1);
            }
            kept += best.0;
            n += 1;
        }
        let part = |x: f32| x / n.max(1) as f32 * 100.0;
        println!("{voice}: {:.1}% misheard at once, {:.1}% of what is kept; {:.1} syllables a second; {long:.0} s of sound, spoken in {spoke:.0} s, heard in {heard:.0} s", part(first), part(kept), words as f32 / long);
    }
    Ok(())
}
