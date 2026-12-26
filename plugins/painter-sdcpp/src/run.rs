//! Runs a program that can be stopped, in a room that is empty again afterwards.
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

pub struct Room(PathBuf);

impl Room {
    pub fn open(all: &Path) -> Result<Self> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let dir = all.join(format!("paint-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed)));
        std::fs::create_dir_all(&dir).with_context(|| dir.display().to_string())?;
        // the program works in another folder
        Ok(Self(dir.canonicalize()?))
    }
    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Nobody waits for it any more, whatever happened.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn run(c: &mut Command, room: &Room, go_on: &dyn Fn() -> bool) -> Result<()> {
    let said = room.file("said.txt");
    let log = File::create(&said)?;
    let child = c.stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log).spawn().with_context(|| c.get_program().to_string_lossy().to_string())?;
    let mut child = Running(child);
    let status = loop {
        if let Some(s) = child.0.try_wait()? {
            break s;
        }
        if !go_on() {
            bail!("stopped");
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if !status.success() {
        let all = String::from_utf8_lossy(&std::fs::read(&said)?).to_string();
        let lines: Vec<&str> = all.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        // what it calls an error, or else its last words
        let bad: Vec<&str> = lines.iter().copied().filter(|l| l.starts_with("[E]") || l.to_lowercase().contains("error")).take(2).collect();
        bail!("{status}: {}", if bad.is_empty() { lines[lines.len().saturating_sub(2)..].join(" / ") } else { bad.join(" / ") });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_can_be_stopped_and_says_why_it_failed() {
        let all = std::env::temp_dir().join(format!("studio-paint-{}", std::process::id()));
        {
            let room = Room::open(&all).unwrap();
            run(&mut Command::new("true"), &room, &|| true).unwrap();
            let e = run(Command::new("sh").args(["-c", "echo no memory; exit 3"]), &room, &|| true).unwrap_err();
            assert!(e.to_string().contains("no memory"), "{e}");
            let start = std::time::Instant::now();
            assert_eq!(run(Command::new("sleep").arg("20"), &room, &|| false).unwrap_err().to_string(), "stopped");
            assert!(start.elapsed().as_secs() < 5);
        }
        assert_eq!(std::fs::read_dir(&all).unwrap().count(), 0, "nothing is left lying around");
        std::fs::remove_dir_all(&all).unwrap();
    }
}
