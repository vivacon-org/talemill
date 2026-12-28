//! What does it hear? cargo run --release -p asr-whisper --example hear -- models/whisper/ggml-small.bin vi A.wav B.wav
use std::path::Path;
use studio_domain::ports::Listener;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let l = asr_whisper::Whisper::new(Path::new(&a[0]), 1);
    for f in &a[2..] {
        let start = std::time::Instant::now();
        let heard = l.transcribe(Path::new(f), if a[1] == "en" { "" } else { &a[1] }).unwrap();
        println!("{:<16} {:>5.1} s  {heard}", Path::new(f).file_stem().unwrap().to_string_lossy(), start.elapsed().as_secs_f32());
    }
}
