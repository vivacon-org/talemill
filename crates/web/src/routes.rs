//! The addresses of the web app.
use crate::jobs::{Work, formats, made};
use crate::shelf::prune;
use crate::{Server, guard, pictures};
use anyhow::{Context, bail, ensure};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router, middleware};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;
use studio_api::*;
use studio_app::Episode;
use studio_app::kinds::credit;
use studio_app::posts::Film;
use studio_domain::channel::{Channel, Idea};
use studio_domain::lint::Level;
use studio_domain::plan::{Sheet, Thoughts};
use studio_domain::play;
use studio_domain::ports::Picture;
use studio_domain::script::{self, Script};
use studio_domain::stage;
use studio_domain::storyboard::Storyboard;
use studio_app::subtitles::known;
use studio_domain::style::Style;
use studio_domain::subtitle;
use studio_domain::variety::Variety;
use studio_domain::viewer::View;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

pub type Srv = Arc<Server>;
pub type Answer<T> = Result<T, Fail>;

/// An error the page shows to the user, in plain words.
pub struct Fail(StatusCode, String);

impl Fail {
    pub fn text(t: &str) -> Self {
        Self(StatusCode::BAD_REQUEST, t.into())
    }
}
impl<E: Into<anyhow::Error>> From<E> for Fail {
    fn from(e: E) -> Self {
        Self(StatusCode::BAD_REQUEST, format!("{:#}", e.into()))
    }
}
impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}

/// Runs work that waits for files, the voice or the writer.
pub async fn slow<T: Send + 'static>(s: &Srv, f: impl FnOnce(&Server) -> anyhow::Result<T> + Send + 'static) -> Answer<T> {
    let s = s.clone();
    Ok(tokio::task::spawn_blocking(move || f(&s)).await.map_err(|_| Fail::text("something in the studio broke; the terminal shows what"))??)
}

