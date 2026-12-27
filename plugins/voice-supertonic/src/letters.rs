//! Text -> the numbers of its letters, as the model learned them.
use unicode_normalization::UnicodeNormalization;

/// The same text with only the signs that the model knows, between the marks of its language.
pub fn clean(text: &str, language: &str) -> String {
    let mut t = String::new();
    // letters and their accents apart: that is how the model reads Vietnamese
    for c in text.nfkd() {
        match c {
            '\u{2013}' | '\u{2011}' | '\u{2014}' => t.push('-'),
            '\u{201c}' | '\u{201d}' | '\u{ab}' | '\u{bb}' => t.push('"'),
            '\u{2018}' | '\u{2019}' | '\u{b4}' | '`' => t.push('\''),
            '_' | '[' | ']' | '|' | '/' | '#' | '*' | '~' | '^' | '<' | '>' | '\u{2190}'..='\u{21ff}' => t.push(' '),
            '\\' | '\u{a9}' | '\u{fe0f}' | '\u{2600}'..='\u{27bf}' | '\u{1f000}'..='\u{1ffff}' => {}
            c => t.push(c),
        }
    }
    let mut t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    for c in [",", ".", "!", "?", ";", ":"] {
        t = t.replace(&format!(" {c}"), c);
    }
    if !t.ends_with(|c: char| ".!?;:,'\")}\u{2026}".contains(c)) {
        t.push('.');
    }
    format!("<{language}>{t}</{language}>")
}

/// A letter that the model does not know is left out.
pub fn numbers(text: &str, known: &[i64]) -> Vec<i64> {
    text.chars().filter_map(|c| known.get(c as usize).copied()).filter(|n| *n >= 0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_model_knows_is_left() {
        assert_eq!(clean("Woa !! \u{1f389} Đã", "vi"), "<vi>Woa!! Đa\u{303}.</vi>");
        assert_eq!(clean("\u{201c}Bột\u{201d} \u{2013} con", "vi"), "<vi>\"Bo\u{323}\u{302}t\" - con.</vi>");
        assert_eq!(numbers("ab?", &{ let mut k = vec![-1; 128]; (k[97], k[98]) = (5, 6); k }), [5, 6]);
    }
}
