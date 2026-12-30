//! The page "Plug-ins": who does which part of the work, and with which settings.
use crate::api;
use crate::app::app;
use crate::parts::{Line, Sections};
use crate::settings::Tabs;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::BTreeMap;
use studio_api::domain::catalog::Named;
use studio_api::{Boot, Choose, Field, Part, Plug};

/// The parts of the work in groups: only one of them is open.
const GROUPS: [Named; 3] = [("words", "Writing"), ("things", "Facts and pictures"), ("film", "Voice, film and files")];

fn group(part: &str) -> &'static str {
    match part {
        "writer" | "standin" | "translator" => "words",
        "facts" | "pictures" | "painter" => "things",
        _ => "film",
    }
}

/// (it worked, what the plug-in said); None while it is being tested.
type Tests = RwSignal<BTreeMap<String, Option<(bool, String)>>>;

/// What the cards need to change something.
#[derive(Clone, Copy)]
struct Bench {
    parts: RwSignal<Vec<Part>>,
    busy: RwSignal<bool>,
    tests: Tests,
}

impl Bench {
    /// Sends a change and shows the new state. The other pages must know as well
    /// whether there is a writer.
    fn change(self, url: String, value: String) {
        let app = app();
        self.busy.set(true);
        spawn_local(async move {
            match api::put::<Vec<Part>>(&url, &Choose { value }).await {
                Ok(p) => {
                    self.parts.try_set(p);
                    self.tests.try_set(BTreeMap::new());
                    if let Ok(b) = api::get::<Boot>("/api/boot").await {
                        app.boot.set(b);
                    }
                    app.say("Saved. The next video uses it.");
                }
                Err(e) => app.oops(e),
            }
            self.busy.try_set(false);
        });
    }
    fn choose(self, part: &str, plug: &str) {
        self.change(format!("/api/plugs/{part}"), plug.into());
    }
    fn test(self, part: String, plug: String) {
        let name = format!("{part}/{plug}");
        self.tests.update(|t| drop(t.insert(name.clone(), None)));
        spawn_local(async move {
            let r = api::post::<String>(&format!("/api/plugs/{part}/{plug}/test"), &()).await;
            self.tests.try_update(|t| t.insert(name, Some(match r { Ok(t) => (true, t), Err(e) => (false, e) })));
        });
    }
    /// Downloads what is missing, and looks how far it is until it is there.
    fn fetch(self, plug: String) {
        let app = app();
        spawn_local(async move {
            match api::post::<Vec<Part>>(&format!("/api/settings/{plug}/fetch"), &()).await {
                Ok(p) => drop(self.parts.try_set(p)),
                Err(e) => app.oops(e),
            }
            self.watch().await;
        });
    }
    async fn watch(self) {
        let going = || self.parts.try_with_untracked(|p| p.iter().flat_map(|p| &p.plugs).any(|p| !p.fetching.is_empty() && !p.fetching.starts_with("It did not"))).unwrap_or(false);
        while going() {
            gloo_timers::future::TimeoutFuture::new(1500).await;
            if let Ok(p) = api::get::<Vec<Part>>("/api/plugs").await {
                self.parts.try_set(p);
            }
        }
    }
}

