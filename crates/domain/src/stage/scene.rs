//! The rules put a told story on the stage: who stands where, what they do in every sentence, what
//! appears at which word, and what the camera does meanwhile. [Story] is the same from the first scene to
//! the last, [Stage] knows what the scenes before have left, [Scene] what is happening now.
use super::*;
use crate::acts::{self, Deed, Do, Play, Shot};
use crate::catalog::{FACES, POSES};

type Mood = (&'static [&'static str], &'static str, &'static str, &'static str);
/// Place and people of a scene, as the outline names them.
type Tag<'a> = Option<(&'a str, &'a str)>;

const WATER: &[&str] = &["octopus", "seal", "fish", "crab", "lobster", "squid", "shrimp", "oyster", "whale", "shark", "dolphin", "jellyfish", "turtle"];
const OUTSIDE: &[&str] = &["city", "farm", "park", "road", "outback", "roof", "stadium", "deck", "shore", "sea"];

pub(super) fn act_out(outline: &str, v: &Words, music: &[String], hints: &[Hint], pictures: &[Option<Shown>]) -> String {
    let story = Story::read(outline, v, hints);
    let head = outline.split_once("\n---").map_or("", |x| x.0);
    let mut stage = Stage {
        out: header(head, music),
        year: story.roman.then_some(100).or(story.when),
        turn: 0,
        last_place: String::new(),
        last_who: String::new(),
        same: 0,
        alone: 0,
        shown: BTreeSet::new(),
        drawn: BTreeMap::new(),
        pictures: pictures.iter(),
        last_year: String::new(),
    };
    for n in 0..story.scenes.len() {
        stage.scene(&story, n);
    }
    stage.out
}

/// The first word: "sea" of "sea open=1", "farmer" of "farmer hat=straw".
fn head(t: &str) -> &str {
    t.split(' ').next().unwrap_or("")
}

fn has(words: &[String], any: &[&str]) -> bool {
    words.iter().any(|w| any.contains(&w.as_str()))
}

struct Story<'a> {
    scenes: Vec<Part<'a>>,
    v: &'a Words<'a>,
    hints: &'a [Hint],
    /// Every story has its own way of cutting and its own way to end, so that a channel is not one template.
    seed: usize,
    hand: &'a str,
    cuts: &'static [&'static str],
    last_cut: &'static str,
    end_sound: &'static str,
    /// The year of the story, for the scenes before it is said.
    told: Option<u32>,
    /// "when: 1893" in the header: the part of a long story that never says its year.
    when: Option<u32>,
    zoo: Vec<&'static str>,
    pets: Vec<(String, String)>,
    cold: bool,
    roman: bool,
    cats: bool,
    pirates: bool,
    soccer: bool,
    miles: bool,
}

