//! Bodies that touch: dominoes, a board full of pegs, a pile of blocks. Rapier works out the
//! contacts, with a fixed step and always in the same order.
use crate::num::{Rng, log};
use crate::track::{Body, Pose, Run, Unit, What};
use crate::{Args, data, num};
use rapier2d_f64::prelude::*;

struct Stage {
    w: PhysicsWorld,
    bodies: Vec<(RigidBodyHandle, Body)>,
    every: f64,
    steps: usize,
}

impl Stage {
    /// "small": how large the small things are; the solver measures its mistakes with it.
    fn new(gravity: (f64, f64), small: f64, every: f64, steps: usize) -> Self {
        let mut w = PhysicsWorld::new();
        w.gravity = Vector::new(gravity.0, gravity.1);
        w.integration_parameters.dt = every / steps as f64;
        w.integration_parameters.length_unit = small;
        w.integration_parameters.num_solver_iterations = 8;
        Self { w, bodies: vec![], every, steps }
    }
    /// Contacts give way like springs; these are stiffer, for things that must not sink in.
    fn hard(&mut self, swings: f64) {
        self.w.integration_parameters.contact_softness.natural_frequency = swings;
        self.w.integration_parameters.static_contact_softness.natural_frequency = swings * 2.0;
    }
    fn wall(&mut self, at: (f64, f64), half: (f64, f64), turn: f64, friction: f64) {
        self.w.insert(RigidBodyBuilder::fixed().translation(Vector::new(at.0, at.1)).rotation(turn), ColliderBuilder::cuboid(half.0, half.1).friction(friction).restitution(0.0));
    }
    fn add(&mut self, what: &str, size: (f64, f64), b: RigidBodyBuilder, c: ColliderBuilder) -> usize {
        let (h, _) = self.w.insert(b, c);
        self.bodies.push((h, Body::new(what, size, self.every)));
        self.bodies.len() - 1
    }
    fn pose(&self, i: usize) -> Pose {
        let b = &self.w.bodies[self.bodies[i].0];
        Pose { x: b.translation().x, y: b.translation().y, turn: b.rotation().angle() }
    }
    fn film(&mut self) {
        for i in 0..self.bodies.len() {
            let p = self.pose(i);
            self.bodies[i].1.way.push(p);
        }
    }
    fn go(&mut self) {
        (0..self.steps).for_each(|_| self.w.step());
    }
    /// Smaller or larger steps from now on: large things move slowly for their size.
    fn steps(&mut self, n: usize) {
        self.steps = n;
        self.w.integration_parameters.dt = self.every / n as f64;
    }
}

/// A domino is this many times as tall as it is thick and as it is wide.
pub const SLIM: f64 = 8.0;
const WIDE: f64 = 2.0;
/// Kilograms per cubic metre: hard plastic, about as heavy as water.
const STUFF: f64 = 1100.0;

/// Steps for one picture, when the large ones fall.
const FEWEST: usize = 4;

