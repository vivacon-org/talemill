//! Paints on this computer, with stable-diffusion.cpp and the model FLUX.2 klein 4B (both free, also
//! to earn money). The program runs for one picture and ends: so it can be stopped at any time, and
//! its four gigabytes are free again for the film.
mod cutout;
mod eyes;
mod moves;
mod run;

use anyhow::{Context, Result, ensure};
use image::{DynamicImage, ImageFormat, imageops::FilterType};
use run::{Room, run};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use studio_domain::ports::{Moved, Moving, Painted, Painter, Wanted};

/// So large are the pictures of people that it looks at while it paints them. More costs time only.
const LOOK: u32 = 384;

/// What has to be in the folder of the painter.
pub const PARTS: [&str; 6] = ["bin/sd-cli", "klein.gguf", "qwen3.gguf", "vae.safetensors", "sharp.pth", "figure.onnx"];

pub struct Sdcpp {
    dir: PathBuf,
    work: PathBuf,
    cutter: Mutex<Option<cutout::Cutter>>,
    /// Two at once do not fit into the memory.
    one: Mutex<()>,
}

impl Sdcpp {
    /// "dir" has the program and the models; "work" is a folder for files that are gone afterwards.
    pub fn new(dir: &Path, work: &Path) -> Self {
        Self { dir: dir.into(), work: work.into(), cutter: Mutex::default(), one: Mutex::default() }
    }

    /// What is not there yet.
    pub fn missing(dir: &Path) -> Vec<&'static str> {
        PARTS.into_iter().filter(|p| !dir.join(p).is_file()).collect()
    }

    /// The same for pictures that move.
    pub fn missing_moves(dir: &Path) -> Vec<&'static str> {
        moves::PARTS.into_iter().filter(|p| !dir.join(p).is_file()).collect()
    }

    fn program(&self) -> Command {
        let mut c = Command::new(self.dir.join("bin/sd-cli"));
        // it looks for its library beside itself
        c.current_dir(self.dir.join("bin"));
        c
    }

    /// White where somebody stands.
    fn figure(&self, picture: &DynamicImage) -> Result<Vec<u8>> {
        let mut cutter = self.cutter.lock().unwrap_or_else(|e| e.into_inner());
        if cutter.is_none() {
            *cutter = Some(cutout::Cutter::load(&self.dir.join("figure.onnx"))?);
        }
        cutter.as_mut().context("no cutter")?.figure(picture)
    }

    fn sketch(&self, w: &Wanted, room: &Room, go_on: &dyn Fn() -> bool) -> Result<PathBuf> {
        let out = room.file("picture.png");
        let mut c = self.program();
        c.arg("--diffusion-model").arg(self.dir.join("klein.gguf")).arg("--vae").arg(self.dir.join("vae.safetensors")).arg("--llm").arg(self.dir.join("qwen3.gguf"));
        // with three steps a picture is as good as with four. A portrait gets all four: every other
        // picture is painted after it
        c.args(["--cfg-scale", "1.0", "--steps", if w.large > 0 { "3" } else { "4" }, "--sampling-method", "euler"]);
        c.arg("-W").arg(w.width.to_string()).arg("-H").arg(w.height.to_string()).arg("-s").arg(w.seed.to_string());
        for (i, like) in w.like.iter().enumerate() {
            let f = room.file(&format!("like{i}.png"));
            let mut p = image::load_from_memory(like).context("the picture of a person cannot be read")?;
            let most = if w.face { w.width } else { LOOK };
            if p.width().max(p.height()) > most {
                p = p.resize(most, most, FilterType::CatmullRom);
            }
            p.save_with_format(&f, ImageFormat::Png)?;
            c.arg("-r").arg(f);
        }
        // words that begin with "-" are words too
        c.arg("-p").arg(format!(" {}", w.words.replace(['\n', '\r'], " "))).arg("-o").arg(&out);
        run(&mut c, room, go_on).context("the painter did not finish its picture")?;
        ensure!(out.is_file(), "the painter ended without a picture");
        Ok(out)
    }

    /// Four times larger with clean lines, and then as large as it is wanted, on its long side.
    fn sharpen(&self, small: &Path, long: u32, room: &Room, go_on: &dyn Fn() -> bool) -> Result<DynamicImage> {
        let out = room.file("large.png");
        let mut c = self.program();
        c.args(["-M", "upscale", "--upscale-model"]).arg(self.dir.join("sharp.pth")).arg("-i").arg(small).arg("-o").arg(&out);
        run(&mut c, room, go_on).context("the picture could not be made larger")?;
        Ok(image::open(&out)?.resize(long, long, FilterType::CatmullRom))
    }

    /// The first picture in "like" again, with a new face.
    fn face(&self, w: &Wanted, room: &Room, go_on: &dyn Fn() -> bool) -> Result<Painted> {
        let whole = w.like.first().context("which picture?")?;
        let mut whole = image::load_from_memory(whole).context("the picture cannot be read")?.to_rgb8();
        let mask = w.like.get(1).and_then(|m| image::load_from_memory(m).ok()).map(|m| m.to_luma8());
        let (x, y, side) = eyes::place(mask.as_ref(), whole.dimensions());
        let mut part = vec![];
        image::imageops::crop_imm(&whole, x, y, side, side).to_image().write_to(&mut Cursor::new(&mut part), ImageFormat::Png)?;
        let small = self.sketch(&Wanted { like: vec![part], ..w.clone() }, room, go_on)?;
        let part = self.sharpen(&small, side, room, go_on)?.resize_exact(side, side, FilterType::Triangle).to_rgb8();
        eyes::lay(&mut whole, &part, (x, y));
        Ok(Painted { picture: jpeg(&whole.into())?, figure: vec![] })
    }
}

