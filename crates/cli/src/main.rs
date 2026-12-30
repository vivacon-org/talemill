//! The command line: reads what was typed and calls the command.
mod args;
mod catalog;
mod clock;
mod commands;
mod hub;
mod keys;
mod logbook;
mod plugins;
mod proof;
mod settings;
mod setup;
mod standin;
mod voices;

use anyhow::{Context, Result};
use args::{Cli, Cmd};
use clap::Parser;
use commands::{channel, database, film, paint, plan, profile, story, vocab, watch};
use std::path::PathBuf;
use studio_app::Studio;
use studio_app::write::How;
use studio_domain::storyboard::Aspect;
use studio_domain::truth::Truth;

fn root() -> Result<PathBuf> {
    if let Ok(r) = std::env::var("STUDIO_ROOT") {
        return Ok(r.into());
    }
    let mut d = std::env::current_dir()?;
    loop {
        if d.join("packs").is_dir() && d.join("assets").is_dir() {
            return Ok(d);
        }
        if !d.pop() {
            return Ok(std::env::current_dir()?);
        }
    }
}

/// The studio as it is, also without a channel.
fn open() -> Result<Studio> {
    let root = root()?;
    database::ready(&root)?;
    plugins::studio(&root)
}

fn studio() -> Result<Studio> {
    let s = open()?;
    channel::begin(&s)?;
    Ok(s)
}

fn main() -> Result<()> {
    let cmd = Cli::parse().cmd;
    logbook::begin(&root()?, matches!(cmd, Cmd::Serve { .. }));
    match cmd {
        Cmd::Serve { listen, open } => studio_web::serve(studio()?, studio_web::Options { listen, open, password: std::env::var("STUDIO_PASSWORD").ok() }),
        Cmd::Setup { no_writer, painter, moves, vietnamese } => setup::run(&root()?, &setup::Wish { writer: !no_writer, painter, moves, vietnamese }),
        Cmd::Write { topic, spirit, channel, truth, calm, tension, rounds } => story::write(&studio()?, &topic, &spirit, &channel, &How { truth, calm, tension }, rounds),
        Cmd::Teaser { video, end } => story::teaser(&studio()?, &video, &end),
        Cmd::Stage { texts, kind } => story::stage(&studio()?, texts, &kind),
        Cmd::Bench { topic, writers, channel, out } => story::bench(&studio()?, topic, &writers, &channel, &out),
        Cmd::Lint { scripts } => plan::lint(&studio()?, scripts),
        Cmd::Improve { scripts, look } => plan::improve(&studio()?, scripts, look),
        Cmd::Check { scripts, fast: true } => plan::check(&studio()?, scripts),
        Cmd::Check { scripts, fast: false } => film::check(&studio()?, scripts),
        Cmd::Sheet { script, wide, every, at, from, to, cols, scale, style, out } => {
            let times = match at {
                Some(a) => plan::Times::At(a.split(',').map(|x| x.trim().parse().context("--at needs numbers")).collect::<Result<_>>()?),
                None => plan::Times::Every { every, from, to },
            };
            plan::sheet(&studio()?, plan::Sheet { script, aspect: if wide { Aspect::Wide } else { Aspect::Tall }, times, cols, scale, style, out })
        }
        Cmd::Build { scripts, tall, wide, draft } => film::build(&studio()?, scripts, tall, wide, draft),
        Cmd::Paint { scripts, tall, wide, describe, look, styles } => paint::paint(&studio()?, &paint::Wish { scripts, tall, wide, describe, look, styles }),
        Cmd::Package { scripts, out } => film::package(&studio()?, scripts, out.as_deref()),
        Cmd::Subtitles { scripts, to, video, out } => film::subtitles(&studio()?, scripts, &to, video, out.as_deref()),
        Cmd::Speed { script } => profile::speed(&studio()?, &script),
        Cmd::Profile { script, secs } => profile::profile(&studio()?, &script, secs),
        Cmd::Watch { scripts, prove: true } => watch::prove(&studio()?, scripts),
        Cmd::Watch { scripts, prove: false } => watch::watch(&studio()?, scripts),
        Cmd::Variety { channel } => channel::variety(&studio()?, channel.as_deref()),
        Cmd::Ideas { channel, invented } => channel::ideas(&studio()?, &channel, if invented { Truth::Invented } else { Truth::Only }),
        Cmd::Channels => channel::channels(&studio()?),
        Cmd::Learn { words, channel, invented, many, keep } => channel::learn(&studio()?, &words, &channel, if invented { Truth::Invented } else { Truth::Only }, many, keep),
        Cmd::Topics { channel } => channel::topics(&studio()?, channel.as_deref()),
        Cmd::Again { topic } => channel::again(&studio()?, topic),
        // without the examples: whoever brings channels wants those
        Cmd::Import { folders } => channel::import(&open()?, &folders),
        Cmd::Database { to } => database::database(&root()?, to.as_deref()),
        Cmd::Export { folder } => channel::export(&studio()?, &folder),
        Cmd::Move { video, to } => channel::give(&studio()?, &video, &to),
        Cmd::Retire { channel, why } => channel::retire(&studio()?, &channel, &why),
        Cmd::Vocab { filter } => vocab::list(&root()?, filter.as_deref()),
        Cmd::Test { only, accept } => {
            if !proof::run(&root()?, &only.join(" "), accept)? {
                std::process::exit(1);
            }
            Ok(())
        }
    }
}
