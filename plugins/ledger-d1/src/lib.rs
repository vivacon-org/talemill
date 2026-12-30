//! The database of a team at Cloudflare (D1). It is SQLite there as well, so ledger-sqlite does the
//! work: this only says where the truth is ([`Truth`]).
//!
//! A question to D1 takes about 0.2 seconds and a page has dozens, so every computer reads from a copy,
//! its own data/studio.db. What somebody writes goes to D1 first. There, triggers note every row that
//! changes in the table "changes"; one packet brings a computer all rows that it does not have yet.
//! Without the internet people can go on reading. The jobs and the choice of plug-ins are never sent:
//! they belong to one computer.
use anyhow::{Context, Result, anyhow, bail, ensure};
use studio_net::ureq;
use ledger_sqlite::{DONE, MIGRATIONS, Rows, Say, Sqlite, Truth, rows};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Every table that the team shares, parents before children, and what tells its rows apart.
const TABLES: [(&str, &[&str]); 10] = [
    ("channels", &["id"]),
    ("videos", &["id"]),
    ("subtitles", &["video_id", "language"]),
    ("notes", &["video_id", "name"]),
    ("topics", &["id"]),
    ("past_channels", &["id"]),
    ("records", &["what", "id"]),
    ("deeds", &["id"]),
    ("posts", &["id"]),
    ("numbers", &["post_id", "day"]),
];

/// Only D1 has it. A number is never given twice, so nobody misses a change.
const CHANGES: &str = "CREATE TABLE IF NOT EXISTS changes (n INTEGER PRIMARY KEY AUTOINCREMENT, tab TEXT NOT NULL, key TEXT NOT NULL) STRICT";

/// So many changes are remembered. A computer that missed more gets everything again.
const REMEMBERED: u32 = 20_000;

/// When nothing answers, the pages do not wait for it again so soon.
const PAUSE: Duration = Duration::from_secs(30);

/// Cloudflare takes 2 MB for one value.
const PIECE: usize = 1_000_000;

/// Where the database is, and the key to it.
#[derive(Clone, Default)]
pub struct Place {
    pub account: String,
    pub database: String,
    pub key: String,
    /// So many seconds may pass until a computer sees what another one wrote.
    pub every: u64,
}

/// Cloudflare does not accept the key; everything else that goes wrong is another error.
#[derive(Debug)]
pub struct WrongKey(String);

impl std::fmt::Display for WrongKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cloudflare does not accept the key for the database ({}). ./run.sh database d1 asks for a new one", self.0)
    }
}
impl std::error::Error for WrongKey {}

pub struct D1 {
    url: String,
    place: Place,
    agent: ureq::Agent,
    /// When it is time to look again; held during a question, so that the changes come in their order.
    next: Mutex<Instant>,
    /// Whether the last question had an answer.
    away: Mutex<bool>,
}

/// The studio's database, with "file" as the copy on this computer.
pub fn open(place: Place, file: &Path) -> Result<Sqlite> {
    Sqlite::copy_of(Box::new(D1::new(place)?), file)
}

/// Whether this file is a copy of this database already. It only looks.
pub fn is_copy(place: &Place, file: &Path) -> bool {
    let look = || Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?.query_row("SELECT 1 FROM far WHERE id = ?1", [&place.database], |_| Ok(()));
    look().is_ok()
}

impl D1 {
    pub fn new(place: Place) -> Result<Self> {
        let id = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        ensure!(id(&place.account) && id(&place.database), "studio.toml: [d1] needs the account and the database (docs/DATABASE.md)");
        let url = format!("https://api.cloudflare.com/client/v4/accounts/{}/d1/database/{}/raw", place.account, place.database);
        Self::at(url, place)
    }

