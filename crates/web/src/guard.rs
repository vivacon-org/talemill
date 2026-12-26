//! Who may talk to the studio.
use crate::Server;
use axum::body::Body;
use axum::extract::State;
use axum::http::{Method, Request, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use base64::Engine;
use std::sync::Arc;
use std::time::Duration;

/// - Without a password only this computer may ask, under its own name: a web
///   page somewhere else cannot reach the studio by pointing its name here.
/// - Changes need the header 'x-studio', which other web sites cannot send.
/// - With a password the browser asks for it (any user name).
pub async fn guard(State(s): State<Arc<Server>>, req: Request<Body>, next: Next) -> Response {
    let h = req.headers();
    let text = |k: header::HeaderName| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let host = text(header::HOST);
    let name = host.rsplit_once(':').filter(|(n, p)| !n.ends_with(':') && p.chars().all(|c| c.is_ascii_digit())).map_or(host.as_str(), |x| x.0);
    match &s.options.password {
        None if !matches!(name, "localhost" | "127.0.0.1" | "[::1]") => return no(StatusCode::FORBIDDEN, "open the studio as http://localhost"),
        Some(p) => {
            let given = text(header::AUTHORIZATION);
            let given = given.strip_prefix("Basic ").and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()).unwrap_or_default();
            let given = given.splitn(2, |c| *c == b':').nth(1).unwrap_or(b"");
            if !same(given, p.as_bytes()) {
                if !given.is_empty() {
                    tokio::time::sleep(Duration::from_millis(1500)).await;
                }
                return (StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, "Basic realm=\"Video Studio\"")], "password, please").into_response();
            }
        }
        None => {}
    }
    let foreign = h.get("sec-fetch-site").is_some_and(|v| v == "cross-site") && req.uri().path().starts_with("/api");
    let origin = text(header::ORIGIN);
    let other_origin = !origin.is_empty() && origin.split_once("://").is_none_or(|o| o.1 != host);
    let change = !matches!(*req.method(), Method::GET | Method::HEAD);
    if foreign || other_origin || (change && !h.contains_key("x-studio")) {
        return no(StatusCode::FORBIDDEN, "this page may not use the studio");
    }
    next.run(req).await
}

fn no(code: StatusCode, why: &'static str) -> Response {
    (code, why).into_response()
}

/// Takes the same time wherever the difference is.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}
