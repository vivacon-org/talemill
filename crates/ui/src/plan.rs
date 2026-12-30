//! Planning a video before a word is written: what is true, how it opens, in which
//! order it goes. Everything can be done by hand; the writer only proposes.
use crate::api;
use crate::app::app;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::Order;
use studio_api::domain::plan::{Sheet, Thoughts, Wish};
use studio_api::domain::truth::Truth;

/// Enter in a line adds what is written there.
#[component]
fn Add(hint: &'static str, add: Callback<String>) -> impl IntoView {
    let text = RwSignal::new(String::new());
    let done = move || {
        let t = text.get_untracked().trim().to_string();
        if !t.is_empty() {
            add.run(t);
            text.set(String::new());
        }
    };
    view! {
        <div class="add">
            <input type="text" placeholder=hint prop:value=move || text.get() on:input=move |e| text.set(event_target_value(&e))
                on:keydown=move |e| if e.key() == "Enter" { e.prevent_default(); done() } />
            <button class="second" on:click=move |_| done()>"Add"</button>
        </div>
    }
}

#[component]
pub fn PlanBox(channel: String, kind: String, idea: RwSignal<String>, wish: RwSignal<Wish>, #[prop(into)] fun: Signal<bool>, truth: Truth) -> impl IntoView {
    let app = app();
    let id = StoredValue::new(channel);
    let sheet = RwSignal::new(Sheet::default());
    let thoughts = RwSignal::new(Thoughts::default());
    let looking = RwSignal::new(false);
    let thinking = RwSignal::new(false);
    // the idea these facts belong to
    let about = RwSignal::new(String::new());
    let kind = StoredValue::new(kind);
    let order = move || Order { channel: id.get_value(), kind: kind.get_value(), idea: idea.get_untracked(), wish: wish.get_untracked(), truth, ..Default::default() };
    let look = move || {
        let o = order();
        about.set(o.idea.clone());
        if o.idea.trim().is_empty() || fun.get_untracked() {
            return;
        }
        looking.set(true);
        spawn_local(async move {
            match api::post::<Sheet>("/api/plan/facts", &o).await {
                Ok(s) => {
                    wish.try_update(|w| {
                        w.pages = s.pages.iter().map(|p| p.0.clone()).collect();
                        w.facts = s.facts.iter().filter(|f| f.strong).map(|f| f.text.clone()).collect();
                    });
                    sheet.try_set(s);
                }
                Err(e) => app.oops(e),
            }
            looking.try_set(false);
        });
    };
    look();
    let think = move |_| {
        thinking.set(true);
        let o = order();
        spawn_local(async move {
            match api::post::<Thoughts>("/api/plan/think", &o).await {
                Ok(t) => {
                    wish.try_update(|w| {
                        if w.opening.trim().is_empty() {
                            w.opening = t.openings.first().cloned().unwrap_or_default();
                        }
                        if w.points.is_empty() {
                            w.points.clone_from(&t.points);
                        }
                    });
                    thoughts.try_set(t);
                }
                Err(e) => app.oops(e),
            }
            thinking.try_set(false);
        });
    };
    let flip = move |f: String| {
        let all = sheet.get_untracked().facts;
        wish.update(|w| {
            if w.facts.contains(&f) { w.facts.retain(|x| *x != f) } else { w.facts.push(f) }
            // always in the order of the article
            w.facts.sort_by_key(|x| all.iter().position(|a| a.text == *x));
        });
    };
    let swap = move |i: usize, j: usize| wish.update(|w| if i.max(j) < w.points.len() { w.points.swap(i, j) });
    let writer = app.boot.with_untracked(|b| b.writer);
    view! {
        <div class="plan">
            {move || (!fun.get()).then(|| view! {
                <section>
                    <h3><i>"1"</i>"What is true"</h3>
                    <p class="hint">"Tick what the video must tell. The best ones are ticked already."</p>
                    {move || looking.get().then(|| view! { <p class="busy">"Reading what is known about it\u{2026}"</p> })}
                    {move || (truth == Truth::Found && !looking.get() && sheet.with(|s| s.pages.is_empty()) && !about.with(String::is_empty)).then(|| view! { <p class="hint">"I found nothing about it. That is fine: I will invent the story, and the description of the video will say so."</p> })}
                    <div class="facts">
                        {move || sheet.get().facts.into_iter().map(|f| {
                            let (a, b) = (f.text.clone(), f.text.clone());
                            view! { <label class="fact"><input type="checkbox" prop:checked=move || wish.with(|w| w.facts.contains(&a)) on:change=move |_| flip(b.clone()) /><span>{f.text}</span></label> }
                        }).collect_view()}
                        {move || wish.with(|w| w.own.clone()).into_iter().enumerate().map(|(i, t)| view! {
                            <div class="fact own"><b>"You"</b><span>{t}</span><button class="round" title="Remove" on:click=move |_| wish.update(|w| drop(w.own.remove(i)))>"\u{2715}"</button></div>
                        }).collect_view()}
                    </div>
                    <Add hint="Something you know yourself. Nobody checks it, so be sure." add=Callback::new(move |t| wish.update(|w| w.own.push(t))) />
                    <div class="from">
                        {move || sheet.get().pages.into_iter().map(|(n, url)| view! { <a href=url target="_blank" rel="noreferrer">{n}</a> }).collect_view()}
                        {move || (idea.get() != about.get() && !looking.get()).then(|| view! { <button class="quiet" on:click=move |_| look()>"The idea changed: look again"</button> })}
                    </div>
                </section>
            })}
            <section>
                <h3><i>{move || if fun.get() { "1" } else { "2" }}</i>"The first sentence"</h3>
                <p class="hint">"People decide here if they stay. Choose one, change it, or write your own."</p>
                <input type="text" class="opening" placeholder="For example: A dog found the World Cup." prop:value=move || wish.with(|w| w.opening.clone()) on:input=move |e| wish.update(|w| w.opening = event_target_value(&e)) />
                <div class="openings">
                    {move || thoughts.get().openings.into_iter().map(|o| { let (a, b) = (o.clone(), o.clone()); view! {
                        <button class="slip" class:on=move || wish.with(|w| w.opening == a) on:click=move |_| wish.update(|w| w.opening.clone_from(&b))>{o}</button>
                    }}).collect_view()}
                </div>
                {writer.then(|| view! {
                    <div class="go"><button class="second" disabled=move || thinking.get() || looking.get() on:click=think>
                        {move || if thinking.get() { "Thinking\u{2026} this takes a moment" } else if thoughts.with(|t| t.openings.is_empty()) { "Propose first sentences and an order" } else { "Propose others" }}
                    </button></div>
                })}
            </section>
            <section>
                <h3><i>{move || if fun.get() { "2" } else { "3" }}</i>"The order"</h3>
                <p class="hint">"One line for each step of the story. Leave it empty and the writer decides."</p>
                <ol class="points">
                    {move || { let n = wish.with(|w| w.points.len()); wish.with(|w| w.points.clone()).into_iter().enumerate().map(|(i, p)| view! {
                        <li>
                            <input type="text" prop:value=p on:change=move |e| wish.update(|w| if let Some(x) = w.points.get_mut(i) { *x = event_target_value(&e) }) />
                            <button class="round" title="Earlier" disabled=i == 0 on:click=move |_| swap(i, i.wrapping_sub(1))>"\u{2191}"</button>
                            <button class="round" title="Later" disabled=i + 1 == n on:click=move |_| swap(i, i + 1)>"\u{2193}"</button>
                            <button class="round" title="Remove" on:click=move |_| wish.update(|w| drop(w.points.remove(i)))>"\u{2715}"</button>
                        </li>
                    }).collect_view() }}
                </ol>
                <Add hint="Add a step" add=Callback::new(move |t| wish.update(|w| w.points.push(t))) />
                {move || (!fun.get() && wish.with(|w| w.points.is_empty() && !w.facts.is_empty())).then(|| view! {
                    <div class="go"><button class="quiet" on:click=move |_| wish.update(|w| w.points.clone_from(&w.facts))>"Use my facts as the steps"</button></div>
                })}
                {move || thoughts.with(|t| !t.points.is_empty() && wish.with(|w| w.points != t.points)).then(|| view! {
                    <div class="go"><button class="quiet" on:click=move |_| wish.update(|w| w.points = thoughts.get_untracked().points)>"Use the proposed order"</button></div>
                })}
            </section>
        </div>
    }
}

