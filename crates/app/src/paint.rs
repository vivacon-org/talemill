//! The pictures of a painted film: which ones are missing, painting them, and throwing away the ones
//! that nothing needs any more. Every picture is kept, so a film that is made again needs no painter.
use crate::{Episode, Studio};
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeSet;
use studio_domain::painting::{Order, PLACE, drawing, figure, folder, orders, orders_of, part_of, sample};
use studio_domain::ports::{Moving, Wanted};
use studio_domain::shots::is_painted;
use studio_domain::storyboard::{Aspect, Storyboard};
use studio_domain::style::Style;

const NOBODY: &str = "This style needs a painter, and it is not installed yet: Settings, Plug-ins, Painter";

/// Hears what is painted now, and how many are ready and wanted; false stops it.
pub type Brush<'a> = &'a (dyn Fn(&str, usize, usize) -> bool + Sync);

impl Studio {
    /// Tells a storyboard where its pictures are.
    pub(crate) fn placed(&self, mut b: Storyboard, place: &str) -> Storyboard {
        if is_painted(&b.style) {
            b.meta.insert(PLACE.into(), place.into());
        }
        b
    }

    /// Can videos in this style be made here? An error says what is missing, before any work is done.
    pub fn ready_for(&self, style: &Style) -> Result<()> {
        self.artist.ready(style)?;
        if is_painted(style) {
            let painter = self.painter.as_ref().context(NOBODY)?;
            painter.ready()?;
            if style.moves > 0 {
                painter.can_move()?;
            }
        }
        Ok(())
    }

    /// The names of the painted pictures that are there.
    pub fn painted(&self, b: &Storyboard) -> Result<BTreeSet<String>> {
        let Some(folder) = folder(b) else { return Ok(BTreeSet::new()) };
        Ok(self.files.list(&folder)?.into_iter().filter_map(|f| f.name.strip_prefix(&format!("{folder}/")).map(String::from)).collect())
    }

    /// What has to be painted before these films can be made.
    pub fn unpainted(&self, b: &Storyboard, formats: &[Aspect]) -> Result<Vec<Order>> {
        let there = self.painted(b)?;
        Ok(orders(b, formats, &there).into_iter().filter(|o| !there.contains(&o.file)).collect())
    }

    /// Paints what is missing. Answers how many pictures are new.
    pub fn paint(&self, b: &Storyboard, formats: &[Aspect], brush: Brush) -> Result<usize> {
        let there = self.painted(b)?;
        self.paint_these(b, orders(b, formats, &there), &there, brush)
    }

    /// Paints only what is missing for one shot.
    pub fn paint_shot(&self, b: &Storyboard, shot: usize, formats: &[Aspect], brush: Brush) -> Result<usize> {
        let there = self.painted(b)?;
        self.paint_these(b, orders_of(b, shot, formats, &there), &there, brush)
    }

    fn paint_these(&self, b: &Storyboard, orders: Vec<Order>, there: &BTreeSet<String>, brush: Brush) -> Result<usize> {
        if orders.is_empty() {
            return Ok(0);
        }
        let folder = folder(b).context("a painted film needs a place for its pictures")?;
        let all = orders.len();
        let missing: Vec<Order> = orders.into_iter().filter(|o| !there.contains(&o.file)).collect();
        if missing.is_empty() {
            return Ok(0);
        }
        self.make_room();
        for (n, o) in missing.iter().enumerate() {
            let done = all - missing.len() + n;
            if !brush(&o.about, done, all) {
                bail!("stopped");
            }
            self.one(o, &folder, &|| brush(&o.about, done, all)).with_context(|| format!("painting \"{}\"", o.about))?;
        }
        brush("", all, all);
        Ok(missing.len())
    }

    fn one(&self, o: &Order, folder: &str, go_on: &dyn Fn() -> bool) -> Result<()> {
        if o.moves {
            return self.movement(o, folder, go_on);
        }
        let painter = self.painter.as_ref().context(NOBODY)?;
        let mut like = o.like.iter().map(|f| self.files.read(&format!("{folder}/{f}"))?.with_context(|| format!("{f} is not painted"))).collect::<Result<Vec<_>>>()?;
        if o.eyes {
            // where somebody stands is known already
            like.extend(self.files.read(&format!("{folder}/{}", figure(&o.like[0])))?);
        }
        let mut w = Wanted { words: o.words.clone(), width: o.width, height: o.height, seed: o.seed, like, large: o.large, face: o.eyes };
        let mut p = painter.paint(&w, go_on)?;
        if o.someone && p.figure.is_empty() {
            // nobody can be found in it: another try, and then it stays as it is
            w.seed += 1_000_003;
            let again = painter.paint(&w, go_on)?;
            if !again.figure.is_empty() {
                p = again;
            }
        }
        // the picture comes last: when it is there, everything is
        if !p.figure.is_empty() {
            self.files.write(&format!("{folder}/{}", figure(&o.file)), &p.figure)?;
        }
        self.files.write(&format!("{folder}/{}", o.file), &p.picture)
    }

    /// All drawings of a movement, and at the end the list of them.
    fn movement(&self, o: &Order, folder: &str, go_on: &dyn Fn() -> bool) -> Result<()> {
        let read = |f: &String| self.files.read(&format!("{folder}/{f}"))?.with_context(|| format!("{f} is not painted"));
        let picture = read(o.like.first().context("which picture shall move?")?)?;
        let like = o.like.get(1).map(read).transpose()?.unwrap_or_default();
        let m = Moving { picture, words: o.words.clone(), shows: o.shows.clone(), like, width: o.width, height: o.height, seed: o.seed, large: o.large };
        let r = self.painter.as_ref().context(NOBODY)?.moves(&m, go_on)?;
        ensure!(!r.shown.is_empty() && r.shown.iter().all(|n| *n < r.drawings.len()), "the painter forgot a drawing");
        for (n, d) in r.drawings.iter().enumerate() {
            self.files.write(&format!("{folder}/{}", drawing(&o.file, n)), d)?;
        }
        let list: Vec<String> = r.shown.iter().map(usize::to_string).collect();
        self.files.write(&format!("{folder}/{}", o.file), list.join(" ").as_bytes())
    }

    /// Throws away the pictures that no film of this video shows any more.
    pub fn tidy_painted(&self, e: &Episode, b: &Storyboard) -> Result<()> {
        let Some(folder) = folder(b).filter(|_| b.meta.get(PLACE) == Some(&e.place)) else { return Ok(()) };
        let there = self.painted(b)?;
        let needed: BTreeSet<String> = orders(b, &[Aspect::Tall, Aspect::Wide], &there).into_iter().flat_map(|o| [figure(&o.file), o.file]).collect();
        // drawings took a long time: they stay as long as their picture, also if another shot moves now
        let old = |f: &str| !needed.iter().any(|n| n.ends_with(".jpg") && part_of(f, n));
        for f in there.iter().filter(|f| !needed.contains(*f) && old(f)) {
            self.files.remove(&format!("{folder}/{f}"))?;
        }
        Ok(())
    }

    /// The picture that shows a painted style on its card.
    pub fn paint_sample(&self, style: &Style, brush: Brush) -> Result<usize> {
        // a card stands still
        let b = self.sample(&Style { moves: 0, ..style.clone() })?;
        self.paint(&b, &[Aspect::Tall], brush)
    }

    pub(crate) fn sample_place(style: &Style) -> String {
        sample(&style.id)
    }
}
