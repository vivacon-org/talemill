//! Plug-in: facts from Wikipedia (free, no key, CC BY-SA 4.0).
use anyhow::{Result, bail};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use studio_domain::ports::FactSource;

pub struct Wikipedia;

type Page = (String, String, String);

const API: &str = "https://en.wikipedia.org/w/api.php";

/// When the last question was asked, so that they do not come too fast.
static LAST: Mutex<Option<Instant>> = Mutex::new(None);
/// Pages that were read already: planning and writing ask for the same ones.
static KNOWN: Mutex<Option<HashMap<String, Option<Page>>>> = Mutex::new(None);

/// Asks again: a busy server or a bad connection often passes, and "too many
/// questions" (429) passes after a minute.
fn get(q: &[(&str, &str)]) -> Result<Value> {
    let ask = || -> Result<Value> {
        {
            let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(t) = *last {
                std::thread::sleep(Duration::from_millis(900).saturating_sub(t.elapsed()));
            }
            *last = Some(Instant::now());
        }
        let r = studio_net::get(API).query_pairs(q.iter().copied()).header("User-Agent", "talemill/0.1 (fact lookup)").config().ip_family(studio_net::family()).timeout_global(Some(Duration::from_secs(15))).build();
        let v: Value = r.call()?.body_mut().read_json()?;
        match v["error"]["info"].as_str() {
            Some(e) => bail!("{e}"),
            None => Ok(v),
        }
    };
    let mut why = String::new();
    for wait in [0, 3, 8, 20, 45] {
        // no connection at all: waiting a minute would only be annoying
        if wait > 8 && !why.contains("429") {
            break;
        }
        std::thread::sleep(Duration::from_secs(wait));
        match ask() {
            Ok(v) => return Ok(v),
            Err(e) => why = e.to_string(),
        }
    }
    if why.contains("429") {
        bail!("Wikipedia got too many questions from here. Wait a few minutes and try again.");
    }
    bail!("Wikipedia does not answer: {why}")
}

fn read(name: &str) -> Result<Option<Page>> {
    let known = || KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = known().as_ref().and_then(|k| k.get(name)) {
        return Ok(p.clone());
    }
    let p = load(name)?;
    let mut k = known();
    let k = k.get_or_insert_default();
    if k.len() > 200 {
        k.clear();
    }
    k.insert(name.to_string(), p.clone());
    Ok(p)
}

fn load(name: &str) -> Result<Option<Page>> {
    let v = get(&[("action", "query"), ("prop", "extracts|pageprops"), ("ppprop", "disambiguation"), ("explaintext", "1"), ("redirects", "1"), ("titles", name), ("format", "json"), ("formatversion", "2")])?;
    let p = &v["query"]["pages"][0];
    let (Some(title), text) = (p["title"].as_str(), p["extract"].as_str().unwrap_or_default()) else { return Ok(None) };
    // lists of other meanings are no story
    if text.len() < 400 || p["pageprops"]["disambiguation"].is_string() || text.lines().next().is_some_and(|l| l.contains("may refer to")) {
        return Ok(None);
    }
    // the end of an article is only links
    let end = ["\n== See also", "\n== References", "\n== Notes", "\n== External links"].iter().filter_map(|h| text.find(h)).min().unwrap_or(text.len());
    Ok(Some((format!("Wikipedia, \"{title}\" (CC BY-SA 4.0)"), format!("https://en.wikipedia.org/wiki/{}", title.replace(' ', "_")), text[..end].to_string())))
}

impl FactSource for Wikipedia {
    fn titles(&self, names: &[String]) -> Result<Vec<Option<String>>> {
        let v = get(&[("action", "query"), ("prop", "pageprops"), ("ppprop", "disambiguation"), ("redirects", "1"), ("titles", &names.join("|")), ("format", "json"), ("formatversion", "2")])?;
        let list = |k: &str| v["query"][k].as_array().cloned().unwrap_or_default();
        let (tidied, redirects, pages) = (list("normalized"), list("redirects"), list("pages"));
        let follow = |l: &[Value], n: String| l.iter().find(|x| x["from"] == n.as_str()).and_then(|x| x["to"].as_str()).map(str::to_string).unwrap_or(n);
        Ok(names
            .iter()
            .map(|n| {
                let t = follow(&redirects, follow(&tidied, n.clone()));
                pages.iter().any(|p| p["title"] == t.as_str() && p["pageid"].is_number() && !p["pageprops"]["disambiguation"].is_string()).then_some(t)
            })
            .collect())
    }

