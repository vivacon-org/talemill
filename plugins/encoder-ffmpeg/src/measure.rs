//! What a finished film is like: size, length, volume, black or frozen pictures, silence.
use crate::Ffmpeg;
use anyhow::Result;
use std::path::Path;
use std::process::Command;
use studio_domain::ports::{MediaFacts, Meter};

impl Meter for Ffmpeg {
    fn probe(&self, file: &Path) -> Result<MediaFacts> {
        let mut m = outside(file)?;
        inside(file, &mut m)?;
        Ok(m)
    }
    fn sound(&self, film: &Path, wav: &Path) -> Result<()> {
        let o = Command::new("ffmpeg").args(["-hide_banner", "-v", "error", "-y", "-i"]).arg(film).args(["-vn", "-c:a", "pcm_s16le"]).arg(wav).output()?;
        anyhow::ensure!(o.status.success(), "FFmpeg cannot read the sound of {}: {}", film.display(), String::from_utf8_lossy(&o.stderr).trim());
        Ok(())
    }
}

/// What the file says about itself.
fn outside(file: &Path) -> Result<MediaFacts> {
    let o = Command::new("ffprobe").args(["-v", "error", "-show_entries", "format=duration:stream=width,height,codec_type", "-of", "json"]).arg(file).output()?;
    let v: serde_json::Value = serde_json::from_slice(&o.stdout)?;
    let mut m = MediaFacts { duration: v["format"]["duration"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0.0), ..Default::default() };
    for s in v["streams"].as_array().into_iter().flatten() {
        if let (Some(w), Some(h)) = (s["width"].as_i64(), s["height"].as_i64()) {
            (m.width, m.height) = (w as i32, h as i32);
        }
    }
    Ok(m)
}

/// What is seen and heard when it plays.
fn inside(file: &Path, m: &mut MediaFacts) -> Result<()> {
    let o = Command::new("ffmpeg")
        .args(["-hide_banner", "-nostats", "-i"])
        .arg(file)
        .args(["-vf", "scale=320:-2,blackdetect=d=0.2:pix_th=0.08,freezedetect=n=-58dB:d=1", "-af", "silencedetect=n=-45dB:d=0.6,ebur128=peak=true", "-f", "null", "-"])
        .output()?;
    read(&String::from_utf8_lossy(&o.stderr), m);
    Ok(())
}

fn read(log: &str, m: &mut MediaFacts) {
    let after = |l: &str, k: &str| l.split(k).nth(1).and_then(|r| r.trim_start().split(|c: char| c.is_whitespace()).next()?.parse::<f32>().ok());
    let mut summary = false;
    for l in log.lines() {
        if let Some(d) = after(l, "black_duration:") {
            m.black_seconds += d;
        }
        if let Some(d) = after(l, "freeze_duration:") {
            m.longest_freeze = m.longest_freeze.max(d);
        }
        if let Some(d) = after(l, "silence_duration:") {
            m.longest_silence = m.longest_silence.max(d);
        }
        summary |= l.contains("Summary:");
        if summary {
            if let Some(d) = after(l, " I:") {
                m.loudness = d;
            }
            if let Some(d) = after(l, "Peak:") {
                m.true_peak = d;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_film_gives_its_sound() {
        let dir = std::env::temp_dir().join(format!("studio-sound-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (film, wav) = (dir.join("a.mp4"), dir.join("a.wav"));
        let made = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=d=1:r=48000", "-f", "lavfi", "-i", "color=s=64x64:d=1", "-c:a", "aac"]).arg(&film).status().unwrap();
        assert!(made.success());
        let f = Ffmpeg::new("x264", "faster", 18).unwrap();
        f.sound(&film, &wav).unwrap();
        let bytes = std::fs::read(&wav).unwrap();
        // the listener reads WAV with 16 bits: one second of one voice is 96,000 bytes
        assert!(bytes.starts_with(b"RIFF") && (90_000..110_000).contains(&bytes.len()), "{} bytes", bytes.len());
        assert!(f.sound(&dir.join("no.mp4"), &wav).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn reads_what_ffmpeg_says() {
        let mut m = MediaFacts::default();
        read("[blackdetect] black_start:0 black_end:0.5 black_duration:0.5\nlavfi.freezedetect.freeze_duration: 1.4\n[silencedetect] silence_end: 9 | silence_duration: 0.8\n I: -70.0 LUFS\nSummary:\n  Integrated loudness:\n    I:         -14.1 LUFS\n  True peak:\n    Peak:       -1.2 dBFS\n", &mut m);
        assert_eq!((m.black_seconds, m.longest_freeze, m.longest_silence, m.loudness, m.true_peak), (0.5, 1.4, 0.8, -14.1, -1.2));
    }
}
