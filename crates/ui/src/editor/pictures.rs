//! Step 2: what one sees. Pick a moment, then change what happens there.
use super::painted::Shots;
use super::scene::{PhotoDialog, SceneSettings, move_to};
use super::story::add_scene;
use super::words::{DRESS, looks, on_stage, picture, say, sign, thing_name};
use super::{Ed, scene_name};
use crate::api;
use crate::app::{Listen, portrait};
use crate::parts::*;
use leptos::prelude::*;
use studio_api::domain::catalog::{self, Named};
use studio_api::domain::edit::{self, Moment};
use studio_api::domain::script::{Args, Cue, SceneSrc};
use studio_api::domain::sky::is_drawing;

const CROWDS: &[Named] = &[("person", "People"), ("emu", "Emus"), ("rat", "Rats"), ("cat", "Cats"), ("bat", "Bats"), ("pigeon", "Pigeons"), ("dog", "Dogs")];

/// What the open window lets the user choose.
#[derive(Clone, Copy, PartialEq)]
enum Open {
    Nothing,
    Show,
    Sound,
    Camera,
    Place,
    Hold,
}

#[component]
pub fn Pictures(next: Callback<()>, #[prop(into)] busy: Signal<bool>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let open = RwSignal::new(Open::Nothing);
    let close = Callback::new(move |()| open.set(Open::Nothing));
    // a long video shows the pictures of its parts; they are changed there
    let painted = Memo::new(move |_| ed.is_painted() && ed.script.with(|s| s.scenes.iter().all(|s| s.include.is_empty())));
    let include = Memo::new(move |_| ed.script.with(|s| s.scenes.get(ed.scene.get()).map(|s| s.include.clone()).unwrap_or_default()));
    view! {
        <h2 class="unseen">"The pictures"</h2>
        <Strip />
        {move || if include.get().is_empty() {
            view! {
                <PlaceRow open=open />
                {move || painted.get().then(|| view! { <Shots busy=busy /> })}
                <SceneSettings />
                <Moments />
                <Here open=open />
            }.into_any()
        } else {
            view! { <div class="panel"><p>{format!("Here comes the whole video \u{201c}{}\u{201d}. Open that video to change it.", include.get().rsplit('/').next().unwrap_or("").replace('-', " "))}</p></div> }.into_any()
        }}
        <div class="go"><span class="grow"></span><button class="big" on:click=move |_| next.run(())>"Next: the sound"</button></div>
        {move || match open.get() {
            Open::Nothing => ().into_any(),
            Open::Show => view! { <ShowDialog close=close /> }.into_any(),
            Open::Sound => view! { <SoundDialog close=close /> }.into_any(),
            Open::Camera => view! { <CameraDialog close=close /> }.into_any(),
            Open::Place => view! { <PlaceDialog close=close /> }.into_any(),
            Open::Hold => view! { <HoldDialog close=close /> }.into_any(),
        }}
    }
}

fn change_scene(ed: Ed, f: impl FnOnce(&mut SceneSrc)) {
    let i = ed.scene.get_untracked();
    ed.change(|s| if let Some(sc) = s.scenes.get_mut(i) { f(sc) });
}

/// All scenes as small pictures.
#[component]
fn Strip() -> impl IntoView {
    let ed = expect_context::<Ed>();
    let n = Memo::new(move |_| ed.script.with(|s| s.scenes.len()));
    Effect::new(move |_| {
        ed.scene.track();
        crate::app::in_sight(".strip .shot.on");
    });
    let shift = move |by: isize| {
        let i = ed.scene.get_untracked();
        let to = i as isize + by;
        if to >= 0 && (to as usize) < n.get_untracked() {
            ed.scene.set(to as usize);
            ed.here.set(Moment::Start);
            ed.change(|s| s.scenes.swap(i, to as usize));
        }
    };
    let shot = move |i: usize| {
        let k = ed.board_scene(i);
        ed.plan.with(|p| p.board.scenes.get(k).map_or(String::new(), |s| format!("/api/plans/{}/frame?t={:.2}&a={}&w={}&v={}", p.key, s.start + (s.end - s.start) * 0.6, if ed.wide.get() { "wide" } else { "tall" }, if ed.wide.get() { 240 } else { 135 }, ed.painted.with(|p| p.len()))))
    };
    view! {
        <div class="strip">
            <For each=move || 0..n.get() key=|i| *i let:i>
                <button class="shot" class:on=move || ed.scene.get() == i aria-pressed=move || (ed.scene.get() == i).to_string() title=move || scene_name(ed, i) on:click=move |_| ed.look(i, Moment::Start)>
                    <img src=move || shot(i) alt="" /><i>{i + 1}</i>
                </button>
            </For>
        </div>
        <div class="row tight">
            <b>{move || scene_name(ed, ed.scene.get())}</b>
            <span class="grow"></span>
            <button class="quiet" disabled=move || ed.scene.get() == 0 on:click=move |_| shift(-1)>"Earlier"</button>
            <button class="quiet" disabled=move || { ed.scene.get() + 1 >= n.get() } on:click=move |_| shift(1)>"Later"</button>
            <button class="quiet" on:click=move |_| add_scene(ed, ed.scene.get_untracked() + 1)>"New scene after it"</button>
            <button class="quiet" disabled=move || { n.get() < 2 } on:click=move |_| {
                let i = ed.scene.get_untracked();
                ed.here.set(Moment::Start);
                ed.change(|s| drop(s.scenes.remove(i)));
                ed.app.offer(format!("Scene {} is removed.", i + 1), "Undo", move || ed.undo());
            }>"Remove scene"</button>
        </div>
    }
}

