//! Small building blocks used on every page.
use leptos::prelude::*;
use std::cell::RefCell;
use studio_api::domain::catalog::Named;
use wasm_bindgen::JsCast;

thread_local! {
    /// The windows that are open, the newest last. Only that one listens to the keys.
    static OPEN: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

const REACH: &str = "button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea, a[href], summary";

/// A window is open: the keys belong to it, not to the page.
pub fn window_open() -> bool {
    OPEN.with_borrow(|o| !o.is_empty())
}

fn active() -> Option<web_sys::HtmlElement> {
    document().active_element().and_then(|e| e.dyn_into().ok())
}

/// What can be reached with the Tab key inside of something.
fn reachable(root: &web_sys::Element) -> Vec<web_sys::HtmlElement> {
    let Ok(l) = root.query_selector_all(REACH) else { return vec![] };
    (0..l.length()).filter_map(|i| l.item(i)?.dyn_into::<web_sys::HtmlElement>().ok()).filter(|e| e.offset_parent().is_some()).collect()
}

/// A window over the page. Escape or a click beside it closes it. The keyboard stays inside
/// and goes back to where it was.
#[component]
pub fn Dialog(#[prop(into)] title: String, close: Callback<()>, #[prop(optional)] wide: bool, children: Children) -> impl IntoView {
    let root = NodeRef::<leptos::html::Section>::new();
    let before = StoredValue::new_local(active());
    let me = OPEN.with_borrow_mut(|o| {
        let me = o.last().map_or(1, |l| l + 1);
        o.push(me);
        me
    });
    // nothing plays on behind it
    crate::media::hush("audio, video", None);
    let page = document().document_element();
    if let Some(p) = &page {
        let _ = p.class_list().add_1("held");
    }
    Effect::new(move |_| {
        if root.get().is_none() {
            return;
        }
        request_animation_frame(move || {
            let Some(r) = root.try_get_untracked().flatten() else { return };
            // a box to type in first; else the window itself, so that no button looks chosen
            let first = r.query_selector(".body input[type=search], .body input[type=text], .body textarea").ok().flatten().and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
            let _ = first.unwrap_or_else(|| (*r).clone().unchecked_into()).focus();
        });
    });
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if OPEN.with_borrow(|o| o.last() != Some(&me)) {
            return;
        }
        match e.key().as_str() {
            "Escape" => close.run(()),
            "Tab" => {
                let Some(r) = root.get_untracked() else { return };
                let (all, now) = (reachable(&r), active());
                let (Some(first), Some(last)) = (all.first(), all.last()) else { return };
                let outside = !now.as_ref().is_some_and(|n| r.contains(Some(n)));
                let to = if e.shift_key() && (outside || now.as_ref() == Some(first) || now.as_ref() == Some(&r)) {
                    last
                } else if !e.shift_key() && (outside || now.as_ref() == Some(last)) {
                    first
                } else {
                    return;
                };
                e.prevent_default();
                let _ = to.focus();
            }
            _ => {}
        }
    });
    on_cleanup(move || {
        keys.remove();
        OPEN.with_borrow_mut(|o| o.retain(|x| *x != me));
        if !window_open() {
            if let Some(p) = document().document_element() {
                let _ = p.class_list().remove_1("held");
            }
        }
        if let Some(b) = before.try_get_value().flatten() {
            let _ = b.focus();
        }
    });
    let name = format!("window-{me}");
    view! {
        <div class="veil" on:pointerdown=move |_| close.run(())>
            <section class="dialog" class:wide=wide role="dialog" aria-modal="true" aria-labelledby=name.clone() tabindex="-1" node_ref=root on:pointerdown=|e| e.stop_propagation()>
                <header>
                    <h2 id=name.clone()>{title}</h2>
                    <button class="round" title="Close" on:click=move |_| close.run(())>"\u{2715}"</button>
                </header>
                <div class="body">{children()}</div>
            </section>
        </div>
    }
}

/// Asks before something that costs, or that cannot be undone.
#[component]
pub fn Sure(#[prop(into)] title: String, #[prop(into)] text: Signal<String>, #[prop(into)] yes: String, #[prop(optional)] bad: bool, close: Callback<()>, act: Callback<()>) -> impl IntoView {
    view! {
        <Dialog title=title close=close>
            <p>{move || text.get()}</p>
            <div class="go">
                <button class="big" class:bad=bad on:click=move |_| { close.run(()); act.run(()) }>{yes}</button>
                <button class="second" on:click=move |_| close.run(())>"No"</button>
            </div>
        </Dialog>
    }
}

