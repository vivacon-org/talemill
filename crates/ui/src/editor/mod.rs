//! The editor of one video: the script is the only truth. Every change goes to the server, which
//! saves it in the database; then it is asked for the exact time of every word.
mod acting;
mod finish;
mod languages;
mod look;
mod painted;
mod pictures;
mod posts;
mod scene;
mod player;
mod sound;
mod story;
mod viewer;
mod words;

use crate::api;
use crate::app::{App, Page, STEPS, Step, app};
use crate::home::{Steps, stop};
use crate::media;
use crate::parts::{Empty, clock, window_open};
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::BTreeSet;
use studio_api::domain::edit::Moment;
use studio_api::domain::length::format;
use studio_api::domain::script::Script;
use studio_api::domain::shots::is_painted;
use studio_api::domain::storyboard::{Aspect, Scene};
use studio_api::{FACTS, Job, Plan, STORY, Video};

/// What all parts of the editor share.
#[derive(Clone, Copy)]
pub struct Ed {
    pub app: App,
    channel: StoredValue<String>,
    slug: StoredValue<String>,
    pub script: RwSignal<Script>,
    pub plan: RwSignal<Plan>,
    /// The moment in the video, in seconds.
    pub t: RwSignal<f32>,
    pub playing: RwSignal<bool>,
    pub wide: RwSignal<bool>,
    /// The painted pictures that are there; only a painted style has them.
    pub painted: RwSignal<BTreeSet<String>>,
    /// The scene and the word the user looks at.
    pub scene: RwSignal<usize>,
    pub here: RwSignal<Moment>,
    /// The thing the user chose.
    pub thing: RwSignal<Option<String>>,
    pub saving: RwSignal<bool>,
    /// The change is saved, but the preview does not show it yet.
    planning: RwSignal<bool>,
    /// The last change did not reach the studio.
    failed: RwSignal<bool>,
    pub warnings: RwSignal<Vec<String>>,
    past: RwSignal<Vec<Script>>,
    future: RwSignal<Vec<Script>>,
    turn: StoredValue<u32>,
    /// The version of the script that this page knows; None = save it in any case.
    version: StoredValue<Option<u64>>,
    /// The script as the studio has it, as far as this page knows.
    known: StoredValue<Script>,
    /// A change is on its way to the studio.
    sending: StoredValue<bool>,
    /// Somebody else changed this video, and the user has not said yet what to do about it.
    clash: RwSignal<bool>,
}

impl Ed {
    /// The address of this video on the server.
    pub fn url(self, rest: &str) -> String {
        format!("/api/videos/{}/{}{rest}", self.channel.get_value(), self.slug.get_value())
    }
    /// The same for the script as text, with the version that this page knows.
    pub fn text_url(self) -> String {
        self.url(&format!("/text{}", self.version.get_value().map_or(String::new(), |v| format!("?version={v}"))))
    }
    pub fn style(self) -> String {
        self.plan.with(|p| p.board.style.id.clone())
    }
    /// A painter makes the pictures of this video.
    pub fn is_painted(self) -> bool {
        self.plan.with(|p| is_painted(&p.board.style))
    }
    /// What changes when a picture changes: the plan, and the painted pictures that are there.
    pub fn look_of(self) -> String {
        format!("{}/{}", self.plan.with(|p| p.key.clone()), self.painted.with(BTreeSet::len))
    }

    /// Every change goes through here: it can be undone, and it is saved.
    pub fn change(self, f: impl FnOnce(&mut Script)) {
        let old = self.script.get_untracked();
        let mut new = old.clone();
        f(&mut new);
        if new == old {
            return;
        }
        self.past.update(|p| {
            p.push(old);
            if p.len() > 200 {
                p.remove(0);
            }
        });
        self.future.update(Vec::clear);
        self.script.set(new);
        self.app.withdraw();
        self.save();
    }
    pub fn meta(self, key: &'static str, v: String) {
        self.change(|s| {
            if v.is_empty() {
                s.meta.remove(key);
            } else {
                s.meta.insert(key.into(), v);
            }
        });
    }
    pub fn get(self, key: &'static str) -> Signal<String> {
        Signal::derive(move || self.script.with(|s| s.get(key).to_string()))
    }
    pub fn undo(self) {
        self.app.withdraw();
        // nothing to do, also when this editor is closed already
        if let Some(s) = self.past.try_update(Vec::pop).flatten() {
            self.future.update(|f| f.push(self.script.get_untracked()));
            self.script.set(s);
            self.save();
        }
    }
    fn redo(self) {
        if let Some(s) = self.future.try_update(Vec::pop).flatten() {
            self.past.update(|f| f.push(self.script.get_untracked()));
            self.script.set(s);
            self.save();
        }
    }
    /// A script that the server changed.
    pub fn replace(self, s: Script) {
        self.past.update(|p| p.push(self.script.get_untracked()));
        self.future.update(Vec::clear);
        self.script.set(s);
        self.save();
    }

