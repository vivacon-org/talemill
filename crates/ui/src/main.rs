//! The pages of the studio, in Rust, running in the browser. They use the same
//! script and storyboard types as the renderer (studio-api, studio-domain).
mod album;
mod api;
mod app;
mod channel;
mod editor;
mod history;
mod home;
mod kinds;
mod learn;
mod media;
mod parts;
mod plan;
mod plugs;
mod settings;
mod styles;
mod topics;
mod variety;

fn main() {
    console_error_panic_hook::set_once();
    if let Some(s) = leptos::prelude::document().get_element_by_id("splash") {
        s.remove();
    }
    leptos::mount::mount_to_body(app::Shell);
}
