//! What belongs to one kind of scene: the two sides, the phone, the real picture.
use super::Ed;
use super::words::thing_name;
use crate::api;
use crate::parts::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::Kept;
use studio_api::domain::catalog::{self, Named};
use studio_api::domain::edit;
use studio_api::domain::script::{Args, Cue, SceneSrc};

const MOVES: &[Named] = &[("in", "Closer"), ("out", "Further away"), ("left", "To the left"), ("right", "To the right"), ("still", "Not at all")];

fn change_scene(ed: Ed, f: impl FnOnce(&mut SceneSrc)) {
    let i = ed.scene.get_untracked();
    ed.change(|s| if let Some(sc) = s.scenes.get_mut(i) { f(sc) });
}

/// Settings that only this kind of place has.
#[component]
pub fn SceneSettings() -> impl IntoView {
    let ed = expect_context::<Ed>();
    let sc = Memo::new(move |_| ed.script.with(|s| s.scenes.get(ed.scene.get()).map(|s| (s.bg.clone(), s.args.clone())).unwrap_or_default()));
    let kind = Memo::new(move |_| sc.with(|s| s.0.clone()));
    let val = move |k: &'static str| Signal::derive(move || sc.with(|s| s.1.get(k).cloned().unwrap_or_default()));
    let put = move |k: &'static str| Callback::new(move |v: String| change_scene(ed, |s| if v.trim().is_empty() { s.args.remove(k); } else { s.args.insert(k.into(), v.trim().replace('"', "")); }));
    let choosing = RwSignal::new(false);
    let picked = Callback::new(move |k: Kept| {
        choosing.set(false);
        change_scene(ed, |s| {
            s.args.insert("file".into(), k.file);
            s.args.insert("credit".into(), k.credit.replace('"', "'"));
        });
    });
    // a place inside a place: "room style=kitchen furnished=1"
    let half = move |label: &'static str, k: &'static str| {
        let now = Signal::derive(move || {
            let (bg, a) = catalog::place(&val(k).get());
            let style = a.get("style").or(a.get("era")).cloned();
            catalog::PLACES.iter().find(|p| { let (b, x) = catalog::place(p.0); b == bg && x.get("style").or(x.get("era")).cloned() == style }).map_or("", |p| p.0)
        });
        view! {
            <label class="field"><span>{label}</span>
                <select on:change=move |e| { let v = event_target_value(&e); put(k).run(if v.starts_with("room") { format!("{v} furnished=1") } else { v }) }>
                    {catalog::PLACES.iter().filter(|p| !p.0.starts_with("split") && !p.0.starts_with("chat")).map(|(p, n)| view! { <option value=*p selected=move || now.get() == *p>{*n}</option> }).collect_view()}
                </select>
            </label>
        }
    };
    move || match kind.get().as_str() {
        "split" => view! {
            <div class="panel">
                <h3>"The two sides"</h3>
                <div class="two">
                    <Line label="Left side" value=val("a") set=put("a") hint="HIM" />
                    <Line label="Right side" value=val("b") set=put("b") hint="HER" />
                    {half("Place on the left", "left")}
                    {half("Place on the right", "right")}
                </div>
                <Switch label="Show the points" on=Signal::derive(move || !val("score").get().is_empty()) set=Callback::new(move |v: bool| put("score").run(if v { "0-0".into() } else { String::new() })) />
                {move || (!val("score").get().is_empty()).then(|| view! { <Line label="Points when the scene starts (left-right)" value=val("score") set=put("score") hint="1-0" /> })}
            </div>
        }.into_any(),
        "chat" => {
            let people = move || ed.script.with(|s| s.scenes.get(ed.scene.get()).map(|sc| edit::cues(sc).filter_map(|c| match c {
                Cue::Enter { id, .. } => Some((id.clone(), thing_name(sc, id))),
                _ => None,
            }).collect::<Vec<_>>()).unwrap_or_default());
            view! {
                <div class="panel">
                    <h3>"The phone"</h3>
                    <div class="two">
                        <Line label="Name at the top" value=val("title") set=put("title") hint="MOM" />
                        <label class="field"><span>"Whose phone is it? Their messages are on the right."</span>
                            <select on:change=move |e| put("me").run(event_target_value(&e))>
                                {move || people().into_iter().map(|(id, n)| { let k = id.clone(); view! { <option value=id selected=move || val("me").get() == k>{n}</option> } }).collect_view()}
                            </select>
                        </label>
                    </div>
                </div>
            }.into_any()
        }
        "photo" => view! {
            <div class="panel">
                <h3>"The real picture"</h3>
                <div class="photo-now">
                    <img src=move || { let f = val("file").get(); if f.is_empty() { String::new() } else { format!("/api/photos/{}?w=480", api::enc(&f)) } } alt="" />
                    <div>
                        <div class="go"><button class="second" on:click=move |_| choosing.set(true)>"Choose another picture"</button></div>
                        <Line label="Credit in the corner and in the description" value=val("credit") set=put("credit") />
                        <div class="label">"The camera moves"</div>
                        <Chips options=MOVES value=Signal::derive(move || { let m = val("move").get(); if m.is_empty() { "in".into() } else { m } }) pick=put("move") />
                    </div>
                </div>
            </div>
            {move || choosing.get().then(|| view! { <PhotoDialog close=Callback::new(move |()| choosing.set(false)) pick=picked /> })}
        }.into_any(),
        bg => {
            let list = catalog::knobs(bg, &val("show").get());
            if list.is_empty() {
                return ().into_any();
            }
            let bg = bg.to_string();
            view! { <div class="panel"><h3>"The moving drawing"</h3>{list.into_iter().map(|k| view! { <KnobRow bg=bg.clone() knob=k value=sc /> }).collect_view()}</div> }.into_any()
        }
    }
}