/// Every domino is "grow" times as large as the one before.
pub fn dominoes(a: &Args) -> Run {
    let n = num(a, "n", 13.0).clamp(2.0, 20.0) as usize;
    let grow = num(a, "grow", 1.5).clamp(1.0, 3.0);
    let first = num(a, "first", 0.05).clamp(0.01, 2.0);
    let g = data::world(a.get("on").map_or("earth", String::as_str)).gravity;
    let tall: Vec<f64> = (0..n).map(|i| first * grow.powi(i as i32)).collect();
    let last = tall[n - 1];
    let mut s = Stage::new((0.0, -g), first, 1.0 / 200.0, 20);
    s.hard(120.0);
    let mut x = 0.0;
    let mass = |h: f64| STUFF * h * h / SLIM * h / WIDE;
    s.wall((0.0, -last), (last * 60.0, last), 0.0, 0.7);
    for (i, h) in tall.iter().enumerate() {
        let (thick, high) = (h / SLIM / 2.0, h / 2.0);
        let b = RigidBodyBuilder::dynamic().translation(Vector::new(x, high)).can_sleep(false).ccd_enabled(true);
        s.add("domino", (thick * 2.0, *h), b, ColliderBuilder::cuboid(thick, high).mass(mass(*h)).friction(0.2).restitution(0.2));
        // room to swing before it meets the next one
        x += thick + h * 0.6 + tall.get(i + 1).map_or(0.0, |k| k / SLIM / 2.0);
    }
    // a finger tips the first one a little over its edge
    let (h, m) = (first, mass(first));
    let half = (h * h + h * h / SLIM / SLIM).sqrt() / 2.0;
    let lift = m * g * (half - h / 2.0) * 1.3;
    let around_edge = m * half * half * 4.0 / 3.0;
    let w = -(2.0 * lift / around_edge).sqrt();
    let start = 60;
    let mut r = Run::default();
    let mut down = vec![None::<usize>; n];
    let mut hit = vec![false; n];
    let most = ((6.0 + 4.0 * (last / g).sqrt() * 4.0) * 200.0) as usize;
    let mut end = most;
    for f in 0..most {
        if f == start {
            let b = &mut s.w.bodies[s.bodies[0].0];
            b.set_linvel(Vector::new(-w * h / 2.0, 0.0), true);
            b.set_angvel(w, true);
        }
        s.film();
        s.go();
        let t = (f + 1) as f64 * s.every;
        let latest = down.iter().flatten().count();
        s.steps(((20.0 * (first / tall[latest.saturating_sub(2)]).sqrt()).ceil() as usize).clamp(FEWEST, 20));
        for i in 0..n {
            let turn = -s.pose(i).turn;
            if turn > 0.35 && down[i].is_none() {
                down[i] = Some(f);
                r.event(t, What::Topple, i, 0.15 + 0.85 * i as f64 / n as f64);
            }
            if i + 1 == n && turn > 1.35 && !hit[i] {
                hit[i] = true;
                r.event(t, What::Hit, i, 1.0);
                end = f + 160;
            }
        }
        // the chain has stopped: nothing new for as long as the next one would need
        let newest = down.iter().flatten().max().copied().unwrap_or(start);
        let fallen = down.iter().flatten().count();
        let patience = 200.0 * (1.0 + 5.0 * (tall[fallen.min(n - 1)] / g).sqrt());
        if f > end || (f as f64) > newest as f64 + patience {
            break;
        }
    }
    let fell = down.iter().flatten().count();
    r.bodies = s.bodies.into_iter().map(|b| b.1).collect();
    r.seconds = (r.bodies[0].way.len() - 1) as f64 * r.bodies[0].every;
    let moved = r.events.last().map_or(r.seconds, |e| e.t);
    let push = lift;
    // the middle of the last one sinks from half of its height to half of its thickness
    let fallen = mass(last) * g * (last - last / SLIM) / 2.0;
    r.number("n", n as f64, Unit::Count);
    r.number("grow", grow, Unit::Times);
    r.number("first", first, Unit::Length);
    r.number("last", last, Unit::Length);
    r.number("mass", mass(last), Unit::Kilos);
    r.number("first_mass", mass(first), Unit::Kilos);
    r.number("fell", fell as f64, Unit::Count);
    r.number("stood", (n - fell) as f64, Unit::Count);
    r.number("time", moved - start as f64 * 0.005, Unit::Seconds);
    r.number("push", push, Unit::Energy);
    r.number("energy", fallen, Unit::Energy);
    r.number("times", fallen / push, Unit::Times);
    for (key, id) in [("to_pisa", "pisa"), ("to_eiffel", "eiffel"), ("to_burj", "burj"), ("to_everest", "everest")] {
        let high = data::place(id).map_or(1.0, |p| p.height);
        if grow > 1.01 {
            r.number(key, (log(high / first) / log(grow)).ceil() + 1.0, Unit::Count);
        }
    }
    r.moment = moved;
    r
}

