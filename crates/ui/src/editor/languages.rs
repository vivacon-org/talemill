//! Subtitles in other languages: choose, look, correct, take along.
use super::Ed;
use crate::api;
use crate::parts::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::domain::length::format;
use studio_api::domain::subtitle::{LANGUAGES, language};
use studio_api::{Job, NewLine, Part, SubLine, Subtitles};

#[component]
pub fn Languages(busy: Signal<bool>) -> impl IntoView {
    let ed = expect_context::<Ed>();
    let all = RwSignal::new(Vec::<Subtitles>::new());
    let shown = RwSignal::new(None::<String>);
    // which of its lines are open: it stays when a line is corrected
    let page = RwSignal::new((false, 0usize));
    // the language that is being translated right now
    let working = RwSignal::new(None::<String>);
    let key = Memo::new(move |_| (ed.plan.with(|p| p.key.clone()), busy.get()));
    let load = move || {
        spawn_local(async move {
            if let Ok(v) = api::get::<Vec<Subtitles>>(&ed.url("/subtitles")).await {
                all.try_set(v);
            }
        })
    };
    Effect::new(move |_| {
        drop(key.get());
        load();
    });
    // the language that the user is asked about, and who would translate
    let sure = RwSignal::new(None::<String>);
    let who = RwSignal::new(None::<(String, bool, String)>);
    let ask = move |code: &str| {
        sure.set(Some(code.into()));
        spawn_local(async move {
            if let Ok(p) = api::get::<Vec<Part>>("/api/plugs").await {
                who.try_set(translator(&p));
            }
        });
    };
    let url = move |code: &str| ed.url(&format!("/subtitles/{code}"));
    let translate = move |code: String| {
        working.set(Some(code.clone()));
        shown.set(Some(code.clone()));
        spawn_local(async move {
            match api::post::<Vec<Subtitles>>(&url(&code), &()).await {
                Ok(v) => drop(all.try_set(v)),
                Err(e) => ed.app.oops(e),
            }
            working.try_set(None);
        });
    };
    let correct = move |code: String, line: NewLine| {
        spawn_local(async move {
            match api::put::<Vec<Subtitles>>(&url(&code), &line).await {
                Ok(v) => drop(all.try_set(v)),
                Err(e) => ed.app.oops(e),
            }
        })
    };
    let remove = move |code: String| {
        spawn_local(async move {
            match api::delete(&url(&code)).await {
                Ok(()) => {
                    shown.try_set(None);
                    load();
                }
                Err(e) => ed.app.oops(e),
            }
        })
    };
    let make = move |code: String| {
        spawn_local(async move {
            match api::post::<Job>(&format!("{}/make", url(&code)), &()).await {
                Ok(j) => {
                    ed.app.jobs.update(|l| if !l.iter().any(|x| x.id == j.id) { l.push(j) });
                    ed.app.say("The video with these words is being made.");
                }
                Err(e) => ed.app.oops(e),
            }
        })
    };
    let has = move |code: &str| all.with(|a| a.iter().any(|s| s.code == code));
    view! {
        <div class="panel tongues">
            <h3>"Subtitles in other languages"</h3>
            <p class="hint">"Upload the file on YouTube under Subtitles, and viewers see your video in their language. TikTok and Reels take no such file: for them, make the video with the words in the picture. The voice and the signs stay as they are."</p>
            <div class="chips">
                {LANGUAGES.iter().filter(|l| ed.script.with_untracked(|s| s.get("language") != l.code)).map(|l| {
                    let state = move || {
                        if working.get().as_deref() == Some(l.code) {
                            return "\u{2026}".to_string();
                        }
                        all.with(|a| a.iter().find(|s| s.code == l.code).map_or(String::new(), |s| if s.open > 0 { format!("{} open", s.open) } else { "\u{2713}".into() }))
                    };
                    view! {
                        <button class="chip" class:on=move || shown.get().as_deref() == Some(l.code) class:have=move || has(l.code) title=l.english disabled=move || working.get().is_some()
                            aria-expanded=move || has(l.code).then(|| (shown.get().as_deref() == Some(l.code)).to_string())
                            on:click=move |_| if has(l.code) { shown.update(|s| *s = if s.as_deref() == Some(l.code) { None } else { Some(l.code.into()) }) } else { ask(l.code) }>
                            {l.name}
                            {move || { let s = state(); (!s.is_empty()).then(|| view! { <small>{s}</small> }) }}
                        </button>
                    }
                }).collect_view()}
            </div>
            {move || working.get().and_then(|c| language(&c)).map(|l| view! { <p class="busy">{format!("Translating into {}. {}", l.english, if who.with(|w| w.as_ref().is_some_and(|w| w.1)) { "This takes a moment." } else { "A model on this computer needs a minute or two." })}</p> })}
            {move || sure.get().and_then(|code| language(&code)).map(|l| view! {
                <Sure title=format!("Translate into {}?", l.english) yes="Translate" close=Callback::new(move |()| sure.set(None)) act=Callback::new(move |()| translate(l.code.into()))
                    text=Signal::derive(move || match who.get() {
                        Some((name, true, cost)) => format!("{name} translates every line over the internet ({cost}). You can correct each line afterwards."),
                        Some((name, false, _)) => format!("{name} translates every line on this computer. That needs a minute or two. You can correct each line afterwards."),
                        None => "Every line is translated. You can correct each one afterwards.".into(),
                    }) />
            })}
            {move || {
                let code = shown.get()?;
                let s = all.with(|a| a.iter().find(|s| s.code == code).cloned())?;
                let l = language(&code)?;
                let c = StoredValue::new(code.clone());
                let wrong = s.lines.iter().filter(|x| !x.to.is_empty() && !x.mistakes.is_empty()).count();
                let text = s.lines.iter().filter(|x| !x.what.is_empty()).map(|x| x.to.clone()).collect::<Vec<_>>().join("\n\n");
                let film = ed.url(&format!("/file/{}-{}-{code}.mp4?save=true&v={}", ed.slug.get_value(), ed.script.with(format).name(), s.made));
                Some(view! {
                    <div class="tongue">
                        <p>{match (s.open, wrong) {
                            (0, 0) => "Every line is translated, and the checks found nothing. The checks know numbers, length and letters, not whether a joke works.".to_string(),
                            (0, n) => format!("{n} lines to look at."),
                            (n, _) => format!("{n} lines are not translated yet."),
                        }}</p>
                        <div class="row tight">
                            {(s.open > 0).then(|| view! { <button class="big" disabled=move || working.get().is_some() on:click=move |_| translate(c.get_value())>"Translate them"</button> })}
                            <a class="second" href=format!("{}/srt", url(&code)) download>"Download subtitles"</a>
                            <button class="quiet" on:click=move |_| { copy_text(&text); ed.app.say("Copied.") }>"Copy title and description"</button>
                            {l.drawable().then(|| view! { <button class="quiet" disabled=move || busy.get() on:click=move |_| make(c.get_value())>{if s.video && !s.old { "Make the video again" } else { "Make a video with these words" }}</button> })}
                            {s.video.then(|| view! { <a class="quiet" href=film.clone() download>{if s.old { "Download the old one" } else { "Download the video" }}</a> })}
                            <button class="quiet danger" on:click=move |_| remove(c.get_value())>"Remove"</button>
                        </div>
                        <Lines lines=s.lines.clone() lang=l.tag page=page set=Callback::new(move |n: NewLine| correct(c.get_value(), n)) />
                    </div>
                })
            }}
        </div>
    }
}

