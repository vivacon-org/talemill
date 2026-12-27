//! A small server on this computer plays the services, with their real answers.
use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};

/// Gives these answers one after the other; hands out what it was asked.
fn plays(answers: Vec<String>) -> (String, Receiver<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for a in answers {
            let (mut s, _) = l.accept().unwrap();
            let (mut got, mut buf) = (vec![], [0u8; 4096]);
            loop {
                let n = s.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                let t = String::from_utf8_lossy(&got).to_lowercase();
                let Some(head) = t.find("\r\n\r\n") else { continue };
                let long: usize = t.lines().find_map(|l| l.strip_prefix("content-length:")).map_or(0, |n| n.trim().parse().unwrap());
                if n == 0 || got.len() >= head + 4 + long {
                    break;
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&got).into_owned());
            let _ = s.write_all(a.as_bytes());
        }
    });
    (url, rx)
}

fn http(status: &str, extra: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\ncontent-type: text/event-stream\r\nconnection: close\r\n{extra}content-length: {}\r\n\r\n{body}", body.len())
}

fn chat(parts: &[&str]) -> String {
    let lines: Vec<String> = parts.iter().map(|p| format!("data: {}\n\n", json!({ "choices": [{ "delta": { "content": p } }] }))).collect();
    http("200 OK", "", &format!(": processing\n\n{}data: [DONE]\n\n", lines.join("")))
}

fn like(id: &str, url: &str, model: &str) -> Server {
    Server { url: url.into(), ..Server::at(service(id).unwrap(), model, Some("secret-key-123".into())) }
}

