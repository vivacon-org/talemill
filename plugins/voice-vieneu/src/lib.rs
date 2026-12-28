//! Plug: the voices of VieNeu-TTS v3 Turbo on ONNX Runtime, on this machine. The model was made for
//! Vietnamese and knows English too, also in the middle of a Vietnamese sentence. Its makers allow videos
//! that earn money (Apache-2.0), and the people behind the voices agreed to that.
mod engine;
mod stretch;
mod timing;
mod tokens;
mod words;

use anyhow::{Context, Result, ensure};
use engine::{Engine, Person, RATE};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use studio_domain::acting::Manner;
use studio_domain::ports::{Choice, Said, Speech, Voice};
use words::Words;

/// What the studio calls it, its name in the file of the voices, where it comes from and how it speaks, and
/// the moods of pictures for which it is the first choice.
const VOICES: &[(&str, &str, &str, &str)] = &[
    ("vi_truc_ly", "Trúc Ly", "woman, North, natural", "funny exciting"),
    ("vi_ngoc_huyen", "Ngọc Huyền", "woman, North, natural", "warm sad"),
    ("vi_doan_trang", "Đoan Trang", "woman, North, natural", ""),
    ("vi_quynh_anh", "Quỳnh Anh", "woman, North, storyteller", ""),
    ("vi_ngoc_linh", "Ngọc Linh", "woman, North, storyteller", ""),
    ("vi_mai_anh", "Mai Anh", "woman, North, like the news", ""),
    ("vi_hai_dang", "Hải Đăng", "man, North, natural", ""),
    ("vi_adam_bua", "Adam bựa", "man, North, cheeky", ""),
    ("vi_quoc_tuan", "Quốc Tuấn", "man, North, natural", ""),
    ("vi_pham_tuyen", "Phạm Tuyên", "man, North, natural", ""),
    ("vi_xuan_vinh", "Xuân Vĩnh", "man, North, natural", ""),
    ("vi_thien_minh", "Thiện Minh", "man, North, storyteller", "mysterious scary"),
    ("vi_thanh_binh", "Thanh Bình", "man, North, storyteller", ""),
    ("vi_thien_tam_duc", "Thiền Tâm Đức", "man, North, storyteller", ""),
    ("vi_minh_duc", "Minh Đức", "man, North, like the news", ""),
    ("vi_ngoc_tran", "Ngọc Trân", "woman, Centre, natural", ""),
    ("vi_quang_son", "Quang Sơn", "man, Centre, natural", ""),
    ("vi_thuc_doan", "Thục Đoan", "woman, South, storyteller", ""),
    ("vi_my_duyen", "Mỹ Duyên", "woman, South, storyteller", ""),
    ("vi_kim_thanh", "Kim Thanh", "woman, South, storyteller", ""),
    ("vi_thuy_dung", "Thùy Dung", "woman, South, like the news", ""),
    ("vi_thai_son", "Thái Sơn", "man, South, storyteller", ""),
    ("vi_duc_tri", "Đức Trí", "man, South, storyteller", ""),
    ("vi_adam", "Adam", "man, South, natural", ""),
    ("vi_minh_triet", "Minh Triết", "man, South, like the news", ""),
];

/// The voices of Supertonic, which spoke before, and who speaks for them now.
const BEFORE: &[(&str, &str)] = &[
    ("vi_f1", "vi_quynh_anh"),
    ("vi_f2", "vi_truc_ly"),
    ("vi_f3", "vi_mai_anh"),
    ("vi_f4", "vi_doan_trang"),
    ("vi_f5", "vi_ngoc_huyen"),
    ("vi_m1", "vi_hai_dang"),
    ("vi_m2", "vi_thien_minh"),
    ("vi_m3", "vi_minh_duc"),
    ("vi_m4", "vi_quoc_tuan"),
    ("vi_m5", "vi_thanh_binh"),
];

/// The language of the voices, as it stands in their tags and in a script ("language: vi").
pub const LANGUAGE: &str = "vi";

/// Seconds of silence between two goes of one text, after a sentence and inside of one.
const PAUSE: (f32, f32) = (0.45, 0.25);
/// So often something is said if it came out with a hole or did not end.
const TRIES: u64 = 3;

