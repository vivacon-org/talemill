//! The addresses of the web app.
use crate::history::{self, Tell, tell};
use crate::jobs::{IMPROVED, WARNINGS, Work, imagine, made, measured, retell, shots, tease, with_the_film};
use crate::shelf::prune;
use crate::trail::{Why, trail};
use crate::{Server, guard, pictures};
use anyhow::{Context, bail, ensure};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{delete, get, post, put};
use axum::{Extension, Json, Router, middleware};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;
use studio_api::*;
use studio_app::Episode;
use studio_app::kinds::credit;
use studio_app::posts::Film;
use studio_domain::acting;
use studio_domain::album::{speaks, tongue};
use studio_domain::channel::Channel;
use studio_domain::files::{self, Source};
use studio_domain::hook::Pitch;
use studio_domain::lesson::Lesson;
use studio_domain::length::format;
use studio_domain::library::OTHERS;
use studio_domain::lint::Level;
use studio_domain::plan::{Sheet, Thoughts};
use studio_domain::play;
use studio_domain::ports::Picture;
use studio_domain::script::{self, Script};
use studio_domain::shots::is_painted;
use studio_domain::stage;
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_app::subtitles::known;
use studio_app::topics::in_spirit;
use studio_domain::style::Style;
use studio_domain::subtitle;
use studio_domain::truth::Truth;
use studio_domain::variety::Variety;
use studio_domain::viewer::View;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

pub type Srv = Arc<Server>;
pub type Answer<T> = Result<T, Fail>;
/// The answer to a change, with what the history shall say.
type Told<T> = Answer<(Extension<Tell>, Json<T>)>;

/// An error the page shows to the user, in plain words.
pub struct Fail(StatusCode, String);

impl Fail {
    pub fn text(t: &str) -> Self {
        Self(StatusCode::BAD_REQUEST, t.into())
    }
}
impl<E: Into<anyhow::Error>> From<E> for Fail {
    fn from(e: E) -> Self {
        let text = format!("{:#}", e.into());
        Self(if text == OTHERS { StatusCode::CONFLICT } else { StatusCode::BAD_REQUEST }, text)
    }
}
impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        let mut r = (self.0, self.1.clone()).into_response();
        r.extensions_mut().insert(Why(self.1));
        r
    }
}

