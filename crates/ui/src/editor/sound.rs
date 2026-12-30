//! Step 3: voice, music, volumes.
use super::Ed;
use crate::api;
use crate::app::{Listen, Page};
use crate::channel::Voices;
use crate::parts::*;
use leptos::prelude::*;
use std::collections::BTreeSet;
use studio_api::Job;
use studio_api::domain::album::{TONGUES, speaks, tongue};
use studio_api::domain::length::format;
use studio_api::domain::storyboard::Aspect;

/// So many tunes are on one page.
const MANY: usize = 12;

/// The captions of this video, and the same video in another language.
#[component]
fn Tongues(/** The language of this one; "" = English. */ told: String) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let busy = RwSignal::new(false);
    let shown = Signal::derive(move || ed.script.with(|s| match s.get("captions") {
        "on" => true,
        "off" => false,
        _ => format(s) == Aspect::Tall,
    }));
    let copy = move |code: &'static str| {
        busy.set(true);
        leptos::task::spawn_local(async move {
            // what is on the page goes into the copy
            let made = match ed.store().await {
                Ok(()) => api::post::<Job>(&ed.url("/retell"), &code).await,
                Err(e) => Err(e),
            };
            match made {
                Ok(j) => {
                    ed.app.jobs.update(|l| if !l.iter().any(|x| x.id == j.id) { l.push(j.clone()) });
                    ed.app.say("I am on it. The copy appears among the videos of the channel; this one stays as it is.");
                }
                Err(e) => ed.app.oops(e),
            }
            busy.try_set(false);
        });
    };
    view! {
        <div class="panel">
            <h3>"Captions and language"</h3>
            <Switch label="Captions: the words stand in the picture while the voice says them" on=shown set=Callback::new(move |v: bool| ed.meta("captions", if v { "on" } else { "off" }.into())) />
            <p class="hint">{format!("This video is told in {}. A copy in another language is a video of its own, with the same pictures.", tongue(&told).name)}</p>
            <div class="chips">
                {TONGUES.iter().filter(|t| t.code != told).map(|t| if ed.app.boot.with_untracked(|b| b.voices.iter().any(|v| speaks(v, t.code))) {
                    view! { <button class="chip" disabled=move || busy.get() on:click=move |_| copy(t.code)>{format!("Make a copy in {}", t.name)}</button> }.into_any()
                } else {
                    view! { <p class="hint">{format!("For a copy in {} the voice is missing. ", t.name)}<a href=Page::Plugs.write()>"Get it under Plug-ins"</a>"."</p> }.into_any()
                }).collect_view()}
            </div>
        </div>
    }
}

#[component]
pub fn Sound(next: Callback<()>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let tunes = StoredValue::new(ed.app.boot.with_untracked(|b| b.tunes.clone()));
    let moods: Vec<String> = tunes.with_value(|t| t.iter().flat_map(|t| t.tags.clone()).collect::<BTreeSet<_>>().into_iter().collect());
    let mood = RwSignal::new(String::new());
    let music = ed.get("music");
    let find = RwSignal::new(String::new());
    // what is used now comes first, but nothing jumps when another one is clicked
    let first = RwSignal::new(music.get_untracked());
    let list = Memo::new(move |_| {
        let (m, q) = (mood.get(), find.get().trim().to_lowercase());
        let mut v = tunes.get_value();
        v.retain(|t| (m.is_empty() || t.tags.contains(&m)) && (q.is_empty() || t.title.to_lowercase().contains(&q) || t.tags.iter().any(|x| x.contains(&q))));
        v.sort_by_key(|t| first.with(|f| t.id != *f));
        v
    });
    let pages = Pages::new(MANY, move || list.with(Vec::len));
    Effect::new(move |_| {
        mood.track();
        find.track();
        pages.first();
    });
    let level = move |k: &'static str| Signal::derive(move || ed.script.with(|s| s.get(k).parse::<f32>().unwrap_or(100.0)));
    let set = move |k: &'static str| Callback::new(move |v: f32| ed.meta(k, if (v - 100.0).abs() < 0.5 { String::new() } else { format!("{v:.0}") }));
    let language = ed.script.with_untracked(|s| s.get("language").to_string());
    // what the plan uses, also when the script leaves it to the channel
    let voice = Signal::derive(move || ed.plan.with(|p| p.board.meta.get("voice").cloned().unwrap_or_default()));
    let speed = Signal::derive(move || ed.plan.with(|p| p.board.meta.get("speed").and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0)));
    view! {
        <div class="panel intro"><h2>"The sound"</h2><p>"All music here is in the public domain (CC0): free for everybody, also in videos that earn money, and nobody has to be named."</p></div>
        <div class="panel">
            <h3>"Voice"</h3>
            <Voices language=language.clone() value=voice pick=Callback::new(move |v| ed.meta("voice", v)) />
            <Slide label="Speed" min=0.8 max=1.4 step=0.02 value=speed set=Callback::new(move |v: f32| ed.meta("speed", format!("{v:.2}"))) />
        </div>
        <Tongues told=language.clone() />
        // the rules for feelings know English words only
        {language.is_empty().then(|| view! { <super::acting::Acting /> })}
        <div class="panel">
            <h3>"Music"</h3>
            <Slide label="Music" min=0.0 max=200.0 step=5.0 unit="%" value=level("music_level") set=set("music_level") />
            <Slide label="Sound effects" min=0.0 max=200.0 step=5.0 unit="%" value=level("sound_level") set=set("sound_level") />
            <Switch label="Quiet sounds of the place: waves, wind, birds, a street" on=Signal::derive(move || ed.get("ambience").get() == "yes") set=Callback::new(move |v: bool| ed.meta("ambience", if v { "yes".into() } else { String::new() })) />
            <div class="find">
                <input type="search" aria-label="Look for music" placeholder="Look for music" prop:value=move || find.get() on:input=move |e| find.set(event_target_value(&e)) />
                <div class="chips">
                    <Chip on=Signal::derive(move || mood.get().is_empty()) pick=Callback::new(move |()| mood.set(String::new()))>"All"</Chip>
                    {moods.into_iter().map(|m| { let (a, b) = (m.clone(), m.clone()); view! { <Chip on=Signal::derive(move || mood.get() == a) pick=Callback::new(move |()| mood.set(b.clone()))>{m}</Chip> }}).collect_view()}
                </div>
            </div>
            <div class="tunes">
                {move || pages.cut(list.get()).into_iter().map(|t| {
                    let (a, b) = (t.id.clone(), t.id.clone());
                    let (url, name) = (format!("/api/music/{}", t.id), t.title.clone());
                    view! {
                        <div class="voice" class:on=move || music.get() == a>
                            <Listen url=url name=name />
                            <button class="pick" aria-pressed={ let t = t.id.clone(); move || (music.get() == t).to_string() } on:click=move |_| ed.meta("music", b.clone())><b>{t.title.clone()}</b><span>{format!("{} \u{00b7} {}", t.tags.join(", "), clock(t.seconds as f32))}</span></button>
                        </div>
                    }
                }).collect_view()}
            </div>
            <Turn pages=pages what="tunes" />
            {move || list.with(Vec::is_empty).then(|| view! { <p class="hint">"No music fits these words."</p> })}
        </div>
        <div class="go"><span class="grow"></span><button class="big" on:click=move |_| next.run(())>"Next: the style"</button></div>
    }
}
