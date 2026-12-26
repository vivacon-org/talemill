//! The page of a channel: say what the next video is about; see all videos.
use crate::api;
use crate::app::{App, Page, Step, app, portrait};
use crate::kinds::{KindCards, LengthCards, kind_of};
use crate::parts::{Empty, Menu, Switch, clock};
use crate::plan::{ChapterBox, PlanBox};
use crate::styles::StyleCards;
use crate::variety::Alike;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::domain::channel::{Channel, Idea};
use studio_api::domain::length;
use studio_api::domain::plan::Wish;
use studio_api::{Card, Job, Mark, Order};

#[component]
pub fn Home(id: String) -> impl IntoView {
    let app = app();
    let Some(channel) = app.boot.with_untracked(|b| b.channels.iter().find(|c| c.id == id).cloned()) else {
        app.title("Not found");
        return view! { <Empty title="This channel does not exist" text="Perhaps it was renamed or removed. Your other channels are on the left." button="Go to my channels" act=Callback::new(move |()| app.go(Page::Start)) /> }.into_any();
    };
    app.title(&channel.name);
    let settings = Page::Settings(id.clone()).write();
    view! {
        <div class="home">
            <header class="top">
                <h1>{channel.name.clone()}</h1>
                <p>{channel.about.clone()}</p>
                <a class="second" href=settings>"Channel settings"</a>
            </header>
            <Ask channel=channel.clone() />
            <Alike channel=id.clone() />
            <Videos channel=id />
        </div>
    }
    .into_any()
}

/// One choice for the next video as a button: what it is, and what is chosen now.
#[component]
fn Pick(name: &'static str, open: RwSignal<&'static str>, #[prop(into)] now: Signal<String>, #[prop(into)] picture: Signal<String>) -> impl IntoView {
    let on = move || open.get() == name;
    view! {
        <button class="choice" class:on=on aria-expanded=move || on().to_string() on:click=move |_| open.update(|o| *o = if *o == name { "" } else { name })>
            {move || { let p = picture.get(); (!p.is_empty()).then(|| view! { <img src=p alt="" /> }) }}
            <span><small>{name}</small><b>{move || now.get()}</b></span>
            <i class="arrow"></i>
        </button>
    }
}

