//! Plug-in: writes text with a program or a service that is asked over HTTP. Most speak
//! the common "chat completions" language: LM Studio, llama.cpp, MLX, vLLM on this
//! computer; Gemini, Groq, OpenRouter on the internet (services.rs).
mod limits;
mod services;
#[cfg(test)]
mod tests;

use anyhow::{Result, anyhow, bail};
use base64::{Engine, prelude::BASE64_STANDARD as STANDARD};
use limits::{Refusal, message, refusal};
use serde_json::{Value, json};
pub use services::{AUTO, SERVICES, Service, Speech, service};
use std::io::{BufRead, BufReader};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use studio_domain::ports::{Choice, Writer};

/// All the waiting for one answer together; then the user is asked to decide.
const PATIENCE: Duration = Duration::from_secs(150);
/// The first model of a line that says nothing for so long is not waited for. Every next one
/// is slower and gets as much again; one that the user chose gets the time of a slow one.
const SILENCE: Duration = Duration::from_secs(25);
const CHOSEN: Duration = Duration::from_secs(90);

/// Models (address and name) that have no time now, and until when they are left alone.
static RESTING: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());


/// What a model gets to read, and to look at.
#[derive(Clone, Copy)]
struct Question<'a> {
    system: &'a str,
    prompt: &'a str,
    /// JPEG.
    pictures: &'a [Vec<u8>],
}

/// Why there is no answer.
enum No {
    /// The user stopped it, or nobody could answer this: another model would not help.
    Stop(anyhow::Error),
    /// This model cannot answer now.
    Busy(anyhow::Error),
}

pub struct Server {
    url: String,
    model: String,
    key: Option<String>,
    /// One of the known services; None = the user's own address.
    service: Option<&'static Service>,
    /// The model of the last answer, for the log.
    last: Mutex<String>,
}

impl Server {
    /// A program at an address of the user.
    pub fn new(url: &str, model: &str, key: Option<String>) -> Self {
        Self { url: url.trim_end_matches('/').into(), model: model.into(), key: key.filter(|k| !k.is_empty()), service: None, last: Mutex::default() }
    }

    /// One of the known services. Its key only ever goes to its own address.
    pub fn at(service: &'static Service, model: &str, key: Option<String>) -> Self {
        let model = if model.is_empty() { service.models[0].0 } else { model };
        Self { service: Some(service), ..Self::new(service.url, model, key) }
    }

    fn speech(&self) -> Speech {
        self.service.map_or(Speech::Chat, |s| s.speech)
    }

    fn who(&self) -> String {
        self.service.map_or(format!("the server at {}", self.url), |s| s.name.into())
    }

    /// An address that the user typed in may be of any family.
    fn way(&self) -> ureq::config::IpFamily {
        if self.service.is_some() { studio_net::family() } else { ureq::config::IpFamily::Any }
    }

    fn signed<B>(&self, r: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
        match (&self.key, self.speech()) {
            (Some(k), Speech::Chat) => r.header("Authorization", format!("Bearer {k}")),
            (Some(k), Speech::Messages) => r.header("x-api-key", k).header("anthropic-version", "2023-06-01"),
            (None, _) => r,
        }
    }

    /// The models the server offers; nothing when it does not answer soon.
    pub fn models(&self) -> Vec<Choice> {
        let wait = Duration::from_secs(if self.service.is_some() { 4 } else { 1 });
        let r = self.signed(ureq::get(format!("{}/models", self.url)));
        let v: Option<Value> = r.config().ip_family(self.way()).timeout_global(Some(wait)).build().call().ok().and_then(|mut r| r.body_mut().read_json().ok());
        let list = v.as_ref().and_then(|v| v["data"].as_array()).into_iter().flatten();
        list.filter_map(|m| m["id"].as_str().map(|id| (id, m["name"].as_str().unwrap_or(id)))).map(|(id, name)| Choice { id: id.into(), title: name.into(), ..Default::default() }).collect()
    }

    fn rest(&self, model: &str, t: Duration) {
        RESTING.lock().unwrap_or_else(|e| e.into_inner()).insert(format!("{} {model}", self.url), Instant::now() + t);
    }

    fn rests(&self, model: &str) -> bool {
        RESTING.lock().unwrap_or_else(|e| e.into_inner()).get(&format!("{} {model}", self.url)).is_some_and(|t| *t > Instant::now())
    }

    /// Who is asked, one after the other: the chosen model, then those that may stand in for
    /// it. Those that have no time now come last: better late than never.
    fn line(&self) -> Vec<&str> {
        let others = self.service.map_or(&[][..], |s| s.line).iter().copied();
        let mut all: Vec<&str> = Some(self.model.as_str()).filter(|m| *m != AUTO).into_iter().chain(others.filter(|m| *m != self.model)).collect();
        all.sort_by_key(|m| self.rests(m));
        all
    }