/// A button with three dots that opens a short list. It closes with Escape, with a click
/// elsewhere, and when something was chosen.
#[component]
pub fn Menu(#[prop(into)] label: String, children: ChildrenFn) -> impl IntoView {
    let open = RwSignal::new(false);
    let root = NodeRef::<leptos::html::Div>::new();
    let inside = move |t: Option<web_sys::EventTarget>| t.and_then(|t| t.dyn_into::<web_sys::Node>().ok()).is_some_and(|n| root.get_untracked().is_some_and(|r| r.contains(Some(&n))));
    let down = window_event_listener(leptos::ev::pointerdown, move |e| if open.get_untracked() && !inside(e.target()) { open.set(false) });
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && open.get_untracked() {
            open.set(false);
            if let Some(b) = root.get_untracked().and_then(|r| reachable(&r).into_iter().next()) {
                let _ = b.focus();
            }
        }
    });
    on_cleanup(move || {
        down.remove();
        keys.remove();
    });
    view! {
        <div class="more-menu" node_ref=root>
            <button class="round" title=label aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>"\u{22ef}"</button>
            {move || open.get().then(|| view! { <div class="menu" on:click=move |_| open.set(false)>{children()}</div> })}
        </div>
    }
}

/// Nothing is here: says why, and shows a way on.
#[component]
pub fn Empty(#[prop(into)] title: String, #[prop(into)] text: String, #[prop(into)] button: String, act: Callback<()>) -> impl IntoView {
    view! {
        <div class="wait">
            <div class="panel sorry">
                <h1>{title}</h1>
                <p>{text}</p>
                <button class="big" on:click=move |_| act.run(())>{button}</button>
            </div>
        </div>
    }
}

/// A slider that shows its value while it moves and reports when it is let go.
#[component]
pub fn Slide(#[prop(into)] label: String, min: f32, max: f32, step: f32, #[prop(into)] value: Signal<f32>, set: Callback<f32>, #[prop(optional, into)] unit: String) -> impl IntoView {
    let live = RwSignal::new(value.get_untracked());
    Effect::new(move |_| live.set(value.get()));
    let digits = if step >= 1.0 { 0 } else if step >= 0.1 { 1 } else { 2 };
    let read = |e: &web_sys::Event| event_target_value(e).parse::<f32>().unwrap_or(0.0);
    view! {
        <label class="slide">
            <span>{label}</span>
            <input type="range" min=min max=max step=step prop:value=move || live.get().to_string() on:input=move |e| live.set(read(&e)) on:change=move |e| set.run(read(&e)) />
            <b>{move || format!("{:.*}", digits, live.get())}{unit}</b>
        </label>
    }
}

/// Words to choose one from.
#[component]
pub fn Chips(options: &'static [Named], #[prop(into)] value: Signal<String>, pick: Callback<String>) -> impl IntoView {
    view! {
        <div class="chips">
            {options.iter().map(|(id, name)| view! { <button class="chip" class:on=move || value.get() == *id aria-pressed=move || (value.get() == *id).to_string() on:click=move |_| pick.run(id.to_string())>{*name}</button> }).collect_view()}
        </div>
    }
}

/// One word that is on or off, or one of many to choose from.
#[component]
pub fn Chip(#[prop(into)] on: Signal<bool>, pick: Callback<()>, #[prop(optional, into)] about: String, #[prop(optional, into)] off: Signal<bool>, children: Children) -> impl IntoView {
    view! { <button class="chip" class:on=move || on.get() aria-pressed=move || on.get().to_string() title=(!about.is_empty()).then_some(about) disabled=move || off.get() on:click=move |_| pick.run(())>{children()}</button> }
}

/// A switch with a sentence.
#[component]
pub fn Switch(#[prop(into)] label: String, #[prop(into)] on: Signal<bool>, set: Callback<bool>) -> impl IntoView {
    view! {
        <label class="switch">
            <input type="checkbox" prop:checked=move || on.get() on:change=move |e| set.run(event_target_checked(&e)) />
            <i></i>
            <span>{label}</span>
        </label>
    }
}

/// One line of text that reports when the user is done with it.
#[component]
pub fn Line(#[prop(into)] label: String, #[prop(into)] value: Signal<String>, set: Callback<String>, #[prop(optional, into)] hint: String) -> impl IntoView {
    view! {
        <label class="field">
            <span>{label}</span>
            <input type="text" placeholder=hint prop:value=move || value.get() on:change=move |e| set.run(event_target_value(&e)) on:keydown=|e| if e.key() == "Enter" { blur(&e) } />
        </label>
    }
}

/// Several lines of text.
#[component]
pub fn Area(#[prop(into)] label: String, #[prop(into)] value: Signal<String>, set: Callback<String>, #[prop(optional, into)] hint: String, #[prop(default = 3)] rows: u32) -> impl IntoView {
    view! {
        <label class="field">
            <span>{label}</span>
            <textarea rows=rows placeholder=hint prop:value=move || value.get() on:change=move |e| set.run(event_target_value(&e))></textarea>
        </label>
    }
}

