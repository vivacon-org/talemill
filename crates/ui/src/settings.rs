//! The settings of the whole studio: all channels and all styles, and the archive for those
//! that are not wanted any more. (The settings of one channel are in channel.rs.)
use crate::api;
use crate::app::{App, Page, app, portrait};
use crate::parts::{Chip, Empty, Find, Pages, Sure, Turn, today};
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::{Boot, Item, What};

const TABS: [(&str, Page); 4] = [("Channels", Page::Space(What::Channels, false)), ("Styles", Page::Space(What::Styles, false)), ("Plug-ins", Page::Plugs), ("History", Page::History(false))];

/// The head of every page of the settings.
#[component]
pub fn Tabs(on: &'static str, about: &'static str) -> impl IntoView {
    view! {
        <header class="top">
            <h1>"Settings"</h1>
            <nav class="tabs" aria-label="Settings">
                {TABS.iter().map(|(name, page)| view! { <a href=page.write() class:on=*name == on aria-current=(*name == on).then_some("page")>{*name}</a> }).collect_view()}
            </nav>
            <p>{about}</p>
        </header>
    }
}

fn url(what: What, id: &str) -> String {
    format!("/api/archive/{}/{id}", if what == What::Channels { "channels" } else { "styles" })
}

/// All pages see what is offered now.
pub async fn renew(app: App) {
    if let Ok(b) = api::get::<Boot>("/api/boot").await {
        app.boot.set(b);
    }
    app.fresh.update(|f| *f += 1);
}

/// Into the archive, or out of it. Needs nothing of the page it was started from.
pub fn put_away(app: App, what: What, id: String, name: String, away: bool) {
    spawn_local(async move {
        let day = if away { today() } else { String::new() };
        let still = match api::put::<Vec<Item>>(&url(what, &id), &day).await {
            Ok(v) => v.into_iter().find(|i| i.id == id).map(|i| i.used_by).unwrap_or_default(),
            Err(e) => {
                app.oops(e);
                return;
            }
        };
        renew(app).await;
        if !away {
            app.say(format!("\u{201c}{name}\u{201d} is back."));
            return;
        }
        // its own page is gone now
        if what == What::Channels && app.page.with_untracked(|p| p.channel() == Some(&id)) {
            app.go_now(Page::Start);
        }
        let still = match &still[..] {
            [] => String::new(),
            [(_, one)] => format!(" {one} still uses it for new videos."),
            all => format!(" {} channels still use it for new videos.", all.len()),
        };
        app.offer(format!("\u{201c}{name}\u{201d} is in the archive.{still}"), "Undo", move || put_away(app, what, id.clone(), name.clone(), false));
    });
}

fn delete(app: App, i: Item, what: What) {
    spawn_local(async move {
        match api::take_away::<Vec<Item>>(&url(what, &i.id)).await {
            Ok(_) => app.say(format!("\u{201c}{}\u{201d} is deleted.", i.name)),
            Err(e) => app.oops(e),
        }
        renew(app).await;
    });
}

/// The page of a channel that is not on the left.
pub fn absent(app: App, id: &str) -> AnyView {
    if app.boot.with_untracked(|b| b.archive.has(What::Channels, id)) {
        app.title("In the archive");
        return view! { <Empty title="This channel is in the archive" text="Nothing of it was deleted. You can bring it back in the settings." button="Open the archive" act=Callback::new(move |()| app.go(Page::Space(What::Channels, true))) /> }.into_any();
    }
    app.title("Not found");
    view! { <Empty title="This channel does not exist" text="Perhaps it was renamed or removed. Your other channels are on the left." button="Go to my channels" act=Callback::new(move |()| app.go(Page::Start)) /> }.into_any()
}

/// "1 video", "12 videos"
fn videos(n: usize) -> String {
    format!("{n} video{}", if n == 1 { "" } else { "s" })
}

/// How much room something takes; nothing is said about less than a megabyte.
fn room(bytes: u64) -> String {
    match bytes as f64 / 1e6 {
        m if m < 1.0 => String::new(),
        m if m < 1000.0 => format!(", {m:.0} MB"),
        m => format!(", {:.1} GB", m / 1000.0),
    }
}

/// What is lost when it is deleted.
fn loss(i: &Item, what: What) -> String {
    let n = videos(i.videos);
    match what {
        What::Channels if i.videos == 0 => "The channel has no videos. Its topics stay on the list, and the history keeps its settings. The channel itself does not come back.".into(),
        What::Channels => format!("This deletes the films and subtitles of {n}{}, and the numbers you wrote down for them. That cannot be undone. The words of every video stay as a topic, and the history keeps the settings of the channel. What you posted online stays online.", room(i.bytes)),
        What::Styles => {
            let videos = if i.videos == 0 { "No video uses it.".into() } else { format!("{n} use{} it. The finished films stay as they are, but when you make one again, it looks different.", if i.videos == 1 { "s" } else { "" }) };
            let names: Vec<&str> = i.used_by.iter().map(|c| c.1.as_str()).collect();
            let next = if names.is_empty() { String::new() } else { format!(" New videos of {} get another look.", names.join(", ")) };
            format!("{videos}{next} This cannot be undone.")
        }
    }
}

/// So many are on one page.
const MANY: usize = 12;

