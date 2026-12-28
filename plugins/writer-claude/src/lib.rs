//! Plug-in: writes text with Claude, through the Claude Code program that the user is
//! logged in to. It gets no tools, no files and no settings: a question in, a text out.
use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::env::consts::EXE_SUFFIX;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use studio_domain::ports::{Choice, Writer};

/// Longer than any answer the studio asks for.
const PATIENCE: Duration = Duration::from_secs(300);

pub struct Claude {
    model: String,
}

impl Claude {
    pub fn new(model: &str) -> Self {
        Self { model: model.into() }
    }

    pub fn models() -> Vec<Choice> {
        let c = |id: &str, title: &str, about: &str| Choice { id: id.into(), title: title.into(), about: about.into(), ..Default::default() };
        vec![c("sonnet", "Sonnet", "the fastest in our test, and good"), c("haiku", "Haiku", "uses the least of your plan, weaker stories"), c("opus", "Opus", "the biggest, uses the most; not measured")]
    }

    fn program() -> Option<PathBuf> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let home = std::env::home_dir().map(|h| h.join(".local/bin"));
        std::env::split_paths(&path).chain(home).chain(["/opt/homebrew/bin".into(), "/usr/local/bin".into()]).map(|d| d.join(format!("claude{EXE_SUFFIX}"))).find(|f| f.is_file())
    }

    /// What is missing; empty = ready.
    pub fn problem() -> String {
        if Self::program().is_some() { String::new() } else { "Claude Code is not installed on this computer. Get it at claude.com/claude-code and log in once.".into() }
    }
}

/// What one line of the answer brings.
enum Line {
    More(String),
    End(Result<String, String>),
    Other,
}

fn read(line: &str) -> Line {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Line::Other };
    match v["type"].as_str() {
        Some("stream_event") if v["event"]["delta"]["type"] == "text_delta" => Line::More(v["event"]["delta"]["text"].as_str().unwrap_or_default().into()),
        Some("result") => {
            let text = v["result"].as_str().unwrap_or_default().to_string();
            Line::End(if v["is_error"].as_bool() == Some(true) || v["subtype"] != "success" { Err(text) } else { Ok(text) })
        }
        _ => Line::Other,
    }
}

/// A question with pictures, as one line of JSON. The pictures come first, each with its number.
fn message(prompt: &str, pictures: &[Vec<u8>]) -> String {
    let mut content = vec![];
    for (i, p) in pictures.iter().enumerate() {
        content.push(json!({ "type": "text", "text": format!("Picture {}:", i + 1) }));
        content.push(json!({ "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": STANDARD.encode(p) } }));
    }
    content.push(json!({ "type": "text", "text": prompt }));
    format!("{}\n", json!({ "type": "user", "message": { "role": "user", "content": content } }))
}

impl Writer for Claude {
    fn name(&self) -> &str {
        &self.model
    }

    fn write(&self, system: &str, prompt: &str) -> Result<String> {
        self.write_live(system, prompt, &|_| true)
    }

    fn write_live(&self, system: &str, prompt: &str, seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.ask(system, prompt.into(), &[], seen)
    }

    fn look(&self, system: &str, prompt: &str, pictures: &[Vec<u8>], seen: &dyn Fn(&str) -> bool) -> Result<String> {
        self.ask(system, message(prompt, pictures), &["--input-format", "stream-json"], seen)
    }
}

impl Claude {
    /// "form": how the question is written, when it is more than words.
    fn ask(&self, system: &str, question: String, form: &[&str], seen: &dyn Fn(&str) -> bool) -> Result<String> {
        let program = Self::program().with_context(Self::problem)?;
        // an empty folder: nothing of the user's projects is read
        let room = std::env::temp_dir().join("video-studio-writer");
        std::fs::create_dir_all(&room)?;
        let mut child = Command::new(program)
            .args(["-p", "--model", &self.model, "--system-prompt", system, "--tools", "", "--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence"])
            .args(["--output-format", "stream-json", "--include-partial-messages", "--verbose"])
            .args(form)
            .current_dir(room)
            // the plan the user is logged in with, never a key that costs money for every word
            .env_remove("ANTHROPIC_API_KEY")
            .env_remove("CLAUDECODE")
            .env_remove("CLAUDE_CODE_ENTRYPOINT")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Claude Code did not start")?;
        let (mut input, out, mut err) = (child.stdin.take().context("no input")?, child.stdout.take().context("no output")?, child.stderr.take().context("no messages")?);
        // both on their own, so that no full pipe can block the other
        let asking = std::thread::spawn(move || input.write_all(question.as_bytes()));
        let complaints = std::thread::spawn(move || {
            let mut t = String::new();
            let _ = err.read_to_string(&mut t);
            t
        });
        let child = Arc::new(Mutex::new(child));
        let (done, wait) = channel::<()>();
        let late = {
            let child = child.clone();
            std::thread::spawn(move || {
                let late = wait.recv_timeout(PATIENCE) == Err(RecvTimeoutError::Timeout);
                if late {
                    let _ = child.lock().unwrap_or_else(|e| e.into_inner()).kill();
                }
                late
            })
        };
        let (mut text, mut end, mut stopped) = (String::new(), None, false);
        for line in BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            match read(&line) {
                Line::More(t) => {
                    text += &t;
                    if !seen(&text) {
                        stopped = true;
                        break;
                    }
                }
                Line::End(e) => {
                    end = Some(e);
                    break;
                }
                Line::Other => {}
            }
        }
        drop(done);
        let late = late.join().unwrap_or(false);
        {
            let mut c = child.lock().unwrap_or_else(|e| e.into_inner());
            if end.is_none() {
                let _ = c.kill();
            }
            let _ = c.wait();
        }
        let _ = asking.join();
        let complaints = complaints.join().unwrap_or_default();
        if stopped {
            bail!("stopped");
        }
        match end {
            Some(Ok(t)) => Ok(if t.is_empty() { text } else { t }),
            Some(Err(t)) => bail!("Claude did not answer: {}", if t.is_empty() { complaints.trim() } else { t.trim() }),
            None if late => bail!("Claude took longer than {} minutes, so the studio stopped waiting", PATIENCE.as_secs() / 60),
            None => bail!("Claude did not answer: {}", complaints.lines().last().unwrap_or("no reason given")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures_stand_before_the_question() {
        let m = message("What happens?", &[vec![1, 2, 3], vec![4]]);
        assert_eq!(m.matches('\n').count(), 1, "one line is one message");
        let v: Value = serde_json::from_str(&m).unwrap();
        let c = v["message"]["content"].as_array().unwrap();
        assert_eq!(c.len(), 5);
        assert_eq!((c[0]["text"].as_str(), c[1]["source"]["data"].as_str(), c[4]["text"].as_str()), (Some("Picture 1:"), Some("AQID"), Some("What happens?")));
    }

    #[test]
    fn reads_the_lines_of_an_answer() {
        let more = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"In 1932"}}}"#;
        assert!(matches!(read(more), Line::More(t) if t == "In 1932"));
        // thinking is not part of the story
        assert!(matches!(read(r#"{"type":"stream_event","event":{"delta":{"type":"thinking_delta","thinking":"hm"}}}"#), Line::Other));
        assert!(matches!(read(r#"{"type":"result","subtype":"success","is_error":false,"result":"Birds won."}"#), Line::End(Ok(t)) if t == "Birds won."));
        assert!(matches!(read(r#"{"type":"result","subtype":"success","is_error":true,"result":"limit reached"}"#), Line::End(Err(t)) if t == "limit reached"));
        assert!(matches!(read("not json"), Line::Other));
    }
}
