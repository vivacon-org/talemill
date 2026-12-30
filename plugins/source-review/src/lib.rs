//! Plug-in: The Public Domain Review (free, no key), beside another source. A small non-profit
//! that has collected forgotten true stories since 2011: an alligator farm in Los Angeles, cat
//! pianos, the first guide to skating. An encyclopedia is asked about something you know
//! already; here you find what you did not know to ask for.
//!
//! The texts are CC BY-SA: they may be used, also to earn money, when the author is named. Every
//! page brings its author into the sources of the video. The few essays with other rights are
//! not read. The site is made of files, so there is no search: the list of all titles is
//! fetched once a month (two files) and searched on this computer.
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use studio_domain::ports::FactSource;

/// Another source with the Review added to it. If the Review does not answer, the other one still does.
pub struct WithReview<S> {
    other: S,
    /// The list of all titles is kept in this file.
    keep: PathBuf,
    list: Mutex<Vec<Entry>>,
    /// Pages that were read already: planning and writing ask for the same ones.
    known: Mutex<BTreeMap<String, Option<Page>>>,
}

type Page = (String, String, String);

const SITE: &str = "https://publicdomainreview.org";
/// How its pages are called here, the way an encyclopedia tells two things with one name apart.
const MARK: &str = " (Public Domain Review)";
const MONTH: Duration = Duration::from_secs(30 * 24 * 3600);

/// One story of the Review.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    title: String,
    slug: String,
    essay: bool,
    /// What it is about: a few sentences of an essay, the themes of a collection.
    about: String,
}

static LAST: Mutex<Option<Instant>> = Mutex::new(None);

fn get(path: &str) -> Result<Value> {
    {
        // a small site: never two questions at once
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = *last {
            std::thread::sleep(Duration::from_millis(900).saturating_sub(t.elapsed()));
        }
        *last = Some(Instant::now());
    }
    let r = studio_net::get(format!("{SITE}/page-data/{path}/page-data.json")).header("User-Agent", "talemill/0.1 (fact lookup)").config().ip_family(studio_net::family()).timeout_global(Some(Duration::from_secs(20))).build();
    let mut body = r.call().context("The Public Domain Review does not answer")?.into_body();
    Ok(body.with_config().limit(30 << 20).read_json()?)
}

fn words(s: &str) -> Vec<String> {
    let small = |w: &&str| w.len() < 3 || matches!(*w, "the" | "and" | "for" | "was" | "who" | "from" | "with" | "that");
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !small(w)).map(str::to_string).collect()
}

fn essays(v: &Value) -> Vec<Entry> {
    let all = v["result"]["data"]["allAirtable"]["edges"].as_array();
    all.into_iter().flatten().filter_map(|e| entry(&e["node"]["data"], true)).collect()
}

fn collections(v: &Value) -> Vec<Entry> {
    let all = v["result"]["data"]["collections"]["edges"].as_array();
    all.into_iter().flatten().filter_map(|e| entry(&e["node"]["data"], false)).collect()
}

fn entry(d: &Value, essay: bool) -> Option<Entry> {
    let list = |k: &str| d[k].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
    let themes = if essay { list("Categories") } else { list("Theme") };
    // no channel earns money with these
    if themes.contains("Lust") || themes.contains("Sex") {
        return None;
    }
    let about = if essay { plain(d["Intro"].as_str().unwrap_or_default()) } else { themes };
    Some(Entry { title: plain(d["Title"].as_str()?), slug: d["Slug"].as_str()?.to_string(), essay, about })
}

impl<S> WithReview<S> {
    pub fn new(other: S, keep: PathBuf) -> Self {
        Self { other, keep, list: Mutex::default(), known: Mutex::default() }
    }

    /// All stories. Asks the site only when the list on this computer is older than a month.
    fn all(&self) -> Vec<Entry> {
        let mut list = self.list.lock().unwrap_or_else(|e| e.into_inner());
        if !list.is_empty() {
            return list.clone();
        }
        let kept = || serde_json::from_str::<Vec<Entry>>(&std::fs::read_to_string(&self.keep).ok()?).ok().filter(|l| !l.is_empty());
        let young = std::fs::metadata(&self.keep).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e < MONTH));
        let asked = || -> Result<Vec<Entry>> {
            let new = [essays(&get("essays")?), collections(&get("collections")?)].concat();
            anyhow::ensure!(new.len() > 100, "The Public Domain Review has changed its pages");
            if let Some(d) = self.keep.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&self.keep, serde_json::to_string(&new)?)?;
            Ok(new)
        };
        *list = kept().filter(|_| young).or_else(|| asked().map_err(|e| log::warn!("{e:#}")).ok()).or_else(kept).unwrap_or_default();
        list.clone()
    }

    fn called(&self, name: &str) -> Option<Entry> {
        let title = name.strip_suffix(MARK)?;
        self.all().into_iter().find(|e| e.title.eq_ignore_ascii_case(title.trim()))
    }

    fn story(&self, name: &str) -> Result<Option<Page>> {
        if let Some(p) = self.known.lock().unwrap_or_else(|e| e.into_inner()).get(name) {
            return Ok(p.clone());
        }
        let Some(e) = self.called(name) else { return Ok(None) };
        let p = read(&e)?;
        self.known.lock().unwrap_or_else(|e| e.into_inner()).insert(name.into(), p.clone());
        Ok(p)
    }

    /// The stories in which every word of the question is in the title or in what it is about.
    fn find(&self, question: &str) -> Vec<Entry> {
        let want = words(question.split(" (").next().unwrap_or(question));
        if want.is_empty() {
            return vec![];
        }
        // one word alone is in too many descriptions
        let text = |e: &Entry| words(&if want.len() == 1 { e.title.clone() } else { format!("{} {}", e.title, e.about) });
        let hit = |e: &Entry| { let has = text(e); want.iter().all(|w| has.contains(w)) };
        self.all().into_iter().filter(hit).take(2).collect()
    }
}

