//! The frame around all pages: channels on the left, messages, addresses.
use crate::api;
use crate::channel::Settings;
use crate::editor::Editor;
use crate::home::Home;
use crate::plugs::PlugIns;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::{Boot, Job};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Story,
    Pictures,
    Sound,
    Style,
    Finish,
}

pub const STEPS: [(Step, &str, &str); 5] = [(Step::Story, "story", "Story"), (Step::Pictures, "pictures", "Pictures"), (Step::Sound, "sound", "Sound"), (Step::Style, "style", "Style"), (Step::Finish, "finish", "Finish")];

/// The address after the '#'.
#[derive(Clone, PartialEq, Debug)]
pub enum Page {
    Start,
    Home(String),
    Settings(String),
    New,
    Plugs,
    Video(String, String, Step),
}

impl Page {
    fn read(hash: &str) -> Self {
        let p: Vec<&str> = hash.trim_start_matches(['#', '/']).split('/').collect();
        match p.as_slice() {
            ["new"] => Page::New,
            ["plug-ins"] => Page::Plugs,
            [c, "settings"] => Page::Settings(c.to_string()),
            [c, v] => Page::Video(c.to_string(), v.to_string(), Step::Story),
            [c, v, s] => Page::Video(c.to_string(), v.to_string(), STEPS.iter().find(|x| x.1 == *s).map_or(Step::Story, |x| x.0)),
            [c] if !c.is_empty() => Page::Home(c.to_string()),
            _ => Page::Start,
        }
    }
    fn write(&self) -> String {
        match self {
            Page::Start => "#/".into(),
            Page::New => "#/new".into(),
            Page::Plugs => "#/plug-ins".into(),
            Page::Home(c) => format!("#/{c}"),
            Page::Settings(c) => format!("#/{c}/settings"),
            Page::Video(c, v, s) => format!("#/{c}/{v}/{}", STEPS.iter().find(|x| x.0 == *s).map_or("story", |x| x.1)),
        }
    }
    pub fn channel(&self) -> Option<&str> {
        match self {
            Page::Home(c) | Page::Settings(c) | Page::Video(c, ..) => Some(c),
            _ => None,
        }
    }
}

/// What every page can reach.
#[derive(Clone, Copy)]
pub struct App {
    pub boot: RwSignal<Boot>,
    pub jobs: RwSignal<Vec<Job>>,
    pub page: RwSignal<Page>,
    /// (is an error, sentence)
    pub toast: RwSignal<Option<(bool, String)>>,
    /// An idea to put into the box of the home page.
    pub idea: RwSignal<String>,
    /// The address of the sound that is being tried out.
    pub hearing: RwSignal<String>,
}

impl App {
    pub fn go(self, p: Page) {
        let _ = window().location().set_hash(&p.write());
        self.page.set(p);
    }
    pub fn say(self, t: impl Into<String>) {
        self.show(false, t.into());
    }
    pub fn oops(self, t: impl Into<String>) {
        self.show(true, t.into());
    }
    fn show(self, bad: bool, t: String) {
        self.toast.set(Some((bad, t.clone())));
        spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(if bad { 9000 } else { 3500 }).await;
            if self.toast.get_untracked().is_some_and(|x| x.1 == t) {
                self.toast.set(None);
            }
        });
    }
    /// Plays a short sound, or stops it when it is already playing.
    pub fn hear(self, url: String) {
        self.hearing.update(|h| *h = if *h == url { String::new() } else { url });
    }
}

pub fn app() -> App {
    expect_context()
}

/// The picture of a character.
pub fn portrait(kind: &str, with: &str, style: &str, size: u32) -> String {
    format!("/api/portrait?kind={}&with={}&style={}&size={size}", api::enc(kind), api::enc(with), api::enc(style))
}

