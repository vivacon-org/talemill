//! The topics that wait for a channel. Everybody in the team sees the same list, with the spirit
//! in which each of them should be told.
use crate::api;
use crate::app::{Page, Step, app};
use crate::kinds::kind_of;
use crate::learn::Learn;
use crate::parts::{Find, Pages, Switch, Turn};
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::Topic;
use studio_api::domain::channel::Channel;
use studio_api::domain::truth::Truth;

/// So many are on one page: two rows on a big screen.
const FEW: usize = 8;

/// Where a topic comes from, in words.
fn from(t: &Topic) -> String {
    let who = match t.origin.as_str() {
        "" | "studio" => String::new(),
        "found" => "found by the writer".into(),
        "team" => "from the team".into(),
        "research" => "from research".into(),
        "learned" => "learned from a video".into(),
        channel => format!("from {channel}"),
    };
    let who = match (t.invented, who.is_empty()) {
        (false, _) => who,
        (true, true) => "invented".into(),
        (true, false) => format!("invented, {who}"),
    };
    match (who.is_empty(), t.country.is_empty()) {
        (_, true) => who,
        (true, false) => format!("for {}", t.country),
        (false, false) => format!("{who}, for {}", t.country),
    }
}

#[component]
pub fn Topics(channel: Channel, /** The way of telling of the next video. */ way: RwSignal<String>, truth: RwSignal<Truth>, pick: Callback<Topic>) -> impl IntoView {
    let app = app();
    let list = RwSignal::new(None::<Vec<Topic>>);
    let (busy, adding, learning) = (RwSignal::new(false), RwSignal::new(false), RwSignal::new(false));
    let look = RwSignal::new(String::new());
    let (id, usual) = (StoredValue::new(channel.id.clone()), StoredValue::new(channel.kind.clone()));
    // every way of telling has its own list
    let url = move || format!("/api/channels/{}/topics?kind={}", id.get_value(), way.get());
    let load = move || {
        // read it now: the page may be gone when the question is sent
        let url = url();
        spawn_local(async move {
            match api::get::<Vec<Topic>>(&url).await {
                Ok(v) => drop(list.try_set(Some(v))),
                Err(e) => app.oops(e),
            }
        })
    };
    // a video that is ordered takes its topic off the list
    Effect::new(move |_| {
        app.news();
        load();
    });
    let invented = move || truth.get() == Truth::Invented;
    let find = move |_| {
        busy.set(true);
        let url = format!("{}{}", untrack(url), if truth.get_untracked() == Truth::Invented { "&truth=invented" } else { "" });
        spawn_local(async move {
            match api::post::<Vec<Topic>>(&url, &()).await {
                Ok(v) => drop(list.try_set(Some(v))),
                Err(e) => app.oops(e),
            }
            busy.try_set(false);
        });
    };
    let drop_it = Callback::new(move |t: Topic| {
        spawn_local(async move {
            match api::delete(&format!("/api/topics/{}", t.id)).await {
                Ok(()) => {
                    list.try_update(|l| l.iter_mut().for_each(|l| l.retain(|x| x.id != t.id)));
                    app.offer(format!("\u{201c}{}\u{201d} is off the list.", t.topic), "Undo", move || {
                        spawn_local(async move {
                            match api::post::<()>(&format!("/api/topics/{}", t.id), &()).await {
                                Ok(()) => app.fresh.update(|f| *f += 1),
                                Err(e) => app.oops(e),
                            }
                        });
                    });
                }
                Err(e) => app.oops(e),
            }
        });
    });
    let again = Callback::new(move |id: u64| {
        spawn_local(async move {
            match api::post::<(String, String)>(&format!("/api/topics/{id}/again"), &()).await {
                Ok((c, v)) => app.go(Page::Video(c, v, Step::Story)),
                Err(e) => app.oops(e),
            }
        });
    });
    let shown = Memo::new(move |_| {
        let q = look.get().trim().to_lowercase();
        list.get().unwrap_or_default().into_iter().filter(|t| q.is_empty() || [&t.topic, &t.hook, &t.spirit, &t.origin].iter().any(|x| x.to_lowercase().contains(&q))).collect::<Vec<_>>()
    });
    let count = move || list.with(|l| l.as_ref().map_or(0, Vec::len));
    // the physics engine has its own experiments: a writer cannot find more
    let told = Memo::new(move |_| kind_of(&way.get()));
    let writer = app.boot.with_untracked(|b| b.writer);
    let pages = Pages::new(FEW, move || shown.with(Vec::len));
    Effect::new(move |_| {
        look.track();
        way.track();
        pages.first();
    });
    view! {
        <section class="ideas">
            <h2>{move || if way.with(|w| usual.with_value(|u| w == u)) { "Topics that wait".to_string() } else { format!("Topics that wait for \u{201c}{}\u{201d}", told.with(|k| k.name.clone())) }}</h2>
            <button class="second" aria-expanded=move || adding.get().to_string() on:click=move |_| adding.update(|a| *a = !*a)>"Add a topic"</button>
            <div class="tail">
                {move || (writer && !told.with(|k| k.computed())).then(|| view! { <button class="second" disabled=move || busy.get() on:click=find>{move || if busy.get() { "Thinking\u{2026}" } else if invented() { "Invent new ones" } else { "Find new ones" }}</button> })}
                {move || (writer && !told.with(|k| k.computed())).then(|| view! { <button class="second" aria-expanded=move || learning.get().to_string() on:click=move |_| learning.update(|l| *l = !*l)>"Learn from a video"</button> })}
                {move || (count() > FEW).then(|| view! { <Find label="Look for a topic" text=look /> })}
            </div>
            {move || adding.get().then(|| view! { <New url=Signal::derive(url) tales=Signal::derive(move || told.with(|k| k.tale.is_some())) invented=truth.get_untracked() == Truth::Invented done=Callback::new(move |v: Option<Vec<Topic>>| { adding.set(false); if v.is_some() { list.set(v) } }) /> })}
            {move || (learning.get() && !told.with(|k| k.computed())).then(|| view! {
                <Learn channel=id.get_value() url=Signal::derive(url) way=way tales=Signal::derive(move || told.with(|k| k.tale.is_some())) invented=truth.get_untracked() == Truth::Invented
                    pick=pick kept=Callback::new(move |all| list.set(Some(all))) close=Callback::new(move |()| learning.set(false)) />
            })}
            <div class="row">
                {move || pages.cut(shown.get()).into_iter().map(|t| view! { <Slip t=t pick=pick drop_it=drop_it again=again /> }).collect_view()}
            </div>
            {move || (list.with(Option::is_some) && shown.with(Vec::is_empty)).then(|| view! { <p class="empty wide">{if count() == 0 { "No topic waits. Add one, or write an idea above." } else { "No topic fits." }}</p> })}
            <Turn pages=pages what="topics" />
        </section>
    }
}