/// "What should the next video be about?"
#[component]
fn Ask(channel: Channel) -> impl IntoView {
    let app = app();
    let own = RwSignal::new(false);
    let idea = RwSignal::new(String::new());
    let wide_box = NodeRef::<html::Textarea>::new();
    // an idea from another place: from the list below, or from a video that did not work
    Effect::new(move |_| {
        let i = app.idea.get();
        if !i.is_empty() {
            own.set(false);
            idea.set(i);
            app.idea.set(String::new());
            request_animation_frame(move || {
                window().scroll_to_with_x_and_y(0.0, 0.0);
                if let Some(b) = wide_box.try_get_untracked().flatten() {
                    let _ = b.focus();
                }
            });
        }
    });
    let text = RwSignal::new(String::new());
    // a channel with several looks lets them take turns
    let turns = !channel.looks.is_empty();
    let style = RwSignal::new(if turns { String::new() } else { channel.style.clone() });
    let voice = RwSignal::new(channel.voice.clone());
    let music = RwSignal::new(String::new());
    let formats = RwSignal::new(channel.formats.clone());
    let kind = RwSignal::new(channel.kind.clone());
    let length = RwSignal::new("short".to_string());
    let usual = StoredValue::new(channel.formats.clone());
    let pick_length = Callback::new(move |l: String| {
        // a long one is wide and gives tall chapters; a very short one is only for phones
        formats.set(match l.as_str() { "long" => vec!["wide".into(), "tall".into()], "quick" => vec!["tall".into()], _ => usual.get_value() });
        length.set(l);
    });
    let is_long = move || length.get() == "long" && !own.get() && !kind_of(&kind.get()).computed();
    // only a real change builds the planning box anew
    let long = Memo::new(move |_| length.get() == "long");
    // which of the choices is open
    let open = RwSignal::new("");
    let picked = move || open.set("");
    // facts, first sentence and order, chosen by the user before anything is written
    let planning = RwSignal::new(false);
    let wish = RwSignal::new(Wish::default());
    // code tells it: there is nothing to plan, it has one length, and it needs no writer
    let computed = Memo::new(move |_| kind_of(&kind.get()).computed() && !own.get());
    let can_plan = Memo::new(move |_| !own.get() && !computed.get() && (length.get() == "long" || !matches!(kind_of(&kind.get()).play.as_str(), "quiz" | "photos")));
    let sending = RwSignal::new(false);
    let id = StoredValue::new(channel.id.clone());
    let writer = app.boot.with_untracked(|b| b.writer);
    let send = move |look_first: bool| {
        let o = Order {
            channel: id.get_value(),
            idea: idea.get_untracked(),
            text: if own.get_untracked() { text.get_untracked() } else { String::new() },
            kind: kind.get_untracked(),
            length: length.get_untracked(),
            style: style.get_untracked(),
            voice: voice.get_untracked(),
            music: music.get_untracked(),
            formats: formats.get_untracked(),
            look_first,
            wish: if planning.get_untracked() && can_plan.get_untracked() { wish.get_untracked() } else { Wish::default() },
            ..Default::default()
        };
        if o.idea.trim().is_empty() && o.text.trim().is_empty() {
            app.oops("Write a few words about your idea first.");
            return;
        }
        if o.is_long() && planning.get_untracked() && o.wish.points.len() < 3 {
            app.oops("Choose 3 chapters or more, or press \"Without a plan\".");
            return;
        }
        sending.set(true);
        spawn_local(async move {
            match api::post::<Job>("/api/orders", &o).await {
                Ok(j) => {
                    idea.set(String::new());
                    text.set(String::new());
                    planning.set(false);
                    open.set("");
                    app.jobs.update(|l| if !l.iter().any(|x| x.id == j.id) { l.push(j.clone()) });
                    if look_first {
                        app.go(Page::Video(j.channel, j.slug, Step::Story));
                    } else {
                        app.say("Great. I am on it; you can watch it below, under Videos.");
                    }
                }
                Err(e) => app.oops(e),
            }
            sending.set(false);
        });
    };
    let styles = move |id: &str| app.boot.with(|b| b.styles.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default());
    let sound = move || {
        let v = app.boot.with(|b| b.voices.iter().find(|v| v.id == voice.get()).map(|v| v.title.clone()).unwrap_or_default());
        let m = app.boot.with(|b| b.tunes.iter().find(|t| t.id == music.get()).map(|t| t.title.clone()));
        format!("{v}, {}", m.unwrap_or("music that fits".into()))
    };
    view! {
        <section class="ask">
            <img class="host" src=portrait(&channel.face, "pose=hips face=happy", &channel.style, 420) alt="" />
            <div class="say">
                <header>
                    <h2 id="ask">{move || if own.get() { "Tell me your story" } else { "What should the next video be about?" }}</h2>
                    <div class="flip words">
                        <button class:on=move || !own.get() aria-pressed=move || (!own.get()).to_string() on:click=move |_| own.set(false)>"An idea"</button>
                        <button class:on=move || own.get() aria-pressed=move || own.get().to_string() on:click=move |_| own.set(true)>"My own text"</button>
                    </div>
                </header>
                {move || if own.get() {
                    view! {
                        <input type="text" class="title" aria-label="Title" placeholder="Title (you can leave this empty)" prop:value=move || idea.get() on:input=move |e| idea.set(event_target_value(&e)) />
                        <textarea rows="9" aria-label="Your text" placeholder="Write or paste the words that the voice should say. An empty line starts a new scene." prop:value=move || text.get() on:input=move |e| text.set(event_target_value(&e))></textarea>
                        <p class="hint">{move || match kind_of(&kind.get()).play.as_str() {
                            "story" => "Words between *stars* are shown in big letters and not spoken.",
                            "photos" => "Start a scene with [photo: old bridge 1890] to look for a real picture. Words between *stars* are shown in big letters.",
                            "quiz" => "Write lines that start with Q:, A:, B:, C:, ANSWER: and WHY:. An empty line starts the next question.",
                            _ => "Write who speaks before each line, like MIA: You forgot the milk. An empty line starts a new scene.",
                        }}</p>
                    }.into_any()
                } else {
                    view! {
                        <textarea rows="2" class="idea" aria-labelledby="ask" node_ref=wide_box placeholder=move || kind_of(&kind.get()).hint prop:value=move || idea.get()
                            on:input=move |e| idea.set(event_target_value(&e))
                            on:keydown=move |e| if e.key() == "Enter" && !e.shift_key() && !e.is_composing() { e.prevent_default(); send(false) }></textarea>
                    }.into_any()
                }}
                {move || (planning.get() && can_plan.get()).then(|| {
                    let fun = Signal::derive(move || kind_of(&kind.get()).fun());
                    if long.get() {
                        view! { <ChapterBox channel=id.get_value() kind=kind idea=idea wish=wish fun=fun /> }.into_any()
                    } else {
                        view! { <PlanBox channel=id.get_value() kind=kind idea=idea wish=wish fun=fun /> }.into_any()
                    }
                })}
                <div class="choices">
                    <Pick name="Kind" open=open now=Signal::derive(move || kind_of(&kind.get()).name) picture=Signal::derive(move || format!("/api/kinds/{}/picture", kind.get())) />
                    {move || (!own.get() && !computed.get()).then(|| view! {
                        <Pick name="Length" open=open now=Signal::derive(move || { let l = length::length(&length.get()); format!("{}, {}", l.name, l.about.split(',').next().unwrap_or("").replace(" to ", "\u{2013}").replace("seconds", "s").replace("minutes", "min")) }) picture=Signal::derive(String::new) />
                    })}
                    <Pick name="Look" open=open now=Signal::derive(move || { let s = style.get(); if s.is_empty() { "They take turns".into() } else { styles(&s) } })
                        picture=Signal::derive(move || { let s = style.get(); if s.is_empty() { s } else { format!("/api/styles/{s}/picture") } }) />
                    <Pick name="Voice and music" open=open now=Signal::derive(sound) picture=Signal::derive(String::new) />
                </div>
                {move || match open.get() {
                    "Kind" => view! {
                        <div class="choosing">
                            <KindCards value=kind pick=Callback::new(move |k| { kind.set(k); picked() }) />
                        </div>
                    }.into_any(),
                    "Length" => view! {
                        <div class="choosing">
                            <LengthCards value=length pick=Callback::new(move |l: String| { let stay = l == "long"; pick_length.run(l); if !stay { picked() } }) />
                            {move || is_long().then(|| view! {
                                <Switch label="Also make a tall Short from every chapter" on=Signal::derive(move || formats.with(|f| f.iter().any(|x| x == "tall")))
                                    set=Callback::new(move |v: bool| formats.set(if v { vec!["wide".into(), "tall".into()] } else { vec!["wide".into()] })) />
                            })}
                        </div>
                    }.into_any(),
                    "Look" => view! {
                        <div class="choosing">
                            {turns.then(|| view! {
                                <div class="chips"><button class="chip" class:on=move || style.with(String::is_empty) on:click=move |_| { style.set(String::new()); picked() }>"The looks of the channel take turns"</button></div>
                            })}
                            <StyleCards value=style pick=Callback::new(move |s| { style.set(s); picked() }) />
                        </div>
                    }.into_any(),
                    "Voice and music" => view! {
                        <div class="choosing more">
                            <label class="field"><span>"Voice"</span>
                                <select on:change=move |e| voice.set(event_target_value(&e))>
                                    {app.boot.with_untracked(|b| b.voices.iter().map(|v| view! { <option value=v.id.clone() selected=v.id == voice.get_untracked()>{format!("{} \u{2013} {}", v.title, v.about)}</option> }).collect_view())}
                                </select>
                            </label>
                            <label class="field"><span>"Music"</span>
                                <select on:change=move |e| music.set(event_target_value(&e))>
                                    <option value="">"Choose for me"</option>
                                    {app.boot.with_untracked(|b| b.tunes.iter().map(|v| view! { <option value=v.id.clone() selected=v.id == music.get_untracked()>{format!("{} \u{2013} {}", v.title, v.tags.join(", "))}</option> }).collect_view())}
                                </select>
                            </label>
                            {move || (!is_long()).then(|| view! { <Formats value=formats /> })}
                        </div>
                    }.into_any(),
                    _ => ().into_any(),
                }}
                <div class="go">
                    <button class="big" disabled=move || sending.get() on:click=move |_| send(false)>"Make the video"</button>
                    <button class="second" disabled=move || sending.get() on:click=move |_| send(true)>{move || if planning.get() && can_plan.get() { "Write it like this, then let me look" } else { "Write it, then let me look" }}</button>
                    {move || (writer && can_plan.get()).then(|| view! {
                        <button class="second" class:on=move || planning.get() on:click=move |_| {
                            if !planning.get_untracked() && idea.with_untracked(|i| i.trim().is_empty()) {
                                app.oops("Write a few words about your idea first.");
                                return;
                            }
                            // not while the box is closing: its parts are gone then
                            if !planning.get_untracked() {
                                wish.set(Wish::default());
                            }
                            planning.update(|p| *p = !*p);
                        }>{move || if planning.get() { "Without a plan" } else { "Plan it with me" }}</button>
                    })}
                </div>
                {move || (!writer && !computed.get() && !own.get()).then(|| view! { <p class="hint">"The writer is switched off, so please bring your own text, or "<a href=Page::Plugs.write()>"choose a writer"</a>"."</p> })}
            </div>
        </section>
        {
            let (starters, usual) = (StoredValue::new(channel.starters.clone()), StoredValue::new(channel.kind.clone()));
            let shown = Memo::new(move |_| writer || kind_of(&kind.get()).computed());
            move || shown.get().then(|| view! { <Ideas channel=id.get_value() starters=starters.get_value() usual=usual.get_value() kind=kind.into() pick=Callback::new(move |i: Idea| app.idea.set(i.topic)) /> })
        }
    }
}