    /// The same at another address, for the tests.
    pub fn at(url: String, place: Place) -> Result<Self> {
        ensure!(!place.key.is_empty(), "The database at Cloudflare needs its key: ./run.sh database d1 asks for it");
        let agent = studio_net::settings()
            .ip_family(studio_net::family())
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(8)))
            .timeout_global(Some(Duration::from_secs(60)))
            // a new connection costs more than the question
            .max_idle_age(Duration::from_secs(90))
            .build();
        Ok(Self { url, place, agent: agent.into(), next: Mutex::new(Instant::now()), away: Mutex::new(false) })
    }

    /// Whether the address and the key are right.
    pub fn answers(&self) -> Result<()> {
        self.packet(&[Say::new("SELECT 1", json!([]))]).map(|_| ())
    }

    /// How many channels and videos are there. Without tables there is nothing yet.
    pub fn holds(&self) -> Result<(u64, u64)> {
        match self.packet(&[Say::new("SELECT (SELECT count(*) FROM channels), (SELECT count(*) FROM videos WHERE removed_at IS NULL)", json!([]))]) {
            Err(e) if e.to_string().contains("no such table") => Ok((0, 0)),
            r => {
                let r = &r?[0][0];
                r[0].as_u64().zip(r[1].as_u64()).context("this is another database")
            }
        }
    }

    fn packet(&self, all: &[Say]) -> Result<Vec<Rows>> {
        let all: Vec<Value> = all.iter().map(|s| json!({ "sql": s.0, "params": s.1 })).collect();
        self.send(&json!({ "batch": all }))
    }

    /// One packet: Cloudflare does all of it or nothing.
    fn send(&self, body: &Value) -> Result<Vec<Rows>> {
        let mut tries = 0;
        let (status, text) = loop {
            tries += 1;
            let sent = self.agent.post(&self.url).header("Authorization", format!("Bearer {}", self.place.key)).send_json(body);
            // only what surely did not arrive is sent again: nothing may be done twice
            let again = match &sent {
                Ok(r) => r.status().as_u16() == 429,
                Err(ureq::Error::HostNotFound | ureq::Error::ConnectionFailed) => true,
                Err(ureq::Error::Timeout(t)) => matches!(t, ureq::Timeout::Resolve | ureq::Timeout::Connect),
                Err(ureq::Error::Io(e)) => e.kind() == std::io::ErrorKind::ConnectionRefused,
                Err(_) => false,
            };
            if again && tries < 3 {
                std::thread::sleep(Duration::from_secs(tries));
                continue;
            }
            let mut r = sent.map_err(|e| anyhow!("The database at Cloudflare cannot be reached: {e}. Is this computer online?"))?;
            break (r.status().as_u16(), r.body_mut().with_config().limit(200_000_000).read_to_string().context("the answer of Cloudflare broke off")?);
        };
        let v: Value = serde_json::from_str(&text).unwrap_or_default();
        if v["success"] != true {
            let why: Vec<&str> = v["errors"].as_array().into_iter().flatten().filter_map(|e| e["message"].as_str()).collect();
            let why = if why.is_empty() { format!("error {status}") } else { why.join("; ") };
            match status {
                401 | 403 => bail!(WrongKey(why)),
                404 => bail!("Cloudflare does not have this database ({why}): look at [d1] in studio.toml"),
                _ => bail!("the database at Cloudflare says: {why}"),
            }
        }
        let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
        Ok(list(&v["result"]).iter().map(|r| list(&r["results"]["rows"]).iter().map(list).collect()).collect())
    }

    /// Makes the tables and the triggers that are missing there.
    fn tables(&self) -> Result<()> {
        let triggers = "SELECT count(*) FROM sqlite_master WHERE type = 'trigger' AND name LIKE 'changed_%'";
        let r = self.packet(&[DONE, CHANGES, "SELECT name FROM d1_migrations ORDER BY id", triggers].map(|s| Say::new(s, json!([]))))?;
        let done: Vec<&str> = r[2].iter().filter_map(|r| r[0].as_str()).collect();
        if let Some(new) = done.iter().find(|d| !MIGRATIONS.iter().any(|m| m.0 == **d)) {
            bail!("somebody in the team has a newer version of the studio ({new}); get that version");
        }
        for (name, sql) in MIGRATIONS.iter().filter(|m| !done.contains(&m.0)) {
            log::info!("the database at Cloudflare gets new tables: {name}");
            self.send(&json!({ "sql": format!("{};\nINSERT INTO d1_migrations (name) VALUES ('{name}')", sql.trim_end().trim_end_matches(';')) })).context(*name)?;
        }
        if r[3][0][0] != TABLES.len() * 3 {
            let one = |(tab, keys): &(&str, &[&str])| {
                ["insert", "update", "delete"].map(|what| {
                    let row = if what == "delete" { "old" } else { "new" };
                    let key = keys.iter().map(|k| format!("{row}.{k}")).collect::<Vec<_>>().join(", ");
                    Say::new(format!("CREATE TRIGGER IF NOT EXISTS changed_{tab}_{what} AFTER {what} ON {tab} BEGIN INSERT INTO changes (tab, key) VALUES ('{tab}', json_array({key})); END"), json!([]))
                })
            };
            self.packet(&TABLES.iter().flat_map(one).collect::<Vec<_>>())?;
        }
        self.packet(&[Say::new("DELETE FROM changes WHERE n <= (SELECT max(n) FROM changes) - ?1", json!([REMEMBERED]))]).map(|_| ())
    }

    /// Sends "all", and the copy gets every row that it does not have yet, in the same packet.
    fn news(&self, copy: &Mutex<Connection>, all: &[Say]) -> Result<Vec<Rows>> {
        let (n, mut ask) = {
            let db = lock(copy);
            let n = self.known(&db)?.unwrap_or(0);
            // this order, so that the numbers fit the rows
            let mut ask = vec![Say::new("SELECT (SELECT min(n) FROM changes), (SELECT max(n) FROM changes)", json!([])), Say::new("SELECT DISTINCT tab, key FROM changes WHERE n > ?1", json!([n]))];
            for (tab, keys) in TABLES {
                let parts: Vec<String> = (0..keys.len()).map(|i| format!("key ->> {i}")).collect();
                let sql = format!("SELECT {} FROM {tab} WHERE ({}) IN (SELECT {} FROM changes WHERE n > ?1 AND tab = '{tab}')", columns(&db, tab)?.join(", "), keys.join(", "), parts.join(", "));
                ask.push(Say::new(sql, json!([n])));
            }
            (n, ask)
        };
        let both: Vec<Say> = all.iter().map(|s| Say(s.0.clone(), s.1.clone())).chain(ask.drain(..)).collect();
        let mut out = self.packet(&both)?;
        ensure!(out.len() == both.len(), "Cloudflare answered only a part of the questions");
        let news = out.split_off(all.len());
        let end = |i: usize| news[0][0][i].as_u64().unwrap_or(0);
        let taken = if end(1) < n || end(0) > n + 1 {
            // it missed too much, or somebody brought an older state back
            self.everything(copy)
        } else {
            self.take(copy, end(1), Some(&news[1]), &news[2..])
        };
        match taken {
            // what was written is written, and the next look brings it
            Err(e) if !all.is_empty() => log::warn!("The copy of the database is behind: {e:#}"),
            r => r?,
        }
        Ok(out)
    }

    /// The copy becomes exactly what is there.
    fn everything(&self, copy: &Mutex<Connection>) -> Result<()> {
        let mut ask = vec![Say::new("SELECT coalesce(max(n), 0) FROM changes", json!([]))];
        for (tab, _) in TABLES {
            ask.push(Say::new(format!("SELECT {} FROM {tab}", columns(&lock(copy), tab)?.join(", ")), json!([])));
        }
        let r = self.packet(&ask)?;
        ensure!(r.len() == ask.len(), "Cloudflare answered only a part of the questions");
        self.take(copy, r[0][0][0].as_u64().unwrap_or(0), None, &r[1..])
    }

    /// Puts rows into the copy. "gone": the rows that are different now, or not there any more; None = all.
    fn take(&self, copy: &Mutex<Connection>, n: u64, gone: Option<&Rows>, new: &[Rows]) -> Result<()> {
        if gone.is_some_and(|g| g.is_empty()) {
            return Ok(());
        }
        let mut db = lock(copy);
        // a row that is replaced must not take its children along
        db.execute_batch("PRAGMA foreign_keys = OFF")?;
        let done = (|| {
            let t = db.transaction()?;
            match gone {
                None => TABLES.iter().try_for_each(|(tab, _)| rows(&t, &Say::new(format!("DELETE FROM {tab}"), json!([]))).map(|_| ()))?,
                Some(all) => {
                    for r in all {
                        let (tab, keys) = TABLES.iter().find(|t| r[0] == t.0).context("a table that is not known here")?;
                        let is = keys.iter().enumerate().map(|(i, k)| format!("{k} = ?{}", i + 1)).collect::<Vec<_>>().join(" AND ");
                        rows(&t, &Say::new(format!("DELETE FROM {tab} WHERE {is}"), serde_json::from_str(r[1].as_str().unwrap_or_default())?))?;
                    }
                }
            }
            for ((tab, _), new) in TABLES.iter().zip(new) {
                let names = columns(&t, tab)?;
                let sql = format!("INSERT INTO {tab} ({}) VALUES ({})", names.join(", "), (1..=names.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", "));
                for r in new {
                    rows(&t, &Say(sql.clone(), r.clone())).with_context(|| tab.to_string())?;
                }
            }
            rows(&t, &Say::new("INSERT INTO far (id, n) VALUES (?1, ?2) ON CONFLICT (id) DO UPDATE SET n = excluded.n", json!([self.place.database, n])))?;
            Ok(t.commit()?)
        })();
        db.execute_batch("PRAGMA foreign_keys = ON")?;
        done
    }

    /// Up to which change the copy has everything; None = it never was a copy of this database.
    fn known(&self, db: &Connection) -> Result<Option<u64>> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS far (id TEXT PRIMARY KEY, n INTEGER NOT NULL) STRICT")?;
        Ok(rows(db, &Say::new("SELECT n FROM far WHERE id = ?1", json!([self.place.database])))?.first().and_then(|r| r[0].as_u64()))
    }

    /// Everything that is in the file goes to an empty database.
    fn give(&self, copy: &Mutex<Connection>) -> Result<()> {
        let mut all = vec![];
        {
            let db = lock(copy);
            for (tab, _) in TABLES {
                let names = columns(&db, tab)?;
                let cells: Vec<String> = (0..names.len()).map(|i| format!("value ->> {i}")).collect();
                let sql = format!("INSERT INTO {tab} ({}) SELECT {} FROM json_each(?1)", names.join(", "), cells.join(", "));
                let mut piece = String::new();
                for r in rows(&db, &Say::new(format!("SELECT {} FROM {tab}", names.join(", ")), json!([])))? {
                    let r = Value::from(r).to_string();
                    if !piece.is_empty() && piece.len() + r.len() > PIECE {
                        all.push(Say::new(sql.clone(), json!([format!("[{piece}]")])));
                        piece.clear();
                    }
                    piece = if piece.is_empty() { r } else { format!("{piece},{r}") };
                }
                if !piece.is_empty() {
                    all.push(Say::new(sql, json!([format!("[{piece}]")])));
                }
            }
        }
        self.packet(&all).map(|_| ())
    }

    /// The first time that this file belongs to this database.
    fn move_in(&self, copy: &Mutex<Connection>, file: &Path) -> Result<()> {
        let some = |tab: &str| Say::new(format!("SELECT count(*) FROM {tab}"), json!([]));
        let count = |r: &[Rows]| r.iter().map(|r| r[0][0].as_u64().unwrap_or(0)).sum::<u64>();
        let all = TABLES.map(|t| some(t.0));
        let mine = count(&all.iter().map(|s| rows(&lock(copy), s)).collect::<Result<Vec<_>>>()?);
        let theirs = count(&self.packet(&all)?);
        if mine > 0 {
            // whatever happens now, nothing is lost
            let old = (1..).map(|n| file.with_extension(format!("before-d1-{n}.db"))).find(|f| !f.exists()).context("no name for a copy")?;
            lock(copy).execute("VACUUM INTO ?1", [old.to_str().context("the name of the folder")?])?;
            if theirs > 0 {
                log::warn!("There was a database at Cloudflare already, and this computer uses that one now. What was here is in {}", old.display());
            } else {
                log::info!("the database as it was on this computer is in {}", old.display());
                self.give(copy).context("the database could not be moved to Cloudflare; nothing changed")?;
                log::info!("{mine} rows went to the database at Cloudflare");
            }
        }
        self.everything(copy)
    }
}

