//! Everything on the page that plays: the preview, the finished films and the short sounds to try out.
//! Only one of them plays at a time, and the space bar belongs to the one that was used last.
use leptos::prelude::*;
use std::cell::{Cell, RefCell};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::HtmlMediaElement;

thread_local! {
    /// The finished film that was played last, when nothing else was played since then.
    static FILM: RefCell<Option<HtmlMediaElement>> = const { RefCell::new(None) };
    /// The user goes through the page with the Tab key, not with the mouse.
    static TABS: Cell<bool> = const { Cell::new(false) };
}

fn playing(which: &str) -> Vec<HtmlMediaElement> {
    let Ok(l) = document().query_selector_all(which) else { return vec![] };
    (0..l.length()).filter_map(|i| l.item(i)?.dyn_into::<HtmlMediaElement>().ok()).filter(|m| !m.paused()).collect()
}

/// Stops what plays, except one.
pub fn hush(which: &str, but: Option<&HtmlMediaElement>) {
    for m in playing(which).iter().filter(|m| Some(*m) != but) {
        let _ = m.pause();
    }
}

/// Something else plays.
pub fn others(me: &HtmlMediaElement) -> bool {
    playing("audio, video").iter().any(|m| m != me)
}

/// Starts it. Says so when the browser refuses; a stop that comes sooner than the sound is no error.
pub fn start(m: &HtmlMediaElement, refused: impl Fn() + 'static) {
    let Ok(p) = m.play() else { return };
    leptos::task::spawn_local(async move {
        if let Err(e) = wasm_bindgen_futures::JsFuture::from(p).await {
            if js_sys::Reflect::get(&e, &"name".into()).ok().and_then(|n| n.as_string()).as_deref() != Some("AbortError") {
                refused();
            }
        }
    });
}

/// The film that the space bar belongs to, as long as it can be seen.
fn film() -> Option<HtmlMediaElement> {
    FILM.with_borrow(Clone::clone).filter(|f| f.is_connected() && f.offset_parent().is_some())
}

/// Plays or stops the film that was used last. False: there is none.
pub fn toggle_film() -> bool {
    let Some(f) = film() else { return false };
    if f.paused() { start(&f, || {}) } else { drop(f.pause()) }
    true
}

/// A button that was reached with the Tab key is pressed with the space bar. One that was only
/// clicked with the mouse is not: there the space bar means "play".
pub fn tabs() -> bool {
    TABS.get()
}

/// For the whole page, once.
pub fn watch() {
    let heard = Closure::<dyn Fn(web_sys::Event)>::new(|e: web_sys::Event| {
        let Some(m) = e.target().and_then(|t| t.dyn_into::<HtmlMediaElement>().ok()).filter(|m| !m.paused()) else { return };
        hush("audio, video", Some(&m));
        FILM.set(Some(m).filter(|m| m.tag_name() == "VIDEO"));
    });
    // these events do not climb up the page; they are caught on their way down
    let _ = document().add_event_listener_with_callback_and_bool("play", heard.as_ref().unchecked_ref(), true);
    heard.forget();
    let _ = window_event_listener(leptos::ev::keydown, |e| if e.key() == "Tab" { TABS.set(true) });
    let _ = window_event_listener(leptos::ev::pointerdown, |_| TABS.set(false));
}