/// Tall, wide or both.
#[component]
pub fn Formats(value: RwSignal<Vec<String>>) -> impl IntoView {
    let flip = move |f: &'static str| {
        value.update(|v| {
            if v.iter().any(|x| x == f) {
                if v.len() > 1 {
                    v.retain(|x| x != f);
                }
            } else {
                v.push(f.into());
            }
        })
    };
    let has = move |f: &'static str| value.with(|v| v.iter().any(|x| x == f));
    view! {
        <div class="field"><span>"Formats"</span>
            <div class="chips">
                <button class="chip" class:on=move || has("tall") aria-pressed=move || has("tall").to_string() on:click=move |_| flip("tall")><i class="shape tall"></i>"Tall: Shorts, TikTok, Reels"</button>
                <button class="chip" class:on=move || has("wide") aria-pressed=move || has("wide").to_string() on:click=move |_| flip("wide")><i class="shape wide"></i>"Wide: YouTube"</button>
            </div>
        </div>
    }
}

#[component]
fn Ideas(channel: String, starters: Vec<String>, usual: String, kind: Signal<String>, pick: Callback<Idea>) -> impl IntoView {
    let app = app();
    let list = RwSignal::new(Vec::<Idea>::new());
    let busy = RwSignal::new(false);
    let all = RwSignal::new(false);
    let url = StoredValue::new(format!("/api/channels/{channel}/ideas"));
    spawn_local(async move {
        if let Ok(v) = api::get::<Vec<Idea>>(&url.get_value()).await {
            list.set(v);
        }
    });
    let find = move |_| {
        busy.set(true);
        spawn_local(async move {
            match api::post::<Vec<Idea>>(&format!("{}?kind={}", url.get_value(), kind.get_untracked()), &()).await {
                Ok(v) => { list.try_set(v); }
                Err(e) => app.oops(e),
            }
            busy.try_set(false);
        });
    };
    let slips = Memo::new(move |_| {
        let topics = if starters.is_empty() || kind.get() != usual { kind_of(&kind.get()).topics } else { starters.clone() };
        list.get().into_iter().chain(topics.into_iter().map(|topic| Idea { topic, ..Default::default() })).collect::<Vec<_>>()
    });
    view! {
        <section class="ideas">
            <h2>"Need an idea?"</h2>
            <button class="second" disabled=move || busy.get() on:click=find>{move || if busy.get() { "Thinking\u{2026}" } else if list.with(Vec::is_empty) { "Find ideas for this channel" } else { "Find other ideas" }}</button>
            <div class="row">
                {move || slips.get().into_iter().take(if all.get() { usize::MAX } else { FEW }).map(|i| { let p = i.clone(); view! {
                    <button class="slip" on:click=move |_| pick.run(p.clone())>
                        {if i.hook.is_empty() { view! { <b>{i.topic}</b> }.into_any() } else { view! { <b>{i.hook}</b><span>{i.topic}</span> }.into_any() }}
                    </button>
                }}).collect_view()}
            </div>
            {move || slips.with(|s| s.len() > FEW).then(|| view! { <button class="quiet" aria-expanded=move || all.get().to_string() on:click=move |_| all.update(|a| *a = !*a)>{move || if all.get() { "Show fewer".to_string() } else { format!("Show all {} ideas", slips.with(Vec::len)) }}</button> })}
        </section>
    }
}

