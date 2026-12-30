//! How long a video should be. The numbers come from the platforms and from
//! studies of millions of videos (docs/EARNING.md):
//! - TikTok pays only for videos over one minute.
//! - Shorts and Reels: over three minutes a video is no Short any more, and
//!   Instagram does not show it to new people. Reels of 90 to 179 seconds
//!   reached the most people.
//! - YouTube can put ads in the middle from eight minutes on, best at natural
//!   breaks such as the end of a chapter.
use crate::kind::Kind;
use crate::script::Script;
use crate::storyboard::Aspect;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Length {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// Where it earns or grows.
    pub good_for: &'static str,
    /// Seconds.
    pub from: f32,
    pub to: f32,
}

pub const SHORT: Length = Length { id: "short", name: "Short", about: "65 to 120 seconds, tall, one story", good_for: "TikTok pays, and it is still a Short and a Reel", from: 65.0, to: 120.0 };
pub const QUICK: Length = Length { id: "quick", name: "Very short", about: "20 to 35 seconds, tall, one joke or one fact", good_for: "New viewers on Shorts and Reels. TikTok pays nothing for it", from: 18.0, to: 40.0 };
pub const LONG: Length = Length { id: "long", name: "Long", about: "9 to 12 minutes, wide, one video", good_for: "YouTube with ads in the middle", from: 540.0, to: 780.0 };
pub const LENGTHS: [Length; 3] = [SHORT, QUICK, LONG];

/// "chapters: parts" in the header of a long video: its chapters are the parts of one story, and none of
/// them is a story of its own.
pub const CHAPTERS: &str = "chapters";
pub const PARTS: &str = "parts";

/// The length with this name; a normal short one when there is none.
pub fn length(id: &str) -> Length {
    LENGTHS.into_iter().find(|l| l.id == id).unwrap_or(SHORT)
}

/// How long a script will be when it is spoken, before it was spoken.
pub fn estimate(s: &Script) -> f32 {
    let lines = s.scenes.iter().flat_map(|x| &x.lines);
    lines.map(|l| l.words.len() as f32 / 3.1 + l.pause + 0.12).sum()
}

/// From here on a video is no Short any more.
pub const SHORT_ENDS: f32 = 180.0;

/// A long one: made of chapters, or simply longer than a Short may be.
pub fn is_long(s: &Script) -> bool {
    s.get("length") == LONG.id || s.scenes.iter().any(|x| !x.include.is_empty()) || estimate(s) > SHORT_ENDS
}

/// The one format of a video. A long one is wide, for YouTube; all others are tall, for Shorts, TikTok
/// and Reels. Nothing is made twice. "formats: wide" in the header is somebody who wants it otherwise.
pub fn format(s: &Script) -> Aspect {
    match s.get("formats") {
        "wide" => Aspect::Wide,
        "tall" => Aspect::Tall,
        _ if is_long(s) => Aspect::Wide,
        _ => Aspect::Tall,
    }
}

/// A kind of video with rules for a very short one.
pub fn quick(kind: &Kind) -> Kind {
    let mut k = kind.clone();
    k.words = (45, 110);
    k.scenes = (1, 4);
    let what = match k.play.as_str() {
        "quiz" => "One scene with the hook, one question, one scene for the end",
        "versus" => "2 rounds and a last round where both are the same",
        "chat" => "2 scenes, 6 to 9 messages",
        _ => "2 or 3 scenes",
    };
    k.tale = k.tale.map(|t| Box::new(quick(&t)));
    k.rules += &format!("\n\nIMPORTANT: this video is very short. These numbers replace the ones above: 65 to 90 words in total. {what}. Only the strongest moment, no introduction. The last sentence is the surprise, and it leads back to the first one.");
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_one_is_a_third() {
        let k = quick(&Kind::default());
        assert!(k.words.1 < Kind::default().words.0 && k.rules.contains("very short"));
        assert_eq!(length("long").id, "long");
        assert_eq!(length("").id, "short");
        let s = crate::script::parse("title: X\n---\n== paper\nOne two three four five six. (1)\n").unwrap();
        assert!((3.0..3.2).contains(&estimate(&s)), "{}", estimate(&s));
    }

    #[test]
    fn a_video_has_one_format() {
        let of = |t: &str| format(&crate::script::parse(t).unwrap());
        let words = "One two three four five six. ".repeat(100);
        assert_eq!(of("title: X\n---\n== paper\nOne two.\n"), Aspect::Tall);
        assert_eq!(of("title: X\nlength: quick\n---\n== paper\nOne two.\n"), Aspect::Tall);
        for long in ["title: X\nlength: long\n---\n== paper\nOne two.\n", "title: X\n---\n== paper\nOne two.\n\n<< other\n", &format!("title: X\n---\n== paper\n{words}\n")] {
            assert_eq!(of(long), Aspect::Wide, "{long}");
        }
        // somebody wants it otherwise; what older scripts say about both counts no more
        assert_eq!(of("title: X\nformats: wide\n---\n== paper\nOne two.\n"), Aspect::Wide);
        assert_eq!(of("title: X\nformats: tall\nlength: long\n---\n== paper\nOne two.\n"), Aspect::Tall);
        assert_eq!(of("title: X\nformats: tall wide\n---\n== paper\nOne two.\n"), Aspect::Tall);
    }
}