    /// Sends the script as it is now. One after the other: the next one must know the version that
    /// the last one made. Only then can the studio tell that somebody else was quicker.
    pub async fn store(self) -> api::Res<()> {
        while self.sending.try_get_value() == Some(true) {
            gloo_timers::future::TimeoutFuture::new(40).await;
        }
        let Some(seen) = self.version.try_get_value() else { return Err("This page was closed.".into()) };
        // who changed nothing sends nothing: a job may just be correcting this script, and that
        // would look as if two people had changed it
        let script = self.script.get_untracked();
        if seen.is_some() && self.known.with_value(|k| *k == script) {
            return Ok(());
        }
        self.sending.set_value(true);
        let url = self.url(&seen.map_or(String::new(), |v| format!("?version={v}")));
        let r = api::put::<u64>(&url, &script).await;
        self.sending.try_set_value(false);
        match &r {
            Ok(v) => {
                self.version.try_set_value(Some(*v));
                self.known.try_set_value(script);
            }
            Err(e) if api::others(e) => drop(self.clash.try_set(true)),
            Err(_) => {}
        }
        r.map(|_| ())
    }

    /// Everything on this page is in the studio.
    fn saved(self) -> bool {
        !self.saving.get_untracked() && !self.failed.get_untracked()
    }

    /// Reads the video again: a job or somebody else changed it. "Undo" brings back what was here.
    fn renew(self) {
        spawn_local(async move {
            // first what is on its way; otherwise this news would be lost
            while self.saving.try_get_untracked() == Some(true) {
                gloo_timers::future::TimeoutFuture::new(100).await;
            }
            let Ok(v) = api::get::<Video>(&self.url("")).await else { return };
            // something was typed in the meantime: when it is saved, the studio finds out
            if self.turn.try_get_value().is_none() || !self.saved() && !self.clash.get_untracked() {
                return;
            }
            self.clash.set(false);
            self.warnings.set(v.warnings);
            if let Some(s) = v.script.filter(|_| self.version.get_value() != Some(v.version)) {
                self.version.set_value(Some(v.version));
                self.known.set_value(s.clone());
                self.past.update(|p| p.push(self.script.get_untracked()));
                self.future.update(Vec::clear);
                self.script.set(s);
            }
            self.save();
        });
    }