/// All channels or all styles: those in use, or those in the archive.
#[component]
pub fn Space(what: What) -> impl IntoView {
    let app = app();
    let (name, about) = match what {
        What::Channels => ("Channels", "Put a channel away when you do not want to see it any more. Nothing is deleted: its videos, films and numbers stay, and you can bring it back at any time."),
        What::Styles => ("Styles", "Put a style away and it is not offered any more. Older videos that use it stay as they are, and a channel that has no other look keeps it until you choose a new one."),
    };
    app.title(name);
    let away = Memo::new(move |_| app.page.get() == Page::Space(what, true));
    let items = RwSignal::new(None::<Vec<Item>>);
    let doomed = RwSignal::new(None::<Item>);
    Effect::new(move |_| {
        app.news();
        spawn_local(async move {
            match api::get::<Vec<Item>>(url(what, "").trim_end_matches('/')).await {
                Ok(v) => drop(items.try_set(Some(v))),
                Err(e) => app.oops(e),
            }
        });
    });
    let find = RwSignal::new(String::new());
    let shown = Memo::new(move |_| {
        let q = find.get().trim().to_lowercase();
        items.with(|v| v.iter().flatten().filter(|i| i.since.is_empty() != away.get() && (q.is_empty() || i.name.to_lowercase().contains(&q))).cloned().collect::<Vec<_>>())
    });
    let pages = Pages::new(MANY, move || shown.with(Vec::len));
    Effect::new(move |_| {
        find.track();
        away.track();
        pages.first();
    });
    let count = move |a: bool| items.with(|v| v.as_ref().map_or(String::new(), |v| v.iter().filter(|i| i.since.is_empty() != a).count().to_string()));
    let empty = move || view! {
        <p class="empty">{if !away.get() {
            "Everything is in the archive."
        } else if what == What::Channels {
            "The archive is empty. Channels that you put away wait here until you bring them back or delete them for good."
        } else {
            "The archive is empty. Styles that you put away wait here until you bring them back or delete them for good."
        }}</p>
    };
    view! {
        <div class="settings">
            <Tabs on=name about=about />
            <div class="chips">
                <Chip on=Signal::derive(move || !away.get()) pick=Callback::new(move |()| app.go(Page::Space(what, false)))>"In use"<small>{move || count(false)}</small></Chip>
                <Chip on=away pick=Callback::new(move |()| app.go(Page::Space(what, true)))>"Archive"<small>{move || count(true)}</small></Chip>
                {move || items.with(|v| v.as_ref().is_some_and(|v| v.len() > MANY)).then(|| view! { <Find label=if what == What::Channels { "Look for a channel" } else { "Look for a style" } text=find /> })}
            </div>
            {move || match items.get() {
                None => view! { <div class="wait">"One moment\u{2026}"</div> }.into_any(),
                Some(_) if shown.with(Vec::is_empty) && find.with(|f| !f.trim().is_empty()) => view! { <p class="empty">"Nothing has this name."</p> }.into_any(),
                Some(_) if shown.with(Vec::is_empty) => empty().into_any(),
                Some(_) => view! {
                    <div class="stock">{pages.cut(shown.get()).into_iter().map(|i| view! { <Thing i=i what=what doomed=doomed /> }).collect_view()}</div>
                    <Turn pages=pages what=if what == What::Channels { "channels" } else { "styles" } />
                }.into_any(),
            }}
            {move || doomed.get().map(|i| view! {
                <Sure title=format!("Delete \u{201c}{}\u{201d} for good?", i.name) text=loss(&i, what) yes="Delete for good" bad=true close=Callback::new(move |()| doomed.set(None)) act=Callback::new(move |()| delete(app, i.clone(), what)) />
            })}
        </div>
    }
}

/// One channel or style with what can be done with it.
#[component]
fn Thing(i: Item, what: What, doomed: RwSignal<Option<Item>>) -> impl IntoView {
    let app = app();
    let away = !i.since.is_empty();
    let move_it = {
        let (id, name) = (i.id.clone(), i.name.clone());
        move |_| put_away(app, what, id.clone(), name.clone(), !away)
    };
    let facts = match what {
        What::Channels => format!("{}{}", videos(i.videos), room(i.bytes)),
        What::Styles if i.videos == 0 => "no video uses it".into(),
        What::Styles => format!("in {}", videos(i.videos)),
    };
    let last = i.used_by.len();
    let kept = i.clone();
    view! {
        <article class="thing" class:away=away>
            {match &i.channel {
                Some(c) => view! { <span class="pic" style=format!("--c:#{}", c.color)><img loading="lazy" src=portrait(&c.face, "", &c.style, 160) alt="" /></span> }.into_any(),
                None => view! { <img class="look" loading="lazy" src=crate::styles::style_picture(&i.id) alt="" /> }.into_any(),
            }}
            <div>
                <h2>{if i.channel.is_some() && !away { view! { <a title="Open the settings of this channel" href=Page::Settings(i.id.clone()).write()>{i.name.clone()}</a> }.into_any() } else { i.name.clone().into_any() }}</h2>
                <p class="hint">{facts}</p>
                {away.then(|| view! { <p class="hint">{format!("in the archive since {}", i.since)}</p> })}
                {(last > 0).then(|| view! {
                    <p class="hint">{if away { "still the look of new videos of " } else { "the look of " }}
                        {i.used_by.iter().enumerate().map(|(n, (id, name))| view! { <a href=Page::Settings(id.clone()).write()>{name.clone()}</a>{if n + 1 < last { ", " } else { "" }} }).collect_view()}
                    </p>
                })}
                {i.stays.then(|| view! { <p class="hint">"always stays: it stands in when another look is missing"</p> })}
            </div>
            {(!i.stays).then(|| view! {
                <div class="acts">
                    <button class="second" title=format!("{} \u{201c}{}\u{201d}", if away { "Bring back" } else { "Archive" }, i.name) on:click=move_it>{if away { "Bring back" } else { "Archive" }}</button>
                    {away.then(|| view! { <button class="quiet danger" title=format!("Delete \u{201c}{}\u{201d} for good", i.name) on:click=move |_| doomed.set(Some(kept.clone()))>"Delete for good"</button> })}
                </div>
            })}
        </article>
    }
}
