//! People who move. Two models share the work, because none does it alone on a small computer: AniSora
//! V3.2 (made for Japanese animation, Apache-2.0) moves the picture in a tiny rough clip, and FLUX.2
//! klein draws every moment of it anew, with clean lines. So the clip only has to know where everything
//! goes, and it may be as small as a stamp and as smudged as it likes.
use crate::{eyes, jpeg};
use crate::run::{Room, run};
use anyhow::{Context, Result, ensure};
use image::{DynamicImage, GrayImage, ImageFormat, Luma, Rgb, Rgb32FImage, RgbImage, imageops, imageops::FilterType};
use std::path::{Path, PathBuf};
use std::process::Command;
use studio_domain::ports::{Moved, Moving};

/// What has to be there besides the painter.
pub const PARTS: [&str; 4] = ["moves-high.gguf", "moves-low.gguf", "moves-words.gguf", "moves-eyes.safetensors"];

/// The clip has 16 pictures a second; it can only make 4n + 1 of them. Every second one becomes a drawing.
const FRAMES: usize = 33;
const EVERY: usize = 2;
/// So much of a picture may be different, and it still is the same drawing.
const SAME: f32 = 0.006;
/// So much of a body has to move before the movement has begun, and nobody waits longer for it than this
/// many moments.
const BEGUN: f32 = 0.12;
const WAIT: usize = 2;

/// Words that name something (closed eyes, an open mouth) would put it into every drawing.
const CLEAN: &str = "Japanese TV anime film still, crisp clean black ink lines, flat cel colours. Clean up image 1 and change nothing in it: the same pose, the same face, the same hands, the same things in the same places. Where image 1 is smudged, blurred or see-through, draw it complete, with closed black outlines around the body, the clothes and the shoes.";
const PERSON: &str = " The expression of the face, the eyes and the mouth are exactly those of image 1. Image 2 only shows who it is.";
/// A portrait makes a small face right, but in a large one its calm look would win over every expression. A
/// head that is wider than this part of the picture's long side is clear enough in the clip.
const LARGE: f32 = 0.25;

/// The drawings with the portrait, and those without it.
const FAR: &str = "far-%03d.png";
const NEAR: &str = "near-%03d.png";

/// How large the clip is: small, because it takes four minutes also so.
fn rough(w: u32, h: u32) -> (u32, u32) {
    match w.cmp(&h) {
        std::cmp::Ordering::Less => (256, 448),
        std::cmp::Ordering::Equal => (336, 336),
        std::cmp::Ordering::Greater => (448, 256),
    }
}

/// The sentence that says what is to be seen. The words come from a story, and they stand in a program here:
/// so only letters, numbers and the most usual signs stay.
fn shows(see: &str) -> String {
    let see: String = see.chars().map(|c| if c.is_alphanumeric() || ",.;'-".contains(c) { c } else { ' ' }).collect();
    let see = see.split_whitespace().collect::<Vec<_>>().join(" ");
    let see = see.trim_end_matches(['.', ' ']);
    if see.is_empty() { String::new() } else { format!(" It shows this: {see}.") }
}

/// A string of the program's own language.
fn quoted(p: &Path) -> String {
    format!("{:?}", p.to_string_lossy())
}

fn list(files: &[PathBuf]) -> String {
    files.iter().map(|f| quoted(f)).collect::<Vec<_>>().join(", ")
}

