//! Step 5: check, thumbnail, make the video, take it along.
use super::Ed;
use super::languages::Languages;
use super::posts::Posts;
use crate::api;
use crate::home::{Formats, Steps};
use crate::parts::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::{Card, Check, Job, Video};

/// The parts of this step: only one of them is open.
const PARTS: [(&str, &str); 6] = [("film", "The video"), ("check", "Check"), ("thumb", "Thumbnail"), ("text", "Upload text"), ("languages", "Languages"), ("posts", "Posted")];

#[component]
pub fn Finish(job: Memo<Option<Job>>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let card = RwSignal::new(None::<Card>);
    let check = RwSignal::new(None::<Check>);
    let text = RwSignal::new(String::new());
    let starting = RwSignal::new(false);
    let key = Memo::new(move |_| ed.plan.with(|p| (p.key.clone(), p.stale)));
    // the same script can be made again: then only the job tells that the films are new
    let work = Memo::new(move |_| job.with(|j| j.as_ref().map(|j| (j.id, j.over))));
    Effect::new(move |_| {
        // read it: a memo that nobody ever read never tells of a change
        drop((key.get(), work.get()));
        spawn_local(async move {
            if let Ok(v) = api::get::<Video>(&ed.url("")).await {
                card.try_set(Some(v.card));
            }
            if let Ok(t) = api::text(&ed.url("/description")).await {
                text.try_set(t);
            }
            if let Ok(c) = api::get::<Check>(&ed.url("/check")).await {
                check.try_set(Some(c));
            }
        });
    });
    let formats = RwSignal::new({
        let f = ed.script.with_untracked(|s| s.get("formats").to_string());
        let f: Vec<String> = ["tall", "wide"].iter().filter(|a| f.contains(*a)).map(|a| a.to_string()).collect();
        if f.is_empty() { vec!["tall".to_string(), "wide".to_string()] } else { f }
    });
    Effect::new(move |first: Option<()>| {
        let f = formats.get();
        if first.is_some() {
            ed.meta("formats", if f.len() == 1 { f[0].clone() } else { String::new() });
        }
    });
    let make = move |_| {
        starting.set(true);
        ed.playing.set(false);
        spawn_local(async move {
            let f = formats.get_untracked();
            // the newest change may still be on its way
            let r = match ed.store().await {
                Ok(_) => api::post::<Job>(&ed.url("/make"), &f).await,
                Err(e) => Err(e),
            };
            match r {
                Ok(j) => ed.app.jobs.update(|l| if !l.iter().any(|x| x.id == j.id) { l.push(j) }),
                Err(e) => ed.app.oops(e),
            }
            starting.try_set(false);
        });
    };
    let tab = RwSignal::new("film");
    let away = move |t: &'static str| move || tab.get() != t;
    let busy = move || starting.get() || job.with(|j| j.as_ref().is_some_and(|j| !j.over));
    // the films, and when they were made: a player that runs is not disturbed by anything else
    let films = Memo::new(move |_| card.with(|c| c.as_ref().map(|c| (c.slug.clone(), c.ready.clone(), c.made)).unwrap_or_default()));
    let ready = move || films.get().1;
    let stale = move || !ready().is_empty() && key.get().1;
    // the first thing that somebody should look at before the video is made
    let open = move || check.with(|c| c.as_ref().map_or(0, |c| c.findings.iter().filter(|f| !f.ok).count()));
    view! {
        <div class="panel intro">
            <h2>{move || if stale() { "You changed something" } else if ready().is_empty() { "Ready to make the video" } else { "Your video is ready" }}</h2>
            <p>{move || if stale() { "The finished video below still shows the old version. Make it again to update it." } else if ready().is_empty() { "The preview is already what you get. This makes the files for YouTube, TikTok and Reels in full quality." } else { "Download it and post it. You can still change everything and make it again." }}</p>
            <Formats value=formats />
            <div class="go">
                <button class=move || if stale() || ready().is_empty() { "big" } else { "second" } disabled=busy on:click=make>{move || if busy() { "Working on it\u{2026}" } else if ready().is_empty() { "Make the video" } else if stale() { "Update the video" } else { "Make it again" }}</button>
                {move || (open() > 0 && !busy() && (stale() || ready().is_empty())).then(|| view! { <button class="quiet" on:click=move |_| tab.set("check")>{format!("The check found {} to look at first", if open() == 1 { "one thing".to_string() } else { format!("{} things", open()) })}</button> })}
            </div>
            {move || job.get().filter(|j| !j.over || !j.error.is_empty()).map(|j| view! { <Steps job=j /> })}
            {move || job.get().filter(|j| j.over && j.error.is_empty()).map(|j| view! {
                <details class="took">
                    <summary>{format!("It took {}. What took how long?", clock(j.seconds))}</summary>
                    <Steps job=j />
                </details>
            })}
        </div>
        <Sections names=&PARTS open=tab />
        <div class="part" class:hidden=away("film")>
        {move || ready().is_empty().then(|| view! { <p class="empty">"The finished video will be here."</p> })}
        {move || Some(films.get()).filter(|f| !f.1.is_empty()).map(|(slug, ready, made)| view! {
            <div class="panel results" class:old=stale>
                {ready.into_iter().map(|a| {
                    let name = format!("/file/{slug}-{a}.mp4");
                    let v = format!("{}?v={made}", ed.url(&name));
                    let still = format!("{}?a={a}&w=480&v={made}", ed.url("/poster"));
                    view! {
                        <figure class=a.clone()>
                            <video controls preload="none" poster=still src=v aria-label=if a == "tall" { "The tall video" } else { "The wide video" }></video>
                            <a class=move || if stale() { "second" } else { "big" } href=format!("{}?save=true&v={made}", ed.url(&name)) download>{if a == "tall" { "Download tall video" } else { "Download wide video" }}</a>
                        </figure>
                    }
                }).collect_view()}
            </div>
        })}
        </div>
        <div class="part" class:hidden=away("check")>
        <div class="panel">
            <h3>"Quality check"</h3>
            {move || match check.get() {
                None => view! { <p class="hint busy">"Looking at the whole video\u{2026}"</p> }.into_any(),
                Some(c) => {
                    let (good, bad): (Vec<_>, Vec<_>) = c.findings.into_iter().partition(|f| f.ok);
                    let (improved, measured) = (c.improved, c.measured);
                    view! {
                        <div class="score-line"><b>{format!("{:.0}", c.score)}</b><span>{format!("out of 100. {}", match bad.len() { 0 => "Nothing to change.".to_string(), 1 => "One thing to look at:".to_string(), n => format!("{n} things to look at:") })}</span></div>
                        <ul class="findings">
                            {bad.into_iter().map(|f| view! { <li class="bad"><span>{f.text}</span>{f.at.map(|t| view! { <button class="quiet" on:click=move |_| { ed.playing.set(false); ed.t.set(t); ed.stopped() }>{format!("Show me ({})", clock(t))}</button> })}</li> }).collect_view()}
                        </ul>
                        {(!good.is_empty()).then(|| view! {
                            <details class="took">
                                <summary>{format!("{} things are right", good.len())}</summary>
                                <ul class="findings">{good.into_iter().map(|f| view! { <li><span>{f.text}</span></li> }).collect_view()}</ul>
                            </details>
                        })}
                        {(!improved.is_empty()).then(|| view! {
                            <details class="took">
                                <summary>"What the studio corrected by itself"</summary>
                                <ul class="findings">{improved.into_iter().map(|t| view! { <li><span>{t}</span></li> }).collect_view()}</ul>
                            </details>
                        })}
                        {(!measured.is_empty()).then(|| view! {
                            <details class="took">
                                <summary>"All measurements"</summary>
                                <pre class="post table" tabindex="0">{measured}</pre>
                            </details>
                        })}
                    }.into_any()
                }
            }}
        </div>
        <Earning check=check />
        </div>
        <div class="part" class:hidden=away("thumb")><Thumbnail made=Signal::derive(move || films.get().2) /></div>
        <div class="panel" class:hidden=away("text")>
            <h3>"Text for the upload"</h3>
            <div class="row"><Line label="Title" value=ed.get("title") set=Callback::new(move |v: String| ed.meta("title", v.trim().to_string())) /><button class="second" on:click=move |_| { copy_text(&ed.get("title").get_untracked()); ed.app.say("Title copied.") }>"Copy"</button></div>
            <p class="hint">{move || { let n = ed.get("title").get().chars().count(); if n > 70 { format!("{n} letters: longer than 70 is cut off on phones.") } else { format!("{n} letters") } }}</p>
            <Area label="First lines of the description" rows=3 value=ed.get("about") set=Callback::new(move |v: String| ed.meta("about", v.replace('\n', " ").trim().to_string())) />
            <div class="row"><Line label="Tags" value=ed.get("tags") set=Callback::new(move |v: String| ed.meta("tags", v.trim().to_string())) /><button class="second" on:click=move |_| { copy_text(&ed.get("tags").get_untracked()); ed.app.say("Tags copied.") }>"Copy"</button></div>
            <div class="label">"The whole description"</div>
            <pre class="post">{move || text.get()}</pre>
            <div class="row tight">
                <button class="second" on:click=move |_| { copy_text(&text.get_untracked()); ed.app.say("Description copied.") }>"Copy the description"</button>
                <a class="second" href=ed.url("/subtitles/en/srt") download>"Download the English subtitles"</a>
            </div>
        </div>
        <div class="part" class:hidden=away("languages")><Languages busy=Signal::derive(busy) /></div>
        <div class="part" class:hidden=away("posts")>
            {move || if films.with(|f| f.1.is_empty()) { view! { <p class="empty">"Make the video first. Then write down here where you posted it, and how many people watched it."</p> }.into_any() } else { view! { <Posts /> }.into_any() }}
        </div>
    }
}