/// Where the scene plays: place, time of day, how it starts.
#[component]
fn PlaceRow(open: RwSignal<Open>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let sc = Memo::new(move |_| ed.script.with(|s| s.scenes.get(ed.scene.get()).map(|s| (s.bg.clone(), s.args.clone())).unwrap_or_default()));
    let entry = move || {
        let (bg, a) = sc.get();
        ["era", "style"].iter().filter_map(|k| a.get(*k).map(|v| format!("{k}={v}"))).fold(bg, |s, x| format!("{s} {x}"))
    };
    let name = move || {
        let e = entry();
        if sc.get().0 == "photo" {
            return "Real picture".into();
        }
        catalog::PLACES.iter().find(|p| p.0 == e).or(catalog::PLACES.iter().find(|p| catalog::place(p.0).0 == sc.get().0)).map_or(e, |p| p.1.to_string())
    };
    let flip = move |k: &'static str| change_scene(ed, |s| {
        let was = s.args.remove(k).is_some();
        if matches!(k, "night" | "dusk" | "dawn") {
            for x in ["night", "dusk", "dawn"] {
                s.args.remove(x);
            }
        }
        if !was {
            s.args.insert(k.into(), "1".into());
        }
    });
    view! {
        <div class="panel place">
            <button class="where" title="Choose another place" on:click=move |_| open.set(Open::Place)>
                <img src=move || match sc.get().1.get("file") {
                    Some(f) => format!("/api/photos/{}?w=240", api::enc(f)),
                    None => format!("/api/place?bg={}&style={}", api::enc(&entry()), ed.style()),
                } alt="" />
                <span><small>"Place"</small><b>{name}</b></span>
            </button>
            <div class="chips">
                {move || (sc.get().0 == "room" && sc.get().1.contains_key("style")).then(|| view! { <button class="chip" class:on=move || sc.get().1.contains_key("furnished") on:click=move |_| flip("furnished")>"Furniture"</button> })}
                {move || (!is_drawing(&sc.get().0)).then(|| catalog::WEATHER.iter().map(|(k, n)| view! { <button class="chip" class:on=move || sc.get().1.contains_key(*k) on:click=move |_| flip(k)>{*n}</button> }).collect_view())}
            </div>
            <label class="field small"><span>"The scene starts with"</span>
                <select on:change=move |e| { let v = event_target_value(&e); change_scene(ed, |s| if v.is_empty() { s.args.remove("cut"); } else { s.args.insert("cut".into(), v); }) }>
                    {catalog::CUTS.iter().map(|(k, n)| view! { <option value=*k selected=move || sc.get().1.get("cut").map_or("", String::as_str) == *k>{*n}</option> }).collect_view()}
                </select>
            </label>
        </div>
    }
}

/// The words of the scene; where something happens there is a dot below.
#[component]
fn Moments() -> impl IntoView {
    let ed = expect_context::<Ed>();
    let lines = move || ed.script.with(|s| s.scenes.get(ed.scene.get()).cloned().unwrap_or_default());
    let now = Memo::new(move |_| ed.playing.get().then(|| ed.moment_at(ed.t.get())));
    view! {
        <div class="panel moments">
            <h3>"1. Pick a moment"</h3>
            {move || {
                let sc = lines();
                let i = ed.scene.get();
                let dots = |v: &[Cue]| { let mut k: Vec<_> = v.iter().map(sign).collect(); k.dedup(); k.truncate(4); k.into_iter().map(|k| view! { <i class=k></i> }).collect_view() };
                let tips = |v: &[Cue]| v.iter().map(|c| say(&sc, c)).collect::<Vec<_>>().join("\n");
                let chip = |m: Moment, t: String, v: &[Cue], extra: &'static str| view! {
                    <button class=format!("word {extra}") class:on=move || ed.here.get() == m class:now=move || now.get() == Some((i, m)) title=tips(v) aria-pressed=move || (ed.here.get() == m).to_string() aria-label=(extra == "after").then_some("After the last word") on:click=move |_| ed.look(i, m)>{t}<span class="dots">{dots(v)}</span></button>
                };
                view! {
                    <div class="line">{chip(Moment::Start, "Before the first word".into(), &sc.setup, "start")}</div>
                    {sc.lines.iter().enumerate().map(|(l, line)| view! {
                        <div class="line">
                            {line.words.iter().enumerate().map(|(w, x)| chip(Moment::Word(l, w), x.text.clone(), &x.cues, "")).collect_view()}
                            {chip(Moment::Word(l, line.words.len()), "\u{2026}".into(), &line.tail, "after")}
                        </div>
                    }).collect_view()}
                }
            }}
            <p class="hint legend"><i class="in"></i>"appears "<i class="act"></i>"does something "<i class="out"></i>"leaves "<i class="snd"></i>"sound "<i class="cam"></i>"camera"</p>
        </div>
    }
}

