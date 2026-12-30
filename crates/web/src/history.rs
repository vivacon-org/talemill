//! Who did what. Everything that a page changes passes here, so nothing is forgotten; what was
//! changed is in the database already, this only writes the line for the page History.
use crate::Server;
use axum::Extension;
use axum::extract::{Request, State};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use std::sync::Arc;
use studio_domain::library::Deed;

/// What the address does not say. An empty text leaves what the address says.
#[derive(Clone, Default)]
pub struct Tell {
    pub what: &'static str,
    pub channel: String,
    pub thing: String,
    /// Nothing was changed, so there is nothing to write down.
    pub nothing: bool,
}

/// The answer of a change together with what to write down about it.
pub fn tell(channel: &str, thing: &str) -> Extension<Tell> {
    Extension(Tell { channel: channel.into(), thing: thing.chars().take(200).collect(), ..Default::default() })
}

/// The words for a change, and which part of the address is the channel and which the thing. None:
/// this only asks, or tries something out.
fn words(method: &Method, path: &str) -> Option<(&'static str, String, String)> {
    let p: Vec<&str> = path.trim_start_matches("/api/").split('/').collect();
    let (put, post, delete) = (method == Method::PUT, method == Method::POST, method == Method::DELETE);
    let of = |i: usize| p.get(i).map(|t| t.to_string()).unwrap_or_default();
    let video = |what| Some((what, of(1), of(2)));
    match p.as_slice() {
        ["plugs", _] if put => Some(("chose a plug-in", String::new(), of(1))),
        ["settings", _, "fetch"] => Some(("fetched a model", String::new(), of(1))),
        ["settings", _, _] if put => Some(("changed a setting", String::new(), format!("{}, {}", of(1), of(2)))),
        ["jobs", _] if delete => Some(("took a job off the list", String::new(), of(1))),
        ["jobs", _, "again"] => Some(("tried again", String::new(), of(1))),
        ["orders"] => Some(("ordered a video", String::new(), String::new())),
        ["channels"] if put => Some(("saved the channel", String::new(), String::new())),
        ["channels", _, "topics"] if post => Some(("looked for topics", of(1), String::new())),
        ["channels", _, "learn"] => Some(("learned from a video for", of(1), String::new())),
        ["channels", _, "topics"] if put => Some(("added a topic", of(1), String::new())),
        ["topics", _] if delete => Some(("dropped a topic", String::new(), of(1))),
        ["topics", _] if post => Some(("put a topic back", String::new(), of(1))),
        ["topics", _, "again"] => Some(("brought back a video", String::new(), String::new())),
        ["videos", _, _] if put => video("changed the video"),
        ["videos", _, _] if delete => video("moved to the trash"),
        ["trash", _, _] if post => video("took out of the trash"),
        ["archive", _, _] if put => Some(("put into the archive", String::new(), of(2))),
        ["archive", _, _] if delete => Some(("deleted for good", String::new(), of(2))),
        ["videos", _, _, "make"] => video("ordered the film"),
        ["videos", _, _, "teaser"] if post => video("ordered a teaser for"),
        ["videos", _, _, "retell"] => video("ordered a copy in another language of"),
        ["videos", _, _, "subtitles", l] if post => Some(("translated", of(1), format!("{}, {l}", of(2)))),
        ["videos", _, _, "subtitles", l] if put => Some(("corrected the subtitles", of(1), format!("{}, {l}", of(2)))),
        ["videos", _, _, "subtitles", l] if delete => Some(("removed the subtitles", of(1), format!("{}, {l}", of(2)))),
        ["videos", _, _, "subtitles", l, "make"] => Some(("ordered the film in a language", of(1), format!("{}, {l}", of(2)))),
        ["videos", _, _, "posts"] if post => video("wrote down a post"),
        ["videos", _, _, "posts", _] if put => video("typed in numbers"),
        ["videos", _, _, "posts", _] if delete => video("removed a post"),
        ["videos", _, _, "copy"] => video("copied the video"),
        ["videos", _, _, "restage"] => video("chose all pictures again"),
        ["videos", _, _, "paint"] => video("ordered painted pictures"),
        ["videos", _, _, "imagine"] => video("let the writer describe the pictures"),
        ["videos", _, _, "act"] => video("let the writer direct the voice"),
        ["videos", _, _, "text"] if put => video("changed the script"),
        ["videos", _, _, "viewer"] if post => video("asked a first viewer"),
        ["styles"] if put => Some(("saved a look", String::new(), String::new())),
        ["photos"] if post => Some(("kept a picture", String::new(), String::new())),
        ["photos", "own"] => Some(("added a picture", String::new(), String::new())),
        _ => None,
    }
}

pub async fn remember(State(s): State<Arc<Server>>, req: Request, next: Next) -> Response {
    let known = if matches!(*req.method(), Method::GET | Method::HEAD) { None } else { words(req.method(), req.uri().path()) };
    // the page sends the name that somebody typed in; the password is the same for all
    let who = req.headers().get("x-who").and_then(|v| v.to_str().ok()).map(|v| percent_encoding::percent_decode_str(v).decode_utf8_lossy().trim().chars().take(40).collect::<String>()).unwrap_or_default();
    let r = next.run(req).await;
    let told = r.extensions().get::<Tell>().cloned().unwrap_or_default();
    if let Some((what, channel, thing)) = known.filter(|_| r.status().is_success() && !told.nothing) {
        let or = |a: String, b: String| if a.is_empty() { b } else { a };
        let d = Deed { who, what: or(told.what.into(), what.into()), channel: or(told.channel, channel), thing: or(told.thing, thing), ..Default::default() };
        let _ = tokio::task::spawn_blocking(move || if let Err(e) = s.studio.library.remember(&d) { log::warn!("{e:#}") }).await;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Addresses that change nothing: they ask the writer, or try something out.
    const ONLY_ASK: [&str; 7] = ["/api/plugs/{part}/{plug}/test", "/api/plan/facts", "/api/plan/think", "/api/plan/chapters", "/api/rewrite", "/api/styles/sample", "/api/videos/{c}/{v}/titles"];

    #[test]
    fn every_change_of_the_page_has_its_words() {
        let (mut seen, mut missing) = (0, vec![]);
        for line in include_str!("routes.rs").lines().filter_map(|l| l.trim().strip_prefix(".route(\"")) {
            let (path, does) = line.split_once('"').unwrap();
            for (m, name) in [(Method::PUT, "put("), (Method::POST, "post("), (Method::DELETE, "delete(")] {
                if does.contains(name) && !ONLY_ASK.contains(&path) {
                    seen += 1;
                    if words(&m, path).is_none() {
                        missing.push(format!("{m} {path}"));
                    }
                }
            }
        }
        assert!(seen > 25 && missing.is_empty(), "{seen}, without words: {missing:?}");
        assert!(ONLY_ASK.iter().all(|p| words(&Method::POST, p).is_none()));
    }

    #[test]
    fn the_address_says_what_it_was_done_to() {
        assert_eq!(words(&Method::DELETE, "/api/videos/quiz/five-facts"), Some(("moved to the trash", "quiz".into(), "five-facts".into())));
        assert_eq!(words(&Method::PUT, "/api/videos/quiz/five-facts/subtitles/vi").unwrap().2, "five-facts, vi");
        assert_eq!(words(&Method::GET, "/api/videos/quiz/five-facts"), None);
    }
}
