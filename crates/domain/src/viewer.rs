//! What somebody felt who heard a story for the first time, sentence by sentence. Who that is
//! and what they are asked: app/viewer.rs.
use crate::script::Script;
use serde::{Deserialize, Serialize};

/// What one sentence did to the viewer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Felt {
    pub text: String,
    pub thought: String,
    /// 0 = the thumb moves, 1 = nobody would miss it, 2 = what comes next?, 3 = a laugh or a surprise.
    pub points: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub felt: Vec<Felt>,
    /// The sentence at which this viewer would most likely leave, and why.
    pub leave: Option<(usize, String)>,
    /// What they would tell a friend tomorrow; empty = nothing.
    pub retell: String,
}

/// The spoken sentences of a script, in order.
pub fn heard(s: &Script) -> Vec<String> {
    s.scenes.iter().flat_map(|x| &x.lines).map(|l| l.caption_text()).filter(|t| !t.trim().is_empty()).collect()
}

/// What the viewer wrote about the sentences "from" to "to"; None = they did not follow the form.
pub fn read(answer: &str, all: &[String], from: usize, to: usize) -> Option<View> {
    let mut points: Vec<Option<(String, u8)>> = vec![None; to - from];
    let mut v = View::default();
    for l in answer.lines() {
        let part: Vec<&str> = l.trim().trim_start_matches(['-', '*', ' ']).split('|').map(|p| p.trim().trim_matches(['*', '"'])).collect();
        let number = |t: &str| t.trim_end_matches('.').parse::<usize>().ok().filter(|n| (from + 1..=to).contains(n)).map(|n| n - 1);
        match part.as_slice() {
            [w, n, why @ ..] if w.eq_ignore_ascii_case("leave") => v.leave = number(n).map(|n| (n, why.join(" "))),
            [w, t, ..] if w.eq_ignore_ascii_case("retell") => v.retell = if t.to_lowercase().starts_with("nothing") { String::new() } else { t.to_string() },
            [n, thought, p, ..] => {
                if let (Some(n), Some(p)) = (number(n), p.chars().find(char::is_ascii_digit).and_then(|c| c.to_digit(10))) {
                    points[n - from] = Some((thought.to_string(), p.min(3) as u8));
                }
            }
            _ => {}
        }
    }
    // a line that is missing here and there is no reason to ask again
    if points.iter().filter(|p| p.is_some()).count() * 10 < points.len() * 8 {
        return None;
    }
    v.felt = points.into_iter().zip(&all[from..to]).map(|(p, s)| { let (thought, points) = p.unwrap_or((String::new(), 1)); Felt { text: s.clone(), thought, points } }).collect();
    Some(v)
}

/// So many sentences in a row have to hold somebody.
const ROW: usize = 3;

impl View {
    /// Rows of sentences that hold nobody: (first, last). A single flat sentence is no fault, it
    /// may be the breath before a joke. There is no number for the whole story on purpose: when
    /// it was tried, an article read aloud did as well as the story, or better, in 5 of 13 cases.
    pub fn dull(&self) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = vec![];
        for (i, w) in self.felt.windows(ROW).enumerate().filter(|(_, w)| w.iter().map(|f| f.points).sum::<u8>() <= 1) {
            match out.last_mut() {
                Some(last) if i <= last.1 + 1 => last.1 = i + w.len() - 1,
                _ => out.push((i, i + w.len() - 1)),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn story(n: usize) -> Vec<String> {
        (1..=n).map(|i| format!("Sentence {i}.")).collect()
    }

    #[test]
    fn reads_what_the_viewer_wrote() {
        let all = story(5);
        let v = read("1 | Birds? | 2\n**2.** | Haha | 3\n3 | So what | 0 points\n- 4 | Yawn | 0\n5 | Aha | 9\nLEAVE | 3 | nothing happens\nRETELL | Birds won a war.", &all, 0, 5).unwrap();
        assert_eq!(v.felt.iter().map(|f| f.points).collect::<Vec<_>>(), [2, 3, 0, 0, 3]);
        assert_eq!(v.leave, Some((2, "nothing happens".into())));
        assert_eq!(v.retell, "Birds won a war.");
        assert_eq!(v.dull(), []);
    }

    #[test]
    fn a_long_story_is_heard_in_parts() {
        let v = read("4 | Hm | 1\n5 | Hm | 1\n1 | old | 3\nLEAVE | 2 | too late\nRETELL | NOTHING", &story(5), 3, 5).unwrap();
        assert_eq!((v.felt.len(), v.leave, v.retell.as_str()), (2, None, ""));
        assert_eq!(v.felt[0].text, "Sentence 4.");
    }

    #[test]
    fn an_answer_without_the_form_is_no_answer() {
        assert_eq!(read("I loved it!", &story(5), 0, 5), None);
        assert_eq!(read("1 | ok | 2\n2 | ok | 2", &story(5), 0, 5), None);
        assert_eq!(View::default().dull(), []);
    }

    #[test]
    fn only_a_row_is_dull() {
        let dull = |p: &[u8]| View { felt: p.iter().map(|p| Felt { points: *p, ..Default::default() }).collect(), ..Default::default() }.dull();
        assert_eq!(dull(&[2, 0, 0, 2, 0, 1, 2]), []);
        assert_eq!(dull(&[2, 0, 0, 0, 1, 2, 0, 1, 0]), [(1, 4), (6, 8)]);
        assert_eq!(dull(&[0, 0]), []);
    }
}
