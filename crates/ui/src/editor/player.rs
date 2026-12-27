//! The picture: always visible, plays with sound at once (no video file is
//! needed), and everything in it can be clicked and moved.
use super::{Ed, scene_name};
use crate::api;
use crate::app::{Page, Step};
use crate::media;
use crate::parts::{clock, window_open};
use crate::styles::blob;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::{BTreeMap, BTreeSet};
use studio_api::Spot;
use studio_api::domain::catalog;
use studio_api::domain::edit::{self, Moment};
use studio_api::domain::script::Cue;
use wasm_bindgen::JsCast;

const FPS: f64 = 24.0;
/// Frames asked for at once.
const PART: usize = 16;

/// Frames that wait to be shown.
#[derive(Default)]
struct Reel {
    of: String,
    frames: BTreeMap<usize, web_sys::ImageBitmap>,
    asked: BTreeSet<usize>,
    /// The sound waits for the picture.
    held: bool,
}

/// Shows the controls of the thing that was clicked.
fn reveal() {
    set_timeout(
        || {
            if let Some(e) = document().query_selector(".inspect").ok().flatten() {
                let r = e.get_bounding_client_rect();
                let h = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(900.0);
                if r.top() > h - 260.0 || r.top() < 70.0 {
                    window().scroll_by_with_x_and_y(0.0, r.top() - 90.0);
                }
            }
        },
        std::time::Duration::from_millis(90),
    );
}

