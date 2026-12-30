//! studio.toml: which plug-in does which job, and how. What somebody chooses on the page Plug-ins
//! wins over the file. It is in the database too, but only on this computer: another one has other programs.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::path::Path;
use studio_domain::ports::Library;

#[derive(Deserialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub plugins: Plugins,
    pub video: Video,
    pub kokoro: Kokoro,
    pub vieneu: Vieneu,
    pub whisper: Whisper,
    pub ollama: Ollama,
    pub claude: Claude,
    pub server: Server,
    pub gemini: Online,
    pub groq: Online,
    pub openrouter: Online,
    pub anthropic: Online,
    pub sqlite: Sqlite,
    pub d1: D1,
    pub folder: Folder,
    pub sdcpp: Sdcpp,
}

#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Plugins {
    pub voice: String,
    pub listener: String,
    pub writer: String,
    /// Goes on when the writer cannot answer.
    pub standin: String,
    pub translator: String,
    pub facts: String,
    pub pictures: String,
    pub encoder: String,
    /// The database.
    pub ledger: String,
    /// Where films and real pictures are kept.
    pub files: String,
    /// Paints the pictures for the painted styles.
    pub painter: String,
}

#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Sdcpp {
    /// Has the program and its models.
    pub dir: String,
}

#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Folder {
    /// Has the folders "output" and "pictures".
    pub dir: String,
}

#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Sqlite {
    pub file: String,
}

/// The database of a team at Cloudflare; its key is not here (keys.rs).
#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct D1 {
    pub account: String,
    pub database: String,
    /// So many seconds may pass until a page shows what somebody changed on another computer.
    pub every: u64,
}

#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Video {
    pub fps: u32,
    /// "auto", "chip" or "x264".
    pub codec: String,
    pub quality: u32,
    pub preset: String,
}

#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Kokoro {
    pub dir: String,
    pub threads: usize,
}

/// The Vietnamese voice.
#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Vieneu {
    pub dir: String,
    pub threads: usize,
}

#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Whisper {
    pub model: String,
    /// So often a sentence may be said until it is clear; "1" = never again.
    pub takes: String,
}

#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Ollama {
    pub model: String,
    pub url: String,
}

#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Claude {
    pub model: String,
}

#[derive(Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Server {
    pub url: String,
    pub model: String,
}

/// A service on the internet that needs a key; "" = the model we would take.
#[derive(Deserialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Online {
    pub model: String,
}

impl Whisper {
    pub fn at(&self, root: &Path) -> asr_whisper::Whisper {
        asr_whisper::Whisper::new(&root.join(&self.model), self.takes.parse().unwrap_or(1))
    }
}

impl Config {
    pub fn online(&mut self, id: &str) -> Option<&mut Online> {
        Some(match id {
            "gemini" => &mut self.gemini,
            "groq" => &mut self.groq,
            "openrouter" => &mut self.openrouter,
            "anthropic" => &mut self.anthropic,
            _ => return None,
        })
    }
}

impl Default for Plugins {
    fn default() -> Self {
        Self { voice: "kokoro".into(), listener: "whisper".into(), writer: "ollama".into(), standin: "none".into(), translator: "same".into(), facts: "wikipedia".into(), pictures: "commons".into(), encoder: "ffmpeg".into(), ledger: "d1".into(), files: "folder".into(), painter: "sdcpp".into() }
    }
}
impl Default for Sdcpp {
    fn default() -> Self {
        Self { dir: "models/painter".into() }
    }
}
impl Default for Folder {
    fn default() -> Self {
        Self { dir: ".".into() }
    }
}
impl Default for Sqlite {
    fn default() -> Self {
        Self { file: "data/studio.db".into() }
    }
}
impl Default for D1 {
    fn default() -> Self {
        Self { account: String::new(), database: String::new(), every: 5 }
    }
}
impl Default for Video {
    fn default() -> Self {
        Self { fps: 30, codec: "auto".into(), quality: 18, preset: "faster".into() }
    }
}
impl Default for Kokoro {
    fn default() -> Self {
        Self { dir: "models/kokoro".into(), threads: 8 }
    }
}
impl Default for Vieneu {
    fn default() -> Self {
        Self { dir: "models/vieneu".into(), threads: 4 }
    }
}
impl Default for Whisper {
    fn default() -> Self {
        Self { model: "models/whisper/ggml-large-v3-turbo-q5_0.bin".into(), takes: "3".into() }
    }
}
impl Default for Ollama {
    fn default() -> Self {
        Self { model: "gemma4:12b".into(), url: "http://127.0.0.1:11434".into() }
    }
}
impl Default for Claude {
    fn default() -> Self {
        Self { model: "sonnet".into() }
    }
}
impl Default for Server {
    fn default() -> Self {
        Self { url: "http://127.0.0.1:1234/v1".into(), model: String::new() }
    }
}

pub fn read(root: &Path) -> Result<Config> {
    Ok(here(match std::fs::read_to_string(root.join("studio.toml")) {
        Ok(t) => toml::from_str(&t).context("studio.toml")?,
        Err(_) => Config::default(),
    }))
}

/// The file of the project is made on a Mac. A model for its chip is nothing for another computer.
fn here(mut c: Config) -> Config {
    if !cfg!(target_os = "macos") && writer_ollama::for_a_mac(&c.ollama.model) {
        c.ollama.model = "studio-writer".into();
    }
    c
}