impl<'a> Story<'a> {
    fn read(outline: &'a str, v: &'a Words<'a>, hints: &'a [Hint]) -> Self {
        let head = outline.split_once("\n---").map_or("", |x| x.0);
        let get = |k: &str| head.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(':'))).map(str::trim).unwrap_or("");
        let (seed, hand, scenes) = (seed_of(get("title")), get("hand"), parts(outline));
        let all: BTreeSet<String> = outline.split_whitespace().map(bare).collect();
        let sad_end = scenes.last().is_some_and(|s| s.1.split_whitespace().any(|w| GRIM.contains(&bare(w).as_str())));
        Self {
            seed,
            hand,
            cuts: match hand {
                "calm" => &["cut"],
                "near" => &["cut", "cut", "whip"],
                "wide" => &["slide", "cut", "iris", "cut"],
                _ => [&["cut", "slide", "cut"][..], &["whip", "cut", "cut"], &["cut", "tear", "cut"], &["slide", "cut", "whip"], &["cut", "cut", "tear"]][seed % 5],
            },
            last_cut: ["cut", "iris", "slide", "cut"][seed / 5 % 4],
            end_sound: if sad_end { "" } else { ["{!rimshot} ", "", "{!ding gain=0.5} ", "{!plop gain=0.6} ", ""][seed / 20 % 5] },
            told: scenes.iter().flat_map(|s| s.1.split_whitespace()).find_map(year_of),
            when: super::year_in(get("when")),
            zoo: ANIMALS.iter().copied().filter(|a| all.contains(*a) || all.contains(&format!("{a}s"))).collect(),
            pets: named_animals(outline),
            cold: outline.split_whitespace().map(bare).filter(|w| COLD.contains(&w.as_str())).count() > 2,
            roman: is_roman(outline),
            cats: scenes.iter().any(|s| s.1.split_whitespace().any(|w| ["cat", "cats", "kitten"].contains(&bare(w).as_str()))),
            pirates: outline.to_lowercase().contains("pirate"),
            soccer: ["soccer", "World Cup", "penalty kick", "FIFA"].iter().any(|w| outline.contains(w)),
            miles: outline.contains(" mile"),
            scenes,
            v,
            hints,
        }
    }

    /// How this scene begins; the first one simply does.
    fn cut(&self, n: usize) -> &'static str {
        if n == 0 { "" } else if n + 1 == self.scenes.len() { self.last_cut } else { self.cuts[n % self.cuts.len()] }
    }

    /// The place that is meant, where the name of one means something else.
    fn meant(&self, tag: Tag<'a>) -> Tag<'a> {
        // no picture was found: the words decide where it is
        let tag = tag.map(|t| if real(t.0) { ("", t.1) } else { t });
        // the falling cat is no picture for a falling mouse
        let tag = tag.map(|t| if !self.cats && crate::sky::scene(t.0).is_some_and(|s| s.contains("show=cat")) { ("city", t.1) } else { t });
        // "river" is the drawing of a whole river; people who stand in one need a place
        tag.map(|t| if t.0.trim() == "river" && !t.1.trim().is_empty() { ("marsh", t.1) } else { t })
    }

    /// One or two who play this scene: those that are named, or those that the words speak of.
    fn people(&self, tag: Tag, words: &[String]) -> Vec<String> {
        let v = self.v;
        let named = |p: &str| {
            let pet = p.split_whitespace().map(bare).find_map(|w| self.pets.iter().find(|x| x.0 == w));
            person(pet.map_or(p, |x| x.1.as_str()), v)
        };
        let mut who: Vec<String> = tag.map(|t| t.1.split(',').filter(|s| !s.trim().is_empty()).filter_map(named).collect()).unwrap_or_default();
        for w in &mut who {
            if w == "keeper" && !self.soccer {
                // the keeper of a lighthouse or a zoo wears no gloves
                *w = "worker".into();
            } else if w == "captain" && !self.pirates && v.cast.contains("skipper") {
                // and not every captain is a pirate
                *w = "skipper".into();
            }
        }
        if who.is_empty() {
            who = words.iter().filter_map(|w| find(PEOPLE, w).map(str::to_string).or_else(|| Some(w.clone())).filter(|w| v.cast.contains(w) || ANIMALS.contains(&w.as_str()))).collect();
        }
        if who.is_empty() {
            who.push("you".into());
        }
        who.dedup();
        who.truncate(2);
        who
    }

    /// The place with the weather that the words speak of, and with ground to stand on.
    fn weather(&self, mut bg: String, words: &[String], who: &[String], afloat: bool) -> String {
        let first = head(&bg).to_string();
        let frost = words.iter().filter(|w| COLD.contains(&w.as_str())).count();
        let (blizzard, storm) = (has(words, &["snowstorm", "blizzard"]), has(words, STORM));
        if !afloat && (self.cold || frost > 1 || blizzard) && ["outback", "farm", "city", "road", "sea", "deck", "park", "roof", "shore"].contains(&first.as_str()) && !bg.contains(" snow") {
            bg = bg.replacen("outback", "road", 1) + " snow"; // no red desert in the cold
        } else if afloat {
            // who rows sits in a boat, and the boat is on the water
            let storm = bg.contains("storm") || storm;
            bg = bg.replacen(&first, "sea", 1) + " open=1";
            if storm || blizzard {
                bg = bg.replacen(" storm=1", "", 1).replacen(" storm", "", 1) + " storm=1";
            }
            if blizzard && !bg.contains(" snow") {
                bg += " snow";
            }
        } else if first == "sea" {
            // nobody can stand on water, but some live in it
            let wet = |w: &String| w.strip_prefix("icon:").is_some_and(|k| WATER.contains(&k));
            bg = bg.replacen("sea", if who.iter().all(wet) { "reef" } else { "deck" }, 1);
        } else if first == "shore" && !bg.contains("storm") && storm {
            bg += " storm=1";
        } else if first == "stadium" && self.soccer && !bg.contains("grass") {
            bg = bg.replacen("stadium", "stadium grass=1", 1);
        }
        bg
    }
}