/// One topic: what it is, why anybody would watch it, and how it should feel.
#[component]
fn Slip(t: Topic, pick: Callback<Topic>, drop_it: Callback<Topic>, again: Callback<u64>) -> impl IntoView {
    let (id, from, kept) = (t.id, from(&t), !t.script.is_empty());
    let (a, b) = (t.clone(), t.clone());
    let name = if t.hook.is_empty() { t.topic.clone() } else { t.hook.clone() };
    // the name of the article helps only when the first line does not say it already
    let more = (!t.hook.is_empty() && !t.hook.to_lowercase().contains(&t.topic.to_lowercase())).then(|| t.topic.clone());
    view! {
        <article class="slip topic">
            <button class="take" title="Take this one" on:click=move |_| pick.run(a.clone())>
                <b>{name}</b>
                {more.map(|m| view! { <span>{m}</span> })}
                {(!t.spirit.is_empty()).then(|| view! { <em>{t.spirit.clone()}</em> })}
            </button>
            <button class="round" title=format!("Take \u{201c}{}\u{201d} off the list", t.topic) on:click=move |_| drop_it.run(b.clone())>"\u{2715}"</button>
            {(!from.is_empty() || kept).then(|| view! {
                <footer>
                    <small>{from}</small>
                    {kept.then(|| view! { <button class="quiet" title="The words of this video were kept. Only the film must be made again." on:click=move |_| again.run(id)>"Bring this video back"</button> })}
                </footer>
            })}
        </article>
    }
}

/// The form for a topic of the team.
#[component]
fn New(#[prop(into)] url: Signal<String>, #[prop(into)] tales: Signal<bool>, invented: bool, done: Callback<Option<Vec<Topic>>>) -> impl IntoView {
    let app = app();
    let (topic, hook, spirit) = (RwSignal::new(String::new()), RwSignal::new(String::new()), RwSignal::new(String::new()));
    let invented = RwSignal::new(invented);
    let add = move |_| {
        let t = Topic { topic: topic.get_untracked(), hook: hook.get_untracked(), spirit: spirit.get_untracked(), invented: tales.get_untracked() && invented.get_untracked(), ..Default::default() };
        if t.topic.trim().is_empty() {
            app.oops("Write the topic first.");
            return;
        }
        spawn_local(async move {
            match api::put::<Vec<Topic>>(&url.get_untracked(), &t).await {
                Ok(v) => done.run(Some(v)),
                Err(e) => app.oops(e),
            }
        });
    };
    view! {
        <div class="choosing wide">
            <label class="field"><span>"Topic"</span><input type="text" placeholder="The name of an article, or a few words" prop:value=move || topic.get() on:input=move |e| topic.set(event_target_value(&e)) /></label>
            <label class="field"><span>"Why would anybody watch it?"</span><input type="text" placeholder="You can leave this empty" prop:value=move || hook.get() on:input=move |e| hook.set(event_target_value(&e)) /></label>
            <label class="field"><span>"Its spirit: how should it feel?"</span><input type="text" placeholder="For example: dead serious about something silly" prop:value=move || spirit.get() on:input=move |e| spirit.set(event_target_value(&e)) /></label>
            {move || tales.get().then(|| view! { <Switch label="It is an invented story: nobody looks for an article about it" on=invented set=Callback::new(move |v| invented.set(v)) /> })}
            <div class="go"><button class="big" on:click=add>"Add it for everybody"</button><button class="second" on:click=move |_| done.run(None)>"Cancel"</button></div>
        </div>
    }
}
