//! The log: what the studio did and when, one file for each day in data/logs. Everything in the
//! program that writes with log::info! and its sisters ends here. STUDIO_LOG=debug also writes down
//! every question to the writer with its answer.
use jiff::Zoned;
use log::{Level, LevelFilter, Log, Metadata, Record};
use std::fs::{File, OpenOptions, create_dir_all, read_dir, remove_file};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Files that are kept; older ones are deleted.
const DAYS: usize = 14;

struct Logbook {
    dir: PathBuf,
    /// The terminal shows everything too, with the time. Otherwise only what went wrong.
    loud: bool,
    /// The file of the day.
    open: Mutex<Option<(String, File)>>,
}

/// From now on everything is written down. "root" is the folder of the studio; in any other folder
/// there is no file, only the terminal.
pub fn begin(root: &Path, loud: bool) {
    let level = std::env::var("STUDIO_LOG").ok().and_then(|l| l.parse().ok()).unwrap_or(LevelFilter::Info);
    let dir = if root.join("packs").is_dir() { root.join("data/logs") } else { PathBuf::new() };
    if log::set_boxed_logger(Box::new(Logbook { dir, loud, open: Mutex::default() })).is_ok() {
        log::set_max_level(level);
        // a bug that stops one job is told here, with its place in the program
        std::panic::set_hook(Box::new(|p| log::error!("something broke: {p}\n{}", std::backtrace::Backtrace::capture())));
    }
}

/// The libraries say a lot, and it could be a key: from them only errors.
fn ours(target: &str) -> bool {
    ["studio", "writer_", "source_", "voice_", "asr_", "encoder_", "ledger_", "files_", "painter_", "pictures_"].iter().any(|p| target.starts_with(p))
}

/// A line begins with the time; what does not is more of the line before.
fn line(now: &str, level: Level, text: &str) -> String {
    let word = match level {
        Level::Error => "ERROR ",
        Level::Warn => "WARN  ",
        Level::Info => "",
        _ => "debug ",
    };
    format!("{now} {word}{}\n", text.trim_end().replace('\n', "\n    "))
}

impl Logbook {
    fn keep(&self, day: &str, line: &str) -> std::io::Result<()> {
        if self.dir.as_os_str().is_empty() {
            return Ok(());
        }
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        if open.as_ref().is_none_or(|o| o.0 != day) {
            create_dir_all(&self.dir)?;
            let f = OpenOptions::new().create(true).append(true).open(self.dir.join(format!("{day}.log")))?;
            *open = Some((day.into(), f));
            tidy(&self.dir)?;
        }
        open.as_mut().map_or(Ok(()), |o| o.1.write_all(line.as_bytes()))
    }
}

/// Only the last days stay.
fn tidy(dir: &Path) -> std::io::Result<()> {
    let mut all: Vec<PathBuf> = read_dir(dir)?.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "log")).collect();
    all.sort();
    all.iter().rev().skip(DAYS).try_for_each(remove_file)
}

impl Log for Logbook {
    fn enabled(&self, m: &Metadata) -> bool {
        m.level() == Level::Error || ours(m.target())
    }

    fn log(&self, r: &Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let (now, text) = (Zoned::now(), r.args().to_string());
        // a log that cannot be written is no reason to stop the work
        let _ = self.keep(&now.strftime("%Y-%m-%d").to_string(), &line(&now.strftime("%Y-%m-%d %H:%M:%S").to_string(), r.level(), &text));
        if self.loud {
            let _ = std::io::stderr().write_all(line(&now.strftime("%H:%M:%S").to_string(), r.level(), &text).as_bytes());
        } else if r.level() <= Level::Warn {
            let _ = writeln!(std::io::stderr(), "{text}");
        }
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_has_its_file_and_old_ones_go() {
        let dir = std::env::temp_dir().join(format!("studio-log-{}", std::process::id()));
        let book = Logbook { dir: dir.clone(), loud: false, open: Mutex::default() };
        for day in 1..=20 {
            let day = format!("2026-12-{day:02}");
            for t in ["job 1: begins", "job 1: two\nlines"] {
                book.keep(&day, &line(&format!("{day} 10:00:00"), Level::Info, t)).unwrap();
            }
        }
        let mut names: Vec<String> = read_dir(&dir).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        let text = std::fs::read_to_string(dir.join("2026-12-20.log")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((names.len(), names[0].as_str()), (DAYS, "2026-12-07.log"));
        assert_eq!(text, "2026-12-20 10:00:00 job 1: begins\n2026-12-20 10:00:00 job 1: two\n    lines\n");
    }

    #[test]
    fn libraries_only_say_what_went_wrong() {
        let book = Logbook { dir: PathBuf::new(), loud: false, open: Mutex::default() };
        let hears = |target: &str, level| book.enabled(&Metadata::builder().target(target).level(level).build());
        assert!(hears("studio_web::jobs::desk", Level::Info) && hears("writer_server", Level::Debug) && hears("ureq", Level::Error));
        assert!(!hears("ureq::run", Level::Debug) && !hears("ort", Level::Warn));
        assert!(line("10:00:00", Level::Error, "job 3: failed").starts_with("10:00:00 ERROR job 3"));
        book.keep("2026-12-01", "nowhere").unwrap();
    }
}
