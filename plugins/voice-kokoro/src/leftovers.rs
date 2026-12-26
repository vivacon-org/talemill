//! ONNX Runtime writes the model for the Apple chip into the temporary folder, 0.4 GB at every
//! start. It takes it away at the end, but not when the program is stopped before that.
use std::path::Path;

/// Removes what programs that no longer run have left in this folder.
pub fn remove(dir: &Path) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if f.file_name().to_str().and_then(program).is_none_or(runs) {
            continue;
        }
        // one that cannot be removed is no reason not to speak
        let _ = if f.file_type().is_ok_and(|t| t.is_dir()) { std::fs::remove_dir_all(f.path()) } else { std::fs::remove_file(f.path()) };
    }
}

/// Whose file it is: onnxruntime-{UUID, five parts}-{number of the program}-{time}.model.mlmodel,
/// and the same with "mlmodelc" for the folder.
fn program(name: &str) -> Option<i32> {
    let name = name.strip_suffix(".model.mlmodel").or_else(|| name.strip_suffix(".model.mlmodelc"))?;
    let parts: Vec<&str> = name.strip_prefix("onnxruntime-")?.split('-').collect();
    if parts.len() == 7 { parts[5].parse().ok().filter(|id| *id > 0) } else { None }
}

fn runs(program: i32) -> bool {
    // signal 0 only asks; "not allowed" also means that it is there
    unsafe { libc::kill(program, 0) == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_nobody_uses_goes() {
        let d = std::env::temp_dir().join(format!("studio-leftovers-{}", std::process::id()));
        let mut over = std::process::Command::new("true").spawn().unwrap();
        over.wait().unwrap();
        let name = |id: u32, end: &str| format!("onnxruntime-522ED420-3B86-49AE-A945-B1D7C7600C6D-{id}-000004255D409084.model.{end}");
        let (mine, others) = (name(std::process::id(), "mlmodelc"), "onnxruntime-notes-1.txt".to_string());
        for folder in [&mine, &name(over.id(), "mlmodelc")] {
            std::fs::create_dir_all(d.join(folder).join("model")).unwrap();
        }
        for file in [&others, &name(over.id(), "mlmodel")] {
            std::fs::write(d.join(file), "x").unwrap();
        }
        remove(&d);
        let mut left: Vec<_> = std::fs::read_dir(&d).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(left, [mine, others]);
    }
}
