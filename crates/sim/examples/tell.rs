//! Prints the story of an idea, as the studio would tell it:
//! cargo run -p studio-sim --example tell -- "drop a piano from the Eiffel Tower on Mars" 3
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let seed = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    match studio_sim::tell(a.first().map_or("", String::as_str), seed, &[]) {
        Ok(s) => println!("{}\n# {:.0} seconds; {}", s.outline, s.seconds, if s.faults.is_empty() { "no faults".into() } else { s.faults.join("; ") }),
        Err(r) => println!("{}\nTry: {}", r.why, r.ideas.join(" / ")),
    }
}
