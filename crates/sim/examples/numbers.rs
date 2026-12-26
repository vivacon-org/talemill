//! Shows the numbers of experiments:
//! cargo run -p studio-sim --example numbers -- "fall what=piano on=mars" "pi digits=4"
fn main() {
    for a in std::env::args().skip(1) {
        let since = std::time::Instant::now();
        let args = studio_sim::args(&a);
        let Some(e) = studio_sim::which(&args) else {
            println!("{a}: there is no such experiment");
            continue;
        };
        let r = (e.run)(&args);
        println!("{a}: {:.2} s, the moment at {:.2} s, {} bodies, {} events, worked out in {:.0?}", r.seconds, r.moment, r.bodies.len(), r.events.len(), since.elapsed());
        for (k, (v, u)) in &r.numbers {
            println!("  {k:<12} {v:.4} {u:?}");
        }
    }
}
