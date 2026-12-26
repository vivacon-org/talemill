//! Plug-in: the big files in a folder. Their names are their paths, so everybody finds a film
//! without the studio. The folder may be on another disk, or on one that the team shares.
use anyhow::{Context, Result, ensure};
use std::fs;
use std::io::{ErrorKind, Result as Io};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::UNIX_EPOCH;
use studio_domain::files::{Source, Stored, steps};
use studio_domain::ports::Files;

pub struct Folder {
    dir: PathBuf,
}

/// What is not there is an answer, not an error.
fn found<T>(r: Io<T>) -> Io<Option<T>> {
    match r {
        Ok(x) => Ok(Some(x)),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(e),
    }
}

impl Folder {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn at(&self, name: &str) -> Result<PathBuf> {
        steps(name)?;
        Ok(self.dir.join(name))
    }

    /// The same for what changes a whole folder.
    fn inside(&self, name: &str) -> Result<PathBuf> {
        ensure!(steps(name)? > 1, "'{name}' is too much at once");
        self.at(name)
    }

    /// A file that is still being written has a name with a dot; "list" does not show it.
    fn whole(&self, name: &str, fill: impl FnOnce(&Path) -> Io<()>) -> Result<()> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let file = self.inside(name)?;
        let last = name.rsplit('/').next().unwrap_or(name);
        let part = file.with_file_name(format!(".{}-{}-{last}", std::process::id(), COUNT.fetch_add(1, Relaxed)));
        let done = file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fill(&part)).and_then(|()| fs::rename(&part, &file));
        if done.is_err() {
            let _ = fs::remove_file(&part);
        }
        done.with_context(|| file.display().to_string())
    }
}

/// "name" is the name of the folder "dir".
fn walk(dir: &Path, name: &str, out: &mut Vec<Stored>) -> Io<()> {
    for f in found(fs::read_dir(dir))?.into_iter().flatten() {
        let f = f?;
        let (file, name) = (f.file_name(), format!("{name}/{}", f.file_name().to_string_lossy()));
        // a file can go while we look
        let Some(m) = found(fs::metadata(f.path()))? else { continue };
        if m.is_dir() {
            walk(&f.path(), &name, out)?;
        } else if !file.to_string_lossy().starts_with('.') {
            let changed = m.modified()?.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
            out.push(Stored { name, bytes: m.len(), changed });
        }
    }
    Ok(())
}

impl Files for Folder {
    /// On a Mac the copy is ready at once and takes no room, if it stays on the same disk.
    fn put(&self, name: &str, file: &Path) -> Result<()> {
        self.whole(name, |part| fs::copy(file, part).map(|_| ()))
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<()> {
        self.whole(name, |part| fs::write(part, bytes))
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
        found(fs::read(self.at(name)?)).with_context(|| name.to_string())
    }

    fn take(&self, name: &str, to: &Path) -> Result<bool> {
        let file = self.at(name)?;
        if !file.is_file() {
            return Ok(false);
        }
        fs::copy(&file, to).with_context(|| format!("{name} -> {}", to.display()))?;
        Ok(true)
    }

    fn list(&self, folder: &str) -> Result<Vec<Stored>> {
        let mut out = vec![];
        walk(&self.at(folder)?, folder, &mut out).with_context(|| folder.to_string())?;
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    fn rename(&self, folder: &str, to: &str) -> Result<()> {
        let (old, new) = (self.inside(folder)?, self.inside(to)?);
        ensure!(self.list(to)?.is_empty(), "there are files in {to} already");
        if !old.is_dir() {
            return Ok(());
        }
        // what "list" does not show is only what the system or a broken copy left there
        found(fs::remove_dir_all(&new))?;
        new.parent().map_or(Ok(()), fs::create_dir_all)?;
        fs::rename(&old, &new).with_context(|| format!("{folder} -> {to}"))
    }

    fn remove(&self, name: &str) -> Result<()> {
        let file = self.inside(name)?;
        let gone = match found(fs::symlink_metadata(&file))? {
            Some(m) if m.is_dir() => fs::remove_dir_all(&file),
            Some(_) => fs::remove_file(&file),
            None => Ok(()),
        };
        found(gone).map(|_| ()).with_context(|| name.to_string())
    }

    fn source(&self, name: &str, _save_as: Option<&str>) -> Result<Option<Source>> {
        Ok(Some(self.at(name)?).filter(|f| f.is_file()).map(Source::Here))
    }
}
