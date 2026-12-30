//! "My pictures": the quickest way to a video. Pictures in an order; everything else can stay empty.
use crate::api;
use crate::app::{Page as Place, Step, app};
use crate::parts::{Chip, Switch};
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::domain::album::{by_name, speaks, tongue};
use studio_api::{Job, Kept, MOST, Order, Page, TONGUES};

fn memory() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

#[component]
pub fn MyPictures(channel: String) -> impl IntoView {
    let app = app();
    let id = StoredValue::new(channel);
    let pages = RwSignal::new(Vec::<Page>::new());
    let idea = RwSignal::new(String::new());
    let (voice, music) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    // most people make their videos in one language, and the pictures in one name
    let last = |k: &str| memory().and_then(|s| s.get_item(k).ok().flatten()).unwrap_or_default();
    let language = RwSignal::new(tongue(&last("tongue")).code.to_string());
    let captions = RwSignal::new(true);
    let credit = RwSignal::new(last("credit"));
    let there = Memo::new(move |_| app.boot.with(|b| b.voices.iter().any(|v| speaks(v, &language.get()))));
    let (coming, over, sending) = (RwSignal::new(0usize), RwSignal::new(false), RwSignal::new(false));
    let add = move |files: Option<web_sys::FileList>| {
        let Some(l) = files else { return };
        let mut all: Vec<web_sys::File> = (0..l.length()).filter_map(|i| l.get(i)).collect();
        all.sort_by_key(|f| by_name(&f.name()));
        let room = MOST.saturating_sub(pages.with_untracked(Vec::len) + coming.get_untracked());
        if all.len() > room {
            app.oops(format!("At most {MOST} pictures fit into one video."));
            all.truncate(room);
        }
        coming.update(|c| *c += all.len());
        spawn_local(async move {
            // one after the other, so that they stay in their order
            for f in all {
                match api::upload::<Kept>(&format!("/api/photos/own?name={}", api::enc(&f.name())), &f).await {
                    Ok(k) => { pages.try_update(|p| p.push(Page { file: k.file, ..Default::default() })); }
                    Err(e) => app.oops(format!("{}: {e}", f.name())),
                }
                coming.try_update(|c| *c = c.saturating_sub(1));
            }
        });
    };
    let shift = move |file: &str, by: isize| pages.update(|p| {
        if let Some(i) = p.iter().position(|x| x.file == file) {
            let to = i.saturating_add_signed(by);
            if to < p.len() {
                p.swap(i, to);
            }
        }
    });
    let send = move |look_first: bool| {
        if pages.with_untracked(Vec::is_empty) {
            app.oops("Add at least one picture first.");
            return;
        }
        if let Some(s) = memory() {
            let _ = s.set_item("tongue", &language.get_untracked());
            let _ = s.set_item("credit", credit.get_untracked().trim());
        }
        let o = Order {
            channel: id.get_value(),
            pictures: pages.get_untracked(),
            idea: idea.get_untracked(),
            language: language.get_untracked(),
            captions: if captions.get_untracked() { String::new() } else { "off".into() },
            credit: credit.get_untracked(),
            voice: voice.get_untracked(),
            music: music.get_untracked(),
            look_first,
            ..Default::default()
        };
        sending.set(true);
        spawn_local(async move {
            match api::post::<Job>("/api/orders", &o).await {
                Ok(j) => {
                    pages.try_set(vec![]);
                    idea.try_set(String::new());
                    app.jobs.update(|l| if !l.iter().any(|x| x.id == j.id) { l.push(j.clone()) });
                    if look_first {
                        app.go(Place::Video(j.channel, j.slug, Step::Story));
                    } else {
                        app.say("Great. I am on it; you can watch it below, under Videos.");
                    }
                }
                Err(e) => app.oops(e),
            }
            sending.try_set(false);
        });
    };
    let busy = move || sending.get() || coming.get() > 0;
    view! {
        <label class="drop" class:over=move || over.get() class:small=move || !pages.with(Vec::is_empty)
            on:dragover=move |e: web_sys::DragEvent| { e.prevent_default(); over.set(true) }
            on:dragleave=move |_| over.set(false)
            on:drop=move |e: web_sys::DragEvent| { e.prevent_default(); over.set(false); add(e.data_transfer().and_then(|d| d.files())) }>
            <input type="file" class="unseen" multiple accept="image/jpeg,image/png" on:change=move |e| {
                let i = event_target::<web_sys::HtmlInputElement>(&e);
                add(i.files());
                // the same file may be chosen again
                i.set_value("");
            } />
            <b>{move || match coming.get() { 0 if pages.with(Vec::is_empty) => "Choose your pictures, or drop them here".into(), 0 => "Add more pictures".to_string(), n => format!("Saving {n}\u{2026}") }}</b>
            <small>{format!("A comic, drawings or photos: JPEG or PNG, up to {MOST}")}</small>
        </label>
        <ol class="album">
            <For each=move || pages.get() key=|p| p.file.clone() children=move |p| {
                let file = StoredValue::new(p.file.clone());
                let at = Memo::new(move |_| pages.with(|l| file.with_value(|f| l.iter().position(|x| x.file == *f))).unwrap_or(0));
                view! {
                    <li>
                        <div class="page"><img src=format!("/api/photos/{}?a=whole&w=360", api::enc(&p.file)) alt=move || format!("Picture {}", at.get() + 1) /><b>{move || at.get() + 1}</b></div>
                        <div class="row tight">
                            <button class="round" title="Earlier" disabled=move || at.get() == 0 on:click=move |_| file.with_value(|f| shift(f, -1))>"\u{2190}"</button>
                            <button class="round" title="Later" disabled=move || pages.with(|l| at.get() + 1 >= l.len()) on:click=move |_| file.with_value(|f| shift(f, 1))>"\u{2192}"</button>
                            <button class="round" title="Take it out" on:click=move |_| pages.update(|l| file.with_value(|f| l.retain(|x| x.file != *f)))>"\u{2715}"</button>
                        </div>
                        <textarea rows="2" aria-label=move || format!("What the voice says to picture {}", at.get() + 1) placeholder="Its words (or leave it to the writer)"
                            on:input=move |e| { let t = event_target_value(&e); pages.update_untracked(|l| file.with_value(|f| if let Some(x) = l.iter_mut().find(|x| x.file == *f) { x.text = t.clone() })) }>{p.text.clone()}</textarea>
                    </li>
                }
            } />
        </ol>
        <input type="text" class="spirit" aria-label="What are they about?" placeholder="What are they about? You can leave this empty: the writer looks at the pictures." prop:value=move || idea.get() on:input=move |e| idea.set(event_target_value(&e)) />
        <div class="more album-more">
            <div class="field"><span>"Language of the video"</span>
                <div class="chips">
                    {TONGUES.iter().map(|t| view! { <Chip on=Signal::derive(move || language.get() == t.code) pick=Callback::new(move |()| { language.set(t.code.into()); voice.set(String::new()) })>{t.name}</Chip> }).collect_view()}
                </div>
            </div>
            <label class="field"><span>"Who made the pictures?"</span>
                <input type="text" placeholder="Like @name; it goes into the description" prop:value=move || credit.get() on:input=move |e| credit.set(event_target_value(&e)) />
            </label>
            <label class="field"><span>"Voice"</span>
                <select on:change=move |e| voice.set(event_target_value(&e))>
                    <option value="" selected=move || voice.with(String::is_empty)>"Choose for me"</option>
                    {move || app.boot.with(|b| b.voices.iter().filter(|v| speaks(v, &language.get())).map(|v| view! { <option value=v.id.clone()>{format!("{} \u{2013} {}", v.title, v.about)}</option> }).collect_view())}
                </select>
            </label>
            <label class="field"><span>"Music"</span>
                <select on:change=move |e| music.set(event_target_value(&e))>
                    <option value="">"Choose for me"</option>
                    {app.boot.with_untracked(|b| b.tunes.iter().map(|v| view! { <option value=v.id.clone()>{format!("{} \u{2013} {}", v.title, v.tags.join(", "))}</option> }).collect_view())}
                </select>
            </label>
        </div>
        <Switch label="Captions: the words stand in the picture while the voice says them" on=captions set=Callback::new(move |v| captions.set(v)) />
        {move || (!there.get()).then(|| view! { <p class="hint">{format!("The voice for {} is not on this computer yet: 0.6 GB, free. ", tongue(&language.get()).name)}<a href=Place::Plugs.write()>"Get it under Plug-ins"</a>"."</p> })}
        <div class="go">
            <button class="big" disabled=busy on:click=move |_| send(false)>"Make the video"</button>
            <button class="second" disabled=busy on:click=move |_| send(true)>"Write it, then let me look"</button>
        </div>
        <p class="hint after">"Use only pictures that you made or may use. The writer looks at them; one that works online, like Gemini, gets them sent. With words under every picture nobody has to look."</p>
    }
}
