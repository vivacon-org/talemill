//! The steps of a job, as the page shows them.
use super::queue::Work;
use studio_api::Order;
use studio_domain::storyboard::Aspect;

pub const CHAPTERS: &str = "Writing the chapters";
pub const LINKS: &str = "Joining the chapters";
pub const FACTS: &str = "Finding facts";
pub const STORY: &str = "Writing the story";
pub const WORKED: &str = "Working it out";
pub const PICTURES: &str = "Choosing the pictures";
pub const VOICE: &str = "Recording the voice";
pub const PROOF: &str = "Checking the plan before drawing";
pub const TRANSLATE: &str = "Translating the subtitles";
/// Only a video in a painted style has these two.
pub const DESCRIBE: &str = "Describing the pictures for the painter";
pub const PAINT: &str = "Painting the pictures";
const TALL: &str = "Drawing the tall video";
const WIDE: &str = "Drawing the wide video";
pub const CHECK: &str = "Checking the quality";

/// What will be done, in this order.
pub fn of(work: &Work) -> Vec<&'static str> {
    match work {
        Work::Order(o) if o.is_long() => [vec![CHAPTERS, LINKS, VOICE], if o.look_first { vec![] } else { films(&[Aspect::Wide]) }].concat(),
        Work::Order(o) => [words(o), vec![PICTURES, VOICE, PROOF], if o.look_first { vec![] } else { films(&formats(&o.formats)) }].concat(),
        Work::Make { formats, .. } => [vec![VOICE], films(formats)].concat(),
        Work::Words { .. } => vec![TRANSLATE, TALL],
        Work::Paint { .. } => vec![VOICE, PAINT],
    }
}

fn words(o: &Order) -> Vec<&'static str> {
    match o {
        o if !o.text.is_empty() => vec![],
        o if o.computed => vec![WORKED],
        o if o.fun => vec![STORY],
        _ => vec![FACTS, STORY],
    }
}

fn films(f: &[Aspect]) -> Vec<&'static str> {
    f.iter().map(|a| drawing(*a)).chain([CHECK]).collect()
}

pub fn drawing(a: Aspect) -> &'static str {
    if a == Aspect::Tall { TALL } else { WIDE }
}

/// What belongs before the films.
pub fn is_drawing(name: &str) -> bool {
    matches!(name, TALL | WIDE)
}

/// "tall", "wide"; nothing means both.
pub fn formats(names: &[String]) -> Vec<Aspect> {
    let v: Vec<Aspect> = [Aspect::Tall, Aspect::Wide].into_iter().filter(|a| names.is_empty() || names.iter().any(|n| n == a.name())).collect();
    if v.is_empty() { vec![Aspect::Tall, Aspect::Wide] } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_job_says_what_it_will_do() {
        let o = |f: fn(&mut Order)| {
            let mut o = Order::default();
            f(&mut o);
            of(&Work::Order(o))
        };
        assert_eq!(o(|_| ()), [FACTS, STORY, PICTURES, VOICE, PROOF, TALL, WIDE, CHECK]);
        assert_eq!(o(|o| (o.text, o.look_first) = ("Mine.".into(), true)), [PICTURES, VOICE, PROOF]);
        assert_eq!(o(|o| (o.fun, o.formats) = (true, vec!["wide".into()])), [STORY, PICTURES, VOICE, PROOF, WIDE, CHECK]);
        assert_eq!(of(&Work::Make { channel: String::new(), slug: String::new(), formats: vec![Aspect::Tall] }), [VOICE, TALL, CHECK]);
    }
}
