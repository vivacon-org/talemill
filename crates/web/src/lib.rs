//! The web app: a small server on this computer. It shows the pages of
//! crates/ui, answers their questions with the use cases of studio-app, and
//! makes videos one after the other in the background.
mod guard;
mod jobs;
mod pictures;
mod routes;
mod shelf;

pub use jobs::note_made;

use anyhow::{Context, Result, ensure};
use std::net::SocketAddr;
use std::sync::Arc;
use studio_app::Studio;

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
    let studio = Arc::new(studio);
    let server = Arc::new(Server { shelf: shelf::Shelf::new(&studio.root), jobs: jobs::Jobs::default(), studio, options });
    let worker = server.clone();
    for (name, hand) in [("writer", jobs::Hand::Writer), ("drawer", jobs::Hand::Drawer)] {
        let worker = worker.clone();
        std::thread::Builder::new().name(name.into()).spawn(move || jobs::work(&worker, hand))?;
    }
    let run = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build()?;
    run.block_on(async move {
        let socket = tokio::net::TcpListener::bind(listen).await.with_context(|| format!("the studio is probably open already: look at http://{listen} in the browser. If another program uses that address, choose a new one with --listen 127.0.0.1:4200"))?;
        println!("The studio is open: http://{}", socket.local_addr()?);
        println!("Stop it with Ctrl+C.");
        if server.options.open {
            let show = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
            drop(std::process::Command::new(show).arg(format!("http://{}", socket.local_addr()?)).spawn());
        }
        // open pages always have a question running, so do not wait for them
        tokio::select! {
            r = axum::serve(socket, routes::router(server.clone())) => r?,
            _ = tokio::signal::ctrl_c() => println!("\nThe studio is closed."),
        }
        for w in [server.studio.writer.as_ref(), server.studio.translator.as_ref()].into_iter().flatten() {
            w.stop();
        }
        Ok(())
    })
}