/// Draws every rough picture anew. It does not begin with nothing, but with the rough picture under a
/// lot of noise: enough that the smudges are gone, and so little that the face keeps its expression.
/// Two steps are enough, and the models are loaded only once. "far" are the pictures in which a face is
/// small: for these the painter looks at the portrait too. "see" says what the picture shows.
fn draw(models: &Path, see: &str, far: Option<(&[PathBuf], &Path)>, near: &[PathBuf], out: &Path, (w, h): (u32, u32), seed: u64) -> String {
    let see = shows(see);
    let part = |v: u32| (v as f32 * 0.72 / 16.0).round() as u32 * 16;
    let all = |files: &[PathBuf], cond: &str, like: &str, name: &str| format!("map([{}], process = draw, model = model, vae = vae, cond = {cond}, like = {like}, out = {})", list(files), quoted(&out.join(name)));
    let words = |name: &str, more: &str| format!("    {name} = encode_prompt(text, \" {CLEAN}{see}{more}\", width = {w}, height = {h}, clip_skip = -1)\n");
    let (mut before, mut maps) = (String::new(), vec![]);
    if let Some((files, who)) = far.filter(|f| !f.0.is_empty()) {
        before += &words("person", PERSON);
        before += &format!("    who = vae_to_dit_latents(vae, vae_encode(vae, image::to_f32(image::load({}, channels = 3), channels = 3), rng = make_rng(\"cuda\", seed = 7)))\n", quoted(who));
        maps.push(all(files, "person", "[who]", FAR));
    }
    if !near.is_empty() {
        before += &words("alone", "");
        maps.push(all(near, "alone", "[]", NEAR));
    }
    let maps = if maps.len() == 2 { format!("list::concat({})", maps.join(", ")) } else { maps.concat() };
    format!(
        r#"# version: 0.0.0
fn draw(path, model, vae, cond, like, out) {{
    pix = image::to_f32(image::load(path, channels = 3), channels = 3)
    r = make_rng("cuda", seed = {seed})
    rough = vae_to_dit_latents(vae, vae_encode(vae, tensor::interpolate(pix, size = [{rw}, {rh}], mode = "bilinear"), rng = r))
    base = vae_to_dit_latents(vae, vae_encode(vae, tensor::interpolate(pix, size = [{w}, {h}], mode = "bilinear"), rng = r))
    pos = predictor(model, cond, circular_x = false, circular_y = false, guidance = 3.5, prediction = "auto", ref_latents = list::concat([rough], like), ref_index_mode = "increase", force_ref_timestep_zero = false)
    all = make_sigmas(pos, latent = base, steps = 4, scheduler = "flux2")
    sig = tensor::concat([all[1:2], all[3:]], axis = 0)
    rng = make_rng("cuda", seed = {seed})
    start = add_noise(pos, base, tensor::randn_like(base, rng = rng), sigma = sig[0])
    latent = sample(start, sig, predict = pos, method = "euler", rng = rng, eta = 0.0)
    return image::save(out, vae_decode(vae, dit_to_vae_latents(vae, latent)))
}}
fn main() {{
    model = load_dit({klein}, family = "flux2_klein")
    text = load_text_encoder({qwen}, family = "flux2_klein")
    vae = load_vae({vae}, family = "flux2_klein")
{before}    return {maps}
}}
"#,
        rw = part(w),
        rh = part(h),
        klein = quoted(&models.join("klein.gguf")),
        qwen = quoted(&models.join("qwen3.gguf")),
        vae = quoted(&models.join("vae.safetensors")),
    )
}

/// Makes all drawings four times larger.
fn enlarge(models: &Path, files: &[PathBuf], out: &Path) -> String {
    format!(
        r#"# version: 0.0.0
fn big(path, up) {{ return image::save({}, upscale(up, image::load(path, channels = 3))) }}
fn main() {{
    up = load_upscaler({})
    return map([{}], process = big, up = up)
}}
"#,
        quoted(&out.join("%03d.png")),
        quoted(&models.join("sharp.pth")),
        list(files)
    )
}

/// How different two points are, 0-255.
fn apart(a: &Rgb<u8>, b: &Rgb<u8>) -> u8 {
    (0..3).map(|c| a.0[c].abs_diff(b.0[c])).max().unwrap_or(0)
}

/// Where something moved between two rough pictures; their noise does not count.
fn moved(a: &RgbImage, b: &RgbImage, soft: f32) -> GrayImage {
    let d = GrayImage::from_fn(a.width(), a.height(), |x, y| Luma([apart(a.get_pixel(x, y), b.get_pixel(x, y))]));
    imageops::blur(&d, soft)
}

