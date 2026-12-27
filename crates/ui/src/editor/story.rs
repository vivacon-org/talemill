//! Step 1: the words. One box per sentence, like writing a letter.
use super::Ed;
use crate::api;
use crate::app::{Page, Step};
use crate::parts::*;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::Rewrite;
use studio_api::domain::catalog::{self, PAUSES};
use studio_api::domain::edit::{self, Moment};
use studio_api::domain::script::{Cue, Line as Sentence, SceneSrc, Script, narration};
use studio_api::domain::truth::FICTION;
use wasm_bindgen::JsCast;

#[component]
pub fn Story(next: Callback<()>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let words = Memo::new(move |_| ed.script.with(|s| s.narration().split_whitespace().count()));
    let seconds = move || ed.plan.with(|p| p.board.duration);
    let scenes = Memo::new(move |_| ed.script.with(|s| s.scenes.len()));
    let quick = Memo::new(move |_| ed.script.with(|s| s.get("length") == "quick"));
    let made_up = Memo::new(move |_| ed.script.with(|s| s.get("own") == FICTION));
    // a scene shows its tools when it is chosen; all others are text to read
    let wide_open = RwSignal::new(false);
    let verdict = move || {
        let s = seconds();
        if s < 1.0 { "" } else if s < 58.0 && quick.get() { "Good to be found on Shorts and Reels. TikTok pays nothing under one minute." } else if s < 58.0 { "A little short. TikTok only pays for videos over one minute." } else if s <= 180.0 { "A good length: TikTok pays, and it is still a Short and a Reel." } else if s < 480.0 { "Too long for Shorts, too short for ads in the middle: YouTube allows those from 8 minutes on." } else { "Long enough for ads in the middle on YouTube." }
    };
    view! {
        <div class="panel intro">
            <h2>"The story"</h2>
            <p>"Read it as a whole. Click a scene to change its sentences; the voice and the pictures follow by themselves. Enter cuts a sentence in two."</p>
            <div class="length">
                <b>{move || clock(seconds())}</b>
                <span>{move || if ed.script.with(|s| s.scenes.iter().any(|x| !x.include.is_empty())) { verdict().to_string() } else { format!("{} words. {}", words.get(), verdict()) }}</span>
                <span class="grow"></span>
                {move || (scenes.get() > 1).then(|| view! { <button class="quiet" aria-pressed=move || wide_open.get().to_string() on:click=move |_| wide_open.update(|w| *w = !*w)>{move || if wide_open.get() { "Only the chosen scene" } else { "Open all scenes" }}</button> })}
            </div>
        </div>
        {move || (!ed.warnings.with(Vec::is_empty)).then(|| view! {
            <div class="panel check">
                <h3>{move || if made_up.get() { "Good to know" } else { "Please check these facts" }}</h3>
                <p>{move || if made_up.get() { "This story is invented, so nothing in it was checked." } else { "The writer could not prove them with the sources." }}</p>
                <ul>{ed.warnings.get().into_iter().map(|w| view! { <li>{w}</li> }).collect_view()}</ul>
            </div>
        })}
        <For each=move || 0..scenes.get() key=|i| *i let:i>
            <SceneText i=i count=scenes all=wide_open />
        </For>
        <div class="go">
            <button class="second" on:click=move |_| { let n = scenes.get_untracked(); add_scene(ed, n) }>"Add a scene at the end"</button>
            // the pictures of the user are not for the studio to choose
            {ed.script.with_untracked(|s| s.get("pictures") != studio_api::domain::album::OWN).then(|| view! { <Restage /> })}
            <span class="grow"></span>
            <button class="big" on:click=move |_| next.run(())>"Next: the pictures"</button>
        </div>
        <super::viewer::Viewer />
        <Sources />
        <Raw />
    }
}

/// A new scene with one sentence, on plain paper.
pub fn add_scene(ed: Ed, at: usize) {
    ed.change(|s| {
        let line = narration("Write something here.").unwrap_or_default();
        s.scenes.insert(at.min(s.scenes.len()), SceneSrc { bg: "paper".into(), lines: vec![line], ..Default::default() });
    });
    ed.scene.set(at);
    ed.here.set(Moment::Start);
    focus(at, 0, 0);
}

