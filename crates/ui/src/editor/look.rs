//! Step 4: the style, shown with the user's own picture.
use super::Ed;
use crate::parts::*;
use crate::styles::StyleCards;
use leptos::prelude::*;

#[component]
pub fn Looks(next: Callback<()>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    // the moment when the page was opened: playing must not redraw nine pictures all the time
    let shot = Signal::derive(move || {
        let key = ed.plan.with(|p| p.key.clone());
        if key.is_empty() || ed.playing.get() { String::new() } else { format!("/api/plans/{key}/frame?t={:.2}&a=wide&w=480", ed.t.get()) }
    });
    let kept = RwSignal::new(String::new());
    Effect::new(move |_| {
        let s = shot.get();
        if !s.is_empty() {
            kept.set(s);
        }
    });
    // nothing is chosen until the video is there
    let value = Signal::derive(move || if ed.plan.with(|p| p.key.is_empty()) { String::new() } else { ed.style() });
    view! {
        <div class="panel intro"><h2>"The style"</h2><p>"This is your video in every style. Click one to use it; you can change it back at any time."</p></div>
        <div class="panel big-styles">
            <StyleCards value=value pick=Callback::new(move |s| ed.meta("style", s)) shot=Signal::derive(move || kept.get()) />
        </div>
        <div class="panel">
            <h3>"Small name in the corner"</h3>
            <Line label="Leave it empty for none" value=Signal::derive(move || ed.plan.with(|p| p.board.meta.get("watermark").cloned().unwrap_or_default())) hint="@yourchannel" set=Callback::new(move |v: String| ed.change(|s| drop(s.meta.insert("watermark".into(), v.trim().to_string())))) />
        </div>
        <div class="go"><span class="grow"></span><button class="big" on:click=move |_| next.run(())>"Next: finish"</button></div>
    }
}