/// So many ideas are shown at first: one row on a big screen.
const FEW: usize = 4;

/// What a video is at the moment: a name for the colours, and a word for people.
fn state(c: &Card, in_line: bool) -> (&'static str, &'static str) {
    match c {
        _ if in_line => ("line", "In line"),
        c if !c.broken.is_empty() => ("broken", "Broken"),
        c if c.published => ("posted", "Posted"),
        c if c.stale && !c.ready.is_empty() => ("stale", "Changed"),
        c if !c.ready.is_empty() => ("ready", "Ready"),
        _ => ("draft", "Draft"),
    }
}

#[component]
fn Videos(channel: String) -> impl IntoView {
    let app = app();
    let id = StoredValue::new(channel);
    let cards = RwSignal::new(None::<Vec<Card>>);
    let load = move || {
        spawn_local(async move {
            match api::get::<Vec<Card>>(&format!("/api/channels/{}/videos", id.get_value())).await {
                Ok(v) => { cards.try_set(Some(v)); }
                Err(e) => app.oops(e),
            }
        })
    };
    // look again when a job of this channel makes a step
    let steps = Memo::new(move |_| app.jobs.with(|j| j.iter().filter(|j| j.channel == id.get_value()).map(|j| (j.id, j.over, j.steps.iter().filter(|s| s.mark == Mark::Done).count())).collect::<Vec<_>>()));
    Effect::new(move |_| {
        // read it: a memo that nobody ever read never tells of a change
        drop(steps.get());
        app.fresh.track();
        load();
    });
    // looking for one of many
    let find = RwSignal::new(String::new());
    let only = RwSignal::new("");
    let kinds = Memo::new(move |_| {
        let all: Vec<_> = cards.with(|c| c.iter().flatten().map(|c| state(c, false)).collect());
        ["draft", "stale", "ready", "posted", "broken"].iter().filter_map(|k| all.iter().find(|s| s.0 == *k).map(|s| (s.0, s.1, all.iter().filter(|s| s.0 == *k).count()))).collect::<Vec<_>>()
    });
    let count = Memo::new(move |_| cards.with(|c| c.as_ref().map_or(0, Vec::len)));
    // the last video with this mark is gone
    Effect::new(move |_| if !only.get().is_empty() && !kinds.with(|k| k.iter().any(|k| k.0 == only.get())) { only.set("") });
    let fits = move |c: &Card| {
        let q = find.get().trim().to_lowercase();
        (only.get().is_empty() || state(c, false).0 == only.get()) && (q.is_empty() || c.title.to_lowercase().contains(&q) || c.series.to_lowercase().contains(&q))
    };
    let mine = Memo::new(move |_| app.jobs.with(|j| j.iter().filter(|j| j.channel == id.get_value() && (!j.over || !j.error.is_empty() && j.error != "stopped")).cloned().collect::<Vec<_>>()));
    view! {
        <section class="videos">
            <header>
                <h2>"Videos"</h2>
                {move || (count.get() > 6 && kinds.with(|k| k.len() > 1)).then(|| view! {
                    <div class="chips">
                        <button class="chip" class:on=move || only.get().is_empty() aria-pressed=move || only.get().is_empty().to_string() on:click=move |_| only.set("")>"All "<small>{move || count.get()}</small></button>
                        {kinds.get().into_iter().map(|(k, name, n)| view! { <button class="chip" class:on=move || only.get() == k aria-pressed=move || (only.get() == k).to_string() on:click=move |_| only.set(k)>{name}" "<small>{n}</small></button> }).collect_view()}
                    </div>
                })}
                {move || (count.get() > 12).then(|| view! { <input type="search" aria-label="Look for a video" placeholder="Look for a video" prop:value=move || find.get() on:input=move |e| find.set(event_target_value(&e)) /> })}
            </header>
            <div class="grid">
                // big: what is being made now, what failed, and what has no picture yet
                {move || {
                    let known = cards.with(|c| c.iter().flatten().map(|c| c.slug.clone()).collect::<Vec<_>>());
                    mine.get().into_iter().filter(|j| !waits(j) || !known.contains(&j.slug)).map(|j| view! { <Work job=j /> }).collect_view()
                }}
                {move || {
                    let (busy, line): (Vec<Job>, Vec<Job>) = mine.get().into_iter().filter(|j| !j.over).partition(|j| !waits(j));
                    cards.get().map(|v| v.into_iter().filter(|c| fits(c) && !busy.iter().any(|j| j.slug == c.slug)).map(|c| {
                        let job = line.iter().find(|j| j.slug == c.slug).map(|j| j.id);
                        view! { <VideoCard channel=id.get_value() card=c line=job changed=Callback::new(move |()| load()) /> }
                    }).collect_view())
                }}
                // something is coming: grey cards, so that the page does not jump
                {move || cards.with(Option::is_none).then(|| (0..6).map(|_| view! { <div class="card ghost"><div class="poster"></div></div> }).collect_view())}
            </div>
            {move || (count.get() > 0 && !cards.with(|c| c.iter().flatten().any(fits))).then(|| view! { <p class="empty">"No video fits. "<button class="quiet" on:click=move |_| { find.set(String::new()); only.set("") }>"Show all"</button></p> })}
            {move || (cards.with(|c| c.as_ref().is_some_and(Vec::is_empty)) && mine.with(Vec::is_empty)).then(|| view! { <p class="empty">"No videos yet. The first one starts with an idea, up there."</p> })}
        </section>
    }
}

