//! How a video looks. A style is only data (packs/styles/*.toml), so a new look
//! needs no code: the art crate reads these values while it draws.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Style {
    pub id: String,
    pub name: String,
    /// One sentence for the person who chooses.
    pub about: String,
    /// What it is good for: "history", "how things work", ...
    pub good_for: String,
    /// How the app groups it: "anime", "3d", "documentary", or "" for a drawing on paper.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub family: String,
    /// Which engine draws it: "" is the flat one, "3d" the one for the graphics chip (crates/art3d),
    /// "paint" the one that films pictures of a painter (crates/paint).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub engine: String,
    /// For "paint": how the painter paints, in words for it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub brush: String,
    /// For "paint": how its pictures become a film: "anime" (they fill the screen and are cut
    /// fast) or "comic" (they are panels, and the camera travels over the page).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub staging: String,
    /// For "paint": in so many shots of a film people really move, in drawings that are all painted; the
    /// shots with the most action come first. Each takes ten to twenty minutes. 0 = none.
    #[serde(skip_serializing_if = "none")]
    pub moves: u32,

    // ---- lines ----
    /// Colour of outlines, eyes and writing.
    pub ink: String,
    /// Thickness of outlines: 1 is normal, 0 is none.
    pub outline: f32,
    /// 0 = outlines in ink, 1 = outlines in a darker shade of the shape itself.
    pub own_outline: f32,
    /// How unsteady the hand is, in pixels.
    pub wobble: f32,
    /// How often lines are drawn again per second ("boiling" lines).
    pub boil: f32,

    // ---- colour ----
    /// How much of its colour a shape keeps; the rest is paper. 1 = solid.
    pub fill: f32,
    pub paper: String,
    pub saturation: f32,
    /// Above 1 is brighter, below 1 darker.
    pub light: f32,
    /// Pulls everything towards one colour, by "tint_strength".
    pub tint: String,
    pub tint_strength: f32,
    /// How strong glows and night light are.
    pub glow: f32,

    // ---- cut-out look ----
    /// Width of the paper edge around things; 0 = none.
    pub edge: f32,
    pub edge_color: String,
    pub shadow: f32,

    // ---- the whole picture ----
    pub grain: f32,
    pub vignette: f32,
    /// How near the camera comes to people, 0..1; only the drawn look of the 3D engine asks for it.
    pub close: f32,
    /// Size of one picture point; 0 or 1 = off.
    pub pixel: u32,
    /// What the picture points are: "" (flat squares), "lamp" (a stadium screen),
    /// "brick" (toy bricks), "knit" (wool), "mosaic" (stones) or "glass" (a
    /// church window; "pixel" is then the size of a pane).
    pub cell: String,
    /// Print dots, 0-1.
    pub dots: f32,
    /// Old film: scratches, dust and flicker, 0-1.
    pub film: f32,
    /// Old video tape: running colours, lines and noise, 0-1.
    pub tape: f32,
    /// How far the printed colours miss one another, in pixels.
    pub misprint: f32,
    /// Squared paper behind everything, 0-1.
    pub grid: f32,

    // ---- what it is made of ----
    /// "flat", "clay" (soft and round), "neon" (light tubes), "water" (water
    /// colour) or "hatch" (engraving: shades made of lines).
    pub medium: String,
    /// How strong the medium shows, 0-1.
    pub strength: f32,
    /// Two colours, dark and light: everything is drawn in tones between them.
    pub tones: Vec<String>,
    /// With "tones": things near this colour keep it.
    pub keep: String,
    /// How strong a colour must be to be kept: 0.5 only bright things, 0.2 skin too.
    pub keep_from: f32,
    /// People and things are dark shapes in front of the light, 0-1.
    pub silhouette: f32,

    // ---- movement ----
    /// How many poses per second people and animals have.
    pub poses: f32,
    /// "cutout", "stick" or "chibi" (big head, small body).
    pub figure: String,
    /// How things come and move: "pop", "draw" (a hand draws them), "puppet"
    /// (on sticks, from below), "squash" (soft and springy), "flicker" or "calm".
    pub motion: String,
    /// Scene changes to choose from: slide, tear, whip, iris, cut.
    pub cuts: Vec<String>,

    // ---- writing ----
    /// Fonts: big titles, captions, and handwriting on notes.
    pub title_font: String,
    pub caption_font: String,
    pub hand_font: String,
    pub caption: String,
    pub caption_now: String,
    pub caption_edge: String,
    /// "outline", "box" or "plain".
    pub caption_look: String,
    pub caption_size: f32,
}

fn none(n: &u32) -> bool {
    *n == 0
}

impl Default for Style {
    fn default() -> Self {
        Self {
            id: "sticker".into(),
            name: "Paper stickers".into(),
            about: "Cut-out paper people with a white edge.".into(),
            good_for: "funny history".into(),
            family: String::new(),
            engine: String::new(),
            brush: String::new(),
            staging: String::new(),
            moves: 0,
            ink: "2b2126".into(),
            outline: 1.0,
            own_outline: 0.0,
            wobble: 0.0,
            boil: 0.0,
            fill: 1.0,
            paper: "fdf6e6".into(),
            saturation: 1.0,
            light: 1.0,
            tint: "c8a06a".into(),
            tint_strength: 0.0,
            glow: 1.0,
            edge: 1.0,
            edge_color: "fdf6e6".into(),
            shadow: 1.0,
            grain: 1.0,
            vignette: 1.0,
            close: 1.0,
            pixel: 0,
            cell: String::new(),
            dots: 0.0,
            film: 0.0,
            tape: 0.0,
            misprint: 0.0,
            grid: 0.0,
            medium: "flat".into(),
            strength: 1.0,
            tones: vec![],
            keep: String::new(),
            keep_from: 0.52,
            silhouette: 0.0,
            poses: 15.0,
            figure: "cutout".into(),
            motion: "pop".into(),
            cuts: ["slide", "tear", "whip", "iris"].map(String::from).to_vec(),
            title_font: "title".into(),
            caption_font: "title".into(),
            hand_font: "hand".into(),
            caption: "fdf6e6".into(),
            caption_now: "ffc93c".into(),
            caption_edge: "2b2126".into(),
            caption_look: "outline".into(),
            caption_size: 1.0,
        }
    }
}
