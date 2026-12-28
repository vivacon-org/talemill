//! What keeps somebody in a story after the first ten seconds: three old tools of storytellers. The
//! user decides for every video which of them it uses. Who chooses nothing gets one of them; they take
//! turns, so that a channel does not look like a factory (variety.rs). The header of a script says
//! "tension: thing", and "tension: none" when nobody wanted one.
use crate::review::plain;

/// One of them: (id, name for the user, what the viewer feels, what the writer hears, where the facts set
/// the limit).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tool {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    ask: &'static str,
    limit: &'static str,
}

pub const TOOLS: [Tool; 3] = [
    Tool {
        id: "knows",
        name: "The viewer knows more",
        about: "You see it coming, the person in the story does not",
        ask: "the viewer knows more than the person in the story. In the first third, show something that this person does not see. Then let this person walk towards it in at least two scenes, calm or even happy. The turn is the moment when it comes out",
        limit: "only when somebody really did not know something in time",
    },
    Tool {
        id: "thing",
        name: "One thing comes back",
        about: "The same object three times, and each time it means something else",
        ask: "one object that can be drawn comes back in at least three scenes, always called by the same word. First it is ordinary, later it causes the trouble or solves it, and in the end it means the opposite of what it meant in the beginning. Nobody explains that. Name it in the header as a line of its own, like this: thing: umbrella",
        limit: "only an object that was really there",
    },
    Tool {
        id: "falls",
        name: "The hero really loses once",
        about: "Before the turn the best plan fails, and it costs something",
        ask: "before the turn the main person really loses: the best plan fails, and something is gone that does not come back. No luck and no stranger helps. What changes it afterwards was already there in an earlier scene",
        limit: "only when it really went wrong before it went well",
    },
];

/// What stands in an order or in a header when nobody wants one.
pub const NONE: &str = "none";

/// The known ones in these words. "" and "none" have none.
pub fn tools(said: &str) -> Vec<Tool> {
    let words: Vec<String> = said.split(|c: char| !c.is_alphabetic()).map(str::to_lowercase).collect();
    TOOLS.into_iter().filter(|t| words.iter().any(|w| w == t.id)).collect()
}

/// As it is written down: "knows, falls", "none", or "" = the studio chooses.
pub fn read(said: &str) -> String {
    let all = tools(said);
    if all.is_empty() && said.trim().eq_ignore_ascii_case(NONE) { NONE.into() } else { all.iter().map(|t| t.id).collect::<Vec<_>>().join(", ") }
}

/// The names of the chosen ones, for people.
pub fn names(said: &str) -> String {
    match tools(said).iter().map(|t| t.name).collect::<Vec<_>>() {
        v if !v.is_empty() => v.join(", "),
        _ if said == NONE => "Nothing extra".into(),
        _ => "They take turns".into(),
    }
}

/// Somebody clicked on one of them: it comes or it goes. Without any it is the studio that chooses.
pub fn toggled(now: &str, id: &str) -> String {
    let on = tools(now).iter().any(|t| t.id == id);
    TOOLS.iter().filter(|t| if t.id == id { !on } else { tools(now).contains(t) }).map(|t| t.id).collect::<Vec<_>>().join(", ")
}

/// What the writer hears. "free": it takes the one that fits; otherwise the story needs all of them.
pub fn ask(all: &[Tool], free: bool, invented: bool) -> String {
    let Some(first) = all.first() else { return String::new() };
    let mut t = String::from("\nWHAT KEEPS PEOPLE WATCHING until the last sentence. Work it into the scenes; never talk about it.\n");
    t += &if free { format!("- Choose the ONE that fits best, and add its name to the header as a line of its own, like this: tension: {}\n", first.id) } else { "- This story has:\n".into() };
    for x in all {
        let limit = if invented { String::new() } else { format!(" ({})", x.limit) };
        t += &format!("  {}: {}{limit}.\n", x.id, x.ask);
    }
    if !invented {
        t += "- Take it from the FACTS. Invent nothing for it; what the FACTS do not allow stays out.\n";
    }
    t
}

/// In how many scenes of an outline is this thing?
pub fn scenes_with(body: &str, thing: &str) -> usize {
    // "a red umbrella" is known by its last word, one or many of them
    let Some(name) = plain(thing).pop() else { return 0 };
    let same = |w: &String| *w == name || [("s", ""), ("es", ""), ("", "s"), ("", "es")].iter().any(|(a, b)| format!("{w}{a}") == format!("{name}{b}"));
    let mut n = 0;
    let mut here = false;
    for l in body.lines().chain(["["]) {
        if l.trim_start().starts_with('[') {
            n += usize::from(std::mem::take(&mut here));
        } else {
            here |= plain(l).iter().any(same);
        }
    }
    n
}

/// Three times is the rule: once it is a thing, twice it is chance.
pub const TIMES: usize = 3;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_chooses_some_none_or_nothing() {
        assert_eq!([read("falls and Knows"), read("None"), read(""), read("banana")], ["knows, falls", "none", "", ""]);
        assert_eq!([toggled("", "thing"), toggled("thing", "knows"), toggled("knows, thing", "thing"), toggled("thing", "thing"), toggled(NONE, "falls")], ["thing", "knows, thing", "knows", "", "falls"]);
        assert_eq!([names(""), names(NONE), names("falls")], ["They take turns", "Nothing extra", "The hero really loses once"]);
    }

    #[test]
    fn a_true_story_invents_nothing_for_it() {
        let (truth, tale) = (ask(&TOOLS, true, false), ask(&tools("falls"), false, true));
        assert!(truth.contains("Invent nothing") && truth.contains("Choose the ONE") && truth.contains("tension: knows"), "{truth}");
        assert!(!tale.contains("FACTS") && !tale.contains("Choose") && tale.contains("really loses") && !tale.contains("umbrella"), "{tale}");
        assert_eq!(ask(&[], true, true), "");
    }

    #[test]
    fn a_thing_is_counted_by_scenes() {
        let body = "[city] you\nHe takes an umbrella. The umbrella is red.\n\n[road] you\nIt rains.\n\n[office] clerk\nTwo umbrellas wait.\n";
        assert_eq!((scenes_with(body, "a red umbrella"), scenes_with(body, "snow"), scenes_with(body, "")), (2, 0, 0));
        assert_eq!((scenes_with("[a]\nTwo boxes.\n[b]\nA box.", "box"), scenes_with("[a]\nTwo boxes.", "Boxes")), (2, 1));
    }
}
