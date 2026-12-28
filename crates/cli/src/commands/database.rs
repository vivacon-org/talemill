//! The database at Cloudflare that the team shares (docs/DATABASE.md): how much is in it, its key, and
//! the first time that a computer opens it.
use crate::hub::{KEYS_OF_D1, variable};
use crate::keys::Keys;
use crate::settings::{self, Config};
use crate::plugins;
use anyhow::{Result, ensure};
use ledger_d1::{D1, WrongKey, is_copy};
use ledger_sqlite::Sqlite;
use std::fs::File;
use std::io::{IsTerminal, stdin};
use std::path::Path;
use studio_domain::ports::Library;

const VIDEOS: &str = "SELECT count(*) FROM videos WHERE removed_at IS NULL";

/// Without a word it says what is there. "d1" also tries the key, and asks for a new one until it works.
pub fn database(root: &Path, to: Option<&str>) -> Result<()> {
    ensure!(to.is_none_or(|t| t == "d1"), "The only database is the shared one at Cloudflare: ./run.sh database d1");
    let was = settings::read(root)?;
    let shared = to.is_some() || was.plugins.ledger == "d1";
    if to.is_some() {
        key(&was)?;
        settings::write(root, "plugins", "ledger", "d1")?;
    }
    let db = ready(root).and_then(|()| plugins::database(root, &settings::read(root)?));
    if db.is_err() && was.plugins.ledger != "d1" {
        settings::write(root, "plugins", "ledger", &was.plugins.ledger)?;
    }
    let db = db?;
    println!("{}", if shared { "The database is at Cloudflare (D1). This computer reads from a copy of it." } else { "The database is a file on this computer." });
    println!("{} channels, {} videos, {} topics.", db.channels()?.len(), db.ask(VIDEOS)?[0][0], db.topics("")?.len());
    Ok(())
}

/// Before the studio opens: this computer has a key, and the first time nobody loses a video.
pub fn ready(root: &Path) -> Result<()> {
    let c = settings::read(root)?;
    let (place, file) = (plugins::d1(&c, &Keys::load()), root.join(&c.sqlite.file));
    let known = is_copy(&place, &file);
    // a computer that has a copy opens without the internet, too
    if c.plugins.ledger != "d1" || known && !place.key.is_empty() {
        return Ok(());
    }
    key(&c)?;
    if known {
        return Ok(());
    }
    std::fs::create_dir_all(root.join("data"))?;
    let lock = File::create(root.join("data/open.lock"))?;
    ensure!(lock.try_lock().is_ok(), "The studio is open. Close it first: Ctrl+C in its window");
    let there = D1::new(plugins::d1(&c, &Keys::load()))?.holds()?;
    let here = if file.exists() { Sqlite::open(&file)?.ask(VIDEOS)?[0][0].as_u64().unwrap_or(0) } else { 0 };
    if let Some(question) = doubt(there, here) {
        ensure!(yes(&question)?, "Nothing was changed");
    } else if here > 0 {
        eprintln!("The {here} videos of this computer go to the shared database now.");
    }
    plugins::database(root, &c).map(|_| ())
}

/// Two databases are never mixed. When something could be put aside, or two could begin, somebody has to say yes.
/// "there": channels and videos in the shared one; "here": videos in the file of this computer.
fn doubt(there: (u64, u64), here: u64) -> Option<String> {
    match (there, here) {
        ((0, _), 0) => Some("The shared database is empty, and so is this computer. If somebody in the team has videos already, say no: they have to open their studio first. Begin a new one with the examples? (y/n) ".into()),
        ((1.., n), 1..) => Some(format!("There are {n} videos in the shared database already, and this computer will show those. Its own {here} are not added: they are kept in a file in data/. Go on? (y/n) ")),
        _ => None,
    }
}

fn yes(question: &str) -> Result<bool> {
    ensure!(stdin().is_terminal(), "{question}\nNobody is here to answer: type ./run.sh database d1");
    eprint!("{question}");
    let mut answer = String::new();
    stdin().read_line(&mut answer)?;
    Ok(answer.trim().eq_ignore_ascii_case("y"))
}

/// Tries the key of this computer, and asks for one until it works.
fn key(c: &Config) -> Result<()> {
    let keys = Keys::load();
    loop {
        let place = plugins::d1(c, &keys);
        if !place.key.is_empty() {
            match D1::new(place)?.answers() {
                Ok(()) => return Ok(()),
                // a key in a variable would win over the one that is typed
                Err(e) if e.is::<WrongKey>() && std::env::var_os(variable("d1")).is_none() => println!("{e:#}\n"),
                Err(e) => return Err(e),
            }
        }
        ensure!(stdin().is_terminal(), "There is no key for the shared database yet: type ./run.sh database d1");
        println!("The studio needs a key for the shared database at Cloudflare. If somebody in the team gave you one, put it in below.\nThe owner of the account makes it, once for every person:\n\n  1. Open {KEYS_OF_D1}\n  2. It says \"D1\" and \"Edit\". Press \"Continue to summary\", then \"Create Token\".\n  3. Copy the key and put it in here. It is not shown, and stays on this computer.\n");
        let new = rpassword::prompt_password("Key: ")?;
        ensure!(!new.trim().is_empty(), "Without a key nothing was changed");
        // a slip of the hand is no reason to begin again
        if let Err(e) = keys.set("d1", new.trim()) {
            println!("{e:#}\n");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_could_lose_something_is_asked() {
        // the first computer brings its videos, and the next one gets them
        assert_eq!((doubt((0, 0), 59), doubt((11, 59), 0)), (None, None));
        assert!(doubt((0, 0), 0).unwrap().contains("open their studio first"));
        let two = doubt((11, 59), 3).unwrap();
        assert!(two.contains("There are 59") && two.contains("Its own 3"), "{two}");
    }

    #[test]
    fn a_file_for_trying_out_needs_no_key() {
        let d = std::env::temp_dir().join(format!("studio-ready-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("studio.toml"), "[plugins]\nledger = \"sqlite\"\n").unwrap();
        ready(&d).unwrap();
        assert!(!d.join("data").exists());
        assert!(database(&d, Some("sqlite")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
