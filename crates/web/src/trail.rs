//! What the page asked the studio to do, in the log: every change, and everything that went wrong.
use crate::Server;
use axum::extract::{Request, State};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use std::sync::Arc;
use std::time::Instant;

/// Why a question was not answered, beside the answer that the page gets.
#[derive(Clone)]
pub struct Why(pub String);

/// Only the address goes into the log, never what was sent: that can be a key.
pub async fn trail(State(s): State<Arc<Server>>, req: Request, next: Next) -> Response {
    let (method, path) = (req.method().clone(), req.uri().path().to_string());
    // an open page asks for the jobs all the time, also when nobody looks at it
    let _asking = (path != "/api/jobs").then(|| s.quiet.ask());
    let from = Instant::now();
    let r = next.run(req).await;
    let line = format!("{method} {path}: {} after {:.2} s", r.status().as_u16(), from.elapsed().as_secs_f32());
    if r.status().is_client_error() || r.status().is_server_error() {
        log::warn!("{line}: {}", r.extensions().get::<Why>().map_or("", |w| w.0.as_str()));
    } else if matches!(method, Method::GET | Method::HEAD) {
        log::debug!("{line}");
    } else {
        log::info!("{line}");
    }
    r
}
