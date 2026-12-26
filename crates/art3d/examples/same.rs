//! Draws pictures in turns: each scene must always come out the same, whatever was drawn before it.
use studio_art3d::{beasts, build::Build, camera, gpu::{Gpu, Quality}, places};
use studio_art::stage::State;
use studio_domain::storyboard::{ActorTrack, Aspect};

fn main() -> anyhow::Result<()> {
    let g = Gpu::new()?;
    let scenes: Vec<Build> = [("farm", "icon:rooster"), ("outback", "icon:elephant"), ("city", "pigeon"), ("room style=living", "cat")]
        .into_iter()
        .map(|(place, who)| {
            let mut b = Build::new();
            let (bg, own) = studio_domain::catalog::place(place);
            places::build(&mut b, &bg, &own, false, 1.0, (0.0, 0.0));
            let track = ActorTrack { id: "a".into(), kind: who.into(), preset: true, ..Default::default() };
            beasts::draw(&mut b, beasts::name(who).unwrap_or("cat"), &State::new(&track, 1.0, false));
            camera::aim(&mut b.scene.view, Aspect::Wide, &camera::home(Aspect::Wide), 1.0);
            b
        })
        .collect();
    let mut seen: Vec<Vec<Vec<u8>>> = vec![vec![]; scenes.len()];
    for i in 0..160 {
        let n = (i * 7 + i / 5) % scenes.len();
        let p = g.draw(&scenes[n].scene, 480, 270, Quality::FULL)?.rgba;
        if !seen[n].contains(&p) {
            if let Some(f) = seen[n].first() {
                println!("scene {n}, picture {i}: {} points differ", f.chunks(4).zip(p.chunks(4)).filter(|(a, b)| a != b).count());
            }
            seen[n].push(p);
        }
    }
    println!("different pictures of each scene: {:?}", seen.iter().map(Vec::len).collect::<Vec<_>>());
    Ok(())
}
