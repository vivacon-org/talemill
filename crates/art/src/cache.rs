//! Cels: drawings kept as pictures, shared by all render threads, the way a
//! cut-out animator reuses paper. A drawing is made once per pose step.
use skia_safe::Image;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

pub struct Cel {
    pub image: Image,
    pub left: f32,
    pub top: f32,
    /// Pixels per world unit.
    pub scale: f32,
}
impl Cel {
    fn bytes(&self) -> usize {
        self.image.width() as usize * self.image.height() as usize * 4
    }
}

struct Slot {
    /// Empty while the first one who needs it draws it; the others wait. Cores that draw
    /// neighbouring frames need the same new cel at the same moment, and ten of them drew it
    /// ten times.
    cel: Arc<OnceLock<Option<Arc<Cel>>>>,
    used: AtomicU64,
}
impl Slot {
    fn bytes(&self) -> usize {
        self.cel.get().and_then(Option::as_ref).map_or(0, |c| c.bytes())
    }
}

pub struct Cache {
    map: RwLock<HashMap<u64, Slot>>,
    clock: AtomicU64,
    limit: usize,
}

impl Cache {
    pub fn new(limit: usize) -> Self {
        Self { map: RwLock::new(HashMap::new()), clock: AtomicU64::new(0), limit }
    }
    pub fn get(&self, key: u64, make: impl FnOnce() -> Option<Cel>) -> Option<Arc<Cel>> {
        let now = self.clock.fetch_add(1, Ordering::Relaxed);
        let known = self.map.read().ok()?.get(&key).map(|s| {
            s.used.store(now, Ordering::Relaxed);
            s.cel.clone()
        });
        let slot = match known {
            Some(s) => s,
            None => self.map.write().ok()?.entry(key).or_insert_with(|| Slot { cel: Arc::default(), used: AtomicU64::new(now) }).cel.clone(),
        };
        let mut new = false;
        let cel = slot.get_or_init(|| { new = true; make().map(Arc::new) }).clone();
        if new {
            self.tidy();
        }
        cel
    }

    /// Forgets everything. Whoever draws with a cel right now keeps it until the end.
    pub fn clear(&self) {
        if let Ok(mut m) = self.map.write() {
            m.clear();
        }
    }

    /// Too much is kept: drops the half that was not used lately.
    fn tidy(&self) {
        let Ok(mut m) = self.map.write() else { return };
        if m.values().map(Slot::bytes).sum::<usize>() > self.limit {
            let mut ages: Vec<u64> = m.values().map(|s| s.used.load(Ordering::Relaxed)).collect();
            ages.sort_unstable();
            let old = ages[ages.len() / 2];
            m.retain(|_, s| s.used.load(Ordering::Relaxed) > old);
        }
    }
}