#[component]
fn Here(open: RwSignal<Open>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let scene = move || ed.script.with(|s| s.scenes.get(ed.scene.get()).cloned().unwrap_or_default());
    let word = move || match ed.here.get() {
        Moment::Start => None,
        Moment::Word(l, w) => ed.script.with(|s| s.scenes.get(ed.scene.get()).and_then(|s| s.lines.get(l)).map(|l| l.words.get(w).map(|w| (w.text.clone(), w.say.clone())))),
    };
    let title = move || match (ed.here.get(), word()) {
        (Moment::Start, _) => "2. When the scene starts".to_string(),
        (_, Some(Some((w, _)))) => format!("2. When the voice says \u{201c}{}\u{201d}", w.trim_end_matches(['.', ',', '!', '?', ';', ':'])),
        _ => "2. After the last word of this sentence".to_string(),
    };
    let remove = move |k: usize| {
        let m = ed.here.get_untracked();
        change_scene(ed, |sc| {
            let Some(c) = edit::at(sc, m).get(k).cloned() else { return };
            if let Cue::Enter { id, .. } = &c {
                // without its entrance, what it does later makes no sense
                edit::remove_id(sc, id);
            } else if let Some(v) = edit::at_mut(sc, m) {
                v.remove(k);
            }
        });
    };
    let volume = move |k: usize, v: String| {
        let m = ed.here.get_untracked();
        change_scene(ed, |sc| if let Some(Cue::Sfx { args, .. }) = edit::at_mut(sc, m).and_then(|v| v.get_mut(k)) { args.insert("gain".into(), v); });
    };
    let spoken = move |v: String| {
        let (i, m) = (ed.scene.get_untracked(), ed.here.get_untracked());
        ed.change(|s| if let (Moment::Word(l, w), Some(sc)) = (m, s.scenes.get_mut(i)) {
            if let Some(x) = sc.lines.get_mut(l).and_then(|l| l.words.get_mut(w)) {
                let v = v.trim();
                x.say = (!v.is_empty() && v != x.text).then(|| v.split_whitespace().collect::<Vec<_>>().join(" "));
            }
        });
    };
    let cast = move || on_stage(ed);
    view! {
        <div class="panel here">
            <h3>{title}</h3>
            <ul class="cues">
                {move || {
                    let sc = scene();
                    let list = edit::at(&sc, ed.here.get()).to_vec();
                    if list.is_empty() {
                        return view! { <li class="none">"Nothing new happens here yet."</li> }.into_any();
                    }
                    list.iter().enumerate().map(|(k, c)| {
                        let id = match c { Cue::Enter { id, .. } | Cue::Change { id, .. } => Some(id.clone()), _ => None };
                        let gain = match c { Cue::Sfx { name, args } if name != "hush" => Some(args.get("gain").cloned().unwrap_or("1".into())), _ => None };
                        view! {
                            <li>
                                <i class=sign(c)></i>
                                <button class="text" on:click=move |_| if id.is_some() { ed.thing.set(id.clone()) }>{say(&sc, c)}</button>
                                {gain.map(|g| view! { <input type="range" title="How loud" aria-label="How loud" min="0.1" max="1.6" step="0.1" value=g on:change=move |e| volume(k, event_target_value(&e)) /> })}
                                <button class="round" title="Remove this" on:click=move |_| remove(k)>"\u{2715}"</button>
                            </li>
                        }
                    }).collect_view().into_any()
                }}
            </ul>
            <div class="adds">
                <button class="second" on:click=move |_| open.set(Open::Show)>"Show something"</button>
                <button class="second" on:click=move |_| open.set(Open::Sound)>"Add a sound"</button>
                <button class="second" on:click=move |_| open.set(Open::Camera)>"Move the camera"</button>
            </div>
            {move || word().flatten().map(|(t, s)| view! {
                <label class="field small"><span>"Does the voice say this word wrong? Write it the way it sounds."</span>
                    <input type="text" placeholder=t prop:value=s.unwrap_or_default() on:change=move |e| spoken(event_target_value(&e)) />
                </label>
            })}
            <h3>"3. Change what you see"</h3>
            <div class="cast">
                {move || {
                    let sc = scene();
                    let v = cast();
                    if v.is_empty() {
                        return view! { <p class="hint">"The stage is empty at this moment."</p> }.into_any();
                    }
                    v.into_iter().map(|(id, kind, args)| {
                        let (a, b) = (id.clone(), id.clone());
                        view! {
                            <button class="mini named" class:on=move || ed.thing.get().as_ref() == Some(&a) on:click=move |_| ed.thing.set(Some(b.clone()))>
                                <img src=picture(ed, &kind, &args) alt="" />
                                <span>{thing_name(&sc, &id)}</span>
                            </button>
                        }
                    }).collect_view().into_any()
                }}
            </div>
            <Inspector open=open />
        </div>
    }
}

