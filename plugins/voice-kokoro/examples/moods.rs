//! Says a sentence in every mood: cargo run --release -p voice-kokoro --example moods -- FOLDER VOICE "a ^sentence" [SPEED]
use studio_domain::acting::{MOODS, Manner};
use studio_domain::ports::Voice;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let k = voice_kokoro::Kokoro::load(std::path::Path::new("models/kokoro"), 6).unwrap();
    let text = a[3].replace('^', "");
    let stress: Vec<usize> = a[3].split_whitespace().enumerate().filter(|w| w.1.starts_with('^')).map(|w| w.0).collect();
    std::fs::create_dir_all(&a[1]).unwrap();
    for m in std::iter::once("").chain(MOODS.iter().map(|m| m.0)) {
        let t = std::time::Instant::now();
        let s = k.act(&text, &a[2], a.get(4).map_or(1.1, |s| s.parse().unwrap()), &Manner { mood: m.into(), stress: if m.is_empty() { vec![] } else { stress.clone() } }).unwrap();
        let name = if m.is_empty() { "plain" } else { m };
        let mut w = hound::WavWriter::create(format!("{}/{name}.wav", a[1]), hound::WavSpec { channels: 1, sample_rate: s.sample_rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }).unwrap();
        for v in &s.samples { w.write_sample((v.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap(); }
        w.finalize().unwrap();
        let rms = (s.samples.iter().map(|v| v * v).sum::<f32>() / s.samples.len() as f32).sqrt();
        let peak = s.samples.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        println!("{name:<9} {:.2} s  rms {:.1} dB  peak {peak:.2}  {:?}  {:?}", s.samples.len() as f32 / s.sample_rate as f32, 20.0 * rms.log10(), t.elapsed(), s.words.iter().map(|w| (w.1 * 100.0).round() / 100.0).collect::<Vec<_>>());
    }
}