/// Who translates: the name, whether over the internet, and what it costs.
fn translator(parts: &[Part]) -> Option<(String, bool, String)> {
    let of = |id: &str| parts.iter().find(|p| p.id == id);
    let mut p = of("translator")?;
    if p.chosen == "same" {
        p = of("writer")?;
    }
    p.plugs.iter().find(|x| x.id == p.chosen).map(|x| (x.name.clone(), x.online, x.cost.clone()))
}

/// The lines, page by page; or only those that somebody should look at.
#[component]
fn Lines(lines: Vec<SubLine>, lang: &'static str, /** Whether only the doubtful ones are shown, and the page. */ page: RwSignal<(bool, usize)>, set: Callback<NewLine>) -> impl IntoView {
    const MANY: usize = 10;
    let doubt = |x: &SubLine| x.to.is_empty() || !x.mistakes.is_empty();
    let n = lines.iter().filter(|x| doubt(x)).count();
    let total = lines.len();
    let lines = StoredValue::new(lines);
    let few = move || page.with(|p| p.0) && n > 0;
    let pages = Pages::new(MANY, move || if few() { n } else { total });
    // a corrected line comes back with the whole list, and the page stays
    pages.show(page.with_untracked(|p| p.1) * MANY);
    Effect::new(move |_| { let at = pages.open(); page.update_untracked(|p| p.1 = at) });
    let choose = move |only: bool| {
        page.set((only, 0));
        pages.first();
    };
    view! {
        {(n > 0 && n < total).then(|| view! {
            <div class="chips">
                <Chip on=Signal::derive(move || !few()) pick=Callback::new(move |()| choose(false))>"All lines "<small>{total}</small></Chip>
                <Chip on=Signal::derive(few) pick=Callback::new(move |()| choose(true))>"To look at "<small>{n}</small></Chip>
            </div>
        })}
        <ol class="sublines">
            {move || pages.cut(lines.with_value(|l| l.iter().filter(|x| !few() || doubt(x)).cloned().collect())).into_iter().map(|x| view! { <OneLine line=x lang=lang set=set /> }).collect_view()}
        </ol>
        <Turn pages=pages what="lines" />
    }
}

/// English on the left, the other language on the right, ready to be changed.
#[component]
fn OneLine(line: SubLine, lang: &'static str, set: Callback<NewLine>) -> impl IntoView {
    let en = StoredValue::new(line.en.clone());
    let when = match line.what.as_str() {
        "title" => "Title".to_string(),
        "about" => "Text".to_string(),
        _ => clock(line.start),
    };
    let to = line.to.clone();
    let rows = 1 + line.to.chars().count().max(line.en.chars().count()) / 46;
    view! {
        <li class:wrong=!line.mistakes.is_empty()>
            <small>{when}</small>
            <p>{line.en.clone()}</p>
            <div>
                <textarea lang=lang dir="auto" rows=rows aria-label=format!("Translation of: {}", line.en) prop:value=to on:change=move |e| set.run(NewLine { en: en.get_value(), to: event_target_value(&e) })></textarea>
                {line.own.then(|| view! { <small>"yours"</small> })}
                {line.mistakes.iter().map(|m| view! { <small class="error">{format!("This line {m}.")}</small> }).collect_view()}
            </div>
        </li>
    }
}
