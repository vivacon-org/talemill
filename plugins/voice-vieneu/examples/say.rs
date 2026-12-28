//! cargo run --release -p voice-vieneu --example say -- models/vieneu vi_truc_ly out.wav "Xin chào!" [threads]
use studio_domain::ports::Voice;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let v = voice_vieneu::Vieneu::new(a[0].as_ref(), a.get(4).and_then(|t| t.parse().ok()).unwrap_or(8));
    for round in 0..2 {
        let start = std::time::Instant::now();
        let s = v.speak(&a[3], &a[1], 1.0)?;
        println!("round {round}: {:.2} s of sound in {:.2} s", s.samples.len() as f32 / s.sample_rate as f32, start.elapsed().as_secs_f32());
        if round == 1 {
            for (w, t) in a[3].split_whitespace().zip(&s.words) {
                println!("{:5.2} {:5.2} {w}", t.0, t.1);
            }
            // 16 bit, one channel, by hand: a plug-in needs no library for this
            let data: Vec<u8> = s.samples.iter().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
            let mut f = b"RIFF".to_vec();
            f.extend((36 + data.len() as u32).to_le_bytes());
            f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
            f.extend(s.sample_rate.to_le_bytes());
            f.extend((s.sample_rate * 2).to_le_bytes());
            f.extend(b"\x02\0\x10\0data");
            f.extend((data.len() as u32).to_le_bytes());
            f.extend(data);
            std::fs::write(&a[2], f)?;
        }
    }
    Ok(())
}