fn lock(copy: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    copy.lock().unwrap_or_else(|e| e.into_inner())
}

fn columns(db: &Connection, tab: &str) -> Result<Vec<String>> {
    Ok(rows(db, &Say::new("SELECT name FROM pragma_table_info(?1) ORDER BY cid", json!([tab])))?.iter().filter_map(|r| r[0].as_str().map(String::from)).collect())
}

impl Truth for D1 {
    fn begin(&self, copy: &Mutex<Connection>, file: &Path) -> Result<()> {
        let new = self.known(&lock(copy))?.is_none();
        match self.tables() {
            // it was here before, so there is something to read
            Err(e) if !new => {
                log::warn!("The studio opens with the copy on this computer. {e:#}");
                *self.away.lock().unwrap_or_else(|e| e.into_inner()) = true;
                *self.next.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now() + PAUSE;
                return Ok(());
            }
            r => r?,
        }
        if new { self.move_in(copy, file) } else { self.news(copy, &[]).map(|_| ()) }
    }

    fn write(&self, copy: &Mutex<Connection>, all: &[Say]) -> Result<Vec<Rows>> {
        let mut next = self.next.lock().unwrap_or_else(|e| e.into_inner());
        let out = self.news(copy, all)?;
        *next = Instant::now() + Duration::from_secs(self.place.every);
        Ok(out)
    }

    fn look(&self, copy: &Mutex<Connection>) {
        let mut next = self.next.lock().unwrap_or_else(|e| e.into_inner());
        if Instant::now() < *next {
            return;
        }
        let r = self.news(copy, &[]);
        *next = Instant::now() + if r.is_ok() { Duration::from_secs(self.place.every) } else { PAUSE };
        let was = std::mem::replace(&mut *self.away.lock().unwrap_or_else(|e| e.into_inner()), r.is_err());
        match r {
            Err(e) if !was => log::warn!("The pages show the copy on this computer, and nothing can be saved. {e:#}"),
            Ok(_) if was => log::info!("the database at Cloudflare answers again"),
            _ => {}
        }
    }
}
