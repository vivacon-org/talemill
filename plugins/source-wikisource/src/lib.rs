//! Plug-in: old books and newspapers from Wikisource (free, no key), beside another source.
//! An encyclopedia tells what everybody knows already. A book of 1893 tells what the silver
//! teapot cost that the officers gave to the keeper of the lighthouse.
use anyhow::{Context, Result};
use serde_json::Value;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use studio_domain::ports::FactSource;

/// Another source with old books added to it. If the books do not answer, the other source still does.
pub struct WithOldBooks<S>(pub S);

type Page = (String, String, String);

const API: &str = "https://en.wikisource.org/w/api.php";
/// Pages with this in front of their name are read here.
const MARK: &str = "Wikisource: ";
/// Shorter ones say nothing; longer ones are whole books, and the story is one line in them.
const WORDS: std::ops::RangeInclusive<u64> = 120..=6000;

static LAST: Mutex<Option<Instant>> = Mutex::new(None);

fn get(q: &[(&str, &str)]) -> Result<Value> {
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = *last {
            std::thread::sleep(Duration::from_millis(900).saturating_sub(t.elapsed()));
        }
        *last = Some(Instant::now());
    }
    let r = studio_net::get(API).query_pairs(q.iter().copied()).query("format", "json").query("formatversion", "2").header("User-Agent", "talemill/0.1 (fact lookup)").config().ip_family(studio_net::family()).timeout_global(Some(Duration::from_secs(15))).build();
    Ok(r.call().context("Wikisource does not answer")?.body_mut().read_json()?)
}

fn read(title: &str) -> Result<Option<Page>> {
    let v = get(&[("action", "parse"), ("page", title), ("prop", "text"), ("redirects", "1"), ("disableeditsection", "1")])?;
    let Some(name) = v["parse"]["title"].as_str() else { return Ok(None) };
    let text = paragraphs(v["parse"]["text"].as_str().unwrap_or_default());
    if text.len() < 400 {
        return Ok(None);
    }
    let text = format!("(From an old book. It knows its own time well; what it says about today or about science may be out of date.)\n{text}");
    Ok(Some((format!("Old book, \"{MARK}{name}\" (free to use)"), format!("https://en.wikisource.org/wiki/{}", name.replace(' ', "_")), text)))
}

fn find(words: &str) -> Result<Vec<(String, String)>> {
    let v = get(&[("action", "query"), ("list", "search"), ("srsearch", words), ("srprop", "snippet|wordcount"), ("srlimit", "8")])?;
    Ok(v["query"]["search"].as_array().into_iter().flatten().filter(|h| h["wordcount"].as_u64().is_some_and(|n| WORDS.contains(&n))).filter_map(|h| Some((h["title"].as_str()?.to_string(), plain(h["snippet"].as_str()?)))).collect())
}

/// The words that matter. "Interval (music)" is about an interval.
fn strong(name: &str) -> Vec<String> {
    let name = name.split(" (").next().unwrap_or(name).to_lowercase();
    let small = |w: &&str| w.is_empty() || matches!(*w, "the" | "a" | "an" | "of" | "in" | "on" | "at" | "to" | "and" | "for" | "was" | "who" | "miss" | "mrs" | "mr" | "dr" | "sir");
    name.split(|c: char| !c.is_alphanumeric()).filter(|w| !small(w)).map(str::to_string).collect()
}

/// Poets write about seasons and rivers too, but not what happened. And an old encyclopedia
/// knows nothing that the new one does not know better.
const NOT_THESE: [&str; 12] = ["poem", "verse", "song", "lyric", "sonnet", "ballad", "hymn", "poetry", "poetical", "encyclop", "reference work", " v. "];

/// The pages that are about this very thing: "Woman of the Century/Ida Lewis". Tried on 123
/// topics of real videos, pages that only have the words somewhere were nearly all about something
/// else. What is left is rare: two or three topics in a hundred.
fn named(words: &str, hits: Vec<(String, String)>) -> Vec<(String, String)> {
    let want = strong(words);
    let same = |title: &str| {
        let is = strong(title.rsplit('/').next().unwrap_or(title));
        !want.is_empty() && want.iter().all(|w| is.contains(w)) && is.len() <= want.len() + usize::from(want.len() > 1) && !NOT_THESE.iter().any(|p| title.to_lowercase().contains(p))
    };
    hits.into_iter().filter(|h| same(&h.0)).take(2).map(|h| (format!("{MARK}{}", h.0), h.1)).collect()
}

impl<S: FactSource> FactSource for WithOldBooks<S> {
    /// Old books come first: whoever knows the name already wants the details.
    fn search(&self, words: &str) -> Result<Vec<(String, String)>> {
        // both at once: nobody should wait for the books
        let (known, old) = std::thread::scope(|t| {
            // "Ida Lewis (lighthouse keeper)": the old book does not call her that
            let name = words.split(" (").next().unwrap_or(words);
            let old = t.spawn(|| find(name).map(|h| named(name, h)).unwrap_or_default());
            (self.0.search(words), old.join().unwrap_or_default())
        });
        Ok(old.into_iter().chain(known?).collect())
    }

    fn titles(&self, names: &[String]) -> Result<Vec<Option<String>>> {
        self.0.titles(names)
    }

