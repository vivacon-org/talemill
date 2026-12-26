//! Settings of a channel; also the form for a new one.
use crate::api;
use crate::app::{Page, app, portrait};
use crate::home::Formats;
use crate::parts::*;
use crate::kinds::KindCards;
use crate::settings::{absent, put_away, renew};
use crate::styles::StyleCards;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::BTreeSet;
use studio_api::domain::catalog::{Named, name_of};
use studio_api::What;
use studio_api::domain::channel::Channel;

const COLORS: [Named; 10] = [
    ("ffc93c", "Yellow"), ("f28c38", "Orange"), ("e4483b", "Red"), ("e86a92", "Pink"), ("9b6bd3", "Purple"), ("4b6bff", "Blue"), ("3fa7d6", "Light blue"), ("2a9d8f", "Teal"), ("6aa84f", "Green"), ("8a7f73", "Grey"),
];

#[component]
pub fn Settings(id: Option<String>) -> impl IntoView {
    let app = app();
    let new = id.is_none();
    let known = app.boot.with_untracked(|b| b.channels.iter().find(|c| Some(&c.id) == id.as_ref()).cloned());
    if let (None, Some(id)) = (&known, &id) {
        return absent(app, id);
    }
    app.title(&known.as_ref().map_or("New channel".to_string(), |c| format!("Settings of {}", c.name)));
    let mut ways = app.boot.with_untracked(|b| b.free.clone());
    if new && ways.is_empty() {
        return view! { <Empty title="Every way of telling has its channel" text="Two channels that tell in the same way would look alike. Change a channel, or delete one for good in the settings: then its way is free." button="Open the settings" act=Callback::new(move |()| app.go(Page::Space(What::Channels, false))) /> }.into_any();
    }
    let first = known.unwrap_or_else(|| Channel { name: String::new(), kind: ways[0].clone(), ..Default::default() });
    ways.push(first.kind.clone());
    let c = RwSignal::new(first.clone());
    let formats = RwSignal::new(first.formats.clone());
    let start = StoredValue::new(first.clone());
    let changed = Memo::new(move |_| start.with_value(|s| c.with(|c| c != s) || formats.with(|f| *f != s.formats)));
    Effect::new(move |_| app.unsaved.set(changed.get()));
    on_cleanup(move || app.unsaved.set(false));
    let saving = RwSignal::new(false);
    let nameless = move || c.with(|c| c.name.trim().is_empty());
    let text = move |f: fn(&Channel) -> &String| Signal::derive(move || c.with(|c| f(c).clone()));
    let set = move |f: fn(&mut Channel) -> &mut String| Callback::new(move |v: String| c.update(|c| *f(c) = v.trim().to_string()));
    let save = move |_| {
        let mut v = c.get_untracked();
        v.formats = formats.get_untracked();
        saving.set(true);
        spawn_local(async move {
            match api::put::<Channel>("/api/channels", &v).await {
                Ok(c) => {
                    // also the order of the channels and the free ways are different now
                    renew(app).await;
                    app.say(if new { "Your channel is ready." } else { "Saved." });
                    app.go_now(Page::Home(c.id));
                }
                Err(e) => app.oops(e),
            }
            saving.try_set(false);
        });
    };
    let archive = move |_| {
        if changed.get_untracked() {
            app.oops("Save your changes first, or take them back.");
        } else {
            let (id, name) = start.with_value(|c| (c.id.clone(), c.name.clone()));
            put_away(app, What::Channels, id, name, true);
        }
    };
    let moods: Vec<String> = app.boot.with_untracked(|b| b.tunes.iter().flat_map(|t| t.tags.clone()).collect::<BTreeSet<_>>().into_iter().collect());
    let faces: Vec<String> = app.boot.with_untracked(|b| b.cast.keys().cloned().collect());
    view! {
        <div class="settings">
            <header class="top">
                <h1>{if new { "A new channel" } else { "Channel settings" }}</h1>
                <p>"Every channel has its own videos, look, voice and way of talking. You can change all of this later."</p>
                {(!new).then(|| view! { <button class="second" on:click=archive>"Move to the archive"</button> })}
            </header>
            <div class="cols">
                <section class="panel">
                    <h2>"What is it?"</h2>
                    <Line label="Name" value=text(|c| &c.name) set=set(|c| &mut c.name) hint="Weird Little History" />
                    <Area label="What is it about? The writer reads this." value=text(|c| &c.about) set=set(|c| &mut c.about) hint="Short, true and funny stories from history." />
                    <Area label="How does it talk?" value=text(|c| &c.tone) set=set(|c| &mut c.tone) />
                    <Area label="Kinds of stories, one per line. Used to find ideas." rows=4 value=Signal::derive(move || c.with(|c| c.topics.join("\n"))) set=Callback::new(move |v: String| c.update(|c| c.topics = v.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect())) />
                    <Line label="Handle" value=text(|c| &c.handle) set=set(|c| &mut c.handle) hint="@weirdlittlehistory" />
                    <Switch label="Show the handle in the corner of every video" on=Signal::derive(move || c.with(|c| c.show_handle)) set=Callback::new(move |v| c.update(|c| c.show_handle = v)) />
                    <Area label="Text at the end of every description" value=text(|c| &c.footer) set=set(|c| &mut c.footer) hint="New video every Tuesday." />
                    <Line label="Tags for every video" value=text(|c| &c.tags) set=set(|c| &mut c.tags) hint="history, funny, facts" />
                </section>
                <section class="panel">
                    <h2>"Its face and colour"</h2>
                    <div class="faces">
                        {faces.into_iter().map(|f| { let (a, b) = (f.clone(), f.clone()); view! {
                            <button class="mini" class:on=move || c.with(|c| c.face == a) title=name_of(&f) on:click=move |_| c.update(|c| c.face = b.clone())><img loading="lazy" src=portrait(&f, "", "sticker", 160) alt=name_of(&f) /></button>
                        }}).collect_view()}
                    </div>
                    <div class="swatches">
                        {COLORS.iter().map(|(x, name)| view! { <button style:background=format!("#{x}") class:on=move || c.with(|c| c.color == *x) title=*name on:click=move |_| c.update(|c| c.color = x.to_string())></button> }).collect_view()}
                        <label class="own" class:on=move || c.with(|c| !COLORS.iter().any(|x| x.0 == c.color)) title="Any other colour">
                            <input type="color" aria-label="Any other colour" prop:value=move || c.with(|c| format!("#{}", c.color)) on:input=move |e| c.update(|c| c.color = event_target_value(&e).trim_start_matches('#').to_string()) />
                        </label>
                    </div>
                    <h2>"How new videos start"</h2>
                    <div class="label">"Way of telling: every way has one channel, so only the free ones are here"</div>
                    <KindCards only=ways value=Signal::derive(move || c.with(|c| c.kind.clone())) pick=Callback::new(move |k| c.update(|c| c.kind = k)) />
                    <div class="label">"Style"</div>
                    <StyleCards value=Signal::derive(move || c.with(|c| c.style.clone())) pick=Callback::new(move |s| c.update(|c| c.style = s)) />
                    <div class="label">"Other looks: they take turns with the style above, so that the videos do not look alike"</div>
                    <div class="chips">
                        {app.boot.with_untracked(|b| b.styles.iter().filter(|s| !b.archive.has(What::Styles, &s.id)).cloned().collect::<Vec<_>>()).into_iter().map(|s| { let (a, b, own) = (s.id.clone(), s.id.clone(), s.id.clone()); view! {
                            <Chip about=s.about.clone() on=Signal::derive(move || c.with(|c| c.looks.contains(&a))) off=Signal::derive(move || c.with(|c| c.style == own))
                                pick=Callback::new(move |()| c.update(|c| if c.looks.contains(&b) { c.looks.retain(|x| *x != b) } else { c.looks.push(b.clone()) }))>{s.name.clone()}</Chip>
                        }}).collect_view()}
                    </div>
                    <div class="label">"Voice"</div>
                    <Voices value=Signal::derive(move || c.with(|c| c.voice.clone())) pick=Callback::new(move |v| c.update(|c| c.voice = v)) />
                    <Slide label="Speed" min=0.8 max=1.4 step=0.02 value=Signal::derive(move || c.with(|c| c.speed)) set=Callback::new(move |v| c.update(|c| c.speed = v)) />
                    <div class="label">"Music that fits (nothing chosen means any)"</div>
                    <div class="chips">
                        {moods.into_iter().map(|m| { let (a, b) = (m.clone(), m.clone()); view! {
                            <Chip on=Signal::derive(move || c.with(|c| c.music.contains(&a))) pick=Callback::new(move |()| c.update(|c| if c.music.contains(&b) { c.music.retain(|x| *x != b) } else { c.music.push(b.clone()) }))>{m.clone()}</Chip>
                        }}).collect_view()}
                    </div>
                    <Formats value=formats />
                    <p class="label">"Subtitles for every new video"</p>
                    <div class="chips">
                        {studio_api::domain::subtitle::LANGUAGES.iter().map(|l| view! {
                            <Chip about=l.english on=Signal::derive(move || c.with(|c| c.subtitles.iter().any(|x| x == l.code))) pick=Callback::new(move |()| c.update(|c| {
                                if c.subtitles.iter().any(|x| x == l.code) { c.subtitles.retain(|x| x != l.code) } else { c.subtitles.push(l.code.into()) }
                            }))>{l.name}</Chip>
                        }).collect_view()}
                    </div>
                </section>
            </div>
            <div class="go sticky">
                <button class="big" disabled=move || saving.get() || !changed.get() || nameless() on:click=save>{move || if saving.get() { "Saving\u{2026}" } else if new { "Create the channel" } else { "Save" }}</button>
                {move || (changed.get() && !new).then(|| view! { <button class="second" on:click=move |_| { let s = start.get_value(); formats.set(s.formats.clone()); c.set(s) }>"Take the changes back"</button> })}
                <span class="hint" role="status">{move || match (nameless(), new, changed.get()) {
                    (true, ..) => "Give the channel a name first.",
                    (_, true, _) => "",
                    (_, _, true) => "You changed something. It is not saved yet.",
                    _ => "Everything is saved.",
                }}</span>
            </div>
        </div>
    }
    .into_any()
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
                        <button class="pick" aria-pressed={ let v = v.id.clone(); move || (value.get() == v).to_string() } on:click=move |_| pick.run(b.clone())><b>{v.title}</b><span>{v.about}</span></button>
                    </div>
                }
            }).collect_view()}
        </div>
    }
}
