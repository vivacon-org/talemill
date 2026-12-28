//! What things are made of.
pub use crate::gpu::Stuff;

pub const WOOD: u32 = 1;
pub const PARQUET: u32 = 2;
pub const PLASTER: u32 = 3;
pub const PLAID: u32 = 4;
pub const WEAVE: u32 = 5;
pub const TILES: u32 = 6;
pub const BRICK: u32 = 7;
pub const STONE: u32 = 8;
pub const EARTH: u32 = 9;
pub const STRIPES: u32 = 10;
const PRINT: u32 = 11;
pub const MANY: u32 = 12;
pub const BRUSHED: u32 = 13;
pub const MARBLE: u32 = 14;
pub const CHECKER: u32 = 15;
pub const RUG: u32 = 16;
const SHADE: u32 = 17;
pub const PANES: u32 = 18;
pub const SPOTS: u32 = 19;
pub const SHINGLES: u32 = 20;
pub const FUR: u32 = 21;
pub const RIBS: u32 = 22;
pub const PLANKS: u32 = 23;
pub const SKIN: u32 = 24;
pub const KNIT: u32 = 25;

fn parts(c: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0)
}
/// Darker, but still as colourful.
pub fn deep(c: u32, k: f32) -> u32 {
    studio_art::gfx::mix(c, 0x1a0f14, k)
}
pub fn pale(c: u32, k: f32) -> u32 {
    studio_art::gfx::mix(c, 0xffffff, k)
}

fn plain(c: u32, rough: f32, gloss: f32, soft: f32) -> Stuff {
    let [r, g, b] = parts(c);
    Stuff { base: [r, g, b, 0.0], other: [r, g, b, 1.0], p: [rough, gloss, soft, 0.0], q: [0.0; 4] }
}
/// Matte plastic that lets a little light in: the skin of all toys.
pub fn plastic(c: u32) -> Stuff {
    plain(c, 0.4, 1.0, 0.62).like(SKIN, pale(c, 0.12), 1.6, 0.35, 0.22)
}
/// Hard and shiny: eyes, buttons.
pub fn bead(c: u32) -> Stuff {
    plain(c, 0.09, 1.7, 0.0)
}
pub fn paint(c: u32) -> Stuff {
    plain(c, 0.6, 0.7, 0.0)
}
/// Thick soft cloth for clothes.
pub fn cloth(c: u32) -> Stuff {
    let mut s = plain(c, 0.86, 0.35, 0.34).like(WEAVE, pale(c, 0.16), 1.3, 0.5, 0.8);
    s.q[2] = 0.8;
    s
}
/// The same cloth knitted around a body: its columns run from top to bottom everywhere.
pub fn knit(c: u32) -> Stuff {
    let mut s = cloth(c);
    s.q[0] = KNIT as f32;
    s
}
pub fn hair(c: u32) -> Stuff {
    let mut s = plain(c, 0.55, 0.8, 0.3).like(FUR, pale(c, 0.22), 0.9, 0.7, 1.2);
    s.q[2] = 0.4;
    s
}
pub fn metal(c: u32) -> Stuff {
    let mut s = plain(c, 0.32, 1.0, 0.0);
    s.q[3] = 0.85;
    s
}
/// Shines by itself.
pub fn glow(c: u32, strength: f32) -> Stuff {
    let mut s = plain(c, 0.7, 0.2, 0.0);
    s.p[3] = strength;
    s
}
/// A lamp shade, bright in the middle; high = half its height.
pub fn shade(c: u32, edge: u32, strength: f32, high: f32) -> Stuff {
    let mut s = glow(c, strength).like(SHADE, edge, 1.0 / high.max(0.01), 0.8, 0.4);
    s.q[2] = 0.3;
    s
}
/// The colours of a relief.
pub fn print() -> Stuff {
    let mut s = plain(0xffffff, 0.42, 1.0, 0.45);
    s.q[0] = PRINT as f32;
    s
}

/// For the drawn look: one clear colour, light and shadow come from the shader.
pub fn drawn(c: u32) -> Stuff {
    plain(c, 0.85, 0.0, 0.0)
}
/// The same, but no lamp changes it: eyes and what else is drawn on a face.
pub fn inked(c: u32) -> Stuff {
    let mut s = drawn(c);
    s.q[3] = 2.0;
    s
}
/// Hair with a ring of light.
pub fn strand(c: u32) -> Stuff {
    plain(c, 0.6, 3.0, 0.0)
}

impl Stuff {
    /// Without the fine patterns of cloth, skin and fur, which a drawing does not have.
    pub fn smooth(mut self) -> Self {
        if [SKIN, WEAVE, KNIT, FUR].contains(&(self.q[0] as u32)) {
            (self.q[0], self.q[1]) = (0.0, 0.0);
        }
        self
    }
    /// With a pattern: second colour, how fine, how strong, how bumpy.
    pub fn like(mut self, pattern: u32, other: u32, fine: f32, strong: f32, bumps: f32) -> Self {
        let [r, g, b] = parts(other);
        self.other = [r, g, b, fine];
        self.base[3] = strong;
        self.q[0] = pattern as f32;
        self.q[1] = bumps;
        self
    }
    pub fn rough(mut self, r: f32) -> Self {
        self.p[0] = r;
        self
    }
    pub fn gloss(mut self, g: f32) -> Self {
        self.p[1] = g;
        self
    }
    pub fn soft(mut self, s: f32) -> Self {
        self.p[2] = s;
        self
    }
    pub fn shines(mut self, g: f32) -> Self {
        self.p[3] = g;
        self
    }
    pub fn fuzzy(mut self, f: f32) -> Self {
        self.q[2] = f;
        self
    }
}

pub fn wood(c: u32, dark: u32) -> Stuff {
    plain(c, 0.42, 0.9, 0.0).like(WOOD, dark, 0.8, 0.75, 0.5)
}