/// A field reports its text when it is left. This leaves it, before its page is gone.
pub fn done_typing() {
    if let Some(e) = active() {
        let _ = e.blur();
    }
}

pub fn blur(e: &web_sys::KeyboardEvent) {
    if let Some(t) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) {
        let _ = t.blur();
    }
}

/// Seconds as people read them: 1:05.
pub fn clock(t: f32) -> String {
    let t = t.max(0.0) as u32;
    format!("{}:{:02}", t / 60, t % 60)
}

pub fn copy_text(t: &str) {
    let _ = window().navigator().clipboard().write_text(t);
}

/// The day on the calendar of the user: "2026-12-26".
pub fn today() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}

/// A long list in pages: nobody scrolls to its end.
#[derive(Clone, Copy)]
pub struct Pages {
    at: RwSignal<usize>,
    per: usize,
    count: Signal<usize>,
}

impl Pages {
    pub fn new(per: usize, count: impl Fn() -> usize + Send + Sync + 'static) -> Self {
        Self { at: RwSignal::new(0), per, count: Signal::derive(count) }
    }
    fn last(self) -> usize {
        self.count.get().saturating_sub(1) / self.per
    }
    /// The page that is open. A list that became shorter shows its last one.
    fn now(self) -> usize {
        self.at.get().min(self.last())
    }
    /// What is shown now, of all.
    pub fn cut<T>(self, all: Vec<T>) -> Vec<T> {
        all.into_iter().skip(self.now() * self.per).take(self.per).collect()
    }
    /// Back to the beginning, because something else is looked for.
    pub fn first(self) {
        self.at.set(0);
    }
    /// The number of the page that is open, from 0.
    pub fn open(self) -> usize {
        self.now()
    }
    /// To the page with this thing on it.
    pub fn show(self, i: usize) {
        self.at.set(i / self.per);
    }
}

/// The numbers under a list with pages; nothing while everything fits on one.
#[component]
pub fn Turn(pages: Pages, /** What is counted: "videos". */ what: &'static str) -> impl IntoView {
    let line = NodeRef::<leptos::html::Nav>::new();
    let go = move |to: usize| {
        pages.at.set(to);
        // the numbers stay under the mouse, also when the last page is shorter
        let top = |n: &web_sys::HtmlElement| n.get_bounding_client_rect().top();
        let before = line.get_untracked().map(|n| top(&n));
        request_animation_frame(move || {
            if let (Some(b), Some(n)) = (before, line.try_get_untracked().flatten()) {
                window().scroll_by_with_x_and_y(0.0, top(&n) - b);
            }
        });
    };
    // 1 … 4 [5] 6 … 12
    let numbers = move || {
        let (now, last) = (pages.now(), pages.last());
        let mut v: Vec<Option<usize>> = vec![];
        for i in (0..=last).filter(|i| *i == 0 || *i == last || i.abs_diff(now) < 2) {
            if v.last().is_some_and(|l| l.is_some_and(|l| l + 1 < i)) {
                v.push(None);
            }
            v.push(Some(i));
        }
        v
    };
    move || (pages.last() > 0).then(|| view! {
        <nav class="turn" aria-label=format!("Pages of the {what}") node_ref=line>
            <button class="round" title="The page before" disabled=move || pages.now() == 0 on:click=move |_| go(pages.now() - 1)>"\u{2190}"</button>
            {move || numbers().into_iter().map(|i| match i {
                Some(i) => { let on = i == pages.now(); view! { <button class="number" class:on=on aria-current=on.then_some("page") on:click=move |_| go(i)>{i + 1}</button> }.into_any() }
                None => view! { <i>"\u{2026}"</i> }.into_any(),
            }).collect_view()}
            <button class="round" title="The next page" disabled=move || pages.now() == pages.last() on:click=move |_| go(pages.now() + 1)>"\u{2192}"</button>
            <small>{move || { let (a, n) = (pages.now() * pages.per, pages.count.get()); format!("{}\u{2013}{} of {n} {what}", a + 1, (a + pages.per).min(n)) }}</small>
        </nav>
    })
}

/// The parts of a long page as tabs: one of them is open, the others are one click away.
#[component]
pub fn Sections(names: &'static [Named], open: RwSignal<&'static str>) -> impl IntoView {
    view! {
        <div class="tabs sections" role="tablist">
            {names.iter().map(|(id, name)| view! { <button role="tab" class:on=move || open.get() == *id aria-selected=move || (open.get() == *id).to_string() on:click=move |_| open.set(id)>{*name}</button> }).collect_view()}
        </div>
    }
}

/// The box to look for something in a list.
#[component]
pub fn Find(#[prop(into)] label: String, text: RwSignal<String>) -> impl IntoView {
    view! { <input type="search" class="look-for" aria-label=label.clone() placeholder=label prop:value=move || text.get() on:input=move |e| text.set(event_target_value(&e)) /> }
}
