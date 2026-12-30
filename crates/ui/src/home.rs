//! The page of a channel: say what the next video is about; see all videos.
use crate::album::MyPictures;
use crate::api;
use crate::app::{App, Page, Step, app, portrait};
use crate::kinds::{EndChips, HookCards, KindCards, LengthCards, TensionCards, TruthCards, kind_of};
use crate::parts::{Chip, Find, Menu, Pages, Switch, Turn, clock};
use crate::plan::{ChapterBox, PlanBox};
use crate::settings::absent;
use crate::styles::{StyleCards, style_picture};
use crate::topics::Topics;
use crate::variety::Alike;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::domain::album::{TONGUES, speaks, tongue};
use studio_api::domain::channel::Channel;
use studio_api::domain::length;
use studio_api::domain::plan::Wish;
use studio_api::domain::tension::names;
use studio_api::domain::truth::{TRUTHS, Truth};
use studio_api::{Card, Job, Mark, Order, Topic, What};

#[component]
pub fn Home(id: String) -> impl IntoView {
    let app = app();
    let Some(channel) = app.boot.with_untracked(|b| b.channels.iter().find(|c| c.id == id).cloned()) else {
        return absent(app, &id);
    };
    app.title(&channel.name);
    let settings = Page::Settings(id.clone()).write();
    let way = kind_of(&channel.kind);
    view! {
        <div class="home">
            <header class="top">
                <h1>{channel.name.clone()}</h1>
                <p><b class="way" title=way.about.clone()>{way.name.clone()}</b>{channel.about.clone()}</p>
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
fn Pick(name: &'static str, open: RwSignal<&'static str>, #[prop(into)] now: Signal<String>, #[prop(into)] picture: Signal<String>, /** One more word beside the name. */ #[prop(optional, into)] also: Signal<String>) -> impl IntoView {
    let on = move || open.get() == name;
    view! {
        <button class="choice" class:on=on aria-expanded=move || on().to_string() on:click=move |_| open.update(|o| *o = if *o == name { "" } else { name })>
            {move || { let p = picture.get(); (!p.is_empty()).then(|| view! { <img src=p alt="" /> }) }}
            <span><small>{name}{move || also.get()}</small><b>{move || now.get()}</b></span>
            <i class="arrow"></i>
        </button>
    }
}

/// "What should the next video be about?"
#[component]
fn Ask(channel: Channel) -> impl IntoView {
    let app = app();
    let [first, second, third] = app.drafts.with_value(|d| d.get(&channel.id).cloned().unwrap_or_default());
    let own = RwSignal::new(!second.is_empty());
    // a video from pictures needs nothing of all this, so it has its own part
    let album = RwSignal::new(false);
    let seen = Memo::new(move |was| was == Some(&true) || album.get());
    let idea = RwSignal::new(first);
    let wide_box = NodeRef::<html::Textarea>::new();
    // an idea from another place: from the list below, or from a video that did not work
    Effect::new(move |_| {
        let i = app.idea.get();
        if !i.is_empty() {
            own.set(false);
            album.set(false);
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
    let text = RwSignal::new(second);
    // a channel with several looks lets them take turns
    let turns = app.boot.with_untracked(|b| channel.looks.iter().any(|l| !b.archive.has(What::Styles, l)));
    let style = RwSignal::new(if turns { String::new() } else { channel.style.clone() });
    // the language in which it is told, and a voice that speaks it; "" = the studio chooses one
    let language = RwSignal::new(tongue(&channel.language).code.to_string());
    let usual_voice = StoredValue::new(channel.voice.clone());
    let fitting = move |l: &str| app.boot.with_untracked(|b| usual_voice.with_value(|u| b.voices.iter().any(|v| v.id == *u && speaks(v, l)).then(|| u.clone()))).unwrap_or_default();
    let voice = RwSignal::new(fitting(&channel.language));
    let can_speak = Memo::new(move |_| app.boot.with(|b| b.voices.iter().any(|v| speaks(v, &language.get()))));
    let tell_in = move |l: &str| {
        if language.with_untracked(|x| x != l) {
            voice.set(fitting(l));
            language.set(l.into());
        }
    };
    // whether the words stand in the picture; "" = as usual: in a tall video
    let captions = RwSignal::new(channel.captions.clone());
    let music = RwSignal::new(String::new());
    // the first ten seconds; and what is made together with a long video
    let calm = RwSignal::new(false);
    // one order makes one video: others come only when somebody switches them on
    let (teaser, shorts) = (RwSignal::new(false), RwSignal::new(false));
    // a long video tells one story; several ones are a choice
    let several = RwSignal::new(false);
    // what keeps people in the story, and how the teaser stops; empty = the studio chooses
    let (tension, teaser_end) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    // every channel tells in one way; this one video may be told in another
    let usual_way = StoredValue::new(channel.kind.clone());
    let way = RwSignal::new(channel.kind.clone());
    let other_way = Memo::new(move |_| way.with(|w| usual_way.with_value(|u| w != u)));
    let kind = Memo::new(move |_| kind_of(&way.get()));
    // some ways can also tell what never happened
    let truth = RwSignal::new(Truth::Only);
    let tells_tales = Memo::new(move |_| kind.with(|k| k.tale.is_some()));
    // how it should feel, and the topic of the list that it came from: number and words
    let spirit = RwSignal::new(third);
    // who only has a look at another page finds the words again
    let whose = channel.id.clone();
    Effect::new(move |_| {
        let now = [idea.get(), text.get(), spirit.get()];
        app.drafts.update_value(|d| drop(d.insert(whose.clone(), now)));
    });
    let chosen = RwSignal::new((0u64, String::new()));
    let length = RwSignal::new("short".to_string());
    let is_long = move || length.get() == "long" && !own.get() && !kind.with(|k| k.computed());
    // a quiz or a countdown always has several things
    let many = Memo::new(move |_| kind.with(|k| k.many()));
    // only a real change builds the planning box anew
    let chapters = Memo::new(move |_| length.get() == "long" && (several.get() || many.get()));
    // which of the choices is open
    let open = RwSignal::new("");
    let picked = move || open.set("");
    // an open choice may not exist for the other kinds of videos
    Effect::new(move |_| {
        own.track();
        album.track();
        open.set("");
    });
    // facts, first sentence and order, chosen by the user before anything is written
    let planning = RwSignal::new(false);
    let wish = RwSignal::new(Wish::default());
    let pick_truth = move |t: Truth| {
        // the facts of a true story are no plan for an invented one
        if truth.get_untracked() != t {
            wish.set(Wish::default());
            truth.set(t);
        }
    };
    let pick_way = move |w: String| {
        if way.with_untracked(|x| *x == w) {
            return;
        }
        way.set(w);
        // a plan belongs to the way it was made for, and not every way can invent
        wish.set(Wish::default());
        if !tells_tales.get_untracked() {
            truth.set(Truth::Only);
        }
    };
    // code tells it: there is nothing to plan, it has one length, and it needs no writer
    let computed = Memo::new(move |_| kind.with(|k| k.computed()) && !own.get());
    // a talk, a chat or a quiz lives from other things
    let told = Memo::new(move |_| !own.get() && kind.with(|k| k.free().1));
    let can_plan = Memo::new(move |_| !own.get() && !computed.get() && (length.get() == "long" || kind.with(|k| !matches!(k.play.as_str(), "quiz" | "photos"))));
    let shown = Signal::derive(move || match captions.get().as_str() {
        "on" => true,
        "off" => false,
        _ => !is_long(),
    });
    // who writes in a language wants to hear it, unless they said something else
    let told_language = RwSignal::new(false);
    Effect::new(move |_| {
        let words = if own.get() { text.get() } else { idea.get() };
        if !told_language.get_untracked() && let Some(t) = TONGUES.iter().find(|t| !t.code.is_empty() && t.has(&words)) {
            tell_in(t.code);
        }
    });
    let sending = RwSignal::new(false);
    let id = StoredValue::new(channel.id.clone());
    let writer = app.boot.with_untracked(|b| b.writer);
    let send = move |look_first: bool| {
        let o = Order {
            channel: id.get_value(),
            kind: if other_way.get_untracked() { way.get_untracked() } else { String::new() },
            idea: idea.get_untracked(),
            text: if own.get_untracked() { text.get_untracked() } else { String::new() },
            // the topic only counts as told when the words are still its own
            topic: chosen.with_untracked(|(id, words)| if !own.get_untracked() && idea.with_untracked(|i| i.trim() == words) { *id } else { 0 }),
            spirit: if own.get_untracked() || computed.get_untracked() { String::new() } else { spirit.get_untracked() },
            truth: truth.get_untracked(),
            length: length.get_untracked(),
            style: style.get_untracked(),
            language: language.get_untracked(),
            captions: captions.get_untracked(),
            voice: voice.get_untracked(),
            music: music.get_untracked(),
            // own words begin as they begin, and a story by code has its own beginning
            calm: calm.get_untracked() && !own.get_untracked() && !computed.get_untracked(),
            tension: if told.get_untracked() { tension.get_untracked() } else { String::new() },
            several: chapters.get_untracked(),
            teaser: teaser.get_untracked(),
            teaser_end: teaser_end.get_untracked(),
            shorts: shorts.get_untracked() && chapters.get_untracked(),
            look_first,
            wish: if planning.get_untracked() && can_plan.get_untracked() { wish.get_untracked() } else { Wish::default() },
            ..Default::default()
        };
        if o.idea.trim().is_empty() && o.text.trim().is_empty() {
            app.oops("Write a few words about your idea first.");
            return;
        }
        if !can_speak.get_untracked() {
            open.set("Language");
            app.oops(format!("The voice for {} is not on this computer yet. Get it under Plug-ins.", tongue(&o.language).name));
            return;
        }
        if o.is_long() && o.several && planning.get_untracked() && o.wish.points.len() < 3 {
            app.oops("Choose 3 stories or more, or press \"Without a plan\".");
            return;
        }
        sending.set(true);
        spawn_local(async move {
            match api::post::<Job>("/api/orders", &o).await {
                Ok(j) => {
                    idea.set(String::new());
                    text.set(String::new());
                    spirit.set(String::new());
                    // the next one is told as always
                    pick_way(usual_way.get_value());
                    planning.set(false);
                    open.set("");
                    app.jobs.update(|l| if !l.iter().any(|x| x.id == j.id) { l.push(j.clone()) });
                    if look_first {
                        app.go(Page::Video(j.channel, j.slug, Step::Story));
                    } else {
                        app.say("Great. I am on it; you can watch it below, under Videos.");
                        // its topic is off the list
                        app.fresh.update(|f| *f += 1);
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
        format!("{}, {}", if v.is_empty() { "Voice that fits" } else { &v }, m.unwrap_or("music that fits".into()))
    };
    view! {
        <section class="ask">
            <img class="host" src=portrait(&channel.face, "pose=hips face=happy", &channel.style, 420) alt="" />
            <div class="say">
                <header>
                    <h2 id="ask">{move || if album.get() { "Which pictures shall become a video?" } else if own.get() { "Tell me your story" } else { "What should the next video be about?" }}</h2>
                    <div class="flip words">
                        <button class:on=move || !own.get() && !album.get() aria-pressed=move || (!own.get() && !album.get()).to_string() on:click=move |_| { own.set(false); album.set(false) }>"An idea"</button>
                        <button class:on=move || own.get() && !album.get() aria-pressed=move || (own.get() && !album.get()).to_string() on:click=move |_| { own.set(true); album.set(false) }>"My own text"</button>
                        <button class:on=move || album.get() aria-pressed=move || album.get().to_string() on:click=move |_| album.set(true)>"My pictures"</button>
                    </div>
                </header>
                <div class:hidden=move || !album.get()>{move || seen.get().then(|| view! { <MyPictures channel=id.get_value() /> })}</div>
                <div class:hidden=move || album.get()>
                {move || if own.get() {
                    view! {
                        <input type="text" class="title" aria-label="Title" placeholder="Title (you can leave this empty)" prop:value=move || idea.get() on:input=move |e| idea.set(event_target_value(&e)) />
                        <textarea rows="9" aria-label="Your text" placeholder="Write or paste the words that the voice should say. An empty line starts a new scene." prop:value=move || text.get() on:input=move |e| text.set(event_target_value(&e))></textarea>
                        <p class="hint">{move || kind.with(|k| match k.play.as_str() {
                            "story" => "Words between *stars* are shown in big letters and not spoken.",
                            "photos" => "Start a scene with [photo: old bridge 1890] to look for a real picture. Words between *stars* are shown in big letters.",
                            "quiz" => "Write lines that start with Q:, A:, B:, C:, ANSWER: and WHY:. An empty line starts the next question.",
                            _ => "Write who speaks before each line, like MIA: You forgot the milk. An empty line starts a new scene.",
                        })}</p>
                    }.into_any()
                } else {
                    view! {
                        <textarea rows="2" class="idea" aria-labelledby="ask" node_ref=wide_box placeholder=move || kind.with(|k| k.with(truth.get()).hint) prop:value=move || idea.get()
                            on:input=move |e| idea.set(event_target_value(&e))
                            on:keydown=move |e| if e.key() == "Enter" && !e.shift_key() && !e.is_composing() { e.prevent_default(); send(false) }></textarea>
                        {move || (!computed.get()).then(|| view! {
                            <input type="text" class="spirit" aria-label="In which spirit?" placeholder="In which spirit? For example: dead serious about something silly. You can leave this empty." prop:value=move || spirit.get() on:input=move |e| spirit.set(event_target_value(&e)) />
                        })}
                    }.into_any()
                }}
                {move || (planning.get() && can_plan.get()).then(|| {
                    // another choice plans anew
                    let truth = truth.get();
                    let fun = Signal::stored(kind.with(|k| k.with(truth).fun()));
                    let kind = way.get();
                    if chapters.get() {
                        view! { <ChapterBox channel=id.get_value() kind=kind idea=idea wish=wish fun=fun truth=truth /> }.into_any()
                    } else {
                        view! { <PlanBox channel=id.get_value() kind=kind idea=idea wish=wish fun=fun truth=truth /> }.into_any()
                    }
                })}
                <div class="choices">
                    <Pick name="Way of telling" open=open now=Signal::derive(move || kind.with(|k| k.name.clone())) also=Signal::derive(move || if other_way.get() { ", this video only" } else { ", as always" }.to_string()) picture=Signal::derive(move || format!("/api/kinds/{}/picture", way.get())) />
                    {move || (tells_tales.get() && !own.get()).then(|| view! {
                        <Pick name="True or invented?" open=open now=Signal::derive(move || TRUTHS.iter().find(|t| t.0 == truth.get()).map_or("", |t| t.2).to_string()) picture=Signal::derive(String::new) />
                    })}
                    {move || (!own.get() && !computed.get()).then(|| view! {
                        <Pick name="First ten seconds" open=open now=Signal::derive(move || if calm.get() { "Calm beginning" } else { "With a hook" }.to_string()) picture=Signal::derive(String::new) />
                        <Pick name="Length" open=open also=Signal::derive(move || if !is_long() { String::new() } else { format!("{}{}", if chapters.get() { ", several stories" } else { ", one story" }, if teaser.get() { ", with a teaser" } else { "" }) }) now=Signal::derive(move || { let l = length::length(&length.get()); format!("{}, {}", l.name, l.about.split(',').next().unwrap_or("").replace(" to ", "\u{2013}").replace("seconds", "s").replace("minutes", "min")) }) picture=Signal::derive(String::new) />
                    })}
                    {move || told.get().then(|| view! {
                        <Pick name="What keeps people in it" open=open now=Signal::derive(move || names(&tension.get())) picture=Signal::derive(String::new) />
                    })}
                    <Pick name="Language" open=open now=Signal::derive(move || tongue(&language.get()).name.to_string()) picture=Signal::derive(String::new) />
                    <Pick name="Captions" open=open now=Signal::derive(move || if shown.get() { "Shown in the picture" } else { "Not shown" }.to_string()) picture=Signal::derive(String::new) />
                    <Pick name="Look" open=open now=Signal::derive(move || { let s = style.get(); if s.is_empty() { "They take turns".into() } else { styles(&s) } })
                        picture=Signal::derive(move || { let s = style.get(); if s.is_empty() { s } else { style_picture(&s) } }) />
                    <Pick name="Voice and music" open=open now=Signal::derive(sound) picture=Signal::derive(String::new) />
                </div>
                {move || match open.get() {
                    "Way of telling" => view! {
                        <div class="choosing">
                            <p class="hint">
                                {format!("This channel tells in the way \u{201c}{}\u{201d}. Another choice here is only for this one video. ", kind_of(&usual_way.get_value()).name)}
                                "To change it for all new videos, open the "<a href=Page::Settings(id.get_value()).write()>"channel settings"</a>"."
                            </p>
                            <KindCards only=app.boot.with_untracked(|b| b.kinds.iter().map(|k| k.id.clone()).collect()) value=way pick=Callback::new(move |w| { pick_way(w); picked() })
                                note=Callback::new(move |k: String| if usual_way.with_value(|u| *u == k) { "This channel".to_string() } else { String::new() }) />
                        </div>
                    }.into_any(),
                    "True or invented?" => view! {
                        <div class="choosing"><TruthCards value=truth pick=Callback::new(move |t| { pick_truth(t); picked() }) /></div>
                    }.into_any(),
                    "First ten seconds" => view! {
                        <div class="choosing"><HookCards calm=calm pick=Callback::new(move |c| { calm.set(c); picked() }) /></div>
                    }.into_any(),
                    "What keeps people in it" => view! {
                        <div class="choosing">
                            <p class="hint">"Three old tools of storytellers. You can choose several. In a true story they are used only where the facts allow it."</p>
                            <TensionCards value=tension pick=Callback::new(move |t| tension.set(t)) />
                        </div>
                    }.into_any(),
                    "Length" => view! {
                        <div class="choosing">
                            <LengthCards value=length pick=Callback::new(move |l: String| { let stay = l == "long"; length.set(l); if !stay { picked() } }) />
                            {move || is_long().then(|| view! {
                                {move || (!many.get()).then(|| view! {
                                    <div class="chips apart" role="group" aria-label="What is in the long video?">
                                        {[(false, "One story, all about my idea"), (true, "Several stories about one theme")].map(|(v, name)| view! {
                                            <button class="chip" class:on=move || several.get() == v aria-pressed=move || (several.get() == v).to_string() on:click=move |_| if several.get_untracked() != v {
                                                // the steps of one story are no list of stories
                                                wish.set(Wish::default());
                                                several.set(v);
                                            }>{name}</button>
                                        }).collect_view()}
                                    </div>
                                })}
                                <p class="hint">"You get one video. These make more videos, only if you want them:"</p>
                                <Switch label="Also make a teaser: a Short that stops right before the surprise and sends people to the full video" on=teaser set=Callback::new(move |v| teaser.set(v)) />
                                {move || teaser.get().then(|| view! { <EndChips value=teaser_end /> })}
                                {move || chapters.get().then(|| view! { <Switch label="Also make a Short from every story" on=shorts set=Callback::new(move |v| shorts.set(v)) /> })}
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
                    "Language" => view! {
                        <div class="choosing">
                            <div class="chips" role="group" aria-label="In which language is it told?">
                                {TONGUES.iter().map(|t| view! { <Chip on=Signal::derive(move || language.get() == t.code) pick=Callback::new(move |()| { told_language.set(true); tell_in(t.code); if can_speak.get_untracked() { picked() } })>{t.name}</Chip> }).collect_view()}
                            </div>
                            <p class="hint">"The voice, the title, the description and the words in the picture are in this language. The story is found and checked in English first and then told again, so another language takes longer: a few minutes for a Short, 10 to 20 for a long video."</p>
                            {move || (!can_speak.get()).then(|| view! { <p class="hint">{format!("The voice for {} is not on this computer yet: 0.6 GB, free. ", tongue(&language.get()).name)}<a href=Page::Plugs.write()>"Get it under Plug-ins"</a>"."</p> })}
                        </div>
                    }.into_any(),
                    "Captions" => view! {
                        <div class="choosing">
                            <div class="chips" role="group" aria-label="Do the words stand in the picture?">
                                {[(true, "Shown in the picture"), (false, "Not shown")].map(|(v, name)| view! {
                                    <Chip on=Signal::derive(move || shown.get() == v) pick=Callback::new(move |()| { captions.set(if v { "on" } else { "off" }.into()); picked() })>{name}</Chip>
                                }).collect_view()}
                            </div>
                            <p class="hint">"Captions are the words that stand in the picture while the voice says them. Many people watch Shorts without sound, so there they help. You can switch them on or off later as well, under Sound."</p>
                        </div>
                    }.into_any(),
                    "Voice and music" => view! {
                        <div class="choosing more">
                            <label class="field"><span>"Voice"</span>
                                <select on:change=move |e| voice.set(event_target_value(&e))>
                                    {voice.with_untracked(String::is_empty).then(|| view! { <option value="" selected=true>"Choose for me"</option> })}
                                    {app.boot.with_untracked(|b| b.voices.iter().filter(|v| speaks(v, &language.get_untracked())).map(|v| view! { <option value=v.id.clone() selected=v.id == voice.get_untracked()>{format!("{} \u{2013} {}", v.title, v.about)}</option> }).collect_view())}
                                </select>
                            </label>
                            <label class="field"><span>"Music"</span>
                                <select on:change=move |e| music.set(event_target_value(&e))>
                                    <option value="">"Choose for me"</option>
                                    {app.boot.with_untracked(|b| b.tunes.iter().map(|v| view! { <option value=v.id.clone() selected=v.id == music.get_untracked()>{format!("{} \u{2013} {}", v.title, v.tags.join(", "))}</option> }).collect_view())}
                                </select>
                            </label>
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
            </div>
        </section>
        <Topics channel=channel.clone() way=way truth=truth pick=Callback::new(move |t: Topic| {
            // a topic knows what it is
            if t.invented {
                pick_truth(Truth::Invented);
            } else if truth.get_untracked() == Truth::Invented {
                pick_truth(Truth::Only);
            }
            let old = (idea.get_untracked(), spirit.get_untracked());
            if !old.0.trim().is_empty() && chosen.with_untracked(|c| c.1 != old.0.trim()) {
                app.offer("The topic took the place of your idea.", "Undo", move || {
                    idea.try_set(old.0.clone());
                    spirit.try_set(old.1.clone());
                });
            }
            spirit.set(t.spirit);
            chosen.set((t.id, t.topic.trim().to_string()));
            app.idea.set(t.topic);
        }) />
    }
}

/// So many videos are on one page.
const MANY: usize = 12;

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
        let url = format!("/api/channels/{}/videos", id.get_value());
        spawn_local(async move {
            match api::get::<Vec<Card>>(&url).await {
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
    let fitting = Memo::new(move |_| cards.get().into_iter().flatten().filter(|c| fits(c)).collect::<Vec<_>>());
    let pages = Pages::new(MANY, move || fitting.with(Vec::len));
    Effect::new(move |_| {
        find.track();
        only.track();
        pages.first();
    });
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
                {move || (count.get() > 8).then(|| view! { <Find label="Look for a video" text=find /> })}
            </header>
            <div class="grid">
                // big: what is being made now, what failed, and what has no picture yet
                {move || {
                    let known = cards.with(|c| c.iter().flatten().map(|c| c.slug.clone()).collect::<Vec<_>>());
                    mine.get().into_iter().filter(|j| !waits(j) || !known.contains(&j.slug)).map(|j| view! { <Work job=j /> }).collect_view()
                }}
                {move || {
                    let (busy, line): (Vec<Job>, Vec<Job>) = mine.get().into_iter().filter(|j| !j.over).partition(|j| !waits(j));
                    pages.cut(fitting.get()).into_iter().filter(|c| !busy.iter().any(|j| j.slug == c.slug)).map(|c| {
                        let job = line.iter().find(|j| j.slug == c.slug).map(|j| j.id);
                        view! { <VideoCard channel=id.get_value() card=c line=job changed=Callback::new(move |()| load()) /> }
                    }).collect_view()
                }}
                // something is coming: grey cards, so that the page does not jump
                {move || cards.with(Option::is_none).then(|| (0..6).map(|_| view! { <div class="card ghost"><div class="poster"></div></div> }).collect_view())}
            </div>
            <Turn pages=pages what="videos" />
            {move || (count.get() > 0 && fitting.with(Vec::is_empty)).then(|| view! { <p class="empty">"No video fits. "<button class="quiet" on:click=move |_| { find.set(String::new()); only.set("") }>"Show all"</button></p> })}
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
                <div class="row">
                    {failed.then(|| view! { <button class="second" title="What is finished already is kept" on:click=move |_| again(app, id)>"Try again"</button> })}
                    <button class="quiet" on:click=move |_| stop(app, id)>{if failed { "Remove this note" } else { "Stop" }}</button>
                </div>
            </div>
        </article>
    }
}

/// Does a job that failed once more; it goes on after what is finished.
fn again(app: App, id: u64) {
    spawn_local(async move {
        if let Err(e) = api::post::<Job>(&format!("/api/jobs/{id}/again"), &()).await {
            app.oops(e);
        }
    });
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
    let (broken, wide) = (!card.broken.is_empty(), card.format == "wide");
    let copy = move |_| {
        spawn_local(async move {
            match api::post::<String>(&format!("{}/copy", url.get_value()), &()).await {
                Ok(s) => app.go(Page::Video(c.get_value(), s, Step::Style)),
                Err(e) => app.oops(e),
            }
        });
    };
    // told in another way than the rest of the channel
    let other = app.boot.with_untracked(|b| {
        let way = if card.kind.is_empty() { "story" } else { &card.kind };
        let usual = c.with_value(|c| b.channels.iter().any(|x| x.id == *c && x.kind == way));
        b.kinds.iter().find(|k| k.id == way && !usual && card.broken.is_empty()).map(|k| k.name.clone())
    });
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
            <a class="poster" class:wide=wide href=page.clone() tabindex="-1" aria-hidden="true">
                {if broken {
                    view! { <div class="torn">{card.broken.clone()}</div> }.into_any()
                } else {
                    let src = format!("{}/poster?a={}&w=360&v={}-{}", url.get_value(), card.format, card.stamp, card.made);
                    // a wide picture lies in the middle of its card, on itself
                    let behind = wide.then(|| view! { <img class="behind" loading="lazy" src=src.clone() alt="" /> });
                    view! { {behind}<img loading="lazy" src=src.clone() alt="" /> }.into_any()
                }}
                <span class=format!("mark {mark}")>{word}</span>
                {(!card.full.is_empty()).then(|| view! { <span class="told" title="This Short brings people to a long video">"Leads to a long video"</span> })}
                {other.filter(|_| card.full.is_empty()).map(|o| view! { <span class="told" title="This video is told in another way than the others here">{o}</span> })}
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
