//! Talking to the server.
use gloo_net::http::{Method, RequestBuilder, Response};
use serde::{Serialize, de::DeserializeOwned};

/// The error is a sentence for the user.
pub type Res<T> = Result<T, String>;

/// Nobody is there. Everything else that goes wrong was said by the studio itself.
pub const GONE: &str = "The studio does not answer. Is it still running?";

async fn answer(r: Result<Response, gloo_net::Error>) -> Res<Response> {
    let r = r.map_err(|_| GONE.to_string())?;
    if r.ok() { Ok(r) } else { Err(r.text().await.ok().filter(|t| !t.is_empty()).map_or_else(|| "That did not work.".into(), sentence)) }
}

/// Starts with a capital letter.
fn sentence(t: String) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn odd(e: gloo_net::Error) -> String {
    format!("The studio gave a strange answer: {e}")
}

pub async fn get<T: DeserializeOwned>(url: &str) -> Res<T> {
    answer(RequestBuilder::new(url).send().await).await?.json().await.map_err(odd)
}

pub async fn text(url: &str) -> Res<String> {
    answer(RequestBuilder::new(url).send().await).await?.text().await.map_err(odd)
}

pub async fn bytes(url: &str) -> Res<Vec<u8>> {
    answer(RequestBuilder::new(url).send().await).await?.binary().await.map_err(odd)
}

/// The name of the person at this computer, for the page History; empty = nobody typed one in.
pub fn who() -> String {
    leptos::prelude::window().local_storage().ok().flatten().and_then(|s| s.get_item("who").ok().flatten()).unwrap_or_default()
}

pub fn set_who(name: &str) {
    if let Ok(Some(s)) = leptos::prelude::window().local_storage() {
        let _ = s.set_item("who", name.trim());
    }
}

/// Everything that changes something says that it comes from this page, and from whom.
fn begin(method: Method, url: &str) -> RequestBuilder {
    RequestBuilder::new(url).method(method).header("x-studio", "1").header("x-who", &enc(&who()))
}

/// Somebody else saved this video first.
pub fn others(e: &str) -> bool {
    e.eq_ignore_ascii_case(studio_api::domain::library::OTHERS)
}

async fn change(method: Method, url: &str, body: &impl Serialize) -> Res<Response> {
    answer(begin(method, url).json(body).map_err(odd)?.send().await).await
}

pub async fn put<T: DeserializeOwned>(url: &str, body: &impl Serialize) -> Res<T> {
    change(Method::PUT, url, body).await?.json().await.map_err(odd)
}

pub async fn post<T: DeserializeOwned>(url: &str, body: &impl Serialize) -> Res<T> {
    change(Method::POST, url, body).await?.json().await.map_err(odd)
}

pub async fn post_for_bytes(url: &str, body: &impl Serialize) -> Res<Vec<u8>> {
    change(Method::POST, url, body).await?.binary().await.map_err(odd)
}

pub async fn delete(url: &str) -> Res<()> {
    change(Method::DELETE, url, &()).await.map(|_| ())
}

/// Takes something away and reads what the server says about it.
pub async fn take_away<T: DeserializeOwned>(url: &str) -> Res<T> {
    change(Method::DELETE, url, &()).await?.json().await.map_err(odd)
}

pub async fn put_text<T: DeserializeOwned>(url: &str, body: &str) -> Res<T> {
    let r = begin(Method::PUT, url).body(body.to_string()).map_err(odd)?;
    answer(r.send().await).await?.json().await.map_err(odd)
}

/// Sends a file of the user as it is.
pub async fn upload<T: DeserializeOwned>(url: &str, file: &web_sys::File) -> Res<T> {
    let r = begin(Method::POST, url).body(wasm_bindgen::JsValue::from(file)).map_err(odd)?;
    answer(r.send().await).await?.json().await.map_err(odd)
}

/// For the parts of an address.
pub fn enc(s: &str) -> String {
    js_sys::encode_uri_component(s).into()
}