pub fn router(s: Srv) -> Router {
    let header = |k, v| SetResponseHeaderLayer::if_not_present(k, HeaderValue::from_static(v));
    let ui = s.studio.root.join("crates/ui/dist");
    Router::new()
        .route("/api/boot", get(boot))
        .route("/api/plugs", get(parts))
        .route("/api/plugs/{part}", put(choose_plug))
        .route("/api/plugs/{part}/{plug}/test", post(test_plug))
        .route("/api/settings/{plug}/fetch", post(fetch_plug))
        .route("/api/settings/{plug}/{field}", put(set_plug))
        .route("/api/jobs", get(jobs))
        .route("/api/jobs/{id}", delete(stop_job))
        .route("/api/orders", post(order))
        .route("/api/plan/facts", post(plan_facts))
        .route("/api/plan/think", post(plan_think))
        .route("/api/plan/chapters", post(plan_chapters))
        .route("/api/channels", put(save_channel))
        .route("/api/channels/{c}/videos", get(videos))
        .route("/api/channels/{c}/ideas", get(ideas).post(new_ideas))
        .route("/api/channels/{c}/variety", get(variety))
        .route("/api/videos/{c}/{v}", get(video).put(save_video).delete(remove_video))
        .route("/api/trash/{c}/{name}", post(bring_back))
        .route("/api/archive/{what}", get(items))
        .route("/api/archive/{what}/{id}", put(put_away).delete(delete_for_good))
        .route("/api/videos/{c}/{v}/make", post(make))
        .route("/api/videos/{c}/{v}/subtitles", get(languages))
        .route("/api/videos/{c}/{v}/subtitles/{lang}", post(translate).put(correct).delete(remove_language))
        .route("/api/videos/{c}/{v}/subtitles/{lang}/srt", get(srt))
        .route("/api/videos/{c}/{v}/subtitles/{lang}/make", post(make_words))
        .route("/api/videos/{c}/{v}/posts", get(posts).post(add_post))
        .route("/api/videos/{c}/{v}/posts/{id}", put(count).delete(remove_post))
        .route("/api/videos/{c}/{v}/copy", post(copy_video))
        .route("/api/videos/{c}/{v}/restage", post(restage))
        .route("/api/videos/{c}/{v}/text", get(text).put(save_text))
        .route("/api/videos/{c}/{v}/check", get(check))
        .route("/api/videos/{c}/{v}/viewer", get(watched).post(watch))
        .route("/api/videos/{c}/{v}/description", get(description))
        .route("/api/videos/{c}/{v}/poster", get(pictures::poster))
        .route("/api/videos/{c}/{v}/file/{name}", get(file))
        .route("/api/plans/{key}/frame", get(pictures::frame))
        .route("/api/plans/{key}/frames", get(pictures::frames))
        .route("/api/plans/{key}/spots", get(pictures::spots))
        .route("/api/plans/{key}/sound", get(sound))
        .route("/api/rewrite", post(rewrite))
        .route("/api/styles", put(save_style))
        .route("/api/styles/sample", post(pictures::style_sample))
        .route("/api/styles/{id}/picture", get(pictures::style_picture))
        .route("/api/portrait", get(pictures::portrait))
        .route("/api/place", get(pictures::place))
        .route("/api/kinds/{id}/picture", get(pictures::kind_picture))
        .route("/api/photos", get(photos).post(take_photo))
        .route("/api/photos/own", post(own_photo).layer(DefaultBodyLimit::max(30 << 20)))
        .route("/api/photos/{file}", get(pictures::photo))
        .route("/api/music/{id}", get(music))
        .route("/api/voice/{id}", get(voice))
        .route("/api/effect/{name}", get(effect))
        .nest_service("/fonts", ServeDir::new(s.studio.root.join("assets/fonts")))
        .route("/", get(index))
        .route("/index.html", get(index))
        .fallback_service(ServeDir::new(ui).fallback(get(index).with_state(s.clone())))
        .layer(middleware::from_fn_with_state(s.clone(), guard::guard))
        .layer(header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(header(header::REFERRER_POLICY, "same-origin"))
        .layer(header(header::X_FRAME_OPTIONS, "DENY"))
        .with_state(s)
}

/// The page. Its one inline script gets a fresh number that no other script knows.
async fn index(State(s): State<Srv>) -> Answer<Response> {
    let html = std::fs::read_to_string(s.studio.root.join("crates/ui/dist/index.html"))?;
    let mut n = [0u8; 16];
    getrandom::fill(&mut n).map_err(|e| anyhow::anyhow!("{e}"))?;
    let n: String = n.iter().map(|b| format!("{b:02x}")).collect();
    // small versions of the real pictures to choose from
    let site = s.studio.pictures.as_ref().map(|p| p.site().to_string()).unwrap_or_default();
    let csp = format!("default-src 'self'; script-src 'self' 'nonce-{n}' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data: {site}; media-src 'self' blob:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'");
    let mut r = Html(html.replace("{{__TRUNK NONCE__}}", &n).replace("{{__TRUNK_NONCE__}}", &n)).into_response();
    r.headers_mut().insert(header::CONTENT_SECURITY_POLICY, csp.parse()?);
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(r)
}

async fn boot(State(s): State<Srv>) -> Answer<Json<Boot>> {
    let boot = slow(&s, |s| {
        let st = &s.studio;
        let archive = st.archive();
        let (kinds, _) = st.artist.vocabulary();
        let special = |k: &str| matches!(k, "person" | "crowd") || studio_domain::catalog::ANIMALS.iter().any(|a| a.0 == k) || studio_domain::catalog::CARDS.iter().any(|c| c.0 == k) || studio_domain::catalog::EFFECTS.iter().any(|c| c.0 == k) || k == "tag";
        let (icons, things): (Vec<String>, Vec<String>) = kinds.into_iter().filter(|k| !special(k)).partition(|k| k.starts_with("icon:"));
        Ok(Boot {
            channels: st.channels().into_iter().filter(|c| !archive.has(What::Channels, &c.id)).collect(),
            archive,
            // what this computer cannot draw is not offered
            styles: st.styles().into_iter().filter(|s| st.artist.ready(s).is_ok()).collect(),
            kinds: st.kinds(),
            voices: st.voice.voices(),
            tunes: st.sounds.tunes(),
            sounds: st.sounds.effects(),
            cast: st.shared_cast(),
            things,
            icons,
            writer: st.writer.is_some() && st.facts.is_some(),
            pictures: st.pictures.is_some(),
        })
    });
    Ok(Json(boot.await?))
}

/// Every part of the studio, who does it, and who else could.
async fn parts(State(s): State<Srv>) -> Answer<Json<Vec<Part>>> {
    Ok(Json(slow(&s, |s| Ok(s.studio.plugs.parts())).await?))
}

async fn choose_plug(State(s): State<Srv>, Path(part): Path<String>, Json(c): Json<Choose>) -> Answer<Json<Vec<Part>>> {
    Ok(Json(slow(&s, move |s| s.studio.plugs.choose(&part, &c.value).map(|()| s.studio.plugs.parts())).await?))
}

async fn set_plug(State(s): State<Srv>, Path((plug, field)): Path<(String, String)>, Json(c): Json<Choose>) -> Answer<Json<Vec<Part>>> {
    Ok(Json(slow(&s, move |s| s.studio.plugs.set(&plug, &field, &c.value).map(|()| s.studio.plugs.parts())).await?))
}

async fn test_plug(State(s): State<Srv>, Path((part, plug)): Path<(String, String)>) -> Answer<Json<String>> {
    Ok(Json(slow(&s, move |s| s.studio.plugs.test(&part, &plug)).await?))
}

async fn fetch_plug(State(s): State<Srv>, Path(plug): Path<String>) -> Answer<Json<Vec<Part>>> {
    Ok(Json(slow(&s, move |s| s.studio.plugs.fetch(&plug).map(|()| s.studio.plugs.parts())).await?))
}

#[derive(Deserialize)]
struct Seen {
    #[serde(default)]
    seen: u64,
}

/// Answers when something changed since "seen", at the latest after 25 seconds.
async fn jobs(State(s): State<Srv>, Query(q): Query<Seen>) -> Json<(u64, Vec<Job>)> {
    let mut v = s.jobs.version.subscribe();
    let _ = tokio::time::timeout(Duration::from_secs(25), v.wait_for(|v| *v != q.seen)).await;
    let now = *v.borrow();
    Json((now, s.jobs.all()))
}

async fn stop_job(State(s): State<Srv>, Path(id): Path<u64>) {
    s.jobs.stop(id);
}

async fn order(State(s): State<Srv>, Json(mut o): Json<Order>) -> Answer<Json<Job>> {
    let job = slow(&s, move |s| {
        o.idea = o.idea.trim().to_string();
        ensure!(!o.idea.is_empty() || !o.text.trim().is_empty(), "write your idea first");
        ensure!(o.idea.len() < 2000 && o.text.len() < 60_000, "this is too long for one video");
        let channel = s.studio.channel(&o.channel)?;
        if o.kind.is_empty() {
            o.kind.clone_from(&channel.kind);
        }
        // better now than after the story is written
        s.studio.artist.ready(&s.studio.style(if o.style.is_empty() { &channel.style } else { &o.style }))?;
        let kind = s.studio.kind(&o.kind);
        (o.fun, o.computed) = (kind.fun(), kind.computed());
        if o.computed && o.text.trim().is_empty() {
            // it has one length; and what it cannot work out it says at once, not in the queue
            o.length.clear();
            s.studio.tell(&o.idea, &channel)?;
        }
        let name = if o.idea.is_empty() { o.text.trim().chars().take(60).collect::<String>() } else { o.idea.clone() };
        // two orders at the same moment must not get the same name
        let base = s.studio.free_slug(&o.channel, &name)?;
        o.slug = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|x| !s.jobs.busy(&o.channel, x) && s.studio.video_file(&o.channel, x).is_ok_and(|f| !f.exists())).context("name")?;
        Ok(s.jobs.add(Work::Order(o), &name))
    });
    Ok(Json(job.await?))
}

