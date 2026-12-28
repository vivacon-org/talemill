//! All voices behind one plug: the main one, and one for each language that it cannot speak. The name of
//! a voice says who has it ("vi_truc_ly"), so a script needs nothing else.
use anyhow::Result;
use studio_domain::acting::Manner;
use studio_domain::ports::{Choice, Said, Speech, Voice};
use voice_vieneu::Vieneu;

pub struct Voices {
    pub main: Box<dyn Voice>,
    pub vietnamese: Vieneu,
}

impl Voices {
    fn who(&self, voice: &str) -> &dyn Voice {
        if Vieneu::knows(voice) { &self.vietnamese } else { self.main.as_ref() }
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
    fn varies(&self, voice: &str) -> bool {
        self.who(voice).varies(voice)
    }
    fn again(&self, text: &str, voice: &str, speed: f32, how: &Manner, take: u32) -> Result<Speech> {
        self.who(voice).again(text, voice, speed, how, take)
    }
    fn said(&self, text: &str, voice: &str) -> Option<Vec<Said>> {
        self.who(voice).said(text, voice)
    }
    fn today(&self, voice: &str) -> String {
        self.who(voice).today(voice)
    }
    fn rest(&self) {
        self.main.rest();
        self.vietnamese.rest();
    }
}
