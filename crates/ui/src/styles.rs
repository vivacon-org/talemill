//! Choosing a style, and making an own one.
use crate::api;
use crate::app::{app, look_of};
use crate::parts::*;
use crate::settings::put_away;
use leptos::prelude::*;
use leptos::task::spawn_local;
use studio_api::What;
use studio_api::domain::catalog::Named;
use studio_api::domain::shots::is_painted;
use studio_api::domain::style::Style;
use wasm_bindgen::JsValue;

/// Kinds of look that have nothing to do with one another, as the user sees them.
const FAMILIES: &[Named] = &[("painted", "Painted"), ("anime", "Anime"), ("3d", "3D"), ("documentary", "Documentary"), ("", "Drawings on paper")];

/// So many are on one page.
const MANY: usize = 8;

/// The picture of a style. Its address changes with the style: a browser keeps pictures, and an own
/// style that was changed must not look as before.
pub fn style_picture(id: &str) -> String {
    format!("/api/styles/{id}/picture?v={}", look_of(id))
}

/// All styles as pictures, in groups. "shot" gives the start of a picture address, to show
/// the user's own video in every style.
#[component]
pub fn StyleCards(#[prop(into)] value: Signal<String>, pick: Callback<String>, #[prop(optional, into)] shot: Option<Signal<String>>) -> impl IntoView {
    let app = app();
    let editing = RwSignal::new(None::<Style>);
    // what is chosen comes first, but nothing jumps when another one is clicked
    let first = RwSignal::new(value.get_untracked());
    Effect::new(move |_| {
        let v = value.get();
        if first.with_untracked(String::is_empty) && !v.is_empty() {
            first.set(v);
        }
    });
    let sorted = move || {
        // what is chosen stays, also when it is in the archive
        let mut v: Vec<Style> = app.boot.with(|b| b.styles.iter().filter(|s| !b.archive.has(What::Styles, &s.id) || first.with(|f| s.id == *f)).cloned().collect());
        v.sort_by_key(|s| (first.with(|f| s.id != *f), FAMILIES.iter().position(|f| f.0 == s.family).unwrap_or(FAMILIES.len())));
        v
    };
    let family = |s: &Style| FAMILIES.iter().find(|f| f.0 == s.family).map_or("Drawings on paper", |f| f.1);
    // one group at a time, and never more than a page of them
    let group = RwSignal::new(String::new());
    let groups = Memo::new(move |_| {
        let all = sorted();
        FAMILIES.iter().map(|f| (f.1, all.iter().filter(|s| family(s) == f.1).count())).filter(|f| f.1 > 0).collect::<Vec<_>>()
    });
    let shown = move || sorted().into_iter().filter(|s| group.with(|g| g.is_empty() || family(s) == g)).collect::<Vec<_>>();
    let pages = Pages::new(MANY, move || shown().len());
    let choose = move |g: &str| {
        group.set(g.into());
        pages.first();
    };
    view! {
        {move || groups.with(|g| g.len() > 1).then(|| view! {
            <div class="chips groups">
                <Chip on=Signal::derive(move || group.with(String::is_empty)) pick=Callback::new(move |()| choose(""))>"All "<small>{groups.with(|g| g.iter().map(|g| g.1).sum::<usize>())}</small></Chip>
                {groups.get().into_iter().map(|(name, n)| view! { <Chip on=Signal::derive(move || group.with(|g| g == name)) pick=Callback::new(move |()| choose(name))>{name}" "<small>{n}</small></Chip> }).collect_view()}
            </div>
        })}
        <div class="styles">
            {move || pages.cut(shown()).iter().map(|s| {
                let (group, real) = (family(s), !s.family.is_empty());
                let (a, b, c) = (s.id.clone(), s.id.clone(), s.clone());
                let id = StoredValue::new(s.id.clone());
                // a painted picture of the user's own video does not exist before somebody paints it
                let by_hand = is_painted(s);
                let src = move || match shot.map(|s| s.get()).filter(|s| !s.is_empty() && !by_hand) {
                    Some(u) => format!("{u}&style={}", id.get_value()),
                    None => style_picture(&id.get_value()),
                };
                let own = s.id.starts_with("my-");
                view! {
                    <div class="style" class:on=move || value.get() == a>
                        <button class="pick" title=s.about.clone() aria-pressed=move || (value.get() == id.get_value()).to_string() on:click=move |_| pick.run(b.clone())>
                            <img loading="lazy" src=src alt="" />
                            {real.then(|| view! { <em>{group}</em> })}
                            <b>{s.name.clone()}</b>
                            <span>{s.good_for.clone()}</span>
                        </button>
                        <button class="tune" title=if own { "Change this style" } else { "Make my own version of this style" } on:click=move |_| editing.set(Some(c.clone()))>{if own { "Change" } else { "Make my own" }}</button>
                    </div>
                }
            }).collect_view()}
        </div>
        <Turn pages=pages what="styles" />
        {move || editing.get().map(|s| view! { <StyleEditor start=s close=Callback::new(move |()| editing.set(None)) saved=Callback::new(move |id| { editing.set(None); pick.run(id) }) /> })}
    }
}

