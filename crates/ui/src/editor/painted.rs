//! The shots of a painted film: what every picture shows, how near the camera is, and "Draw again" for
//! the ones that the painter got wrong.
use super::Ed;
use crate::api;
use crate::parts::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::Job;
use studio_api::domain::catalog::Named;
use studio_api::domain::painting::{orders, orders_of, seen};
use studio_api::domain::script::{Args, Script};
use studio_api::domain::shots::{Shot, Size, WORLD, dress, order, settle};
use studio_api::domain::storyboard::Aspect;

const SIZES: &[Named] = &[("wide", "Far away"), ("medium", "Half a person"), ("close", "One face")];

fn size(s: Size) -> &'static str {
    match s {
        Size::Wide => "wide",
        Size::Medium => "medium",
        Size::Close => "close",
    }
}

fn aspect(ed: Ed) -> Aspect {
    if ed.wide.get() { Aspect::Wide } else { Aspect::Tall }
}

/// Asks for a job that paints: one shot, or all that are missing.
fn paint(ed: Ed, shot: Option<usize>) {
    ed.playing.set(false);
    let format = untrack(|| aspect(ed)).name();
    spawn_local(async move {
        // the newest change may still be on its way
        let r = match ed.store().await {
            Ok(()) => api::post::<Job>(&ed.url("/paint"), &serde_json::json!({ "formats": [format], "shot": shot })).await,
            Err(e) => Err(e),
        };
        match r {
            Ok(j) => ed.app.jobs.update(|l| if !l.iter().any(|x| x.id == j.id) { l.push(j) }),
            Err(e) => ed.app.oops(e),
        }
    });
}

#[component]
pub fn Shots(#[prop(into)] busy: Signal<bool>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let shots = Memo::new(move |_| ed.plan.with(|p| p.board.shots.clone()));
    let on = Memo::new(move |_| { let t = ed.t.get(); shots.with(|s| s.iter().rposition(|x| x.start <= t + 0.05).unwrap_or(0)) });
    let open = move |s: &Shot| ed.plan.with(|p| ed.painted.with(|there| seen(&p.board, s, aspect(ed), there).is_none()));
    let missing = Memo::new(move |_| shots.with(|v| v.iter().filter(|s| open(s)).count()));
    // in the style "TV anime" people move in some of them
    let moves = Memo::new(move |_| ed.plan.with(|p| ed.painted.with(|there| orders(&p.board, &[aspect(ed)], there).iter().filter(|o| o.moves && !there.contains(&o.file)).count())));
    // when every picture has its words, the writer is only asked for other ones
    let told = Memo::new(move |_| shots.with(|s| s.iter().all(|s| s.told)));
    let asking = RwSignal::new(false);
    let describe = move |all: bool| {
        asking.set(true);
        spawn_local(async move {
            let r = match ed.store().await {
                Ok(()) => api::post::<Script>(&ed.url("/imagine"), &all).await,
                Err(e) => Err(e),
            };
            if asking.try_set(false).is_some() {
                return;
            }
            match r {
                Ok(_) => ed.renew(),
                Err(e) => ed.app.oops(e),
            }
        });
    };
    let small = move |i: usize| {
        let t = shots.with(|s| s.get(i).map_or(0.0, |s| s.start + (s.end - s.start) * 0.5));
        let (a, w) = if ed.wide.get() { ("wide", 240) } else { ("tall", 135) };
        ed.plan.with(|p| format!("/api/plans/{}/frame?t={t:.2}&a={a}&w={w}&v={}", p.key, ed.painted.with(|p| p.len())))
    };
    view! {
        <div class="panel painted">
            <h3>"The painted pictures"</h3>
            <p class="hint">{move || match (shots.with(Vec::len), missing.get()) {
                (n, 0) if moves.get() > 0 => format!("All {n} pictures are painted. In {} of them people will move; each takes 10 to 20 minutes, so look at the pictures first.", moves.get()),
                (n, 0) => format!("All {n} pictures are painted."),
                (n, m) => format!("{} of {n} pictures are painted for this format. The others are painted before the video is made; one takes about a minute.", n - m),
            }}</p>
            <div class="adds">
                <button class="second" disabled=move || busy.get() || missing.get() + moves.get() == 0 on:click=move |_| paint(ed, None)>{move || if missing.get() == 0 && moves.get() > 0 { "Let them move now".to_string() } else if missing.get() == 0 { "Nothing to paint".to_string() } else { format!("Paint {} now", if missing.get() == 1 { "it".into() } else { format!("these {}", missing.get()) }) }}</button>
                <button class="second" disabled=move || asking.get() || busy.get() title="The writer reads the story and says what every picture shows" on:click=move |_| describe(told.get_untracked())>{move || if asking.get() { "The writer thinks\u{2026}" } else if told.get() { "Let the writer describe all again" } else { "Let the writer describe them" }}</button>
            </div>
            <Area label="When and where the story happens" rows=2 hint="Empty: today. For example: Ancient Egypt, mud-brick walls, clay ovens, baskets, oil lamps" value=Signal::derive(move || ed.script.with(|s| s.get(WORLD).to_string())) set=Callback::new(move |v: String| ed.change(|s| settle(s, &v))) />
            <div class="strip">
                <For each=move || 0..shots.with(Vec::len) key=|i| *i let:i>
                    <button class="shot" class:on=move || on.get() == i class:open=move || shots.with(|v| v.get(i).is_some_and(open)) aria-pressed=move || (on.get() == i).to_string() title=move || shots.with(|s| s.get(i).map(|s| s.see.clone()).unwrap_or_default())
                        on:click=move |_| { ed.playing.set(false); ed.t.set(shots.with_untracked(|s| s.get(i).map_or(0.0, |s| s.start + (s.end - s.start) * 0.5))); ed.stopped() }>
                        <img src=move || small(i) alt="" /><i>{i + 1}</i>
                    </button>
                </For>
            </div>
            <One shots=shots on=on busy=busy />
        </div>
    }
}

