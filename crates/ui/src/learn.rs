//! Learning from a video that many people watched: the user pastes its words and sees why people stayed,
//! what they felt step by step, and other stories that pull in the same way.
use crate::api;
use crate::app::app;
use crate::parts::{Chip, Switch};
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::domain::lesson::{Lesson, MANY};
use studio_api::{Study, Topic};

/// "url": the topics of the channel, for a way of telling. "tales": it can also tell what never happened.
#[component]
pub fn Learn(#[prop(into)] channel: String, #[prop(into)] url: Signal<String>, #[prop(into)] way: Signal<String>, #[prop(into)] tales: Signal<bool>, invented: bool, pick: Callback<Topic>, kept: Callback<Vec<Topic>>, close: Callback<()>) -> impl IntoView {
    let app = app();
    // who only has a look at another page finds the words again
    let place = StoredValue::new(format!("{channel}/learn"));
    let words = RwSignal::new(app.drafts.with_value(|d| place.with_value(|p| d.get(p).map(|x| x[0].clone()))).unwrap_or_default());
    Effect::new(move |_| {
        let now = [words.get(), String::new(), String::new()];
        app.drafts.update_value(|d| drop(d.insert(place.get_value(), now)));
    });
    let channel = StoredValue::new(channel);
    let (many, invented, busy) = (RwSignal::new(MANY[1]), RwSignal::new(invented), RwSignal::new(false));
    let lesson = RwSignal::new(None::<Lesson>);
    let look = move |_| {
        busy.set(true);
        let truth = if tales.get_untracked() && invented.get_untracked() { "&truth=invented" } else { "" };
        let to = format!("/api/channels/{}/learn?kind={}{truth}", channel.get_value(), way.get_untracked());
        let ask = Study { words: words.get_untracked(), many: many.get_untracked() };
        spawn_local(async move {
            match api::post::<Lesson>(&to, &ask).await {
                Ok(l) => drop(lesson.try_set(Some(l))),
                Err(e) => app.oops(e),
            }
            busy.try_set(false);
        });
    };
    let keep = Callback::new(move |t: Topic| {
        let url = url.get_untracked();
        spawn_local(async move {
            match api::put::<Vec<Topic>>(&url, &t).await {
                Ok(all) => {
                    // it waits among the topics now
                    lesson.try_update(|l| if let Some(l) = l { l.stories.retain(|x| x.topic != t.topic) });
                    kept.run(all);
                    app.say(format!("\u{201c}{}\u{201d} is on the list now.", t.topic));
                }
                Err(e) => app.oops(e),
            }
        });
    });
    view! {
        <div class="choosing wide learn">
            <p class="hint">"Paste the words of a video that many people watched to the end. The writer finds out why they stayed, and proposes other stories that pull in the same way. The words are not kept, and nothing of them is used again. On YouTube you find them below the video: \u{201c}more\u{201d}, \u{201c}Show transcript\u{201d}."</p>
            <textarea rows="6" aria-label="The words of the video" placeholder="All words of the video, as they were spoken" prop:value=move || words.get() on:input=move |e| words.set(event_target_value(&e))></textarea>
            <div class="field"><span>"How many new stories?"</span>
                <div class="chips">{MANY.map(|n| view! { <Chip on=Signal::derive(move || many.get() == n) pick=Callback::new(move |()| many.set(n))>{n}</Chip> })}</div>
            </div>
            {move || tales.get().then(|| view! { <Switch label="Invented stories. Without this they are true, and each has an article in Wikipedia" on=invented set=Callback::new(move |v| invented.set(v)) /> })}
            <div class="go">
                <button class="big" disabled=move || busy.get() || words.with(|w| w.trim().is_empty()) on:click=look>{move || if busy.get() { "Thinking\u{2026}" } else if lesson.with(Option::is_some) { "Find other stories" } else { "Find out why it works" }}</button>
                <button class="second" on:click=move |_| close.run(())>"Close"</button>
            </div>
            {move || lesson.get().map(|l| view! {
                <div class="taught">
                    <div><h3>"Why people stay"</h3><ul>{l.why.into_iter().map(|w| view! { <li>{w}</li> }).collect_view()}</ul></div>
                    <div><h3>"What they feel, step by step"</h3><ol>{l.steps.into_iter().map(|s| view! { <li><b>{s.feels}</b>": "{s.does}</li> }).collect_view()}</ol></div>
                </div>
                <div class="row">
                    {l.stories.into_iter().map(|t| {
                        let (a, b) = (t.clone(), t.clone());
                        view! {
                            <article class="slip topic">
                                <button class="take" title="Take this one" on:click=move |_| pick.run(a.clone())><b>{t.hook}</b><span>{t.topic}</span></button>
                                <footer><button class="quiet" on:click=move |_| keep.run(b.clone())>"Keep it for later"</button></footer>
                            </article>
                        }
                    }).collect_view()}
                </div>
            })}
        </div>
    }
}
