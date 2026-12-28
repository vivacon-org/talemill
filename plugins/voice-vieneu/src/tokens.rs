//! Sounds -> the numbers that the model learned for them. Its list (tokenizer.json) joins the bytes of one
//! sound, and a space with the sound behind it, and nothing longer: so every sound is looked at alone.
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::HashMap;

pub struct Tokens {
    known: HashMap<String, i64>,
    /// Two pieces that become one, and how early that happens.
    joins: HashMap<(String, String), usize>,
    /// The letter that the list writes for each byte.
    letters: Vec<char>,
}

/// The list writes every byte as a letter that can be seen.
fn letters() -> Vec<char> {
    let seen = |b: u32| matches!(b, 0x21..=0x7e | 0xa1..=0xac | 0xae..=0xff);
    let mut next = 0x100;
    (0..256u32)
        .map(|b| {
            let c = if seen(b) { b } else { next };
            next += u32::from(!seen(b));
            char::from_u32(c).unwrap_or(' ')
        })
        .collect()
}

impl Tokens {
    pub fn read(file: &Value) -> Result<Self> {
        let known = file["model"]["vocab"].as_object().context("tokenizer.json has no words")?.iter().filter_map(|(k, v)| Some((k.clone(), v.as_i64()?))).collect();
        let pair = |v: &Value| Some((v[0].as_str()?.to_string(), v[1].as_str()?.to_string()));
        let joins = file["model"]["merges"].as_array().context("tokenizer.json has no pairs")?.iter().enumerate().filter_map(|(i, v)| Some((pair(v)?, i))).collect();
        Ok(Self { known, joins, letters: letters() })
    }

    /// What the model does not know is left out.
    pub fn numbers(&self, sounds: &str) -> Vec<i64> {
        let (mut out, mut space) = (vec![], false);
        for c in sounds.trim().chars() {
            if c.is_whitespace() {
                space = true;
                continue;
            }
            // a number (the tone of a syllable) never joins the space before it
            if space && c.is_numeric() {
                self.piece(" ", &mut out);
                space = false;
            }
            self.piece(&format!("{}{c}", if space { " " } else { "" }), &mut out);
            space = false;
        }
        out
    }

    fn piece(&self, text: &str, out: &mut Vec<i64>) {
        let mut parts: Vec<String> = text.bytes().map(|b| self.letters[b as usize].to_string()).collect();
        while let Some((i, _)) = parts.windows(2).enumerate().filter_map(|(i, p)| Some((i, *self.joins.get(&(p[0].clone(), p[1].clone()))?))).min_by_key(|x| x.1) {
            let second = parts.remove(i + 1);
            parts[i] += &second;
        }
        out.extend(parts.iter().filter_map(|p| self.known.get(p)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_joins_its_bytes_and_the_space_before_it() {
        let file = serde_json::json!({"model": {
            "vocab": {"a": 1, "\u{120}": 2, "\u{c9}\u{13b}": 3, "\u{120}\u{c9}\u{13b}": 4, "6": 5, "\u{120}a": 6, ".": 7},
            "merges": [["\u{c9}", "\u{13b}"], ["\u{120}", "a"], ["\u{120}", "\u{c9}\u{13b}"]]
        }});
        let t = Tokens::read(&file).unwrap();
        // the space joins a sound, but not a tone; what is not in the list is left out
        assert_eq!(t.numbers("a\u{259} \u{259}6 a 6 z."), [1, 3, 4, 5, 6, 2, 5, 2, 7]);
        assert!(t.numbers("").is_empty());
    }
}
