//! The frame around all pages: channels on the left, messages, addresses.
use crate::api;
use crate::channel::Settings;
use crate::editor::Editor;
use crate::history::History;
use crate::home::Home;
use crate::media;
use crate::parts::{Dialog, Empty, done_typing};
use crate::plugs::PlugIns;
use crate::settings::Space;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::BTreeMap;
use std::sync::Arc;
use studio_api::{Boot, Job, What};
use wasm_bindgen::JsCast;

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
    /// The settings of the studio: channels or styles; those in use or the archive.
    Space(What, bool),
    Plugs,
    /// Who did what, or the channels that were removed.
    History(bool),
    Video(String, String, Step),
}

impl Page {
    fn read(hash: &str) -> Self {
        let p: Vec<&str> = hash.trim_start_matches(['#', '/']).split('/').collect();
        match p.as_slice() {
            ["new"] => Page::New,
            ["plug-ins"] => Page::Plugs,
            ["history"] => Page::History(false),
            ["history", "removed"] => Page::History(true),
            ["settings"] | ["settings", "channels"] => Page::Space(What::Channels, false),
            ["settings", "channels", "archive"] => Page::Space(What::Channels, true),
            ["settings", "styles"] => Page::Space(What::Styles, false),
            ["settings", "styles", "archive"] => Page::Space(What::Styles, true),
            [c, "settings"] => Page::Settings(c.to_string()),
            [c, v] => Page::Video(c.to_string(), v.to_string(), Step::Story),
            [c, v, s] => Page::Video(c.to_string(), v.to_string(), STEPS.iter().find(|x| x.1 == *s).map_or(Step::Story, |x| x.0)),
            [c] if !c.is_empty() => Page::Home(c.to_string()),
            _ => Page::Start,
        }
    }
    /// The address of this page, for links.
    pub fn write(&self) -> String {
        match self {
            Page::Start => "#/".into(),
            Page::New => "#/new".into(),
            Page::Plugs => "#/plug-ins".into(),
            Page::History(gone) => if *gone { "#/history/removed" } else { "#/history" }.into(),
            Page::Space(what, away) => format!("#/settings/{}{}", if *what == What::Channels { "channels" } else { "styles" }, if *away { "/archive" } else { "" }),
            Page::Home(c) => format!("#/{c}"),
            Page::Settings(c) => format!("#/{c}/settings"),
            Page::Video(c, v, s) => format!("#/{c}/{v}/{}", STEPS.iter().find(|x| x.0 == *s).map_or("story", |x| x.1)),
        }
    }
    /// Two steps of the same video.
    fn shares(&self, other: &Self) -> bool {
        matches!((self, other), (Page::Video(a, b, _), Page::Video(c, d, _)) if a == c && b == d)
    }
    pub fn channel(&self) -> Option<&str> {
        match self {
            Page::Home(c) | Page::Settings(c) | Page::Video(c, ..) => Some(c),
            _ => None,
        }
    }
}

/// A message at the bottom of the page.
#[derive(Clone)]
pub struct Toast {
    bad: bool,
    text: String,
    act: Option<Act>,
}

