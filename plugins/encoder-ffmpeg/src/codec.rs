//! Who compresses the pictures: the chip that many computers have for it, or the processor.
//!
//! Measured on an M5 with 240 frames of a real video, 1080 x 1920 (VMAF: 100 = like the original):
//!
//! | | VMAF | worst frame | Mbit/s | processor |
//! |---|---|---|---|---|
//! | x264, faster, CRF 18 | 97.0 | 94.6 | 6.2 | all cores |
//! | chip, quality 72 | 97.6 | 95.8 | 6.2 | free for drawing |
//! | chip, quality 80 | 98.1 | 96.5 | 9.9 | free for drawing |
use anyhow::{Result, bail, ensure};
use std::process::{Command, Stdio};

/// The chip of a Mac, as FFmpeg calls it.
const CHIP: &str = "h264_videotoolbox";

#[derive(Debug, Clone, PartialEq)]
pub enum Codec {
    /// "quality" from 1 to 100, higher is better.
    Chip { quality: u32 },
    /// "crf": lower is better.
    X264 { preset: String, crf: u32 },
}

/// What studio.toml asks for.
pub struct Wish {
    chip: Option<bool>,
    preset: String,
    crf: u32,
}

impl Wish {
    pub fn read(codec: &str, preset: &str, crf: u32) -> Result<Self> {
        let chip = match codec {
            "auto" => None,
            "chip" => Some(true),
            "x264" => Some(false),
            x => bail!("studio.toml: codec is \"auto\", \"chip\" or \"x264\", not \"{x}\""),
        };
        Ok(Self { chip, preset: preset.into(), crf })
    }

    /// Without a wish the chip does it, if there is one that works.
    pub fn choose(&self) -> Result<Codec> {
        let chip = Codec::Chip { quality: chip_quality(self.crf) };
        if self.chip != Some(false) && works(&chip) {
            return Ok(chip);
        }
        ensure!(self.chip != Some(true), "studio.toml: this computer has no chip that writes video; take codec = \"auto\"");
        Ok(Codec::X264 { preset: self.preset.clone(), crf: self.crf })
    }
}

impl Codec {
    pub fn arguments(&self) -> Vec<String> {
        let v = match self {
            Self::Chip { quality } => vec!["-c:v".into(), CHIP.into(), "-q:v".into(), quality.to_string()],
            Self::X264 { preset, crf } => vec!["-c:v".into(), "libx264".into(), "-preset".into(), preset.clone(), "-crf".into(), crf.to_string()],
        };
        v.into_iter().chain(["-profile:v".into(), "high".into()]).collect()
    }
}

/// CRF 18 is 80 on the scale of the chip.
fn chip_quality(crf: u32) -> u32 {
    (80 + (18 - crf.min(51) as i32) * 5 / 2).clamp(20, 95) as u32
}

/// Writes a few empty pictures to nowhere: a list of names does not say what works.
fn works(c: &Codec) -> bool {
    Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=s=640x360:d=0.2:r=30", "-pix_fmt", "yuv420p"])
        .args(c.arguments())
        .args(["-f", "null", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_scale_for_both() {
        assert_eq!([0, 14, 18, 23, 51].map(chip_quality), [95, 90, 80, 68, 20]);
        assert!(Wish::read("mp3", "faster", 18).is_err());
        assert_eq!(Wish::read("x264", "slow", 16).unwrap().choose().unwrap(), Codec::X264 { preset: "slow".into(), crf: 16 });
        // whatever this computer has, "auto" finds something
        assert!(Wish::read("auto", "faster", 18).unwrap().choose().is_ok());
    }
}