struct Stage<'a> {
    out: String,
    year: Option<u32>,
    /// Counts the sentences of the story.
    turn: usize,
    last_place: String,
    last_who: String,
    /// So many scenes at the same place, and with only the same person.
    same: usize,
    alone: usize,
    /// Things of the last scenes.
    shown: BTreeSet<String>,
    drawn: BTreeMap<String, usize>,
    pictures: std::slice::Iter<'a, Option<Shown>>,
    last_year: String,
}

impl Stage<'_> {
    fn scene(&mut self, story: &Story, n: usize) {
        let (tag, text) = story.scenes[n];
        if tag.is_some_and(|t| real(t.0))
            && let Some(p) = self.pictures.next().and_then(Option::as_ref)
        {
            let said = split_sentences(text);
            crate::play::picture(&mut self.out, p, n, story.cut(n), &said, &mut self.last_year);
            self.turn += said.len();
            self.last_place.clear();
            return;
        }
        let tag = story.meant(tag);
        if let Some(set) = tag.and_then(|t| crate::sky::scene(t.0)) {
            let times = self.drawn.entry(set.clone()).or_insert(0);
            *times += 1;
            if *times < 3 {
                self.turn += drawing(&mut self.out, &set, text, (n, story.scenes.len()), story.miles);
                self.last_place.clear();
                return;
            }
            // the same drawing a third time is boring: people act it out instead
            return self.played(story, n, tag.map(|t| ("", t.1)), text);
        }
        self.played(story, n, tag, text);
    }

    /// A scene in which somebody acts.
    fn played(&mut self, story: &Story, n: usize, tag: Tag, text: &str) {
        let words: Vec<String> = text.split_whitespace().map(bare).collect();
        self.year = text.split_whitespace().find_map(year_of).or(self.year);
        let when = self.year.or(story.told);
        let mut who = story.people(tag, &words);
        // nobody should be alone with the same face scene after scene
        self.alone = if who.len() == 1 && who[0] == self.last_who { self.alone + 1 } else { 0 };
        self.last_who = who[0].clone();
        let mut bg = place(tag.map_or("", |t| t.0), text, self.year, n, story.v);
        if story.roman && self.year.is_some_and(|y| y < 600) {
            who = who.iter().map(|w| roman_dress(w, story.v)).collect();
            bg = roman_place(bg);
        }
        let wet = story.v.actors.contains("rowboat") && ["sea", "shore"].contains(&head(&bg)) && !who.iter().any(|w| is_beast(head(w)));
        let rows = has(&words, ROWS);
        // one in the boat and one in the water: that is the moment people wait for
        let in_water = || words.windows(3).any(|w| ["in", "into", "of"].contains(&w[0].as_str()) && w[1] == "the" && ["water", "sea", "waves"].contains(&w[2].as_str()));
        let saves = wet && who.len() == 2 && has(&words, SAVES) && (rows || in_water());
        let afloat = wet && rows || saves;
        let (sides, free) = match (afloat, who.len()) {
            _ if saves => (["cl", "r"], "rr"),
            (true, 1) => (["c", "r"], "r"),
            (true, _) => (["cl", "cr"], "rr"),
            // ... so the same one stands on the other side. A stranger who is not in the story would only confuse
            (_, 1) if self.alone % 2 == 1 => (["r", "l"], "l"),
            (_, 1) => (["l", "r"], "r"),
            _ => (["l", "r"], "c"),
        };
        let bg = story.weather(bg, &words, &who, afloat);
        let bg = self.not_again(bg, tag.is_some_and(|t| !t.0.trim().is_empty()), n);
        let _ = writeln!(self.out, "\n== {bg}{}", if n == 0 { String::new() } else { format!(" cut={}", story.cut(n)) });
        let mut scene = Scene {
            story,
            n,
            old: when.filter(|y| *y < 1975 && !text.to_lowercase().contains("today")),
            // nobody smiles in a storm either
            grim: bg.contains(" storm") || has(&words, GRIM),
            // a card at the top leaves no room for a thing under it
            card: text.contains('*') || words.iter().any(|w| w.parse::<u64>().is_ok_and(|x| x >= 50) || matches!(w.as_str(), "million" | "billion" | "thousand")),
            who,
            bg,
            free,
            afloat,
            saves,
            walks_in: String::new(),
            prop: 0,
            used: vec![],
            undo: String::new(),
            rush: false,
            close: false,
            cards: vec![],
            words_up: false,
            last_doer: None,
        };
        let sentences = split_sentences(text);
        let on = scene.enter(sides, sentences.first().map_or("", String::as_str));
        if !on.is_empty() {
            let _ = writeln!(self.out, "@ {}", on.join("; "));
        }
        if n % 3 == 0 {
            self.shown.clear();
        }
        for (k, s) in sentences.iter().enumerate() {
            let line = scene.sentence(self, k, s, sentences.len());
            let _ = writeln!(self.out, "{}", line.trim_end());
        }
    }

    /// The same place again and again looks like a mistake.
    fn not_again(&mut self, bg: String, named: bool, n: usize) -> String {
        self.same = if bg == self.last_place { self.same + 1 } else { 0 };
        self.last_place = bg.clone();
        let outside = named && OUTSIDE.contains(&head(&bg));
        match self.same % 4 {
            _ if [" night", " dusk", " dawn"].iter().any(|k| bg.contains(k)) => bg,
            1 if outside => bg + " dusk",
            2 if outside => bg,
            // a room that the story names stays that room: the camera and the people change
            1 if named && bg.starts_with("room") => bg,
            1 => ["rays color=teal", "dots", "rays color=gold", "paper"][n % 4].into(),
            2 => bg + " dusk",
            3 => bg + " night",
            _ => bg,
        }
    }
}