/// One setting of a moving drawing: the month, the cities, what it shows.
#[component]
fn KnobRow(bg: String, mut knob: catalog::Knob, value: Memo<(String, Args)>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let (key, most) = (knob.key, knob.most);
    let now = Memo::new(move |_| value.with(|v| v.1.get(key).cloned().unwrap_or_default()));
    if knob.options.is_empty() {
        let on = Signal::derive(move || value.with(|v| v.1.contains_key(key)));
        return view! { <Switch label=knob.label on=on set=Callback::new(move |v: bool| change_scene(ed, |s| if v { s.args.insert(key.into(), "1".into()); } else { s.args.remove(key); })) /> }.into_any();
    }
    let bg = StoredValue::new(bg);
    let pick = move |v: String| change_scene(ed, |s| {
        if most > 1 {
            let mut l: Vec<String> = s.args.get(key).map(|x| x.split('|').filter(|x| !x.is_empty()).map(str::to_string).collect()).unwrap_or_default();
            if l.contains(&v) { l.retain(|x| *x != v) } else { l.push(v) }
            if l.len() > most {
                l.remove(0);
            }
            if l.is_empty() {
                return; // an empty drawing helps nobody
            }
            s.args.insert(key.into(), l.join("|"));
        } else if v.is_empty() {
            s.args.remove(key);
        } else {
            s.args.insert(key.into(), v);
        }
        // the map must show the rivers that were chosen
        if let Some(view) = (bg.get_value() == "map").then(|| catalog::river_view(&s.args[key])).flatten() {
            s.args.extend(catalog::place(&view).1);
        }
    });
    let crowded = knob.options.len() > 12;
    if crowded {
        // what is chosen must not be hidden at the end of a long list
        let l = now.get_untracked();
        knob.options.sort_by_key(|o| !l.split('|').any(|x| x.eq_ignore_ascii_case(&o.0)));
    }
    let on = move |v: &str| now.with(|n| if most > 1 { n.split('|').any(|x| x.eq_ignore_ascii_case(v)) } else { n == v });
    view! {
        <div class="label">{knob.label}{(most > 1).then(|| format!(" (up to {most})"))}</div>
        <div class="chips" class:many=crowded>
            {knob.options.into_iter().map(|(v, n)| { let k = v.clone(); view! { <Chip on=Signal::derive(move || on(&k)) pick=Callback::new(move |()| pick(v.clone()))>{n}</Chip> } }).collect_view()}
        </div>
    }.into_any()
}

