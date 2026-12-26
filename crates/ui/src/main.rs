//! The pages of the studio, in Rust, running in the browser. They use the same
//! script and storyboard types as the renderer (studio-api, studio-domain).
mod api;
mod app;
mod channel;
mod editor;
mod home;
mod kinds;
mod parts;
mod plan;
mod plugs;
mod styles;
mod variety;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::Shell);
}
