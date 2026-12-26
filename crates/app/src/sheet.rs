//! Frames side by side, to look at a video in one glance.
use anyhow::{Context, Result};
use rayon::prelude::*;
use studio_domain::ports::{Artist, Frame};
use studio_domain::storyboard::{Aspect, Storyboard};

const GAP: usize = 6;

pub fn sheet(artist: &dyn Artist, b: &Storyboard, aspect: Aspect, times: &[f32], cols: usize, scale: f32) -> Result<Frame> {
    let frames = times.par_iter().map(|t| artist.frame(b, aspect, *t, scale)).collect::<Result<Vec<_>>>()?;
    beside(&frames, cols.max(1)).context("no frames")
}

fn beside(frames: &[Frame], cols: usize) -> Option<Frame> {
    let first = frames.first()?;
    let (w, h) = (first.width as usize, first.height as usize);
    let (sw, sh) = (cols * (w + GAP), frames.len().div_ceil(cols) * (h + GAP));
    let mut rgba = vec![255u8; sw * sh * 4];
    for (i, f) in frames.iter().enumerate() {
        let (x, y) = ((i % cols) * (w + GAP), (i / cols) * (h + GAP));
        for r in 0..h {
            let d = ((y + r) * sw + x) * 4;
            rgba[d..d + w * 4].copy_from_slice(&f.rgba[r * w * 4..(r + 1) * w * 4]);
        }
    }
    Some(Frame { width: sw as i32, height: sh as i32, rgba, boxes: vec![] })
}
