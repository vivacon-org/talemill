//! Settings of a channel; also the form for a new one.
use crate::api;
use crate::app::{Page, app, portrait};
use crate::home::Formats;
use crate::parts::*;
use crate::kinds::KindCards;
use crate::styles::StyleCards;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::BTreeSet;
use studio_api::domain::channel::Channel;

const COLORS: [&str; 10] = ["ffc93c", "f28c38", "e4483b", "e86a92", "9b6bd3", "4b6bff", "3fa7d6", "2a9d8f", "6aa84f", "8a7f73"];

#[component]
pub fn Settings(id: Option<String>) -> impl IntoView {
    let app = app();
    let new = id.is_none();
    let first = app.boot.with_untracked(|b| b.channels.iter().find(|c| Some(&c.id) == id.as_ref()).cloned()).unwrap_or_else(|| Channel { name: String::new(), ..Default::default() });
    let c = RwSignal::new(first.clone());
    let formats = RwSignal::new(first.formats.clone());
    let saving = RwSignal::new(false);
    let text = move |f: fn(&Channel) -> &String| Signal::derive(move || c.with(|c| f(c).clone()));
    let set = move |f: fn(&mut Channel) -> &mut String| Callback::new(move |v: String| c.update(|c| *f(c) = v.trim().to_string()));
    let save = move |_| {
        let mut v = c.get_untracked();
        v.formats = formats.get_untracked();
        saving.set(true);
        spawn_local(async move {
            match api::put::<Channel>("/api/channels", &v).await {
                Ok(c) => {
                    app.boot.update(|b| {
                        b.channels.retain(|x| x.id != c.id);
                        b.channels.push(c.clone());
                        b.channels.sort_by_key(|c| c.name.to_lowercase());
                    });
                    app.say(if new { "Your channel is ready." } else { "Saved." });
                    app.go(Page::Home(c.id));
                }
                Err(e) => app.oops(e),
            }
            saving.set(false);
        });
    };
    let moods: Vec<String> = app.boot.with_untracked(|b| b.tunes.iter().flat_map(|t| t.tags.clone()).collect::<BTreeSet<_>>().into_iter().collect());
    let faces: Vec<String> = app.boot.with_untracked(|b| b.cast.keys().cloned().collect());
    view! {
        <div class="settings">
            <header class="top"><h1>{if new { "A new channel" } else { "Channel settings" }}</h1><p>"Every channel has its own videos, look, voice and way of talking. You can change all of this later."</p></header>
            <div class="cols">
                <section class="panel">
                    <h3>"What is it?"</h3>
                    <Line label="Name" value=text(|c| &c.name) set=set(|c| &mut c.name) hint="Weird Little History" />
                    <Area label="What is it about? The writer reads this." value=text(|c| &c.about) set=set(|c| &mut c.about) hint="Short, true and funny stories from history." />
                    <Area label="How does it talk?" value=text(|c| &c.tone) set=set(|c| &mut c.tone) />
                    <Area label="Kinds of stories, one per line. Used to find ideas." rows=4 value=Signal::derive(move || c.with(|c| c.topics.join("\n"))) set=Callback::new(move |v: String| c.update(|c| c.topics = v.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect())) />
                    <Area label="Topics to click on the first page, one per line" rows=4 value=Signal::derive(move || c.with(|c| c.starters.join("\n"))) set=Callback::new(move |v: String| c.update(|c| c.starters = v.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect())) />
                    <Line label="Handle" value=text(|c| &c.handle) set=set(|c| &mut c.handle) hint="@weirdlittlehistory" />
                    <Switch label="Show the handle in the corner of every video" on=Signal::derive(move || c.with(|c| c.show_handle)) set=Callback::new(move |v| c.update(|c| c.show_handle = v)) />
                    <Area label="Text at the end of every description" value=text(|c| &c.footer) set=set(|c| &mut c.footer) hint="New video every Tuesday." />
                    <Line label="Tags for every video" value=text(|c| &c.tags) set=set(|c| &mut c.tags) hint="history, funny, facts" />
                </section>
                <section class="panel">
                    <h3>"Its face"</h3>
                    <div class="faces">
                        {faces.into_iter().map(|f| { let (a, b) = (f.clone(), f.clone()); view! {
                            <button class="mini" class:on=move || c.with(|c| c.face == a) title=f.clone() on:click=move |_| c.update(|c| c.face = b.clone())><img loading="lazy" src=portrait(&f, "", "sticker", 160) alt=f.clone() /></button>
                        }}).collect_view()}
                    </div>
                    <div class="swatches">
                        {COLORS.iter().map(|x| view! { <button style:background=format!("#{x}") class:on=move || c.with(|c| c.color == *x) title=*x on:click=move |_| c.update(|c| c.color = x.to_string())></button> }).collect_view()}
                    </div>
                    <h3>"How new videos start"</h3>
                    <div class="label">"Kind of video"</div>
                    <KindCards value=Signal::derive(move || c.with(|c| c.kind.clone())) pick=Callback::new(move |k| c.update(|c| c.kind = k)) />
                    <div class="label">"Style"</div>
                    <StyleCards value=Signal::derive(move || c.with(|c| c.style.clone())) pick=Callback::new(move |s| c.update(|c| c.style = s)) />
                    <div class="label">"Other looks: they take turns with the style above, so that the videos do not look alike"</div>
                    <div class="chips">
                        {app.boot.with_untracked(|b| b.styles.clone()).into_iter().map(|s| { let (a, b, own) = (s.id.clone(), s.id.clone(), s.id.clone()); view! {
                            <button class="chip" title=s.about.clone() class:on=move || c.with(|c| c.looks.contains(&a)) disabled=move || c.with(|c| c.style == own)
                                on:click=move |_| c.update(|c| if c.looks.contains(&b) { c.looks.retain(|x| *x != b) } else { c.looks.push(b.clone()) })>{s.name.clone()}</button>
                        }}).collect_view()}
                    </div>
                    <div class="label">"Voice"</div>
                    <Voices value=Signal::derive(move || c.with(|c| c.voice.clone())) pick=Callback::new(move |v| c.update(|c| c.voice = v)) />
                    <Slide label="Speed" min=0.8 max=1.4 step=0.02 value=Signal::derive(move || c.with(|c| c.speed)) set=Callback::new(move |v| c.update(|c| c.speed = v)) />
                    <div class="label">"Music that fits (nothing chosen means any)"</div>
                    <div class="chips">
                        {moods.into_iter().map(|m| { let (a, b) = (m.clone(), m.clone()); view! {
                            <button class="chip" class:on=move || c.with(|c| c.music.contains(&a)) on:click=move |_| c.update(|c| if c.music.contains(&b) { c.music.retain(|x| *x != b) } else { c.music.push(b.clone()) })>{m.clone()}</button>
                        }}).collect_view()}
                    </div>
                    <Formats value=formats />
                    <p class="label">"Subtitles for every new video"</p>
                    <div class="chips">
                        {studio_api::domain::subtitle::LANGUAGES.iter().map(|l| view! {
                            <button class="chip" title=l.english class:on=move || c.with(|c| c.subtitles.iter().any(|x| x == l.code)) on:click=move |_| c.update(|c| {
                                if c.subtitles.iter().any(|x| x == l.code) { c.subtitles.retain(|x| x != l.code) } else { c.subtitles.push(l.code.into()) }
                            })>{l.name}</button>
                        }).collect_view()}
                    </div>
                </section>
            </div>
            <div class="go sticky"><button class="big" disabled=move || saving.get() on:click=save>{if new { "Create the channel" } else { "Save" }}</button></div>
        </div>
    }
}

/// Voices to listen to and choose from.
#[component]
pub fn Voices(#[prop(into)] value: Signal<String>, pick: Callback<String>) -> impl IntoView {
    let app = app();
    let voices = app.boot.with_untracked(|b| b.voices.clone());
    view! {
        <div class="voices">
            {voices.into_iter().map(|v| {
                let (a, b) = (v.id.clone(), v.id.clone());
                let url = StoredValue::new(format!("/api/voice/{}", v.id));
                view! {
                    <div class="voice" class:on=move || value.get() == a>
                        <button class="round" title="Listen" on:click=move |_| app.hear(url.get_value())>{move || if app.hearing.get() == url.get_value() { "\u{25a0}" } else { "\u{25b6}" }}</button>
                        <button class="pick" on:click=move |_| pick.run(b.clone())><b>{v.title}</b><span>{v.about}</span></button>
                    </div>
                }
            }).collect_view()}
        </div>
    }
}