    /// Saves a moment later; when more changes come, only the last one is sent.
    pub fn save(self) {
        self.turn.update_value(|t| *t += 1);
        let turn = self.turn.get_value();
        self.saving.set(true);
        spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(160).await;
            if self.turn.try_get_value() != Some(turn) {
                return;
            }
            let r = self.store().await;
            if self.turn.try_get_value() != Some(turn) {
                return;
            }
            self.saving.set(false);
            let again = self.failed.get_untracked();
            self.failed.set(r.is_err());
            // the change is safe; now the studio works out every moment of it
            let r = match r {
                Ok(()) => {
                    self.planning.set(true);
                    let r = api::get::<Plan>(&self.url("/plan")).await;
                    if self.turn.try_get_value() != Some(turn) {
                        return;
                    }
                    self.planning.set(false);
                    r
                }
                Err(e) => Err(e),
            };
            match r {
                Ok(p) => {
                    self.plan.set(p);
                    // the picture stays at the chosen word, wherever it is now
                    if !self.playing.get_untracked() {
                        self.show();
                    }
                }
                Err(e) => {
                    let gone = e == api::GONE;
                    // once is enough; the sign at the top stays, and so does the question
                    if !(gone && again) && !api::others(&e) {
                        self.app.oops(e);
                    }
                    if gone {
                        gloo_timers::future::TimeoutFuture::new(3000).await;
                        if self.turn.try_get_value() == Some(turn) {
                            self.save();
                        }
                    }
                }
            }
        });
    }

    // ---- moments ----

    /// Which scene of the storyboard belongs to a scene of the script.
    pub fn board_scene(self, scene: usize) -> usize {
        self.plan.with(|p| p.parts.iter().take(scene).map(|x| x.0).sum())
    }
    fn first_word(self, scene: usize) -> usize {
        self.plan.with(|p| p.parts.iter().take(scene).map(|x| x.1).sum())
    }
    fn word_index(self, scene: usize, line: usize, word: usize) -> usize {
        self.first_word(scene) + self.script.with(|s| s.scenes.get(scene).map_or(0, |s| s.lines.iter().take(line).map(|l| l.words.len()).sum::<usize>())) + word
    }
    /// The time at which a moment can be seen.
    pub fn time_of(self, scene: usize, m: Moment) -> f32 {
        let k = self.board_scene(scene);
        let (i, last) = match m {
            Moment::Start => (0, false),
            Moment::Word(l, w) => (self.word_index(scene, l, w), self.script.with(|s| s.scenes.get(scene).and_then(|s| s.lines.get(l)).is_some_and(|l| w >= l.words.len()))),
        };
        self.plan.with(|p| {
            let Some(sc) = p.board.scenes.get(k) else { return 0.0 };
            let end = (sc.end - 0.06).max(sc.start);
            match m {
                Moment::Start => (sc.start + 0.42).min(end),
                // after the last word of a sentence
                _ if last => p.board.words.get(i.saturating_sub(1)).map_or(sc.start, |w| w.end + 0.4).min(end),
                _ => p.board.words.get(i).map_or(sc.start, |w| w.start + 0.34).min(end),
            }
        })
    }
    /// The start of a word, to play from there.
    pub fn starts(self, scene: usize, line: usize) -> f32 {
        let i = self.word_index(scene, line, 0);
        self.plan.with(|p| p.board.words.get(i).map_or(0.0, |w| (w.start - 0.15).max(0.0)))
    }
    /// The scene and the word that are being spoken.
    pub fn moment_at(self, t: f32) -> (usize, Moment) {
        let scene = self.plan.with(|p| {
            let k = p.board.scenes.iter().rposition(|s| s.start <= t).unwrap_or(0);
            let mut sum = 0;
            p.parts.iter().position(|x| { sum += x.0; k < sum }).unwrap_or(0)
        });
        let first = self.first_word(scene);
        let spoken = self.plan.with(|p| p.board.words.iter().rposition(|w| w.start <= t)).filter(|i| *i >= first);
        let m = spoken.and_then(|i| {
            self.script.with(|s| {
                let mut n = i - first;
                for (l, line) in s.scenes.get(scene)?.lines.iter().enumerate() {
                    if n < line.words.len() {
                        return Some(Moment::Word(l, n));
                    }
                    n -= line.words.len();
                }
                None
            })
        });
        (scene, m.unwrap_or_default())
    }
    /// Plays or stops the preview. As long as the studio does not know the words, there is nothing to play.
    pub fn toggle(self) {
        let ready = self.plan.with_untracked(|p| !p.key.is_empty());
        self.playing.update(|p| *p = ready && !*p);
    }
    /// Plays from a moment on, also when it is playing already.
    pub fn play_from(self, t: f32) {
        self.playing.set(false);
        self.t.set(t);
        // first the old place has to stop
        request_animation_frame(move || { let _ = self.playing.try_set(true); });
    }
    /// Goes to a moment and shows it.
    pub fn look(self, scene: usize, m: Moment) {
        self.playing.set(false);
        self.scene.set(scene);
        self.here.set(m);
        self.show();
    }
    fn show(self) {
        let n = self.script.with_untracked(|s| s.scenes.len());
        if self.scene.get_untracked() >= n {
            self.scene.set(n.saturating_sub(1));
            self.here.set(Moment::Start);
        }
        self.t.set(untrack(|| self.time_of(self.scene.get(), self.here.get())));
    }
    /// The user stopped here: that is where they want to change something.
    pub fn stopped(self) {
        let (s, m) = untrack(|| self.moment_at(self.t.get()));
        self.scene.set(s);
        self.here.set(m);
    }
    /// The timed scene the user looks at.
    pub fn board<T>(self, f: impl FnOnce(&Scene) -> T) -> Option<T> {
        let k = self.board_scene(self.scene.get());
        self.plan.with(|p| p.board.scenes.get(k).map(f))
    }
}