/// Balls fall through rows of pegs. At every peg it is left or right; where they land is
/// counted by physics, not by a formula.
pub fn galton(a: &Args) -> Run {
    let rows = num(a, "rows", 10.0).clamp(4.0, 14.0) as usize;
    let balls = num(a, "balls", 200.0).clamp(1.0, 400.0) as usize;
    // every ball meets only pegs, so that each one decides for itself
    let alone = InteractionGroups::new(Group::GROUP_2, Group::GROUP_1, InteractionTestMode::And);
    let mut luck = Rng(num(a, "seed", 7.0) as u64);
    let (gap, down) = (0.04, 0.038);
    let (peg, ball) = (0.004, 0.0145);
    let g = 9.80665;
    let mut r = Run::default();
    let side = (rows as f64 / 2.0 + 0.5) * gap;
    for row in 0..rows {
        // more pegs than the balls need, as on a real board
        let n = rows + row % 2;
        r.lines.extend((0..=n).map(|k| vec![((k as f64 - n as f64 / 2.0) * gap, -(row as f64) * down)]));
    }
    let floor = -(rows as f64 - 0.4) * down;
    // no ball feels another one, so a few of them share a board: many at once would only
    // make Rapier look for contacts that do not count
    let pegs = &r.lines;
    let board = |starts: &[f64]| {
        let mut s = Stage::new((0.0, -g), ball, 1.0 / 60.0, 8);
        for k in [-1.0, 1.0] {
            s.wall((k * (side + 0.05), 0.0), (0.05, 2.0), 0.0, 0.1);
        }
        for p in pegs {
            s.w.insert(RigidBodyBuilder::fixed().translation(Vector::new(p[0].0, p[0].1)), ColliderBuilder::ball(peg).friction(0.1).restitution(0.3).collision_groups(InteractionGroups::new(Group::GROUP_1, Group::all(), InteractionTestMode::And)));
        }
        for x in starts {
            let b = RigidBodyBuilder::dynamic().translation(Vector::new(*x, down * 1.6)).can_sleep(false);
            s.add("ball", (ball * 2.0, ball * 2.0), b, ColliderBuilder::ball(ball).mass(0.004).friction(0.1).restitution(0.3).collision_groups(alone));
        }
        let mut ways: Vec<Vec<Pose>> = (0..starts.len()).map(|i| vec![s.pose(i)]).collect();
        for _ in 0..60 * 20 {
            s.go();
            let mut falling = false;
            for (i, w) in ways.iter_mut().enumerate() {
                if w[w.len() - 1].y >= floor {
                    w.push(s.pose(i));
                    falling = true;
                }
            }
            if !falling {
                break;
            }
        }
        ways
    };
    let starts: Vec<f64> = (0..balls).map(|_| (luck.unit() - 0.5) * ball * 0.9).collect();
    // every board is a world of its own: it does not matter which one is ready first
    let paths: Vec<Vec<Pose>> = std::thread::scope(|t| {
        let work: Vec<_> = starts.chunks(40).map(|some| t.spawn(|| some.chunks(8).flat_map(&board).collect::<Vec<_>>())).collect();
        work.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    let pause = 6; // pictures between two balls
    let across = 3; // balls side by side in a bin
    // the bins fill up in the order in which the balls arrive
    let mut order: Vec<(usize, usize)> = (0..balls).map(|i| (i * pause + paths[i].len() - 1, i)).collect();
    order.sort();
    let mut bins = vec![0usize; rows + 1];
    // (which bin, from where, since which picture)
    let mut landed: Vec<(usize, usize, Pose, usize)> = vec![(0, 0, Pose::default(), 0); balls];
    for (f, i) in &order {
        let p = paths[*i][paths[*i].len() - 1];
        let bin = ((p.x / gap + rows as f64 / 2.0).round().max(0.0) as usize).min(rows);
        landed[*i] = (bin, bins[bin], p, *f);
        bins[bin] += 1;
        r.event(*f as f64 / 60.0, What::Pass, *i, 0.2);
    }
    let f = order.last().map_or(0, |o| o.0);
    // the bins are as deep as the fullest one needs
    let layers = bins.iter().max().copied().unwrap_or(1).div_ceil(across).max(4) as f64;
    let pitch = (rows as f64 * down * 0.6 / layers).min(ball * 1.9);
    let bottom = floor - (layers + 1.0) * pitch;
    let long = f + 60;
    for (i, path) in paths.into_iter().enumerate() {
        let (bin, nth, from, since) = landed[i];
        let x = (bin as f64 - rows as f64 / 2.0) * gap + ((nth % across) as f64 - (across - 1) as f64 / 2.0) * gap * 0.29;
        let rest = bottom + ((nth / across) as f64 + 0.5) * pitch;
        let mut way = vec![path[0]; i * pause];
        way.extend(path);
        // inside the bin it only drops onto the pile
        for k in way.len()..long {
            let t = (k - since) as f64 / 60.0;
            let q = (t / 0.12).min(1.0);
            way.push(Pose { x: from.x + (x - from.x) * q, y: (from.y - 0.5 * g * t * t - 0.9 * t).max(rest), turn: 0.0 });
        }
        let size = (pitch.min(gap * 0.29)).max(ball);
        r.bodies.push(Body { what: "ball".into(), size: (size, ball * 2.0), every: 1.0 / 60.0, way });
    }
    let total: usize = bins.iter().sum();
    let most = bins.iter().max().copied().unwrap_or(0);
    let mean = bins.iter().enumerate().map(|(i, b)| (i * b) as f64).sum::<f64>() / total.max(1) as f64;
    r.number("balls", balls as f64, Unit::Count);
    r.number("rows", rows as f64, Unit::Count);
    r.number("bins", (rows + 1) as f64, Unit::Count);
    r.number("most", most as f64, Unit::Count);
    r.number("edges", (bins[0] + bins[rows]) as f64, Unit::Count);
    r.number("edge", bins[0].min(bins[rows]) as f64, Unit::Count);
    let mid = rows / 2;
    let middle: usize = bins[mid - 1..=mid + 1].iter().sum();
    r.number("middle", middle as f64, Unit::Count);
    r.number("part", 100.0 * middle as f64 / total.max(1) as f64, Unit::Percent);
    r.number("mean", mean, Unit::Count);
    r.number("shift", (mean - rows as f64 / 2.0).abs(), Unit::Count);
    r.number("ways", 2f64.powi(rows as i32), Unit::Count);
    for (i, b) in bins.iter().enumerate() {
        r.number(&format!("bin{i:02}"), *b as f64, Unit::Count);
    }
    r.number("pitch", pitch, Unit::Length);
    r.number("bottom", bottom, Unit::Length);
    r.number("floor", floor, Unit::Length);
    r.seconds = (long - 1) as f64 / 60.0;
    r.moment = f as f64 / 60.0;
    r
}

/// How far a pile of blocks can lean over the edge of a table (article "Block-stacking
/// problem"). First the blocks are pushed out one after the other, then Rapier says
/// whether the pile stands; a little more, and it does not.
pub fn stack(a: &Args) -> Run {
    let n = num(a, "n", 5.0).clamp(1.0, 12.0) as usize;
    let more = num(a, "more", 0.0).clamp(0.0, 0.5);
    let (wide, high) = (0.2, 0.06);
    let every = 1.0 / 120.0;
    // how far the block "k" from the top sticks out over the next one, a hair less than allowed
    let out = |k: usize| wide / (2.0 * k as f64) * 0.985;
    let place = |k: usize, stage: f64| -> f64 {
        // blocks below k that have moved carry it along
        (k..=n).map(|j| out(j) * (stage - (j - 1) as f64).clamp(0.0, 1.0)).sum::<f64>()
    };
    let y = |k: usize| (n - k) as f64 * high + high / 2.0;
    let mut r = Run::default();
    let each = 0.8;
    let slow = |q: f64| q * q * (3.0 - 2.0 * q);
    let frames = (n as f64 * each / every) as usize;
    let mut bodies: Vec<Body> = (0..n).map(|_| Body::new("block", (wide, high), every)).collect();
    for f in 0..=frames {
        let q = f as f64 * every / each;
        let stage = q.floor() + slow(q.fract());
        for k in 1..=n {
            bodies[k - 1].way.push(Pose { x: place(k, stage) - wide / 2.0, y: y(k), turn: 0.0 });
        }
    }
    (1..=n).for_each(|k| r.event(k as f64 * each, What::Pass, k - 1, 0.3));
    let over: f64 = (1..=n).map(out).sum();
    // Rapier has the last word
    let mut s = Stage::new((0.0, -9.80665), 0.01, every, 40);
    s.w.integration_parameters.num_solver_iterations = 16;
    s.hard(400.0);
    s.wall((-1.0, -0.5), (1.0, 0.5), 0.0, 0.6);
    s.wall((0.0, -2.0), (4.0, 0.5), 0.0, 0.6);
    for k in 1..=n {
        let b = RigidBodyBuilder::dynamic().translation(Vector::new(place(k, n as f64) - wide / 2.0 + more * wide, y(k))).can_sleep(false);
        s.add("block", (wide, high), b, ColliderBuilder::cuboid(wide / 2.0, high / 2.0).mass(2.0).friction(0.6).restitution(0.0));
    }
    let mut fell = false;
    let mut still = 0;
    for f in 0..360 {
        // it stands, and it will stand in a second, too
        let quick = s.bodies.iter().map(|b| { let v = s.w.bodies[b.0].linvel(); v.x.hypot(v.y) }).fold(0.0, f64::max);
        still = if quick < 2e-3 { still + 1 } else { 0 };
        if still < 60 {
            s.go();
        }
        let low = s.pose(0).y < y(1) - high / 2.0;
        if low && !fell {
            fell = true;
            r.event((frames + f) as f64 * every, What::Topple, 0, 0.9);
        }
        if s.pose(0).y < -0.4 && !r.events.iter().any(|e| e.what == What::Hit) {
            r.event((frames + f) as f64 * every, What::Hit, 0, 1.0);
        }
        (0..n).for_each(|i| bodies[i].way.push(s.pose(i)));
    }
    r.number("n", n as f64, Unit::Count);
    r.number("over", over, Unit::Length);
    r.number("widths", over / wide, Unit::Times);
    r.number("wide", wide, Unit::Length);
    r.number("more", more * wide, Unit::Length);
    r.number("stands", if fell { 0.0 } else { 1.0 }, Unit::Count);
    // how many blocks for 1, 2, 3 and 10 whole blocks over the edge
    for goal in [1u32, 2, 3, 10] {
        let need = blocks_for(f64::from(goal));
        r.number(&format!("need{goal}"), need, Unit::Count);
        r.number(&format!("high{goal}"), need * high, Unit::Length);
    }
    r.bodies = bodies;
    r.seconds = (frames + 360) as f64 * every;
    r.moment = n as f64 * each;
    r
}

/// How many blocks until the top one is this many block lengths over the edge.
pub fn blocks_for(goal: f64) -> f64 {
    let (mut sum, mut n) = (0.0, 0u32);
    while n < 100_000 {
        n += 1;
        sum += 0.5 / f64::from(n);
        if sum >= goal {
            return f64::from(n);
        }
    }
    // 1 + 1/2 + ... + 1/n is almost exactly log(n) + 0.5772
    crate::num::exp(2.0 * goal - 0.577_215_664_901_532_9).round()
}
