//! How long every idea takes, in a fresh program each:
//! cargo run --release -p studio-sim --example speed
fn main() {
    if let Some(i) = std::env::args().nth(1) {
        let t = std::time::Instant::now();
        let ok = studio_sim::tell(&i, 1, &[]).is_ok();
        println!("{:>6.0} ms {} {i}", t.elapsed().as_secs_f64() * 1000.0, if ok { "  " } else { "NO" });
        return;
    }
    let me = std::env::current_exe().expect("own name");
    for i in studio_sim::idea::IDEAS.iter() {
        let _ = std::process::Command::new(&me).arg(i).status();
    }
}