/// Everything that can be changed about the chosen thing.
#[component]
fn Inspector(open: RwSignal<Open>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    // (id, kind, arguments now) of the chosen thing, if it is on stage
    let it = Memo::new(move |_| ed.thing.get().and_then(|id| on_stage(ed).into_iter().find(|x| x.0 == id)));
    let who = Memo::new(move |_| it.get().map(|x| (x.0, x.1)));
    // changes count for the whole scene, or from this word on
    let whole = RwSignal::new(true);
    Effect::new(move |_| whole.set(ed.here.get() == Moment::Start));
    let put = move |k: &'static str, v: String| {
        let Some((id, _)) = who.get_untracked() else { return };
        let m = if whole.get_untracked() { Moment::Start } else { ed.here.get_untracked() };
        change_scene(ed, |sc| {
            if m == Moment::Start {
                edit::forget(sc, &id, k);
            }
            edit::adjust(sc, m, &id, |a| {
                if v.is_empty() { a.remove(k); } else { a.insert(k.into(), v.clone()); }
            });
        });
    };
    let val = move |k: &'static str| Signal::derive(move || it.with(|i| i.as_ref().and_then(|i| i.2.get(k).cloned()).unwrap_or_default()));
    let go = move |slot: String| {
        let Some((id, _)) = who.get_untracked() else { return };
        let here = ed.here.get_untracked();
        change_scene(ed, |sc| {
            let entered = edit::at(sc, here).iter().any(|c| matches!(c, Cue::Enter { id: i, .. } if *i == id));
            if whole.get_untracked() || entered {
                edit::forget(sc, &id, "to");
                edit::adjust(sc, Moment::Start, &id, |a| {
                    a.insert("at".into(), slot);
                    a.remove("dx");
                    a.remove("dy");
                });
            } else {
                edit::adjust(sc, here, &id, |a| drop(a.insert("to".into(), slot)));
            }
        });
    };
    let leave = move |how: String| {
        let Some((id, _)) = who.get_untracked() else { return };
        let m = ed.here.get_untracked();
        change_scene(ed, |sc| if let Some(v) = edit::at_mut(sc, m) {
            let args = if how.is_empty() { Args::new() } else { Args::from([(how, "1".to_string())]) };
            v.push(Cue::Exit { id, args });
        });
    };
    let speak = move |t: String| {
        let Some((id, _)) = who.get_untracked() else { return };
        if t.trim().is_empty() {
            return;
        }
        let m = ed.here.get_untracked();
        change_scene(ed, |sc| {
            let name = edit::free_id(sc, "bubble");
            let args = Args::from([("on".to_string(), id), ("text".to_string(), t.trim().to_string())]);
            if let Some(v) = edit::at_mut(sc, m) {
                v.push(Cue::Enter { id: name, kind: "bubble".into(), args });
            }
        });
    };
    view! {
        {move || who.get().map(|(id, kind)| {
            let sc = ed.script.with_untracked(|s| s.scenes.get(ed.scene.get_untracked()).cloned().unwrap_or_default());
            let name = thing_name(&sc, &id);
            let person = kind == "person";
            let alive = person || catalog::ANIMALS.iter().any(|a| a.0 == kind);
            let card = catalog::CARDS.iter().find(|c| c.0 == kind);
            let attached = val("on");
            let gone = id.clone();
            view! {
                <div class="inspect">
                    <header>
                        <h3>{name}</h3>
                        {move || (ed.here.get() != Moment::Start).then(|| view! {
                            <div class="flip words">
                                <button class:on=move || whole.get() on:click=move |_| whole.set(true)>"In the whole scene"</button>
                                <button class:on=move || !whole.get() on:click=move |_| whole.set(false)>"From this word on"</button>
                            </div>
                        })}
                    </header>
                    {card.map(|c| view! {
                        <div class="fields">{c.2.iter().map(|(k, label, hint)| view! { <Line label=*label hint=*hint value=val(k) set=Callback::new(move |v| put(k, v)) /> }).collect_view()}</div>
                    })}
                    {(kind == "crowd").then(|| view! {
                        <div class="label">"Who"</div>
                        <Chips options=CROWDS value=Signal::derive(move || { let v = val("of").get(); if v.is_empty() { "emu".into() } else { v } }) pick=Callback::new(move |v| put("of", v)) />
                        <Slide label="How many" min=2.0 max=24.0 step=1.0 value=Signal::derive(move || val("n").get().parse().unwrap_or(8.0)) set=Callback::new(move |v: f32| put("n", format!("{v:.0}"))) />
                    })}
                    {(kind == "text").then(|| view! { <Switch label="As a rubber stamp" on=Signal::derive(move || !val("stamp").get().is_empty()) set=Callback::new(move |v: bool| put("stamp", if v { "1".into() } else { String::new() })) /> })}
                    {person.then(|| view! {
                        <div class="label">"Face"</div>
                        <LookGrid options=catalog::FACES arg="face" none="neutral" args=Signal::derive(move || it.get().map(|i| i.2).unwrap_or_default()) pick=Callback::new(move |v| put("face", v)) />
                        <div class="label">"What it does"</div>
                        <LookGrid options=catalog::POSES arg="pose" none="stand" args=Signal::derive(move || it.get().map(|i| i.2).unwrap_or_default()) pick=Callback::new(move |v| put("pose", v)) />
                        <div class="row tight hand">
                            <span class="label">"In the hand"</span>
                            <button class="second" on:click=move |_| open.set(Open::Hold)>{move || { let h = val("hold").get(); if h.is_empty() || h == "0" { "Give it something".to_string() } else { catalog::name_of(&h) } }}</button>
                            {move || { let h = val("hold").get(); (!h.is_empty() && h != "0").then(|| view! { <button class="quiet" on:click=move |_| put("hold", if whole.get_untracked() { String::new() } else { "0".into() })>"Take it away"</button> }) }}
                        </div>
                    })}
                    {alive.then(|| view! {
                        <label class="field"><span>"Let it say something"</span>
                            <input type="text" placeholder="This is fine." on:change=move |e| { speak(event_target_value(&e)); event_target::<web_sys::HtmlInputElement>(&e).set_value("") } on:keydown=|e| if e.key() == "Enter" { blur(&e) } />
                        </label>
                    })}
                    {move || attached.get().is_empty().then(|| view! { <SpotGrid value=Signal::derive(move || it.with(|i| i.as_ref().map(|i| i.2.get("to").or(i.2.get("at")).cloned().unwrap_or("c".into())).unwrap_or_default())) pick=Callback::new(go) /> })}
                    <Slide label="Size" min=0.3 max=2.6 step=0.05 value=Signal::derive(move || val("s").get().parse().unwrap_or(1.0)) set=Callback::new(move |v: f32| put("s", if (v - 1.0).abs() < 0.02 { String::new() } else { format!("{v:.2}") })) />
                    <div class="chips">
                        {catalog::EXTRAS.iter().map(|(k, n)| view! { <button class="chip" class:on=move || !matches!(val(k).get().as_str(), "" | "0") on:click=move |_| { let on = !matches!(val(k).get_untracked().as_str(), "" | "0"); put(k, if !on { "1".into() } else if whole.get_untracked() { String::new() } else { "0".into() }) }>{*n}</button> }).collect_view()}
                    </div>
                    {person.then(|| view! { <Dress id=id.clone() /> })}
                    <div class="row tight">
                        <label class="field small"><span>"It comes in like this"</span>
                            <select on:change=move |e| { let v = event_target_value(&e); let Some((id, _)) = who.get_untracked() else { return }; change_scene(ed, |sc| if let Some(a) = edit::entry_args(sc, &id) { if v == "pop" { a.remove("in"); } else { a.insert("in".into(), v); } }) }>
                                {catalog::ENTRANCES.iter().map(|(k, n)| view! { <option value=*k selected=move || { let v = val("in").get(); v == *k || v.is_empty() && *k == "pop" }>{*n}</option> }).collect_view()}
                            </select>
                        </label>
                        {move || (ed.here.get() != Moment::Start).then(|| view! {
                            <label class="field small"><span>"At this word it"</span>
                                <select prop:value="-" on:change=move |e| { let v = event_target_value(&e); if v != "-" { leave(v) } }>
                                    <option value="-">"stays"</option>
                                    {catalog::LEAVES.iter().map(|(k, n)| view! { <option value=*k>{n.to_lowercase()}</option> }).collect_view()}
                                </select>
                            </label>
                        })}
                        <span class="grow"></span>
                        <button class="quiet danger" on:click=move |_| { let g = gone.clone(); ed.thing.set(None); change_scene(ed, |sc| edit::remove_id(sc, &g)) }>"Remove it from the scene"</button>
                    </div>
                </div>
            }
        })}
    }
}