/// The words and the size of the picture at this moment.
#[component]
fn One(shots: Memo<Vec<Shot>>, on: Memo<usize>, busy: Signal<bool>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let shot = Memo::new(move |_| shots.with(|s| s.get(on.get()).cloned()).unwrap_or_default());
    let put = move |k: &'static str, v: String| {
        let w = shot.with_untracked(|s| s.word);
        ed.change(|s| order(s, w, &Args::from([(k.to_string(), v)])));
    };
    // a new number makes a new picture of the same words
    let again = move |_| {
        let (i, ready) = (on.get_untracked(), untrack(|| ed.plan.with(|p| ed.painted.with(|there| orders_of(&p.board, on.get(), &[aspect(ed)], there).iter().all(|o| there.contains(&o.file))))));
        if ready {
            put("take", (shot.with_untracked(|s| s.take) + 1).to_string());
        }
        paint(ed, Some(i));
    };
    let ready = move || ed.plan.with(|p| ed.painted.with(|there| shot.with(|s| seen(&p.board, s, aspect(ed), there).is_some())));
    view! {
        {move || (!shots.with(Vec::is_empty)).then(|| view! {
            <p class="said">{move || format!("\u{201c}{}\u{201d}", shot.with(|s| s.said.clone()))}</p>
            <Area label="What the picture shows" rows=3 value=Signal::derive(move || shot.with(|s| s.see.clone())) set=Callback::new(move |v: String| put("see", v)) />
            <p class="hint">{move || if shot.with(|s| s.told) { "The painter knows only these words. Call people as in the story, like \u{201c}the rower\u{201d}; then they look the same every time." } else { "These words come from the scene below. Change them, or let the writer do it." }}</p>
            <For each=move || shot.with(|s| s.who.iter().map(|f| f.name.clone()).collect::<Vec<_>>()) key=|n| n.clone() let:name>
                {
                    let (is, to) = (name.clone(), name.clone());
                    view! { <Area label=format!("How the {name} looks, in all pictures") rows=2 value=Signal::derive(move || shot.with(|s| s.who.iter().find(|f| f.name == is).map(|f| f.look.clone()).unwrap_or_default())) set=Callback::new(move |v: String| ed.app.boot.with_untracked(|b| ed.change(|s| dress(s, &b.cast, &to, &v)))) /> }
                }
            </For>
            <div class="row tight">
                <Chips options=SIZES value=Signal::derive(move || size(shot.with(|s| s.size)).to_string()) pick=Callback::new(move |v| put("shot", v)) />
                <span class="grow"></span>
                <button class="big" disabled=move || busy.get() on:click=again>{move || if ready() { "Draw again" } else { "Paint this picture" }}</button>
            </div>
        })}
    }
}