    fn page(&self, name: &str) -> Result<Option<Page>> {
        match name.strip_prefix(MARK) {
            // a book that cannot be read is no reason to have no story
            Some(title) => Ok(read(title).unwrap_or_default()),
            None => self.0.page(name),
        }
    }

    fn wonders(&self, turn: usize) -> Result<Vec<(String, String)>> {
        self.0.wonders(turn)
    }
}

/// The text of the paragraphs: no page numbers, no menus, no style sheets.
fn paragraphs(html: &str) -> String {
    let mut out: Vec<String> = vec![];
    for p in html.split("<p").skip(1).filter(|p| p.starts_with(['>', ' '])) {
        let inside = p.split_once('>').map_or("", |x| x.1);
        let inside = inside.split("</p>").next().unwrap_or("");
        let text = plain(&without(&without(inside, "<style", "</style>"), "<sup", "</sup>"));
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.len() > 40 {
            out.push(text);
        }
    }
    out.join("\n")
}

/// Cuts everything from "from" to "to".
fn without(s: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find(from) {
        out.push_str(&rest[..i]);
        rest = rest[i..].find(to).map_or("", |j| &rest[i + j + to.len()..]);
    }
    out + rest
}

/// Text without tags.
fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            '\u{200b}' => {}
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    let out = [("&#8203;", ""), ("&quot;", "\""), ("&#039;", "'"), ("&#39;", "'"), ("&#32;", " "), ("&#160;", " "), ("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">")].iter().fold(out, |s, r| s.replace(r.0, r.1));
    out.replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct One;
    impl FactSource for One {
        fn search(&self, _: &str) -> Result<Vec<(String, String)>> {
            Ok(vec![("Ida Lewis".into(), "keeper".into())])
        }
        fn titles(&self, names: &[String]) -> Result<Vec<Option<String>>> {
            Ok(names.iter().cloned().map(Some).collect())
        }
        fn page(&self, name: &str) -> Result<Option<Page>> {
            Ok(Some((name.into(), String::new(), String::new())))
        }
    }

    #[test]
    fn reads_only_the_paragraphs() {
        let html = "<div><style>.a{b:c}</style><div class=\"menu\">Back</div><p><span id=\"462\">&#8203;</span><b>LEWIS, Miss Ida,</b> heroine and <i>life-saver</i>, born in Newport &amp; famous<sup class=\"r\">[1]</sup>.</p><pre>no</pre><p>short</p></div>";
        assert_eq!(paragraphs(html), "LEWIS, Miss Ida, heroine and life-saver, born in Newport & famous.");
    }

    #[test]
    fn only_books_that_name_the_thing() {
        let hits = ["Woman of the Century/Ida Lewis", "Woman of the Century/Graceanna Lewis", "1911 Encyclopaedia/Newport"].map(|t| (t.to_string(), String::new())).to_vec();
        let n = named("Ida Lewis", hits.clone());
        assert_eq!(n.iter().map(|h| h.0.as_str()).collect::<Vec<_>>(), ["Wikisource: Woman of the Century/Ida Lewis"]);
        assert!(named("the", hits).is_empty());
        // what the real search answered for these topics
        let first = |topic: &str, titles: &[&str]| named(topic, titles.iter().map(|t| (t.to_string(), String::new())).collect()).first().map(|h| h.0.trim_start_matches(MARK).to_string());
        assert_eq!(first("Pied Piper of Hamelin", &["The Folk-Lore Journal/Volume 2/The Pied Piper of Hamelin"]).as_deref(), Some("The Folk-Lore Journal/Volume 2/The Pied Piper of Hamelin"));
        assert_eq!(first("Interval (music)", &["A Dictionary of Music and Musicians/Interval"]).as_deref(), Some("A Dictionary of Music and Musicians/Interval"));
        for (topic, wrong) in [
            ("Season", "Poems (Chesterton, 1915)/Sonnet with the Compliments of the Season"),
            ("Derivative", "In re Caremark International, Inc. Derivative Litigation"),
            ("Time in Spain", "Men of the Time, eleventh edition/Alfonso XII., King of Spain"),
            ("Apollo 15", "An Annotated Bibliography of the Apollo Program/Apollo Technology"),
            ("Volga", "Poems (Proctor)/The Lower Volga"),
            ("Octopus", "1911 Encyclopædia Britannica/Octopus"),
            ("Fullo", "Catholic Encyclopedia (1913)/Peter Fullo"),
            ("Fullo", "Lives of the Saints/Peter Fullo"),
        ] {
            assert_eq!(first(topic, &[wrong]), None, "{topic}");
        }
    }

    #[test]
    fn other_pages_come_from_the_other_source() {
        assert_eq!(WithOldBooks(One).page("Emu War").unwrap().unwrap().0, "Emu War");
        assert_eq!(WithOldBooks(One).titles(&["A".into()]).unwrap(), [Some("A".to_string())]);
    }

    /// Asks the real site: cargo test -p source-wikisource -- --ignored
    #[test]
    #[ignore]
    fn finds_the_book_of_1893() {
        let s = WithOldBooks(One);
        let hits = s.search("Ida Lewis (lighthouse keeper)").unwrap();
        assert_eq!(hits[0].0, "Wikisource: Woman of the Century/Ida Lewis");
        assert!(s.page(&hits[0].0).unwrap().unwrap().2.contains("silver teapot worth $150"));
    }
}