/// Planning: what is known about the idea.
async fn plan_facts(State(s): State<Srv>, Json(o): Json<Order>) -> Answer<Json<Sheet>> {
    let v = slow(&s, move |s| {
        ensure!((1..2000).contains(&o.idea.trim().len()), "write your idea first");
        let kind = if o.kind.is_empty() { s.studio.channel(&o.channel)?.kind } else { o.kind };
        s.studio.look_up(o.idea.trim(), &s.studio.kind(&kind))
    });
    Ok(Json(v.await?))
}

/// Planning: first sentences and an order.
async fn plan_think(State(s): State<Srv>, Json(o): Json<Order>) -> Answer<Json<Thoughts>> {
    let v = slow(&s, move |s| {
        ensure!((1..2000).contains(&o.idea.trim().len()), "write your idea first");
        let channel = s.studio.channel(&o.channel)?;
        let kind = s.studio.kind(if o.kind.is_empty() { &channel.kind } else { &o.kind });
        s.studio.think(o.idea.trim(), &channel, &kind, &o.wish)
    });
    Ok(Json(v.await?))
}

/// Planning a long video: chapters to choose from, with a reason for each.
async fn plan_chapters(State(s): State<Srv>, Json(o): Json<Order>) -> Answer<Json<Vec<(String, String)>>> {
    let v = slow(&s, move |s| {
        ensure!((1..2000).contains(&o.idea.trim().len()), "write your idea first");
        let channel = s.studio.channel(&o.channel)?;
        let kind = s.studio.kind(if o.kind.is_empty() { &channel.kind } else { &o.kind });
        let taken: Vec<String> = o.wish.points.iter().map(|p| studio_app::long::subject(p).0).collect();
        s.studio.propose_chapters(o.idea.trim(), &channel, &kind, &taken)
    });
    Ok(Json(v.await?))
}

async fn save_channel(State(s): State<Srv>, Json(c): Json<Channel>) -> Answer<Json<Channel>> {
    Ok(Json(slow(&s, move |s| s.studio.save_channel(c)).await?))
}

fn open(s: &Server, c: &str, v: &str) -> anyhow::Result<Episode> {
    let f = s.studio.video_file(c, v)?;
    ensure!(f.exists(), "this video does not exist, or not any more");
    // the page shows what is wrong, not where the folders of this computer are
    s.studio.open(&f).map_err(|e| anyhow::anyhow!("{}", format!("{e:#}").replace(&f.display().to_string(), &format!("{v}.vs"))))
}