struct Scene<'a> {
    story: &'a Story<'a>,
    n: usize,
    /// The year, if the things of that time looked different.
    old: Option<u32>,
    grim: bool,
    card: bool,
    who: Vec<String>,
    bg: String,
    /// The empty side of the stage.
    free: &'static str,
    /// They sit in a boat, and one of them pulls the other one out of the water.
    afloat: bool,
    saves: bool,
    /// Who comes in with the first sentence.
    walks_in: String,
    /// Number of the thing on stage, 0 = none.
    prop: usize,
    /// Effects of this scene.
    used: Vec<usize>,
    /// What the next sentence puts back.
    undo: String,
    /// Speed lines are on.
    rush: bool,
    /// The camera is near somebody.
    close: bool,
    /// Years and numbers at the top, which would cover a near face; "words_up": the same for a text.
    cards: Vec<String>,
    words_up: bool,
    last_doer: Option<usize>,
}

/// One sentence, and how it is played.
struct Act<'a> {
    k: usize,
    words: Vec<&'a str>,
    actor: &'static str,
    beast: bool,
    /// The last sentence of the story.
    finale: bool,
    /// What the writer proposed, if it exists.
    face: Option<&'static str>,
    pose: Option<&'static str>,
    /// The word that decides the acting.
    mood: Option<(String, &'static Mood)>,
    deed: Option<Deed>,
    play: Play,
}

