//! Many small pictures on one sheet, to compare: sheet out.png tall 4 0.3 "room style=lab :: wear=lab face=happy" ...
use studio_art3d::{build::Build, camera, gpu::{Gpu, Quality}, places, toy::Person};
use studio_art::stage::State;
use studio_domain::script::Args;
use studio_domain::storyboard::{ActorTrack, Aspect};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let aspect = if a[1] == "tall" { Aspect::Tall } else { Aspect::Wide };
    let tall = aspect == Aspect::Tall;
    let (cols, k): (usize, f32) = (a[2].parse()?, a[3].parse()?);
    let jobs = &a[4..];
    let (w, h) = aspect.size();
    let (w, h) = ((w as f32 * k) as usize, (h as f32 * k) as usize);
    let g = Gpu::new()?;
    let rows = jobs.len().div_ceil(cols);
    let mut sheet = vec![0u8; w * cols * h * rows * 4];
    for (i, job) in jobs.iter().enumerate() {
        let (place, person) = job.split_once(" :: ").unwrap_or((job, ""));
        let mut args = Args::new();
        for p in person.split_whitespace() {
            let (k, v) = p.split_once('=').unwrap_or((p, "1"));
            args.insert(k.into(), v.into());
        }
        let num = |k: &str, d: f32| args.get(k).and_then(|z| z.parse().ok()).unwrap_or(d);
        let (t, zoom) = (num("t", 1.0), num("zoom", 1.0));
        let track = ActorTrack { id: "a".into(), kind: "person".into(), args, preset: true, ..Default::default() };
        let mut b = Build::new();
        let (bg, own) = studio_domain::catalog::place(place);
        places::build(&mut b, &bg, &own, tall, t, (0.0, 0.0));
        // "kind=dog": an animal instead of a person
        if let Some(k) = track.args.get("kind") {
            b.at(glam::Vec3::ZERO, glam::Quat::IDENTITY, glam::Vec3::splat(1.16), |b| studio_art3d::beasts::draw(b, k, &State::new(&track, t, tall)));
        } else if !person.is_empty() {
            b.at(glam::Vec3::ZERO, glam::Quat::IDENTITY, glam::Vec3::splat(1.16), |b| {
                Person::new(&State::new(&track, t, tall)).draw(b);
            });
        }
        let home = camera::home(aspect);
        let y = if zoom > 1.0 { -300.0 } else { home.y };
        camera::aim(&mut b.scene.view, aspect, &camera::Shot { zoom, y, ..home }, t);
        let p = g.draw(&b.scene, w as u32, h as u32, Quality::FULL)?;
        println!("{job}: {} shapes {} stuffs {} lights", b.scene.shapes.len(), b.scene.stuffs.len(), b.scene.lights.len());
        let (x, y) = (i % cols * w, i / cols * h);
        for l in 0..h {
            let to = ((y + l) * w * cols + x) * 4;
            sheet[to..to + w * 4].copy_from_slice(&p.rgba[l * w * 4..(l + 1) * w * 4]);
        }
    }
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&a[0])?), (w * cols) as u32, (h * rows) as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header()?.write_image_data(&sheet)?;
    Ok(())
}
