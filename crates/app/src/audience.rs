//! Who follows the writing of a story, and can stop it.
use studio_domain::plan::Ready;
use studio_domain::script::Script;

pub trait Audience {
    /// What is being done now; false stops it.
    fn note(&self, what: &str) -> bool;
    /// The text as it grows; false stops it.
    fn typed(&self, _text: &str) -> bool {
        true
    }
    /// Complete scenes in the format of the writer. Some sentences may still change, most do not.
    fn scenes(&self, _text: &str) {}
    /// A part of a long video whose words are final.
    fn part(&self, _script: &Script) {}
    /// This chapter is a video of its own now. Whoever remembers it does not have to write it again.
    fn kept(&self, _chapter: Ready) {}
}

/// Somebody who only wants to know what is going on.
impl<F: Fn(&str) -> bool> Audience for F {
    fn note(&self, what: &str) -> bool {
        self(what)
    }
}

/// The same audience, but every note says first where we are.
pub struct Chapter<'a> {
    pub at: String,
    pub all: &'a dyn Audience,
}

impl Audience for Chapter<'_> {
    fn note(&self, what: &str) -> bool {
        self.all.note(&format!("{}: {what}", self.at))
    }
    fn typed(&self, text: &str) -> bool {
        self.all.typed(text)
    }
    fn part(&self, script: &Script) {
        self.all.part(script);
    }
}
