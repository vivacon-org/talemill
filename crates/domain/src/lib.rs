//! Pure core of the studio: no files, no network, no graphics.
//! Everything outside talks to it through the traits in [`ports`].
pub mod acts;
pub mod catalog;
pub mod channel;
pub mod compile;
pub mod craft;
pub mod director;
pub mod earning;
pub mod edit;
pub mod improve;
pub mod kind;
pub mod length;
pub mod lint;
pub mod physics;
pub mod plan;
pub mod play;
pub mod ports;
pub mod repair;
pub mod review;
pub mod script;
pub mod sky;
pub mod stage;
pub mod storyboard;
pub mod style;
pub mod subtitle;
pub mod variety;
pub mod viewer;
