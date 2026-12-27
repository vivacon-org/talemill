//! Does this channel look like a factory? What comes again and again in its last videos.
use crate::api;
use crate::app::app;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::domain::variety::Variety;

#[component]
pub fn Alike(channel: String) -> impl IntoView {
    let app = app();
    let seen = RwSignal::new(None::<Variety>);
    let url = StoredValue::new(format!("/api/channels/{channel}/variety"));
    Effect::new(move |_| {
        // a new video is a new habit, or the end of one
        app.news();
        let url = url.get_value();
        spawn_local(async move {
            if let Ok(v) = api::get::<Variety>(&url).await
                && seen.try_with_untracked(|s| s.as_ref() != Some(&v)) == Some(true)
            {
                seen.set(Some(v));
            }
        });
    });
    // two videos have no habits yet
    move || seen.get().filter(|v| !v.habits.is_empty()).map(|v| {
        let bad = v.habits.iter().filter(|h| !h.ok).count();
        let short = match bad {
            0 => "no habits that somebody would notice".to_string(),
            1 => "1 thing comes again and again".to_string(),
            n => format!("{n} things come again and again"),
        };
        view! {
            <details class="panel alike">
                <summary>{format!("Do your videos look alike? Variety {:.0} out of 100, {short}", v.score)}</summary>
                <p class="hint">{format!("YouTube looks at the whole channel. It does not pay for videos that look \"made with a template\", and its spam policy names \"the exact same background music\" across many videos. This compares your last {} videos. The number is our own measure, not one of YouTube.", v.videos)}</p>
                <ul class="findings">
                    {v.habits.into_iter().map(|h| view! {
                        <li class:bad=!h.ok><span>
                            {if h.times > 0 { format!("{}: {} ({} of {})", h.what, h.value, h.times, h.of) } else { format!("{}: {}", h.what, h.value) }}
                            {(!h.advice.is_empty()).then(|| view! { <small>{h.advice}</small> })}
                        </span></li>
                    }).collect_view()}
                </ul>
            </details>
        }
    })
}
