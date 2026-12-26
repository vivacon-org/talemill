//! Small pictures: read, save, compare. For the golden pictures in tests/golden.
use anyhow::{Context, Result, ensure};
use skia_safe::{AlphaType, ColorType, Data, EncodedImageFormat, Image, ImageInfo, image::CachingHint, images};
use std::path::Path;
use studio_domain::ports::Frame;

/// Colours are kept in steps of this size: files stay small, and another processor that
/// rounds in another way gives the same picture.
const STEP: u32 = 4;
/// A point counts as different when a colour is further away than this, of 255.
const NEAR: u8 = 12;
/// So much may be different: a few points at an edge, not a line that got thicker.
const FEW: f32 = 0.0005;
/// And so much on average, for changes that are everywhere but weak.
const WEAK: f32 = 0.12;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

/// How far two pictures are apart.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Difference {
    /// How much of the picture is different, 0 to 1.
    pub share: f32,
    /// The average of all colours, 0 to 255.
    pub mean: f32,
    /// Left, top, right and bottom of what is different, 0 to 1.
    pub place: [f32; 4],
}

impl Picture {
    /// A frame made smaller, "narrow" points along its short side: each point is the average
    /// of the points it stands for.
    pub fn small(f: &Frame, narrow: usize) -> Self {
        let (w, h) = (f.width as usize, f.height as usize);
        let k = (w.min(h) / narrow).max(1);
        let (width, height) = (w / k, h / k);
        let mut rgb = Vec::with_capacity(width * height * 3);
        let n = (k * k) as u32;
        for y in 0..height {
            for x in 0..width {
                for c in 0..3 {
                    let sum: u32 = (0..k).flat_map(|j| (0..k).map(move |i| (i, j))).map(|(i, j)| f.rgba[((y * k + j) * w + x * k + i) * 4 + c] as u32).sum();
                    rgb.push(((sum + n / 2) / n) as u8);
                }
            }
        }
        Self { width, height, rgb }
    }

    /// Only the steps of colour that are kept in the files.
    pub fn plain(mut self) -> Self {
        self.rgb.iter_mut().for_each(|v| *v = ((*v as u32 + STEP / 2) / STEP * STEP).min(255) as u8);
        self
    }

    pub fn read(file: &Path) -> Result<Self> {
        let raw = std::fs::read(file).with_context(|| file.display().to_string())?;
        let img = Image::from_encoded(Data::new_copy(&raw)).with_context(|| format!("{} is no picture", file.display()))?;
        let (w, h) = (img.width() as usize, img.height() as usize);
        let info = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut px = vec![0u8; w * h * 4];
        ensure!(img.read_pixels(&info, px.as_mut_slice(), w * 4, (0, 0), CachingHint::Disallow), "{} cannot be read", file.display());
        Ok(Self { width: w, height: h, rgb: px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect() })
    }

    pub fn png(&self) -> Result<Vec<u8>> {
        let info = ImageInfo::new((self.width as i32, self.height as i32), ColorType::RGBA8888, AlphaType::Opaque, None);
        let px: Vec<u8> = self.rgb.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        let img = images::raster_from_data(&info, Data::new_copy(&px), self.width * 4).context("picture")?;
        #[allow(deprecated)]
        let png = img.encode(None, EncodedImageFormat::PNG, None).context("png")?;
        Ok(png.as_bytes().to_vec())
    }

    pub fn save(&self, file: &Path) -> Result<()> {
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(file, self.png()?).with_context(|| file.display().to_string())
    }

    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.width + x) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    /// None = another size, so it cannot be compared.
    pub fn compare(&self, new: &Self) -> Option<Difference> {
        if (self.width, self.height) != (new.width, new.height) || self.rgb.len() != new.rgb.len() {
            return None;
        }
        let mean = self.rgb.iter().zip(&new.rgb).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() as f32 / self.rgb.len().max(1) as f32;
        let (mut n, mut b) = (0usize, [usize::MAX, usize::MAX, 0, 0]);
        for y in 0..self.height {
            for x in 0..self.width {
                if apart(self.at(x, y), new.at(x, y)) > NEAR {
                    n += 1;
                    b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
                }
            }
        }
        let (w, h) = (self.width as f32, self.height as f32);
        let place = if n == 0 { [0.0, 0.0, 1.0, 1.0] } else { [b[0] as f32 / w, b[1] as f32 / h, b[2] as f32 / w, b[3] as f32 / h] };
        Some(Difference { share: n as f32 / (w * h).max(1.0), mean, place })
    }

    /// old | new | what is different, in red.
    pub fn side_by_side(old: &Self, new: &Self) -> Self {
        const LINE: usize = 6;
        let (w, h) = (old.width.max(new.width), old.height.max(new.height));
        let point = |p: &Self, x: usize, y: usize| if x < p.width && y < p.height { p.at(x, y) } else { [128; 3] };
        let mut rgb = Vec::with_capacity((w * 3 + LINE * 2) * h * 3);
        for y in 0..h {
            for x in 0..w * 3 + LINE * 2 {
                let (part, i) = (x / (w + LINE), x % (w + LINE));
                rgb.extend(match part {
                    _ if i >= w => [255; 3],
                    0 => point(old, i, y),
                    1 => point(new, i, y),
                    _ => {
                        let (a, b) = (point(old, i, y), point(new, i, y));
                        // the picture stays visible as a pale shadow, to find the place
                        let grey = 200 + (a.iter().map(|v| *v as u32).sum::<u32>() / 14) as u8;
                        match apart(a, b) {
                            0 => [grey; 3],
                            d if d <= NEAR => [250, 210, 120],
                            d => [160 + d / 3, 30, 40],
                        }
                    }
                });
            }
        }
        Self { width: w * 3 + LINE * 2, height: h, rgb }
    }
}

fn apart(a: [u8; 3], b: [u8; 3]) -> u8 {
    (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
}

impl Difference {
    pub fn is_small(&self) -> bool {
        self.share <= FEW && self.mean <= WEAK
    }
    /// "3.1 % of it is different, at the top left (x 10-40 %, y 5-20 %)"
    pub fn text(&self) -> String {
        if self.share <= FEW {
            return format!("all of it is a little different ({:.1} of 255 on average)", self.mean);
        }
        let [l, t, r, b] = self.place;
        let third = |a: f32, z: f32, names: [&'static str; 3]| if z - a > 0.67 { "" } else { names[(((a + z) / 2.0 * 3.0) as usize).min(2)] };
        let (v, h) = (third(t, b, ["top", "middle", "bottom"]), third(l, r, ["left", "middle", "right"]));
        let at = match (v, h) {
            ("", "") => "everywhere".to_string(),
            (a, b) if a == b => "in the middle".into(),
            (a, "") | ("", a) => format!("{} the {a}", if a == "middle" { "in" } else { "at" }),
            (a, b) => format!("at the {a} {b}"),
        };
        let p = |v: f32| (v * 100.0).round();
        format!("{:.1} % of it is different, {at} (x {}-{} %, y {}-{} %)", self.share * 100.0, p(l), p(r), p(t), p(b))
    }
}