impl Scene<'_> {
    /// Who stands there when the scene begins.
    fn enter(&mut self, sides: [&str; 2], first: &str) -> Vec<String> {
        // "She came to the island": she is not there yet
        let first: Vec<String> = first.split_whitespace().map(bare).collect();
        let comes = self.n > 0 && !self.afloat && acts::deed(&first).is_some_and(|d| d.what == Do::Come && !d.passive);
        let comer = comes.then(|| doer(&first, &self.who, None)).filter(|i| !is_beast(head(&self.who[*i])));
        let mut on: Vec<String> = self.who.iter().enumerate().map(|(i, w)| self.standing(i, w, sides[i], comer == Some(i))).collect();
        if self.afloat {
            on.push(format!("rowboat#boat {} dy=66 z=1 bob noshadow", if self.saves { "cl" } else { "c" }));
        }
        if let Some(i) = comer {
            self.walks_in = format!("{{+{} in=walk}} ", on.remove(i).trim_end());
        }
        on
    }

    fn standing(&self, i: usize, w: &str, side: &str, comes: bool) -> String {
        let (kind, args) = w.split_once(' ').unwrap_or((w, ""));
        let (beast, at) = (is_beast(kind), (self.story.seed + self.n) % 4);
        // a picture has its own size and looks to the left
        let size = kind.strip_prefix("icon:").filter(|_| beast).map_or("", |k| match (SMALL.contains(&k), BIG.contains(&k)) {
            _ if HEADS.contains(&k) => " s=1.6",
            (true, _) => " s=1.4",
            (_, true) => " s=2.8",
            _ => " s=1.9",
        });
        let mood = match (self.grim, beast) {
            (true, _) if comes => "face=worried",
            _ if comes => "face=neutral",
            (true, true) => "",
            (true, false) => ["face=worried pose=think", "face=sad"][i],
            (_, true) => "face=smug",
            _ => [["face=happy pose=hips", "face=neutral", "face=proud pose=cross", "face=happy"][at], ["face=neutral", "face=sus pose=cross", "face=happy", "face=neutral pose=hips"][at]][i],
        };
        let mood = if self.saves && i == 1 {
            "face=shock pose=panic bust dy=40 bob noshadow".into()
        } else if self.afloat {
            format!("{} dy=46 bob noshadow", mood.split(" pose=").next().unwrap_or(""))
        } else {
            mood.to_string()
        };
        format!("{kind}#{} {side}{size}{} {args} {mood}", ["a", "b"][i], if size.is_empty() || side == "r" { "" } else { " flip" })
    }

    /// The line of the script for a sentence: its words, and between them what happens.
    fn sentence(&mut self, stage: &mut Stage, k: usize, s: &str, count: usize) -> String {
        let story = self.story;
        let spoken: Vec<String> = s.split_whitespace().map(bare).collect();
        let words: Vec<&str> = s.split_whitespace().collect();
        let hint = story.hints.get(stage.turn).cloned().unwrap_or_default();
        let d = self.who.iter().position(|a| hint.who.split_whitespace().any(|w| means(a, &bare(w)))).unwrap_or_else(|| doer(&spoken, &self.who, self.last_doer));
        self.last_doer = Some(d);
        stage.turn += 1;
        let turn = story.seed + stage.turn;
        let (actor, beast) = (["a", "b"][d], is_beast(head(&self.who[d])));
        let finale = self.n + 1 == story.scenes.len() && k + 1 == count;
        let mut line = String::new();
        if k > 0 && (finale || spoken.first().is_some_and(|w| ["but", "then", "suddenly", "except"].contains(&w.as_str()))) {
            line += "{!hush gain=0.6} (0.2) ";
        }
        if std::mem::take(&mut self.rush) && !self.undo.contains("{-speed;") {
            line += "{-speed} ";
        }
        line += &std::mem::take(&mut self.undo);
        let entering = !self.walks_in.is_empty(); // the legs walk, so there is no other gesture
        line += &std::mem::take(&mut self.walks_in);
        let asks = s.trim_end_matches('*').ends_with('?');
        if asks {
            let _ = write!(line, "{{+question on={actor}}} ");
        }
        let thing = self.thing(stage, &hint.thing, &words, &spoken);
        let deed = acts::deed(&spoken);
        let play = acts::play(&Shot {
            deed: deed.as_ref(),
            thing: thing.as_ref().map(|p| (p.0, p.1.as_str())),
            who: actor,
            other: (self.who.len() > 1).then(|| ["b", "a"][d]).filter(|_| !self.who.iter().any(|w| is_beast(head(w)))),
            beast,
            free: self.free,
            id: format!("p{}", self.prop + 1),
            len: words.len(),
            card: self.card,
            last: k + 1 == count && self.n + 1 < story.scenes.len(),
            turn,
            hammer: story.v.actors.contains("icon:hammer"),
        });
        // a mood word decides the acting; otherwise a gesture from the list
        let mood = words.iter().find_map(|w| MOODS.iter().find(|m| m.0.contains(&bare(w).as_str())).map(|m| (bare(w), m))).filter(|m| asks || m.1.2 != "shrug" || turn % 3 == 0);
        let act = Act {
            k,
            actor,
            beast,
            finale,
            face: FACES.iter().map(|x| x.0).find(|f| *f == hint.face),
            pose: POSES.iter().map(|x| x.0).find(|f| *f == hint.pose),
            mood,
            deed,
            play,
            words,
        };
        // nothing else is to be seen
        let quiet = k > 0 && !finale && !self.words_up && !(self.afloat && has(&spoken, ROWS)) && thing.is_none() && !s.contains('*') && !spoken.iter().any(|w| w.parse::<u64>().is_ok());
        line += &self.camera(&act, turn, quiet);
        if !entering {
            line += &self.gesture(&act, turn, &spoken);
        }
        line += &self.words(&act, acts::speech(&act.words).filter(|_| !s.contains('*')));
        line += &act.play.at(act.words.len());
        self.undo += &act.play.undo;
        if self.afloat {
            // nobody runs or kneels in a small boat
            for (from, to) in [("pose=run", "pose=reach"), ("pose=walk", "pose=stand"), ("pose=kneel", "pose=panic"), ("; +speed on=a", ""), ("; +speed on=b", ""), ("{-speed; ", "{")] {
                line = line.replace(from, to);
            }
            if self.saves {
                line = in_need(&line, "b");
            }
        }
        line
    }

    /// The thing that appears, and at which word: the one that was proposed, or the one that the words name.
    fn thing(&self, stage: &mut Stage, hint: &str, words: &[&str], spoken: &[String]) -> Option<(usize, String)> {
        if hint == "none" {
            return None;
        }
        let (v, zoo, who) = (self.story.v, &self.story.zoo, &self.who);
        let proposed = if hint.is_empty() { None } else { hinted(hint, words, v).map(|(i, t)| (i, native(t, zoo))) };
        // "the captain stole a crown": what comes after the verb is what it is about
        let after = || {
            let d = acts::deed(spoken).filter(|d| d.needs_thing() && !d.passive)?;
            best_thing(&words[d.at + 1..], who, &stage.shown, zoo, v).map(|(i, t)| (i + d.at + 1, t))
        };
        let (i, t) = proposed.filter(|h| !twin(&h.1, who) && !stage.shown.contains(&h.1)).or_else(after).or_else(|| best_thing(words, who, &stage.shown, zoo, v))?;
        stage.shown.insert(t.clone());
        let t = if self.old.is_some() { of_old(t, self.old, v) } else { t };
        // "everybody went home" is no house in the middle of a room
        (!(t == "icon:house" && self.bg.starts_with("room") && bare(words[i]).starts_with("home"))).then_some((i, t))
    }

    /// The camera cuts to a face when nothing else is to be seen, and back again.
    fn camera(&mut self, a: &Act, turn: usize, quiet: bool) -> String {
        let hand = self.story.hand;
        if std::mem::take(&mut self.close) {
            return format!("{{cam zoom=1 dur={}}} ", if hand == "calm" { 1.4 } else { 0.02 });
        }
        if let Some((zoom, dur)) = nearer(hand, turn, a.beast).filter(|_| quiet) {
            self.close = true;
            let away: String = self.cards.drain(..).map(|id| format!("{{-{id}}} ")).collect();
            return format!("{away}{{cam zoom={zoom} on={} dur={dur}}} ", a.actor);
        }
        if hand == "wide" && a.k == 0 && self.n > 0 && !self.card && !self.afloat && self.who.len() == 1 {
            // the whole place first, then slowly nearer
            self.close = true;
            return format!("{{cam zoom=1.16 on={} dur=3.4}} ", a.actor);
        }
        String::new()
    }

    /// What the body does when neither a word nor a deed says it.
    fn gesture(&self, a: &Act, turn: usize, spoken: &[String]) -> String {
        let proposed = a.pose.zip(a.face);
        if a.mood.is_some() || a.play.posed && proposed.is_none() {
            return String::new();
        }
        let (pose, face) = proposed.unwrap_or_else(|| {
            if self.grim || has(spoken, GRIM) {
                [("shrug", "worried"), ("think", "worried"), ("stand", "sad"), ("cross", "worried"), ("pointup", "shock")][turn % 5]
            } else {
                [("point", "smug"), ("pointup", "happy"), ("present", "grin"), ("shrug", "worried"), ("think", "sus"), ("hips", "proud"), ("cross", "smug")][turn % 7]
            }
        });
        if a.beast { format!("{{{} hop face={face}}} ", a.actor) } else { format!("{{{} pose={pose} face={face}}} ", a.actor) }
    }

    /// The words of a sentence, and before each of them what happens there. "says": what stands in a bubble.
    fn words(&mut self, a: &Act, says: Option<(usize, String)>) -> String {
        let (n, k, actor, words) = (self.n, a.k, a.actor, &a.words);
        let mut line = String::new();
        let mut shown = false; // a text or a number is up
        let mut in_mark = false;
        for (i, &w) in words.iter().enumerate() {
            if a.play.placed == Some(i) {
                if self.prop > 0 {
                    let _ = write!(line, "{{-p{}}} ", self.prop);
                }
                self.prop += 1;
            }
            line += &a.play.at(i);
            if let Some((_, text)) = says.as_ref().filter(|x| x.0 == i) {
                let _ = write!(line, "{{+bubble on={actor} text=\"{text}\"}} ");
                self.undo += "{-bubble} ";
            }
            // *TEXT ON SCREEN*
            if w.starts_with('*') && !in_mark && let Some((t, _)) = words[i..].join(" ")[1..].split_once('*') {
                let t = t.replace('"', "").trim_end_matches(['.', '!', ',']).to_uppercase();
                line += &if self.story.hand == "calm" { format!("{{\"{t}\" c.top}} {{!ding gain=0.35}} ") } else { format!("{{\"{t}\" c.top stamp}} {{!stamp gain=0.6}} {{cam punch}} ") };
                (in_mark, shown, self.words_up) = (true, true, true);
            }
            if in_mark || w.starts_with('*') {
                // shown, not spoken
                in_mark = !w.trim_end_matches(['.', '!', '?', ',']).ends_with('*') || w.len() < 2;
                continue;
            }
            // the first seconds decide whether somebody stays: the picture changes twice
            if n == 0 && k == 0 && !self.close && i > 0 && i + 1 == words.len().min(5) {
                // near one of two people, the other one would be cut in half
                line += &if self.who.len() > 1 { "{cam zoom=1.1} ".to_string() } else { format!("{{cam on={actor} zoom=1.15}} ") };
                self.close = true;
            }
            // and a long last sentence must not stand still
            if a.finale && words.len() >= 8 && i == words.len() * 3 / 5 {
                let _ = write!(line, "{{{actor} face={}}} ", if a.face == Some("smug") { "grin" } else { "smug" });
            }
            let b = bare(w);
            line += &a.feeling(&b);
            if !shown && let Some((cue, card)) = number(words, i, &format!("{n}{k}")) {
                line += &cue;
                self.cards.push(card);
                shown = true;
            }
            // what is done is seen already
            if !a.deed.as_ref().is_some_and(|d| d.at == i && (a.play.posed || a.play.placed.is_some())) {
                line += &self.effect(actor, &b);
            }
            if a.finale && i + 1 == words.len() {
                line += self.story.end_sound;
            }
            line += w;
            line.push(' ');
        }
        line
    }

    /// Splashes, crowds, speed lines: what a word sets off, each only once in a scene.
    fn effect(&mut self, actor: &str, word: &str) -> String {
        let (bg, two) = (self.bg.as_str(), self.who.len() > 1);
        let fits = |fx: &str| !(fx.contains("water-wave") && bg.starts_with("room")) && !(fx.contains("+crowd") && two);
        let Some((e, fx)) = EFFECTS.iter().enumerate().find(|(e, x)| !self.used.contains(e) && x.0.contains(&word) && fits(x.1)).map(|(e, x)| (e, x.1)) else { return String::new() };
        // a wave as tall as the people hides them
        let wet = ["sea", "deck", "reef", "shore", "marsh"].contains(&head(bg));
        self.used.push(e);
        self.rush = fx.contains("+speed");
        let fx = if wet && fx.contains("water-wave") { "{!splash gain=0.6}".to_string() } else if two { fx.replace("s=1.8", "s=1") } else { fx.replace("c.low s=1.8", "r.low s=1.4") };
        format!("{} ", fx.replace("on=A", &format!("on={actor}")))
    }
}

