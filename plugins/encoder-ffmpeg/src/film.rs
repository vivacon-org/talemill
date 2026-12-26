//! Frames -> a video file, through a pipe.
use crate::Ffmpeg;
use crate::colour::yuv420;
use anyhow::{Context, Result, bail, ensure};
use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use studio_domain::ports::{Encoder, Frame, FrameSink};

/// The pictures come in the colours of HD video already (colour.rs). This says so to the file:
/// without it, some players guess and show other colours.
const COLOURS: &str = "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709";

struct Sink {
    child: Child,
    /// Bytes of one packed picture.
    size: usize,
}

impl Encoder for Ffmpeg {
    fn open(&self, out: &Path, (w, h): (i32, i32), fps: u32, audio: Option<&Path>) -> Result<Box<dyn FrameSink>> {
        let mut c = Command::new("ffmpeg");
        c.args(["-y", "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "yuv420p"]);
        c.args(["-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-"]);
        if let Some(a) = audio {
            c.arg("-i").arg(a).args(["-map", "0:v", "-map", "1:a", "-c:a", "aac", "-b:a", "256k", "-shortest"]);
        }
        c.args(["-vf", COLOURS]).args(self.codec()?.arguments()).args(["-g", &(fps * 2).to_string(), "-movflags", "+faststart"]);
        let child = c.arg(out).stdin(Stdio::piped()).spawn().context("ffmpeg is not installed")?;
        Ok(Box::new(Sink { child, size: (w * h * 3 / 2) as usize }))
    }

    fn pack(&self, mut f: Frame) -> Frame {
        f.rgba = yuv420(&f.rgba, f.width as usize, f.height as usize);
        f
    }
}

impl FrameSink for Sink {
    fn push(&mut self, f: &Frame) -> Result<()> {
        ensure!(f.rgba.len() == self.size, "a picture of {}x{} does not fit into this film", f.width, f.height);
        self.child.stdin.as_mut().context("ffmpeg input")?.write_all(&f.rgba).context("ffmpeg stopped")
    }
    fn finish(mut self: Box<Self>) -> Result<()> {
        drop(self.child.stdin.take());
        if !self.child.wait()?.success() {
            bail!("ffmpeg failed");
        }
        Ok(())
    }
}
