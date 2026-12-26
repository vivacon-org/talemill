//! The model on ONNX Runtime. One sentence at a time: it uses many cores for each, and a
//! second copy of the model made a video only a tenth faster for 700 MB of memory.
use crate::sounds::Sounds;
use crate::voices::STYLE;
use anyhow::{Result, anyhow};
use ort::{environment, session::Session, value::Tensor};
use std::path::Path;
use std::sync::Mutex;

/// What the model says about a sentence.
pub struct Spoken {
    pub wave: Vec<f32>,
    /// How long every sound is, in steps of the model.
    pub durations: Vec<f32>,
}

fn e<E: std::fmt::Display>(x: E) -> anyhow::Error {
    anyhow!("{x}")
}

pub struct Engine(Mutex<Session>);

impl Engine {
    pub fn load(model: &Path, threads: usize) -> Result<Self> {
        let env = environment::init().with_name("studio").with_telemetry(false).build().map_err(e)?;
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        // threads that spin while they wait make nothing faster, and others need the processor
        let session = Session::builder(&env).map_err(e)?.with_intra_threads(threads.clamp(1, cores)).map_err(e)?.with_intra_op_spinning(false).map_err(e)?;
        Ok(Self(Mutex::new({ session }.commit_from_file(model).map_err(e)?)))
    }

    pub fn speak(&self, s: &Sounds, style: Vec<f32>, speed: f32) -> Result<Spoken> {
        let n = s.ids.len();
        let mut session = self.0.lock().map_err(e)?;
        let out = session
            .run(ort::inputs![
                "input_ids" => Tensor::from_array(([1usize, n], s.ids.clone())).map_err(e)?,
                "style" => Tensor::from_array(([1usize, STYLE], style)).map_err(e)?,
                "speed" => Tensor::from_array(([1usize], vec![speed])).map_err(e)?,
            ])
            .map_err(e)?;
        let wave = out["waveform"].try_extract_tensor::<f32>().map_err(e)?.1.to_vec();
        let durations = match out["durations"].try_extract_tensor::<f32>() {
            Ok(d) => d.1.to_vec(),
            Err(_) => out["durations"].try_extract_tensor::<i64>().map_err(e)?.1.iter().map(|d| *d as f32).collect(),
        };
        Ok(Spoken { wave, durations })
    }
}
