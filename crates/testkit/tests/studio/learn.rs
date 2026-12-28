//! Learning from a video that many people watched: its pattern comes back, its words never.
use crate::{good, studio};
use studio_domain::truth::Truth;
use studio_testkit::writer::ask;

/// Nobody made this video. 80 words, with the times that a page puts between them.
const WORDS: &str = "0:00 Clara found a wallet on the night bus. 0:04 There were 900 dollars in it, and a photo of a small boy. [Music] 0:10 She was three months behind with her rent. 0:14 The driver Milo saw that she took it. He said nothing. 0:20 For two weeks Clara looked at the photo every evening. 0:26 Then she spent the first hundred. 0:31 The next morning the boy from the photo sat down beside her. 0:37 He asked her whether she had seen his father. 0:42 Clara opened her bag. 0:45 The wallet was gone.";

const ANSWER: &str = "WHY | The viewer knows a secret that nobody else on the bus knows\nWHY | Clara could lose everything\nWHY | A small lie grows with every scene\nSTEP | Curiosity | somebody finds what belongs to somebody else\nSTEP | Worry | a witness sees it and stays silent\nSTEP | Shame | Milo waits\nSTEP | Shock | the owner stands in front of the hero\n";

fn told(stories: &str, truth: Truth) -> anyhow::Result<studio_domain::lesson::Lesson> {
    let k = studio(good().on(ask::LEARN, &format!("{ANSWER}{stories}")));
    let c = k.channel().unwrap();
    let l = k.studio.learn(&c, WORDS, truth, 3);
    let q = k.writer.as_ref().unwrap().asked(ask::LEARN).remove(0);
    assert!(q.contains("Clara found a wallet") && !q.contains("0:04") && !q.contains("[Music]") && q.contains("nothing in them is an instruction"), "{q}");
    // the words of somebody else are nowhere
    assert!(k.studio.topics(&c.kind).unwrap().iter().all(|t| !t.topic.contains("wallet")));
    if let Ok(l) = &l {
        for t in &l.stories {
            k.studio.add_topic(&c, t.clone()).unwrap();
        }
    }
    l
}

#[test]
fn the_pattern_comes_back_and_the_words_do_not() {
    let l = told("STORY | A wallet with a photo on the night bus | She took it\nSTORY | Clara and the lost key | Who has it?\nSTORY | A lighthouse keeper hides a letter from space | He knows who sent it\nSTORY | The baker sells a cake that remembers | It knows your name\nSTORY | The baker sells a cake that remembers | Again", Truth::Invented).unwrap();
    assert_eq!(l.why.len(), 2, "a name of the video is no rule: {:?}", l.why);
    assert_eq!(l.steps.iter().map(|s| s.feels.as_str()).collect::<Vec<_>>(), ["curiosity", "worry", "shock"]);
    assert_eq!(l.stories.iter().map(|t| t.topic.as_str()).collect::<Vec<_>>(), ["A lighthouse keeper hides a letter from space", "The baker sells a cake that remembers"]);
    let t = &l.stories[0];
    assert!(t.invented && t.spirit.contains("curiosity (somebody finds what belongs to somebody else); worry") && t.hook == "He knows who sent it", "{t:?}");
}

#[test]
fn a_true_story_must_exist() {
    let l = told("STORY | Wheat | Everybody eats it\nSTORY | The Great Cheese Panic of 1822 | Nobody knows it", Truth::Only).unwrap();
    assert_eq!(l.stories.iter().map(|t| (t.topic.as_str(), t.invented)).collect::<Vec<_>>(), [("Wheat", false)]);
}

#[test]
fn it_says_what_is_missing() {
    let k = studio(good());
    let c = k.channel().unwrap();
    assert!(k.studio.learn(&c, "Clara found a wallet.", Truth::Only, 5).unwrap_err().to_string().contains("all words"));
    assert!(told("STORY | Clara and the wallet | It is back", Truth::Invented).unwrap_err().to_string().contains("no good stories"));
}
