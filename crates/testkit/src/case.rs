//! 'studio test': the cases in tests/cases. A case is a small text file: a script, and what
//! must be true for the video made from it. Everything but the script has a default.
use crate::picture::Picture;
use crate::{Kit, fingerprint, list};
use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use studio_app::Episode;
use studio_domain::lint::Level;
use studio_domain::ports::Artist;
use studio_domain::review::plain;
use studio_domain::script::{Script, parse, print};
use studio_domain::storyboard::{ActorTrack, Aspect, Storyboard};

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Case {
    /// The name of the file.
    #[serde(skip)]
    pub name: String,
    /// A file, seen from the folder of the project, or the text itself. Empty = the file with
    /// the name of the case in tests/scripts. Plain narration is staged by the rules first.
    pub script: String,
    /// The kind of video, for plain narration (packs/kinds).
    pub kind: String,
    /// Another style than the script asks for.
    pub style: String,
    /// Draws the pictures once for each of these styles; "all" = all that come with the studio.
    pub styles: Vec<String>,
    /// How long it is. Without it: what the platforms pay for, see docs/EARNING.md.
    pub seconds: Option<(f32, f32)>,
    pub words_per_second: (f32, f32),
    /// Smallest score of the review, of 100, in both formats.
    pub score: f32,
    /// 9, or [6, 12].
    pub scenes: Option<Count>,
    /// Words that must stand in the picture.
    pub shows: Vec<String>,
    /// Words that must be said, one after the other.
    pub says: Vec<String>,
    /// Checks of the review that may say FIX, by their names.
    pub allow: Vec<String>,
    /// Moments that must look like the picture in tests/golden: 2.4, or "7.5 wide".
    pub pictures: Vec<Moment>,
}

