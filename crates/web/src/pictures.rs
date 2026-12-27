//! Pictures on request: one frame, many frames for playing, and small ones to
//! choose from. All drawing runs on the drawing threads, which keep their
//! caches warm.
use crate::Server;
use crate::routes::{Answer, Fail, Srv, slow};
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use rayon::prelude::*;
use serde::Deserialize;
use std::sync::Arc;
use studio_api::Spot;
use studio_domain::catalog;
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_domain::style::Style;

/// Runs drawing work on the drawing threads.
pub async fn draw<T: Send + 'static>(s: &Srv, f: impl FnOnce(&Server) -> anyhow::Result<T> + Send + 'static) -> Result<T, Fail> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let s = s.clone();
    rayon::spawn(move || drop(tx.send(f(&s))));
    Ok(rx.await.map_err(|_| Fail::text("the picture could not be drawn"))??)
}

#[derive(Deserialize, Clone)]
#[serde(default)]
pub struct Shot {
    t: f32,
    /// "tall" or "wide".
    a: String,
    /// Width in pixels.
    w: i32,
    /// Another style than the one of the video.
    style: String,
    from: usize,
    n: usize,
    fps: f32,
}

impl Default for Shot {
    fn default() -> Self {
        Self { t: 0.0, a: "tall".into(), w: 360, style: String::new(), from: 0, n: 1, fps: 24.0 }
    }
}

impl Shot {
    fn aspect(&self) -> Aspect {
        if self.a == "wide" { Aspect::Wide } else { Aspect::Tall }
    }
    fn scale(&self) -> f32 {
        let full = self.aspect().size().0;
        self.w.clamp(60, full) as f32 / full as f32
    }
}

fn styled(s: &Server, b: Arc<Storyboard>, style: &str) -> Arc<Storyboard> {
    if style.is_empty() { b } else { Arc::new(Storyboard { style: s.studio.style(style), ..(*b).clone() }) }
}

const KEEP: &str = "private, max-age=86400";

fn jpeg(b: Vec<u8>) -> impl IntoResponse {
    fresh(b, true)
}

/// A picture that may be kept, or one that will look different soon.
fn fresh(b: Vec<u8>, keep: bool) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, if keep { KEEP } else { "no-store" })], b)
}

/// Nothing has to be painted for it any more. What stands in for a painted picture must not be kept.
fn whole(s: &Server, b: &Storyboard, a: Aspect) -> bool {
    s.studio.unpainted(b, &[a]).is_ok_and(|v| v.is_empty())
}

pub async fn frame(State(s): Srv_, Path(key): Path<String>, Query(q): Query<Shot>) -> Answer<impl IntoResponse> {
    let b = s.shelf.get(&key)?;
    let out = draw(&s, move |s| {
        let b = styled(s, b, &q.style);
        let t = q.t.clamp(0.0, (b.duration - 0.02).max(0.0));
        // asked before it is drawn: a picture that comes in between is asked for again
        let keep = whole(s, &b, q.aspect());
        Ok((s.studio.artist.jpeg(&s.studio.artist.frame(&b, q.aspect(), t, q.scale())?, 86)?, keep))
    });
    let (jpg, keep) = out.await?;
    Ok(fresh(jpg, keep))
}

/// Many frames in one answer: each as 4 bytes of length (big end first) and a JPEG.
pub async fn frames(State(s): Srv_, Path(key): Path<String>, Query(q): Query<Shot>) -> Answer<impl IntoResponse> {
    let b = s.shelf.get(&key)?;
    let out = draw(&s, move |s| {
        let fps = q.fps.clamp(1.0, 60.0);
        let last = (b.duration * fps) as usize;
        let range = q.from.min(last)..(q.from + q.n.min(120)).min(last);
        let all: anyhow::Result<Vec<Vec<u8>>> = range.into_par_iter().map(|i| s.studio.artist.jpeg(&s.studio.artist.frame(&b, q.aspect(), i as f32 / fps, q.scale())?, 78)).collect();
        let mut out = vec![];
        for j in all? {
            out.extend((j.len() as u32).to_be_bytes());
            out.extend(j);
        }
        Ok(out)
    });
    Ok(([(header::CONTENT_TYPE, "application/octet-stream"), (header::CACHE_CONTROL, "no-store")], out.await?))
}

/// What is where in the picture, the front one last.
pub async fn spots(State(s): Srv_, Path(key): Path<String>, Query(q): Query<Shot>) -> Answer<axum::Json<Vec<Spot>>> {
    let b = s.shelf.get(&key)?;
    let boxes = draw(&s, move |s| s.studio.artist.boxes(&b, q.aspect(), q.t.clamp(0.0, (b.duration - 0.02).max(0.0)))).await?;
    let spot = |(name, r): (String, [f32; 4])| Some(Spot { id: name.split_once('/')?.1.to_string(), x0: r[0], y0: r[1], x1: r[2], y1: r[3] });
    Ok(axum::Json(boxes.into_iter().filter_map(spot).collect()))
}

#[derive(Deserialize)]
pub struct Portrait {
    kind: String,
    #[serde(default)]
    style: String,
    #[serde(default)]
    size: u32,
    /// More arguments, as in a script: "face=smug hat=cap".
    #[serde(default)]
    with: String,
    /// The words on a card.
    #[serde(default)]
    text: String,
}