/// Runs work that waits for files, the voice or the writer.
pub async fn slow<T: Send + 'static>(s: &Srv, f: impl FnOnce(&Server) -> anyhow::Result<T> + Send + 'static) -> Answer<T> {
    let s = s.clone();
    Ok(tokio::task::spawn_blocking(move || f(&s)).await.map_err(|_| Fail::text(crate::BROKE))??)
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
        .route("/api/jobs/{id}/again", post(job_again))
        .route("/api/orders", post(order))
        .route("/api/plan/facts", post(plan_facts))
        .route("/api/plan/think", post(plan_think))
        .route("/api/plan/chapters", post(plan_chapters))
        .route("/api/channels", put(save_channel))
        .route("/api/channels/{c}/videos", get(videos))
        .route("/api/channels/{c}/topics", get(topics).post(find_topics).put(add_topic))
        .route("/api/channels/{c}/learn", post(learn))
        .route("/api/topics/{id}", delete(drop_topic).post(want_topic))
        .route("/api/topics/{id}/again", post(tell_again))
        .route("/api/history", get(deeds))
        .route("/api/past", get(past))
        .route("/api/channels/{c}/variety", get(variety))
        .route("/api/videos/{c}/{v}", get(video).put(save_video).delete(remove_video))
        .route("/api/trash/{c}/{name}", post(bring_back))
        .route("/api/archive/{what}", get(items))
        .route("/api/archive/{what}/{id}", put(put_away).delete(delete_for_good))
        .route("/api/videos/{c}/{v}/plan", get(plan_video))
        .route("/api/videos/{c}/{v}/make", post(make))
        .route("/api/videos/{c}/{v}/teaser", get(teasers).post(add_teaser))
        .route("/api/videos/{c}/{v}/titles", post(titles))
        .route("/api/videos/{c}/{v}/subtitles", get(languages))
        .route("/api/videos/{c}/{v}/subtitles/{lang}", post(translate).put(correct).delete(remove_language))
        .route("/api/videos/{c}/{v}/subtitles/{lang}/srt", get(srt))
        .route("/api/videos/{c}/{v}/subtitles/{lang}/make", post(make_words))
        .route("/api/videos/{c}/{v}/posts", get(posts).post(add_post))
        .route("/api/videos/{c}/{v}/posts/{id}", put(count).delete(remove_post))
        .route("/api/videos/{c}/{v}/copy", post(copy_video))
        .route("/api/videos/{c}/{v}/retell", post(retell_video))
        .route("/api/videos/{c}/{v}/restage", post(restage))
        .route("/api/videos/{c}/{v}/paint", post(paint))
        .route("/api/videos/{c}/{v}/imagine", post(describe))
        .route("/api/videos/{c}/{v}/act", post(act))
        .route("/api/videos/{c}/{v}/text", get(text).put(save_text))
        .route("/api/videos/{c}/{v}/check", get(check))
        .route("/api/videos/{c}/{v}/viewer", get(watched).post(watch))
        .route("/api/videos/{c}/{v}/description", get(description))
        .route("/api/videos/{c}/{v}/poster", get(pictures::poster))
        .route("/api/videos/{c}/{v}/file/{name}", get(file))
        .route("/api/plans/{key}/frame", get(pictures::frame))
        .route("/api/plans/{key}/frames", get(pictures::frames))
        .route("/api/plans/{key}/spots", get(pictures::spots))
        .route("/api/plans/{key}/painted", get(painted))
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
        .fallback_service(ServeDir::new(ui).precompressed_gzip().fallback(get(index).with_state(s.clone())))
        .layer(middleware::from_fn(lasting))
        .layer(middleware::from_fn_with_state(s.clone(), history::remember))
        .layer(middleware::from_fn_with_state(s.clone(), guard::guard))
        .layer(middleware::from_fn_with_state(s.clone(), trail))
        .layer(header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(header(header::REFERRER_POLICY, "same-origin"))
        .layer(header(header::X_FRAME_OPTIONS, "DENY"))
        .with_state(s)
}

/// "/studio-ui-43e5f016863fbbfb_bg.wasm": trunk puts a number into the name that comes from what is in
/// the file, so a file with this name never changes.
fn is_numbered(path: &str) -> bool {
    let name = path.trim_start_matches('/');
    let number = name.split(['-', '_', '.']).any(|p| p.len() == 16 && p.bytes().all(|b| b.is_ascii_hexdigit()));
    number && !name.contains('/')
}

/// The browser keeps such a file for good and never asks for it again. A new version has a new name,
/// and the page that names it is always asked for.
async fn lasting(req: Request, next: Next) -> Response {
    let numbered = is_numbered(req.uri().path());
    let mut r = next.run(req).await;
    // a name that is gone gets the page, which has its own rule
    if numbered && r.status().is_success() && !r.headers().contains_key(header::CACHE_CONTROL) {
        r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable"));
        r.headers_mut().insert(header::VARY, HeaderValue::from_static("accept-encoding"));
    }
    r
}

/// The page. Its one inline script gets a fresh number that no other script knows.
async fn index(State(s): State<Srv>) -> Answer<Response> {
    let html = std::fs::read_to_string(s.studio.root.join("crates/ui/dist/index.html"))?;
    let mut n = [0u8; 16];
    getrandom::fill(&mut n).map_err(|e| anyhow::anyhow!("{e}"))?;
    let n: String = n.iter().map(|b| format!("{b:02x}")).collect();
    // small versions of the real pictures to choose from
    let site = s.studio.pictures.as_ref().map(|p| p.site().to_string()).unwrap_or_default();
    // films and thumbnails, when they are not on this computer
    let far = s.studio.files.site();
    let csp = format!("default-src 'self'; script-src 'self' 'nonce-{n}' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data: {site} {far}; media-src 'self' blob: {far}; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'");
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
        let all = st.channels();
        let special = |k: &str| matches!(k, "person" | "crowd") || studio_domain::catalog::ANIMALS.iter().any(|a| a.0 == k) || studio_domain::catalog::CARDS.iter().any(|c| c.0 == k) || studio_domain::catalog::EFFECTS.iter().any(|c| c.0 == k) || k == "tag";
        let (icons, things): (Vec<String>, Vec<String>) = kinds.into_iter().filter(|k| !special(k)).partition(|k| k.starts_with("icon:"));
        Ok(Boot {
            free: st.kinds().into_iter().map(|k| k.id).filter(|k| !all.iter().any(|c| c.kind == *k)).collect(),
            channels: all.into_iter().filter(|c| !archive.has(What::Channels, &c.id)).collect(),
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

async fn stop_job(State(s): State<Srv>, Path(id): Path<u64>) -> Extension<Tell> {
    let job = s.jobs.all().into_iter().find(|j| j.id == id);
    s.jobs.stop(id);
    job.map_or(Extension(Tell { nothing: true, ..Default::default() }), |j| tell(&j.channel, &j.title))
}

/// A job that failed, once more.
async fn job_again(State(s): State<Srv>, Path(id): Path<u64>) -> Told<Job> {
    let job = s.jobs.again(id)?;
    Ok((tell(&job.channel, &job.title), Json(job)))
}

async fn order(State(s): State<Srv>, Json(mut o): Json<Order>) -> Told<Job> {
    let job = slow(&s, move |s| {
        o.idea = o.idea.trim().to_string();
        o.ready.clear();
        let pictures = !o.pictures.is_empty();
        if pictures {
            // one of the ways of telling, begun in another way: with pictures instead of an idea
            (o.kind, o.length, o.text) = ("photos".into(), "quick".into(), String::new());
            o.credit = o.credit.trim().chars().take(80).collect();
            // the look of the channel is for drawings of the studio
            if o.style.is_empty() {
                o.style = studio_app::album::AS_THEY_ARE.into();
            }
            s.studio.ready_for_pictures(&shots(&o))?;
        } else {
            s.studio.ready_to_tell(&o.language)?;
        }
        ensure!(["", "on", "off"].contains(&o.captions.as_str()), "captions are on or off");
        ensure!(pictures || !o.idea.is_empty() || !o.text.trim().is_empty(), "write your idea first");
        ensure!(o.idea.len() < 2000 && o.spirit.len() < 2000 && o.text.len() < 60_000, "this is too long for one video");
        let channel = s.studio.channel_as(&o.channel, &o.kind)?;
        // better now than after the story is written
        s.studio.ready_for(&s.studio.style(if o.style.is_empty() { &channel.style } else { &o.style }))?;
        let kind = s.studio.kind(&channel.kind).with(o.truth);
        (o.fun, o.computed) = (kind.fun(), kind.computed());
        // a quiz or a countdown has no story that could be told for ten minutes
        o.several |= kind.many();
        // the parts of one story are no Shorts: alone nobody understands them
        o.shorts &= o.several;
        if o.computed && o.text.trim().is_empty() {
            // it has one length; and what it cannot work out it says at once, not in the queue
            o.length.clear();
            s.studio.tell(&s.studio.in_english(&o.idea), &channel)?;
        }
        let own = if pictures { o.pictures.iter().map(|p| p.text.trim()).find(|t| !t.is_empty()).unwrap_or("My pictures") } else { o.text.trim() };
        let name = if o.idea.is_empty() { own.chars().take(60).collect::<String>() } else { o.idea.clone() };
        // two orders at the same moment must not get the same name
        let base = s.studio.free_slug(&o.channel, &name)?;
        o.slug = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|x| !s.jobs.busy(&o.channel, x) && s.studio.has_video(&o.channel, x).is_ok_and(|there| !there)).context("name")?;
        Ok(s.jobs.add(Work::Order(o), &name))
    });
    let job = job.await?;
    Ok((tell(&job.channel, &job.title), Json(job)))
}

/// Planning: what is known about the idea.
async fn plan_facts(State(s): State<Srv>, Json(o): Json<Order>) -> Answer<Json<Sheet>> {
    let v = slow(&s, move |s| {
        ensure!((1..2000).contains(&o.idea.trim().len()), "write your idea first");
        s.studio.look_up(&s.studio.in_english(o.idea.trim()), &s.studio.kind(&s.studio.channel_as(&o.channel, &o.kind)?.kind).with(o.truth))
    });
    Ok(Json(v.await?))
}

/// Planning: first sentences and an order.
async fn plan_think(State(s): State<Srv>, Json(o): Json<Order>) -> Answer<Json<Thoughts>> {
    let v = slow(&s, move |s| {
        ensure!((1..2000).contains(&o.idea.trim().len()), "write your idea first");
        let channel = in_spirit(s.studio.channel_as(&o.channel, &o.kind)?, &o.spirit);
        let kind = s.studio.kind(&channel.kind).with(o.truth);
        s.studio.think(&s.studio.in_english(o.idea.trim()), &channel, &kind, &o.wish)
    });
    Ok(Json(v.await?))
}

/// Planning a long video: chapters to choose from, with a reason for each.
async fn plan_chapters(State(s): State<Srv>, Json(o): Json<Order>) -> Answer<Json<Vec<(String, String)>>> {
    let v = slow(&s, move |s| {
        ensure!((1..2000).contains(&o.idea.trim().len()), "write your idea first");
        let channel = in_spirit(s.studio.channel_as(&o.channel, &o.kind)?, &o.spirit);
        let kind = s.studio.kind(&channel.kind).with(o.truth);
        let taken: Vec<String> = o.wish.points.iter().map(|p| studio_app::long::subject(p).0).collect();
        s.studio.propose_chapters(&s.studio.in_english(o.idea.trim()), &channel, &kind, &taken)
    });
    Ok(Json(v.await?))
}

#[derive(Deserialize)]
struct Swap {
    /// Another channel tells in this way now: the two swap.
    #[serde(default)]
    swap: bool,
}

async fn save_channel(State(s): State<Srv>, Query(q): Query<Swap>, Json(c): Json<Channel>) -> Told<Channel> {
    let c = slow(&s, move |s| if q.swap { s.studio.swap_ways(c) } else { s.studio.save_channel(c) }).await?;
    Ok((tell(&c.id, &c.name), Json(c)))
}

fn open(s: &Server, c: &str, v: &str) -> anyhow::Result<Episode> {
    ensure!(s.studio.has_video(c, v)?, "this video does not exist, or not any more");
    s.studio.open_video(c, v)
}

/// All files in a folder, and when each was written: one question, however many videos are shown.
type There = BTreeMap<String, u64>;

fn there(s: &Server, folder: &str) -> anyhow::Result<There> {
    Ok(s.studio.files.list(folder)?.into_iter().map(|f| (f.name, f.changed)).collect())
}

fn card(s: &Server, c: &str, v: &str, posted: &BTreeSet<String>, there: &There) -> anyhow::Result<Card> {
    let e = open(s, c, v)?;
    let key = s.studio.fingerprint(&e);
    let made = made(&s.studio, &e);
    let sc = &e.script;
    let films: Vec<(&str, u64)> = ["tall", "wide"].into_iter().filter_map(|a| Some((a, *there.get(&e.film(a))?))).collect();
    let ready: Vec<String> = films.iter().map(|f| f.0.to_string()).collect();
    let words = sc.narration().split_whitespace().count();
    Ok(Card {
        slug: v.into(),
        title: if sc.get("title").is_empty() { v.replace('-', " ") } else { sc.get("title").into() },
        series: sc.get("series").into(),
        kind: sc.get("kind").into(),
        style: e.style.id.clone(),
        format: format(sc).name().into(),
        full: sc.get("full").into(),
        stale: !ready.is_empty() && made.as_ref().is_none_or(|m| m.key != key),
        ready,
        score: made.map(|m| m.check.score),
        seconds: words as f32 / 2.8,
        stamp: u64::from_str_radix(&key[..12], 16).unwrap_or(0),
        made: films.iter().map(|f| f.1).max().unwrap_or(0),
        published: posted.contains(v) || !sc.get("posted").is_empty(),
        broken: String::new(),
    })
}

async fn videos(State(s): State<Srv>, Path(c): Path<String>) -> Answer<Json<Vec<Card>>> {
    let list = slow(&s, move |s| {
        let broken = |v: &str, e: anyhow::Error| Card { slug: v.into(), title: v.replace('-', " "), broken: format!("{e:#}"), ..Default::default() };
        let (posted, videos) = (s.studio.posted(&c), s.studio.videos(&c)?);
        let there = if videos.is_empty() { There::new() } else { there(s, &format!("{}/{c}", files::FILMS))? };
        Ok(videos.iter().map(|v| card(s, &c, v, &posted, &there).unwrap_or_else(|e| broken(v, e))).collect())
    });
    Ok(Json(list.await?))
}

async fn variety(State(s): State<Srv>, Path(c): Path<String>) -> Answer<Json<Variety>> {
    Ok(Json(slow(&s, move |s| Ok(s.studio.variety(&s.studio.channel(&c)?))).await?))
}

/// What the next videos of a channel could be about: the topics for its way of telling.
async fn topics(State(s): State<Srv>, Path(c): Path<String>, Query(q): Query<Which>) -> Answer<Json<Vec<Topic>>> {
    Ok(Json(slow(&s, move |s| s.studio.topics(&s.studio.channel_as(&c, &q.kind)?.kind)).await?))
}

/// True ones, or invented ones; and for another way of telling than the one of the channel.
#[derive(Deserialize)]
struct Which {
    #[serde(default)]
    truth: Truth,
    #[serde(default)]
    kind: String,
}

async fn find_topics(State(s): State<Srv>, Path(c): Path<String>, Query(q): Query<Which>) -> Answer<Json<Vec<Topic>>> {
    Ok(Json(slow(&s, move |s| s.studio.find_topics(&s.studio.channel_as(&c, &q.kind)?, q.truth)).await?))
}

async fn add_topic(State(s): State<Srv>, Path(c): Path<String>, Query(q): Query<Which>, Json(t): Json<Topic>) -> Told<Vec<Topic>> {
    let said = tell(&c, &t.topic);
    let all = slow(&s, move |s| {
        let channel = s.studio.channel_as(&c, &q.kind)?;
        s.studio.add_topic(&channel, t)?;
        s.studio.topics(&channel.kind)
    });
    Ok((said, Json(all.await?)))
}

/// Why people watched a video, and other stories that pull in the same way. Its words are not kept.
async fn learn(State(s): State<Srv>, Path(c): Path<String>, Query(q): Query<Which>, Json(b): Json<Study>) -> Answer<Json<Lesson>> {
    Ok(Json(slow(&s, move |s| s.studio.learn(&s.studio.channel_as(&c, &q.kind)?, &b.words, q.truth, b.many)).await?))
}

async fn drop_topic(State(s): State<Srv>, Path(id): Path<u64>) -> Told<()> {
    let name = slow(&s, move |s| {
        let t = s.studio.library.topic(id)?.context("this topic does not exist any more")?;
        s.studio.drop_topic(id).map(|()| t.topic)
    });
    Ok((tell("", &name.await?), Json(())))
}

/// The way back for a topic that was dropped.
async fn want_topic(State(s): State<Srv>, Path(id): Path<u64>) -> Told<()> {
    let name = slow(&s, move |s| {
        s.studio.want_topic(id)?;
        Ok(s.studio.library.topic(id)?.context("this topic does not exist any more")?.topic)
    });
    Ok((tell("", &name.await?), Json(())))
}

/// A video of a channel that is gone comes back, from its script.
async fn tell_again(State(s): State<Srv>, Path(id): Path<u64>) -> Told<(String, String)> {
    let (c, v) = slow(&s, move |s| s.studio.tell_again(id)).await?;
    Ok((tell(&c, &v), Json((c, v))))
}

/// What everybody did last.
async fn deeds(State(s): State<Srv>) -> Answer<Json<Vec<Deed>>> {
    Ok(Json(slow(&s, |s| s.studio.library.deeds(200)).await?))
}

/// The channels that were removed.
async fn past(State(s): State<Srv>) -> Answer<Json<Vec<Past>>> {
    Ok(Json(slow(&s, |s| s.studio.past_channels()).await?))
}

async fn video(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Video>> {
    let v = slow(&s, move |s| {
        if s.jobs.busy(&c, &v) && !s.studio.has_video(&c, &v)? {
            return Ok(Video { card: Card { slug: v.clone(), title: v.replace('-', " "), ..Default::default() }, script: None, warnings: vec![], version: 0 });
        }
        let e = open(s, &c, &v)?;
        let w = s.studio.written(&c, &v)?;
        Ok(Video { card: card(s, &c, &v, &s.studio.posted(&c), &there(s, &e.place)?)?, script: Some(script::parse(&w.script)?), warnings: s.studio.note(&e, WARNINGS).unwrap_or_default(), version: w.version })
    });
    Ok(Json(v.await?))
}

fn plan(s: &Server, c: &str, v: &str, script: Script, version: u64) -> anyhow::Result<Plan> {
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
    let stale = made(&s.studio, &e).is_none_or(|m| m.key != key);
    Ok(Plan { key, board: (*board).clone(), mistakes, stale, parts, version })
}

#[derive(Deserialize)]
struct After {
    /// The version that was changed; without it the change is saved in any case.
    version: Option<u64>,
}

/// Saves the script and answers with its new version. When somebody else was quicker it does not
/// save, and says so. The plan is asked for afterwards: it can take long, and a change must be
/// safe at once.
async fn save_video(State(s): State<Srv>, Path((c, v)): Path<(String, String)>, Query(q): Query<After>, Json(script): Json<Script>) -> Told<u64> {
    let (now, same) = slow(&s, move |s| {
        ensure!(s.studio.has_video(&c, &v)?, "this video does not exist any more");
        // only what can be read back may be saved
        script::parse(&script::print(&script)).context("this change does not work")?;
        let before = s.studio.written(&c, &v)?.version;
        let now = s.studio.save_script_after(&c, &v, &script, q.version)?;
        Ok((now, now == before))
    })
    .await?;
    // the page sends it again to be sure, also when nothing is new
    Ok((Extension(Tell { nothing: same, ..Default::default() }), Json(now)))
}

/// Works out every moment of the script as it is saved now.
async fn plan_video(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Plan>> {
    let p = slow(&s, move |s| {
        let w = s.studio.written(&c, &v)?;
        plan(s, &c, &v, script::parse(&w.script)?, w.version)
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
        let m = made(&s.studio, &e);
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
        // what belongs to the first one only: where it was posted, and the teaser that leads to it
        for k in ["posted", "teaser"] {
            sc.meta.remove(k);
        }
        let slug = s.studio.free_slug(&c, &format!("{v} copy"))?;
        s.studio.save_script(&c, &slug, &sc)?;
        for (_, t, at) in s.studio.tracks_of(&c, &v) {
            s.studio.library.save_track(&c, &slug, &t, at)?;
        }
        Ok(slug)
    });
    Ok(Json(slug.await?))
}

/// A copy of the video that is told in another language; the body: which one, "" = English.
async fn retell_video(State(s): State<Srv>, Path((c, v)): Path<(String, String)>, Json(language): Json<String>) -> Answer<Json<Job>> {
    Ok(Json(slow(&s, move |s| retell(s, &c, &v, &language)).await?))
}

/// The video in all its languages, line by line, with what the checks say.
fn all_languages(s: &Server, c: &str, v: &str) -> anyhow::Result<Vec<Subtitles>> {
    let st = &s.studio;
    let e = open(s, c, v)?;
    let (_, b) = s.shelf.plan(st, &e)?;
    let said = subtitle::spoken(&b);
    let there = st.files.list(&e.place)?;
    let (written, tracks) = (st.written(c, v)?.changed_at, st.tracks_of(c, v));
    let mut out = vec![];
    for l in st.languages_of(&e) {
        let t = st.track(&e, l)?;
        let line = |what: &str, en: &str, p: Option<&subtitle::Pair>, start: f32, secs: f32| {
            let p = p.filter(|p| p.en == en).cloned().unwrap_or_default();
            SubLine { what: what.into(), en: en.into(), mistakes: subtitle::mistakes(en, &p.to, secs, l), to: p.to, own: p.own, start }
        };
        let head = [("title", &t.title), ("about", &t.about)].into_iter().filter(|(k, _)| !e.script.get(k).is_empty());
        let lines: Vec<SubLine> = head.map(|(k, p)| line(k, e.script.get(k), Some(p), 0.0, 0.0)).chain(said.iter().map(|x| line("", &x.text, t.of(&x.text), x.start, x.end - x.start))).collect();
        let name = e.film(&format!("{}-{}", format(&e.script).name(), l.code));
        let film = there.iter().find(|f| f.name == name).map(|f| f.changed);
        let changed = tracks.iter().filter(|t| t.0.code == l.code).map(|t| t.2).chain([written]).max();
        out.push(Subtitles { code: l.code.into(), open: lines.iter().filter(|x| x.to.is_empty()).count(), lines, video: film.is_some(), old: film < changed, made: film.unwrap_or(0) });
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
        s.studio.srt(&e, &b, &lang)
    });
    Ok(([(header::CONTENT_TYPE, "application/x-subrip; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, name)], text.await?).into_response())
}

async fn make_words(State(s): State<Srv>, Path((c, v, lang)): Path<(String, String, String)>) -> Answer<Json<Job>> {
    let j = slow(&s, move |s| {
        ensure!(!s.jobs.busy(&c, &v), "this video is being made already");
        let l = known(&lang)?;
        ensure!(l.drawable(), "the studio has no letters to draw {} into the picture; use the subtitle file", l.english);
        let e = open(s, &c, &v)?;
        let title = format!("{} ({})", e.script.get("title"), l.name);
        Ok(s.jobs.add(Work::Words { channel: c, slug: v, language: lang, wide: format(&e.script) == Aspect::Wide }, &title))
    });
    Ok(Json(j.await?))
}

/// Chooses all pictures again, for the words as they are now.
async fn restage(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Script>> {
    let sc = slow(&s, move |s| {
        let was = s.studio.written(&c, &v)?;
        let old = script::parse(&was.script)?;
        ensure!(old.get("language").is_empty(), "The studio chooses pictures by the English words. Choose them again in the English video, and then make a copy of it in {}.", tongue(old.get("language")).name);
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
        s.studio.save_script_after(&c, &v, &new, Some(was.version))?;
        Ok(new)
    });
    Ok(Json(sc.await?))
}

/// The writer reads the story and says how the voice tells it. An older direction is replaced.
async fn act(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Script>> {
    let sc = slow(&s, move |s| {
        let was = s.studio.written(&c, &v)?;
        let mut sc = script::parse(&was.script)?;
        ensure!(!sc.narration().trim().is_empty(), "there are no words yet");
        acting::undirected(&mut sc);
        let thoughts = s.studio.thoughts(&sc)?;
        acting::direct(&mut sc, &thoughts);
        s.studio.save_script_after(&c, &v, &sc, Some(was.version))?;
        Ok(sc)
    });
    Ok(Json(sc.await?))
}

/// The film, in the one format that this video has.
async fn make(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Job>> {
    let j = slow(&s, move |s| {
        ensure!(!s.jobs.busy(&c, &v), "this video is already being made");
        let e = open(s, &c, &v)?;
        s.studio.ready_for(&e.style)?;
        let title = e.script.get("title").to_string();
        with_the_film(s, &c, &v)?;
        Ok(s.jobs.add(Work::Make { channel: c, slug: v, formats: vec![format(&e.script)] }, &title))
    });
    Ok(Json(j.await?))
}

/// The Shorts that bring people to a long video.
async fn teasers(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Vec<Card>>> {
    let v = slow(&s, move |s| {
        let all = s.studio.teasers(&c, &v);
        let (posted, there) = (s.studio.posted(&c), there(s, &format!("{}/{c}", files::FILMS))?);
        all.iter().map(|t| card(s, &c, &t.0, &posted, &there)).collect::<anyhow::Result<Vec<Card>>>()
    });
    Ok(Json(v.await?))
}

/// The body: how it stops, "" = the writer chooses.
async fn add_teaser(State(s): State<Srv>, Path((c, v)): Path<(String, String)>, Json(end): Json<String>) -> Answer<Json<Job>> {
    let j = slow(&s, move |s| {
        s.studio.ready_for(&open(s, &c, &v)?.style)?;
        tease(s, &c, &v, &end)
    });
    Ok(Json(j.await?))
}

/// Titles and thumbnail words with more survival and urgency, to choose from.
async fn titles(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<Json<Vec<Pitch>>> {
    let v = slow(&s, move |s| {
        let e = open(s, &c, &v)?;
        s.studio.titles(&e, &|| true)
    });
    Ok(Json(v.await?))
}

/// What to paint: these formats, none = the one of the video; and only this shot if one is named.
#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct Brush {
    formats: Vec<String>,
    shot: Option<usize>,
}

/// Paints the pictures of a painted film before it is made, so that somebody can look at them.
async fn paint(State(s): State<Srv>, Path((c, v)): Path<(String, String)>, Json(b): Json<Brush>) -> Answer<Json<Job>> {
    let j = slow(&s, move |s| {
        ensure!(!s.jobs.busy(&c, &v), "this video is being made already");
        let e = open(s, &c, &v)?;
        ensure!(is_painted(&e.style), "the style \"{}\" is drawn by the studio; nothing has to be painted", e.style.name);
        s.studio.ready_for(&e.style)?;
        let title = e.script.get("title").to_string();
        let named: Vec<Aspect> = [Aspect::Tall, Aspect::Wide].into_iter().filter(|a| b.formats.iter().any(|n| n == a.name())).collect();
        Ok(s.jobs.add(Work::Paint { channel: c, slug: v, formats: if named.is_empty() { vec![format(&e.script)] } else { named }, shot: b.shot }, &title))
    });
    Ok(Json(j.await?))
}

/// The writer says what the pictures show. "all": also those that have words already.
async fn describe(State(s): State<Srv>, Path((c, v)): Path<(String, String)>, Json(all): Json<bool>) -> Answer<Json<Script>> {
    let sc = slow(&s, move |s| {
        let e = open(s, &c, &v)?;
        ensure!(is_painted(&e.style), "only a painted style needs words for its pictures");
        imagine(s, &e, all, &|_| true)
    });
    Ok(Json(sc.await?))
}

/// The names of the painted pictures that are there.
async fn painted(State(s): State<Srv>, Path(key): Path<String>) -> Answer<Json<BTreeSet<String>>> {
    let b = s.shelf.get(&key)?;
    Ok(Json(slow(&s, move |s| s.studio.painted(&b)).await?))
}

/// The script as text, for people who like to write it.
async fn text(State(s): State<Srv>, Path((c, v)): Path<(String, String)>) -> Answer<String> {
    slow(&s, move |s| Ok(s.studio.written(&c, &v)?.script)).await
}

async fn save_text(State(s): State<Srv>, Path((c, v)): Path<(String, String)>, Query(q): Query<After>, body: String) -> Answer<Json<Script>> {
    let sc = slow(&s, move |s| {
        let sc = script::parse(&body)?;
        ensure!(s.studio.has_video(&c, &v)?, "this video does not exist any more");
        s.studio.save_script_after(&c, &v, &sc, q.version)?;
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
    let improved: Vec<String> = s.studio.note(&e, IMPROVED).unwrap_or_default();
    let heard = first_viewer(&s, &e, &b);
    if let Some(mut m) = made(&s.studio, &e).filter(|m| m.key == key) {
        m.check.findings.extend(heard);
        return Ok(Json(Check { earning, improved, measured: measured(&s.studio, &e), ..m.check }));
    }
    let check = pictures::draw(&s, move |s| {
        let r = s.studio.check_plan(&e, &b, format(&e.script))?;
        let mut findings: Vec<Finding> = r.advice().into_iter().map(|(ok, text, at)| Finding { ok, text, at, ..Default::default() }).collect();
        findings.extend(heard);
        Ok(Check { score: r.score(), findings, earning, improved, ..Default::default() })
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

async fn take_photo(State(s): State<Srv>, Json(p): Json<Picture>) -> Told<Kept> {
    let k = slow(&s, move |s| Ok(Kept { file: s.studio.take_picture(&p)?, credit: credit(&p), about: p })).await?;
    Ok((tell("", &k.about.title), Json(k)))
}

#[derive(Deserialize)]
struct Own {
    name: String,
    /// Who made it.
    #[serde(default)]
    author: String,
}

/// A picture of the user.
async fn own_photo(State(s): State<Srv>, Query(o): Query<Own>, body: Bytes) -> Told<Kept> {
    let k = slow(&s, move |s| {
        let base = o.name.rsplit_once('.').map_or(o.name.as_str(), |x| x.0);
        let about = Picture { id: o.name.clone(), title: base.into(), author: o.author.trim().chars().take(80).collect(), ..Default::default() };
        // a phone calls every picture "image.jpg", and several come in one second
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis();
        let file = s.studio.keep_picture(&format!("own-{}-{:x}", studio_app::channels::slug(base, 5), now), &body, &about)?;
        Ok(Kept { file, credit: credit(&about), about })
    });
    let k = k.await?;
    Ok((tell("", &k.about.title), Json(k)))
}

#[derive(Deserialize)]
struct Save {
    /// Save it instead of showing it.
    #[serde(default)]
    save: bool,
}

async fn file(State(s): State<Srv>, Path((c, v, name)): Path<(String, String, String)>, Query(q): Query<Save>, req: Request) -> Answer<Response> {
    let e = open(&s, &c, &v)?;
    let ok = [format!("{v}-tall.mp4"), format!("{v}-wide.mp4"), "thumbnail-tall.jpg".into(), "thumbnail-wide.jpg".into()];
    let words = subtitle::all().any(|l| ["tall", "wide"].iter().any(|a| name == format!("{v}-{a}-{}.mp4", l.code)));
    if !ok.contains(&name) && !words {
        return Err(Fail::text("there is no such file"));
    }
    let nice = q.save.then(|| if name.starts_with(&v) { name.clone() } else { format!("{v}-{name}") });
    let save_as = nice.clone();
    let from = slow(&s, move |s| s.studio.files.source(&e.file(&name), save_as.as_deref())).await?;
    hand_over(from, nice, req).await
}

/// A kept file: from here, or the way to it. A film that is far away does not go through the studio.
async fn hand_over(from: Option<Source>, save_as: Option<String>, req: Request) -> Answer<Response> {
    let mut r = match from {
        Some(Source::Here(f)) => send(f, req).await?,
        // the link works for a while only, so nobody may remember it
        Some(Source::Link(to)) => return Ok(([(header::CACHE_CONTROL, "no-store")], Redirect::temporary(&to)).into_response()),
        None => return Ok((StatusCode::NOT_FOUND, "this file is not there").into_response()),
    };
    if let Some(name) = save_as {
        r.headers_mut().insert(header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"").parse()?);
    }
    Ok(r)
}

/// A file, or the part of it the player asks for.
async fn send(f: std::path::PathBuf, req: Request) -> Answer<Response> {
    let Ok(r) = ServeFile::new(f).oneshot(req).await;
    let mut r = r.into_response();
    // what is made again has the same name: the browser asks every time whether its own is still right
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(r)
}

async fn sound(State(s): State<Srv>, Path(key): Path<String>, req: Request) -> Answer<Response> {
    let f = slow(&s, move |s| s.shelf.sound(&s.studio, &key)).await?;
    send(f, req).await
}

async fn music(State(s): State<Srv>, Path(id): Path<String>, req: Request) -> Answer<Response> {
    send(s.studio.sounds.tune_file(&id).ok_or(Fail::text("there is no such music"))?, req).await
}

/// What a voice says to show what it can do.
const TASTE: &str = "(lively) The plan was ^simple.\n(excited) It would make them ^rich!\n(dry) It was a ^terrible plan.\n";

const TASTE_VI: &str = "Kế hoạch rất đơn giản. Cả nhà sẽ giàu to! Nhưng mà, đời không như là mơ.\n";

#[derive(Deserialize)]
struct How {
    #[serde(default)]
    mood: String,
}

/// A few words in a voice, to hear it: with several feelings, or only with one.
async fn voice(State(s): State<Srv>, Path(id): Path<String>, Query(how): Query<How>, req: Request) -> Answer<Response> {
    let f = slow(&s, move |s| {
        let v = s.studio.voice.voices().into_iter().find(|v| v.id == id).context("there is no such voice")?;
        let words = if speaks(&v, "vi") { TASTE_VI.into() } else if acting::is_mood(&how.mood) { format!("({}) Nobody ^ever came back from the house on the hill.\n", how.mood) } else { TASTE.into() };
        let sc = script::parse(&format!("title: t\n---\n== paper\n{words}"))?;
        s.studio.narrator().taste(&v.id, 1.1, &sc.scenes[0].lines)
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

async fn save_style(State(s): State<Srv>, Json(style): Json<Style>) -> Told<Style> {
    let new = slow(&s, move |s| s.studio.save_style(style)).await?;
    Ok((tell("", &new.name), Json(new)))
}

/// All channels or all styles, for the settings.
async fn items(State(s): State<Srv>, Path(what): Path<What>) -> Answer<Json<Vec<Item>>> {
    Ok(Json(slow(&s, move |s| Ok(s.studio.items(what))).await?))
}

/// The day it goes into the archive; "" takes it out.
async fn put_away(State(s): State<Srv>, Path((what, id)): Path<(What, String)>, Json(day): Json<String>) -> Told<Vec<Item>> {
    let said = Tell { what: if day.is_empty() { "took out of the archive" } else { "" }, ..Default::default() };
    Ok((Extension(said), Json(slow(&s, move |s| s.studio.put_away(what, &id, &day).map(|()| s.studio.items(what))).await?)))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_browser_keeps_only_what_never_changes() {
        assert!(is_numbered("/studio-ui-43e5f016863fbbfb_bg.wasm") && is_numbered("/style-d4df022710047bdd.css"));
        assert!(!is_numbered("/icon.svg") && !is_numbered("/") && !is_numbered("/api/photos/own-43e5f016863fbbfb.png"));
        let dir = std::env::temp_dir().join(format!("studio-pages-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["style-d4df022710047bdd.css", "icon.svg"] {
            std::fs::write(dir.join(f), "large").unwrap();
        }
        std::fs::write(dir.join("style-d4df022710047bdd.css.gz"), "small").unwrap();
        let page = async || ([(header::CACHE_CONTROL, "no-cache")], "the page").into_response();
        let app: Router = Router::new().fallback_service(ServeDir::new(&dir).precompressed_gzip().fallback(get(page))).layer(middleware::from_fn(lasting));
        let ask = async |path: &str, packed: bool| {
            let q = Request::builder().uri(path).header(header::ACCEPT_ENCODING, if packed { "gzip, br" } else { "identity" });
            let r = app.clone().oneshot(q.body(axum::body::Body::empty()).unwrap()).await.unwrap();
            let head = |h| r.headers().get(h).map(|v| v.to_str().unwrap().to_string()).unwrap_or_default();
            let (keep, packed, kind) = (head(header::CACHE_CONTROL), head(header::CONTENT_ENCODING), head(header::CONTENT_TYPE));
            (keep, packed, kind, String::from_utf8(axum::body::to_bytes(r.into_body(), 100).await.unwrap().into()).unwrap())
        };
        let forever = "public, max-age=31536000, immutable";
        let is = |k: &str, p: &str, t: &str, b: &str| (k.to_string(), p.to_string(), t.to_string(), b.to_string());
        assert_eq!(ask("/style-d4df022710047bdd.css", true).await, is(forever, "gzip", "text/css", "small"));
        assert_eq!(ask("/style-d4df022710047bdd.css", false).await, is(forever, "", "text/css", "large"));
        assert_eq!(ask("/icon.svg", true).await, is("", "", "image/svg+xml", "large"));
        // an old page asks for a file that is gone: that answer must never be kept
        assert_eq!(ask("/style-0000022710047bdd.css", true).await.0, "no-cache");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn a_film_comes_from_here_or_from_far_away() {
        let ask = || Request::builder().uri("/").header(header::RANGE, "bytes=2-4").body(axum::body::Body::empty()).unwrap();
        let film = std::env::temp_dir().join(format!("studio-routes-{}.mp4", std::process::id()));
        std::fs::write(&film, "0123456789").unwrap();
        let answer = async |from, name: Option<&str>| hand_over(from, name.map(String::from), ask()).await.unwrap_or_else(|f| panic!("{}", f.1));
        let text = |r: &Response, h: header::HeaderName| r.headers().get(h).map(|v| v.to_str().unwrap().to_string()).unwrap_or_default();

        // a player asks for the part that it needs
        let r = answer(Some(Source::Here(film.clone())), Some("a-tall.mp4")).await;
        assert_eq!((r.status(), text(&r, header::CONTENT_TYPE).as_str(), text(&r, header::CONTENT_DISPOSITION).as_str()), (StatusCode::PARTIAL_CONTENT, "video/mp4", "attachment; filename=\"a-tall.mp4\""));
        // it is made again under the same name, and then nobody may see the old one
        assert_eq!(text(&r, header::CACHE_CONTROL), "no-cache");
        assert_eq!(axum::body::to_bytes(r.into_body(), 100).await.unwrap(), "234");
        std::fs::remove_file(&film).unwrap();

        let r = answer(Some(Source::Link("https://files.example.org/a?signed=1".into())), None).await;
        assert_eq!((r.status(), text(&r, header::LOCATION).as_str(), text(&r, header::CACHE_CONTROL).as_str()), (StatusCode::TEMPORARY_REDIRECT, "https://files.example.org/a?signed=1", "no-store"));
        assert_eq!(answer(None, None).await.status(), StatusCode::NOT_FOUND);
    }
}
