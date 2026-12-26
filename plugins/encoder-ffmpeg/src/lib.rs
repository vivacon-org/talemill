//! Plug: FFmpeg writes the video and measures the result.
mod codec;
mod colour;
mod film;
mod image;
mod measure;

use anyhow::Result;
use codec::{Codec, Wish};
use std::sync::OnceLock;

/// Writes films, single pictures, and measures finished films: three ports, one program.
pub struct Ffmpeg {
    wish: Wish,
    /// Found out when the first film is written; most commands write none.
    codec: OnceLock<Codec>,
}

impl Ffmpeg {
    /// "codec": auto, chip or x264. "crf" is the one scale for quality: lower is better.
    pub fn new(codec: &str, preset: &str, crf: u32) -> Result<Self> {
        Ok(Self { wish: Wish::read(codec, preset, crf)?, codec: OnceLock::new() })
    }

    fn codec(&self) -> Result<&Codec> {
        if self.codec.get().is_none() {
            let _ = self.codec.set(self.wish.choose()?);
        }
        self.codec.get().ok_or_else(|| anyhow::anyhow!("no codec"))
    }
}