#[component]
pub fn Editor(channel: String, slug: String) -> impl IntoView {
    let app = app();
    let ed = Ed {
        app,
        channel: StoredValue::new(channel.clone()),
        slug: StoredValue::new(slug.clone()),
        script: RwSignal::default(),
        plan: RwSignal::default(),
        t: RwSignal::new(0.0),
        playing: RwSignal::new(false),
        wide: RwSignal::new(false),
        painted: RwSignal::default(),
        scene: RwSignal::new(0),
        here: RwSignal::new(Moment::Start),
        thing: RwSignal::new(None),
        saving: RwSignal::new(false),
        planning: RwSignal::new(false),
        failed: RwSignal::new(false),
        warnings: RwSignal::default(),
        past: RwSignal::default(),
        future: RwSignal::default(),
        turn: StoredValue::new(0),
        version: StoredValue::new(None),
        known: StoredValue::default(),
        sending: StoredValue::new(false),
        clash: RwSignal::new(false),
    };
    provide_context(ed);
    let ready = RwSignal::new(false);
    let failed = RwSignal::new(String::new());
    let load = move || {
        spawn_local(async move {
            match api::get::<Video>(&ed.url("")).await {
                Ok(v) => {
                    // the user may have left in the meantime
                    if ready.try_get_untracked().is_none() {
                        return;
                    }
                    ed.warnings.set(v.warnings);
                    if let Some(s) = v.script {
                        ed.version.set_value(Some(v.version));
                        ed.known.set_value(s.clone());
                        ed.script.set(s);
                        ed.save();
                        ready.set(true);
                    }
                    failed.set(String::new());
                }
                Err(e) => { failed.try_set(e); }
            }
        })
    };
    // the one format of this video; a text that grows too long for a Short becomes wide
    let shape = Memo::new(move |_| ed.script.with(format));
    Effect::new(move |_| ed.wide.set(shape.get() == Aspect::Wide));
    let (jc, js) = (channel.clone(), slug.clone());
    let job = Memo::new(move |_| app.jobs.with(|j| j.iter().rev().find(|j| j.channel == jc && j.slug == js).cloned()));
    // the script appears while the job runs
    let written = Memo::new(move |_| job.with(|j| j.as_ref().map(|j| (j.id, j.over, j.steps.iter().filter(|s| s.mark == studio_api::Mark::Done).count()))));
    Effect::new(move |_| {
        // read it: a memo that nobody ever read never tells of a change
        let _ = written.get();
        if !ready.get_untracked() {
            load();
        } else if !ed.failed.get_untracked() {
            // the job corrects the script, and the finished video belongs to it
            ed.renew();
        }
    });
    // painted pictures come one after the other while a job paints them
    let brush = Memo::new(move |_| job.with(|j| j.as_ref().map(|j| (j.id, j.over, (j.progress * 1000.0) as i32))));
    Effect::new(move |_| {
        let _ = brush.get();
        let key = ed.plan.with(|p| p.key.clone());
        if key.is_empty() || !ed.is_painted() {
            return;
        }
        spawn_local(async move {
            let Ok(v) = api::get::<BTreeSet<String>>(&format!("/api/plans/{key}/painted")).await else { return };
            if ed.plan.try_with_untracked(|p| p.key == key) == Some(true) && ed.painted.with_untracked(|p| *p != v) {
                ed.painted.set(v);
            }
        });
    });
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        use wasm_bindgen::JsCast;
        let at = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
        let is = |what: &str| at.as_ref().is_some_and(|t| t.matches(what).unwrap_or(false));
        if window_open() || is("input:not([type=range], [type=checkbox], [type=radio]), textarea") {
            return;
        }
        match e.key().as_str() {
            "z" | "Z" if e.meta_key() || e.ctrl_key() => {
                e.prevent_default();
                if e.shift_key() { ed.redo() } else { ed.undo() }
            }
            // a finished film has its own keys, and what was reached with the Tab key is pressed
            " " if is("video") || media::tabs() && is("button, a, summary, select, input:not([type=range])") => {}
            " " => {
                e.prevent_default();
                // it stops what plays; otherwise what was used last goes on
                if e.repeat() || !ed.playing.get_untracked() && media::toggle_film() {
                } else if !app.hearing.with_untracked(String::is_empty) {
                    app.hearing.set(String::new());
                } else {
                    ed.toggle();
                }
            }
            _ => {}
        }
    });
    // a change that did not reach the studio is only on this page
    Effect::new(move |_| app.unsaved.set(ed.failed.get()));
    on_cleanup(move || app.unsaved.set(false));
    let leaving = window_event_listener(leptos::ev::beforeunload, move |e| {
        if ed.saving.get_untracked() || ed.failed.get_untracked() {
            e.prevent_default();
        }
    });
    on_cleanup(move || {
        keys.remove();
        leaving.remove();
        // who leaves right after a change must not lose it. A change that is on its way is our
        // own, so nobody has to ask which version it was
        if ed.saving.try_get_untracked() == Some(true) {
            let seen = ed.version.get_value().filter(|_| !ed.sending.get_value());
            let (url, script) = (ed.url(&seen.map_or(String::new(), |v| format!("?version={v}"))), ed.script.get_untracked());
            spawn_local(async move {
                if let Err(e) = api::put::<u64>(&url, &script).await {
                    app.oops(format!("Your last change was not saved. {e}"));
                }
            });
        }
    });
    // the studio is back: what it missed is sent again
    Effect::new(move |before: Option<u32>| {
        let now = app.fresh.get();
        if before.is_some_and(|b| b != now) && ed.failed.get_untracked() {
            ed.save();
        }
        now
    });
    let title = ed.get("title");
    let known = StoredValue::new(slug.replace('-', " "));
    Effect::new(move |_| app.title(&Some(title.get()).filter(|t| !t.is_empty()).unwrap_or_else(|| known.get_value())));
    let step = Memo::new(move |_| match app.page.get() {
        Page::Video(_, _, s) => s,
        _ => Step::Story,
    });
    let back = Page::Home(channel.clone()).write();
    let (c, v) = (StoredValue::new(channel), StoredValue::new(slug));
    let go = move |s: Step| app.go(Page::Video(c.get_value(), v.get_value(), s));
    let running = Memo::new(move |_| job.get().filter(|j| !j.over));
    let missing = move || !ready.get() && !failed.with(String::is_empty) && job.with(Option::is_none);
    view! {
        <div class="editor">
            <header class="bar" class:alone=missing>
                <a class="round" title="Back to all videos" href=back>"\u{2190}"</a>
                {move || ready.get().then(|| view! { <h1 class="unseen">{move || title.get()}</h1> })}
                <input class="name" type="text" aria-label="Title" prop:value=move || ed.get("title").get() on:change=move |e| ed.meta("title", event_target_value(&e).trim().to_string()) on:keydown=|e| if e.key() == "Enter" { crate::parts::blur(&e) } />
                <nav aria-label="Steps">
                    <ol class="path">
                        {STEPS.iter().enumerate().map(|(i, (s, _, name))| view! { <li><button class:on=move || step.get() == *s aria-current=move || (step.get() == *s).then_some("step") on:click=move |_| go(*s)><i>{i + 1}</i><span>{*name}</span></button></li> }).collect_view()}
                    </ol>
                </nav>
                {move || if ed.failed.get() && !ed.saving.get() {
                    view! { <button class="saved bad" title="The last change is only on this page" on:click=move |_| ed.save()>"Not saved. Try again"</button> }.into_any()
                } else {
                    view! { <span class="saved" class:busy=move || ed.saving.get() || ed.planning.get() title=move || if ed.planning.get() { "Your change is saved. The preview is on its way" } else { "" }>{move || if ed.saving.get() { "Saving\u{2026}" } else if ed.planning.get() { "Preview\u{2026}" } else { "Saved" }}</span> }.into_any()
                }}
                <button class="round" title="Undo (\u{2318}Z)" disabled=move || ed.past.with(Vec::is_empty) on:click=move |_| ed.undo()>"\u{21ba}"</button>
                <button class="round" title="Redo (\u{21e7}\u{2318}Z)" disabled=move || ed.future.with(Vec::is_empty) on:click=move |_| ed.redo()>"\u{21bb}"</button>
            </header>
            {move || running.get().map(|j| view! { <Making job=j ready=ready /> })}
            {move || ed.clash.get().then(|| view! {
                <div class="clash" role="alert">
                    <p><b>"Somebody else changed this video."</b>" Your last change is only on this page. Which version should stay?"</p>
                    <button class="second" on:click=move |_| ed.renew()>"Show me the other one"</button>
                    <button class="second" on:click=move |_| { ed.clash.set(false); ed.version.set_value(None); ed.save() }>"Keep mine"</button>
                </div>
            })}
            {move || if ready.get() {
                view! {
                    <div class="desk" class:widescreen=move || ed.wide.get()>
                        <player::Player />
                        <section class="tools">
                            {move || match step.get() {
                                Step::Story => view! { <story::Story next=Callback::new(move |()| go(Step::Pictures)) /> }.into_any(),
                                Step::Pictures => view! { <pictures::Pictures next=Callback::new(move |()| go(Step::Sound)) busy=Signal::derive(move || running.get().is_some()) /> }.into_any(),
                                Step::Sound => view! { <sound::Sound next=Callback::new(move |()| go(Step::Style)) /> }.into_any(),
                                Step::Style => view! { <look::Looks next=Callback::new(move |()| go(Step::Finish)) /> }.into_any(),
                                Step::Finish => view! { <finish::Finish job=job /> }.into_any(),
                            }}
                        </section>
                    </div>
                }.into_any()
            } else if missing() {
                view! { <Empty title="This video cannot be opened" text=failed.get() button="Back to all videos" act=Callback::new(move |()| app.go(Page::Home(c.get_value()))) /> }.into_any()
            } else {
                let stopped = job.get().filter(|j| j.over && !j.error.is_empty());
                let home = c.get_value();
                view! {
                    <div class="wait">
                        {match stopped {
                            Some(j) => { let idea = j.title.clone(); view! {
                                <div class="panel sorry">
                                    <h2>"That did not work"</h2>
                                    <Steps job=j />
                                    <button class="big" on:click=move |_| { app.idea.set(idea.clone()); app.go(Page::Home(home.clone())) }>"Change the idea and try again"</button>
                                </div>
                            }.into_any() },
                            None if !failed.get().is_empty() => view! { <p class="error">{failed.get()}</p> }.into_any(),
                            None => view! { <Live job=job /> }.into_any(),
                        }}
                    </div>
                }.into_any()
            }}
        </div>
    }
}