#[component]
fn Earning(check: RwSignal<Option<Check>>) -> impl IntoView {
    view! {
        <div class="panel">
            <h3>"Will it earn?"</h3>
            <p class="hint">"What the payment rules of YouTube, TikTok and Meta say about this video. Nobody can promise views or money."</p>
            {move || {
                let (good, bad): (Vec<_>, Vec<_>) = check.get().map(|c| c.earning).unwrap_or_default().into_iter().partition(|n| n.ok);
                let row = |n: studio_api::domain::earning::Note| view! { <li class:bad=!n.ok><span>{n.text}<small>{n.why}</small></span></li> };
                view! {
                    <ul class="findings">{bad.into_iter().map(row).collect_view()}</ul>
                    {(!good.is_empty()).then(|| view! { <details class="took"><summary>{format!("{} rules are fine", good.len())}</summary><ul class="findings">{good.into_iter().map(row).collect_view()}</ul></details> })}
                }
            }}
        </div>
    }
}

/// thumb: <seconds> "FIRST LINE|SECOND LINE"
#[component]
fn Thumbnail(/** When the films were made, 0 = never. */ #[prop(into)] made: Signal<u64>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let spec = ed.get("thumb");
    let parts = Memo::new(move |_| {
        let s = spec.get();
        let (t, w) = s.split_once(' ').unwrap_or((&s, ""));
        let mut w = w.trim().trim_matches('"').split('|').map(|x| x.trim().to_string());
        (t.parse::<f32>().unwrap_or_else(|_| ed.plan.with(|p| p.board.thumb().0)), w.next().unwrap_or_default(), w.next().unwrap_or_default())
    });
    let put = move |t: f32, a: String, b: String| {
        let words = if b.trim().is_empty() { a.trim().to_uppercase() } else { format!("{}|{}", a.trim(), b.trim()).to_uppercase() };
        ed.meta("thumb", format!("{t:.1} \"{}\"", words.replace('"', "")));
    };
    // a painted picture comes later than the script it belongs to
    let src = move |a: &'static str| move || format!("{}?a={a}&w=480&v={}-{}-{}", ed.url("/poster"), ed.plan.with(|p| p.key.clone()), ed.painted.with(|p| p.len()), made.get());
    view! {
        <div class="panel thumb">
            <h3>"Thumbnail"</h3>
            <div class="pair">
                <img class="tall" src=src("tall") alt="Tall thumbnail" />
                <img class="wide" src=src("wide") alt="Wide thumbnail" />
            </div>
            <div class="row">
                <Line label="Big words" hint="WE LOST" value=Signal::derive(move || parts.get().1) set=Callback::new(move |v: String| { let p = parts.get_untracked(); put(p.0, v, p.2) }) />
                <Line label="Second line" hint="TO BIRDS" value=Signal::derive(move || parts.get().2) set=Callback::new(move |v: String| { let p = parts.get_untracked(); put(p.0, p.1, v) }) />
            </div>
            <div class="go">
                <button class="second" on:click=move |_| { let p = parts.get_untracked(); put(ed.t.get_untracked(), p.1, p.2) }>"Use the picture in the preview"</button>
                {move || Some(made.get()).filter(|m| *m > 0).map(|m| view! {
                    <a class="quiet" href=format!("{}?save=true&v={m}", ed.url("/file/thumbnail-tall.jpg")) download>"Download tall"</a>
                    <a class="quiet" href=format!("{}?save=true&v={m}", ed.url("/file/thumbnail-wide.jpg")) download>"Download wide"</a>
                })}
            </div>
            {move || (made.get() == 0).then(|| view! { <p class="hint">"You can download it as soon as the video is made."</p> })}
        </div>
    }
}
