//! The second drawing engine: soft toys in warm rooms, drawn by the graphics chip.
//! A storyboard becomes a list of round shapes (build), and shaders in src/shader light it.
pub mod acting;
pub mod beasts;
mod both;
pub mod build;
pub mod camera;
pub mod crowd;
pub mod cuts;
pub mod dress;
pub mod face;
pub mod gpu;
pub mod hats;
pub mod hero;
pub mod hero_face;
pub mod hero_hair;
pub mod parts;
pub mod parts_out;
pub mod places;
pub mod pose;
pub mod relief;
pub mod stuff;
pub mod things;
pub mod toy;
pub use both::Both;