struct Loaded {
    engine: Engine,
    words: Words,
}

pub struct Vieneu {
    dir: PathBuf,
    threads: usize,
    loaded: Mutex<Option<Loaded>>,
    /// The dictionary alone, for questions about words.
    words: Mutex<Option<Words>>,
}

/// The name of a voice that is there today.
fn now(voice: &str) -> &str {
    BEFORE.iter().find(|b| b.0 == voice).map_or(voice, |b| b.1)
}

impl Vieneu {
    /// Nothing is read before somebody speaks.
    pub fn new(dir: &Path, threads: usize) -> Self {
        Self { dir: dir.into(), threads, loaded: Mutex::default(), words: Mutex::default() }
    }
    /// All its files are there.
    pub fn ready(&self) -> bool {
        engine::missing(&self.dir).is_empty()
    }
    pub fn knows(voice: &str) -> bool {
        VOICES.iter().any(|v| v.0 == now(voice))
    }

    /// "take": another one says it a little differently.
    fn say(&self, text: &str, voice: &str, speed: f32, how: &Manner, take: u64) -> Result<Speech> {
        ensure!(self.ready(), "The Vietnamese voice is not on this computer yet. Get it under Settings, Plug-ins, Vietnamese voice.");
        let name = VOICES.iter().find(|v| v.0 == now(voice)).unwrap_or(&VOICES[0]).1;
        let who = Person::read(&engine::json(&self.dir.join("voices.json"))?["presets"][name])?;
        let mut loaded = self.loaded.lock().unwrap_or_else(|e| e.into_inner());
        if loaded.is_none() {
            *loaded = Some(Loaded { engine: Engine::load(&self.dir, self.threads)?, words: Words::read(&self.dir.join("sea_g2p.bin"))? });
        }
        let l = loaded.as_mut().context("no model")?;
        // every word with what is said for it: "2" is shown, "hai" is spoken
        let said: Vec<String> = text.split_whitespace().map(|w| l.words.word(w)).collect();
        let shown: Vec<&str> = text.split_whitespace().collect();
        let speed = speed * pace(&how.mood);
        let (mut all, mut at): (Option<Speech>, usize) = (None, 0);
        for go in words::goes(&timing::sentences(&said)) {
            let from = at;
            let sentences: Vec<String> = go
                .iter()
                .map(|n| {
                    at += n;
                    shown[at - n..at].join(" ")
                })
                .collect();
            let sounds = l.words.sounds(&sentences);
            let mut best: Option<(bool, Speech)> = None;
            for chance in 0..TRIES {
                let (samples, ends) = l.engine.speak(&sounds, &who, seed(&sounds, name, take * TRIES + chance))?;
                let s = timing::speech(stretch::stretch(samples, RATE, speed), RATE, &said[from..at]);
                let good = ends && timing::whole(&s);
                if good || best.is_none() {
                    best = Some((good, s));
                }
                if good {
                    break;
                }
            }
            let pause = if from > 0 && said[from - 1].ends_with(['.', '!', '?', '\u{2026}', '"']) { PAUSE.0 } else { PAUSE.1 };
            all = match (all, best) {
                (Some(a), Some((_, b))) => Some(timing::join(a, b, pause / speed.max(0.5))),
                (a, b) => a.or(b.map(|b| b.1)),
            };
        }
        all.context("there is nothing to say")
    }
}