/// The story while the writer writes it.
#[component]
fn Live(job: Memo<Option<Job>>) -> impl IntoView {
    let text = Memo::new(move |_| job.with(|j| j.as_ref().map(|j| j.text.clone()).unwrap_or_default()));
    // the header lines are for the machine
    let title = move || text.get().lines().find_map(|l| l.strip_prefix("title:").map(|t| t.trim().to_string())).unwrap_or_default();
    let story = move || text.get().split_once("---").map(|x| x.1.trim().to_string()).unwrap_or_default();
    view! {
        <div class="live">
            {move || if text.with(String::is_empty) {
                let has = |step: &str| job.with(|j| j.as_ref().is_some_and(|j| j.steps.iter().any(|s| s.name == step)));
                // an invented story or a joke has no step for the facts
                let now = if has(FACTS) { "First I look up the facts, then I write." } else if has(STORY) { "I am making up the story." } else { "I am working on it." };
                view! { <p>{now}" You can watch, and change everything afterwards."</p> }.into_any()
            } else {
                view! {
                    <h2>{title}</h2>
                    {move || story().split("\n\n").filter(|p| !p.trim().is_empty()).map(|p| {
                        let words = p.lines().filter(|l| !l.starts_with('[')).collect::<Vec<_>>().join(" ");
                        view! { <p>{words.replace('*', "")}</p> }
                    }).collect_view()}
                    <i class="caret"></i>
                }.into_any()
            }}
        </div>
    }
}