/// Looks for free pictures, or takes one from the computer.
#[component]
pub fn PhotoDialog(close: Callback<()>, pick: Callback<Kept>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let words = RwSignal::new(String::new());
    let list = RwSignal::new(Vec::<Kept>::new());
    let state = RwSignal::new("");
    let search = ed.app.boot.with_untracked(|b| b.pictures);
    let load = move || {
        let q = words.get_untracked();
        state.set(if q.trim().is_empty() { "" } else { "Looking for free pictures\u{2026} The archive is slow at times." });
        spawn_local(async move {
            match api::get::<Vec<Kept>>(&format!("/api/photos?q={}", api::enc(q.trim()))).await {
                Ok(v) => {
                    state.try_set(if v.is_empty() && !q.trim().is_empty() { "Nothing that is surely free. Try other words, for example a place and a year." } else { "" });
                    list.try_set(v);
                }
                Err(e) => {
                    state.try_set("");
                    ed.app.oops(e);
                }
            }
        });
    };
    load();
    let take = move |k: Kept| {
        if !k.file.is_empty() {
            return pick.run(k);
        }
        state.set("Fetching the large version\u{2026}");
        spawn_local(async move {
            match api::post::<Kept>("/api/photos", &k.about).await {
                Ok(k) => pick.run(k),
                Err(e) => {
                    state.try_set("");
                    ed.app.oops(e);
                }
            }
        });
    };
    let own = move |e: web_sys::Event| {
        let Some(f) = event_target::<web_sys::HtmlInputElement>(&e).files().and_then(|l| l.get(0)) else { return };
        state.set("Saving your picture\u{2026}");
        spawn_local(async move {
            match api::upload::<Kept>(&format!("/api/photos/own?name={}", api::enc(&f.name())), &f).await {
                Ok(k) => pick.run(k),
                Err(e) => {
                    state.try_set("");
                    ed.app.oops(e);
                }
            }
        });
    };
    view! {
        <Dialog title="Choose a picture" close=close wide=true>
            {search.then(|| view! {
                <div class="row">
                    <input type="search" aria-label="What should be in the picture?" placeholder="For example: Paris street 1890" prop:value=move || words.get() on:input=move |e| words.set(event_target_value(&e)) on:keydown=move |e| if e.key() == "Enter" { load() } />
                    <button class="second" on:click=move |_| load()>"Search"</button>
                </div>
                <p class="hint">"Only pictures that Wikimedia Commons marks as public domain or CC0. Look at the page of the picture when you are not sure."</p>
            })}
            <label class="field"><span>"Or take one from your computer. Use only pictures that you made or may use."</span><input type="file" accept="image/jpeg,image/png" on:change=own /></label>
            {move || (!state.get().is_empty()).then(|| view! { <p class="hint">{state.get()}</p> })}
            <div class="finds">
                {move || list.get().into_iter().map(|k| {
                    let src = if k.file.is_empty() { k.about.thumb.clone() } else { format!("/api/photos/{}?w=360", api::enc(&k.file)) };
                    let (t, c) = (k.about.title.clone(), k.credit.clone());
                    view! { <button disabled=move || !state.get().is_empty() on:click=move |_| take(k.clone())><img loading="lazy" src=src alt="" /><b>{t}</b><small>{c}</small></button> }
                }).collect_view()}
            </div>
        </Dialog>
    }
}

/// A place for the scene; keeps what every place understands.
pub fn move_to(sc: &mut SceneSrc, bg: String, args: Args) {
    sc.args.retain(|k, _| matches!(k.as_str(), "cut" | "night" | "dusk" | "dawn" | "rain" | "snow" | "fog" | "dust" | "tune"));
    if bg == "room" && args.contains_key("style") {
        sc.args.insert("furnished".into(), "1".into());
    }
    sc.bg = bg;
    sc.args.extend(args);
}
