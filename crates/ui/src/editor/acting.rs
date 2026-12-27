//! How the voice tells the story: a mood for every sentence, and the words that matter.
use super::Ed;
use crate::api;
use crate::parts::Chip;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::domain::acting::{self, MOODS};
use studio_api::domain::script::{Line, Script};

pub fn name_of(mood: &str) -> &'static str {
    MOODS.iter().find(|m| m.0 == mood).map_or("As it is", |m| m.1)
}

/// One line of the script, changed.
fn change(ed: Ed, i: usize, l: usize, f: impl FnOnce(&mut Line)) {
    ed.change(|s| if let Some(x) = s.scenes.get_mut(i).and_then(|s| s.lines.get_mut(l)) { f(x) });
}

/// The moods to choose from, and the words of the sentence to click on.
#[component]
pub fn Mood(i: usize, l: usize) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let line = Memo::new(move |_| ed.script.with(|s| s.scenes.get(i).and_then(|s| s.lines.get(l)).map(|l| (l.mood.clone(), l.words.iter().map(|w| (w.text.clone(), w.stress)).collect::<Vec<_>>())).unwrap_or_default()));
    let mood = Memo::new(move |_| line.get().0);
    view! {
        <div class="ways acts">
            <div class="chips">
                {MOODS.iter().map(|(id, name, when)| view! {
                    <span title=*when><Chip on=Signal::derive(move || mood.get() == *id) pick=Callback::new(move |()| change(ed, i, l, |x| x.mood = if x.mood == *id { String::new() } else { id.to_string() }))>{*name}</Chip></span>
                }).collect_view()}
            </div>
            <p class="hint">"Click the word that matters most; the voice gives it weight."</p>
            <div class="weights">
                {move || line.get().1.into_iter().enumerate().map(|(n, (text, on))| view! {
                    <button class:on=on aria-pressed=on.to_string() on:click=move |_| change(ed, i, l, |x| if let Some(w) = x.words.get_mut(n) { w.stress = !w.stress })>{text}</button>
                }).collect_view()}
            </div>
        </div>
    }
}

/// The voice of the whole story: it acts, or it only reads.
#[component]
pub fn Acting() -> impl IntoView {
    let ed = expect_context::<Ed>();
    let acts = Memo::new(move |_| ed.script.with(acting::is_directed));
    let count = Memo::new(move |_| ed.script.with(|s| {
        let lines = || s.scenes.iter().flat_map(|x| &x.lines);
        MOODS.iter().map(|m| (m.1, lines().filter(|l| l.mood == m.0).count())).filter(|m| m.1 > 0).collect::<Vec<_>>()
    }));
    let writer = Memo::new(move |_| ed.app.boot.with(|b| b.writer));
    let busy = RwSignal::new(false);
    let rules = move |_| {
        ed.change(|s: &mut Script| {
            acting::undirected(s);
            acting::direct(s, &[]);
        });
        ed.app.offer("The voice acts the story now. Listen to it.".to_string(), "Undo", move || ed.undo());
    };
    let ask = move |_| {
        busy.set(true);
        spawn_local(async move {
            // what was typed last must be saved first
            let r = match ed.store().await {
                Ok(_) => api::post::<Script>(&ed.url("/act"), &()).await,
                Err(e) => Err(e),
            };
            match r {
                Ok(s) => {
                    ed.replace(s);
                    ed.app.say("The writer has directed the voice. Undo brings the old way back.");
                }
                Err(e) => ed.app.oops(e),
            }
            busy.try_set(false);
        });
    };
    view! {
        <div class="panel acting">
            <h3>"Feeling"</h3>
            <p class="hint">{move || if acts.get() {
                "The voice acts this story. To change one sentence, click its mood in step 1, Story."
            } else {
                "The voice only reads this story. Let it act: joyful, sad, tense or dry, as the story needs it, with weight on the words that matter."
            }}</p>
            {move || acts.get().then(|| view! { <ul class="moods">{count.get().into_iter().map(|(name, n)| view! { <li>{name}<small>{n}</small></li> }).collect_view()}</ul> })}
            <div class="adds">
                <button class="second" disabled=move || busy.get() title="At once, by the rules of the studio; no writer is asked" on:click=rules>{move || if acts.get() { "Find the moods again" } else { "Let the voice act" }}</button>
                {move || writer.get().then(|| view! {
                    <button class="second" disabled=move || busy.get() title="The writer reads the whole story and answers one question" on:click=ask>{move || if busy.get() { "The writer reads the story\u{2026}" } else { "Let the writer direct it" }}</button>
                })}
                {move || acts.get().then(|| view! { <button class="quiet" disabled=move || busy.get() on:click=move |_| ed.change(acting::undirected)>"Only read it"</button> })}
            </div>
        </div>
    }
}