impl Painter for Sdcpp {
    /// The painter itself ends with every picture; what cuts the figure out stays for the next one.
    fn rest(&self) {
        *self.cutter.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn name(&self) -> &str {
        "FLUX.2 klein 4B"
    }

    fn ready(&self) -> Result<()> {
        let missing = Self::missing(&self.dir);
        ensure!(missing.is_empty(), "the painter is not complete yet ({} is missing): download it under Settings, Plug-ins", missing.join(", "));
        Ok(())
    }

    fn can_move(&self) -> Result<()> {
        self.ready()?;
        let missing = Self::missing_moves(&self.dir);
        ensure!(missing.is_empty(), "the painter cannot make people move yet ({} is missing): download it under Settings, Plug-ins, Painter", missing.join(", "));
        Ok(())
    }

    fn moves(&self, m: &Moving, go_on: &dyn Fn() -> bool) -> Result<Moved> {
        ensure!(m.width % 16 == 0 && m.height % 16 == 0 && (256..=1536).contains(&m.width.max(m.height)), "the painter cannot make a picture of this size");
        self.can_move()?;
        let _one = self.one.lock().unwrap_or_else(|e| e.into_inner());
        moves::film(&|| self.program(), &self.dir, &|p| self.figure(p), m, &Room::open(&self.work)?, go_on)
    }

    fn paint(&self, w: &Wanted, go_on: &dyn Fn() -> bool) -> Result<Painted> {
        ensure!(w.width % 16 == 0 && w.height % 16 == 0 && (256..=1536).contains(&w.width.max(w.height)), "the painter cannot make a picture of this size");
        self.ready()?;
        let _one = self.one.lock().unwrap_or_else(|e| e.into_inner());
        let room = Room::open(&self.work)?;
        if w.face {
            return self.face(w, &room, go_on);
        }
        let small = self.sketch(w, &room, go_on)?;
        if w.large == 0 {
            return Ok(Painted { picture: std::fs::read(small)?, figure: vec![] });
        }
        let large = self.sharpen(&small, w.large, &room, go_on)?;
        let figure = self.figure(&large)?;
        Ok(Painted { picture: jpeg(&large)?, figure })
    }
}

fn jpeg(i: &DynamicImage) -> Result<Vec<u8>> {
    let mut out = vec![];
    i.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut Cursor::new(&mut out), 91))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_is_missing_before_it_begins() {
        let p = Sdcpp::new(Path::new("/nowhere"), Path::new("/nowhere/work"));
        let w = Wanted { words: "a boat".into(), width: 512, height: 512, ..Default::default() };
        let e = format!("{:#}", p.paint(&w, &|| true).unwrap_err());
        assert!(e.contains("klein.gguf") && e.contains("Plug-ins"), "{e}");
        assert!(p.paint(&Wanted { width: 500, ..w }, &|| true).is_err(), "a size the model does not know");
    }

    /// With the real models: MOVES=picture.png WHO=portrait.png WORDS="..." SHOWS="..." cargo test --release -p
    /// painter-sdcpp -- --ignored moves_a_picture. It leaves the drawings beside the picture.
    #[test]
    #[ignore]
    fn moves_a_picture() {
        let Ok(picture) = std::env::var("MOVES") else { return };
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
        let p = Sdcpp::new(&root.join("models/painter"), &root.join(".cache/work"));
        let start = std::time::Instant::now();
        let like = std::env::var("WHO").map(|f| std::fs::read(f).unwrap()).unwrap_or_default();
        let m = Moving { picture: std::fs::read(&picture).unwrap(), words: std::env::var("WORDS").unwrap(), shows: std::env::var("SHOWS").unwrap_or_default(), like, width: 448, height: 800, seed: 7, large: 2080 };
        let r = p.moves(&m, &|| true).unwrap();
        println!("{:.0} s, {} drawings, seen: {:?}", start.elapsed().as_secs_f32(), r.drawings.len(), r.shown);
        for (n, d) in r.drawings.iter().enumerate() {
            std::fs::write(format!("{picture}-{n:02}.jpg"), d).unwrap();
        }
        std::fs::write(format!("{picture}.txt"), r.shown.iter().map(usize::to_string).collect::<Vec<_>>().join(" ")).unwrap();
        assert!(r.drawings.len() > 1 && r.shown.len() > 4);
    }

    /// With the real model: cargo test --release -p painter-sdcpp -- --ignored
    #[test]
    #[ignore]
    fn paints_a_picture() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
        let p = Sdcpp::new(&root.join("models/painter"), &root.join(".cache/work"));
        let start = std::time::Instant::now();
        let w = Wanted { words: "Japanese anime film still, crisp ink lines. Medium shot: a fisherman with a yellow coat stands on a pier".into(), width: 448, height: 800, seed: 7, large: 2560, ..Default::default() };
        let r = p.paint(&w, &|| true).unwrap();
        println!("{:.1} s, {} KB, figure {} KB", start.elapsed().as_secs_f32(), r.picture.len() / 1000, r.figure.len() / 1000);
        std::fs::write(root.join(".cache/painter-test.jpg"), &r.picture).unwrap();
        std::fs::write(root.join(".cache/painter-test.png"), &r.figure).unwrap();
        let i = image::load_from_memory(&r.picture).unwrap();
        assert_eq!((i.width(), i.height()), (1434, 2560));
        assert!(!r.figure.is_empty());
        // the same picture with closed eyes takes much less time
        let begin = std::time::Instant::now();
        let shut = Wanted { words: "Exactly the same picture. Only change: the eyes are closed".into(), width: 384, height: 384, seed: 7, large: 2560, like: vec![r.picture, r.figure], face: true };
        let r = p.paint(&shut, &|| true).unwrap();
        println!("closed eyes: {:.1} s", begin.elapsed().as_secs_f32());
        std::fs::write(root.join(".cache/painter-test-shut.jpg"), &r.picture).unwrap();
        let i = image::load_from_memory(&r.picture).unwrap();
        assert_eq!((i.width(), i.height()), (1434, 2560));
        // it stops at once
        let start = std::time::Instant::now();
        assert!(p.paint(&w, &|| start.elapsed().as_secs() < 2).is_err());
        assert!(start.elapsed().as_secs() < 5);
    }
}