fn card(s: &Server, c: &str, v: &str, posted: &BTreeSet<String>) -> anyhow::Result<Card> {
    let e = open(s, c, v)?;
    let key = s.studio.fingerprint(&e);
    let made = made(&e);
    let sc = &e.script;
    let ready: Vec<String> = ["tall", "wide"].iter().filter(|a| e.out.join(format!("{}-{a}.mp4", e.slug)).exists()).map(|a| a.to_string()).collect();
    let words = sc.narration().split_whitespace().count();
    Ok(Card {
        slug: v.into(),
        title: if sc.get("title").is_empty() { v.replace('-', " ") } else { sc.get("title").into() },
        series: sc.get("series").into(),
        kind: sc.get("kind").into(),
        style: e.style.id.clone(),
        stale: !ready.is_empty() && made.as_ref().is_none_or(|m| m.key != key),
        ready,
        score: made.map(|m| m.check.score),
        seconds: words as f32 / 2.8,
        stamp: u64::from_str_radix(&key[..12], 16).unwrap_or(0),
        published: posted.contains(v) || !sc.get("posted").is_empty(),
        broken: String::new(),
    })
}

async fn videos(State(s): State<Srv>, Path(c): Path<String>) -> Answer<Json<Vec<Card>>> {
    let list = slow(&s, move |s| {
        let broken = |v: &str, e: anyhow::Error| Card { slug: v.into(), title: v.replace('-', " "), broken: format!("{e:#}"), ..Default::default() };
        let posted = s.studio.posted(&c);
        Ok(s.studio.videos(&c)?.iter().map(|v| card(s, &c, v, &posted).unwrap_or_else(|e| broken(v, e))).collect())
    });
    Ok(Json(list.await?))
}

async fn variety(State(s): State<Srv>, Path(c): Path<String>) -> Answer<Json<Variety>> {
    Ok(Json(slow(&s, move |s| Ok(s.studio.variety(&s.studio.channel(&c)?))).await?))
}

fn ideas_file(s: &Server, c: &str) -> anyhow::Result<std::path::PathBuf> {
    s.studio.channel(c)?;
    Ok(s.studio.root.join("channels").join(c).join("ideas.json"))
}

async fn ideas(State(s): State<Srv>, Path(c): Path<String>) -> Answer<Json<Vec<Idea>>> {
    let v = slow(&s, move |s| Ok(std::fs::read(ideas_file(s, &c)?).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()));
    Ok(Json(v.await?))
}

#[derive(Deserialize)]
struct ForKind {
    #[serde(default)]
    kind: String,
}

async fn new_ideas(State(s): State<Srv>, Path(c): Path<String>, Query(q): Query<ForKind>) -> Answer<Json<Vec<Idea>>> {
    let v = slow(&s, move |s| {
        let f = ideas_file(s, &c)?;
        let (have, used) = s.studio.told(&c);
        let old: Vec<Idea> = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let all: Vec<String> = have.into_iter().chain(old.into_iter().map(|i| i.topic)).collect();
        let channel = s.studio.channel(&c)?;
        let kind = s.studio.kind(if q.kind.is_empty() { &channel.kind } else { &q.kind });
        let v = s.studio.ideas(&channel, &kind, &all, &used)?;
        std::fs::write(f, serde_json::to_vec_pretty(&v)?)?;
        Ok(v)
    });
    Ok(Json(v.await?))
}