/// How many rough pictures nobody misses at the beginning: waves may roll and leaves may fall, but whoever
/// is in the picture has not begun yet. At least half of the clip stays.
fn idle(rough: &[RgbImage], body: Option<&GrayImage>) -> usize {
    let there = |x: u32, y: u32| body.is_none_or(|b| b.get_pixel(x, y).0[0] > 127);
    let begun = rough.iter().position(|r| {
        let d = moved(&rough[0], r, 1.5);
        let (all, some) = d.enumerate_pixels().filter(|(x, y, _)| there(*x, *y)).fold((0u32, 0u32), |(a, s), (_, _, p)| (a + 1, s + u32::from(p.0[0] > 16)));
        some as f32 > all as f32 * BEGUN
    });
    // nobody moves at all: then the waves are what there is to see
    begun.map_or(0, |n| n.saturating_sub(WAIT)).min(rough.len() / 2)
}

/// Which rough pictures need a drawing, and which drawing is seen when.
fn choose(rough: &[RgbImage]) -> (Vec<usize>, Vec<usize>) {
    let (mut keep, mut shown) = (vec![0usize], vec![0usize]);
    for i in 1..rough.len() {
        let d = moved(&rough[keep[keep.len() - 1]], &rough[i], 1.5);
        if d.pixels().filter(|p| p.0[0] > 16).count() as f32 > SAME * d.len() as f32 {
            keep.push(i);
        }
        shown.push(keep.len() - 1);
    }
    (keep, shown)
}

/// Which faces are small enough for the portrait. One that is measured wrong between two others does not
/// count, or a single drawing would look different.
fn small(wide: &[f32]) -> Vec<bool> {
    let at = |i: usize| wide[i.min(wide.len() - 1)];
    (0..wide.len()).map(|i| { let (a, b, c) = (at(i.saturating_sub(1)), at(i), at(i + 1)); a.max(b).min(a.min(b).max(c)) < LARGE }).collect()
}

/// The painter makes one drawing a little brighter and the next one a little greener. The rough clip does
/// not, so the large areas get their colours back from it.
fn colours(drawing: &RgbImage, rough: &RgbImage) -> RgbImage {
    let (w, h) = drawing.dimensions();
    let k = 14.0 / w.max(h) as f32;
    let (sw, sh) = ((w as f32 * k).round().max(2.0) as u32, (h as f32 * k).round().max(2.0) as u32);
    let small = |i: &RgbImage| imageops::resize(&DynamicImage::ImageRgb8(i.clone()).to_rgb32f(), sw, sh, FilterType::Triangle);
    let (a, b) = (small(rough), small(drawing));
    let off = Rgb32FImage::from_fn(sw, sh, |x, y| Rgb(std::array::from_fn(|c| a.get_pixel(x, y).0[c] - b.get_pixel(x, y).0[c])));
    let off = imageops::resize(&off, w, h, FilterType::CatmullRom);
    RgbImage::from_fn(w, h, |x, y| Rgb(std::array::from_fn(|c| (drawing.get_pixel(x, y).0[c] as f32 + off.get_pixel(x, y).0[c] * 0.85 * 255.0).round().clamp(0.0, 255.0) as u8)))
}

/// What does not move is not drawn again: it stays from the drawing before, point for point, as the
/// background stays under the sheets of an old cartoon. "seen" is the rough picture that every point of
/// "before" comes from, so that something slow does not get lost.
fn stand(before: &RgbImage, seen: &mut RgbImage, new: &RgbImage, rough: &RgbImage, who: &[Option<GrayImage>]) -> RgbImage {
    let mut hard = moved(seen, rough, 2.5);
    hard.pixels_mut().for_each(|p| p.0[0] = if p.0[0] > 11 { 255 } else { 0 });
    // somebody who moves with most of the body is one drawing, or a seam would go through an arm. Where
    // they were before, the background is new as well
    let body = |i: u32, j: u32| who.iter().flatten().any(|m| m.get_pixel(i, j).0[0] > 90);
    let (mut all, mut some) = (0u32, 0u32);
    for (x, y, p) in hard.enumerate_pixels() {
        if body(x, y) {
            all += 1;
            some += u32::from(p.0[0] > 0);
        }
    }
    if some * 3 > all {
        hard.enumerate_pixels_mut().filter(|(x, y, _)| body(*x, *y)).for_each(|(_, _, p)| p.0[0] = 255);
    }
    // a little more than what moved, with a soft edge
    let mask = imageops::blur(&hard, 7.0);
    let mix = |a: &RgbImage, b: &RgbImage| {
        RgbImage::from_fn(a.width(), a.height(), |x, y| {
            let k = ((mask.get_pixel(x, y).0[0] as f32 / 255.0 - 0.04) / 0.3).clamp(0.0, 1.0);
            let (a, b) = (a.get_pixel(x, y), b.get_pixel(x, y));
            Rgb(std::array::from_fn(|c| (a.0[c] as f32 * (1.0 - k) + b.0[c] as f32 * k).round() as u8))
        })
    };
    let out = mix(before, new);
    *seen = mix(seen, rough);
    out
}