/// What can be done about a message: the words on the button, and the deed. The deed must not
/// need anything of the page it comes from: that part of the page may be gone by then.
type Act = (&'static str, Arc<dyn Fn() + Send + Sync>);

/// What every page can reach.
#[derive(Clone, Copy)]
pub struct App {
    pub boot: RwSignal<Boot>,
    pub jobs: RwSignal<Vec<Job>>,
    pub page: RwSignal<Page>,
    toast: RwSignal<Option<Toast>>,
    /// Counts the messages, so that an old one does not take a new one away.
    turn: StoredValue<u32>,
    /// An idea to put into the box of the home page.
    pub idea: RwSignal<String>,
    /// What was typed for the next video of every channel and is not ordered yet: idea, own text, spirit.
    pub drafts: StoredValue<BTreeMap<String, [String; 3]>>,
    /// The address of the sound that is being tried out.
    pub hearing: RwSignal<String>,
    /// It can be heard already. A voice that nobody tried before takes a moment.
    heard: RwSignal<bool>,
    /// The page has changes that nobody saved.
    pub unsaved: RwSignal<bool>,
    /// Where the user wants to go although something is not saved.
    leave: RwSignal<Option<Page>>,
    /// The studio does not answer.
    lost: RwSignal<bool>,
    /// Goes up when lists must be read again.
    pub fresh: RwSignal<u32>,
    /// The same, and the jobs that ended: see news().
    news: Memo<(u32, Vec<u64>)>,
}

impl App {
    /// Called where a list is loaded: it is loaded again as soon as somebody changed something or
    /// a job ended, because both can make it old.
    pub fn news(self) {
        // read it: a memo that nobody ever read never tells of a change
        drop(self.news.get());
    }
    pub fn go(self, p: Page) {
        if self.asks(&p) {
            self.leave.set(Some(p));
        } else {
            self.go_now(p);
        }
    }
    /// Something would be lost on the way to that page. The steps of one video share what is not saved.
    fn asks(self, to: &Page) -> bool {
        self.unsaved.get_untracked() && self.page.with_untracked(|at| at != to && !at.shares(to))
    }
    /// Without asking whether something is not saved.
    pub fn go_now(self, p: Page) {
        if !self.page.with_untracked(|at| at.shares(&p)) {
            self.unsaved.set(false);
        }
        self.leave.set(None);
        // first the page: the new address must not look like somebody else's wish
        self.page.set(p.clone());
        let _ = window().location().set_hash(&p.write());
    }
    /// The words on the tab of the browser.
    pub fn title(self, t: &str) {
        document().set_title(&if t.is_empty() { "Video Studio".to_string() } else { format!("{t} \u{2013} Video Studio") });
    }
    pub fn say(self, t: impl Into<String>) {
        self.show(false, t.into(), None);
    }
    /// A message with a button, for example "Undo".
    pub fn offer(self, t: impl Into<String>, button: &'static str, act: impl Fn() + Send + Sync + 'static) {
        self.show(false, t.into(), Some((button, Arc::new(act))));
    }
    /// The offer is over, because something else happened since then.
    pub fn withdraw(self) {
        if self.toast.with_untracked(|t| t.as_ref().is_some_and(|t| t.act.is_some())) {
            self.toast.set(None);
        }
    }
    pub fn oops(self, t: impl Into<String>) {
        self.show(true, t.into(), None);
    }
    fn show(self, bad: bool, text: String, act: Option<Act>) {
        self.turn.update_value(|t| *t += 1);
        let turn = self.turn.get_value();
        let time = if bad || act.is_some() { 9000 } else { 3500 };
        self.toast.set(Some(Toast { bad, text, act }));
        spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(time).await;
            if self.turn.get_value() == turn {
                self.toast.set(None);
            }
        });
    }
    /// Plays a short sound, or stops it when it is already playing.
    pub fn hear(self, url: String) {
        self.hearing.update(|h| *h = if *h == url { String::new() } else { url });
    }
    /// The sound ends with this part of the page: the button that stops it is gone, too.
    pub fn hush_after(self) {
        on_cleanup(move || self.hearing.set(String::new()));
    }
}

pub fn app() -> App {
    expect_context()
}

/// The picture of a character. The number at the end goes up when they are drawn in another
/// way, so that no browser shows an old one.
pub fn portrait(kind: &str, with: &str, style: &str, size: u32) -> String {
    format!("/api/portrait?kind={}&with={}&style={}&size={size}&v=2{}", api::enc(kind), api::enc(with), api::enc(style), look_of(style))
}

/// A number that changes when somebody changes this look; nothing for the looks of the studio.
pub fn look_of(style: &str) -> String {
    if !style.starts_with("my-") {
        return String::new();
    }
    let text = use_context::<App>().and_then(|a| a.boot.with(|b| b.styles.iter().find(|s| s.id == style).map(|s| format!("{s:?}")))).unwrap_or_default();
    format!("-{:x}", text.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)))
}