impl Act<'_> {
    /// How somebody feels at the word that says it.
    fn feeling(&self, word: &str) -> String {
        let Some((_, m)) = self.mood.as_ref().filter(|m| m.0 == word) else { return String::new() };
        // the helper read the whole sentence, the table only one word
        let (face, pose) = (self.face.unwrap_or(m.1), self.pose.filter(|_| !m.2.contains(' ')).unwrap_or(m.2));
        let mut out = if self.beast || self.play.posed { format!("{{{} face={face}}} ", self.actor) } else { format!("{{{} face={face} pose={pose}}} ", self.actor) };
        if !m.3.is_empty() {
            let _ = write!(out, "{{!{} gain=0.6}} ", m.3);
        }
        out
    }
}

/// A year or an amount at the top of the picture: what happens, and the name of the card.
fn number(words: &[&str], i: usize, id: &str) -> Option<(String, String)> {
    let w = words[i];
    let next = |n: usize| words.get(i + n).map(|x| bare(x)).unwrap_or_default();
    // 7:12 is a time, not 712
    let num: String = if w.contains(':') { "" } else { w.trim_start_matches('$') }.chars().filter(char::is_ascii_digit).collect();
    let decimal = w.trim_start_matches('$').parse::<f64>().ok().filter(|_| w.contains('.') && matches!(next(1).as_str(), "million" | "thousand" | "billion"));
    let whole = !num.is_empty() && (w.trim_start_matches('$').starts_with(|c: char| c.is_ascii_digit()) && !w.contains('.') || w.ends_with('.') && w.matches('.').count() == 1);
    if decimal.is_none() && !whole {
        return None;
    }
    // "the year 70" is not 70 of something
    let early = (2..4).contains(&num.len()) && i > 0 && words[i - 1].eq_ignore_ascii_case("year");
    let year = num.len() == 4 && !w.trim_end_matches(',').contains(',') && !w.starts_with('$') && num.parse::<u32>().is_ok_and(|y| (1000..2100).contains(&y));
    if early || year {
        return Some((format!("{{+year#y{id} c.top text={num}}} "), format!("y{id}")));
    }
    if decimal.is_none() && !num.parse::<u64>().is_ok_and(|x| x >= 50 || matches!(next(1).as_str(), "million" | "thousand")) {
        return None;
    }
    let (value, label, pre) = amount(words, i, decimal.or(num.parse().ok()).unwrap_or(0.0));
    Some((format!("{{+count#n{id} c.top n={value:.0} text=\"{label}\"{pre}}} {{!count gain=0.4}} "), format!("n{id}")))
}

