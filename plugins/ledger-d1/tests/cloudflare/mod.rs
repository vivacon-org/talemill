//! A small Cloudflare: it takes packets of statements like D1 does, with its peculiar sides that were
//! measured on 2026-12-28: every number arrives as one with a point, a packet is done completely or not
//! at all, a mistake is an answer with the status 400, and "sql" may have several statements only without values.
use rusqlite::Connection;
use rusqlite::types::{Value as Cell, ValueRef};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

pub const KEY: &str = "a-key-for-the-tests";

#[derive(Clone)]
pub struct Cloudflare {
    pub url: String,
    pub db: Arc<Mutex<Connection>>,
    pub packets: Arc<AtomicUsize>,
    /// Nobody can reach it.
    pub gone: Arc<AtomicBool>,
}

impl Cloudflare {
    pub fn new() -> Self {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        let c = Self { url: format!("http://{}/raw", door.local_addr().unwrap()), db: Arc::new(Mutex::new(db)), packets: Arc::default(), gone: Arc::default() };
        let me = c.clone();
        std::thread::spawn(move || {
            for s in door.incoming().flatten() {
                let me = me.clone();
                std::thread::spawn(move || me.talk(s));
            }
        });
        c
    }

    fn talk(&self, mut s: TcpStream) -> Option<()> {
        let mut r = BufReader::new(s.try_clone().ok()?);
        loop {
            let (mut long, mut key) = (0, false);
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).ok()? == 0 {
                    return None;
                }
                let low = line.to_lowercase();
                if let Some(n) = low.strip_prefix("content-length:") {
                    long = n.trim().parse().ok()?;
                }
                key |= line.trim().ends_with(&format!("Bearer {KEY}"));
                if line.trim().is_empty() {
                    break;
                }
            }
            let mut body = vec![0; long];
            r.read_exact(&mut body).ok()?;
            if self.gone.load(SeqCst) {
                return None;
            }
            self.packets.fetch_add(1, SeqCst);
            let done = if key { self.packet(&serde_json::from_slice(&body).ok()?).map_err(|e| (400, format!("{e}: SQLITE_ERROR"))) } else { Err((401, "Authentication error".into())) };
            let (status, v) = match done {
                Ok(r) => (200, json!({ "success": true, "errors": [], "messages": [], "result": r })),
                Err((s, e)) => (s, json!({ "success": false, "errors": [{ "code": 7500, "message": e }], "messages": [], "result": [] })),
            };
            let v = v.to_string();
            write!(s, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{v}", v.len()).ok()?;
        }
    }

    fn packet(&self, body: &Value) -> rusqlite::Result<Vec<Value>> {
        let mut db = self.db.lock().unwrap();
        let t = db.transaction()?;
        let mut out = vec![];
        if let Some(sql) = body["sql"].as_str() {
            t.execute_batch(sql)?;
        }
        for q in body["batch"].as_array().into_iter().flatten() {
            let mut s = t.prepare(q["sql"].as_str().unwrap())?;
            let with = q["params"].as_array().unwrap().iter().map(|v| match v {
                Value::Null => Cell::Null,
                Value::Number(n) => Cell::Real(n.as_f64().unwrap()),
                Value::String(s) => Cell::Text(s.clone()),
                v => Cell::Text(v.to_string()),
            });
            let names: Vec<String> = s.column_names().map(String::from).collect();
            let (mut found, mut rows) = (s.query(rusqlite::params_from_iter(with))?, vec![]);
            while let Some(r) = found.next()? {
                rows.push(Value::from_iter((0..names.len()).map(|i| match r.get_ref(i).unwrap() {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(n) => n.into(),
                    // JSON has only one kind of number
                    ValueRef::Real(x) if x.fract() == 0.0 => (x as i64).into(),
                    ValueRef::Real(x) => x.into(),
                    ValueRef::Text(t) | ValueRef::Blob(t) => String::from_utf8_lossy(t).into(),
                })));
            }
            out.push(json!({ "success": true, "results": { "columns": names, "rows": rows }, "meta": {} }));
        }
        t.commit()?;
        Ok(out)
    }
}
