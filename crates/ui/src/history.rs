//! Who did what in the studio, and the channels that were removed. The database keeps both for
//! everybody who works with it.
use crate::api;
use crate::app::{Page, Step, app, portrait};
use crate::kinds::kind_of;
use crate::parts::{Chip, Find, Line, Pages, Turn};
use crate::settings::Tabs;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::{Deed, Past};

/// So many changes are on one page.
const MANY: usize = 25;

/// "Sat 26 Dec, 14:05", in the time of this computer.
fn moment(at: u64) -> (String, String) {
    let d = js_sys::Date::new(&((at * 1000) as f64).into());
    let part = |list: &str, i: u32| list.split(' ').nth(i as usize).unwrap_or("").to_string();
    let day = format!("{} {} {}", part("Sun Mon Tue Wed Thu Fri Sat", d.get_day()), d.get_date(), part("Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec", d.get_month()));
    (day, format!("{:02}:{:02}", d.get_hours(), d.get_minutes()))
}

#[component]
pub fn History() -> impl IntoView {
    let app = app();
    app.title("History");
    let gone = Memo::new(move |_| app.page.get() == Page::History(true));
    let deeds = RwSignal::new(None::<Vec<Deed>>);
    let past = RwSignal::new(None::<Vec<Past>>);
    Effect::new(move |_| {
        app.news();
        spawn_local(async move {
            match api::get("/api/history").await {
                Ok(v) => drop(deeds.try_set(Some(v))),
                Err(e) => app.oops(e),
            }
            match api::get("/api/past").await {
                Ok(v) => drop(past.try_set(Some(v))),
                Err(e) => app.oops(e),
            }
        });
    });
    let find = RwSignal::new(String::new());
    let fitting = Memo::new(move |_| {
        let q = find.get().trim().to_lowercase();
        let fits = |d: &Deed| q.is_empty() || [&d.who, &d.what, &d.thing, &d.channel].iter().any(|t| t.replace('-', " ").to_lowercase().contains(&q));
        deeds.with(|d| d.iter().flatten().filter(|d| fits(d)).cloned().collect::<Vec<_>>())
    });
    let pages = Pages::new(MANY, move || fitting.with(Vec::len));
    let old = Pages::new(12, move || past.with(|p| p.as_ref().map_or(0, Vec::len)));
    Effect::new(move |_| {
        find.track();
        pages.first();
    });
    let name = RwSignal::new(api::who());
    view! {
        <div class="settings">
            <Tabs on="History" about="Everybody works with the same studio: the same channels, topics and videos. Here you see who did what." />
            <div class="chips">
                <Chip on=Signal::derive(move || !gone.get()) pick=Callback::new(move |()| app.go(Page::History(false)))>"What was done"</Chip>
                <Chip on=gone pick=Callback::new(move |()| app.go(Page::History(true)))>"Removed channels"<small>{move || past.with(|p| p.as_ref().map_or(String::new(), |p| p.len().to_string()))}</small></Chip>
            </div>
            {move || if gone.get() {
                match past.get() {
                    None => view! { <div class="wait">"One moment\u{2026}"</div> }.into_any(),
                    Some(v) if v.is_empty() => view! { <p class="empty">"No channel was removed."</p> }.into_any(),
                    Some(v) => view! {
                        <p class="hint">"Their films are deleted. Their topics wait in the channel with the same way of telling, with the words of every video that there was."</p>
                        <div class="stock">{old.cut(v).into_iter().map(|p| view! { <Gone p=p /> }).collect_view()}</div>
                        <Turn pages=old what="channels" />
                    }.into_any(),
                }
            } else {
                view! {
                    <div class="panel name">
                        <Line label="Your name, for this list. It is kept in this browser" value=name set=Callback::new(move |v: String| { api::set_who(&v); name.set(api::who()); app.say("From now on your name stands beside what you do.") }) hint="Nobody knows yet who you are" />
                    </div>
                    {move || match deeds.get() {
                        None => view! { <div class="wait">"One moment\u{2026}"</div> }.into_any(),
                        Some(v) if v.is_empty() => view! { <p class="empty">"Nothing was changed yet."</p> }.into_any(),
                        Some(_) => view! {
                            <div class="row tight"><Find label="Look for a name, a video or a channel" text=find /></div>
                            {move || fitting.with(Vec::is_empty).then(|| view! { <p class="empty">"Nothing fits these words."</p> })}
                            {move || days(pages.cut(fitting.get()))}
                            <Turn pages=pages what="changes" />
                        }.into_any(),
                    }}
                }.into_any()
            }}
        </div>
    }
}

/// The deeds, day by day.
fn days(all: Vec<Deed>) -> impl IntoView {
    let mut v: Vec<(String, Vec<(String, Deed)>)> = vec![];
    for d in all {
        let (day, time) = moment(d.at);
        match v.last_mut() {
            Some(l) if l.0 == day => l.1.push((time, d)),
            _ => v.push((day, vec![(time, d)])),
        }
    }
    v.into_iter().map(|(day, l)| view! {
        <section class="panel deeds">
            <h2>{day}</h2>
            <ol>{l.into_iter().map(|(time, d)| view! { <li><time>{time}</time><p><Did d=d /></p></li> }).collect_view()}</ol>
        </section>
    }).collect_view()
}

/// "Mia changed the video emu-war in Weird Little History, 3 times"
#[component]
fn Did(d: Deed) -> impl IntoView {
    let app = app();
    let channel = app.boot.with_untracked(|b| b.channels.iter().find(|c| c.id == d.channel).map(|c| c.name.clone()));
    // the address of a video is its name with small letters and lines
    let video = channel.is_some() && !d.thing.is_empty() && d.thing.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let thing = match video {
        true => view! { <a href=Page::Video(d.channel.clone(), d.thing.clone(), Step::Story).write()>{d.thing.replace('-', " ")}</a> }.into_any(),
        false if d.thing.is_empty() => ().into_any(),
        false => view! { <span>{format!("\u{201c}{}\u{201d}", d.thing)}</span> }.into_any(),
    };
    view! {
        <b>{if d.who.is_empty() { "Somebody".to_string() } else { d.who }}</b>" "{d.what}" "{thing}
        {(!d.channel.is_empty()).then(|| match channel {
            Some(name) => view! { <small>" in "<a href=Page::Home(d.channel.clone()).write()>{name}</a></small> }.into_any(),
            None => view! { <small>" in "{d.channel.clone()}</small> }.into_any(),
        })}
        {(d.times > 1).then(|| view! { <small>{format!(", {} times", d.times)}</small> })}
    }
}

/// A channel that is not there any more.
#[component]
fn Gone(p: Past) -> impl IntoView {
    let c = p.channel;
    let n = p.videos;
    view! {
        <article class="thing">
            <span class="pic" style=format!("--c:#{}", c.color)><img loading="lazy" src=portrait(&c.face, "", &c.style, 160) alt="" /></span>
            <div>
                <h2>{c.name}</h2>
                <p class="hint">{format!("{}, {n} video{}, removed on {}", kind_of(&c.kind).name, if n == 1 { "" } else { "s" }, p.removed_on)}</p>
                <p class="hint">{c.about}</p>
                {(!c.tone.is_empty()).then(|| view! { <p class="hint"><b>"Its spirit: "</b>{c.tone}</p> })}
                {(!p.why.is_empty()).then(|| view! { <p class="hint"><b>"Why it was removed: "</b>{p.why}</p> })}
            </div>
        </article>
    }
}