/// Letters that can be read on a colour: dark ones or white ones.
pub fn letters_on(hex: &str) -> &'static str {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xffffff);
    let part = |shift: u32| {
        let c = ((n >> shift) & 255) as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    // at this brightness both have the same contrast
    if 0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) > 0.206 { "#2a1a33" } else { "#ffffff" }
}

/// Moves a list that scrolls so that the chosen thing in it can be seen. Only the list
/// moves, never the page.
pub fn in_sight(what: &'static str) {
    request_animation_frame(move || {
        let Some(e) = document().query_selector(what).ok().flatten() else { return };
        let Some(list) = e.parent_element() else { return };
        let (r, p) = (e.get_bounding_client_rect(), list.get_bounding_client_rect());
        // to the middle, but only when a part of it is hidden
        if r.left() < p.left() + 20.0 || r.right() > p.right() - 20.0 {
            list.set_scroll_left(list.scroll_left() + (r.left() + r.width() / 2.0 - p.left() - p.width() / 2.0) as i32);
        }
        if r.top() < p.top() + 10.0 || r.bottom() > p.bottom() - 20.0 {
            list.set_scroll_top(list.scroll_top() + (r.top() + r.height() / 2.0 - p.top() - p.height() / 2.0) as i32);
        }
    });
}

#[component]
pub fn Shell() -> impl IntoView {
    let hash = move || window().location().hash().unwrap_or_default();
    let (jobs, fresh) = (RwSignal::new(Vec::<Job>::new()), RwSignal::new(0));
    let app = App {
        boot: RwSignal::default(),
        jobs,
        page: RwSignal::new(Page::read(&hash())),
        toast: RwSignal::new(None),
        turn: StoredValue::new(0),
        hearing: RwSignal::default(),
        heard: RwSignal::new(false),
        idea: RwSignal::default(),
        drafts: StoredValue::default(),
        unsaved: RwSignal::new(false),
        leave: RwSignal::new(None),
        lost: RwSignal::new(false),
        fresh,
        news: Memo::new(move |_| (fresh.get(), jobs.with(|j| j.iter().filter(|j| j.over).map(|j| j.id).collect()))),
    };
    provide_context(app);
    media::watch();
    let loaded = RwSignal::new(false);
    // why the studio could not be opened
    let failed = RwSignal::new(String::new());
    // go to the channel of last time
    let home = move || {
        let b = app.boot.get_untracked();
        let last = window().local_storage().ok().flatten().and_then(|s| s.get_item("channel").ok().flatten());
        let c = b.channels.iter().find(|c| Some(&c.id) == last.as_ref()).or(b.channels.first());
        app.go(c.map_or(Page::New, |c| Page::Home(c.id.clone())));
    };
    // the address was changed by a link, by hand or by the "back" of the browser
    let _ = window_event_listener(leptos::ev::hashchange, move |_| {
        if Page::read(&hash()) == app.page.get_untracked() {
            return;
        }
        // a field reports its text when it is left: that comes first, while its page is still there
        done_typing();
        set_timeout(move || {
            let (to, at) = (Page::read(&hash()), app.page.get_untracked());
            if to == at {
            } else if app.asks(&to) {
                let _ = window().location().set_hash(&at.write());
                app.leave.set(Some(to));
            } else {
                app.page.set(to);
            }
        }, std::time::Duration::ZERO);
    });
    let _ = window_event_listener(leptos::ev::beforeunload, move |e| {
        if app.unsaved.get_untracked() {
            e.prevent_default();
        }
    });
    let open = move || {
        spawn_local(async move {
            match api::get::<Boot>("/api/boot").await {
                Ok(b) => {
                    app.boot.set(b);
                    failed.set(String::new());
                    loaded.set(true);
                }
                Err(e) => failed.set(e),
            }
        })
    };
    open();
    // the server answers as soon as a job changes
    spawn_local(async move {
        let (mut seen, mut missed) = (0u64, 0u32);
        loop {
            match api::get::<(u64, Vec<Job>)>(&format!("/api/jobs?seen={seen}")).await {
                Ok((v, jobs)) => {
                    seen = v;
                    missed = 0;
                    if app.lost.get_untracked() {
                        app.lost.set(false);
                        if loaded.get_untracked() {
                            app.say("The studio is back.");
                            app.fresh.update(|f| *f += 1);
                        } else {
                            open();
                        }
                    }
                    if app.jobs.with_untracked(|j| *j != jobs) {
                        app.jobs.set(jobs);
                    }
                    gloo_timers::future::TimeoutFuture::new(120).await;
                }
                Err(_) => {
                    // a studio that was started again counts from the beginning
                    seen = 0;
                    missed += 1;
                    if missed > 1 {
                        app.lost.set(true);
                    }
                    gloo_timers::future::TimeoutFuture::new(1500).await;
                }
            }
        }
    });
    // the start is no page of its own
    Effect::new(move |_| {
        if loaded.get() && app.page.get() == Page::Start {
            home();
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
    Effect::new(move |_| {
        current.track();
        loaded.track();
        in_sight(".channels .face.on");
    });
    let color = Memo::new(move |_| {
        let c = current.get().unwrap_or_default();
        app.boot.with(|b| b.channels.iter().find(|x| x.id == c).map_or("#ffc93c".to_string(), |c| format!("#{}", c.color)))
    });
    let skip = move |_| {
        if let Some(m) = document().query_selector("main").ok().flatten().and_then(|m| m.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = m.focus();
        }
    };
    let here = move |on: bool| on.then_some("page");
    let setting = move || matches!(app.page.get(), Page::Plugs | Page::Space(..) | Page::History(_));
    view! {
        <div class="shell" style=("--c", move || color.get()) style=("--on", move || letters_on(&color.get()))>
            <button class="skip second" on:click=skip>"Skip the channels"</button>
            <nav class="rail" aria-label="Channels">
                <div class="channels">
                    {move || app.boot.with(|b| b.channels.iter().map(|c| {
                        let id = StoredValue::new(c.id.clone());
                        let working = move || app.jobs.with(|j| j.iter().any(|j| !j.over && j.channel == id.get_value()));
                        let on = move || current.with(|x| x.as_deref() == Some(&id.get_value()));
                        let way = b.kinds.iter().find(|k| k.id == c.kind).map(|k| k.name.clone()).unwrap_or_default();
                        view! {
                            <a class="face" class:on=on aria-current=move || here(on()) title=format!("{}: {}", c.name, way) style=format!("--c:#{}", c.color) href=Page::Home(c.id.clone()).write()>
                                <span class="pic"><img src=portrait(&c.face, "", &c.style, 160) alt="" /></span>
                                <span class="name">{c.name.clone()}</span>
                                <span class="way">{way.clone()}</span>
                                <i class="busy" class:hidden=move || !working() title="Making a video"></i>
                            </a>
                        }
                    }).collect_view())}
                </div>
                <div class="fixed">
                    // every way of telling has one channel
                    {move || app.boot.with(|b| !b.free.is_empty()).then(|| view! {
                        <a class="face new" class:on=move || app.page.get() == Page::New aria-current=move || here(app.page.get() == Page::New) title="New channel" href=Page::New.write()>
                            <span class="pic">"+"</span>
                            <span class="name">"New channel"</span>
                        </a>
                    })}
                    <a class="face new" class:on=setting aria-current=move || here(setting()) title="Settings: channels, styles and plug-ins" href=Page::Space(What::Channels, false).write()>
                        <span class="pic">"\u{2699}\u{fe0e}"</span>
                        <span class="name">"Settings"</span>
                    </a>
                </div>
            </nav>
            <main tabindex="-1">
                {move || (app.lost.get() && loaded.get()).then(|| view! { <p class="lost" role="alert"><i class="turning"></i><span><b>"The studio does not answer."</b>" Is it still running? This page connects again by itself. Please do not change anything until then."</span></p> })}
                {move || loaded.get().then(|| {
                    // only the part that names the page: a new step must not rebuild the editor
                    let place = Memo::new(move |_| match app.page.get() {
                        Page::Video(c, v, _) => Page::Video(c, v, Step::Story),
                        Page::Space(what, _) => Page::Space(what, false),
                        Page::History(_) => Page::History(false),
                        p => p,
                    });
                    view! {
                        {move || match place.get() {
                            Page::Start => ().into_any(),
                            Page::New => view! { <Settings id=None /> }.into_any(),
                            Page::Plugs => view! { <PlugIns /> }.into_any(),
                            Page::History(_) => view! { <History /> }.into_any(),
                            Page::Space(what, _) => view! { <Space what=what /> }.into_any(),
                            Page::Settings(c) => view! { <Settings id=Some(c) /> }.into_any(),
                            Page::Home(c) => view! { <Home id=c /> }.into_any(),
                            Page::Video(c, v, _) => view! { <Editor channel=c slug=v /> }.into_any(),
                        }}
                    }
                })}
                {move || (!loaded.get()).then(|| if failed.with(String::is_empty) {
                    view! { <div class="wait">"Opening the studio\u{2026}"</div> }.into_any()
                } else {
                    view! { <Empty title="The studio could not be opened" text=failed.get() button="Try again" act=Callback::new(move |()| open()) /> }.into_any()
                })}
            </main>
            <div class="toasts" aria-live="polite">
                {move || app.toast.get().map(|t| view! {
                    <div class="toast" class:bad=t.bad role=if t.bad { "alert" } else { "status" }>
                        <span>{t.text}</span>
                        {t.act.map(|(name, act)| view! { <button class="act" on:click=move |_| { app.toast.set(None); act() }>{name}</button> })}
                        <button class="round" title="Close" on:click=move |_| app.toast.set(None)>"\u{2715}"</button>
                    </div>
                })}
            </div>
            {move || app.leave.get().map(|to| view! {
                <Dialog title="Leave without saving?" close=Callback::new(move |()| app.leave.set(None))>
                    <p>"Your changes on this page are not saved yet."</p>
                    <div class="go">
                        <button class="big" on:click=move |_| app.leave.set(None)>"Stay here"</button>
                        <button class="quiet danger" on:click=move |_| app.go_now(to.clone())>"Leave, forget the changes"</button>
                    </div>
                </Dialog>
            })}
            <Hearing />
        </div>
    }
}

/// The one player for trying out voices, music and effects.
#[component]
fn Hearing() -> impl IntoView {
    let app = app();
    let node = NodeRef::<leptos::html::Audio>::new();
    let over = move || app.hearing.set(String::new());
    Effect::new(move |_| {
        let url = app.hearing.get();
        app.heard.set(false);
        let Some(a) = node.get() else { return };
        if url.is_empty() {
            let _ = a.pause();
            return;
        }
        a.set_src(&url);
        a.set_volume(0.7);
        media::start(&a, move || {
            if app.hearing.with_untracked(|h| *h == url) {
                over();
                app.oops("This sound cannot be played now. Please try it again.");
            }
        });
    });
    // something else plays now, or somebody used the keys for music on the keyboard
    let stopped = move |_| if node.get_untracked().is_some_and(|a| a.paused()) { over() };
    view! { <audio node_ref=node on:playing=move |_| app.heard.set(true) on:pause=stopped on:ended=move |_| over()></audio> }
}

/// The button beside a voice, a tune or an effect: listen, or stop it.
#[component]
pub fn Listen(#[prop(into)] url: String, /** What is heard. */ #[prop(into)] name: String) -> impl IntoView {
    let app = app();
    let url = StoredValue::new(url);
    let on = Memo::new(move |_| url.with_value(|u| app.hearing.with(|h| h == u)));
    let what = StoredValue::new(name);
    let label = move || what.with_value(|w| if on.get() { format!("Stop {w}") } else { format!("Listen to {w}") });
    view! {
        <button class="round" title=label aria-label=label on:click=move |_| app.hear(url.get_value())>
            {move || match (on.get(), app.heard.get()) { (false, _) => "\u{25b6}", (_, true) => "\u{25a0}", _ => "\u{2026}" }}
        </button>
    }
}