    fn question(&self, model: &str, q: Question) -> (String, Value) {
        let Question { system, prompt, pictures } = q;
        let pictures = pictures.iter().map(|p| STANDARD.encode(p));
        // without pictures a question is only words: not every program knows the other form
        let content = |mut all: Vec<Value>| {
            if all.is_empty() {
                return json!(prompt);
            }
            all.push(json!({ "type": "text", "text": prompt }));
            json!(all)
        };
        if self.speech() == Speech::Messages {
            let content = content(pictures.map(|p| json!({ "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": p } })).collect());
            let ask = json!({
                "model": model,
                "stream": true,
                // thinking counts too
                "max_tokens": 8000,
                "output_config": { "effort": "low" },
                "system": system,
                "messages": [{ "role": "user", "content": content }],
            });
            return (format!("{}/messages", self.url), ask);
        }
        let content = content(pictures.map(|p| json!({ "type": "image_url", "image_url": { "url": format!("data:image/jpeg;base64,{p}") } })).collect());
        let mut ask = json!({
            "model": model,
            "stream": true,
            "max_tokens": 1600,
            "temperature": 0.8,
            "messages": [{ "role": "system", "content": system }, { "role": "user", "content": content }],
        });
        if let Some(s) = self.service {
            // models that think first count their thoughts as well; Groq counts the most
            // it could write against the limit of the minute
            ask["max_tokens"] = json!(if s.id == "groq" { 2800 } else { 6000 });
            if let Some(e) = services::effort(model) {
                ask["reasoning_effort"] = json!(e);
            }
        }
        (format!("{}/chat/completions", self.url), ask)
    }

    /// Nothing that is shown or written down may contain the key.
    fn hide(&self, t: String) -> String {
        match &self.key {
            Some(k) if k.len() > 3 => t.replace(k.as_str(), "(key)"),
            _ => t,
        }
    }

    /// The open answer. Waits when the service asks for it. "ready": how long it may
    /// say nothing; None = nobody else could answer.
    fn ask(&self, model: &str, ready: Option<Duration>, q: Question, seen: &dyn Fn(&str) -> bool) -> Result<ureq::Body, No> {
        let (url, body) = self.question(model, q);
        let long = Duration::from_secs(if self.service.is_some() { 300 } else { 1500 });
        let last = ready.is_none();
        let (mut waited, mut tries) = (Duration::ZERO, 0);
        let hour = Duration::from_secs(3600);
        loop {
            let sent = self.signed(ureq::post(&url)).config().ip_family(self.way()).http_status_as_error(false).timeout_connect(Some(Duration::from_secs(15))).timeout_recv_response(ready).timeout_global(Some(long)).build().send_json(&body);
            let mut r = match sent {
                Ok(r) => r,
                Err(ureq::Error::Timeout(_)) if !last => {
                    self.rest(model, Duration::from_secs(600));
                    return Err(No::Busy(anyhow!("{model} did not answer")));
                }
                Err(e) if self.service.is_some() => return Err(No::Stop(anyhow!("{} cannot be reached: {}. Is this computer online?", self.who(), self.hide(e.to_string())))),
                Err(e) => return Err(No::Stop(anyhow!("no program answers at {}: {}", self.url, self.hide(e.to_string())))),
            };
            if r.status().is_success() {
                return Ok(r.into_body());
            }
            let status = r.status().as_u16();
            let after = r.headers().get("retry-after").and_then(|h| h.to_str().ok()).map(str::to_string);
            let said = r.body_mut().read_to_string().unwrap_or_default();
            let who = self.who();
            return Err(match refusal(status, after.as_deref(), &said, tries) {
                // a short pause costs less than another model
                Refusal::Wait(t) if (last || t < Duration::from_secs(6) && tries < 2) && waited + t <= PATIENCE => {
                    pause(t, &who, seen).map_err(No::Stop)?;
                    waited += t;
                    tries += 1;
                    continue;
                }
                Refusal::Wait(t) => {
                    self.rest(model, t.max(Duration::from_secs(60)));
                    No::Busy(anyhow!("{who} is too busy now: it kept us waiting for {} seconds. Try again later, or choose another writer under Settings, Plug-ins.", waited.as_secs()))
                }
                Refusal::Day => {
                    self.rest(model, hour);
                    No::Busy(anyhow!("The limit of {who} for today is used up. {} Or choose another writer under Settings, Plug-ins.", self.service.map_or("", |s| s.new_day)))
                }
                Refusal::Key if self.key.is_none() => No::Stop(anyhow!("{who} wants a key. Put it in under Settings, Plug-ins.")),
                Refusal::Key => No::Stop(anyhow!("{who} does not accept the key: {}", self.hide(message(&said)))),
                Refusal::TooLong => No::Busy(anyhow!("This is too long for the free plan of {who}. Choose another model or writer under Settings, Plug-ins.")),
                // a model that is gone, or that this key may not use
                Refusal::Other if status == 404 => {
                    self.rest(model, hour);
                    No::Busy(anyhow!("{who} says {status}: {}", self.hide(message(&said))))
                }
                Refusal::Other => No::Stop(anyhow!("{who} says {status}: {}", self.hide(message(&said)))),
            });
        }
    }

    /// The whole answer of one model.
    fn answer(&self, model: &str, ready: Option<Duration>, q: Question, seen: &dyn Fn(&str) -> bool) -> Result<String, No> {
        let mut body = self.ask(model, ready, q, seen)?;
        let mut text = String::new();
        for line in BufReader::new(body.as_reader()).lines() {
            let more = line.map_err(anyhow::Error::from).and_then(|l| read(&l)).map_err(|e| No::Busy(anyhow!("{} broke off: {}", self.who(), self.hide(e.to_string()))))?;
            if let Some(t) = more {
                text += &t;
                if !seen(without_thoughts(&text)) {
                    return Err(No::Stop(anyhow!("stopped")));
                }
            }
        }
        let text = without_thoughts(&text).to_string();
        if text.trim().is_empty() {
            return Err(No::Busy(anyhow!("{} wrote nothing. Try again, or choose another model under Settings, Plug-ins.", self.who())));
        }
        Ok(text)
    }
}