impl Default for Case {
    fn default() -> Self {
        Self {
            name: String::new(),
            script: String::new(),
            kind: "story".into(),
            style: String::new(),
            styles: vec![],
            seconds: None,
            words_per_second: (1.7, 3.3),
            score: 80.0,
            scenes: None,
            shows: vec![],
            says: vec![],
            allow: vec![],
            pictures: vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
pub enum Count {
    One(usize),
    Between(usize, usize),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Moment {
    Tall(f32),
    Named(String),
}

impl Moment {
    fn read(&self) -> Result<(f32, Aspect)> {
        Ok(match self {
            Self::Tall(t) => (*t, Aspect::Tall),
            Self::Named(s) => {
                let (t, a) = s.split_once(' ').unwrap_or((s, "tall"));
                ensure!(["tall", "wide"].contains(&a), "a picture is \"7.5 wide\" or 7.5, not \"{s}\"");
                (t.parse().with_context(|| format!("\"{s}\" does not begin with a time"))?, if a == "wide" { Aspect::Wide } else { Aspect::Tall })
            }
        })
    }
}

/// How one case went.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub name: String,
    /// "71 s, 2.8 words/s, score 94"
    pub facts: String,
    pub pictures: usize,
    /// Pictures that were taken with --accept.
    pub taken: usize,
    pub problems: Vec<String>,
}

/// One picture to draw and to compare.
struct Shot {
    row: usize,
    board: Arc<Storyboard>,
    at: f32,
    aspect: Aspect,
    file: String,
    /// It shows a style: it must have people, words and a caption.
    look: bool,
}

/// Full-size pictures would take long, and the noise of the paper would be most of the file.
const SCALE: f32 = 0.5;
const NARROW: usize = 180;

/// What came out of a run.
#[derive(Debug, Clone, Default)]
pub struct Proof {
    pub rows: Vec<Row>,
    /// Golden pictures that belong to no case any more. Only a run of all cases knows them.
    pub unused: Vec<PathBuf>,
}

/// Runs all cases whose name has the words of "only". With "accept" the new pictures are
/// taken as the right ones.
pub fn run(project: &Path, only: &str, accept: bool) -> Result<Proof> {
    let kit = Kit::at(project, None)?;
    let wanted = |name: &str| only.split_whitespace().all(|w| name.contains(w));
    let (mut rows, mut shots): (Vec<Row>, Vec<Shot>) = (vec![], vec![]);
    let mut readable = true;
    for f in list(&project.join("tests/cases")).into_iter().filter(|f| f.extension().is_some_and(|e| e == "toml")) {
        let name = f.file_stem().and_then(|n| n.to_str()).unwrap_or("").replace('-', " ");
        let case = match Case::read(&f, &name) {
            Ok(c) => c,
            Err(e) => {
                readable = false;
                rows.push(Row { name, problems: vec![format!("{e:#}")], ..Default::default() });
                continue;
            }
        };
        let looks = case.looks(&kit);
        // first the video as it is; its pictures only when it has no list of styles
        let whole = std::iter::once(String::new()).chain(looks.iter().cloned());
        for (i, style) in whole.enumerate() {
            let mut row = Row { name: format!("{name} {style}").trim().into(), ..Default::default() };
            if !wanted(&row.name) {
                continue;
            }
            let board = if i == 0 { case.check(&kit, project, &mut row) } else { case.open(&kit, project, &style).and_then(|e| kit.studio.board(&e)) };
            match board.and_then(|b| case.shots(&row.name, rows.len(), Arc::new(b))) {
                Ok(s) if i > 0 || looks.is_empty() => shots.extend(s),
                Ok(_) => {}
                Err(e) => {
                    readable = false;
                    row.problems.push(format!("{e:#}"));
                }
            }
            rows.push(row);
        }
    }
    ensure!(!rows.is_empty(), "no case in tests/cases has '{only}' in its name");
    compare(&kit, project, &shots, accept, &mut rows)?;
    let known: BTreeSet<&str> = shots.iter().map(|s| s.file.as_str()).collect();
    let golden = list(&project.join("tests/golden")).into_iter().filter(|f| f.extension().is_some_and(|e| e == "png"));
    let unused = golden.filter(|f| readable && only.is_empty() && !known.contains(f.file_name().and_then(|n| n.to_str()).unwrap_or(""))).collect();
    Ok(Proof { rows, unused })
}

/// "looks-sticker-2.4.png"
fn file_name(row: &str, t: f32, a: Aspect) -> String {
    format!("{}-{t}{}.png", row.replace(' ', "-"), if a == Aspect::Wide { "-wide" } else { "" })
}

/// Draws everything twice and compares it with tests/golden.
fn compare(kit: &Kit, project: &Path, shots: &[Shot], accept: bool, rows: &mut [Row]) -> Result<()> {
    let (golden, out) = (project.join("tests/golden"), project.join("output/test"));
    // what an older run found is not true any more
    for f in list(&out).into_iter().filter(|f| f.extension().is_some_and(|e| e == "png")) {
        std::fs::remove_file(f)?;
    }
    let draw = |artist: &dyn Artist, s: &Shot| -> Result<(Picture, u64, Vec<String>)> {
        let f = artist.frame(&s.board, s.aspect, s.at, SCALE)?;
        Ok((Picture::small(&f, NARROW).plain(), fingerprint(0, &f.rgba), f.boxes.into_iter().map(|b| b.0).collect()))
    };
    let first: Vec<_> = shots.par_iter().map(|s| draw(kit.studio.artist.as_ref(), s)).collect();
    // once more, the other way round, by an art engine that has drawn nothing yet
    let new = kit.new_artist()?;
    let mut second: Vec<_> = shots.par_iter().rev().map(|s| draw(&new, s)).collect();
    second.reverse();
    for ((s, a), b) in shots.iter().zip(first).zip(second) {
        let row = &mut rows[s.row];
        row.pictures += 1;
        let ((pic, print, boxes), (_, again, _)) = (a?, b?);
        let mut bad = |t: String| row.problems.push(format!("the picture at {} s{}: {t}", s.at, if s.aspect == Aspect::Wide { ", wide" } else { "" }));
        if print != again {
            bad("drawing it twice gave two different pictures".into());
        }
        if s.look {
            let person = |b: &str| b.strip_prefix("actor/").is_some_and(|id| s.board.scenes.iter().flat_map(|x| &x.actors).any(|a| a.id == id && a.kind == "person"));
            for (there, name) in [(boxes.iter().any(|b| person(b)), "nobody is in it"), (boxes.iter().any(|b| b.starts_with("text/")), "it has no words"), (boxes.iter().any(|b| b == "caption"), "it has no caption")] {
                if !there {
                    bad(name.into());
                }
            }
        }
        let file = golden.join(&s.file);
        let look = out.join(&s.file);
        let old = file.exists().then(|| Picture::read(&file)).transpose()?;
        let Some(old) = old else {
            if accept {
                pic.save(&file)?;
                row.taken += 1;
            } else {
                pic.save(&look)?;
                bad(format!("there is no golden picture yet. Look at output/test/{}, then: studio test --accept", s.file));
            }
            continue;
        };
        let d = old.compare(&pic);
        if d.as_ref().is_some_and(|d| d.is_small()) {
            continue;
        }
        if accept {
            pic.save(&file)?;
            row.taken += 1;
            continue;
        }
        Picture::side_by_side(&old, &pic).save(&look)?;
        let what = d.map_or_else(|| format!("it has another size, {}x{}", pic.width, pic.height), |d| d.text());
        bad(format!("{what} -> output/test/{} (old | new | difference)", s.file));
    }
    Ok(())
}

impl Case {
    pub fn read(file: &Path, name: &str) -> Result<Self> {
        let c: Self = toml::from_str(&std::fs::read_to_string(file)?).with_context(|| file.display().to_string())?;
        Ok(Self { name: name.into(), ..c })
    }

    /// The styles its pictures are drawn in; none = only the one of the script.
    fn looks(&self, kit: &Kit) -> Vec<String> {
        if self.styles.iter().any(|s| s == "all") {
            // the ones of the user are not part of the studio, and another engine has its own tests
            return kit.studio.styles().into_iter().filter(|s| s.engine.is_empty()).map(|s| s.id).filter(|s| !s.starts_with("my-")).collect();
        }
        self.styles.clone()
    }

    fn shots(&self, row_name: &str, row: usize, board: Arc<Storyboard>) -> Result<Vec<Shot>> {
        // the user deleted this style for good: there is nothing to compare any more
        if board.meta.get("style").is_some_and(|s| !s.is_empty() && *s != board.style.id) {
            return Ok(vec![]);
        }
        self.pictures
            .iter()
            .map(|m| {
                let (at, aspect) = m.read()?;
                ensure!((0.0..board.duration).contains(&at), "there is no picture at {at} s, the video ends at {:.1} s", board.duration);
                Ok(Shot { row, at, aspect, file: file_name(row_name, at, aspect), board: board.clone(), look: !self.styles.is_empty() })
            })
            .collect()
    }

    /// The script as a video of a studio made of fakes.
    fn open(&self, kit: &Kit, project: &Path, style: &str) -> Result<Episode> {
        let file_name = self.name.replace(' ', "-");
        let text = if self.script.contains('\n') {
            self.script.clone()
        } else {
            let own = |e: &str| project.join("tests/scripts").join(format!("{file_name}.{e}"));
            let f = if !self.script.is_empty() { project.join(&self.script) } else if own("vs").exists() { own("vs") } else { own("txt") };
            std::fs::read_to_string(&f).with_context(|| f.display().to_string())?
        };
        let mut s = if text.lines().any(|l| l.starts_with("==") || l.starts_with("<<")) {
            parse(&text)?
        } else {
            let kind = kit.studio.kind(&self.kind);
            ensure!(kind.id == self.kind, "there is no kind '{}'", self.kind);
            let text = studio_app::story::outline(&self.name, &text, !matches!(kind.play.as_str(), "story" | "photos"));
            let mut s = kit.studio.stage_as(&kind, &text, &kit.channel()?, &[], &kit.studio.pictures_for(&text, &|_| true)?)?;
            // plain narration does not say where its facts come from
            if s.sources.is_empty() && s.get("own").is_empty() {
                s.sources.push("tests".into());
            }
            s
        };
        if !style.is_empty() {
            ensure!(kit.studio.style(style).id == style, "there is no style '{style}'");
            s.meta.insert("style".into(), style.into());
        }
        kit.open(&studio_app::channels::slug(&file_name, 8), &print(&s))
    }

    /// Everything that can be said without a picture to compare with.
    fn check(&self, kit: &Kit, project: &Path, row: &mut Row) -> Result<Storyboard> {
        let e = self.open(kit, project, &self.style)?;
        let wrong: Vec<String> = kit.studio.lint(&e).into_iter().filter(|f| f.level == Level::Error).map(|f| f.message).collect();
        ensure!(wrong.is_empty(), "{}", wrong.join("; "));
        let b = kit.studio.plan(&e)?;
        let mut bad = captions(&e.script, &b);
        let n = b.words.len() as f32;
        let pace = n / b.words.last().map_or(1.0, |w| w.end);
        let (from, to) = self.seconds.unwrap_or(match e.script.get("length") {
            "quick" => (12.0, 45.0),
            "long" => (480.0, 1200.0),
            _ => (61.0, 180.0),
        });
        if b.duration < from || b.duration > to {
            bad.push(format!("it is {:.1} s long, not {from} to {to}", b.duration));
        }
        let (slow, fast) = self.words_per_second;
        if pace < slow || pace > fast {
            bad.push(format!("it has {pace:.2} words per second, not {slow} to {fast}"));
        }
        if let Some(c) = self.scenes {
            let (few, many) = match c {
                Count::One(n) => (n, n),
                Count::Between(a, b) => (a, b),
            };
            if !(few..=many).contains(&b.scenes.len()) {
                bad.push(format!("it has {} scenes, not {few}{}", b.scenes.len(), if many > few { format!(" to {many}") } else { String::new() }));
            }
        }
        let shown = shown(&b);
        bad.extend(self.shows.iter().filter(|w| !shown.contains(&loud(w))).map(|w| format!("\"{w}\" is never in the picture")));
        let said = format!(" {} ", plain(&e.script.narration()).join(" "));
        bad.extend(self.says.iter().filter(|w| !said.contains(&format!(" {} ", plain(w).join(" ")))).map(|w| format!("\"{w}\" is never said")));
        let mut score = 100f32;
        for a in [Aspect::Tall, Aspect::Wide].into_iter().filter(|a| e.script.get("formats").is_empty() || e.script.get("formats").contains(a.name())) {
            let r = kit.studio.check_plan(&e, &b, a)?;
            score = score.min(r.score());
            if r.score().round() < self.score {
                bad.push(format!("the review gives it {:.0} points in the {} format, not {:.0}", r.score(), a.name(), self.score));
            }
            // somebody's own story is its own source
            let may = |n: &str| self.allow.iter().any(|a| a == n) || n == "sources" && !e.script.get("own").is_empty();
            bad.extend(r.checks.iter().filter(|c| c.score <= 0.0 && !may(&c.name)).map(|c| format!("FIX {} ({}): {}, better {}", c.name, a.name(), c.value, c.target)));
        }
        row.facts = format!("{:.0} s, {pace:.1} words/s, {} scenes, score {score:.0}", b.duration, b.scenes.len());
        row.problems.extend(bad);
        Ok(b)
    }
}

/// Every word stands in the captions while it is said: in the order of the script, one after
/// the other, and none is lost.
pub fn captions(s: &Script, b: &Storyboard) -> Vec<String> {
    let want: Vec<&str> = s.scenes.iter().flat_map(|x| &x.lines).flat_map(|l| &l.words).map(|w| w.text.as_str()).collect();
    let got: Vec<&str> = b.words.iter().map(|w| w.text.as_str()).collect();
    let mut bad = vec![];
    if want != got {
        let i = want.iter().zip(&got).position(|(a, b)| a != b).unwrap_or(want.len().min(got.len()));
        bad.push(format!("the captions have {} words, the script has {}; they differ from word {} on (\"{}\")", got.len(), want.len(), i + 1, want.get(i).or(got.get(i)).unwrap_or(&"")));
    }
    if let Some(w) = b.words.iter().find(|w| w.end <= w.start || w.start < 0.0 || w.end > b.duration) {
        bad.push(format!("the caption \"{}\" has no time of its own ({:.2} to {:.2} s)", w.text, w.start, w.end));
    }
    if let Some(w) = b.words.windows(2).find(|w| w[1].start < w[0].end - 0.001) {
        bad.push(format!("two captions overlap at {:.2} s: \"{}\" and \"{}\"", w[1].start, w[0].text, w[1].text));
    }
    bad
}

/// Everything that can be read in the picture, except the captions.
fn shown(b: &Storyboard) -> String {
    // what is gone at once was never seen
    let seen = |a: &&ActorTrack| a.exit.is_none_or(|e| e - a.enter > 0.3);
    let mut out = String::new();
    for s in &b.scenes {
        let args = s.actors.iter().filter(seen).flat_map(|a| std::iter::once(&a.args).chain(a.changes.iter().map(|c| &c.args)));
        for v in args.chain([&s.args]).flat_map(|a| a.values()) {
            out += v;
            out += " / ";
        }
        if s.bg == "chat" {
            s.said.iter().for_each(|l| out += &format!("{} / ", l.text));
        }
    }
    loud(&out)
}

/// "THE|PLAN" and "the plan", "20,000" and "20000" are the same to somebody who reads.
fn loud(t: &str) -> String {
    t.to_uppercase().replace(',', "").replace('|', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}