#[test]
fn reads_the_lines_of_an_answer() {
    assert_eq!(read(r#"data: {"choices":[{"delta":{"content":"Birds"}}]}"#).unwrap().as_deref(), Some("Birds"));
    assert_eq!(read(r#"data: {"choices":[{"delta":{"role":"assistant"}}]}"#).unwrap(), None);
    assert_eq!(read(r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello"}}"#).unwrap().as_deref(), Some("Hello"));
    assert_eq!(read(r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hm"}}"#).unwrap(), None);
    assert_eq!(read("data: [DONE]").unwrap(), None);
    assert_eq!(read(": still here").unwrap(), None);
    assert_eq!(read("event: ping").unwrap(), None);
    assert!(read(r#"data: {"error":{"message":"no such model"}}"#).unwrap_err().to_string().contains("no such model"));
}

#[test]
fn waits_when_asked_and_then_gets_the_story() {
    let busy = http("429 Too Many Requests", "retry-after: 0\r\n", r#"{"error":{"message":"Rate limit reached on tokens per minute"}}"#);
    let (url, asked) = plays(vec![busy, chat(&["<think>birds, ", "hm</think>\n\nBirds ", "won."])]);
    let shown = std::cell::RefCell::new(vec![]);
    let t = like("groq", &url, "openai/gpt-oss-120b").write_live("You are dry.", "Tell it.", &|t| { shown.borrow_mut().push(t.to_string()); true }).unwrap();
    assert_eq!(t, "Birds won.");
    assert!(shown.borrow()[0].contains("Groq asks us to wait"), "{shown:?}");
    assert!(!shown.borrow().iter().any(|s| s.contains("hm")), "thoughts are not shown");
    let q = asked.recv().unwrap();
    assert!(q.contains("Bearer secret-key-123") && q.contains(r#""reasoning_effort": "low""#), "{q}");
}

#[test]
fn a_stop_ends_the_waiting() {
    let (url, _asked) = plays(vec![http("429 Too Many Requests", "retry-after: 60\r\n", "{}")]);
    let start = Instant::now();
    let e = like("openrouter", &url, "").write_live("", "", &|_| false).unwrap_err();
    assert_eq!(e.to_string(), "stopped");
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_used_up_day_is_said_in_plain_words() {
    let (url, asked) = plays(vec![used_up(); 5]);
    let e = like("gemini", &url, "").write("", "").unwrap_err().to_string();
    assert!(e.contains("Gemini for today is used up") && e.contains("California"), "{e}");
    assert_eq!(asked.iter().count(), 5, "every model was asked once");
}

fn used_up() -> String {
    http("429 Too Many Requests", "", r#"[{"error":{"code":429,"details":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}}]"#)
}

#[test]
fn another_model_goes_on_when_one_is_used_up() {
    let busy = http("503 Service Unavailable", "", r#"{"error":{"message":"The model is overloaded due to high demand."}}"#);
    let (url, asked) = plays(vec![used_up(), busy.clone(), busy.clone(), busy, chat(&["Birds won."]), chat(&["Again."])]);
    let s = like("gemini", &url, "");
    assert_eq!(s.write("", "").unwrap(), "Birds won.");
    // the next question does not try the used up ones again
    assert_eq!(s.write("", "").unwrap(), "Again.");
    let who: Vec<String> = asked.iter().map(|q| q.split("\"model\"").nth(1).unwrap().split('"').nth(1).unwrap().to_string()).collect();
    assert_eq!((who[0].as_str(), who[1].as_str()), ("gemini-3.5-flash-lite", "gemini-3.1-flash-lite"));
    assert_eq!((&who[4], who[4].as_str()), (&who[5], "gemini-3.6-flash"), "{who:?}");
}

#[test]
fn the_best_model_writes_the_story_and_the_quick_one_the_rest() {
    let (url, asked) = plays(vec![chat(&["Birds won."]), chat(&["YES"]), used_up(), chat(&["Again."])]);
    let s = like("gemini", &url, "");
    let who = |q: String| q.split("\"model\"").nth(1).unwrap().split('"').nth(1).unwrap().to_string();
    s.write_well("", "", &|_| true).unwrap();
    s.write("", "").unwrap();
    assert_eq!([who(asked.recv().unwrap()), who(asked.recv().unwrap())], ["gemini-3.6-flash", "gemini-3.5-flash-lite"]);
    assert_eq!(s.write_well("", "", &|_| true).unwrap(), "Again.", "its limit is used up: a quick one writes the story too");
}

#[test]
fn a_chosen_model_comes_first_and_a_wrong_key_asks_nobody_else() {
    let s = Server::at(service("gemini").unwrap(), "gemini-helium", None);
    assert_eq!((s.line()[0], s.line().len()), ("gemini-helium", 5));
    assert_eq!(Server::at(service("openrouter").unwrap(), "", None).line().len(), 1, "its limit counts for all models together");
    let (url, asked) = plays(vec![http("401 Unauthorized", "", "{}"), chat(&["no"])]);
    assert!(like("gemini", &url, "").write("", "").is_err());
    assert!(asked.recv().is_ok() && asked.try_recv().is_err());
}

#[test]
fn the_key_is_never_in_a_message() {
    let (url, _asked) = plays(vec![http("401 Unauthorized", "", r#"{"error":{"message":"Incorrect API key: secret-key-123"}}"#)]);
    let e = like("openrouter", &url, "").write("", "").unwrap_err().to_string();
    assert!(e.contains("does not accept the key") && !e.contains("secret-key-123"), "{e}");
}

#[test]
fn without_a_key_nobody_is_asked() {
    let e = Server::at(service("gemini").unwrap(), "", None).write("", "").unwrap_err().to_string();
    assert!(e.contains("needs your key") && e.contains("Plug-ins") && e.contains("GEMINI_API_KEY"), "{e}");
}

#[test]
fn claude_is_asked_in_its_own_language() {
    let said = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Birds won.\"}}\n\nevent: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";
    let (url, asked) = plays(vec![http("200 OK", "", said)]);
    assert_eq!(like("anthropic", &url, "").write("You are dry.", "Tell it.").unwrap(), "Birds won.");
    let q = asked.recv().unwrap().to_lowercase();
    assert!(q.starts_with("post /v1/messages") && q.contains("x-api-key: secret-key-123") && q.contains("anthropic-version: 2023-06-01") && !q.contains("bearer"), "{q}");
}

#[test]
fn an_empty_answer_is_an_error() {
    let (url, _asked) = plays(vec![chat(&["<think>only thoughts"])]);
    assert!(like("openrouter", &url, "").write("", "").unwrap_err().to_string().contains("wrote nothing"));
}

#[test]
fn only_free_and_living_models_are_offered() {
    let has = |ids: &[&str]| ids.iter().map(|i| Choice { id: (*i).into(), title: (*i).into(), ..Default::default() }).collect::<Vec<_>>();
    let ids = |v: Vec<Choice>| v.into_iter().map(|c| c.id).collect::<Vec<_>>();
    let g = service("gemini").unwrap();
    assert_eq!(ids(g.choices(&[]))[..3], ["auto", "gemini-3.5-flash-lite", "gemini-3.1-flash-lite"]);
    assert_eq!(ids(g.choices(&has(&["models/gemini-helium", "models/gemini-4-carbon"]))), ["auto", "gemini-helium"]);
    let o = service("openrouter").unwrap();
    assert_eq!(ids(o.choices(&has(&["z-ai/glm-5.3:free", "new/one:free", "big/paid"]))), ["z-ai/glm-5.3:free", "new/one:free"]);
}

#[test]
fn pictures_go_with_the_question_and_only_then() {
    let ask = |id: &str, pictures: &[Vec<u8>]| like(id, "http://nowhere", "").question("m", Question { system: "s", prompt: "What is it?", pictures }).1;
    let chat = ask("gemini", &[b"one".to_vec(), b"two".to_vec()]);
    let c = &chat["messages"][1]["content"];
    assert_eq!((c[0]["image_url"]["url"].as_str(), c[1]["type"].as_str(), c[2]["text"].as_str()), (Some("data:image/jpeg;base64,b25l"), Some("image_url"), Some("What is it?")));
    let c = &ask("anthropic", &[b"one".to_vec()])["messages"][0]["content"];
    assert_eq!((c[0]["source"]["data"].as_str(), c[0]["source"]["media_type"].as_str(), c[1]["text"].as_str()), (Some("b25l"), Some("image/jpeg"), Some("What is it?")));
    assert_eq!(ask("gemini", &[])["messages"][1]["content"], "What is it?");
    assert_eq!(ask("anthropic", &[])["messages"][0]["content"], "What is it?");
}
