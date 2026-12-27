//! Props and icons: the drawing of the flat engine becomes a thick, soft piece of plastic (relief.rs).
use crate::build::{Build, turn, v};
use crate::relief::Relief;
use crate::stuff::print;
use anyhow::Result;
use glam::Affine3A;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::{Arc, RwLock};
use studio_art::pack::Pack;
use studio_art::stage::State;
use studio_art::widgets;
use studio_domain::ports::Artist;
use studio_domain::script::Args;
use studio_domain::style::Style;

/// Free space around a drawing made by "portrait".
const ROOM: f32 = 24.0;
/// Each needs 1.7 MB.
const KEPT: usize = 96;
/// These say where a thing is, not how it looks.
const PLACE: [&str; 25] = ["bob", "at", "in", "s", "rot", "dx", "dy", "z", "on", "to", "dur", "arc", "only", "shake", "spin", "float", "pulse", "hop", "wob", "flip", "noflip", "fromr", "froml", "shadow", "noshadow"];

pub struct Things {
    pack: Pack,
    /// Where a hand holds a prop, for those that are not held in the middle.
    grips: HashMap<String, (f32, f32)>,
    made: RwLock<HashMap<u64, Option<Arc<Relief>>>>,
}

impl Things {
    pub fn load(root: &Path) -> Result<Self> {
        Ok(Self { pack: Pack::load(&root.join("packs"), &root.join("assets"))?, grips: grips(&root.join("packs")), made: RwLock::default() })
    }

    /// Forgets the shapes that it made.
    pub fn clear(&self) {
        if let Ok(mut m) = self.made.write() {
            m.clear();
        }
    }

    /// Left, top, right, bottom around the place where it stands.
    fn bounds(&self, kind: &str) -> Option<[f32; 4]> {
        if widgets::THINGS.contains(&kind) {
            return Some([-300.0, -300.0, 340.0, 20.0]);
        }
        self.pack.get(kind).map(|p| [-p.w / 2.0, -p.h, p.w / 2.0, 0.0])
    }
    /// Half its width, and its height.
    pub fn size(&self, kind: &str) -> Option<(f32, f32)> {
        self.bounds(kind).map(|b| ((b[2] - b[0]) / 2.0, -b[1]))
    }

    fn relief(&self, artist: &dyn Artist, style: &Style, kind: &str, args: &Args) -> Option<Arc<Relief>> {
        let looks: Args = args.iter().filter(|(k, _)| !PLACE.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        let mut h = DefaultHasher::new();
        (kind, &looks, &style.id).hash(&mut h);
        let key = h.finish();
        if let Some(r) = self.made.read().ok().and_then(|m| m.get(&key).cloned()) {
            return r;
        }
        let made = artist.portrait(kind, &looks, style, 512).and_then(|png| Relief::from_png(kind, &png)).ok().map(Arc::new);
        if let Ok(mut m) = self.made.write() {
            if m.len() >= KEPT {
                m.clear();
            }
            m.insert(key, made.clone());
        }
        made
    }

    /// Stands on its place; "away" turns it a little, so that its side can be seen.
    pub fn stand(&self, b: &mut Build, artist: &dyn Artist, style: &Style, kind: &str, s: &State, away: f32) {
        let (Some([l, t, r, low]), Some(relief)) = (self.bounds(kind), self.relief(artist, style, kind, &s.args)) else { return };
        let half = ((r - l) / 200.0, (low - t) / 200.0);
        let thick = (half.0.min(half.1) * 0.3).clamp(0.05, 0.22);
        b.turned(v(0.0, 0.0, 0.0), turn(0.0, away, 0.0), |b| {
            // the lowest point of the drawing touches the ground
            let gap = (1.0 - relief.filled[3]) * (half.1 + ROOM / 100.0) * 2.0 - ROOM / 100.0;
            let down = if low == 0.0 && gap > 0.0 && gap < 0.4 { gap } else { 0.0 };
            b.body(|b| drop(b.relief(v((l + r) / 200.0, -(t + low) / 200.0 - down, 0.0), turn(0.0, 0.0, 0.0), (half.0 + ROOM / 100.0, half.1 + ROOM / 100.0), thick, &relief, print())));
        });
    }

    /// In a hand.
    #[allow(clippy::too_many_arguments)]
    pub fn hold(&self, b: &mut Build, artist: &dyn Artist, style: &Style, hand: Affine3A, kind: &str, size: f32, rot: f32) {
        let Some(p) = self.pack.get(kind) else { return };
        let Some(relief) = self.relief(artist, style, kind, &Args::new()) else { return };
        let grip = self.grips.get(kind).copied().unwrap_or((p.w / 2.0, p.h / 2.0));
        let thick = (p.w.min(p.h) / 200.0 * 0.3).clamp(0.05, 0.2);
        b.from(hand, |b| {
            b.at(v(0.0, 0.0, 0.17), turn(0.0, 0.0, -rot), glam::Vec3::splat(size), |b| {
                b.body(|b| drop(b.relief(v((p.w / 2.0 - grip.0) / 100.0, (grip.1 - p.h / 2.0) / 100.0, 0.0), turn(0.0, 0.0, 0.0), ((p.w / 2.0 + ROOM) / 100.0, (p.h / 2.0 + ROOM) / 100.0), thick, &relief, print())));
            });
        });
    }
}

/// The "grip=x,y" of the lines [name width height grip=x,y] in all .props files.
fn grips(packs: &Path) -> HashMap<String, (f32, f32)> {
    let files = std::fs::read_dir(packs).into_iter().flatten().flatten().filter_map(|d| std::fs::read_dir(d.path()).ok()).flatten().flatten().map(|f| f.path());
    files.filter(|f| f.extension().is_some_and(|e| e == "props")).filter_map(|f| std::fs::read_to_string(f).ok()).flat_map(|t| t.lines().filter_map(grip).collect::<Vec<_>>()).collect()
}
fn grip(line: &str) -> Option<(String, (f32, f32))> {
    let mut words = line.strip_prefix('[')?.strip_suffix(']')?.split_whitespace();
    let name = words.next()?.to_string();
    let (x, y) = words.find_map(|w| w.strip_prefix("grip="))?.split_once(',')?;
    Some((name, (x.parse().ok()?, y.parse().ok()?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grip_is_read_from_its_line() {
        assert_eq!(grip("[cutlass 300 90 grip=36,62]"), Some(("cutlass".into(), (36.0, 62.0))));
        assert_eq!(grip("[loaf 200 110]"), None);
        assert_eq!(grip("<path d='M0 0'/>"), None);
    }
}
