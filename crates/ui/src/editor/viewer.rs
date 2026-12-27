//! Is it boring? Somebody hears the story for the first time and says where they would leave.
use super::Ed;
use super::story::focus;
use crate::api;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::domain::edit::Moment;
use studio_api::domain::viewer::{Felt, View, heard};

#[component]
pub fn Viewer() -> impl IntoView {
    let ed = expect_context::<Ed>();
    let view = RwSignal::new(None::<View>);
    let busy = RwSignal::new(false);
    Effect::new(move |_| {
        ed.app.news();
        let url = ed.url("/viewer");
        spawn_local(async move {
            if let Ok(Some(v)) = api::get::<Option<View>>(&url).await {
                view.try_set(Some(v));
            }
        });
    });
    let ask = move |_| {
        busy.set(true);
        spawn_local(async move {
            // the newest change may still be on its way
            let r = match ed.store().await {
                Ok(_) => api::post::<View>(&ed.url("/viewer"), &()).await,
                Err(e) => Err(e),
            };
            match r {
                Ok(v) => { view.try_set(Some(v)); }
                Err(e) => ed.app.oops(e),
            }
            busy.try_set(false);
        });
    };
    // sentences that were changed since then are no longer what the viewer heard
    let now = Memo::new(move |_| ed.script.with(heard));
    let writer = ed.app.boot.with_untracked(|b| b.writer);
    view! {
        <div class="panel viewer">
            <h3>"Is it boring?"</h3>
            <p class="hint">"Somebody who does not know this story hears it and says after every sentence whether they want to know more. It is an AI and only a guess: real viewers decide."</p>
            {move || view.get().map(|v| view! { <Said v=v now=now /> })}
            <button class="second" disabled=move || busy.get() || !writer on:click=ask>
                {move || if !writer { "No writer is set up" } else if busy.get() { "Listening\u{2026} about 20 seconds" } else if view.with(Option::is_some) { "Let them hear it again" } else { "Let somebody hear it" }}
            </button>
        </div>
    }
}

#[component]
fn Said(v: View, now: Memo<Vec<String>>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let row = |i: usize, f: &Felt, why: String| {
        let (text, t) = (f.text.clone(), f.text.clone());
        let go = move |_| if let Some((s, l)) = place(ed, &t) {
            // only the chosen scene is open
            ed.look(s, Moment::Word(l, 0));
            focus(s, l, 0)
        };
        let gone = { let t = f.text.clone(); move || !now.with(|n| n.contains(&t)) };
        view! { <li class="bad" class:gone=gone><span>{format!("{}. {text}", i + 1)}<small>{why}</small></span><button class="quiet" on:click=go>"Go there"</button></li> }
    };
    // the whole row in one line: which sentence of it has to change is for the user to decide
    let rows = v.dull().into_iter().map(|(a, b)| row(a, &v.felt[a], format!("Nothing new from here to sentence {}: make it shorter, or put a surprise in.", b + 1))).collect_view();
    let good = v.dull().is_empty();
    let leave = v.leave.as_ref().and_then(|(i, why)| Some(row(*i, v.felt.get(*i)?, format!("If they leave, then here: {why}"))));
    let best = v.felt.iter().filter(|f| f.points == 3).map(|f| view! { <li><span>{f.text.clone()}<small>{format!("\u{201c}{}\u{201d}", f.thought)}</small></span></li> }).collect_view();
    view! {
        <p>{if v.retell.is_empty() { "They would tell nobody about it. A story needs one thing that people want to repeat.".to_string() } else { format!("What they would tell a friend: \u{201c}{}\u{201d}", v.retell) }}</p>
        <ul class="findings">{rows}{leave}{good.then(|| view! { <li><span>"No place is dull for long."</span></li> })}</ul>
        <details class="took"><summary>"What they liked most"</summary><ul class="findings">{best}</ul></details>
    }
}

/// Scene and line of a sentence.
fn place(ed: Ed, text: &str) -> Option<(usize, usize)> {
    ed.script.with_untracked(|s| s.scenes.iter().enumerate().find_map(|(i, x)| x.lines.iter().position(|l| l.caption_text() == text).map(|l| (i, l))))
}