const FONTS: &[Named] = &[
    ("title", "Round and fat"), ("comic", "Comic"), ("modern", "Modern"), ("marker", "Marker"), ("hand", "Handwriting"), ("gochi", "Neat handwriting"), ("chalk", "Chalk"), ("type", "Typewriter"),
    ("tech", "Technical"), ("cinema", "Old cinema"), ("news", "Newspaper"), ("west", "Wild West"), ("arcade", "Video game"),
];
const BODIES: &[Named] = &[("cutout", "Full bodies"), ("stick", "Stick figures"), ("chibi", "Big heads"), ("anime", "Anime people")];
/// The same field for the styles of the 3D engine.
const SOLID: &[Named] = &[("chibi", "Round toys"), ("anime", "Slim anime people")];
const CELLS: &[Named] = &[("none", "Nothing"), ("", "Squares"), ("lamp", "Lamps"), ("brick", "Toy bricks"), ("knit", "Wool"), ("mosaic", "Stones"), ("glass", "Church glass")];
const MEDIUMS: &[Named] = &[("flat", "Flat"), ("clay", "Clay"), ("neon", "Neon light"), ("water", "Watercolour"), ("hatch", "Engraving")];
const MOTIONS: &[Named] = &[("pop", "Pops up"), ("draw", "Drawn by hand"), ("puppet", "Puppets on sticks"), ("squash", "Soft and springy"), ("flicker", "Flickers on"), ("calm", "Calm")];
const CAPTIONS: &[Named] = &[("outline", "With an edge"), ("box", "In a box"), ("plain", "Plain")];

