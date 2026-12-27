//! All voices behind one plug: the main one, and one for each language that it cannot speak. The name of
//! a voice says who has it ("vi_f2"), so a script needs nothing else.
use anyhow::Result;
use studio_domain::acting::Manner;
use studio_domain::ports::{Choice, Speech, Voice};
use voice_supertonic::Supertonic;

pub struct Voices {
    pub main: Box<dyn Voice>,
    pub vietnamese: Supertonic,
}

impl Voices {
    fn who(&self, voice: &str) -> &dyn Voice {
        if Supertonic::knows(voice) { &self.vietnamese } else { self.main.as_ref() }
    }
}

impl Voice for Voices {
    /// Spoken sentences are kept under this name; the voices themselves have different names.
    fn name(&self) -> &str {
        self.main.name()
    }
    fn voices(&self) -> Vec<Choice> {
        [self.main.voices(), self.vietnamese.voices()].concat()
    }
    fn speak(&self, text: &str, voice: &str, speed: f32) -> Result<Speech> {
        self.who(voice).speak(text, voice, speed)
    }
    fn act(&self, text: &str, voice: &str, speed: f32, how: &Manner) -> Result<Speech> {
        self.who(voice).act(text, voice, speed, how)
    }
    fn rest(&self) {
        self.main.rest();
        self.vietnamese.rest();
    }
}