/// In the queue, not started yet.
fn waits(j: &Job) -> bool {
    !j.over && j.steps.iter().all(|s| s.mark == Mark::Waiting)
}

/// A video that is being made.
#[component]
fn Work(job: Job) -> impl IntoView {
    let app = app();
    let (id, failed) = (job.id, job.over);
    let page = Page::Video(job.channel.clone(), job.slug.clone(), Step::Story).write();
    view! {
        <article class="card work" class:failed=failed>
            <div class="paper">
                <h3>{if failed { view! { {job.title.clone()} }.into_any() } else { view! { <a href=page>{job.title.clone()}</a> }.into_any() }}</h3>
                <Steps job=job.clone() />
                <button class="quiet" on:click=move |_| stop(app, id)>{if failed { "Remove this note" } else { "Stop" }}</button>
            </div>
        </article>
    }
}

pub fn stop(app: App, id: u64) {
    spawn_local(async move {
        if let Err(e) = api::delete(&format!("/api/jobs/{id}")).await {
            app.oops(e);
        }
    });
}

/// The steps of a job, with what is happening now.
#[component]
pub fn Steps(job: Job) -> impl IntoView {
    let bar = job.progress;
    let waiting = job.steps.iter().all(|s| s.mark == Mark::Waiting);
    view! {
        <ol class="steps">
            {job.steps.into_iter().map(|s| {
                let doing = s.mark == Mark::Doing;
                let c = match s.mark { Mark::Waiting => "waiting", Mark::Doing => "doing", Mark::Done => "done", Mark::Failed => "failed" };
                view! {
                    <li class=c>
                        <i></i>
                        <span>{s.name}{(s.seconds >= 1.0 && !doing).then(|| view! { <em>{clock(s.seconds)}</em> })}</span>
                        {(!s.note.is_empty() && doing).then(|| view! { <small>{s.note}</small> })}
                        {(doing && bar > 0.0).then(|| view! { <div class="bar"><div style:width=format!("{:.0}%", bar * 100.0)></div></div> })}
                    </li>
                }
            }).collect_view()}
        </ol>
        {(waiting && job.error.is_empty()).then(|| view! { <small>"Waiting for the video before it"</small> })}
        {(!job.error.is_empty()).then(|| view! { <p class="error">{if job.error == "stopped" { "Stopped.".to_string() } else { job.error }}</p> })}
    }
}

