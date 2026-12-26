//! Where the video was posted, and how many people watched it.
use super::Ed;
use crate::api;
use crate::parts::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::domain::ledger::{PLACES, place, place_name};
use studio_api::{NewPost, Numbers, Post};

/// The day on the calendar of the user: "2026-12-26".
fn today() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}

/// "12,345 " -> 12345; empty = not known.
fn number(t: &str) -> Result<Option<f64>, String> {
    let t: String = t.chars().filter(|c| !matches!(c, ',' | ' ' | '%')).collect();
    if t.is_empty() { Ok(None) } else { t.parse().map(Some).map_err(|_| format!("'{t}' is not a number")) }
}

/// 12345 -> "12,345"
fn grouped(n: i64) -> String {
    let t = n.unsigned_abs().to_string();
    let mut o = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    if n < 0 { format!("-{o}") } else { o }
}

fn reached(n: &Numbers) -> String {
    let some = |v: Option<i64>, one: &str, many: &str| v.map(|v| format!("{} {}", grouped(v), if v == 1 { one } else { many }));
    let all = [some(n.views, "view", "views"), some(n.likes, "like", "likes"), some(n.followers, "new follower", "new followers"), n.kept.map(|k| format!("{k:.0}% watched"))];
    format!("{} (on {})", all.into_iter().flatten().collect::<Vec<_>>().join(", "), n.day)
}

#[component]
pub fn Posts() -> impl IntoView {
    let ed = expect_context::<Ed>();
    let all = RwSignal::new(Vec::<Post>::new());
    let (at, link) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    // the post whose numbers are being typed in
    let typing = RwSignal::new(None::<u64>);
    let load = move || {
        spawn_local(async move {
            if let Ok(v) = api::get::<Vec<Post>>(&ed.url("/posts")).await {
                all.try_set(v);
            }
        })
    };
    load();
    let add = move |_| {
        let n = NewPost { place: at.get_untracked(), link: link.get_untracked().trim().into(), day: today() };
        spawn_local(async move {
            match api::post::<Vec<Post>>(&ed.url("/posts"), &n).await {
                Ok(v) => {
                    all.try_set(v);
                    at.try_set(String::new());
                    link.try_set(String::new());
                }
                Err(e) => ed.app.oops(e),
            }
        });
    };
    // numbers were typed in by hand and do not come back: ask first
    let sure = RwSignal::new(None::<u64>);
    let remove = move |id: u64| {
        spawn_local(async move {
            match api::delete(&ed.url(&format!("/posts/{id}"))).await {
                Ok(()) => load(),
                Err(e) => ed.app.oops(e),
            }
        })
    };
    let count = Callback::new(move |(id, n): (u64, Numbers)| {
        spawn_local(async move {
            match api::put::<Vec<Post>>(&ed.url(&format!("/posts/{id}")), &n).await {
                Ok(v) => {
                    all.try_set(v);
                    typing.try_set(None);
                }
                Err(e) => ed.app.oops(e),
            }
        })
    });
    let old = ed.get("posted");
    view! {
        <div class="panel posts">
            <h3>"Where did you post it?"</h3>
            <p class="hint">"The studio remembers it together with the look, the music and the way of telling it has today, so that you can compare your videos later."</p>
            <ul>
                {move || all.get().into_iter().map(|p| {
                    let (id, name, counted) = (p.id, place_name(&p.platform, &p.aspect), p.numbers.is_some());
                    view! {
                        <li>
                            <div class="row tight">
                                <b>{name}</b>
                                <small>{format!("since {}", p.posted_on)}</small>
                                {(!p.link.is_empty()).then(|| view! { <a class="quiet" href=p.link.clone() target="_blank" rel="noreferrer">"Open"</a> })}
                                <button class="quiet" on:click=move |_| typing.update(|t| *t = if *t == Some(id) { None } else { Some(id) })>"Type in the numbers"</button>
                                <button class="quiet danger" on:click=move |_| if counted { sure.set(Some(id)) } else { remove(id) }>"Remove"</button>
                            </div>
                            {p.numbers.as_ref().map(|n| view! { <p>{reached(n)}</p> })}
                            {move || (typing.get() == Some(id)).then(|| view! { <Count id=id set=count /> })}
                        </li>
                    }
                }).collect_view()}
            </ul>
            <Chips options=&PLACES value=at pick=Callback::new(move |v: String| at.set(v)) />
            {move || place(&at.get()).map(|_| view! {
                <div class="row">
                    <Line label="Address of the video, if you have it" hint="https://" value=link set=Callback::new(move |v: String| link.set(v)) />
                    <button class="second" on:click=add>"I posted it"</button>
                </div>
            })}
            {move || sure.get().map(|id| view! {
                <Sure title="Remove this post?" text="All its numbers go with it. They do not come back." yes="Remove it" close=Callback::new(move |()| sure.set(None)) act=Callback::new(move |()| remove(id)) />
            })}
            // from before the studio remembered places
            {move || (!old.get().is_empty()).then(|| view! { <Switch label="I posted this video" on=true set=Callback::new(move |v: bool| if !v { ed.meta("posted", String::new()) }) /> })}
        </div>
    }
}

/// The numbers of today, as the platform shows them.
#[component]
fn Count(id: u64, set: Callback<(u64, Numbers)>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let fields = [("Views", RwSignal::new(String::new())), ("Likes", RwSignal::new(String::new())), ("New followers", RwSignal::new(String::new())), ("Watched, in %", RwSignal::new(String::new()))];
    let save = move |_| {
        let n: Result<Vec<Option<f64>>, String> = fields.iter().map(|f| number(&f.1.get_untracked())).collect();
        match n {
            Ok(n) => {
                let whole = |i: usize| n[i].map(|v| v as i64);
                set.run((id, Numbers { day: today(), views: whole(0), likes: whole(1), followers: whole(2), kept: n[3].map(|v| v as f32), ..Default::default() }));
            }
            Err(e) => ed.app.oops(e),
        }
    };
    view! {
        <div class="row count">
            {fields.into_iter().map(|(name, v)| view! { <Line label=name value=v set=Callback::new(move |t: String| v.set(t)) /> }).collect_view()}
            <button class="second" on:click=save>"Save"</button>
        </div>
    }
}