#[component]
fn SceneText(i: usize, count: Memo<usize>, /** Every scene is open. */ all: RwSignal<bool>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let lines = Memo::new(move |_| ed.script.with(|s| s.scenes.get(i).map_or(0, |s| s.lines.len())));
    let include = Memo::new(move |_| ed.script.with(|s| s.scenes.get(i).map(|s| s.include.clone()).unwrap_or_default()));
    let place = move || {
        ed.script.with(|s| {
            s.scenes.get(i).map_or(String::new(), |s| {
                let full = catalog::PLACES.iter().find(|p| { let (bg, a) = catalog::place(p.0); bg == s.bg && !a.is_empty() && a.iter().all(|(k, v)| s.args.get(k) == Some(v)) });
                full.or(catalog::PLACES.iter().find(|p| p.0 == s.bg)).map_or(s.bg.clone(), |p| p.1.to_string())
            })
        })
    };
    let open = Memo::new(move |_| all.get() || ed.scene.get() == i || count.get() < 2);
    let told = move || ed.script.with(|s| s.scenes.get(i).map_or(String::new(), |s| s.lines.iter().map(|l| l.caption_text()).collect::<Vec<_>>().join(" ")));
    view! {
        <section class="panel scene" class:now=move || ed.scene.get() == i class:folded=move || !open.get()>
            <header>
                <b>{format!("Scene {}", i + 1)}</b>
                <span>{place}</span>
                <span class="grow"></span>
                <Menu label=format!("More for scene {}", i + 1)>
                    {(i > 0).then(|| view! { <button on:click=move |_| ed.change(|s| edit::join_scene(s, i))>"Join with the scene above"</button> })}
                    <button class="danger" disabled=move || { count.get() < 2 } on:click=move |_| {
                        ed.change(|s| if s.scenes.len() > 1 { s.scenes.remove(i); });
                        ed.app.offer(format!("Scene {} is removed.", i + 1), "Undo", move || ed.undo());
                    }>"Remove this scene"</button>
                </Menu>
            </header>
            {move || {
                let v = include.get();
                (!v.is_empty()).then(|| view! { <p class="hint">{
                    let slug = v.rsplit('/').next().unwrap_or("").trim().to_string();
                    let name = slug.replace('-', " ");
                    view! { "The whole video \u{201c}"<a href=Page::Video(ed.channel.get_value(), slug, Step::Story).write()>{name}</a>"\u{201d} is shown here. Click its name to change it in its own page." }
                }</p> })
            }}
            {move || (!open.get() && include.with(String::is_empty)).then(|| view! {
                <button class="tale" aria-expanded="false" title="Change this scene" on:click=move |_| ed.look(i, Moment::Start)>{told}</button>
            })}
            <For each=move || 0..if open.get() { lines.get() } else { 0 } key=|l| *l let:l>
                <SentenceBox i=i l=l />
            </For>
            {move || (open.get() && include.with(String::is_empty)).then(|| view! {
                <button class="plus" on:click=move |_| {
                    let n = lines.get_untracked();
                    ed.change(|s| if let Some(sc) = s.scenes.get_mut(i) { sc.lines.push(Sentence { pause: 0.12, ..Default::default() }) });
                    focus(i, n, 0);
                }>"+ sentence"</button>
            })}
        </section>
    }
}

/// Puts the cursor into a sentence after the page has been drawn again.
pub fn focus(scene: usize, line: usize, at: u32) {
    request_animation_frame(move || {
        request_animation_frame(move || {
            let e = document().get_element_by_id(&format!("s{scene}-{line}")).and_then(|e| e.dyn_into::<web_sys::HtmlTextAreaElement>().ok());
            if let Some(e) = e {
                let _ = e.focus();
                let _ = e.set_selection_range(at, at);
            }
        })
    });
}

const WAYS: [(&str, &str); 6] = [("Catchier", "catchier: the danger or the race against time in it is said at once, as if it happened right now, so that a stranger stops scrolling"), ("Funnier", "funnier, with a dry joke"), ("Shorter", "shorter"), ("Simpler", "simpler, with easy words"), ("More dramatic", "more dramatic and surprising"), ("Just different", "different, with the same meaning")];