/// Faces or poses as pictures of this very person.
#[component]
fn LookGrid(options: &'static [Named], arg: &'static str, none: &'static str, args: Signal<Args>, pick: Callback<String>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let dress = Memo::new(move |_| looks(&args.get(), &DRESS));
    let now = Memo::new(move |_| args.with(|a| a.get(arg).cloned().unwrap_or(none.into())));
    view! {
        <div class="looks" class:heads=arg == "face">
            {options.iter().map(|(k, n)| view! {
                <button class="mini" class:on=move || now.get() == *k title=*n on:click=move |_| pick.run(k.to_string())>
                    <img loading="lazy" src=move || portrait("person", &format!("{} {arg}={k}", dress.get()), &ed.style(), 160) alt=*n />
                    <span>{*n}</span>
                </button>
            }).collect_view()}
        </div>
    }
}

/// A small stage: click where the thing should be.
#[component]
fn SpotGrid(#[prop(into)] value: Signal<String>, pick: Callback<String>) -> impl IntoView {
    view! {
        <div class="label">"Where"</div>
        <div class="stage">
            {catalog::HEIGHTS.iter().rev().map(|(h, hn)| catalog::SPOTS.iter().map(|(x, xn)| {
                let slot = if h.is_empty() { x.to_string() } else { format!("{x}.{h}") };
                let (a, b) = (slot.clone(), slot);
                view! { <button title=format!("{xn}, {}", hn.to_lowercase()) class:on=move || value.get() == a class:ground=h.is_empty() on:click=move |_| pick.run(b.clone())></button> }
            }).collect_view()).collect_view()}
        </div>
    }
}

