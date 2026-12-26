//! The place of a plug-in that can be changed while the studio runs.
use std::sync::{Arc, RwLock};

/// Work that has begun keeps the plug-in it began with; the next work gets the new one.
pub struct Slot<T: ?Sized>(Arc<RwLock<Option<Arc<T>>>>);

impl<T: ?Sized> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T: ?Sized> Default for Slot<T> {
    fn default() -> Self {
        Self(Arc::new(RwLock::new(None)))
    }
}
impl<T: ?Sized> From<Arc<T>> for Slot<T> {
    fn from(t: Arc<T>) -> Self {
        Self(Arc::new(RwLock::new(Some(t))))
    }
}
impl<T: ?Sized> Slot<T> {
    /// The plug-in that is in it now, if there is one.
    pub fn as_ref(&self) -> Option<Arc<T>> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn is_some(&self) -> bool {
        self.as_ref().is_some()
    }
    pub fn set(&self, t: Option<Arc<T>>) {
        // the old one may need time to stop: not while the slot is locked
        let old = std::mem::replace(&mut *self.0.write().unwrap_or_else(|e| e.into_inner()), t);
        drop(old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn work_that_began_keeps_its_plug_in() {
        let s: Slot<str> = Slot::from(Arc::from("old"));
        let mine = s.as_ref().unwrap();
        s.clone().set(Some(Arc::from("new")));
        assert_eq!((&*mine, &*s.as_ref().unwrap()), ("old", "new"));
        s.set(None);
        assert!(!s.is_some());
    }
}
