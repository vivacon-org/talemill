//! The anime look: people with real proportions and flat shades with sharp edges, hair in
//! locks, painted skies and light. It shares the poses, the staging and the clothes of the script
//! with the paper theatre, but nothing of how that one draws.
pub mod air;
pub mod body;
pub mod film;
mod hall;
mod head;
mod ink;
pub mod places;
mod town;

/// People are this much larger on the stage than paper people: they are slim, so there is room.
pub const SIZE: f32 = 1.22;