/// Clothes, hat, hair. A character with a name keeps them in the whole video.
#[component]
fn Dress(id: String) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let open = RwSignal::new(false);
    let id = StoredValue::new(id);
    let kind = Memo::new(move |_| ed.script.with(|s| s.scenes.get(ed.scene.get()).and_then(|sc| edit::cues(sc).find_map(|c| match c { Cue::Enter { id: i, kind, .. } if *i == id.get_value() => Some(kind.clone()), _ => None }))).unwrap_or_default());
    let args = Memo::new(move |_| on_stage(ed).into_iter().find(|x| x.0 == id.get_value()).map(|x| x.2).unwrap_or_default());
    let put = move |k: &'static str, v: String| {
        let name = kind.get_untracked();
        let shared = ed.app.boot.with_untracked(|b| b.cast.get(&name).cloned());
        let i = ed.scene.get_untracked();
        ed.change(|s| {
            let own = s.cast.get(&name).cloned().or(shared);
            if let Some((base, mut a)) = own {
                a.insert(k.into(), v.clone());
                s.cast.insert(name, (base, a));
                if let Some(e) = s.scenes.get_mut(i).and_then(|sc| edit::entry_args(sc, &id.get_value())) {
                    e.remove(k);
                }
            } else if let Some(e) = s.scenes.get_mut(i).and_then(|sc| edit::entry_args(sc, &id.get_value())) {
                e.insert(k.into(), v);
            }
        });
    };
    let val = move |k: &'static str| Signal::derive(move || args.with(|a| a.get(k).cloned().unwrap_or_default()));
    let row = move |label: &'static str, k: &'static str, options: &'static [Named]| view! {
        <div class="label">{label}</div>
        <Chips options=options value=val(k) pick=Callback::new(move |v| put(k, v)) />
    };
    let colors = move |label: &'static str, k: &'static str| view! {
        <div class="label">{label}</div>
        <div class="swatches">{catalog::COLORS.iter().map(|(n, c)| view! { <button title=*n style:background=format!("#{c}") class:on=move || val(k).get() == *n on:click=move |_| put(k, n.to_string())></button> }).collect_view()}</div>
    };
    view! {
        <button class="quiet" on:click=move |_| open.update(|o| *o = !*o)>{move || if open.get() { "Hide clothes and hair" } else { "Clothes, hat and hair (in the whole video)" }}</button>
        {move || open.get().then(|| view! {
            <div class="dress">
                {row("Clothes", "wear", catalog::WEAR)}
                {colors("Colour of the clothes", "top")}
                {row("Hat", "hat", catalog::HATS)}
                {row("Haircut", "style", catalog::HAIRCUTS)}
                {colors("Hair", "hair")}
                {row("Beard", "beard", catalog::BEARDS)}
                <div class="label">"Skin"</div>
                <div class="swatches">{[("5", "f3d9c0"), ("0", "f6cfa8"), ("1", "e9b58a"), ("2", "c98d62"), ("3", "9a633f"), ("4", "6f452c")].into_iter().map(|(n, c)| view! { <button title="Skin" style:background=format!("#{c}") class:on=move || val("skin").get() == n on:click=move |_| put("skin", n.to_string())></button> }).collect_view()}</div>
                <Switch label="Glasses" on=Signal::derive(move || !matches!(val("glasses").get().as_str(), "" | "0")) set=Callback::new(move |v: bool| put("glasses", if v { "1".into() } else { "0".into() })) />
                <Slide label="Round belly" min=0.8 max=1.6 step=0.05 value=Signal::derive(move || val("fat").get().parse().unwrap_or(1.0)) set=Callback::new(move |v: f32| put("fat", format!("{v:.2}"))) />
            </div>
        })}
    }
}

// ---- windows ----

/// So many things to choose from are on one page of a window, and so many places.
const TILES: usize = 40;
const SPOTS: usize = 15;

/// The search in a window found nothing.
#[component]
fn Nothing() -> impl IntoView {
    view! { <p class="hint">"Nothing fits these words. Try another one."</p> }
}

const TABS: [&str; 6] = ["People", "Animals", "Things", "Words", "Effects", "Symbols"];