/// Reads a story: (source line, address, text). None = its rights do not allow it.
fn read(e: &Entry) -> Result<Option<Page>> {
    let kind = if e.essay { "essay" } else { "collection" };
    let v = get(&format!("{kind}/{}", e.slug))?;
    Ok(page(e, &v["result"]["data"][kind]["data"]))
}

fn page(e: &Entry, d: &Value) -> Option<Page> {
    let get = |k: &str| d[k].as_str().unwrap_or_default();
    // the short texts of the collections are all CC BY-SA; an essay says it itself
    if e.essay && get("Publication_Rights") != "CC-BY-SA" {
        return None;
    }
    let text = if e.essay { format!("{}\n{}", get("Intro"), get("Body")) } else { format!("{}\n{}", get("Preamble"), get("Postscript")) };
    let text = article(&text);
    if text.len() < 400 {
        return None;
    }
    let by: Vec<&str> = d["Contributors"].as_array().into_iter().flatten().filter_map(|c| c["data"]["Name"].as_str()).collect();
    let by = if by.is_empty() { String::new() } else { format!(" by {}", by.join(" and ")) };
    Some((format!("Story, \"{}{MARK}\"{by}, The Public Domain Review (CC BY-SA 4.0)", e.title), format!("{SITE}/{}/{}/", if e.essay { "essay" } else { "collection" }, e.slug), text))
}

impl<S: FactSource> FactSource for WithReview<S> {
    fn search(&self, words: &str) -> Result<Vec<(String, String)>> {
        let words = words.strip_suffix(MARK).unwrap_or(words);
        // both at once: nobody should wait for the Review
        let (known, more) = std::thread::scope(|t| {
            let more = t.spawn(|| self.find(words));
            (self.other.search(words), more.join().unwrap_or_default())
        });
        Ok(more.into_iter().map(|e| (format!("{}{MARK}", e.title), e.about)).chain(known?).collect())
    }

    fn titles(&self, names: &[String]) -> Result<Vec<Option<String>>> {
        // one that cannot be read is no idea
        let mine: Vec<Option<String>> = names.iter().map(|n| self.story(n).ok().flatten().and_then(|_| self.called(n)).map(|e| format!("{}{MARK}", e.title))).collect();
        let others: Vec<String> = names.iter().filter(|n| !n.ends_with(MARK)).cloned().collect();
        let mut others = if others.is_empty() { vec![] } else { self.other.titles(&others)? }.into_iter();
        Ok(names.iter().zip(mine).map(|(n, m)| if n.ends_with(MARK) { m } else { others.next().flatten() }).collect())
    }

    fn page(&self, name: &str) -> Result<Option<Page>> {
        if name.ends_with(MARK) { self.story(name) } else { self.other.page(name) }
    }

    fn wonders(&self, turn: usize) -> Result<Vec<(String, String)>> {
        let mut all = self.all();
        let n = all.len().max(1);
        // jumps through the whole list, every time from another place; 7919 is a prime number
        let picked = (0..n.min(25)).map(|i| (turn.wrapping_mul(101) + i * 7919) % n).collect::<BTreeSet<_>>();
        let mut i = 0;
        all.retain(|_| { i += 1; picked.contains(&(i - 1)) });
        let mine = all.into_iter().map(|e| (format!("{}{MARK}", e.title), short(&e.about)));
        // one from here, one from there: a reader looks more at the beginning of a list. The Review
        // alone is enough, when the other source has nothing to say
        let (mut mine, mut others) = (mine, self.other.wonders(turn).unwrap_or_default().into_iter());
        let mut out = vec![];
        loop {
            let two = [mine.next(), others.next()];
            if two.iter().all(Option::is_none) {
                return Ok(out);
            }
            out.extend(two.into_iter().flatten());
        }
    }
}

/// The first 25 words.
fn short(s: &str) -> String {
    s.split_whitespace().take(25).collect::<Vec<_>>().join(" ")
}

/// An article without pictures, footnotes, links and marks.
fn article(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("{image") {
        out += &rest[..i];
        rest = rest[i..].find("endimage}").map_or("", |j| &rest[i + j + 9..]);
    }
    out += rest;
    let lines = out.lines().map(plain).map(|l| l.trim_start_matches(['#', '>', ' ']).to_string()).filter(|l| l.len() > 40 && !l.starts_with('{'));
    lines.collect::<Vec<_>>().join("\n")
}