#[component]
fn SentenceBox(i: usize, l: usize) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let node = NodeRef::<html::Textarea>::new();
    let line = Memo::new(move |_| ed.script.with(|s| s.scenes.get(i).and_then(|s| s.lines.get(l)).map(|l| (l.caption_text(), l.pause)).unwrap_or_default()));
    let text = Memo::new(move |_| line.get().0);
    let fit = move || {
        if let Some(e) = node.try_get_untracked().flatten() {
            let st = web_sys::HtmlElement::style(&e);
            let _ = st.set_property("height", "auto");
            let _ = st.set_property("height", &format!("{}px", e.scroll_height()));
        }
    };
    Effect::new(move |_| {
        // read it: a memo that nobody ever read never tells of a change
        drop(text.get());
        if node.get().is_some() {
            request_animation_frame(fit);
        }
    });
    let with = move |f: &dyn Fn(&mut SceneSrc)| ed.change(|s: &mut Script| if let Some(sc) = s.scenes.get_mut(i) { f(sc) });
    let commit = move || {
        let v = node.get_untracked().map(|n| n.value()).unwrap_or_default();
        if v != text.get_untracked() {
            with(&|sc| if let Some(x) = sc.lines.get_mut(l) { edit::retext(x, &v) });
        }
    };
    // who can speak here: the people and animals of this scene
    let who = Memo::new(move |_| ed.script.with(|s| s.scenes.get(i).and_then(|s| s.lines.get(l)).map(|l| l.who.clone()).unwrap_or_default()));
    let people = Memo::new(move |_| {
        if !ed.script.with(|s| s.scenes.iter().flat_map(|x| &x.lines).any(|l| !l.who.is_empty())) {
            return vec![];
        }
        let known = |k: &str| k == "person" || catalog::ANIMALS.iter().any(|a| a.0 == k) || ed.app.boot.with(|b| b.cast.contains_key(k));
        ed.script.with(|s| s.scenes.get(i).map(|sc| edit::cues(sc).filter_map(|c| match c {
            Cue::Enter { id, kind, .. } if known(kind) || s.cast.contains_key(kind) => Some((id.clone(), super::words::thing_name(sc, id))),
            _ => None,
        }).collect::<Vec<_>>()).unwrap_or_default())
    });
    let mood = Memo::new(move |_| ed.script.with(|s| s.scenes.get(i).and_then(|s| s.lines.get(l)).map(|l| l.mood.clone()).unwrap_or_default()));
    let acts = RwSignal::new(false);
    let ways = RwSignal::new(false);
    let offers = RwSignal::new(None::<Vec<String>>);
    let busy = RwSignal::new(false);
    let ask = move |how: &'static str| {
        busy.set(true);
        offers.set(None);
        let around = ed.script.with_untracked(|s| s.scenes.iter().skip(i.saturating_sub(1)).take(3).flat_map(|s| &s.lines).map(|l| l.caption_text()).collect::<Vec<_>>().join(" "));
        let r = Rewrite { sentence: text.get_untracked(), how: how.into(), around };
        spawn_local(async move {
            match api::post::<Vec<String>>("/api/rewrite", &r).await {
                Ok(v) => { offers.try_set(Some(v)); }
                Err(e) => ed.app.oops(e),
            }
            busy.try_set(false);
        });
    };
    let key = move |e: web_sys::KeyboardEvent| {
        let Some(n) = node.get_untracked() else { return };
        let (a, b) = (n.selection_start().ok().flatten().unwrap_or(0), n.selection_end().ok().flatten().unwrap_or(0));
        if e.key() == "Enter" {
            e.prevent_default();
            commit();
            let v = n.value();
            let before: String = String::from_utf16_lossy(&v.encode_utf16().take(a as usize).collect::<Vec<_>>());
            let word = before.split_whitespace().count();
            with(&|sc| edit::split_line(sc, l, word));
            focus(i, l + 1, 0);
        } else if e.key() == "Backspace" && a == 0 && b == 0 && l > 0 {
            e.prevent_default();
            commit();
            let at = ed.script.with_untracked(|s| s.scenes[i].lines[l - 1].caption_text().encode_utf16().count()) as u32;
            with(&|sc| edit::join_line(sc, l));
            focus(i, l - 1, if text.with_untracked(String::is_empty) { at } else { at + 1 });
        }
    };
    let now = move || ed.playing.get() && ed.moment_at(ed.t.get()) == (i, ed.moment_at(ed.t.get()).1) && matches!(ed.moment_at(ed.t.get()).1, Moment::Word(x, _) if x == l);
    // its tools stay in sight where there is no mouse
    let chosen = move || ed.scene.get() == i && matches!(ed.here.get(), Moment::Word(x, _) if x == l);
    view! {
        <div class="sentence" class:now=now class:chosen=chosen class:talks=move || !people.with(Vec::is_empty)>
            <button class="round" title=move || if now() { "Pause" } else { "Play from here" } on:click=move |_| if untrack(now) { ed.playing.set(false) } else { ed.play_from(untrack(|| ed.starts(i, l))) }>{move || if now() { "\u{275a}\u{275a}" } else { "\u{25b6}" }}</button>
            {move || { let v = people.get(); (!v.is_empty()).then(|| view! {
                <select class="who" title="Who says this" aria-label="Who says this" on:change=move |e| { let v = event_target_value(&e); with(&|sc| if let Some(x) = sc.lines.get_mut(l) { x.who = v.clone() }) }>
                    <option value="" selected=move || who.get().is_empty()>"Storyteller"</option>
                    {v.into_iter().map(|(id, n)| { let k = id.clone(); view! { <option value=id selected=move || who.get() == k>{n}</option> } }).collect_view()}
                </select>
            }) }}
            <textarea id=format!("s{i}-{l}") rows="1" aria-label=format!("Scene {}, sentence {}", i + 1, l + 1) node_ref=node placeholder="Write a sentence\u{2026}" prop:value=move || text.get()
                on:input=move |_| fit()
                on:focus=move |_| if !ed.playing.get_untracked() { ed.look(i, Moment::Word(l, 0)) }
                on:keydown=key
                on:change=move |_| commit()></textarea>
            <div class="side">
                <button class="mood" class:set=move || !mood.with(String::is_empty) title="How the voice says this sentence" aria-expanded=move || acts.get().to_string() on:click=move |_| { acts.update(|a| *a = !*a); ways.set(false) }>{move || if mood.with(String::is_empty) { "Feeling" } else { super::acting::name_of(&mood.get()) }}</button>
                <button class="quiet" title="Let the writer say it in another way" aria-expanded=move || ways.get().to_string() on:click=move |_| { ways.update(|w| *w = !*w); acts.set(false); offers.set(None) }>"Rewrite"</button>
                <select title="Silence after this sentence" aria-label="Silence after this sentence" on:change=move |e| { let v = event_target_value(&e).parse().unwrap_or(0.12); with(&|sc| if let Some(x) = sc.lines.get_mut(l) { x.pause = v }) }>
                    {PAUSES.iter().map(|(v, n)| view! { <option value=v.to_string() selected=move || (line.get().1 - v).abs() < 0.08>{*n}</option> }).collect_view()}
                    {move || (!PAUSES.iter().any(|p| (p.0 - line.get().1).abs() < 0.08)).then(|| view! { <option selected=true value=line.get().1.to_string()>{format!("{:.1} seconds", line.get().1)}</option> })}
                </select>
                <button class="round" title="Start a new scene here" disabled=l == 0 on:click=move |_| ed.change(|s| edit::split_scene(s, i, l))>"\u{2702}"</button>
                <button class="round" title="Delete this sentence" on:click=move |_| with(&|sc| edit::remove_line(sc, l))>"\u{2715}"</button>
            </div>
            {move || acts.get().then(|| view! { <super::acting::Mood i=i l=l /> })}
            {move || ways.get().then(|| view! {
                <div class="ways">
                    <div class="chips">{WAYS.iter().map(|(n, how)| view! { <button class="chip" disabled=move || busy.get() on:click=move |_| ask(how)>{*n}</button> }).collect_view()}</div>
                    {move || busy.get().then(|| view! { <p class="hint">"The writer is thinking\u{2026}"</p> })}
                    {move || offers.get().map(|v| v.into_iter().map(|o| { let t = o.clone(); view! {
                        <button class="offer" on:click=move |_| { let t = t.clone(); with(&|sc| if let Some(x) = sc.lines.get_mut(l) { edit::retext(x, &t) }); ways.set(false) }>{o}</button>
                    }}).collect_view())}
                </div>
            })}
        </div>
    }
}

