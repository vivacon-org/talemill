//! The user's own words -> the plain narration that "stage" understands.

/// Paragraphs become scenes; one long paragraph is cut after every second or
/// third sentence.
/// "talk": the lines have names ("MIA: Hello.") and stay as they are.
pub fn outline(title: &str, text: &str, talk: bool) -> String {
    let text = text.replace('\r', "").replace(['{', '}'], "");
    let text = text.trim();
    if text.contains("\n---") {
        return text.to_string();
    }
    if talk {
        let first = text.lines().find(|l| !l.trim().is_empty() && !l.starts_with('[')).unwrap_or("").rsplit(':').next().unwrap_or("").trim().trim_end_matches(['.', '!', '?']);
        let title = if title.trim().is_empty() { first } else { title.trim() };
        return format!("title: {}\nown: 1\nabout: {}\n---\n{text}\n", title.replace('\n', " "), title.replace('\n', " "));
    }
    let paragraphs: Vec<&str> = text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()).collect();
    let mut scenes: Vec<String> = vec![];
    for p in paragraphs {
        let mut cur: Vec<String> = vec![];
        for s in sentences(p) {
            let long: usize = cur.iter().map(|c| c.split_whitespace().count()).sum();
            if cur.len() >= 3 || long > 26 {
                scenes.push(std::mem::take(&mut cur).join("\n"));
            }
            cur.push(s);
        }
        // one short sentence alone belongs to the scene before it
        match scenes.last_mut() {
            Some(last) if cur.len() == 1 && last.lines().count() < 3 && cur[0].split_whitespace().count() < 6 => *last += &format!("\n{}", cur[0]),
            _ if !cur.is_empty() => scenes.push(cur.join("\n")),
            _ => {}
        }
    }
    let first = sentences(text).into_iter().next().unwrap_or_default();
    let title = if title.trim().is_empty() { first.trim_end_matches(['.', '!', '?']).to_string() } else { title.trim().to_string() };
    format!("title: {}\nown: 1\nabout: {}\n---\n{}\n", title.replace('\n', " "), first, scenes.join("\n\n"))
}

fn sentences(p: &str) -> Vec<String> {
    let (mut out, mut cur) = (vec![], String::new());
    let words: Vec<&str> = p.split_whitespace().collect();
    for (i, w) in words.iter().copied().enumerate() {
        let name = studio_domain::stage::goes_on(&words, i, cur.is_empty());
        cur += w;
        let ends = w.trim_end_matches(['"', '\'', ')', '\u{201d}', '*']).ends_with(['.', '!', '?']);
        let short = matches!(w, "Mr." | "Mrs." | "Dr." | "St." | "vs." | "No." | "Sr." | "Jr." | "U.S." | "a.m." | "p.m.");
        if ends && !short && !name {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(' ');
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn own_words_become_scenes() {
        let t = super::outline("", "In 1932 a war began. It was against birds. Dr. Smith was there. The birds won. Nobody was proud.\n\nThe end.", false);
        assert!(t.starts_with("title: In 1932 a war began\n"));
        assert_eq!(t.split("---").nth(1).unwrap().trim().split("\n\n").count(), 2, "{t}");
        assert!(t.contains("Dr. Smith was there."));
        assert_eq!(super::sentences("J. M. Elben agrees. It was plan B. The clerk J. M. Elben left."), ["J. M. Elben agrees.", "It was plan B.", "The clerk J. M. Elben left."]);
    }
}
