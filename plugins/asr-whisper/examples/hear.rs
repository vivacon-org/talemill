//! What does it hear? cargo run --release -p asr-whisper --example hear -- A.wav B.wav (16 bit, 48 kHz)
use std::path::Path;
use studio_domain::ports::Listener;
fn main() {
    let l = asr_whisper::Whisper::new(Path::new("models/whisper/ggml-small.en.bin"));
    for f in std::env::args().skip(1) {
        println!("{:<12} {}", Path::new(&f).file_stem().unwrap().to_string_lossy(), l.transcribe(Path::new(&f)).unwrap());
    }
}