#[component]
pub fn PlugIns() -> impl IntoView {
    let app = app();
    app.title("Plug-ins");
    let b = Bench { parts: RwSignal::default(), busy: RwSignal::new(false), tests: RwSignal::default() };
    let open = RwSignal::new("words");
    Effect::new(move |_| {
        // the studio may have been started again with other settings
        app.fresh.track();
        spawn_local(async move {
            match api::get::<Vec<Part>>("/api/plugs").await {
                Ok(p) => drop(b.parts.try_set(p)),
                Err(e) => app.oops(e),
            }
            b.watch().await;
        });
    });
    view! {
        <div class="settings plugs">
            <Tabs on="Plug-ins" about="Every part of the work is done by a plug-in. Choose who does it; the next video uses your choice. Nothing changes by itself: if a plug-in is not ready, the studio says so and waits." />
            {move || {
                let all = b.parts.get();
                if all.is_empty() {
                    return view! { <div class="wait">"Asking the plug-ins\u{2026}"</div> }.into_any();
                }
                // what does not work must not hide behind another tab
                let broken: Vec<(String, &'static str)> = all.iter().filter(|p| p.plugs.iter().any(|x| x.id == p.chosen && !x.problem.is_empty())).map(|p| (p.name.clone(), group(&p.id))).collect();
                let warn = move || {
                    let v: Vec<_> = broken.iter().filter(|b| b.1 != open.get()).cloned().collect();
                    (!v.is_empty()).then(|| view! {
                        <div class="chips">{v.into_iter().map(|(name, g)| view! { <button class="chip" on:click=move |_| open.set(g)>{format!("{name} is not ready")}</button> }).collect_view()}</div>
                    })
                };
                let parts = all.into_iter().map(|p| { let g = group(&p.id); view! { <div class="part" class:hidden=move || open.get() != g>{if p.id == "writer" { view! { <Cards part=p b=b /> }.into_any() } else { view! { <Row part=p b=b /> }.into_any() }}</div> } }).collect_view();
                view! { <Sections names=&GROUPS open=open />{warn}{parts} }.into_any()
            }}
        </div>
    }
}

/// The writer: all choices side by side, because the choice matters most here.
#[component]
fn Cards(part: Part, b: Bench) -> impl IntoView {
    let chosen = part.chosen.clone();
    let off = part.chosen == "none";
    view! {
        <section class="panel">
            <h2>{part.name.clone()}</h2>
            <p class="hint">{part.about.clone()}</p>
            <div class="cards" role="radiogroup" aria-label=part.name.clone()>
                {part.plugs.iter().map(|p| {
                    let on = p.id == chosen;
                    let (id, test) = (p.id.clone(), p.id.clone());
                    view! {
                        <article class="plug" class:on=on>
                            <button class="pick" role="radio" aria-checked=on.to_string() disabled=move || b.busy.get() on:click=move |_| if !on { b.choose("writer", &id) }>
                                <i></i><b>{p.name.clone()}</b>
                                <Badges plug=p.clone() />
                            </button>
                            <p>{p.about.clone()}</p>
                            {
                                let all = view! {
                                    {p.fields.iter().map(|f| view! { <Setting plug=p.id.clone() field=f.clone() b=b /> }).collect_view()}
                                    <Problem plug=p.clone() b=b />
                                    <Test part="writer".to_string() plug=test ready=p.problem.is_empty() b=b />
                                };
                                // only the one that writes shows everything
                                if on { all.into_any() } else { view! { <details><summary>{if p.problem.is_empty() { "Settings and test" } else { "Set it up" }}</summary><div class="inside">{all}</div></details> }.into_any() }
                            }
                        </article>
                    }
                }).collect_view()}
            </div>
            <button class="quiet" disabled=move || b.busy.get() || off on:click=move |_| b.choose("writer", "none")>{if off { "The writer is switched off. You bring your own text." } else { "Switch the writer off" }}</button>
        </section>
    }
}

/// Every other part: one line with a choice.
#[component]
fn Row(part: Part, b: Bench) -> impl IntoView {
    let used = part.plugs.iter().find(|p| p.id == part.chosen).cloned();
    let id = part.id.clone();
    let chosen = part.chosen.clone();
    let fixed = part.plugs.len() < 2 && !part.optional;
    let ready = used.as_ref().is_some_and(|p| p.problem.is_empty());
    view! {
        <section class="panel line">
            <div>
                <h2>{part.name.clone()}{used.clone().map(|p| view! { <Badges plug=p /> })}</h2>
                <p class="hint">{part.about.clone()}</p>
                {used.clone().map(|p| view! { <Problem plug=p b=b /> })}
            </div>
            <div>
                {if fixed {
                    view! { <b class="only">{used.clone().map(|p| p.name)}</b> }.into_any()
                } else {
                    view! {
                        <select aria-label=part.name.clone() disabled=move || b.busy.get() on:change=move |e| b.choose(&id, &event_target_value(&e))>
                            {part.plugs.iter().map(|p| view! { <option value=p.id.clone() selected=p.id == chosen>{if p.problem.is_empty() { p.name.clone() } else { format!("{} (not ready)", p.name) }}</option> }).collect_view()}
                            {part.optional.then(|| view! { <option value="none" selected=chosen == "none">"Nobody"</option> })}
                        </select>
                    }.into_any()
                }}
                {(part.chosen != "none").then(|| view! { <Test part=part.id.clone() plug=part.chosen.clone() ready=ready b=b /> })}
            </div>
        </section>
    }
}

#[component]
fn Badges(plug: Plug) -> impl IntoView {
    view! {
        <span class="badges">
            {(!plug.problem.is_empty()).then(|| view! { <em class="bad">"not ready"</em> })}
            <em>{if plug.online { "over the internet" } else { "on this computer" }}</em>
            <em>{plug.cost.clone()}</em>
        </span>
    }
}

#[component]
fn Setting(plug: String, field: Field, b: Bench) -> impl IntoView {
    let url = format!("/api/settings/{plug}/{}", field.id);
    let value = field.value.clone();
    if field.secret {
        return view! { <Secret url=url field=field b=b /> }.into_any();
    }
    if field.options.is_empty() {
        // a model without a list: the program behind it does not answer yet
        return (field.id != "model").then(|| view! { <Line label=field.name.clone() value=Signal::stored(value) set=Callback::new(move |v: String| b.change(url.clone(), v)) /> }).into_any();
    }
    let about = field.options.iter().find(|o| o.id == value).map(|o| o.about.clone()).unwrap_or_default();
    let known = field.options.iter().any(|o| o.id == value);
    view! {
        <label class="field">
            <span>{field.name.clone()}</span>
            <select disabled=move || b.busy.get() on:change=move |e| b.change(url.clone(), event_target_value(&e))>
                {(!known).then(|| view! { <option value=value.clone() selected=true>{if value.is_empty() { "Choose\u{2026}".to_string() } else { value.clone() }}</option> })}
                {field.options.iter().map(|o| view! { <option value=o.id.clone() selected=o.id == value>{o.title.clone()}</option> }).collect_view()}
            </select>
            <small>{about}</small>
        </label>
    }.into_any()
}

/// A key. It goes to the studio once and never comes back to the page.
#[component]
fn Secret(url: String, field: Field, b: Bench) -> impl IntoView {
    let typed = RwSignal::new(String::new());
    let url = StoredValue::new(url);
    let save = move || {
        let key = typed.get_untracked().trim().to_string();
        if !key.is_empty() {
            typed.set(String::new());
            b.change(url.get_value(), key);
        }
    };
    match field.value.as_str() {
        "" => view! {
            <div class="field key">
                <label>
                    <span>{field.name.clone()}</span>
                    <input type="password" autocomplete="off" spellcheck="false" placeholder="Paste it here" prop:value=move || typed.get() on:input=move |e| typed.set(event_target_value(&e)) on:keydown=move |e| if e.key() == "Enter" { save() } />
                </label>
                <button class="second" disabled=move || b.busy.get() || typed.with(|t| t.trim().is_empty()) on:click=move |_| save()>"Save"</button>
                {(!field.link.is_empty()).then(|| view! { <a href=field.link.clone() target="_blank" rel="noopener noreferrer">"Get a key"</a> })}
                <small>"It stays on this computer, in a file outside the project that only you can read, and goes only to this service."</small>
            </div>
        }.into_any(),
        "saved" => view! {
            <p class="kept"><span>"A key is saved."</span><button class="quiet" disabled=move || b.busy.get() on:click=move |_| b.change(url.get_value(), String::new())>"Remove it"</button></p>
        }.into_any(),
        other => view! { <p class="kept"><span>{format!("The key comes {other}.")}</span></p> }.into_any(),
    }
}

/// What is missing, and the button that gets it.
#[component]
fn Problem(plug: Plug, b: Bench) -> impl IntoView {
    let failed = plug.fetching.starts_with("It did not");
    let going = !plug.fetching.is_empty() && !failed;
    let id = plug.id.clone();
    view! {
        {going.then(|| view! { <p class="busy">"Downloading: "{plug.fetching.clone()}</p> })}
        {failed.then(|| view! { <p class="error">{plug.fetching.clone()}</p> })}
        {(!(plug.problem.is_empty() && plug.more.is_empty()) && !going).then(|| view! {
            <p class=if plug.problem.is_empty() { "hint" } else { "missing" }>{if plug.problem.is_empty() { plug.more.clone() } else { plug.problem.clone() }}</p>
            {(!plug.fetch.is_empty()).then(|| view! { <button class="second" on:click=move |_| b.fetch(id.clone())>{plug.fetch.clone()}</button> })}
        })}
    }
}

#[component]
fn Test(part: String, plug: String, ready: bool, b: Bench) -> impl IntoView {
    let name = StoredValue::new(format!("{part}/{plug}"));
    let state = Memo::new(move |_| b.tests.with(|t| t.get(&name.get_value()).cloned()));
    view! {
        <div class="test">
            <button class="quiet" disabled=move || !ready || state.get() == Some(None) on:click=move |_| b.test(part.clone(), plug.clone())>{move || if state.get() == Some(None) { "Testing\u{2026}" } else { "Test" }}</button>
            {move || state.get().flatten().map(|(ok, t)| view! { <p class:good=ok class:error=!ok role="status">{t}</p> })}
        </div>
    }
}