#[component]
pub fn Player() -> impl IntoView {
    let ed = expect_context::<Ed>();
    let audio = NodeRef::<html::Audio>::new();
    let canvas = NodeRef::<html::Canvas>::new();
    let screen = NodeRef::<html::Div>::new();
    let reel = StoredValue::new_local(Reel::default());
    let waiting = RwSignal::new(false);
    // the canvas shows a newer moment than the still picture
    let moving = RwSignal::new(false);
    let shape = move || if ed.wide.get() { "wide" } else { "tall" };
    let width = move || if ed.wide.get() { 960 } else { 540 };
    // Only where pictures are changed can things be taken hold of. Everywhere else a click plays.
    let edits = Memo::new(move |_| ed.app.page.with(|p| matches!(p, Page::Video(_, _, Step::Pictures))) && !ed.is_painted());
    let start = move |a: &web_sys::HtmlMediaElement| {
        media::start(a, move || {
            if ed.playing.try_get_untracked() == Some(true) {
                ed.playing.set(false);
                ed.app.oops("The browser did not start the sound. Please click on play once more.");
            }
        })
    };

    let ask = move |part: usize, of: String, url: String| {
        spawn_local(async move {
            let Ok(b) = api::bytes(&url).await else {
                // the studio was away: a moment later these pictures are asked for again
                gloo_timers::future::TimeoutFuture::new(1000).await;
                reel.try_update_value(|r| if r.of == of { r.asked.remove(&part); });
                return;
            };
            let (mut at, mut i) = (0, part * PART);
            while at + 4 <= b.len() {
                let n = u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
                at += 4;
                let Some(jpg) = b.get(at..at + n).and_then(|j| blob(j, "image/jpeg")) else { return };
                at += n;
                let Ok(p) = window().create_image_bitmap_with_blob(&jpg) else { return };
                if let Ok(Ok(m)) = wasm_bindgen_futures::JsFuture::from(p).await.map(|m| m.dyn_into::<web_sys::ImageBitmap>()) {
                    reel.try_update_value(|r| if r.of == of { r.frames.insert(i, m); });
                }
                i += 1;
            }
        });
    };

    // one turn per picture of the screen while playing
    fn turn(f: impl Fn() -> bool + 'static) {
        request_animation_frame(move || if f() { turn(f) });
    }
    // only the newest start goes on
    let starts = StoredValue::new(0u32);
    let tick = move |mine: u32| -> bool {
        if starts.try_get_value() != Some(mine) {
            return false;
        }
        let (Some(a), Some(c)) = (audio.try_get_untracked().flatten(), canvas.try_get_untracked().flatten()) else { return false };
        if !ed.playing.try_get_untracked().unwrap_or(false) {
            return false;
        }
        // a film, a voice to try out or a window over the page came in between
        if window_open() || media::others(&a) {
            ed.playing.set(false);
            return false;
        }
        let now = a.current_time();
        let end = ed.plan.with_untracked(|p| p.board.duration as f64);
        if a.ended() || now >= end - 0.03 {
            ed.playing.set(false);
            ed.t.set(0.0);
            return false;
        }
        let of = untrack(|| format!("{}/{}", ed.look_of(), shape()));
        let i = (now * FPS) as usize;
        let last = (end * FPS) as usize;
        let mut wanted = vec![];
        let mut have = false;
        reel.update_value(|r| {
            if r.of != of {
                *r = Reel { of: of.clone(), ..Default::default() };
            }
            // forget what is behind; far jumps forget everything
            // a part is kept or forgotten as a whole: one that lost single frames would never be asked for again
            let near = |p: usize| (p + 1) * PART + 30 > i && p * PART < i + 240;
            r.frames.retain(|k, _| near(*k / PART));
            r.asked.retain(|p| near(*p));
            for p in i / PART..(i / PART + 6) {
                if p * PART < last && r.asked.insert(p) {
                    wanted.push(p);
                }
            }
            if let Some((_, m)) = r.frames.range(i.saturating_sub(3)..=i).next_back() {
                have = true;
                if c.width() != m.width() {
                    c.set_width(m.width());
                    c.set_height(m.height());
                }
                if let Ok(Some(x)) = c.get_context("2d") {
                    if let Ok(x) = x.dyn_into::<web_sys::CanvasRenderingContext2d>() {
                        let _ = x.draw_image_with_image_bitmap(m, 0.0, 0.0);
                    }
                }
            }
            let ahead = r.frames.range(i..i + 14).count();
            if !have && !r.held {
                r.held = true;
                let _ = a.pause();
            } else if r.held && (ahead >= 14 || i + 14 >= last) && a.ready_state() >= 3 {
                r.held = false;
                start(&a);
            }
        });
        if have && !moving.get_untracked() {
            moving.set(true);
        }
        let slow = reel.with_value(|r| r.held) || a.ready_state() < 3;
        if waiting.get_untracked() != slow {
            waiting.set(slow);
        }
        for p in wanted {
            let key = ed.plan.with_untracked(|p| p.key.clone());
            ask(p, of.clone(), untrack(|| format!("/api/plans/{key}/frames?from={}&n={PART}&fps={FPS}&a={}&w={}", p * PART, shape(), width())));
        }
        if (ed.t.get_untracked() as f64 - now).abs() > 0.07 {
            ed.t.set(now as f32);
        }
        true
    };
    Effect::new(move |before: Option<bool>| {
        let on = ed.playing.get();
        let Some(a) = audio.get() else { return false };
        if on {
            let src = format!("/api/plans/{}/sound", ed.plan.with_untracked(|p| p.key.clone()));
            if a.get_attribute("src").as_deref() != Some(&src) {
                let _ = a.set_attribute("src", &src);
            }
            a.set_current_time(ed.t.get_untracked() as f64);
            ed.app.hearing.set(String::new());
            media::hush("audio, video", Some(&a));
            waiting.set(true);
            reel.update_value(|r| r.held = false);
            start(&a);
            starts.update_value(|n| *n += 1);
            let mine = starts.get_value();
            turn(move || tick(mine));
        } else if before == Some(true) {
            let _ = a.pause();
            waiting.set(false);
            ed.stopped();
        }
        on
    });
    // a change while playing starts the new version at the same place
    Effect::new(move |old: Option<String>| {
        let key = ed.plan.with(|p| p.key.clone());
        if old.is_some_and(|o| o != key) && ed.playing.get_untracked() {
            ed.play_from(ed.t.get_untracked());
        }
        key
    });

    // while it plays nobody sees the still picture, so none is drawn
    let still = Memo::new(move |old: Option<&String>| {
        if let (true, Some(old)) = (ed.playing.get(), old) {
            return old.clone();
        }
        let key = ed.plan.with(|p| p.key.clone());
        if key.is_empty() { String::new() } else { format!("/api/plans/{key}/frame?t={:.2}&a={}&w={}&v={}", ed.t.get(), shape(), width(), ed.painted.with(BTreeSet::len)) }
    });
    // the last moving picture stays until the still one is there
    let settled = move || if !ed.playing.get_untracked() { moving.set(false) };

    // ---- what is where ----
    let spots = RwSignal::new(Vec::<Spot>::new());
    Effect::new(move |_| {
        let (key, t, a) = (ed.plan.with(|p| p.key.clone()), ed.t.get(), shape());
        if key.is_empty() || ed.playing.get() {
            spots.set(vec![]);
            return;
        }
        spawn_local(async move {
            if let Ok(s) = api::get::<Vec<Spot>>(&format!("/api/plans/{key}/spots?t={t:.2}&a={a}")).await {
                let same = ed.t.try_get_untracked() == Some(t) && ed.plan.try_with_untracked(|p| p.key == key) == Some(true);
                if same {
                    spots.set(s);
                }
            }
        });
    });
    let full = move || if ed.wide.get() { (1920.0f32, 1080.0f32) } else { (1080.0, 1920.0) };
    // mouse position in the full-size picture
    let pointer = move |e: &web_sys::PointerEvent| {
        let r = screen.get_untracked().map(|s| s.get_bounding_client_rect());
        let (w, h) = untrack(full);
        r.map_or((0.0, 0.0), |r| ((e.client_x() as f64 - r.left()) as f32 / r.width() as f32 * w, (e.client_y() as f64 - r.top()) as f32 / r.height() as f32 * h))
    };
    let hit = move |x: f32, y: f32| spots.with_untracked(|s| s.iter().filter(|s| x > s.x0 && x < s.x1 && y > s.y0 && y < s.y1).min_by(|a, b| ((a.x1 - a.x0) * (a.y1 - a.y0)).total_cmp(&((b.x1 - b.x0) * (b.y1 - b.y0)))).map(|s| s.id.clone()));
    let over = RwSignal::new(None::<String>);
    // the mouse went down on a thing, so this click is not for playing
    let took = StoredValue::new(false);
    // it played before somebody took hold of the time line
    let went = StoredValue::new(false);
    let jump = move |t: f32| {
        let t = t.clamp(0.0, ed.plan.with_untracked(|p| (p.board.duration - 0.1).max(0.0)));
        if ed.playing.get_untracked() {
            ed.play_from(t);
        } else {
            ed.t.set(t);
            ed.stopped();
        }
    };
    // (id, start, now)
    let drag = RwSignal::new(None::<(String, (f32, f32), (f32, f32))>);
    let drop_it = move || {
        let Some((id, a, b)) = drag.get_untracked() else { return };
        drag.set(None);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        if dx.hypot(dy) < 14.0 {
            return;
        }
        let tall = !ed.wide.get_untracked();
        // from near, the same way on the screen is a shorter way on the stage
        let t = ed.t.get_untracked();
        let (follows, near) = ed.plan.with_untracked(|p| {
            let (whom, near) = p.board.scenes.iter().rev().find(|s| s.start <= t).map_or((None, 1.0), |s| s.camera_at(t));
            (whom == Some(id.as_str()), near.max(0.2))
        });
        let wide = spots.with_untracked(|s| s.iter().find(|s| s.id == id).map_or(0.0, |s| (s.x1 - s.x0) / near));
        let (scene, here) = (ed.scene.get_untracked(), ed.here.get_untracked());
        let was = untrack(|| super::words::on_stage(ed)).into_iter().find(|x| x.0 == id);
        let card = was.as_ref().is_some_and(|w| catalog::CARDS.iter().any(|c| c.0 == w.1) || w.2.contains_key("on"));
        if follows && !card {
            ed.app.say("The camera follows it here, so it stays in the middle. You see the new place when the camera goes back.");
        }
        ed.change(|s| {
            let Some(sc) = s.scenes.get_mut(scene) else { return };
            // who can stand stays on the ground, unless it is really lifted
            let alive = was.as_ref().is_some_and(|w| matches!(w.1.as_str(), "person" | "crowd") || catalog::ANIMALS.iter().any(|a| a.0 == w.1));
            let snap = if alive { 150.0 } else { 45.0 };
            let to = |from: &str| catalog::moved(tall, from, dx / near, dy / near, snap, if alive { 0.0 } else { wide });
            let shift = |a: &mut studio_api::domain::script::Args| {
                for (k, d) in [("dx", dx), ("dy", dy)] {
                    let v = a.get(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) + d;
                    a.insert(k.into(), format!("{v:.0}"));
                }
            };
            let entered = edit::at(sc, here).iter().any(|c| matches!(c, Cue::Enter { id: i, .. } if *i == id));
            if card {
                edit::adjust(sc, Moment::Start, &id, shift);
            } else if here == Moment::Start || entered {
                edit::adjust(sc, here, &id, |a| {
                    let at = to(a.get("at").map_or("c", String::as_str));
                    a.insert("at".into(), at);
                });
            } else {
                // later in the scene it goes there at this word
                let from = was.as_ref().and_then(|w| w.2.get("to").or(w.2.get("at"))).cloned().unwrap_or("c".into());
                edit::adjust(sc, here, &id, |a| drop(a.insert("to".into(), to(&from))));
            }
        });
    };
    let frame_of = move |id: &str| spots.with(|s| s.iter().find(|s| s.id == id).cloned());
    let boxed = move |s: Spot, dx: f32, dy: f32| {
        let (w, h) = full();
        format!("left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%", (s.x0 + dx) / w * 100.0, (s.y0 + dy) / h * 100.0, (s.x1 - s.x0) / w * 100.0, (s.y1 - s.y0) / h * 100.0)
    };

    // ---- the time line ----
    let marks = move || {
        let end = ed.plan.with(|p| p.board.duration).max(0.1);
        let n = ed.script.with(|s| s.scenes.len());
        (0..n)
            .map(|i| {
                let k = ed.board_scene(i);
                let more = ed.plan.with(|p| p.parts.get(i).map_or(1, |x| x.0));
                let (a, b) = ed.plan.with(|p| (p.board.scenes.get(k).map_or(0.0, |s| s.start), p.board.scenes.get((k + more).saturating_sub(1)).map_or(0.0, |s| s.end)));
                view! { <button title=scene_name(ed, i) class:on=move || ed.scene.get() == i style:width=format!("{:.3}%", (b - a) / end * 100.0) on:click=move |_| {
                    let on = ed.playing.get_untracked();
                    ed.look(i, Moment::Start);
                    if on { ed.play_from(a) }
                }>{((b - a) / end > 0.025).then_some(i + 1)}</button> }
            })
            .collect_view()
    };
    view! {
        <aside class="player">
            <div class="screen" class:wide=move || ed.wide.get() class:edits=edits node_ref=screen
                on:pointermove=move |e| {
                    if !edits.get_untracked() { return }
                    let p = pointer(&e);
                    if drag.with_untracked(Option::is_some) {
                        drag.update(|d| if let Some(d) = d { d.2 = p });
                    } else {
                        let h = hit(p.0, p.1);
                        if over.get_untracked() != h { over.set(h) }
                    }
                }
                on:pointerdown=move |e| {
                    took.set_value(false);
                    if ed.playing.get_untracked() || !edits.get_untracked() { return }
                    let p = pointer(&e);
                    let h = hit(p.0, p.1);
                    took.set_value(h.is_some());
                    ed.thing.set(h.clone());
                    if let (Some(id), Some(s)) = (h, screen.get_untracked()) {
                        let _ = s.set_pointer_capture(e.pointer_id());
                        drag.set(Some((id, p, p)));
                    }
                }
                on:click=move |_| if !took.get_value() { ed.toggle() }
                on:pointerup=move |_| { if drag.with_untracked(Option::is_some) { reveal() } drop_it() }
                on:pointerleave=move |_| over.set(None)
            >
                <img src=move || still.get() alt="The picture at this moment" draggable="false" class:hidden=move || ed.plan.with(|p| p.key.is_empty()) on:load=move |_| settled() on:error=move |_| settled() />
                <canvas node_ref=canvas class:hidden=move || !moving.get()></canvas>
                {move || over.get().filter(|_| edits.get()).filter(|o| ed.thing.get().as_ref() != Some(o)).and_then(|o| frame_of(&o)).map(|s| view! { <div class="spot" style=boxed(s, 0.0, 0.0)></div> })}
                {move || ed.thing.get().filter(|_| edits.get()).and_then(|o| frame_of(&o)).map(|s| {
                    let (dx, dy) = drag.get().map_or((0.0, 0.0), |(_, a, b)| (b.0 - a.0, b.1 - a.1));
                    view! { <div class="spot on" style=boxed(s, dx, dy)></div> }
                })}
                {move || ed.plan.with(|p| p.key.is_empty()).then(|| view! { <div class="soon">"I am recording the voice\u{2026}"</div> })}
                {move || (!ed.playing.get() && !edits.get() && ed.plan.with(|p| !p.key.is_empty())).then(|| view! { <div class="begin" aria-hidden="true">"\u{25b6}"</div> })}
                {move || waiting.get().then(|| view! { <div class="soon">"One moment\u{2026}"</div> })}
            </div>
            <div class="controls">
                <button class="play" title="Play or pause (space bar)" aria-label=move || if ed.playing.get() { "Pause" } else { "Play" } disabled=move || ed.plan.with(|p| p.key.is_empty()) on:click=move |_| ed.toggle()>{move || if ed.playing.get() { "\u{275a}\u{275a}" } else { "\u{25b6}" }}</button>
                <span class="time">{move || format!("{} / {}", clock(ed.t.get()), clock(ed.plan.with(|p| p.board.duration)))}</span>
                <span class="grow"></span>
                {move || if ed.wide.get() { view! { <i class="shape wide" title="Wide: YouTube"></i> } } else { view! { <i class="shape tall" title="Tall: Shorts, TikTok, Reels"></i> } }}
            </div>
            <input class="scrub" type="range" min="0" step="0.04" aria-label="Time" prop:max=move || ed.plan.with(|p| p.board.duration).to_string() prop:value=move || ed.t.get().to_string()
                aria-valuetext=move || clock(ed.t.get())
                on:input=move |e| {
                    if ed.playing.get_untracked() { went.set_value(true) }
                    ed.playing.set(false);
                    ed.t.set(event_target_value(&e).parse().unwrap_or(0.0));
                    ed.stopped()
                }
                on:change=move |_| if went.get_value() { went.set_value(false); ed.play_from(ed.t.get_untracked()) }
                on:keydown=move |e| {
                    let by = match e.key().as_str() { "ArrowLeft" | "ArrowDown" => -2.0, "ArrowRight" | "ArrowUp" => 2.0, _ => return };
                    e.prevent_default();
                    jump(ed.t.get_untracked() + by)
                } />
            <div class="marks">{marks}</div>
            <p class="hint">{move || if ed.is_painted() { "Click the picture or press the space bar to play. The pictures are painted: say what they show under Pictures." } else if edits.get() { "Click on something in the picture to change it, pull it to move it. The space bar plays." } else { "Click the picture or press the space bar to play. Change what it shows in step 2, Pictures." }}</p>
            {move || ed.plan.with(|p| (!p.mistakes.is_empty()).then(|| view! { <p class="error">{p.mistakes.join(". ")}</p> }))}
            <audio node_ref=audio preload="auto"
                // the keys for music on a keyboard, or a film that starts: the sign and the picture follow
                on:play=move |_| if let Some(a) = audio.get_untracked().filter(|a| !a.paused() && !ed.playing.get_untracked()) {
                    ed.t.set(a.current_time() as f32);
                    ed.playing.set(true);
                }
                on:pause=move |_| if audio.get_untracked().is_some_and(|a| a.paused() && !a.ended()) && !reel.with_value(|r| r.held) && ed.playing.get_untracked() {
                    ed.playing.set(false);
                }
                on:error=move |_| {
                // not when nothing was asked for, or when a new version took its place
                let Some(src) = audio.get_untracked().and_then(|a| a.get_attribute("src")).filter(|s| !s.is_empty()) else { return };
                if ed.playing.get_untracked() {
                    ed.playing.set(false);
                    spawn_local(async move {
                        let why = api::bytes(&src).await.err().unwrap_or_else(|| "the browser could not play it".into());
                        ed.app.oops(format!("There is no sound: {why}"));
                    });
                }
            }></audio>
        </aside>
    }
}