/// New pictures for the words as they are now.
#[component]
fn Restage() -> impl IntoView {
    let ed = expect_context::<Ed>();
    let sure = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let run = move |()| {
        busy.set(true);
        spawn_local(async move {
            // what was typed last must be saved first
            let r = match ed.store().await {
                Ok(_) => api::post::<Script>(&ed.url("/restage"), &()).await,
                Err(e) => Err(e),
            };
            match r {
                Ok(s) => {
                    ed.replace(s);
                    ed.app.say("New pictures are chosen. Undo brings the old ones back.");
                }
                Err(e) => ed.app.oops(e),
            }
            busy.try_set(false);
        });
    };
    view! {
        <button class="second" disabled=move || busy.get() on:click=move |_| sure.set(true)>{move || if busy.get() { "Choosing\u{2026} (up to a minute)" } else { "Choose all pictures again" }}</button>
        {move || sure.get().then(|| view! {
            <Sure title="Choose all pictures again?" yes="Yes, choose again" close=Callback::new(move |()| sure.set(false)) act=Callback::new(run)
                text="The studio reads your words again and picks new faces, movements, things and sounds. Places and people stay. Your own changes to the pictures are replaced. You can undo it." />
        })}
    }
}

#[component]
fn Sources() -> impl IntoView {
    let ed = expect_context::<Ed>();
    let value = Signal::derive(move || ed.script.with(|s| s.sources.join("\n")));
    // "own: 1" are the user's own words; that comes back when the switch goes off
    let before = ed.script.with_untracked(|s| s.get("own").to_string());
    let before = StoredValue::new(if before == FICTION { String::new() } else { before });
    let made_up = Memo::new(move |_| ed.script.with(|s| s.get("own") == FICTION));
    view! {
        <div class="panel">
            <h3>"Sources"</h3>
            <Switch label="This story is invented. The description of the video says so, and it needs no sources" on=made_up set=Callback::new(move |v| ed.change(|s| {
                match if v { FICTION.to_string() } else { before.get_value() } {
                    o if o.is_empty() => drop(s.meta.remove("own")),
                    o => drop(s.meta.insert("own".into(), o)),
                }
            })) />
            <Area label="One per line. They go into the description, so that people can check the facts." rows=4 value=value set=Callback::new(move |v: String| ed.change(|s| s.sources = v.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect())) />
        </div>
    }
}

/// The script as text, for people who like it that way.
#[component]
fn Raw() -> impl IntoView {
    let ed = expect_context::<Ed>();
    let open = RwSignal::new(false);
    let text = RwSignal::new(String::new());
    Effect::new(move |_| if open.get() { text.set(ed.script.with(studio_api::domain::script::print)) });
    let save = move |_| {
        spawn_local(async move {
            match api::put_text::<Script>(&ed.text_url(), &text.get_untracked()).await {
                Ok(s) => {
                    ed.replace(s);
                    ed.app.say("Saved.");
                }
                Err(e) => ed.app.oops(e),
            }
        });
    };
    view! {
        <div class="panel raw">
            <button class="quiet" on:click=move |_| open.update(|o| *o = !*o)>{move || if open.get() { "Hide the script" } else { "For experts: the whole script as text" }}</button>
            {move || open.get().then(|| view! {
                <textarea rows="24" spellcheck="false" aria-label="The whole script" prop:value=move || text.get() on:input=move |e| text.set(event_target_value(&e))></textarea>
                <div class="go"><button class="second" on:click=save>"Save the text"</button></div>
            })}
        </div>
    }
}
