//! The web app: a small server on this computer. It shows the pages of
//! crates/ui, answers their questions with the use cases of studio-app, and
//! makes videos one after the other in the background.
mod guard;
mod history;
mod jobs;
mod pictures;
mod quiet;
mod routes;
mod shelf;
mod trail;

pub use jobs::note_made;

use anyhow::{Context, Result, ensure};
use std::fs::File;
use std::net::SocketAddr;
use std::sync::Arc;
use studio_app::Studio;

/// What the page says when there is no better reason.
const BROKE: &str = "something in the studio broke; the log in data/logs shows what";

pub struct Options {
    pub listen: SocketAddr,
    /// Needed as soon as other computers can reach the server.
    pub password: Option<String>,
    /// Show the studio in the browser of this computer.
    pub open: bool,
}

pub struct Server {
    pub studio: Arc<Studio>,
    pub shelf: shelf::Shelf,
    pub jobs: jobs::Jobs,
    pub options: Options,
    quiet: quiet::Quiet,
    /// Held as long as the studio is open.
    _only: Option<File>,
}

/// The list of jobs belongs to one studio. A second one in the same folder, at another address,
/// would do the same work twice, so it only has a list of its own that nobody remembers.
fn jobs(studio: &Studio) -> Result<(jobs::Jobs, Option<File>)> {
    let Some(ledger) = studio.ledger.clone() else { return Ok(Default::default()) };
    let dir = studio.root.join("data");
    std::fs::create_dir_all(&dir)?;
    let lock = File::create(dir.join("open.lock"))?;
    if lock.try_lock().is_err() {
        log::warn!("another studio is open in this folder; the jobs of this one are not remembered");
        return Ok(Default::default());
    }
    Ok((jobs::Jobs::open(ledger)?, Some(lock)))
}

pub fn serve(studio: Studio, options: Options) -> Result<()> {
    ensure!(
        options.listen.ip().is_loopback() || options.password.as_ref().is_some_and(|p| p.len() >= 8),
        "other computers could open the studio at {}: set STUDIO_PASSWORD (8 characters or more) first",
        options.listen
    );
    let ui = studio.root.join("crates/ui/dist/index.html");
    ensure!(ui.exists(), "the web pages are not built yet: run ./run.sh ui");
    let listen = options.listen;
    // before the work begins: a studio that cannot open must not touch the jobs of the one that is
    let socket = std::net::TcpListener::bind(listen).with_context(|| format!("the studio is probably open already: look at http://{listen} in the browser. If another program uses that address, choose a new one with --listen 127.0.0.1:4200"))?;
    socket.set_nonblocking(true)?;
    let (jobs, _only) = jobs(&studio)?;
    let studio = Arc::new(studio);
    let server = Arc::new(Server { shelf: shelf::Shelf::new(&studio.root), jobs, studio, options, quiet: Default::default(), _only });
    let worker = server.clone();
    for (name, hand) in [("writer", jobs::Hand::Writer), ("drawer", jobs::Hand::Drawer)] {
        let worker = worker.clone();
        std::thread::Builder::new().name(name.into()).spawn(move || jobs::work(&worker, hand))?;
    }
    std::thread::Builder::new().name("quiet".into()).spawn(move || quiet::watch(&worker))?;
    let run = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build()?;
    run.block_on(async move {
        let socket = tokio::net::TcpListener::from_std(socket)?;
        println!("The studio is open: http://{}", socket.local_addr()?);
        println!("Stop it with Ctrl+C. What it does is written into data/logs; ./run.sh log shows it.\n");
        let [writer, translator] = [server.studio.writer.as_ref(), server.studio.translator.as_ref()].map(|w| w.map_or("nobody".to_string(), |w| w.name().to_string()));
        log::info!("the studio opens at http://{}; writer: {writer}, subtitles: {translator}", socket.local_addr()?);
        for j in server.jobs.all().iter().filter(|j| !j.over) {
            log::info!("job {}: \"{}\" was not finished the last time and goes on", j.id, j.title);
        }
        if server.options.open {
            let show = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
            drop(std::process::Command::new(show).arg(format!("http://{}", socket.local_addr()?)).spawn());
        }
        // open pages always have a question running, so do not wait for them
        tokio::select! {
            r = axum::serve(socket, routes::router(server.clone())) => r?,
            _ = tokio::signal::ctrl_c() => println!("\nThe studio is closed."),
        }
        log::info!("the studio closes");
        for w in [server.studio.writer.as_ref(), server.studio.translator.as_ref()].into_iter().flatten() {
            w.stop();
        }
        Ok(())
    })
}