/// The file, and over it what was chosen on the page.
pub fn chosen(root: &Path, db: &dyn Library) -> Result<Config> {
    let mut text = std::fs::read_to_string(root.join("studio.toml")).unwrap_or_default();
    for (name, value) in db.choices()? {
        let new = name.split_once('.').and_then(|(section, name)| changed(&text, section, name, &serde_json::from_str::<String>(&value).ok()?).ok());
        // a choice of another version of the studio must not keep this one closed
        match new.filter(|t| toml::from_str::<Config>(t).is_ok()) {
            Some(t) => text = t,
            None => log::warn!("The choice '{name}' in the database is not known here"),
        }
    }
    Ok(here(toml::from_str(&text).context("studio.toml")?))
}

/// Changes a line of studio.toml: for what the studio must know before it can open the database.
pub fn write(root: &Path, section: &str, name: &str, value: &str) -> Result<()> {
    let file = root.join("studio.toml");
    let text = changed(&std::fs::read_to_string(&file).context("studio.toml")?, section, name, value)?;
    toml::from_str::<Config>(&text).context("studio.toml")?;
    Ok(std::fs::write(file, text)?)
}

/// Remembers a choice of the page.
pub fn note(db: &dyn Library, section: &str, name: &str, value: &str) -> Result<()> {
    db.choose(&format!("{section}.{name}"), &serde_json::to_string(value)?)
}

/// studio.toml with one value changed; comments and order stay.
fn changed(text: &str, section: &str, name: &str, value: &str) -> Result<String> {
    let mut want: toml::Table = text.parse().context("studio.toml")?;
    let new = toml::Value::from(value);
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    // from the line after "[section]" up to the next one that begins with "["
    let head = lines.iter().position(|l| l.trim_start().strip_prefix('[').and_then(|l| l.split_once(']')).is_some_and(|l| l.0.trim() == section));
    match head {
        Some(head) => {
            let end = lines[head + 1..].iter().position(|l| l.trim_start().starts_with('[')).map_or(lines.len(), |n| head + 1 + n);
            match lines[head + 1..end].iter_mut().find_map(|l| Some((l.split_once('=').filter(|k| k.0.trim() == name)?.0.len() + 1, l))) {
                Some((from, line)) => {
                    let (from, to) = value_in(line, from);
                    line.replace_range(from..to, &new.to_string());
                }
                None => {
                    let last = lines[..end].iter().rposition(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).unwrap_or(head);
                    lines.insert(last + 1, format!("{name} = {new}"));
                }
            }
        }
        None => lines.extend([String::new(), format!("[{section}]"), format!("{name} = {new}")]),
    }
    let out = lines.join("\n") + "\n";
    // only this one value may be different: a file that is written in another way is not touched
    want.entry(section).or_insert_with(|| toml::Table::new().into()).as_table_mut().context("studio.toml")?.insert(name.into(), new);
    ensure!(out.parse::<toml::Table>().is_ok_and(|t| t == want), "studio.toml: '{name}' in [{section}] cannot be changed here, please do it by hand");
    Ok(out)
}

/// Where the value stands in a line, when "=" ends at "from"; the comment behind it does not belong to it.
fn value_in(line: &str, from: usize) -> (usize, usize) {
    let from = from + line[from..].len() - line[from..].trim_start().len();
    let rest = &line[from..];
    let long = match rest.chars().next() {
        Some(q @ ('"' | '\'')) => {
            let mut masked = false;
            rest.char_indices().skip(1).find(|(_, c)| { let end = *c == q && !masked; masked = q == '"' && *c == '\\' && !masked; end }).map_or(rest.len(), |e| e.0 + 1)
        }
        _ => rest.find('#').map_or(rest, |i| &rest[..i]).trim_end().len(),
    };
    (from, from + long)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_keeps_the_comments_of_studio_toml() {
        let old = "# which does what\n[plugins]\nwriter = \"ollama\"     # writes narration\nfacts = \"wikipedia\"\n\n[video]\nfps = 30\n";
        let new = changed(old, "plugins", "writer", "claude").unwrap();
        assert_eq!(new, old.replace("\"ollama\"", "\"claude\""));
        // a section that was not there comes at the end
        let new = changed(&new, "claude", "model", "opus").unwrap();
        assert!(new.starts_with("# which does what") && new.trim_end().ends_with("[claude]\nmodel = \"opus\""), "{new}");
        let c: Config = toml::from_str(&new).unwrap();
        assert_eq!((c.plugins.writer.as_str(), c.claude.model.as_str(), c.video.fps), ("claude", "opus", 30));
    }

    #[test]
    fn a_choice_of_the_page_wins_over_the_file() {
        let (db, nowhere) = (ledger_sqlite::Sqlite::open(Path::new(":memory:")).unwrap(), Path::new("/nowhere"));
        assert_eq!(chosen(nowhere, &db).unwrap().plugins.writer, "ollama");
        note(&db, "plugins", "writer", "claude").unwrap();
        note(&db, "claude", "model", "opus").unwrap();
        // from a studio of tomorrow
        note(&db, "plugins", "camera", "new").unwrap();
        let c = chosen(nowhere, &db).unwrap();
        assert_eq!((c.plugins.writer.as_str(), c.claude.model.as_str(), c.plugins.facts.as_str()), ("claude", "opus", "wikipedia"));
    }

    #[test]
    fn the_studio_toml_of_the_project_is_read() {
        read(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))).unwrap();
    }
}
