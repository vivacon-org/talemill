//! The helpers of the studio keep a lot in the memory to be quick: a voice, a writer, drawings. What does
//! not fit into the memory of the computer goes to the disk and back, and that is slow and wears the
//! disk out. So whoever is not needed gives its memory back, and fills it again by itself later.
use crate::Studio;

impl Studio {
    /// Nobody needs the studio for a while.
    pub fn rest(&self) {
        if let Some(p) = self.painter.as_ref() {
            p.rest();
        }
        self.make_room();
    }

    /// The painter comes, and needs about five gigabytes for itself.
    pub(crate) fn make_room(&self) {
        self.voice.rest();
        self.artist.rest();
        if let Some(l) = self.listener.as_ref() {
            l.rest();
        }
        for w in [self.writer.as_ref(), self.translator.as_ref()].into_iter().flatten() {
            w.rest();
        }
        give_back();
    }

    /// Everything is painted.
    pub(crate) fn painter_rests(&self) {
        if let Some(p) = self.painter.as_ref() {
            p.rest();
            give_back();
        }
    }
}

/// macOS keeps the last large blocks that a program gave back, in case it wants them again: after a
/// model has left, that can be more than a gigabyte. It keeps only so many of them, so new blocks push the old
/// ones out. Nothing is written into the new ones, so they cost nothing.
fn give_back() {
    if cfg!(target_os = "macos") {
        for size in [9 << 20, 40 << 20] {
            let mut blocks: Vec<Vec<u8>> = vec![];
            for _ in 0..64 {
                let mut b = vec![];
                if b.try_reserve_exact(size).is_ok() {
                    blocks.push(std::hint::black_box(b));
                }
            }
        }
    }
}
