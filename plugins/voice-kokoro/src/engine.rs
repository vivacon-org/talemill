//! The model on ONNX Runtime. One sentence at a time: it uses many cores for each, and a
//! second copy of the model made a video only a tenth faster for 700 MB of memory.
//!
//! The model is cut in two where its plan is ready: how long, how high and how loud every sound is.
//! Whoever wants feeling changes the plan. Unchanged, both halves together give the same sound as
//! the whole model, bit by bit; the first half needs a twentieth of the time.
use crate::acting::Plan;
use crate::sounds::Sounds;
use crate::voices::STYLE;
use anyhow::{Context, Result, anyhow};
use ort::session::{Session, SessionInputValue, SessionOutputs};
use ort::value::Tensor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use studio_onnx::cut::cut;

/// Where the plan lies in the model: the sounds in time, the pitch, the loudness.
const SHAPE: &str = "/encoder/MatMul_1_output_0";
const PITCH: &str = "/encoder/Reshape_output_0";
const POWER: &str = "/encoder/Reshape_1_output_0";

/// What the model says about a sentence.
pub struct Spoken {
    pub wave: Vec<f32>,
    /// How long every sound is, in steps of the model.
    pub durations: Vec<f32>,
}

fn e<E: std::fmt::Display>(x: E) -> anyhow::Error {
    anyhow!("{x}")
}

enum Parts {
    Halves(Box<(Session, Session)>),
    /// Another file than the one we know: it speaks, but nobody can direct it.
    Whole(Box<Session>),
}

/// The model is only in the memory while somebody speaks: with all it needs it takes up to two gigabytes.
pub struct Engine {
    model: PathBuf,
    threads: usize,
    parts: Mutex<Option<Parts>>,
}

fn floats(out: &SessionOutputs, name: &str) -> Result<Vec<f32>> {
    Ok(out[name].try_extract_tensor::<f32>().map_err(e)?.1.to_vec())
}

fn lengths(out: &SessionOutputs) -> Result<Vec<f32>> {
    match out["durations"].try_extract_tensor::<f32>() {
        Ok(d) => Ok(d.1.to_vec()),
        Err(_) => Ok(out["durations"].try_extract_tensor::<i64>().map_err(e)?.1.iter().map(|d| *d as f32).collect()),
    }
}

fn row(v: Vec<f32>) -> Result<SessionInputValue<'static>> {
    Ok(Tensor::from_array(([1usize, v.len()], v)).map_err(e)?.into())
}

impl Parts {
    fn load(model: &Path, threads: usize) -> Result<Self> {
        let file = std::fs::read(model).with_context(|| model.display().to_string())?;
        let halves = (cut(&file, &[], &[SHAPE, PITCH, POWER, "durations"])?, cut(&file, &[(SHAPE, 3), (PITCH, 2), (POWER, 2)], &["waveform"])?);
        drop(file);
        Ok(match halves {
            (Some(a), Some(b)) => Parts::Halves(Box::new((studio_onnx::session_of(&a, model, threads)?, studio_onnx::session_of(&b, model, threads)?))),
            _ => Parts::Whole(Box::new(studio_onnx::session(model, threads)?)),
        })
    }
}

impl Engine {
    /// The model is read with the first sentence, but whoever has none hears it now.
    pub fn new(model: &Path, threads: usize) -> Result<Self> {
        std::fs::metadata(model).with_context(|| model.display().to_string())?;
        Ok(Self { model: model.into(), threads, parts: Mutex::default() })
    }

    pub fn rest(&self) {
        *self.parts.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// "change" gets the plan of the sentence and answers another one, or the same.
    pub fn speak(&self, s: &Sounds, style: Vec<f32>, speed: f32, change: impl FnOnce(Plan) -> Plan) -> Result<Spoken> {
        let read = ort::inputs![
            "input_ids" => Tensor::from_array(([1usize, s.ids.len()], s.ids.clone())).map_err(e)?,
            "style" => Tensor::from_array(([1usize, STYLE], style.clone())).map_err(e)?,
            "speed" => Tensor::from_array(([1usize], vec![speed])).map_err(e)?,
        ];
        let mut parts = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        if parts.is_none() {
            *parts = Some(Parts::load(&self.model, self.threads)?);
        }
        match parts.as_mut().context("no model")? {
            Parts::Whole(m) => {
                let out = m.run(read).map_err(e)?;
                Ok(Spoken { wave: floats(&out, "waveform")?, durations: lengths(&out)? })
            }
            Parts::Halves(m) => {
                let out = m.0.run(read).map_err(e)?;
                let lengths = lengths(&out)?;
                // it says 1.75 steps, but the sound has whole ones
                let steps = lengths.iter().map(|d| d.round() as usize).collect();
                let plan = change(Plan { steps, lengths, shape: floats(&out, SHAPE)?, pitch: floats(&out, PITCH)?, power: floats(&out, POWER)? });
                drop(out);
                let long = plan.pitch.len() / 2;
                let out = m.1.run(vec![
                    (SHAPE, Tensor::from_array(([1usize, plan.shape.len() / long.max(1), long], plan.shape)).map_err(e)?.into()),
                    (PITCH, row(plan.pitch)?),
                    (POWER, row(plan.power)?),
                    ("style", row(style)?),
                ]).map_err(e)?;
                Ok(Spoken { wave: floats(&out, "waveform")?, durations: plan.steps.iter().map(|n| *n as f32).collect() })
            }
        }
    }
}
