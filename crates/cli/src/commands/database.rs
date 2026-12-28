//! Where the database is, and moving it: a file on this computer, or Cloudflare D1 for a team
//! (docs/DATABASE.md). The studio is closed meanwhile.
use crate::hub::{KEYS_OF_D1, variable};
use crate::keys::Keys;
use crate::{plugins, settings};
use anyhow::{Result, bail, ensure};
use ledger_d1::WrongKey;
use std::fs::File;
use std::io::{IsTerminal, stdin};
use std::path::Path;
use std::process::Command;
use studio_domain::ports::Library;

const VIDEOS: &str = "SELECT count(*) FROM videos WHERE removed_at IS NULL";

pub fn database(root: &Path, to: Option<&str>) -> Result<()> {
    let c = settings::read(root)?;
    let now = c.plugins.ledger.as_str();
    let Some(to) = to else {
        println!("{}", if now == "d1" { "The database is at Cloudflare (D1), and this computer has a copy of it." } else { "The database is a file on this computer." });
        let db = plugins::database(root, &c)?;
        println!("{} channels, {} videos, {} topics.", db.channels()?.len(), db.ask(VIDEOS)?[0][0], db.topics("")?.len());
        return Ok(());
    };
    ensure!(matches!(to, "d1" | "sqlite"), "'{to}' is not known: d1 (at Cloudflare, for several computers) or sqlite (a file on this computer)");
    std::fs::create_dir_all(root.join("data"))?;
    let lock = File::create(root.join("data/open.lock"))?;
    ensure!(lock.try_lock().is_ok(), "The studio is open. Close it first: Ctrl+C in its window");
    if to == "d1" {
        key(&c)?;
        if now != "d1" && !may_replace(root, &c)? {
            println!("Nothing was changed.");
            return Ok(());
        }
    } else if now == "d1" {
        // the copy gets the last news, and is the database from then on
        plugins::database(root, &c)?;
    }
    settings::write(root, "plugins", "ledger", to)?;
    // opening it moves everything; if that fails, all is as before
    let db = plugins::database(root, &settings::read(root)?).and_then(|db| Ok((db.channels()?.len(), db.ask(VIDEOS)?[0][0].clone(), db.topics("")?.len())));
    match db {
        Ok((channels, videos, topics)) => println!("{} {channels} channels, {videos} videos, {topics} topics. Open the studio again: ./run.sh", if to == "d1" { "The database is at Cloudflare now:" } else { "The database is a file on this computer now:" }),
        Err(e) => {
            settings::write(root, "plugins", "ledger", now)?;
            bail!("{e:#}. Nothing was changed: the database is where it was");
        }
    }
    Ok(())
}

/// Two databases are never mixed: with one at Cloudflare already, that of this computer is put aside.
fn may_replace(root: &Path, c: &settings::Config) -> Result<bool> {
    // without tables there is nothing yet
    let there = ledger_d1::D1::new(plugins::d1(c, &Keys::load()))?.videos().unwrap_or(0);
    let here = plugins::database(root, c)?.ask(VIDEOS)?[0][0].as_u64().unwrap_or(0);
    if there == 0 || here == 0 {
        return Ok(true);
    }
    eprint!("There are {there} videos at Cloudflare already, and this computer will show those. Its own {here} are not added: they are kept in a file beside the database. Go on? (y/n) ");
    let mut answer = String::new();
    stdin().read_line(&mut answer)?;
    Ok(answer.trim().eq_ignore_ascii_case("y"))
}

/// Tries the key of this computer, and asks for one until it works.
fn key(c: &settings::Config) -> Result<()> {
    let keys = Keys::load();
    loop {
        let place = plugins::d1(c, &keys);
        if !place.key.is_empty() {
            match ledger_d1::D1::new(place)?.answers() {
                Ok(()) => return Ok(()),
                // a key in a variable would win over the one that is typed
                Err(e) if e.is::<WrongKey>() && std::env::var_os(variable("d1")).is_none() => println!("{e:#}\n"),
                Err(e) => return Err(e),
            }
        }
        ensure!(stdin().is_terminal(), "There is no key for the database yet");
        println!("The studio needs a key that may use your databases at Cloudflare, and nothing else:\n\n  1. Open {KEYS_OF_D1}\n  2. It says \"D1\" and \"Edit\". Press \"Continue to summary\", then \"Create Token\".\n  3. Copy the key and put it in here. It is not shown, and stays on this computer.\n");
        let new = hidden("Key: ")?;
        ensure!(!new.is_empty(), "Without a key nothing was changed");
        keys.set("d1", &new)?;
    }
}

/// A line that nobody sees.
fn hidden(ask: &str) -> Result<String> {
    let echo = |how: &str| drop(Command::new("stty").arg(how).status());
    eprint!("{ask}");
    echo("-echo");
    let mut line = String::new();
    let read = stdin().read_line(&mut line);
    echo("echo");
    eprintln!();
    read?;
    Ok(line.trim().into())
}
