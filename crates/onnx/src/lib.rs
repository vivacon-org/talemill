//! ONNX Runtime allows one environment in a program, for as long as the program runs. Several plug-ins
//! need it: whoever comes first makes it, and here it stays.
use anyhow::{Result, anyhow};
use ort::environment::{self, Environment};
use ort::session::Session;
use ort::session::builder::{AutoDevicePolicy, SessionBuilder};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub mod cut;

static ONE: Mutex<Option<Environment>> = Mutex::new(None);

fn e<E: std::fmt::Display>(x: E) -> anyhow::Error {
    anyhow!("{x}")
}

fn environment() -> Result<Environment> {
    let mut one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if one.is_none() {
        *one = Some(environment::init().with_name("studio").with_telemetry(false).build().map_err(e)?);
    }
    one.clone().ok_or_else(|| anyhow!("ONNX Runtime does not start"))
}

/// Opens a model that may use so many cores.
pub fn session(model: &Path, threads: usize) -> Result<Session> {
    open(threads, compiled(model).as_deref(), &|mut b| b.commit_from_file(model).map_err(e))
}

/// Opens a model that only the processor runs. Nothing is compiled, so nothing is written to the disk: for a
/// model whose sentences all have another length, which the chip of a Mac cannot prepare for.
pub fn on_processor(model: &Path, threads: usize) -> Result<Session> {
    // unless told so, ONNX Runtime takes the chip of a Mac by itself
    builder(threads, None)?.with_auto_device(AutoDevicePolicy::PreferCPU).map_err(e)?.commit_from_file(model).map_err(e)
}

/// The same for a part of a model; "model" is the file that it comes from.
pub fn session_of(part: &[u8], model: &Path, threads: usize) -> Result<Session> {
    open(threads, compiled(model).as_deref(), &|mut b| b.commit_from_memory(part).map_err(e))
}

fn open(threads: usize, compiled: Option<&Path>, load: &dyn Fn(SessionBuilder) -> Result<Session>) -> Result<Session> {
    if let Some(dir) = compiled {
        match builder(threads, Some(dir)).and_then(load) {
            Ok(s) => return Ok(s),
            // perhaps somebody was stopped while they wrote it; the next one compiles it again
            Err(_) => drop(std::fs::remove_dir_all(dir)),
        }
    }
    load(builder(threads, None)?)
}

/// A Mac compiles a model for its chip before it runs. Without a folder for that it does so every time, and
/// writes 1 GB for the voice and 3 GB for the cut-out model. The folder is beside the model; another
/// model under the same name gets a new one, and the old one goes.
fn compiled(model: &Path) -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let file = std::fs::metadata(model).ok()?;
    let changed = file.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let (all, name) = (model.parent()?.join("compiled"), format!("{}-", model.file_stem()?.to_str()?));
    let mine = all.join(format!("{name}{}-{changed}", file.len()));
    if !mine.is_dir() {
        for old in std::fs::read_dir(&all).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(&name)) {
            let _ = std::fs::remove_dir_all(old.path());
        }
        std::fs::create_dir_all(&mine).ok()?;
    }
    Some(mine)
}

fn builder(threads: usize, compiled: Option<&Path>) -> Result<SessionBuilder> {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    // threads that spin while they wait make nothing faster, and others need the processor
    let b = Session::builder(&environment()?).map_err(e)?.with_intra_threads(threads.clamp(1, cores)).map_err(e)?.with_intra_op_spinning(false).map_err(e)?;
    #[cfg(target_os = "macos")]
    if let Some(dir) = compiled {
        return b.with_execution_providers([ort::ep::CoreML::default().with_model_cache_dir(dir.display()).build()]).map_err(e);
    }
    let _ = compiled;
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn another_model_gets_another_folder() {
        let dir = std::env::temp_dir().join(format!("studio-compiled-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (model, other) = (dir.join("model.onnx"), dir.join("figure.onnx"));
        std::fs::write(&model, "one").unwrap();
        std::fs::write(&other, "one").unwrap();
        let (first, beside) = (compiled(&model).unwrap(), compiled(&other).unwrap());
        assert!(first != beside && compiled(&model) == Some(first.clone()));
        std::fs::write(&model, "another").unwrap();
        let second = compiled(&model).unwrap();
        assert!(second.is_dir() && !first.exists() && beside.is_dir());
        assert_eq!(compiled(&dir.join("nothing.onnx")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