/// Takes a video out of the trash.
fn bring_back(app: App, url: String) {
    spawn_local(async move {
        match api::post::<String>(&url, &()).await {
            Ok(_) => app.say("It is back."),
            Err(e) => app.oops(e),
        }
        app.fresh.update(|f| *f += 1);
    });
}

#[component]
fn VideoCard(channel: String, card: Card, line: Option<u64>, changed: Callback<()>) -> impl IntoView {
    let app = app();
    let done = !card.ready.is_empty() && !card.stale;
    let page = Page::Video(channel.clone(), card.slug.clone(), if done { Step::Finish } else { Step::Story }).write();
    let url = StoredValue::new(format!("/api/videos/{channel}/{}", card.slug));
    let c = StoredValue::new(channel);
    let (mark, word) = state(&card, line.is_some());
    let broken = !card.broken.is_empty();
    let copy = move |_| {
        spawn_local(async move {
            match api::post::<String>(&format!("{}/copy", url.get_value()), &()).await {
                Ok(s) => app.go(Page::Video(c.get_value(), s, Step::Style)),
                Err(e) => app.oops(e),
            }
        });
    };
    let title = StoredValue::new(card.title.clone());
    let remove = move |_| {
        spawn_local(async move {
            match api::take_away::<String>(&url.get_value()).await {
                Ok(name) => {
                    let back = format!("/api/trash/{}/{name}", c.get_value());
                    app.offer(format!("\u{201c}{}\u{201d} is in the trash.", title.get_value()), "Undo", move || bring_back(app, back.clone()));
                }
                Err(e) => app.oops(e),
            }
            changed.run(());
        });
    };
    view! {
        <article class="card">
            // the title below is the link for the keyboard and for screen readers
            <a class="poster" href=page.clone() tabindex="-1" aria-hidden="true">
                {if broken {
                    view! { <div class="torn">{card.broken.clone()}</div> }.into_any()
                } else {
                    view! { <img loading="lazy" src=format!("{}/poster?a=tall&w=360&v={}", url.get_value(), card.stamp) alt="" /> }.into_any()
                }}
                <span class=format!("mark {mark}")>{word}</span>
                {card.score.filter(|_| done).map(|s| view! { <span class="score" title="Quality, out of 100">{format!("{s:.0}")}</span> })}
            </a>
            <footer>
                <h3 title=card.title.clone()><a href=page>{card.title.clone()}</a></h3>
                <Menu label=format!("More for \u{201c}{}\u{201d}", card.title)>
                    {line.map(|id| view! { <button on:click=move |_| stop(app, id)>"Take it out of the line"</button> })}
                    {(!broken).then(|| view! { <button on:click=copy>"Make a copy in another style"</button> })}
                    <button class="danger" on:click=remove>"Move to trash"</button>
                </Menu>
            </footer>
        </article>
    }
}
