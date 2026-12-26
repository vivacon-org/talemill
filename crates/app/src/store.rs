//! Files that are complete or not there at all, also when two threads make the same one.
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// A short name for a text; the same text always has the same.
pub fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// "make" writes a file under another name; when it is complete it gets the right one.
pub fn whole(file: &Path, make: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let name = file.file_name().and_then(|n| n.to_str()).context("a file needs a name")?;
    let part: PathBuf = file.with_file_name(format!(".{}-{}-{name}", std::process::id(), COUNT.fetch_add(1, Relaxed)));
    let done = make(&part).and_then(|()| Ok(std::fs::rename(&part, file)?));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_a_file_is_no_file() {
        let d = std::env::temp_dir().join(format!("studio-store-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.txt");
        whole(&f, |p| Ok(std::fs::write(p, "old")?)).unwrap();
        assert!(whole(&f, |p| { std::fs::write(p, "ha")?; anyhow::bail!("broke") }).is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "old");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "nothing is left lying around");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
