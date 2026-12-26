//! One picture -> a JPEG or PNG file, by the ending of its name.
use crate::Ffmpeg;
use anyhow::{Context, Result, bail};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use studio_domain::ports::{Frame, ImageFiles};

impl ImageFiles for Ffmpeg {
    fn save_image(&self, f: &Frame, out: &Path) -> Result<()> {
        let mut c = Command::new("ffmpeg")
            .args(["-y", "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", f.width, f.height), "-i", "-", "-frames:v", "1", "-q:v", "3"])
            .arg(out)
            .stdin(Stdio::piped())
            .spawn()
            .context("ffmpeg is not installed")?;
        c.stdin.take().context("ffmpeg input")?.write_all(&f.rgba)?;
        if !c.wait()?.success() {
            bail!("ffmpeg could not write {}", out.display());
        }
        Ok(())
    }
}
