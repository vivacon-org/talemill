//! ONNX Runtime allows one environment in a program, for as long as the program runs. Several plug-ins
//! need it: whoever comes first makes it, and here it stays.
use anyhow::{Result, anyhow};
use ort::environment::{self, Environment};
use ort::session::{Session, builder::SessionBuilder};
use std::path::Path;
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
    builder(threads)?.commit_from_file(model).map_err(e)
}

/// The same for a model that is not a file, like a part of one.
pub fn session_of(model: &[u8], threads: usize) -> Result<Session> {
    builder(threads)?.commit_from_memory(model).map_err(e)
}

fn builder(threads: usize) -> Result<SessionBuilder> {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    // threads that spin while they wait make nothing faster, and others need the processor
    Session::builder(&environment()?).map_err(e)?.with_intra_threads(threads.clamp(1, cores)).map_err(e)?.with_intra_op_spinning(false).map_err(e)
}