#[component]
fn StyleEditor(start: Style, close: Callback<()>, saved: Callback<String>) -> impl IntoView {
    let app = app();
    let own = start.id.starts_with("my-");
    let id = StoredValue::new(start.id.clone());
    // most sliders are about paper and pens; in 3D there are none
    let solid = start.engine == "3d";
    let s = RwSignal::new(Style { name: if own { start.name.clone() } else { format!("My {}", start.name.to_lowercase()) }, ..start });
    let before = StoredValue::new(s.get_untracked());
    let sure = RwSignal::new(false);
    let forget = close;
    let close = Callback::new(move |()| {
        // the name is reported when its field is left
        done_typing();
        if s.with_untracked(|s| before.with_value(|b| b == s)) { forget.run(()) } else { sure.set(true) }
    });
    let picture = RwSignal::new(String::new());
    let wanted = StoredValue::new(0u32);
    Effect::new(move |_| {
        let style = s.get();
        wanted.update_value(|w| *w += 1);
        let turn = wanted.get_value();
        spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(120).await;
            if turn != wanted.get_value() {
                return;
            }
            if let Ok(b) = api::post_for_bytes("/api/styles/sample", &style).await {
                if let Some(u) = blob_url(&b, "image/jpeg").filter(|_| turn == wanted.get_value()) {
                    let old = picture.get_untracked();
                    picture.set(u);
                    let _ = web_sys::Url::revoke_object_url(&old);
                }
            }
        });
    });
    let num = move |f: fn(&Style) -> f32| Signal::derive(move || s.with(f));
    let set = move |f: fn(&mut Style) -> &mut f32| Callback::new(move |v: f32| s.update(|s| *f(s) = v));
    let word = move |f: fn(&Style) -> &String| Signal::derive(move || s.with(|s| f(s).clone()));
    let write = move |f: fn(&mut Style) -> &mut String| Callback::new(move |v: String| s.update(|s| *f(s) = v));
    let color = move |label: &'static str, f: fn(&Style) -> &String, g: fn(&mut Style) -> &mut String| {
        view! {
            <label class="color"><input type="color" prop:value=move || s.with(|s| format!("#{}", f(s))) on:change=move |e| s.update(|s| *g(s) = event_target_value(&e).trim_start_matches('#').to_string()) /><span>{label}</span></label>
        }
    };
    let save = move |_| {
        let mut v = s.get_untracked();
        if !own {
            v.id = String::new();
        }
        spawn_local(async move {
            match api::put::<Style>("/api/styles", &v).await {
                Ok(n) => {
                    app.boot.update(|b| {
                        b.styles.retain(|x| x.id != n.id);
                        b.styles.push(n.clone());
                    });
                    app.say(format!("\u{201c}{}\u{201d} is saved.", n.name));
                    saved.run(n.id);
                }
                Err(e) => app.oops(e),
            }
        });
    };
    let archive = move |_| {
        put_away(app, What::Styles, id.get_value(), s.with_untracked(|s| s.name.clone()), true);
        forget.run(());
    };
    view! {
        <Dialog title=if own { "Change your style" } else { "Make your own style" } close=close wide=true>
            <div class="tuner">
                <div class="see">
                    {move || { let p = picture.get(); if p.is_empty() { view! { <p class="hint drawing">"Drawing\u{2026}"</p> }.into_any() } else { view! { <img src=p alt="" /> }.into_any() } }}
                    <Line label="Name" value=word(|s| &s.name) set=write(|s| &mut s.name) />
                    <div class="go">
                        <button class="big" on:click=save>"Save this style"</button>
                        {own.then(|| view! { <button class="quiet" on:click=archive>"Move to the archive"</button> })}
                    </div>
                </div>
                <div class="knobs">
                    {if solid { view! {
                        <h3>"People"</h3>
                        <Chips options=SOLID value=Signal::derive(move || s.with(|s| if s.figure == "anime" { "anime" } else { "chibi" }.to_string())) pick=write(|s| &mut s.figure) />
                        {move || if s.with(|s| s.figure == "anime") { view! {
                            <Slide label="How near the camera comes" min=0.0 max=1.0 step=0.05 value=num(|s| s.close) set=set(|s| &mut s.close) />
                            <Slide label="Light from behind" min=0.0 max=2.0 step=0.05 value=num(|s| s.glow) set=set(|s| &mut s.glow) />
                            <Slide label="Line thickness" min=0.0 max=1.0 step=0.05 value=num(|s| s.outline) set=set(|s| &mut s.outline) />
                            <h3>"Colours"</h3>
                            <Slide label="Strength" min=0.0 max=2.0 step=0.05 value=num(|s| s.saturation) set=set(|s| &mut s.saturation) />
                            <Slide label="Brightness" min=0.6 max=1.4 step=0.02 value=num(|s| s.light) set=set(|s| &mut s.light) />
                            <Slide label="Dark corners" min=0.0 max=3.0 step=0.1 value=num(|s| s.vignette) set=set(|s| &mut s.vignette) />
                            <div class="colors">{color("Lines", |s| &s.ink, |s| &mut s.ink)}</div>
                        }.into_any() } else { view! { <p class="hint">"The round toys have their own light and colours. Only the letters can be changed."</p> }.into_any() }}
                    }.into_any() } else { view! {
                            <h3>"Drawing"</h3>
                            <Chips options=BODIES value=word(|s| &s.figure) pick=write(|s| &mut s.figure) />
                            <div class="label">"Made of"</div>
                            <Chips options=MEDIUMS value=Signal::derive(move || s.with(|s| if s.medium.is_empty() { "flat".into() } else { s.medium.clone() })) pick=write(|s| &mut s.medium) />
                            <Slide label="How strong" min=0.0 max=1.0 step=0.05 value=num(|s| s.strength) set=set(|s| &mut s.strength) />
                            <div class="label">"How things come in"</div>
                            <Chips options=MOTIONS value=Signal::derive(move || s.with(|s| if s.motion.is_empty() { "pop".into() } else { s.motion.clone() })) pick=write(|s| &mut s.motion) />
                            <Slide label="Dark shapes only" min=0.0 max=1.0 step=0.05 value=num(|s| s.silhouette) set=set(|s| &mut s.silhouette) />
                            <Slide label="Line thickness" min=0.0 max=2.5 step=0.05 value=num(|s| s.outline) set=set(|s| &mut s.outline) />
                            <Slide label="Shaky hand" min=0.0 max=5.0 step=0.1 value=num(|s| s.wobble) set=set(|s| &mut s.wobble) />
                            <Slide label="How much is painted" min=0.0 max=1.0 step=0.02 value=num(|s| s.fill) set=set(|s| &mut s.fill) />
                            <Slide label="White paper edge" min=0.0 max=16.0 step=0.5 value=num(|s| s.edge) set=set(|s| &mut s.edge) />
                            <Slide label="Shadow" min=0.0 max=2.0 step=0.05 value=num(|s| s.shadow) set=set(|s| &mut s.shadow) />
                            <Slide label="Smooth movement" min=4.0 max=30.0 step=1.0 value=num(|s| s.poses) set=set(|s| &mut s.poses) />
                            <h3>"Colours"</h3>
                            <Slide label="Strength" min=0.0 max=2.0 step=0.05 value=num(|s| s.saturation) set=set(|s| &mut s.saturation) />
                            <Slide label="Brightness" min=0.6 max=1.4 step=0.02 value=num(|s| s.light) set=set(|s| &mut s.light) />
                            <Slide label="One colour over everything" min=0.0 max=1.0 step=0.02 value=num(|s| s.tint_strength) set=set(|s| &mut s.tint_strength) />
                            <div class="colors">
                                {color("Lines", |s| &s.ink, |s| &mut s.ink)}
                                {color("Paper", |s| &s.paper, |s| &mut s.paper)}
                                {color("Colour over everything", |s| &s.tint, |s| &mut s.tint)}
                            </div>
                            <h3>"Whole picture"</h3>
                            <Slide label="Dark corners" min=0.0 max=3.0 step=0.1 value=num(|s| s.vignette) set=set(|s| &mut s.vignette) />
                            <Slide label="Paper grain" min=0.0 max=4.0 step=0.1 value=num(|s| s.grain) set=set(|s| &mut s.grain) />
                            <Slide label="Print dots" min=0.0 max=1.0 step=0.05 value=num(|s| s.dots) set=set(|s| &mut s.dots) />
                            <Slide label="Squared paper" min=0.0 max=1.0 step=0.05 value=num(|s| s.grid) set=set(|s| &mut s.grid) />
                            <Slide label="Old film" min=0.0 max=1.0 step=0.05 value=num(|s| s.film) set=set(|s| &mut s.film) />
                            <Slide label="Video tape" min=0.0 max=1.0 step=0.05 value=num(|s| s.tape) set=set(|s| &mut s.tape) />
                            <Slide label="Crooked print" min=0.0 max=12.0 step=0.5 value=num(|s| s.misprint) set=set(|s| &mut s.misprint) />
                            <div class="label">"Built from"</div>
                            <Chips options=CELLS value=Signal::derive(move || s.with(|s| if s.pixel < 2 { "none".into() } else { s.cell.clone() })) pick=Callback::new(move |v: String| s.update(|s| match v.as_str() {
                                "none" => s.pixel = 0,
                                _ => { s.pixel = if v == "glass" { 120 } else if s.pixel < 2 || s.pixel > 40 { 10 } else { s.pixel }; s.cell = v }
                            })) />
                            <Slide label="Size of one" min=0.0 max=140.0 step=1.0 value=num(|s| s.pixel as f32) set=Callback::new(move |v: f32| s.update(|s| s.pixel = v as _)) />
                    }.into_any() }}
                    <h3>"Letters"</h3>
                    <div class="label">"Words in the picture"</div>
                    <Chips options=FONTS value=word(|s| &s.title_font) pick=write(|s| &mut s.title_font) />
                    <div class="label">"Captions"</div>
                    <Chips options=FONTS value=word(|s| &s.caption_font) pick=write(|s| &mut s.caption_font) />
                    <Chips options=CAPTIONS value=word(|s| &s.caption_look) pick=write(|s| &mut s.caption_look) />
                    <Slide label="Caption size" min=0.6 max=1.6 step=0.02 value=num(|s| s.caption_size) set=set(|s| &mut s.caption_size) />
                    <div class="colors">
                        {color("Captions", |s| &s.caption, |s| &mut s.caption)}
                        {color("The word being spoken", |s| &s.caption_now, |s| &mut s.caption_now)}
                        {color("Edge or box", |s| &s.caption_edge, |s| &mut s.caption_edge)}
                    </div>
                </div>
            </div>
        </Dialog>
        // after the window, so that it lies on it
        {move || sure.get().then(|| view! {
            <Sure title="Leave without saving?" text="Your changes of this style are not saved yet." yes="Forget the changes" bad=true close=Callback::new(move |()| sure.set(false)) act=forget />
        })}
    }
}

/// An address for bytes in memory.
pub fn blob_url(b: &[u8], kind: &str) -> Option<String> {
    web_sys::Url::create_object_url_with_blob(&blob(b, kind)?).ok()
}

pub fn blob(b: &[u8], kind: &str) -> Option<web_sys::Blob> {
    let parts = js_sys::Array::of1(&JsValue::from(js_sys::Uint8Array::from(b)));
    let o = web_sys::BlobPropertyBag::new();
    o.set_type(kind);
    web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &o).ok()
}
