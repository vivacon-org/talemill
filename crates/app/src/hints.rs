//! Who acts in a sentence, how, and what appears: ideas of the writer for the staging.
use crate::Studio;
use crate::wording::strip_stars;
use studio_domain::catalog::{FACES, Named, POSES};
use studio_domain::stage::{Hint, sentences};

impl Studio {
    /// Lets the writer propose who acts, how, and what appears, sentence by
    /// sentence. The rules decide wherever it says nothing useful.
    pub fn hints(&self, outline: &str, go_on: &dyn Fn(&str) -> bool) -> Vec<Hint> {
        let all = sentences(outline);
        let mut out = vec![Hint::default(); all.len()];
        let Some(writer) = self.writer.as_ref() else { return out };
        let names = |l: &[Named]| l.iter().map(|x| x.0).collect::<Vec<_>>().join(", ");
        let ask = format!(
            "For every sentence write one line in exactly this form, and nothing else:\nnumber | who | face | pose | thing\n\n- who: the one of the people in brackets who acts or reacts\n- face: {}\n- pose: {}\n- thing: ONE object that everybody can draw and that makes this sentence clear, one or two words (camera, money bag, ship, crown, clock...). No people, no animals, no abstract words. Another thing in every line. Write none if nothing fits.\nThe face and the pose show what the sentence says: bad news is never smiling.\n\n",
            names(FACES),
            names(POSES)
        );
        for (k, part) in all.chunks(24).enumerate() {
            let list: Vec<String> = part.iter().enumerate().map(|(i, (who, s))| format!("{}. ({who}) {}", i + 1, strip_stars(s).trim())).collect();
            let stopped = std::cell::Cell::new(false);
            let typed = |t: &str| {
                stopped.set(!go_on(&format!("Scene ideas {} of {}", (k * 24 + t.lines().count()).min(all.len()), all.len())));
                !stopped.get()
            };
            let Ok(answer) = writer.write_live("You are the director of a funny animated video with paper figures.", &format!("{ask}{}", list.join("\n")), &typed) else { break };
            for l in answer.lines() {
                let f: Vec<String> = l.split('|').map(|x| x.trim().trim_matches(['*', '.', '(', ')', '"']).to_lowercase()).collect();
                let [n, who, face, pose, thing] = f.as_slice() else { continue };
                if let Some(h) = n.parse::<usize>().ok().filter(|n| (1..=part.len()).contains(n)).and_then(|n| out.get_mut(k * 24 + n - 1)) {
                    *h = Hint { who: who.clone(), face: face.clone(), pose: pose.clone(), thing: thing.clone() };
                }
            }
        }
        out
    }
}
