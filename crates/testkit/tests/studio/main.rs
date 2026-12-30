//! The whole way of a video, without any AI: idea, facts, draft, checks, script, pictures,
//! files. One program, so that everything shares one art engine.
mod album;
mod archive;
mod files;
mod film;
mod hook;
mod idea;
mod kit;
mod languages;
mod learn;
mod library;
mod long;
mod painted;
mod retell;
mod scripts;
mod tales;
mod trash;

use studio_testkit::Kit;
use studio_testkit::writer::ScriptedWriter;

/// A narration in which everything is true and everything has the right length.
const GOOD: &str = include_str!("../../../../tests/scripts/emu-war.txt");
/// Two articles that know this story.
const ARTICLES: &[&str] = &["Emu War", "Emu"];
/// Not the name of an article, so it has to be looked for.
const IDEA: &str = "the war Australia lost to birds";

fn studio(w: ScriptedWriter) -> Kit {
    Kit::written_by(w).unwrap()
}

fn good() -> ScriptedWriter {
    ScriptedWriter::good(ARTICLES, GOOD)
}