/// One line without tags, stars, [links](of the text) and [^1].
fn plain(s: &str) -> String {
    let mut text = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            '*' | '\u{200b}' => {}
            _ if !tag => text.push(c),
            _ => {}
        }
    }
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find('[') {
        out += &rest[..i];
        let Some(j) = rest[i..].find(']') else { break };
        let (inside, after) = (&rest[i + 1..i + j], &rest[i + j + 1..]);
        if !inside.starts_with('^') {
            out += inside;
        }
        rest = if after.starts_with('(') { after.find(')').map_or("", |k| &after[k + 1..]) } else { after };
    }
    out += rest;
    let out = [("&nbsp;", " "), ("&amp;", "&"), ("&quot;", "\""), ("&#39;", "'"), ("\u{2019}", "'"), ("\u{201c}", "\""), ("\u{201d}", "\"")].iter().fold(out, |s, r| s.replace(r.0, r.1));
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct One;
    impl FactSource for One {
        fn search(&self, w: &str) -> Result<Vec<(String, String)>> {
            Ok(vec![(w.into(), "from the other source".into())])
        }
        fn titles(&self, names: &[String]) -> Result<Vec<Option<String>>> {
            Ok(names.iter().cloned().map(Some).collect())
        }
        fn page(&self, name: &str) -> Result<Option<Page>> {
            Ok(Some((name.into(), String::new(), String::new())))
        }
    }

    fn with_list() -> WithReview<One> {
        let e = |t: &str, about: &str| Entry { title: t.into(), slug: "s".into(), essay: false, about: about.into() };
        let r = WithReview::new(One, "/nowhere/list.json".into());
        *r.list.lock().unwrap() = vec![e("Photographs of the Los Angeles Alligator Farm", "Animals"), e("Cat Pianos and Other Imaginary Instruments", "A piano that is played with the tails of cats"), e("The Art of Skating", "Sports")];
        r
    }

    #[test]
    fn an_article_is_only_its_words() {
        let t = article("{image\n  path={/a.jpg}\n  caption={By <a href=\"x\">him</a>.}\nendimage}\n\nFrom 1907 the *Los Angeles Times* [called](https://x.y/z) them the most exotic residents.[^1]\n\n## Short\n\n> A <i>quotation</i> that is long enough to stay in the text of the page.");
        assert_eq!(t, "From 1907 the Los Angeles Times called them the most exotic residents.\nA quotation that is long enough to stay in the text of the page.");
    }

    #[test]
    fn finds_stories_by_their_words_and_never_loses_the_other_source() {
        let r = with_list();
        let hits = r.search("alligator farm").unwrap();
        assert_eq!((hits[0].0.as_str(), hits[1].1.as_str()), ("Photographs of the Los Angeles Alligator Farm (Public Domain Review)", "from the other source"));
        assert_eq!(r.search("tails cats piano").unwrap().len(), 2);
        assert_eq!(r.search("Emu War").unwrap().len(), 1);
        assert_eq!(r.page("Emu War").unwrap().unwrap().0, "Emu War");
        assert_eq!(r.wonders(3).unwrap().len(), 3);
        assert!(r.page("Not there (Public Domain Review)").unwrap().is_none());
    }

    #[test]
    fn only_what_may_be_used_is_read_and_its_author_is_named() {
        let e = Entry { title: "Pens".into(), slug: "pens".into(), essay: true, about: String::new() };
        let mut d = json!({ "Publication_Rights": "CC-BY-SA", "Intro": "", "Body": "He drew with a pen. ".repeat(40), "Contributors": [{ "data": { "Name": "Ann Example" } }] });
        let p = page(&e, &d).unwrap();
        assert_eq!((p.0.as_str(), p.1.as_str()), ("Story, \"Pens (Public Domain Review)\" by Ann Example, The Public Domain Review (CC BY-SA 4.0)", "https://publicdomainreview.org/essay/pens/"));
        d["Publication_Rights"] = json!("All rights reserved");
        assert!(page(&e, &d).is_none());
    }

    /// Asks the real site: cargo test -p source-review -- --ignored
    #[test]
    #[ignore]
    fn finds_the_alligators() {
        let keep = std::env::temp_dir().join(format!("review-{}.json", std::process::id()));
        let r = WithReview::new(One, keep.clone());
        let hits = r.search("Los Angeles Alligator Farm").unwrap();
        assert!(hits[0].0.ends_with(MARK), "{hits:?}");
        let p = r.page(&hits[0].0).unwrap().unwrap();
        assert!(p.2.contains("Lincoln Heights") && p.0.contains("CC BY-SA"), "{p:?}");
        assert!(r.wonders(1).unwrap().len() == 25 && r.all().len() > 1400);
        assert_eq!(r.titles(&["Emu War".into(), hits[0].0.clone()]).unwrap(), [Some("Emu War".to_string()), Some(hits[0].0.clone())]);
        std::fs::remove_file(keep).unwrap();
    }
}