    fn page(&self, name: &str) -> Result<Option<Page>> {
        read(name)
    }

    fn wonders(&self, turn: usize) -> Result<Vec<(String, String)>> {
        // three parts in one question, other ones every time
        let names: Vec<String> = [0, 1, 2].iter().map(|i| format!("Wikipedia:Unusual articles/{}", UNUSUAL[(turn + i * 2) % UNUSUAL.len()])).collect();
        let v = get(&[("action", "query"), ("prop", "revisions"), ("rvprop", "content"), ("rvslots", "main"), ("redirects", "1"), ("titles", &names.join("|")), ("format", "json"), ("formatversion", "2")])?;
        let pages = v["query"]["pages"].as_array().into_iter().flatten();
        let all: Vec<(String, String)> = pages.filter_map(|p| p["revisions"][0]["slots"]["main"]["content"].as_str()).flat_map(rows).collect();
        // forty of them, from everywhere in the tables
        let step = (all.len() / 40).max(1);
        Ok(all.into_iter().skip(turn / UNUSUAL.len() % step).step_by(step).take(40).collect())
    }

    fn search(&self, words: &str) -> Result<Vec<(String, String)>> {
        let found = get(&[("action", "query"), ("list", "search"), ("srsearch", words), ("srlimit", "5"), ("format", "json")])?;
        let hits = found["query"]["search"].as_array().into_iter().flatten();
        // lists contain every word there is, so they match everything
        Ok(hits.filter_map(|h| Some((h["title"].as_str()?.to_string(), plain(h["snippet"].as_str().unwrap_or_default())))).filter(|h| !h.0.starts_with("List of")).collect())
    }
}

/// Parts of the page "Wikipedia:Unusual articles", which people have collected since 2004.
const UNUSUAL: [&str; 9] = ["History", "Technology, inventions and products", "Science", "Food", "Sports", "Folklore", "Places and infrastructure", "Society, economy and law", "Military"];

/// The rows "| '''[[Emu War]]'''" and "| What is strange about it" of these tables.
fn rows(wiki: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut name = None;
    for l in wiki.lines().map(str::trim) {
        let Some(cell) = l.strip_prefix('|').filter(|c| !c.starts_with(['-', '}', '+'])) else {
            name = None;
            continue;
        };
        if let Some(name) = name.take() {
            out.push((name, unlinked(cell)));
        } else if let Some(link) = cell.split_once("'''").and_then(|x| x.1.split_once("[[")).and_then(|x| x.1.split_once("]]")) {
            let title = link.0.split(['|', '#']).next().unwrap_or("").trim_start_matches(':').trim();
            name = Some(title.to_string()).filter(|t| !t.is_empty() && !t.starts_with("List of"));
        }
    }
    out.retain(|r| r.1.len() > 10);
    out
}

/// "a [[Pun|joke]] about ''birds''{{efn|x}}" -> "a joke about birds"
fn unlinked(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("[[") {
        out += &rest[..i];
        let Some(j) = rest[i..].find("]]") else { break };
        out += rest[i + 2..i + j].rsplit('|').next().unwrap_or("");
        rest = &rest[i + j + 2..];
    }
    out += rest;
    while let Some(i) = out.find("{{") {
        let end = out[i..].find("}}").map_or(out.len(), |j| i + j + 2);
        out.replace_range(i..end, "");
    }
    let out = out.split("<ref").next().unwrap_or("").replace("''", "");
    plain(&out).split_whitespace().take(25).collect::<Vec<_>>().join(" ")
}

/// Text without tags.
fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&quot;", "\"").replace("&#039;", "'").replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unusual_articles_are_rows_of_a_table() {
        let t = "{|\n|-\n| {{icon|GA}} '''[[Cagot]]'''\n| A group in [[France|the south of France]], and nobody ''really'' knows why.{{efn|x}}\n|-\n| '''''[[Snow (film)|Snow]]'''''\n| short\n|-\n| '''[[List of birds]]'''\n| Many birds that are strange.\n|}\n* [[Other]]";
        assert_eq!(rows(t), [("Cagot".to_string(), "A group in the south of France, and nobody really knows why.".to_string())]);
    }

    /// Asks the real site: cargo test -p source-wikipedia -- --ignored
    #[test]
    #[ignore]
    fn there_are_wonders() {
        let (a, b) = (Wikipedia.wonders(0).unwrap(), Wikipedia.wonders(4).unwrap());
        assert!(a.len() == 40 && b.len() == 40 && a != b, "{a:?}");
    }
}
