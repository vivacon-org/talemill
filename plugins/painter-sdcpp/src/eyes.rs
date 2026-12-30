//! Closed eyes: only a square around the face is painted again, and laid over the picture. So it takes a
//! quarter of the time, and nothing else can change.
use image::{GrayImage, RgbImage, imageops, imageops::FilterType};
use studio_domain::painting::{FACE, bounds, head, heads};

/// The square around a large face: left, top and side, in points of the picture.
pub fn place(mask: Option<&GrayImage>, (w, h): (u32, u32)) -> (u32, u32, u32) {
    let body = mask.and_then(|m| {
        let k = 256.0 / m.width().max(m.height()) as f32;
        let m = imageops::resize(m, ((m.width() as f32 * k) as u32).max(1), ((m.height() as f32 * k) as u32).max(1), FilterType::Triangle);
        let (mw, mh) = (m.width() as usize, m.height() as usize);
        let b = bounds(mw, mh, |i| m.as_raw()[i] > 127)?;
        let f = head(mw, mh, b, |i| m.as_raw()[i] > 127);
        // the eyes are lower than the middle of a head with its hat and hair
        Some(((f[0] + f[2]) / 2.0, b[1] + (b[3] - b[1]) * 0.34, (f[2] - f[0]) * 1.5))
    });
    let (x, y, wide) = body.unwrap_or(((FACE[0] + FACE[2]) / 2.0, (FACE[1] + FACE[3]) / 2.0, (FACE[2] - FACE[0]) * 1.6));
    let (fw, fh) = (w as f32, h as f32);
    let side = (wide * fw).clamp(fw.min(fh) * 0.4, fw.min(fh));
    let at = |c: f32, all: f32| (c * all - side / 2.0).clamp(0.0, all - side) as u32;
    (at(x, fw), at(y, fh), side as u32)
}

/// How wide the head is, with its hair, as a part of the picture's long side; 0 = nobody is there.
pub fn wide(mask: &GrayImage) -> f32 {
    let k = 256.0 / mask.width().max(mask.height()) as f32;
    let m = imageops::resize(mask, ((mask.width() as f32 * k) as u32).max(1), ((mask.height() as f32 * k) as u32).max(1), FilterType::Triangle);
    let (w, h) = (m.width() as usize, m.height() as usize);
    let there = |i: usize| m.as_raw()[i] > 127;
    bounds(w, h, there).and_then(|b| heads(w, h, b, there).first().copied()).map_or(0.0, |f| (f[2] - f[0]) * w as f32 / w.max(h) as f32)
}

/// Lays the new part over the picture, in the colours that the picture had there.
pub fn lay(whole: &mut RgbImage, part: &RgbImage, (x, y): (u32, u32)) {
    let (w, h) = part.dimensions();
    // most of it did not change, so what is usually different is the painter's mistake
    let shift: [i16; 3] = std::array::from_fn(|c| {
        let mut all: Vec<i16> = part.enumerate_pixels().step_by(37).map(|(px, py, p)| whole.get_pixel(x + px, y + py).0[c] as i16 - p.0[c] as i16).collect();
        all.sort_unstable();
        all.get(all.len() / 2).copied().unwrap_or(0)
    });
    let soft = w as f32 * 0.08;
    for (px, py, p) in part.enumerate_pixels() {
        let edge = px.min(py).min(w - 1 - px).min(h - 1 - py) as f32;
        let k = (edge / soft).min(1.0);
        let was = whole.get_pixel_mut(x + px, y + py);
        for c in 0..3 {
            let new = (p.0[c] as i16 + shift[c]).clamp(0, 255) as f32;
            was.0[c] = (was.0[c] as f32 * (1.0 - k) + new * k) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Luma, Rgb};

    #[test]
    fn the_square_is_around_the_face() {
        // shoulders below, a head above them, a little to the right
        let m = GrayImage::from_fn(576, 1024, |x, y| Luma([if (y > 200 && (250..450).contains(&x)) || y > 620 { 255 } else { 0 }]));
        let (x, y, side) = place(Some(&m), (1440, 2560));
        // eyes are a third down from the hat
        assert!(x < 700 && x + side > 1050 && y < 1000 && y + side > 1350 && x + side <= 1440, "{x} {y} {side}");
        // the head of somebody near is wide, and of somebody far away it is not
        let far = GrayImage::from_fn(576, 1024, |x, y| Luma([if (400..900).contains(&y) && (250..350).contains(&x) { 255 } else { 0 }]));
        assert!(wide(&m) > 0.17 && wide(&far) < 0.12 && wide(&GrayImage::new(64, 64)) == 0.0, "{} {}", wide(&m), wide(&far));
        // nobody was found: the middle, a little above
        let (x, y, side) = place(None, (2560, 2560));
        assert!(x > 200 && x + side < 2360 && y + side / 2 < 1280 && side > 1000);
    }

    #[test]
    fn only_what_changed_is_different() {
        let mut whole = RgbImage::from_pixel(200, 300, Rgb([100, 120, 140]));
        // the painter made everything a little darker, and closed an eye
        let part = RgbImage::from_fn(100, 100, |x, y| if (40..60).contains(&x) && (45..55).contains(&y) { Rgb([10, 10, 10]) } else { Rgb([92, 112, 130]) });
        lay(&mut whole, &part, (50, 60));
        assert_eq!((whole.get_pixel(90, 90).0, whole.get_pixel(10, 10).0, whole.get_pixel(51, 61).0), ([100, 120, 140], [100, 120, 140], [100, 120, 140]));
        assert!(whole.get_pixel(100, 110).0[0] < 30);
    }
}