/// One character or thing alone.
pub async fn portrait(State(s): Srv_, Query(q): Query<Portrait>) -> Answer<impl IntoResponse> {
    let png = draw(&s, move |s| {
        let mut args = catalog::place(&format!("x {}", q.with)).1;
        if !q.text.is_empty() {
            args.insert("text".into(), q.text.chars().take(60).collect());
        }
        let mut kind = q.kind.clone();
        if let Some((base, a)) = s.studio.shared_cast().remove(&kind) {
            kind = base;
            for (k, v) in a {
                args.entry(k).or_insert(v);
            }
        }
        s.studio.artist.portrait(&kind, &args, &s.studio.style(&q.style), q.size.clamp(32, 512))
    });
    Ok(([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, KEEP)], png.await?))
}

#[derive(Deserialize)]
pub struct Place {
    /// As in a script: "city era=victorian night=1".
    bg: String,
    #[serde(default)]
    style: String,
}

pub async fn place(State(s): Srv_, Query(q): Query<Place>) -> Answer<impl IntoResponse> {
    let jpg = draw(&s, move |s| {
        let (bg, args) = catalog::place(&q.bg);
        let b = s.studio.empty_place(&bg, args, &s.studio.style(&q.style));
        s.studio.artist.jpeg(&s.studio.artist.frame(&b, Aspect::Wide, 3.0, 0.14)?, 84)
    });
    Ok(jpeg(jpg.await?))
}

/// What a style looks like; the style may be one that is not saved yet.
pub async fn style_sample(State(s): Srv_, axum::Json(style): axum::Json<Style>) -> Answer<impl IntoResponse> {
    let jpg = draw(&s, move |s| s.studio.artist.jpeg(&s.studio.artist.frame(&s.studio.sample(&style)?, Aspect::Wide, 1.3, 0.3)?, 88));
    Ok(jpeg(jpg.await?))
}

pub async fn style_picture(State(s): Srv_, Path(id): Path<String>) -> Answer<impl IntoResponse> {
    let jpg = draw(&s, move |s| {
        let b = s.studio.sample(&s.studio.style(&id))?;
        let keep = whole(s, &b, Aspect::Wide);
        Ok((s.studio.artist.jpeg(&s.studio.artist.frame(&b, Aspect::Wide, 1.3, 0.3)?, 88)?, keep))
    });
    let (jpg, keep) = jpg.await?;
    Ok(fresh(jpg, keep))
}

/// What a kind of video looks like, in any style.
pub async fn kind_picture(State(s): Srv_, Path(id): Path<String>, Query(q): Query<Shot>) -> Answer<impl IntoResponse> {
    let jpg = draw(&s, move |s| {
        let (b, at) = s.studio.kind_sample(&s.studio.kind(&id), &s.studio.style(&q.style))?;
        s.studio.artist.jpeg(&s.studio.artist.frame(&b, q.aspect(), at, q.scale())?, 86)
    });
    Ok(jpeg(jpg.await?))
}

/// A kept picture, small: as a scene shows it, or with "a=whole" only itself, in its own form.
pub async fn photo(State(s): Srv_, Path(file): Path<String>, Query(q): Query<Shot>) -> Answer<impl IntoResponse> {
    let jpg = draw(&s, move |s| {
        if q.a == "whole" {
            anyhow::ensure!(s.studio.picture_note(&file).is_some(), "there is no such picture");
            let bytes = s.studio.files.read(&studio_domain::files::picture(&file))?.ok_or_else(|| anyhow::anyhow!("the picture is not there any more"))?;
            return s.studio.images.smaller(&bytes, q.w.clamp(60, 960) as u32);
        }
        let args = catalog::place(&format!("photo file={file} move=still")).1;
        let b = s.studio.empty_place("photo", args, &Style::default());
        s.studio.artist.jpeg(&s.studio.artist.frame(&b, Aspect::Wide, 1.0, (q.w.clamp(60, 960)) as f32 / 1920.0)?, 84)
    });
    Ok(jpeg(jpg.await?))
}

/// The thumbnail of a video, small, for the list. Kept on disk.
pub async fn poster(State(s): Srv_, Path((channel, slug)): Path<(String, String)>, Query(q): Query<Shot>) -> Answer<impl IntoResponse> {
    let (key, b) = slow(&s, move |s| s.shelf.plan(&s.studio, &s.studio.open_video(&channel, &slug)?)).await?;
    let dir = s.studio.root.join(".cache/posters");
    let file = dir.join(format!("{key}-{}-{}.jpg", if q.a == "wide" { "wide" } else { "tall" }, q.w.clamp(60, 1920)));
    if let Ok(j) = std::fs::read(&file) {
        return Ok(fresh(j, true));
    }
    let (jpg, keep) = draw(&s, move |s| {
        let keep = whole(s, &b, q.aspect());
        Ok((s.studio.artist.jpeg(&s.studio.artist.thumbnail(&b, q.aspect(), q.scale())?, 86)?, keep))
    })
    .await?;
    if !keep {
        return Ok(fresh(jpg, false));
    }
    std::fs::create_dir_all(&dir)?;
    std::fs::write(&file, &jpg)?;
    crate::shelf::prune(&dir, "jpg", 400);
    Ok(fresh(jpg, true))
}

type Srv_ = State<Srv>;
