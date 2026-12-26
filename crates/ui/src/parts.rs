//! Small building blocks used on every page.
use leptos::prelude::*;
use studio_api::domain::catalog::Named;
use wasm_bindgen::JsCast;

/// A window over the page. Escape or a click beside it closes it.
#[component]
pub fn Dialog(#[prop(into)] title: String, close: Callback<()>, #[prop(optional)] wide: bool, children: Children) -> impl IntoView {
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" {
            close.run(());
        }
    });
    on_cleanup(move || keys.remove());
    view! {
        <div class="veil" on:pointerdown=move |_| close.run(())>
            <section class="dialog" class:wide=wide role="dialog" aria-modal="true" on:pointerdown=|e| e.stop_propagation()>
                <header>
                    <h2>{title}</h2>
                    <button class="round" title="Close" on:click=move |_| close.run(())>"\u{2715}"</button>
                </header>
                <div class="body">{children()}</div>
            </section>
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
            {options.iter().map(|(id, name)| view! { <button class="chip" class:on=move || value.get() == *id on:click=move |_| pick.run(id.to_string())>{*name}</button> }).collect_view()}
        </div>
    }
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
