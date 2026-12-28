//! The keys of online services. They live in one file outside the project, so that no
//! copy, backup or git commit of the project contains them. A variable wins over the file.
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Keys {
    file: PathBuf,
    map: Mutex<BTreeMap<String, String>>,
}

impl Keys {
    /// ~/.config/video-studio/keys.toml, or the file that STUDIO_KEYS names.
    pub fn load() -> Self {
        let set = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
        let file = set("STUDIO_KEYS").unwrap_or_else(|| set("XDG_CONFIG_HOME").or_else(|| std::env::home_dir().map(|h| h.join(".config"))).unwrap_or_default().join("video-studio/keys.toml"));
        Self::at(file)
    }

    pub fn at(file: PathBuf) -> Self {
        let map = std::fs::read_to_string(&file).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        Self { file, map: Mutex::new(map) }
    }

    fn map(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, String>> {
        self.map.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The key of a plug-in; "variable" is looked at first.
    pub fn get(&self, plug: &str, variable: &str) -> Option<String> {
        std::env::var(variable).ok().filter(|k| !k.trim().is_empty()).or_else(|| self.map().get(plug).cloned())
    }

    /// What the page may know about it.
    pub fn about(&self, plug: &str, variable: &str) -> String {
        if std::env::var(variable).is_ok_and(|k| !k.trim().is_empty()) {
            format!("from the variable {variable}")
        } else if self.map().contains_key(plug) {
            "saved".into()
        } else {
            String::new()
        }
    }

    /// An empty key removes it.
    pub fn set(&self, plug: &str, key: &str) -> Result<()> {
        ensure!(key.is_empty() || key.len() > 7, "This is too short for a key.");
        ensure!(key.chars().all(|c| c.is_ascii_graphic()), "A key has no spaces and no special letters. Copy it again.");
        let mut m = self.map();
        let mut new = m.clone();
        if key.is_empty() {
            new.remove(plug);
        } else {
            new.insert(plug.into(), key.into());
        }
        let dir = self.file.parent().context("no place for the keys")?;
        std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
        let part = self.file.with_extension("part");
        let _ = std::fs::remove_file(&part);
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        // only the user can read it, from the first moment on
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        o.open(&part)?.write_all(format!("# Keys of Video Studio. Do not share this file.\n{}", toml::to_string(&new)?).as_bytes())?;
        std::fs::rename(&part, &self.file)?;
        *m = new;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_kept_and_only_for_the_user() {
        let dir = std::env::temp_dir().join(format!("studio-keys-{}", std::process::id()));
        let file = dir.join("deep/keys.toml");
        let k = Keys::at(file.clone());
        assert_eq!((k.get("gemini", "STUDIO_NO_SUCH"), k.about("gemini", "STUDIO_NO_SUCH").as_str()), (None, ""));
        k.set("gemini", "abc-\"def\"-123").unwrap();
        k.set("groq", "xyz-xyz-xyz").unwrap();
        // a new start of the studio
        let k = Keys::at(file.clone());
        assert_eq!(k.get("gemini", "STUDIO_NO_SUCH").as_deref(), Some("abc-\"def\"-123"));
        assert_eq!(k.about("gemini", "STUDIO_NO_SUCH"), "saved");
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&file).unwrap().permissions()) & 0o777, 0o600);
        k.set("gemini", "").unwrap();
        assert_eq!(Keys::at(file).get("gemini", "STUDIO_NO_SUCH"), None);
        assert!(k.set("groq", "two words here").is_err() && k.set("groq", "short").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_variable_wins() {
        // PATH is always set
        let k = Keys::at("/nowhere/keys.toml".into());
        assert_eq!(k.get("groq", "PATH"), std::env::var("PATH").ok());
        assert_eq!(k.about("groq", "PATH"), "from the variable PATH");
    }
}