/// A chapter of a long video that can be chosen.
#[derive(Clone, PartialEq)]
struct Choice {
    name: String,
    why: String,
    on: bool,
}

/// Planning a long video of several stories: which ones are in it, and in which order.
#[component]
pub fn ChapterBox(channel: String, kind: String, idea: RwSignal<String>, wish: RwSignal<Wish>, #[prop(into)] fun: Signal<bool>, truth: Truth) -> impl IntoView {
    let app = app();
    let (id, kind) = (StoredValue::new(channel), StoredValue::new(kind));
    let list = RwSignal::new(Vec::<Choice>::new());
    let looking = RwSignal::new(false);
    let line = |c: &Choice| if c.why.is_empty() { c.name.clone() } else { format!("{} | {}", c.name, c.why) };
    // what is ticked goes into the order
    let keep = move || {
        let points = list.with_untracked(|l| l.iter().filter(|c| c.on).map(line).collect());
        wish.try_set(Wish { points, ..Default::default() });
    };
    let change = move |f: &dyn Fn(&mut Vec<Choice>)| {
        list.update(|l| f(l));
        keep();
    };
    let look = move || {
        // everything on the list is taken, ticked or not
        let points = list.with_untracked(|l| l.iter().map(line).collect());
        let o = Order { channel: id.get_value(), kind: kind.get_value(), idea: idea.get_untracked(), length: "long".into(), wish: Wish { points, ..Default::default() }, truth, ..Default::default() };
        if o.idea.trim().is_empty() {
            return;
        }
        looking.set(true);
        spawn_local(async move {
            match api::post::<Vec<(String, String)>>("/api/plan/chapters", &o).await {
                Ok(new) => {
                    // the first proposals are ticked, seven make about ten minutes
                    let first = list.try_with_untracked(Vec::is_empty).unwrap_or(true);
                    list.try_update(|l| l.extend(new.into_iter().enumerate().map(|(i, (name, why))| Choice { name, why, on: first && i < 7 })));
                    if list.try_with_untracked(|_| ()).is_some() {
                        keep();
                    }
                }
                Err(e) => app.oops(e),
            }
            looking.try_set(false);
        });
    };
    look();
    // a short video must not get these as its steps
    on_cleanup(move || {
        wish.try_set(Wish::default());
    });
    let chosen = move || list.with(|l| l.iter().filter(|c| c.on).count());
    view! {
        <div class="plan">
            <section>
                <h3><i>"1"</i>"The stories"</h3>
                <p class="hint">{move || if truth == Truth::Invented { "Every chapter is a part of one invented story, with the same people. Tick what you like and put it in order." } else if fun.get() { "Every chapter is a small scene that also works alone. Tick what you like and put it in order." } else { "Every one is a true story of its own about your theme. Together they are one video. Tick what you like and put it in order." }}</p>
                {move || looking.get().then(|| view! { <p class="busy">"Looking for stories\u{2026} this takes a moment"</p> })}
                <div class="chapters">
                    {move || { let n = list.with(Vec::len); list.get().into_iter().enumerate().map(|(i, c)| view! {
                        <div class="chapter" class:on=c.on>
                            <label><input type="checkbox" prop:checked=c.on on:change=move |_| change(&|l| l[i].on = !l[i].on) /><span><b>{c.name}</b>{(!c.why.is_empty()).then(|| view! { <small>{c.why}</small> })}</span></label>
                            <button class="round" title="Earlier" disabled=i == 0 on:click=move |_| change(&|l| l.swap(i, i.wrapping_sub(1)))>"\u{2191}"</button>
                            <button class="round" title="Later" disabled=i + 1 == n on:click=move |_| change(&|l| l.swap(i, i + 1))>"\u{2193}"</button>
                        </div>
                    }).collect_view() }}
                </div>
                <Add hint="Add a story of your own, for example: The Great Stink" add=Callback::new(move |t: String| change(&|l| l.push(Choice { name: t.replace('|', ","), why: String::new(), on: true }))) />
                <p class="hint sum">{move || match chosen() {
                    n if n < 3 => format!("{n} chosen. A long video needs 3 or more."),
                    n => format!("{n} chosen, about {:.0} minutes. YouTube can show ads in the middle from 8 minutes on.", n as f32 * 1.3 + 0.4),
                }}</p>
                <div class="go"><button class="second" disabled=move || looking.get() on:click=move |_| look()>{move || if looking.get() { "Thinking\u{2026}" } else { "Propose more" }}</button></div>
            </section>
        </div>
    }
}