/// "674-mile relay" -> 674, "MILES"; "$2 million" -> 2000000, "", and the sign that stands before it.
fn amount(words: &[&str], i: usize, mut value: f64) -> (f64, String, &'static str) {
    let w = words[i];
    let mut label: String = words.get(i + 1).map(|x| x.chars().filter(|c| c.is_alphanumeric() || *c == '-').collect::<String>().to_uppercase()).unwrap_or_default();
    if let Some(m) = match label.as_str() { "MILLION" => Some(1e6), "BILLION" => Some(1e9), "THOUSAND" => Some(1e3), _ => None } {
        value *= m;
        label = words.get(i + 2).map(|x| bare(x).to_uppercase()).unwrap_or_default();
    }
    // "110 miles an hour" is a speed, not a distance
    let after: Vec<String> = words.iter().skip(i + 1).take(3).map(|x| bare(x)).collect();
    match after.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["miles", "an" | "per", "hour"] => label = "MPH".into(),
        ["kilometers", "an" | "per", "hour"] => label = "KM/H".into(),
        _ => {}
    }
    // the unit is in the word itself
    if let Some(unit) = w.split_once('-').map(|x| bare(x.1).to_uppercase()).filter(|u| !u.is_empty() && u.chars().all(char::is_alphabetic)) {
        label = match unit.as_str() { "FOOT" => "FEET".into(), "INCH" => "INCHES".into(), u if u.ends_with('S') => u.into(), u => format!("{u}S") };
    }
    if ["THE", "OF", "A", "AND", "IN", "TO", "AT"].contains(&label.as_str()) {
        label.clear();
    }
    let below = i > 0 && matches!(bare(words[i - 1]).as_str(), "minus" | "negative");
    let pre = if w.starts_with('$') || label == "DOLLARS" { " pre=\"$\"" } else if below { " pre=\"-\"" } else { "" };
    if !pre.is_empty() && label == "DOLLARS" {
        label.clear();
    }
    (value, label, pre)
}