async fn video(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Video>> {
    let v = slow(&s, move |s| {
        if s.jobs.busy(&c, &v) && !s.studio.video_file(&c, &v)?.exists() {
            return Ok(Video { card: Card { slug: v.clone(), title: v.replace('-', " "), ..Default::default() }, script: None, warnings: vec![] });
        }
        let e = open(s, &c, &v)?;
        let warnings = std::fs::read(e.out.join("warnings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Ok(Video { card: card(s, &c, &v, &s.studio.posted(&c))?, script: Some(s.studio.read_script(&c, &v)?), warnings })
    });
    Ok(Json(v.await?))
}

fn plan(s: &Server, c: &str, v: &str, script: Script) -> anyhow::Result<Plan> {
    // how many words and scenes every scene of the script brings
    let mut parts = vec![];
    for sc in &script.scenes {
        parts.push(if sc.include.is_empty() {
            (1, sc.lines.iter().map(|l| l.words.len()).sum())
        } else {
            let other = s.studio.read_script(c, sc.include.rsplit('/').next().unwrap_or("").trim())?;
            let real: Vec<_> = other.scenes.iter().filter(|x| x.include.is_empty()).collect();
            (real.len(), real.iter().flat_map(|x| &x.lines).map(|l| l.words.len()).sum())
        });
    }
    let e = s.studio.episode(v, s.studio.channel(c)?, script)?;
    ensure!(!e.script.scenes.is_empty(), "a video needs at least one scene");
    let mistakes = s.studio.lint(&e).into_iter().filter(|f| f.level == Level::Error).map(|f| f.message).collect();
    let (key, board) = s.shelf.plan(&s.studio, &e)?;
    let stale = made(&e).is_none_or(|m| m.key != key);
    Ok(Plan { key, board: (*board).clone(), mistakes, stale, parts })
}

/// Saves the script and works out every moment of it.
async fn save_video(State(s): State<Srv>, Path((c, v)): Path<(String, String)>, Json(script): Json<Script>) -> Answer<Json<Plan>> {
    let p = slow(&s, move |s| {
        ensure!(s.studio.video_file(&c, &v)?.exists(), "this video does not exist any more");
        // only what can be read back may be saved
        script::parse(&script::print(&script)).context("this change does not work")?;
        s.studio.save_script(&c, &v, &script)?;
        plan(s, &c, &v, script)
    });
    Ok(Json(p.await?))
}

/// Moves a video to the trash and tells its name there, for "Undo".
async fn remove_video(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<String>> {
    let name = slow(&s, move |s| {
        ensure!(!s.jobs.busy(&c, &v), "this video is being made; stop it first");
        s.studio.throw_away(&c, &v)
    });
    Ok(Json(name.await?))
}

async fn bring_back(State(s): State<Srv>, Path((c, name)): Path<(String, String)>) -> Answer<Json<String>> {
    Ok(Json(slow(&s, move |s| s.studio.bring_back(&c, &name)).await?))
}

/// Where the video was posted, with its newest numbers.
async fn posts(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Vec<Post>>> {
    Ok(Json(slow(&s, move |s| s.studio.posts(&c, &v)).await?))
}

async fn add_post(State(s): State<Srv>, Path((c, v)): Path<(String, String)>, Json(n): Json<NewPost>) -> Answer<Json<Vec<Post>>> {
    let all = slow(&s, move |s| {
        let e = open(s, &c, &v)?;
        let m = made(&e);
        let film = Film {
            seconds: s.shelf.plan(&s.studio, &e).ok().map(|p| p.1.duration),
            score: m.as_ref().map(|m| m.check.score),
            made_from: m.map(|m| m.key).unwrap_or_default(),
        };
        s.studio.add_post(&e, &n, film)?;
        s.studio.posts(&c, &v)
    });
    Ok(Json(all.await?))
}

async fn count(State(s): State<Srv>, Path((c, v, id)): Path<(String, String, u64)>, Json(n): Json<Numbers>) -> Answer<Json<Vec<Post>>> {
    Ok(Json(slow(&s, move |s| s.studio.count(id, &n).and_then(|()| s.studio.posts(&c, &v))).await?))
}

async fn remove_post(State(s): State<Srv>, Path((_, _, id)): Path<(String, String, u64)>) -> Answer<()> {
    slow(&s, move |s| s.studio.remove_post(id)).await
}

async fn copy_video(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<String>> {
    let slug = slow(&s, move |s| {
        let mut sc = s.studio.read_script(&c, &v)?;
        let title = format!("{} (copy)", sc.get("title"));
        sc.meta.insert("title".into(), title);
        sc.meta.remove("posted");
        let slug = s.studio.free_slug(&c, &format!("{v} copy"))?;
        s.studio.save_script(&c, &slug, &sc)?;
        for (l, f) in s.studio.track_files(&c, &v) {
            std::fs::copy(&f, f.with_file_name(format!("{slug}.{}.toml", l.code)))?;
        }
        Ok(slug)
    });
    Ok(Json(slug.await?))
}

/// The video in all its languages, line by line, with what the checks say.
fn all_languages(s: &Server, c: &str, v: &str) -> anyhow::Result<Vec<Subtitles>> {
    let st = &s.studio;
    let e = open(s, c, v)?;
    let (_, b) = s.shelf.plan(st, &e)?;
    let said = subtitle::spoken(&b);
    let when = |f: &std::path::Path| f.metadata().and_then(|m| m.modified()).ok();
    let mut out = vec![];
    for l in st.languages_of(&e) {
        let t = st.track(&e, l)?;
        let line = |what: &str, en: &str, p: Option<&subtitle::Pair>, start: f32, secs: f32| {
            let p = p.filter(|p| p.en == en).cloned().unwrap_or_default();
            SubLine { what: what.into(), en: en.into(), mistakes: subtitle::mistakes(en, &p.to, secs, l), to: p.to, own: p.own, start }
        };
        let head = [("title", &t.title), ("about", &t.about)].into_iter().filter(|(k, _)| !e.script.get(k).is_empty());
        let lines: Vec<SubLine> = head.map(|(k, p)| line(k, e.script.get(k), Some(p), 0.0, 0.0)).chain(said.iter().map(|x| line("", &x.text, t.of(&x.text), x.start, x.end - x.start))).collect();
        let film = when(&e.out.join(format!("{v}-tall-{}.mp4", l.code)));
        let changed = st.track_files(c, v).iter().filter(|f| f.0.code == l.code).filter_map(|f| when(&f.1)).chain(when(&st.video_file(c, v)?)).max();
        out.push(Subtitles { code: l.code.into(), open: lines.iter().filter(|x| x.to.is_empty()).count(), lines, video: film.is_some(), old: film < changed });
    }
    Ok(out)
}

async fn languages(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Vec<Subtitles>>> {
    Ok(Json(slow(&s, move |s| all_languages(s, &c, &v)).await?))
}

async fn translate(State(s): State<Srv>, Path((c, v, lang)): Path<(String, String, String)>) -> Answer<Json<Vec<Subtitles>>> {
    let r = slow(&s, move |s| {
        let e = open(s, &c, &v)?;
        let (_, b) = s.shelf.plan(&s.studio, &e)?;
        s.studio.translate(&e, &b, known(&lang)?, &|_| true)?;
        all_languages(s, &c, &v)
    });
    Ok(Json(r.await?))
}

async fn correct(State(s): State<Srv>, Path((c, v, lang)): Path<(String, String, String)>, Json(n): Json<NewLine>) -> Answer<Json<Vec<Subtitles>>> {
    let r = slow(&s, move |s| {
        s.studio.correct(&open(s, &c, &v)?, known(&lang)?, &n.en, &n.to)?;
        all_languages(s, &c, &v)
    });
    Ok(Json(r.await?))
}

async fn remove_language(State(s): State<Srv>, Path((c, v, lang)): Path<(String, String, String)>) -> Answer<()> {
    slow(&s, move |s| s.studio.remove_track(&open(s, &c, &v)?, known(&lang)?)).await
}

/// The subtitle file, as it is now; the video need not be made for it.
async fn srt(State(s): State<Srv>, Path((c, v, lang)): Path<(String, String, String)>) -> Answer<Response> {
    let name = format!("attachment; filename=\"{v}.{lang}.srt\"");
    let text = slow(&s, move |s| {
        let e = open(s, &c, &v)?;
        let (_, b) = s.shelf.plan(&s.studio, &e)?;
        s.studio.srt_in(&e, &b, known(&lang)?)
    });
    Ok(([(header::CONTENT_TYPE, "application/x-subrip; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, name)], text.await?).into_response())
}

async fn make_words(State(s): State<Srv>, Path((c, v, lang)): Path<(String, String, String)>) -> Answer<Json<Job>> {
    let j = slow(&s, move |s| {
        ensure!(!s.jobs.busy(&c, &v), "this video is being made already");
        let l = known(&lang)?;
        ensure!(l.drawable(), "the studio has no letters to draw {} into the picture; use the subtitle file", l.english);
        let title = format!("{} ({})", open(s, &c, &v)?.script.get("title"), l.name);
        Ok(s.jobs.add(Work::Words { channel: c, slug: v, language: lang }, &title))
    });
    Ok(Json(j.await?))
}

/// Chooses all pictures again, for the words as they are now.
async fn restage(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Script>> {
    let sc = slow(&s, move |s| {
        let old = s.studio.read_script(&c, &v)?;
        let (channel, kind) = (s.studio.channel(&c)?, s.studio.kind(old.get("kind")));
        let new = match kind.play.as_str() {
            "versus" | "talk" | "chat" => s.studio.stage_as(&kind, &play::again(&old, &s.studio.shared_cast()), &channel, &[], &[])?,
            "quiz" | "photos" => bail!("a {} keeps its pictures; change them one by one", if kind.play == "quiz" { "quiz" } else { "video with real pictures" }),
            _ => {
                let text = stage::again(&old, &s.studio.shared_cast());
                ensure!(text.contains('['), "there are no words yet");
                // the writer reads the names without the mark that keeps them
                let hints = s.studio.hints(&text.replace("] =", "] ").replace(", =", ", "), &|_| true);
                s.studio.stage(&text, &channel, &hints)?
            }
        };
        let new = stage::put_back(old, new).context("the pictures could not be chosen again")?;
        s.studio.save_script(&c, &v, &new)?;
        Ok(new)
    });
    Ok(Json(sc.await?))
}

async fn make(State(s): State<Srv>, Path((c, v)): Path<(String, String)>, Json(names): Json<Vec<String>>) -> Answer<Json<Job>> {
    let j = slow(&s, move |s| {
        ensure!(!s.jobs.busy(&c, &v), "this video is already being made");
        let e = open(s, &c, &v)?;
        s.studio.artist.ready(&s.studio.style(e.script.get("style")))?;
        let title = e.script.get("title").to_string();
        Ok(s.jobs.add(Work::Make { channel: c, slug: v, formats: formats(&names) }, &title))
    });
    Ok(Json(j.await?))
}

/// The script as text, for people who like to write it.
async fn text(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<String> {
    Ok(std::fs::read_to_string(s.studio.video_file(&c, &v)?)?)
}

async fn save_text(State(s): State<Srv>, Path((c, v)): Path<(String, String)>, body: String) -> Answer<Json<Script>> {
    let sc = slow(&s, move |s| {
        let sc = script::parse(&body)?;
        s.studio.save_script(&c, &v, &sc)?;
        Ok(sc)
    });
    Ok(Json(sc.await?))
}

/// The check of the finished video; before that, of the plan.
async fn check(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Check>> {
    let (e, key, b) = slow(&s, move |s| {
        let e = open(s, &c, &v)?;
        let (key, b) = s.shelf.plan(&s.studio, &e)?;
        Ok((e, key, b))
    })
    .await?;
    // the payment rules look at the other videos too, so they are read again each time
    let (e, earning) = slow(&s, {
        let seconds = b.duration;
        move |s| {
            let n = s.studio.earning(&e, seconds);
            Ok((e, n))
        }
    })
    .await?;
    let improved: Vec<String> = std::fs::read(e.out.join(crate::jobs::IMPROVED)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let heard = first_viewer(&s, &e, &b);
    if let Some(mut m) = made(&e).filter(|m| m.key == key) {
        m.check.findings.extend(heard);
        return Ok(Json(Check { earning, improved, ..m.check }));
    }
    let check = pictures::draw(&s, move |s| {
        let mut out = Check { earning, improved, ..Default::default() };
        let all = formats(&[e.script.get("formats").to_string()].into_iter().filter(|f| !f.is_empty()).collect::<Vec<_>>());
        for (i, a) in all.iter().enumerate() {
            let r = s.studio.check_plan(&e, &b, *a)?;
            out.score += r.score() / all.len() as f32;
            for (ok, text, at) in r.advice() {
                let f = Finding { ok, text, at, ..Default::default() };
                if !out.findings.contains(&f) && !(ok && i > 0) {
                    out.findings.push(f);
                }
            }
        }
        out.findings.extend(heard);
        Ok(out)
    });
    Ok(Json(check.await?))
}

/// What the points cannot say: does the story hold somebody who does not know it?
fn first_viewer(s: &Server, e: &Episode, b: &Storyboard) -> Vec<Finding> {
    let one = |ok, text: String, at| Finding { ok, text, at, ..Default::default() };
    let Some(v) = s.studio.watched(e) else {
        let ask = "Is it boring? Nobody has heard this story yet. The page Story has a button for it.";
        return if s.studio.writer.as_ref().is_some() { vec![one(false, ask.into(), None)] } else { vec![] };
    };
    let when = |i: usize| b.scenes.iter().flat_map(|x| &x.said).find(|x| x.text == v.felt[i].text).map(|x| x.start);
    let dull = v.dull();
    if dull.is_empty() {
        return vec![one(true, "Somebody who did not know the story was never bored for long.".into(), None)];
    }
    dull.iter().map(|(i, j)| one(false, format!("Somebody who did not know the story got bored here, for {} sentences: \"{}\"", j - i + 1, v.felt[*i].text), when(*i))).collect()
}

/// Somebody hears the story for the first time and says where they would leave.
async fn watch(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<View>> {
    Ok(Json(slow(&s, move |s| s.studio.watch(&open(s, &c, &v)?)).await?))
}

async fn watched(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Option<View>>> {
    Ok(Json(slow(&s, move |s| Ok(s.studio.watched(&open(s, &c, &v)?))).await?))
}

async fn description(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<String> {
    slow(&s, move |s| {
        let e = open(s, &c, &v)?;
        let (_, b) = s.shelf.plan(&s.studio, &e)?;
        Ok(s.studio.publisher().description(&e, &b))
    })
    .await
}

#[derive(Deserialize)]
struct Find {
    #[serde(default)]
    q: String,
}

/// Looks for real pictures; without words: the ones that are kept.
async fn photos(State(s): State<Srv>, Query(q): Query<Find>) -> Answer<Json<Vec<Kept>>> {
    let v = slow(&s, move |s| {
        let q = q.q.trim();
        if q.is_empty() {
            return Ok(s.studio.kept_pictures().into_iter().take(60).map(|(file, about)| Kept { file, credit: credit(&about), about }).collect());
        }
        ensure!(q.len() < 200, "use a few words");
        Ok(s.studio.find_pictures(q)?.into_iter().map(|about| Kept { file: String::new(), credit: credit(&about), about }).collect())
    });
    Ok(Json(v.await?))
}

async fn take_photo(State(s): State<Srv>, Json(p): Json<Picture>) -> Answer<Json<Kept>> {
    Ok(Json(slow(&s, move |s| Ok(Kept { file: s.studio.take_picture(&p)?, credit: credit(&p), about: p })).await?))
}

#[derive(Deserialize)]
struct Own {
    name: String,
    /// Who made it.
    #[serde(default)]
    author: String,
}

/// A picture of the user.
async fn own_photo(State(s): State<Srv>, Query(o): Query<Own>, body: Bytes) -> Answer<Json<Kept>> {
    let k = slow(&s, move |s| {
        let base = o.name.rsplit_once('.').map_or(o.name.as_str(), |x| x.0);
        let about = Picture { id: o.name.clone(), title: base.into(), author: o.author.trim().chars().take(80).collect(), ..Default::default() };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
        let file = s.studio.keep_picture(&format!("own-{}-{:x}", studio_app::channels::slug(base, 5), now), &body, &about)?;
        Ok(Kept { file, credit: credit(&about), about })
    });
    Ok(Json(k.await?))
}

#[derive(Deserialize)]
struct Save {
    /// Save it instead of showing it.
    #[serde(default)]
    save: bool,
}

async fn file(State(s): State<Srv>, Path((c, v, name)): Path<(String, String, String)>, Query(q): Query<Save>, req: Request) -> Answer<Response> {
    let e = open(&s, &c, &v)?;
    let ok = [format!("{v}-tall.mp4"), format!("{v}-wide.mp4"), "thumbnail-tall.jpg".into(), "thumbnail-wide.jpg".into(), "captions.srt".into(), "upload.txt".into()];
    let words = subtitle::LANGUAGES.iter().any(|l| name == format!("{v}-tall-{}.mp4", l.code));
    if !ok.contains(&name) && !words {
        return Err(Fail::text("there is no such file"));
    }
    let mut r = send(e.out.join(&name), req).await?;
    if q.save {
        let nice = if name.starts_with(&v) { name } else { format!("{v}-{name}") };
        r.headers_mut().insert(header::CONTENT_DISPOSITION, format!("attachment; filename=\"{nice}\"").parse()?);
    }
    Ok(r)
}

/// A file, or the part of it the player asks for.
async fn send(f: std::path::PathBuf, req: Request) -> Answer<Response> {
    let Ok(r) = ServeFile::new(f).oneshot(req).await;
    Ok(r.into_response())
}

async fn sound(State(s): State<Srv>, Path(key): Path<String>, req: Request) -> Answer<Response> {
    let f = slow(&s, move |s| s.shelf.sound(&s.studio, &key)).await?;
    send(f, req).await
}

async fn music(State(s): State<Srv>, Path(id): Path<String>, req: Request) -> Answer<Response> {
    send(s.studio.sounds.tune_file(&id).ok_or(Fail::text("there is no such music"))?, req).await
}

/// A few words in a voice, to hear it.
async fn voice(State(s): State<Srv>, Path(id): Path<String>, req: Request) -> Answer<Response> {
    let f = slow(&s, move |s| {
        let v = s.studio.voice.voices().into_iter().find(|v| v.id == id).context("there is no such voice")?;
        let mut sc = script::parse("title: t\n---\n== paper\nThe plan was simple. The plan was also terrible.\n")?;
        sc.meta.insert("voice".into(), v.id);
        sc.meta.insert("speed".into(), "1.1".into());
        let line = s.studio.speak(&sc)?.remove(0);
        Ok(s.studio.voice_dir().join(line.file))
    });
    send(f.await?, req).await
}

async fn effect(State(s): State<Srv>, Path(name): Path<String>) -> Answer<Response> {
    let wav = slow(&s, move |s| s.studio.sounds.effect(&name)).await?;
    Ok(([(header::CONTENT_TYPE, "audio/wav"), (header::CACHE_CONTROL, "private, max-age=86400")], wav).into_response())
}

async fn rewrite(State(s): State<Srv>, Json(r): Json<Rewrite>) -> Answer<Json<Vec<String>>> {
    Ok(Json(slow(&s, move |s| s.studio.rewrite(&r.sentence, &r.how, &r.around)).await?))
}

async fn save_style(State(s): State<Srv>, Json(style): Json<Style>) -> Answer<Json<Style>> {
    Ok(Json(slow(&s, move |s| s.studio.save_style(style)).await?))
}

/// All channels or all styles, for the settings.
async fn items(State(s): State<Srv>, Path(what): Path<What>) -> Answer<Json<Vec<Item>>> {
    Ok(Json(slow(&s, move |s| Ok(s.studio.items(what))).await?))
}

/// The day it goes into the archive; "" takes it out.
async fn put_away(State(s): State<Srv>, Path((what, id)): Path<(What, String)>, Json(day): Json<String>) -> Answer<Json<Vec<Item>>> {
    Ok(Json(slow(&s, move |s| s.studio.put_away(what, &id, &day).map(|()| s.studio.items(what))).await?))
}

async fn delete_for_good(State(s): State<Srv>, Path((what, id)): Path<(What, String)>) -> Answer<Json<Vec<Item>>> {
    let left = slow(&s, move |s| {
        if what == What::Channels {
            ensure!(!s.jobs.works_for(&id), "a video of this channel is still being made; stop it first");
        }
        s.studio.delete_for_good(what, &id)?;
        match what {
            What::Channels => s.jobs.forget(&id),
            What::Styles => prune(&s.studio.root.join(".cache/posters"), "jpg", 200),
        }
        Ok(s.studio.items(what))
    });
    Ok(Json(left.await?))
}