/// The strip above the editor while the video is being made.
#[component]
fn Making(job: Job, ready: RwSignal<bool>) -> impl IntoView {
    let app = app();
    let id = job.id;
    let n = job.steps.len().max(1) as f32;
    let done = job.steps.iter().filter(|s| s.mark == studio_api::Mark::Done).count() as f32;
    let now = job.steps.iter().find(|s| s.mark == studio_api::Mark::Doing).cloned();
    let share = (done + job.progress) / n;
    view! {
        <div class="making">
            <div class="bar"><div style:width=format!("{:.1}%", share * 100.0)></div></div>
            <b>{now.as_ref().map_or("Waiting for the video before it".to_string(), |s| s.name.clone())}</b>
            <span>{now.map(|s| s.note).unwrap_or_default()}</span>
            <span class="grow"></span>
            {move || ready.get().then(|| view! { <small>"Changes you make now go into the next version."</small> })}
            <button class="second" on:click=move |_| stop(app, id)>{move || if ready.get() { "Stop, I want to change something" } else { "Stop" }}</button>
        </div>
    }
}

/// "Scene 3, 0:21"
pub fn scene_name(ed: Ed, i: usize) -> String {
    let k = ed.board_scene(i);
    let t = ed.plan.with(|p| p.board.scenes.get(k).map_or(0.0, |s| s.start));
    format!("Scene {}, {}", i + 1, clock(t))
}
