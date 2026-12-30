//! Plug-in: real pictures from Wikimedia Commons (free, no key). Only pictures
//! without copyright are offered: public domain and CC0. Everything else would
//! need a credit in the picture or may not be used to earn money.
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::time::Duration;
use studio_domain::ports::{Picture, PictureSource};
use studio_net::ureq;

pub struct Commons;

const API: &str = "https://commons.wikimedia.org/w/api.php";
/// Where small versions and originals are.
const SITE: &str = "https://thumb.wikimedia.org https://upload.wikimedia.org";
const AGENT: &str = "talemill/0.1 (picture lookup)";

impl PictureSource for Commons {
    fn find(&self, words: &str) -> Result<Vec<Picture>> {
        let q = format!("{words} filetype:bitmap haslicense:unrestricted");
        let ask = [
            ("action", "query"),
            ("generator", "search"),
            ("gsrsearch", q.as_str()),
            ("gsrnamespace", "6"),
            ("gsrlimit", "30"),
            ("prop", "imageinfo"),
            ("iiprop", "url|size|mime|extmetadata"),
            ("iiextmetadatafilter", "LicenseShortName|License|Copyrighted|Artist|Restrictions|ObjectName"),
            ("iiurlwidth", "330"),
            ("format", "json"),
            ("formatversion", "2"),
        ];
        let get = || -> Result<Value> {
            let r = studio_net::get(API).query_pairs(ask).header("User-Agent", AGENT).config().ip_family(studio_net::family()).timeout_global(Some(Duration::from_secs(20))).build();
            Ok(r.call().context("Wikimedia Commons does not answer")?.body_mut().read_json()?)
        };
        // one question a second at most, and more patience when it is busy
        std::thread::sleep(Duration::from_secs(1));
        let mut answer = get();
        for wait in [2, 3, 5, 8, 15, 30] {
            if !busy(&answer) {
                break;
            }
            std::thread::sleep(Duration::from_secs(wait));
            answer = get();
        }
        let v = answer?;
        if let Some(e) = v["error"]["info"].as_str() {
            bail!("{e}");
        }
        let mut pages = v["query"]["pages"].as_array().cloned().unwrap_or_default();
        pages.sort_by_key(|p| p["index"].as_i64().unwrap_or(999));
        Ok(pages.iter().filter_map(picture).collect())
    }

    fn fetch(&self, p: &Picture) -> Result<Vec<u8>> {
        ensure!(SITE.split(' ').any(|s| p.thumb.starts_with(&format!("{s}/"))), "this picture does not come from Wikimedia Commons");
        // a width the servers have ready
        let url = if p.width > 1920 { p.thumb.replace("/330px-", "/1920px-") } else { original(&p.thumb) };
        let get = |u: &str| -> Result<Vec<u8>> {
            let r = studio_net::get(u).header("User-Agent", AGENT).config().ip_family(studio_net::family()).timeout_global(Some(Duration::from_secs(60))).build();
            Ok(r.call()?.body_mut().with_config().limit(40 << 20).read_to_vec()?)
        };
        get(&url).or_else(|_| get(&p.thumb.replace("/330px-", "/1280px-"))).context("the picture could not be loaded")
    }

    fn site(&self) -> &str {
        SITE
    }
}

/// It asks for patience, in the answer or instead of one (429, 503).
fn busy(answer: &Result<Value>) -> bool {
    match answer {
        Ok(v) => v["error"]["code"].as_str().is_some_and(|c| c.contains("busy") || c.contains("ratelimited")),
        Err(e) => matches!(e.downcast_ref::<ureq::Error>(), Some(ureq::Error::StatusCode(429 | 503))),
    }
}

/// ".../commons/thumb/a/ab/X.jpg/330px-X.jpg" -> ".../commons/a/ab/X.jpg"
fn original(thumb: &str) -> String {
    match thumb.split_once("/thumb/") {
        Some((a, b)) => format!("{}/{}", a.replace("//thumb.", "//upload."), b.rsplit_once('/').map_or(b, |x| x.0)),
        None => thumb.to_string(),
    }
}