/// Everything that can come on stage.
#[component]
fn ShowDialog(close: Callback<()>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let tab = RwSignal::new(0usize);
    let find = RwSignal::new(String::new());
    let add = Callback::new(move |(kind, mut args): (String, Args)| {
        let m = ed.here.get_untracked();
        // the first free place, people first left and right
        let busy: Vec<String> = untrack(|| on_stage(ed)).into_iter().filter_map(|x| x.2.get("to").or(x.2.get("at")).cloned()).collect();
        let free = ["r", "l", "c", "rr", "ll", "cr", "cl"].into_iter().find(|s| !busy.iter().any(|b| b == s)).unwrap_or("c");
        let mut chosen = String::new();
        change_scene(ed, |sc| {
            let id = edit::free_id(sc, &kind);
            chosen = id.clone();
            let card = catalog::CARDS.iter().any(|c| c.0 == kind);
            let effect = catalog::EFFECTS.iter().any(|c| c.0 == kind);
            let host = edit::cues(sc).find_map(|c| match c { Cue::Enter { id, .. } => Some(id.clone()), _ => None });
            if kind == "bubble" {
                if let Some(h) = ed.thing.get_untracked().or(host) {
                    args.insert("on".into(), h);
                }
            } else {
                args.insert("at".into(), if card { "c.top".into() } else if effect { "c.mid".into() } else if kind.starts_with("icon:") { "c.mid".into() } else { free.to_string() });
            }
            if let Some(v) = edit::at_mut(sc, m) {
                v.push(Cue::Enter { id, kind, args });
            }
        });
        ed.thing.set(Some(chosen));
        close.run(());
    });
    let tile = move |(kind, name, args): (String, String, Args)| {
        let (k, a) = (kind.clone(), args.clone());
        view! {
            <button class="mini named" on:click=move |_| add.run((k.clone(), a.clone()))>
                <img loading="lazy" src=portrait(&kind, "", &ed.style(), 160) alt="" /><span>{name}</span>
            </button>
        }
    };
    let all = Memo::new(move |_| {
        let q = find.get().trim().to_lowercase();
        let named = |n: &String| (n.clone(), catalog::name_of(n), Args::new());
        let fits = |n: &str| q.is_empty() || n.to_lowercase().contains(&q);
        let plain = |v: &[Named]| v.iter().map(|x| (x.0.to_string(), x.1.to_string(), Args::new())).collect::<Vec<_>>();
        let mut v: Vec<(String, String, Args)> = match tab.get() {
            0 => {
                let own: Vec<String> = ed.script.with(|s| s.cast.keys().cloned().collect());
                let all = ed.app.boot.with(|b| b.cast.keys().filter(|k| !own.contains(k)).cloned().collect::<Vec<_>>());
                let crowd = ("crowd".into(), "A crowd".into(), [("of", "person"), ("n", "9"), ("mixed", "1")].into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
                let blank = ("person".into(), "Somebody new".into(), Args::new());
                [blank, crowd].into_iter().chain(own.iter().chain(&all).map(named)).collect()
            }
            1 => plain(catalog::ANIMALS),
            2 => ed.app.boot.with(|b| b.things.iter().map(named).collect()),
            3 => catalog::CARDS.iter().map(|c| (c.0.into(), c.1.into(), c.2.iter().filter(|f| !f.2.is_empty()).map(|f| (f.0.to_string(), f.2.to_string())).collect())).collect(),
            4 => plain(catalog::EFFECTS),
            _ => ed.app.boot.with(|b| b.icons.iter().map(named).collect()),
        };
        v.retain(|x| fits(&x.1) || fits(&x.0));
        v
    });
    let pages = Pages::new(TILES, move || all.with(Vec::len));
    Effect::new(move |_| {
        tab.track();
        find.track();
        pages.first();
    });
    view! {
        <Dialog title="What should appear?" close=close wide=true>
            <div class="row tight">
                <div class="tabs">{TABS.iter().enumerate().map(|(i, t)| view! { <button class:on=move || tab.get() == i aria-pressed=move || (tab.get() == i).to_string() on:click=move |_| tab.set(i)>{*t}</button> }).collect_view()}</div>
                <input type="search" aria-label="Search" placeholder="Search" prop:value=move || find.get() on:input=move |e| find.set(event_target_value(&e)) />
            </div>
            <div class="tiles">{move || pages.cut(all.get()).into_iter().map(tile).collect_view()}{move || all.with(Vec::is_empty).then(|| view! { <Nothing /> })}</div>
            <Turn pages=pages what="things" />
        </Dialog>
    }
}

/// Something for the hand.
#[component]
fn HoldDialog(close: Callback<()>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let find = RwSignal::new(String::new());
    let pick = Callback::new(move |k: String| {
        let Some(id) = ed.thing.get_untracked() else { return };
        let m = ed.here.get_untracked();
        change_scene(ed, |sc| edit::adjust(sc, m, &id, |a| {
            a.insert("hold".into(), k);
            if !a.contains_key("pose") {
                a.insert("pose".into(), "hold".into());
            }
        }));
        close.run(());
    });
    let all = Memo::new(move |_| {
        let q = find.get().trim().to_lowercase();
        ed.app.boot.with(|b| b.things.iter().chain(&b.icons).filter(|n| q.is_empty() || catalog::name_of(n).to_lowercase().contains(&q)).cloned().collect::<Vec<_>>())
    });
    let pages = Pages::new(TILES, move || all.with(Vec::len));
    Effect::new(move |_| {
        find.track();
        pages.first();
    });
    view! {
        <Dialog title="What should it hold?" close=close wide=true>
            <input type="search" aria-label="Search" placeholder="Search" prop:value=move || find.get() on:input=move |e| find.set(event_target_value(&e)) />
            <div class="tiles">
                {move || pages.cut(all.get()).into_iter().map(|n| { let k = n.clone(); view! {
                    <button class="mini named" on:click=move |_| pick.run(k.clone())><img loading="lazy" src=portrait(&n, "", &ed.style(), 160) alt="" /><span>{catalog::name_of(&n)}</span></button>
                }}).collect_view()}
                {move || all.with(Vec::is_empty).then(|| view! { <Nothing /> })}
            </div>
            <Turn pages=pages what="things" />
        </Dialog>
    }
}

#[component]
fn SoundDialog(close: Callback<()>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let add = move |n: String| {
        let m = ed.here.get_untracked();
        change_scene(ed, |sc| if let Some(v) = edit::at_mut(sc, m) { v.push(Cue::Sfx { name: n, args: Args::new() }) });
        close.run(());
    };
    ed.app.hush_after();
    let sounds = ed.app.boot.with_untracked(|b| b.sounds.clone());
    view! {
        <Dialog title="Which sound?" close=close>
            <div class="voices">
                {sounds.into_iter().map(|n| {
                    let (k, url, name) = (n.clone(), format!("/api/effect/{n}"), catalog::name_of(&n));
                    let quiet = n == "hush";
                    view! {
                        <div class="voice">
                            {(!quiet).then(|| view! { <Listen url=url name=name /> })}
                            <button class="pick" on:click=move |_| add(k.clone())><b>{if quiet { "Stop the music for a moment".to_string() } else { catalog::name_of(&n) }}</b></button>
                        </div>
                    }
                }).collect_view()}
            </div>
        </Dialog>
    }
}

#[component]
fn CameraDialog(close: Callback<()>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let add = Callback::new(move |a: Vec<(&'static str, String)>| {
        let m = ed.here.get_untracked();
        change_scene(ed, |sc| if let Some(v) = edit::at_mut(sc, m) {
            v.retain(|c| !matches!(c, Cue::Camera(_)));
            v.push(Cue::Camera(a.into_iter().map(|(k, v)| (k.to_string(), v)).collect()));
        });
        close.run(());
    });
    let sc = untrack(|| ed.script.with(|s| s.scenes.get(ed.scene.get()).cloned().unwrap_or_default()));
    let on = untrack(|| on_stage(ed));
    view! {
        <Dialog title="What should the camera do?" close=close>
            <div class="adds column">
                {on.into_iter().filter(|x| !catalog::CARDS.iter().any(|c| c.0 == x.1)).map(|(id, _, _)| { let i = id.clone(); view! { <button class="second" on:click=move |_| add.run(vec![("zoom", "1.45".into()), ("on", i.clone())])>{format!("Go close to {}", thing_name(&sc, &id))}</button> }}).collect_view()}
                <button class="second" on:click=move |_| add.run(vec![("punch", "1".into())])>"Jump a little closer (for a joke)"</button>
                <button class="second" on:click=move |_| add.run(vec![("shake", "1".into())])>"Shake (for a bang)"</button>
                <button class="second" on:click=move |_| add.run(vec![("reset", "1".into())])>"Show everything again"</button>
            </div>
        </Dialog>
    }
}

#[component]
fn PlaceDialog(close: Callback<()>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let pick = move |p: &'static str| {
        let (bg, args) = catalog::place(p);
        change_scene(ed, |s| move_to(s, bg, args));
        close.run(());
    };
    let photo = RwSignal::new(false);
    let picked = Callback::new(move |k: studio_api::Kept| {
        // in a video from the user's own pictures all of them are seen whole
        let own = ed.script.with_untracked(|s| s.get("pictures") == studio_api::domain::album::OWN).then(|| ("fit".to_string(), "whole".to_string()));
        change_scene(ed, |s| move_to(s, "photo".into(), [("file".to_string(), k.file), ("credit".to_string(), k.credit.replace('"', "'"))].into_iter().chain(own).collect()));
        close.run(());
    });
    let find = RwSignal::new(String::new());
    let all = Memo::new(move |_| {
        let q = find.get().trim().to_lowercase();
        catalog::PLACES.iter().filter(|p| q.is_empty() || p.1.to_lowercase().contains(&q)).copied().collect::<Vec<_>>()
    });
    let pages = Pages::new(SPOTS, move || all.with(Vec::len));
    Effect::new(move |_| {
        find.track();
        pages.first();
    });
    let list = move || {
        pages.cut(all.get()).into_iter().map(|(p, n)| view! {
            <button on:click=move |_| pick(p)><img loading="lazy" src=format!("/api/place?bg={}&style={}", api::enc(p), ed.style()) alt="" /><span>{n}</span></button>
        }).collect_view()
    };
    // one window at a time: closing the pictures leads back to the places
    move || if photo.get() {
        view! { <PhotoDialog close=Callback::new(move |()| photo.set(false)) pick=picked /> }.into_any()
    } else {
        view! {
            <Dialog title="Where does it happen?" close=close wide=true>
                <div class="find">
                    <input type="search" aria-label="Search" placeholder="Search" prop:value=move || find.get() on:input=move |e| find.set(event_target_value(&e)) />
                    <button class="second" on:click=move |_| photo.set(true)>"Use a real picture"</button>
                </div>
                <div class="places">{list}{move || all.with(Vec::is_empty).then(|| view! { <Nothing /> })}</div>
                <Turn pages=pages what="places" />
            </Dialog>
        }.into_any()
    }
}