#[component]
pub fn Shell() -> impl IntoView {
    let hash = move || window().location().hash().unwrap_or_default();
    let app = App { boot: RwSignal::default(), jobs: RwSignal::default(), page: RwSignal::new(Page::read(&hash())), toast: RwSignal::new(None), hearing: RwSignal::default(), idea: RwSignal::default() };
    provide_context(app);
    let loaded = RwSignal::new(false);
    let _ = window_event_listener(leptos::ev::hashchange, move |_| app.page.set(Page::read(&hash())));
    // go to the channel of last time
    let home = move || {
        let b = app.boot.get_untracked();
        let last = window().local_storage().ok().flatten().and_then(|s| s.get_item("channel").ok().flatten());
        let c = b.channels.iter().find(|c| Some(&c.id) == last.as_ref()).or(b.channels.first());
        app.go(c.map_or(Page::New, |c| Page::Home(c.id.clone())));
    };
    spawn_local(async move {
        match api::get::<Boot>("/api/boot").await {
            Ok(b) => {
                app.boot.set(b);
                loaded.set(true);
                if app.page.get_untracked() == Page::Start {
                    home();
                }
            }
            Err(e) => app.oops(e),
        }
    });
    // the server answers as soon as a job changes
    spawn_local(async move {
        let mut seen = 0u64;
        loop {
            match api::get::<(u64, Vec<Job>)>(&format!("/api/jobs?seen={seen}")).await {
                Ok((v, jobs)) => {
                    seen = v;
                    if app.jobs.with_untracked(|j| *j != jobs) {
                        app.jobs.set(jobs);
                    }
                    gloo_timers::future::TimeoutFuture::new(120).await;
                }
                Err(_) => gloo_timers::future::TimeoutFuture::new(2500).await,
            }
        }
    });
    // a new page starts at its top
    Effect::new(move |_| {
        app.page.track();
        window().scroll_to_with_x_and_y(0.0, 0.0);
    });
    let current = Memo::new(move |_| app.page.with(|p| p.channel().map(str::to_string)));
    Effect::new(move |_| {
        if let (Some(c), Ok(Some(s))) = (current.get(), window().local_storage()) {
            let _ = s.set_item("channel", &c);
        }
    });
    let color = move || {
        let c = current.get().unwrap_or_default();
        app.boot.with(|b| b.channels.iter().find(|x| x.id == c).map_or("#ffc93c".to_string(), |c| format!("#{}", c.color)))
    };
    view! {
        <div class="shell" style=("--c", color)>
            <nav class="rail" aria-label="Channels">
                <div class="logo" title="Video Studio"><img src="/icon.svg" alt="" /></div>
                {move || app.boot.with(|b| b.channels.iter().map(|c| {
                    let (id, go) = (c.id.clone(), c.id.clone());
                    let working = { let id = c.id.clone(); move || app.jobs.with(|j| j.iter().any(|j| !j.over && j.channel == id)) };
                    view! {
                        <button class="face" class:on=move || current.get().as_deref() == Some(&id) title=c.name.clone() style=format!("--c:#{}", c.color) on:click=move |_| app.go(Page::Home(go.clone()))>
                            <span class="pic"><img src=portrait(&c.face, "", &c.style, 160) alt="" /></span>
                            <span class="name">{c.name.clone()}</span>
                            <i class="busy" class:hidden=move || !working()></i>
                        </button>
                    }
                }).collect_view())}
                <button class="face new" class:on=move || app.page.get() == Page::New title="New channel" on:click=move |_| app.go(Page::New)>
                    <span class="pic">"+"</span>
                    <span class="name">"New channel"</span>
                </button>
                <button class="face new" class:on=move || app.page.get() == Page::Plugs title="Plug-ins: who writes, translates and checks" on:click=move |_| app.go(Page::Plugs)>
                    <span class="pic">"\u{2699}\u{fe0e}"</span>
                    <span class="name">"Plug-ins"</span>
                </button>
            </nav>
            <main>
                {move || loaded.get().then(|| {
                    // only the part that names the page: a new step must not rebuild the editor
                    let place = Memo::new(move |_| match app.page.get() {
                        Page::Video(c, v, _) => Page::Video(c, v, Step::Story),
                        p => p,
                    });
                    view! {
                        {move || match place.get() {
                            Page::Start => ().into_any(),
                            Page::New => view! { <Settings id=None /> }.into_any(),
                            Page::Plugs => view! { <PlugIns /> }.into_any(),
                            Page::Settings(c) => view! { <Settings id=Some(c) /> }.into_any(),
                            Page::Home(c) => view! { <Home id=c /> }.into_any(),
                            Page::Video(c, v, _) => view! { <Editor channel=c slug=v /> }.into_any(),
                        }}
                    }
                })}
                {move || (!loaded.get()).then(|| view! { <div class="wait">"Opening the studio\u{2026}"</div> })}
            </main>
            {move || app.toast.get().map(|(bad, t)| view! { <div class="toast" class:bad=bad role="status" on:click=move |_| app.toast.set(None)>{t}</div> })}
            <Hearing />
        </div>
    }
}

/// The one player for trying out voices, music and effects.
#[component]
fn Hearing() -> impl IntoView {
    let app = app();
    let node = NodeRef::<leptos::html::Audio>::new();
    Effect::new(move |_| {
        let url = app.hearing.get();
        if let Some(a) = node.get() {
            if url.is_empty() {
                let _ = a.pause();
            } else {
                a.set_src(&url);
                a.set_volume(0.7);
                if let Ok(p) = a.play() {
                    spawn_local(async move { drop(wasm_bindgen_futures::JsFuture::from(p).await) });
                }
            }
        }
    });
    view! { <audio node_ref=node on:ended=move |_| app.hearing.set(String::new())></audio> }
}
