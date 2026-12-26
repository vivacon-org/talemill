//! Draws one room with one person: cargo run --release -p studio-art3d --example still -- out.png tall "wear=hoodie top=blue" living
use studio_art3d::{build::Build, camera, gpu::{Gpu, Quality}, places, toy::Person};
use studio_art::stage::State;
use studio_domain::script::Args;
use studio_domain::storyboard::{ActorTrack, Aspect};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |i: usize, d: &str| a.get(i).cloned().unwrap_or(d.into());
    let aspect = if get(1, "tall") == "tall" { Aspect::Tall } else { Aspect::Wide };
    let args: Args = get(2, "").split_whitespace().map(|p| p.split_once('=').map_or((p.to_string(), "1".to_string()), |(k, v)| (k.into(), v.into()))).collect();
    let zoom = args.get("zoom").and_then(|z| z.parse().ok()).unwrap_or(1.0);
    let t: f32 = args.get("t").and_then(|z| z.parse().ok()).unwrap_or(1.0);
    let track = ActorTrack { id: "a".into(), kind: "person".into(), args, preset: true, ..Default::default() };
    let mut b = Build::new();
    let (bg, place) = studio_domain::catalog::place(&get(3, "room style=living"));
    places::build(&mut b, &bg, &place, aspect == Aspect::Tall, t, (0.0, 0.0));
    let p = Person::new(&State::new(&track, t, aspect == Aspect::Tall));
    b.at(glam::Vec3::ZERO, glam::Quat::IDENTITY, glam::Vec3::splat(1.16), |b| {
        p.draw(b);
    });
    let home = camera::home(aspect);
    let shot = camera::Shot { zoom, y: home.y - (zoom - 1.0).min(1.0) * if aspect == Aspect::Tall { -160.0 } else { 0.0 }, ..home };
    camera::aim(&mut b.scene.view, aspect, &shot, t);
    println!("{} shapes, {} stuffs, {} lights", b.scene.shapes.len(), b.scene.stuffs.len(), b.scene.lights.len());
    let g = Gpu::new()?;
    let (w, h) = aspect.size();
    let k: f32 = get(4, "1").parse()?;
    let (w, h) = ((w as f32 * k) as u32, (h as f32 * k) as u32);
    let mut pic = g.draw(&b.scene, w, h, Quality::FULL)?;
    let mut best = f64::MAX;
    for _ in 0..12 {
        let s = std::time::Instant::now();
        pic = g.draw(&b.scene, w, h, Quality::FULL)?;
        best = best.min(s.elapsed().as_secs_f64() * 1000.0);
    }
    println!("{}: {best:.1} ms a picture", g.name);
    for (n, ms) in g.cost(&b.scene, w, h, Quality::FULL)? {
        println!("  {n:8} {ms:6.1}");
    }
    let f = std::io::BufWriter::new(std::fs::File::create(get(0, "still.png"))?);
    let mut e = png::Encoder::new(f, w, h);
    e.set_color(png::ColorType::Rgba);
    e.write_header()?.write_image_data(&pic.rgba)?;
    Ok(())
}
