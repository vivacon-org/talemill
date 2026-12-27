//! Choosing the way of telling, how long a video is, and whether it must be true.
use crate::app::app;
use leptos::prelude::*;
use studio_api::domain::kind::Kind;
use studio_api::domain::length::LENGTHS;
use studio_api::domain::truth::{TRUTHS, Truth};

/// The kind with this name, or a told story.
pub fn kind_of(id: &str) -> Kind {
    app().boot.with(|b| b.kinds.iter().find(|k| k.id == id).or(b.kinds.first()).cloned()).unwrap_or_default()
}

/// Ways of telling as pictures. "note" says something about one of them, on its picture.
#[component]
pub fn KindCards(only: Vec<String>, #[prop(into)] value: Signal<String>, pick: Callback<String>, #[prop(optional, into)] note: Option<Callback<String, String>>) -> impl IntoView {
    let app = app();
    let first = value.get_untracked();
    let mut list = app.boot.with_untracked(|b| b.kinds.clone());
    list.retain(|k| only.contains(&k.id));
    // in a row that scrolls, the chosen one must be in sight
    list.sort_by_key(|k| k.id != first);
    view! {
        <div class="styles kinds">
            {list.into_iter().map(|k| {
                let (a, b) = (k.id.clone(), k.id.clone());
                let said = note.map(|n| n.run(k.id.clone())).filter(|n| !n.is_empty());
                view! {
                    <div class="style" class:on=move || value.get() == a>
                        <button class="pick" title=k.about.clone() aria-pressed={ let k = k.id.clone(); move || (value.get() == k).to_string() } on:click=move |_| pick.run(b.clone())>
                            <img loading="lazy" src=format!("/api/kinds/{}/picture", k.id) alt="" />
                            {said.map(|s| view! { <em>{s}</em> })}
                            <b>{k.name}</b>
                            <span>{k.good_for}</span>
                        </button>
                    </div>
                }
            }).collect_view()}
        </div>
    }
}

/// Very short, short or long, and what each is good for.
#[component]
pub fn LengthCards(#[prop(into)] value: Signal<String>, pick: Callback<String>) -> impl IntoView {
    view! {
        <div class="lengths">
            {[1, 0, 2].map(|i| LENGTHS[i]).into_iter().map(|l| view! {
                <button class="length-card" class:on=move || value.get() == l.id aria-pressed=move || (value.get() == l.id).to_string() on:click=move |_| pick.run(l.id.into())>
                    <b>{l.name}</b><span>{l.about}</span><small>{l.good_for}</small>
                </button>
            }).collect_view()}
        </div>
    }
}

/// With a hook, or with a calm beginning.
#[component]
pub fn HookCards(#[prop(into)] calm: Signal<bool>, pick: Callback<bool>) -> impl IntoView {
    let all = [
        (false, "With a hook", "The most dangerous or the strangest moment comes first", "Most people decide in the first ten seconds whether they stay"),
        (true, "Calm beginning", "The story begins at its beginning", "For quiet stories, and for viewers who know the channel"),
    ];
    view! {
        <div class="lengths">
            {all.map(|(c, name, about, why)| view! {
                <button class="length-card" class:on=move || calm.get() == c aria-pressed=move || (calm.get() == c).to_string() on:click=move |_| pick.run(c)>
                    <b>{name}</b><span>{about}</span><small>{why}</small>
                </button>
            }).collect_view()}
        </div>
    }
}

/// Only true, true if something is found, or invented.
#[component]
pub fn TruthCards(#[prop(into)] value: Signal<Truth>, pick: Callback<Truth>) -> impl IntoView {
    view! {
        <div class="lengths">
            {TRUTHS.map(|(t, _, name, about)| view! {
                <button class="length-card" class:on=move || value.get() == t aria-pressed=move || (value.get() == t).to_string() on:click=move |_| pick.run(t)>
                    <b>{name}</b><span>{about}</span>
                    {(t != Truth::Only).then_some(view! { <small>"The description of the video says openly when it is invented."</small> })}
                </button>
            }).collect_view()}
        </div>
    }
}