/// All drawings, in the colours of the clip and with a background that stands still. "who" is white where
/// somebody stands in a drawing.
fn settle(drawings: &[RgbImage], rough: &[RgbImage], who: &[Option<GrayImage>]) -> Vec<RgbImage> {
    let mut out: Vec<RgbImage> = vec![];
    let mut seen = RgbImage::default();
    for (n, (d, r)) in drawings.iter().zip(rough).enumerate() {
        let r = imageops::resize(r, d.width(), d.height(), FilterType::Triangle);
        let d = colours(d, &r);
        out.push(match out.last() {
            None => { seen = r; d }
            Some(before) => stand(before, &mut seen, &d, &r, &who[n - 1..=n]),
        });
    }
    out
}

fn open(f: &Path) -> Result<RgbImage> {
    Ok(image::open(f).with_context(|| f.display().to_string())?.to_rgb8())
}

/// "program" starts sd-cli, "models" is the folder with everything.
pub fn film(program: &dyn Fn() -> Command, models: &Path, figure: &dyn Fn(&DynamicImage) -> Result<Vec<u8>>, m: &Moving, room: &Room, go_on: &dyn Fn() -> bool) -> Result<Moved> {
    let folder = |name: &str| -> Result<PathBuf> {
        let d = room.file(name);
        std::fs::create_dir_all(&d)?;
        Ok(d)
    };
    let script = |name: &str, text: String| -> Result<()> {
        let f = room.file(name);
        std::fs::write(&f, text)?;
        run(program().args(["-M", "dgl", "--script"]).arg(f), room, go_on)
    };
    let (w, h) = rough(m.width, m.height);
    let key = room.file("key.png");
    image::load_from_memory(&m.picture).context("the picture cannot be read")?.resize_to_fill(w, h, FilterType::Lanczos3).to_rgb8().save_with_format(&key, ImageFormat::Png)?;

    let clip = folder("clip")?;
    let mut c = program();
    c.args(["-M", "vid_gen", "--diffusion-model"]).arg(models.join(PARTS[1])).arg("--high-noise-diffusion-model").arg(models.join(PARTS[0]));
    c.arg("--t5xxl").arg(models.join(PARTS[2])).arg("--tae").arg(models.join(PARTS[3])).arg("-i").arg(&key);
    c.args(["--steps", "3", "--high-noise-steps", "3", "--sampling-method", "euler", "--cfg-scale", "1", "--flow-shift", "5", "--fps", "16", "--flash-attn", "off,diffusion=on"]);
    c.arg("-W").arg(w.to_string()).arg("-H").arg(h.to_string()).arg("--video-frames").arg(FRAMES.to_string()).arg("-s").arg(m.seed.to_string());
    let words = m.words.replace(['\n', '\r'], " ");
    c.arg("-p").arg(format!("Japanese TV anime, hand-drawn cel animation, clean ink lines, flat colours. {words} aesthetic score: 6. motion score: 4. There is no text in the video."));
    c.arg("-o").arg(clip.join("%03d.png"));
    run(&mut c, room, go_on).context("the painter did not finish the movement")?;
    let mut files: Vec<PathBuf> = std::fs::read_dir(&clip)?.filter_map(|f| Some(f.ok()?.path())).filter(|f| f.extension().is_some_and(|e| e == "png")).collect();
    files.sort();
    ensure!(files.len() >= FRAMES / 2, "the painter ended without a movement");
    let files: Vec<PathBuf> = files.into_iter().step_by(EVERY).collect();
    let rough = files.iter().map(|f| open(f)).collect::<Result<Vec<_>>>()?;

    let mask = |p: &RgbImage| -> Result<Option<GrayImage>> {
        ensure!(go_on(), "stopped");
        let mask = figure(&DynamicImage::ImageRgb8(p.clone()))?;
        Ok(if mask.is_empty() { None } else { Some(image::load_from_memory(&mask)?.resize_exact(p.width(), p.height(), FilterType::Triangle).to_luma8()) })
    };
    let idle = idle(&rough, mask(&rough[0])?.as_ref());
    let (files, rough) = (&files[idle..], &rough[idle..]);
    let (keep, shown) = choose(rough);
    let (files, rough): (Vec<PathBuf>, Vec<RgbImage>) = keep.iter().map(|i| (files[*i].clone(), rough[*i].clone())).unzip();
    let who = room.file("who.png");
    let person = !m.like.is_empty();
    // for every drawing: is its face small, and which one of its kind is it
    let (mut far, mut near, mut names) = (vec![], vec![], vec![]);
    let wide = rough.iter().map(|r| Ok(mask(r)?.map_or(0.0, |m| eyes::wide(&m)))).collect::<Result<Vec<_>>>()?;
    for (f, small) in files.iter().zip(small(&wide)) {
        let (all, name) = if person && small { (&mut far, FAR) } else { (&mut near, NEAR) };
        names.push(name.replace("%03d", &format!("{:03}", all.len())));
        all.push(f.clone());
    }
    if person {
        let f = &who;
        image::load_from_memory(&m.like).context("the picture of a person cannot be read")?.resize_to_fill(288, 384, FilterType::CatmullRom).to_rgb8().save_with_format(f, ImageFormat::Png)?;
    }
    let drawn = folder("drawn")?;
    script("draw.dgl", draw(models, &m.shows, person.then_some((&far, &who)), &near, &drawn, (m.width, m.height), m.seed)).context("the painter did not finish its drawings")?;
    let drawings = names.iter().map(|n| open(&drawn.join(n))).collect::<Result<Vec<_>>>()?;

    let who = drawings.iter().map(mask).collect::<Result<Vec<_>>>()?;
    let still = folder("still")?;
    let mut files = vec![];
    for (n, d) in settle(&drawings, &rough, &who).iter().enumerate() {
        files.push(still.join(format!("{n:03}.png")));
        d.save_with_format(&files[n], ImageFormat::Png)?;
    }
    let large = folder("large")?;
    script("large.dgl", enlarge(models, &files, &large)).context("the drawings could not be made larger")?;
    let drawings = (0..files.len()).map(|n| jpeg(&DynamicImage::ImageRgb8(open(&large.join(format!("{n:03}.png")))?).resize(m.large, m.large, FilterType::CatmullRom))).collect::<Result<Vec<_>>>()?;
    Ok(Moved { drawings, shown })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A blue field with a red square at this place, and a little noise.
    fn field(x: u32, noise: u8) -> RgbImage {
        RgbImage::from_fn(128, 224, |px, py| if (x..x + 30).contains(&px) && (90..130).contains(&py) { Rgb([210, 40, 40]) } else { Rgb([60, 90, 150 + (px * 7 + py * 3) as u8 % 3 * noise]) })
    }

    #[test]
    fn what_stands_still_needs_no_new_drawing() {
        // it waits for a long time, goes, rests and goes on
        let v: Vec<RgbImage> = [(10, 0), (10, 1), (10, 2), (10, 0), (40, 0), (40, 2), (80, 0)].map(|(x, n)| field(x, n)).to_vec();
        let (keep, shown) = choose(&v);
        assert_eq!(keep, [0, 4, 6]);
        assert_eq!(shown, [0, 0, 0, 0, 1, 1, 2]);
        assert_eq!(choose(&vec![field(10, 0); 3]), (vec![0], vec![0, 0, 0]));
    }

    #[test]
    fn nobody_waits_long_for_the_beginning() {
        // the sea moves from the first moment, the person only from the sixth
        let wave = |x: u32, i: u32| { let mut f = field(x, 0); (0..128).for_each(|x| (0..12).for_each(|y| f.put_pixel(x, 180 + i * 4 % 30 + y, Rgb([250; 3])))); f };
        let v: Vec<RgbImage> = (0..12).map(|i| wave(if i < 6 { 10 } else { 10 + i * 6 }, i)).collect();
        let body = GrayImage::from_fn(128, 224, |x, y| Luma([if (10..40).contains(&x) && (90..130).contains(&y) { 255 } else { 0 }]));
        assert_eq!((idle(&v, Some(&body)), idle(&v[..5], Some(&body))), (4, 0));
        assert!(idle(&v, None) < 3, "without a mask everything counts");
        // a head that is measured wrong once does not change its drawing
        assert_eq!(small(&[0.1, 0.4, 0.12, 0.2, 0.3, 0.35]), [true, true, true, true, false, false]);
    }

    #[test]
    fn the_background_stays_point_for_point() {
        let rough = [field(10, 0), field(60, 1)];
        // the painter made the second one brighter, and drew a line in the background somewhere else
        let mut second = field(60, 0);
        second.pixels_mut().for_each(|p| p.0 = p.0.map(|v| v.saturating_add(12)));
        (0..128).for_each(|x| second.put_pixel(x, 200, Rgb([0, 0, 0])));
        let out = settle(&[field(10, 0), second.clone()], &rough, &[None, None]);
        assert_eq!(out[0].get_pixel(100, 200), out[1].get_pixel(100, 200));
        assert_eq!(out[0].get_pixel(20, 20), out[1].get_pixel(20, 20));
        // but the square is where it went, in its own colour, and nothing is left of the old one
        let (new, old) = (out[1].get_pixel(75, 110).0, out[1].get_pixel(20, 110).0);
        assert!(new[0] > 190 && new[0] < 225 && old[0] < 85, "{new:?} {old:?}");
        // the line at the bottom belongs to somebody who moves: then it is drawn with the rest of them
        let body = |x0: u32| Some(GrayImage::from_fn(128, 224, |x, y| Luma([if (x0..x0 + 30).contains(&x) && (90..130).contains(&y) || (60..70).contains(&x) && (90..204).contains(&y) { 255 } else { 0 }])));
        let out = settle(&[field(10, 0), second], &rough, &[body(10), body(60)]);
        assert!(out[1].get_pixel(65, 200).0[0] < 30 && out[1].get_pixel(110, 200) == out[0].get_pixel(110, 200), "{:?}", out[1].get_pixel(65, 200));
    }

    #[test]
    fn a_script_names_all_files() {
        let files = [PathBuf::from("/a b/0.png"), PathBuf::from("/a b/1.png")];
        let one = draw(Path::new("/m"), "He says \"stop\"\n) and runs.", None, &files, Path::new("/out"), (640, 640), 5);
        assert!(one.contains(r#"return map(["/a b/0.png", "/a b/1.png"]"#) && one.contains("size = [464, 464]") && !one.contains("Image 2") && one.contains("like = [],") && one.contains(" It shows this: He says stop and runs.\""), "{one}");
        let two = draw(Path::new("/m"), "", Some((&files[..1], Path::new("/who.png"))), &files[1..], Path::new("/out"), (448, 800), 5);
        assert!(!two.contains("It shows") && two.contains("size = [320, 576]") && two.contains("Image 2") && two.contains(r#"return list::concat(map(["/a b/0.png"]"#) && two.contains("like = [who], out = \"/out/far-%03d.png\"") && two.contains("near-%03d"), "{two}");
        assert!(enlarge(Path::new("/m"), &files, Path::new("/out")).contains(r#"save("/out/%03d.png""#));
        assert_eq!([rough(448, 800), rough(912, 512), rough(640, 640)], [(256, 448), (448, 256), (336, 336)]);
    }
}
