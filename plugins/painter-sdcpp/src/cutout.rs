//! Finds the figure in a drawing, with the model anime-seg (ISNet, Apache-2.0). So the figure and what
//! is behind it can move apart, as on the glass plates of an old cartoon.
use anyhow::{Result, anyhow, ensure};
use image::{DynamicImage, GrayImage, ImageFormat, Luma, imageops, imageops::FilterType};
use ort::{session::Session, value::Tensor};
use std::io::Cursor;
use std::path::Path;

/// The model sees a square of this size.
const SIDE: u32 = 1024;
/// The mask of a picture is this large on its long side: its edge is soft anyway.
const LONG: u32 = 1280;

fn e<E: std::fmt::Display>(x: E) -> anyhow::Error {
    anyhow!("{x}")
}

pub struct Cutter(Session);

impl Cutter {
    pub fn load(model: &Path) -> Result<Self> {
        Ok(Self(studio_onnx::session(model, 4)?))
    }

    /// White where the figure is, as PNG; empty when nobody is there, or when nothing else is.
    pub fn figure(&mut self, picture: &DynamicImage) -> Result<Vec<u8>> {
        let (w, h) = fit(picture.width(), picture.height(), SIDE);
        let (x, y) = ((SIDE - w) / 2, (SIDE - h) / 2);
        let small = picture.resize_exact(w, h, FilterType::Triangle).to_rgb8();
        let n = SIDE as usize;
        let mut input = vec![0f32; 3 * n * n];
        for (px, py, p) in small.enumerate_pixels() {
            for c in 0..3 {
                input[c * n * n + (py + y) as usize * n + (px + x) as usize] = p.0[c] as f32 / 255.0;
            }
        }
        let name = self.0.inputs().first().ok_or_else(|| anyhow!("the model has no input"))?.name().to_string();
        let out = self.0.run(ort::inputs![name.as_str() => Tensor::from_array(([1usize, 3, n, n], input)).map_err(e)?]).map_err(e)?;
        let mask = out[0].try_extract_tensor::<f32>().map_err(e)?.1;
        ensure!(mask.len() == n * n, "the model gave a mask of another size");
        let square = GrayImage::from_fn(w, h, |px, py| Luma([(mask[(py + y) as usize * n + (px + x) as usize].clamp(0.0, 1.0) * 255.0) as u8]));
        let part = square.pixels().filter(|p| p.0[0] > 127).count() as f32 / (w * h) as f32;
        if !(0.015..0.93).contains(&part) {
            return Ok(vec![]);
        }
        let (w, h) = fit(picture.width(), picture.height(), LONG);
        let mut png = vec![];
        imageops::resize(&square, w, h, FilterType::Triangle).write_to(&mut Cursor::new(&mut png), ImageFormat::Png)?;
        Ok(png)
    }
}

/// As large as it can be in a square of this size.
fn fit(w: u32, h: u32, side: u32) -> (u32, u32) {
    let k = side as f32 / w.max(h) as f32;
    (((w as f32 * k).round() as u32).clamp(1, side), ((h as f32 * k).round() as u32).clamp(1, side))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_picture_keeps_its_shape() {
        assert_eq!((super::fit(576, 1024, 1024), super::fit(2240, 1680, 1280)), ((576, 1024), (1280, 960)));
    }
}