/// Only what is free for every use and large enough.
fn picture(p: &Value) -> Option<Picture> {
    let i = &p["imageinfo"][0];
    let m = |k: &str| plain(i["extmetadata"][k]["value"].as_str().unwrap_or_default());
    let licence = m("LicenseShortName");
    let code = m("License").to_lowercase();
    let free = code == "pd" || code == "cc0" || code.starts_with("pd-") || licence.to_lowercase().contains("public domain") || licence.starts_with("CC0") || licence.starts_with("No restrictions");
    // a living person, a trademark: free of copyright, but not free for ads
    let held = !m("Restrictions").is_empty();
    let (width, height) = (i["width"].as_u64()? as u32, i["height"].as_u64()? as u32);
    let mime = i["mime"].as_str()?;
    if !free || held || width.min(height) < 500 || width.max(height) < 900 || !matches!(mime, "image/jpeg" | "image/png") {
        return None;
    }
    let id = p["title"].as_str()?.to_string();
    let title = id.trim_start_matches("File:").rsplit_once('.').map_or(id.as_str(), |x| x.0).replace('_', " ");
    Some(Picture {
        title: title.chars().take(90).collect(),
        author: author(&m("Artist")),
        licence: if licence.to_lowercase().contains("cc0") { "CC0".into() } else { "public domain".into() },
        page: i["descriptionurl"].as_str()?.to_string(),
        thumb: i["thumburl"].as_str()?.split('?').next()?.to_string(),
        id,
        width,
        height,
    })
}

/// One short name: archives often write a whole sentence, or the same name twice.
fn author(t: &str) -> String {
    if t.to_lowercase().starts_with("unknown") {
        return "unknown author".into();
    }
    if t.contains("Library of Congress") || t.contains("PPOC") {
        return "Library of Congress".into();
    }
    let (a, b) = t.split_at(t.char_indices().nth(t.chars().count() / 2).map_or(0, |c| c.0));
    let t = if a.trim() == b.trim() { a } else { t };
    if t.len() <= 44 {
        return t.trim().to_string();
    }
    // up to the last comma or word that fits
    let short: String = t.chars().take(44).collect();
    short.rsplit_once([',', ';', '(']).or_else(|| short.rsplit_once(' ')).map_or(short.as_str(), |x| x.0).trim().to_string()
}

/// Text without tags, on one line.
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
    out.replace("&quot;", "\"").replace("&#039;", "'").replace("&amp;", "&").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn page(licence: &str, code: &str, held: &str) -> Value {
        let v = |x: &str| json!({ "value": x });
        json!({ "title": "File:Old_bridge.jpg", "imageinfo": [{ "width": 2400, "height": 1600, "mime": "image/jpeg", "descriptionurl": "https://commons.wikimedia.org/wiki/File:Old_bridge.jpg",
            "thumburl": "https://thumb.wikimedia.org/wikipedia/commons/thumb/a/ab/Old_bridge.jpg/330px-Old_bridge.jpg?utm_source=x",
            "extmetadata": { "LicenseShortName": v(licence), "License": v(code), "Artist": v("<a href='x'>Jane\n Doe</a>"), "Restrictions": v(held) } }] })
    }
    #[test]
    fn waits_when_it_is_asked_to() {
        let no = |code| Err(ureq::Error::StatusCode(code)).context("Wikimedia Commons does not answer");
        assert!(busy(&no(429)) && busy(&no(503)) && !busy(&no(404)));
        assert!(busy(&Ok(json!({ "error": { "code": "cirrussearch-too-busy-error" } }))) && !busy(&Ok(json!({ "query": {} }))));
    }

    #[test]
    fn takes_only_what_is_free() {
        let p = picture(&page("Public domain", "pd", "")).unwrap();
        assert_eq!((p.title.as_str(), p.author.as_str(), p.licence.as_str()), ("Old bridge", "Jane Doe", "public domain"));
        assert!(picture(&page("CC BY-SA 4.0", "cc-by-sa-4.0", "")).is_none());
        assert!(picture(&page("Public domain", "pd", "personality")).is_none());
        assert_eq!(original(&p.thumb), "https://upload.wikimedia.org/wikipedia/commons/a/ab/Old_bridge.jpg");
    }
}
