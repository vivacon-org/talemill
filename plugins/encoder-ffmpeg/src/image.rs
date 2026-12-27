//! One picture -> a JPEG or PNG file, by the ending of its name.
use crate::Ffmpeg;
use anyhow::{Context, Result, bail};
use std::io::{Read, Write};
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

    fn smaller(&self, picture: &[u8], longest: u32) -> Result<Vec<u8>> {
        let mut c = Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-i", "pipe:0", "-frames:v", "1"])
            .args(["-vf", &format!("scale='min({longest},iw)':'min({longest},ih)':force_original_aspect_ratio=decrease"), "-q:v", "4", "-f", "mjpeg", "pipe:1"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .context("ffmpeg is not installed")?;
        let (mut to, mut from) = (c.stdin.take().context("ffmpeg input")?, c.stdout.take().context("ffmpeg output")?);
        let mut out = vec![];
        std::thread::scope(|s| {
            // both at once: neither side waits for the other. It may stop reading at the end of the picture
            s.spawn(move || to.write_all(picture));
            from.read_to_end(&mut out)
        })?;
        if !c.wait()?.success() || !out.starts_with(&[0xff, 0xd8]) {
            bail!("this picture cannot be read");
        }
        Ok(out)
    }
}