/// A number made of the words, the voice and the take.
fn seed(words: &str, voice: &str, take: u64) -> u64 {
    words.bytes().chain(voice.bytes()).fold(0xcbf2_9ce4_8422_2325u64 ^ take, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// Feeling, as far as this model can show it: how fast somebody speaks.
fn pace(mood: &str) -> f32 {
    match mood {
        "excited" | "angry" | "panic" => 1.07,
        "joy" | "wow" | "playful" => 1.04,
        "sad" | "warm" | "calm" => 0.93,
        _ => 1.0,
    }
}

impl Voice for Vieneu {
    fn name(&self) -> &str {
        "vieneu-3"
    }

    fn rest(&self) {
        *self.loaded.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.words.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn voices(&self) -> Vec<Choice> {
        if !self.ready() {
            return vec![];
        }
        VOICES.iter().map(|v| Choice { id: v.0.into(), title: v.1.into(), about: format!("Vietnamese {}", v.2), tags: std::iter::once(LANGUAGE).chain(v.3.split_whitespace()).map(String::from).collect(), ..Default::default() }).collect()
    }

    fn speak(&self, text: &str, voice: &str, speed: f32) -> Result<Speech> {
        self.act(text, voice, speed, &Manner::default())
    }

    fn act(&self, text: &str, voice: &str, speed: f32, how: &Manner) -> Result<Speech> {
        self.say(text, voice, speed, how, 0)
    }

    fn varies(&self, _voice: &str) -> bool {
        true
    }

    fn again(&self, text: &str, voice: &str, speed: f32, how: &Manner, take: u32) -> Result<Speech> {
        self.say(text, voice, speed, how, take as u64)
    }

    fn said(&self, text: &str, _voice: &str) -> Option<Vec<Said>> {
        let mut words = self.words.lock().unwrap_or_else(|e| e.into_inner());
        if words.is_none() {
            *words = Words::read(&self.dir.join("sea_g2p.bin")).ok();
        }
        words.as_ref().map(|w| w.heard(text))
    }

    fn today(&self, voice: &str) -> String {
        now(voice).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_of_before_has_somebody_who_speaks_for_it() {
        let v = Vieneu::new(Path::new("/nowhere"), 1);
        for (old, new) in BEFORE {
            assert!(Vieneu::knows(old) && VOICES.iter().any(|v| v.0 == *new) && v.today(old) == *new, "{old}");
        }
        assert!(!Vieneu::knows("am_michael") && v.today("am_michael") == "am_michael" && v.voices().is_empty());
        assert!(format!("{:#}", v.speak("Xin chào", "vi_f2", 1.0).unwrap_err()).contains("Settings"));
    }

    /// Only where the voice was downloaded. The numbers come from the program of its makers.
    #[test]
    fn sounds_and_numbers_are_those_of_the_makers() {
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../models/vieneu"));
        let Ok(w) = Words::read(&dir.join("sea_g2p.bin")) else { return };
        let sounds = w.sounds(&["Tháp Eiffel cao 330 mét, nặng khoảng 10.100 tấn.".into()]);
        assert_eq!(sounds, "t\u{2c8}a\u{2d0}\u{25c}p \u{2c8}a\u{26a}f\u{259}l k\u{2c8}a\u{2d0}w b\u{2c8}a\u{2d0} t\u{283}\u{2c8}am b\u{2c8}a\u{2d0} m\u{2c8}y\u{259}j m\u{2c8}\u{25b}\u{25c}t\u{32a}, n\u{2c8}a6\u{14b} xw\u{2cc}a\u{2d0}4\u{14b} m\u{2c8}y\u{259}2j \u{14b}\u{2c8}i2n m\u{2c8}o6t\u{32a} t\u{283}\u{2c8}am t\u{32a}\u{2c8}\u{259}\u{25c}n.");
        let t = tokens::Tokens::read(&engine::json(&dir.join("tokenizer.json")).unwrap()).unwrap();
        let n = t.numbers(&sounds);
        assert_eq!((n.len(), &n[..12], &n[n.len() - 4..]), (85, &[160, 325, 141, 327, 311, 156, 76, 325, 141, 314, 146, 308][..], &[308, 311, 154, 90][..]));
        assert_eq!((w.word("1932,"), w.word("\"Trời")), ("một nghìn chín trăm ba mươi hai,".into(), "trời".into()));
        // two spellings of one sound
        let sound = |t: &str| w.heard(t).into_iter().map(|s| s.sound).collect::<Vec<_>>();
        assert!(sound("giơ") == sound("Dơ!") && sound("chim") != sound("chìm") && sound("20 km") == sound("hai mươi ki lô mét"));
    }

    #[test]
    fn the_same_words_have_the_same_chance() {
        assert_eq!(seed("a", "b", 1), seed("a", "b", 1));
        assert!(seed("a", "b", 1) != seed("a", "b", 2) && seed("a", "b", 1) != seed("a", "c", 1));
    }
}