/// Waits, but not when the user stops the work.
fn pause(t: Duration, who: &str, seen: &dyn Fn(&str) -> bool) -> Result<()> {
    log::info!("{who} asks us to wait {} s", t.as_secs() + 1);
    let start = Instant::now();
    while let Some(left) = t.checked_sub(start.elapsed()).filter(|l| !l.is_zero()) {
        if !seen(&format!("({who} asks us to wait {} seconds)", left.as_secs() + 1)) {
            bail!("stopped");
        }
        std::thread::sleep(left.min(Duration::from_millis(500)));
    }
    Ok(())
}

/// The next letters in one line of the answer; None = nothing new in it.
fn read(line: &str) -> Result<Option<String>> {
    let Some(data) = line.strip_prefix("data:").map(str::trim).filter(|d| *d != "[DONE]") else { return Ok(None) };
    let v: Value = serde_json::from_str(data)?;
    if !v["error"].is_null() {
        bail!("{}", v["error"]["message"].as_str().unwrap_or("the server reports an error"));
    }
    if v["delta"]["type"] == "text_delta" {
        return Ok(v["delta"]["text"].as_str().map(str::to_string));
    }
    Ok(v["choices"][0]["delta"]["content"].as_str().map(str::to_string))
}

/// Some models write down their thoughts before the answer.
fn without_thoughts(t: &str) -> &str {
    match t.trim_start().strip_prefix("<think>") {
        Some(rest) => rest.split_once("</think>").map_or("", |x| x.1).trim_start(),
        None => t,
    }
}

impl Writer for Server {
    fn name(&self) -> &str {
        // which model of the line answers changes from day to day
        self.service.filter(|_| self.model == AUTO).map_or(&self.model, |s| s.name)
    }

    fn write(&self, system: &str, prompt: &str) -> Result<String> {
        self.write_live(system, prompt, &|_| true)
    }

    fn write_live(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.first_of(self.line(), Question { system, prompt, pictures: &[] }, seen)
    }

    fn write_well(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.first_of(self.best_first(), Question { system, prompt, pictures: &[] }, seen)
    }

    fn look(&self, system: &str, prompt: &str, pictures: &[Vec<u8>], seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.first_of(self.best_first(), Question { system, prompt, pictures }, seen)
    }
}

impl Server {
    fn best_first(&self) -> Vec<&str> {
        let mut line = self.line();
        let best = self.service.map_or("", |s| s.best);
        // a model that the user chose does everything
        if self.model == AUTO && !self.rests(best) {
            line.sort_by_key(|m| *m != best);
        }
        line
    }

    /// The answer of the first model that has time.
    fn first_of(&self, line: Vec<&str>, q: Question, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        if let (Some(s), None) = (self.service, &self.key) {
            bail!("{} needs your key. Put it in under Settings, Plug-ins, or into the variable {}.", s.name, s.variable);
        }
        let mut why = None;
        for (i, model) in line.iter().enumerate() {
            let ready = if *model == self.model { CHOSEN } else { SILENCE * (i as u32 + 1) };
            match self.answer(model, Some(ready).filter(|_| i + 1 < line.len()), q, seen) {
                Ok(t) => {
                    // which one of the line answers can change in the middle of a story
                    let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
                    if *last != **model {
                        log::info!("{model} answers now{}", if *model == self.model || self.model == AUTO { String::new() } else { format!(" instead of {}", self.model) });
                        *last = model.to_string();
                    }
                    return Ok(t);
                }
                Err(No::Stop(e)) => return Err(e),
                // what the first one said is what the user wants to know
                Err(No::Busy(e)) => {
                    log::warn!("{model} has no answer now: {e:#}");
                    why = why.or(Some(e));
                }
            }
        }
        Err(why.unwrap_or_else(|| anyhow!("{} has no model.", self.who())))
    }
}
