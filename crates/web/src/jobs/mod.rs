//! Work that takes a while: idea -> script -> voice -> video. Two hands do it: one
//! writes, one draws. So the next idea does not wait until a long video is drawn.
mod chapters;
mod desk;
mod make;
mod made;
mod order;
mod queue;
mod retell;
mod steps;
mod teaser;
mod worker;

pub use made::{IMPROVED, WARNINGS, made, measured, note_made};
pub use make::imagine;
pub use order::shots;
pub use queue::{Hand, Jobs, Work};
pub use retell::order as retell;
pub use teaser::{order as tease, with_the_film};
pub use worker::work;
