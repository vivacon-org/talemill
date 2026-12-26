//! Things that fall, fly and circle: gravity and air, no touching. Every step is
//! Runge-Kutta; the moment of the landing is worked out inside the last step.
use crate::data::{DATA, Thing, World, place, thing, world};
use crate::num::{PI, TAU, cos, rk4, sin};
use crate::track::{Body, Pose, Run, Unit, What};
use crate::{Args, list, num};

/// Things and worlds that are shown side by side.
struct Lane {
    thing: &'static Thing,
    world: &'static World,
    air: f64,
}

fn lanes(a: &Args, what: &str) -> Vec<Lane> {
    let (w, on, air) = (list(a, "what", what), list(a, "on", "earth"), list(a, "air", "1"));
    let n = w.len().max(on.len()).max(air.len()).clamp(1, 3);
    let at = |l: &[String], i: usize| l[i.min(l.len() - 1)].clone();
    (0..n).map(|i| Lane { thing: thing(&at(&w, i)).unwrap_or(&DATA.thing[0]), world: world(&at(&on, i)), air: if at(&air, i) == "0" { 0.0 } else { 1.0 } }).collect()
}

/// "", "b.", "c." in front of the numbers of a lane.
fn pre(i: usize) -> &'static str {
    ["", "b.", "c."][i.min(2)]
}

/// How many seconds a step takes: short for light things, which the air stops at once.
fn step(l: &Lane, h: f64) -> f64 {
    let g = l.world.gravity.max(1e-9);
    let settle = settles(l);
    let quick = if settle > 0.0 { settle / g / 8.0 } else { 1.0 };
    let long = (2.0 * h.max(0.01) / g).sqrt() / 2000.0;
    long.min(quick).max(1e-5)
}

/// The speed at which it stops getting faster; 0 = never, there is no air.
fn settles(l: &Lane) -> f64 {
    let air = l.world.air * l.air;
    if air <= 0.0 { 0.0 } else { (2.0 * l.thing.mass * l.world.gravity / (air * l.thing.grip())).sqrt() }
}

/// x, y, and both speeds.
type Fly = [f64; 4];

fn forces(l: &Lane, y: &Fly) -> Fly {
    let k = 0.5 * l.world.thick(y[1]) * l.air * l.thing.grip() / l.thing.mass;
    let v = y[2].hypot(y[3]);
    [y[2], y[3], -k * v * y[2], -l.world.pull(y[1]) - k * v * y[3]]
}

/// Flies until it is back on the ground: the state there, the time, and the highest point.
fn until_ground(l: &Lane, from: Fly, dt: f64, seen: &mut dyn FnMut(f64, &Fly)) -> (Fly, f64) {
    let f = |_: f64, y: &Fly| forces(l, y);
    let (mut y, mut t) = (from, 0.0);
    for _ in 0..4_000_000 {
        seen(t, &y);
        let next = rk4(&y, t, dt, &f);
        if next[1] <= 0.0 && next[3] < 0.0 {
            // halve the last step until the ground is met exactly
            let (mut lo, mut hi) = (0.0, dt);
            for _ in 0..50 {
                let mid = (lo + hi) / 2.0;
                if rk4(&y, t, mid, &f)[1] > 0.0 { lo = mid } else { hi = mid }
            }
            return (rk4(&y, t, hi, &f), t + hi);
        }
        y = next;
        t += dt;
    }
    (y, t)
}

/// The way as evenly spaced places, with the landing exactly on the last one.
fn record(l: &Lane, from: Fly, end: f64, size: (f64, f64), spin: f64) -> Body {
    let n = ((end * 60.0) as usize).clamp(240, 4000);
    let every = end / n as f64;
    let inner = (every / step(l, from[1].max(1.0))).ceil().clamp(1.0, 400.0);
    let mut b = Body::new(&l.thing.id, size, every);
    let mut y = from;
    for i in 0..=n {
        let t = i as f64 * every;
        b.way.push(Pose { x: y[0], y: if i == n { 0.0 } else { y[1].max(0.0) }, turn: spin * t });
        for k in 0..inner as usize {
            y = rk4(&y, t + k as f64 * every / inner, every / inner, &|_, y| forces(l, y));
        }
    }
    b
}

/// The height somebody asks for: a place by its name, or metres.
pub fn height(a: &Args) -> f64 {
    let v = a.get("from").map_or("eiffel", String::as_str);
    place(v).map(|p| p.height).or_else(|| v.parse().ok()).unwrap_or(330.0).clamp(0.2, 60_000.0)
}

/// Let go of something and wait.
pub fn fall(a: &Args) -> Run {
    let h = height(a);
    let mut r = Run::default();
    r.number("height", h, Unit::Length);
    for (i, l) in lanes(a, "piano").iter().enumerate() {
        let p = pre(i);
        let last = settles(l);
        let (mut near_y, mut near_t) = (0.0, 0.0);
        let (end, t) = until_ground(l, [0.0, h, 0.0, 0.0], step(l, h), &mut |t, y| {
            // "as fast as it gets": 95 of 100 parts of the last speed at this height
            if near_t == 0.0 && last > 0.0 && -y[3] >= 0.95 * last * (l.world.air / l.world.thick(y[1]).max(1e-12)).sqrt() {
                (near_y, near_t) = (h - y[1], t);
            }
        });
        let v = -end[3];
        let energy = l.thing.mass * v * v / 2.0;
        let free = (2.0 * h / l.world.gravity).sqrt();
        let mut put = |k: &str, v: f64, u: Unit| r.number(&format!("{p}{k}"), v, u);
        put("time", t, Unit::Seconds);
        put("speed", v, Unit::Speed);
        put("mass", l.thing.mass, Unit::Kilos);
        put("energy", energy, Unit::Energy);
        // a family car with the same energy drives this fast
        put("car", (2.0 * energy / DATA.car.mass).sqrt(), Unit::Speed);
        put("free_time", free, Unit::Seconds);
        put("free_speed", l.world.gravity * free, Unit::Speed);
        if last > 0.0 {
            put("last", last, Unit::Speed);
        }
        if near_t > 0.0 {
            put("near", near_y, Unit::Length);
            put("near_time", near_t, Unit::Seconds);
        }
        let spin = if l.thing.alive || l.thing.id == "feather" { 0.0 } else { 0.5 };
        r.bodies.push(record(l, [0.0, h, 0.0, 0.0], t, (l.thing.across, l.thing.across), spin));
        r.event(t, if l.thing.id == "egg" || l.thing.id == "watermelon" { What::Break } else { What::Hit }, i, (v / 60.0).max(0.12));
        r.seconds = r.seconds.max(t);
    }
    if r.bodies.len() > 1 {
        let (a, b) = (r.get("time"), r.get("b.time"));
        r.number("times", (a / b).max(b / a), Unit::Times);
        r.number("later", (a - b).abs(), Unit::Seconds);
        let (a, b) = (r.get("speed"), r.get("b.speed"));
        r.number("faster", (a / b).max(b / a), Unit::Times);
    }
    r.moment = if a.contains_key("first") { r.get("time") } else { r.seconds };
    r.events.sort_by(|a, b| a.t.total_cmp(&b.t));
    r
}

/// Throw, hit or shoot something as far as it goes. The ground is flat, so the world
/// must be large.
pub fn throw(a: &Args) -> Run {
    let (v, up) = (num(a, "speed", 47.3).clamp(1.0, 2000.0), num(a, "angle", 40.0).clamp(1.0, 89.0));
    let q = up * PI / 180.0;
    let from = [0.0, 1.8, v * cos(q), v * sin(q)];
    let mut r = Run::default();
    r.number("start", v, Unit::Speed);
    r.number("angle", up, Unit::Degrees);
    for (i, l) in lanes(a, "baseball").iter().enumerate() {
        let p = pre(i);
        let free = 2.0 * from[3] / l.world.gravity;
        let dt = (free / 4000.0).min(step(l, 1000.0)).max(1e-4);
        let mut high = 0f64;
        let (end, t) = until_ground(l, from, dt, &mut |_, y| high = high.max(y[1]));
        let mut put = |k: &str, v: f64, u: Unit| r.number(&format!("{p}{k}"), v, u);
        put("far", end[0], Unit::Length);
        put("high", high, Unit::Length);
        put("time", t, Unit::Seconds);
        put("speed", end[2].hypot(end[3]), Unit::Speed);
        r.bodies.push(record(l, from, t, (l.thing.across, l.thing.across), -3.0));
        r.event(t, What::Hit, i, 0.35);
        r.seconds = r.seconds.max(t);
    }
    if r.bodies.len() > 1 {
        let (a, b) = (r.get("far"), r.get("b.far"));
        r.number("times", (a / b).max(b / a), Unit::Times);
    }
    r.moment = if a.contains_key("first") { r.get("time") } else { r.seconds };
    r.events.sort_by(|a, b| a.t.total_cmp(&b.t));
    r
}

/// Throw something on a world so small that the ground curves away below it.
pub fn orbit(a: &Args) -> Run {
    let w = world(a.get("on").map_or("deimos", String::as_str));
    let up = 1.8;
    let gm = w.gravity * w.radius * w.radius;
    let start = w.radius + up;
    let (around, away) = ((gm / start).sqrt(), (2.0 * gm / start).sqrt());
    let mut r = Run::default();
    r.number("around", around, Unit::Speed);
    r.number("away", away, Unit::Speed);
    r.number("radius", w.radius, Unit::Length);
    let lap = TAU * start / around;
    let n = 1600usize;
    let speeds: Vec<f64> = list(a, "speed", "0.75|1|1.45").iter().filter_map(|s| s.parse::<f64>().ok()).take(3).collect();
    for (i, k) in speeds.iter().enumerate() {
        let p = pre(i);
        let v = around * k.clamp(0.05, 5.0);
        let pull = |_: f64, y: &Fly| {
            let d = y[0].hypot(y[1]);
            let g = -gm / (d * d * d);
            [y[2], y[3], g * y[0], g * y[1]]
        };
        let every = lap / n as f64;
        let mut b = Body::new("ball", (0.07, 0.07), every);
        let (mut y, mut t, mut landed) = ([0.0, start, v, 0.0], 0.0, None);
        let mut top = start;
        for _ in 0..=n * 3 / 2 {
            b.way.push(Pose { x: y[0], y: y[1], turn: 0.0 });
            if landed.is_some() {
                continue;
            }
            for _ in 0..20 {
                let next = rk4(&y, 0.0, every / 20.0, &pull);
                if next[0].hypot(next[1]) < w.radius {
                    landed = Some(t);
                    break;
                }
                y = next;
                t += every / 20.0;
                top = f64::max(top, y[0].hypot(y[1]));
            }
        }
        r.number(&format!("{p}speed"), v, Unit::Speed);
        match landed {
            Some(t) => {
                let far = crate::num::atan2(y[0], y[1]).rem_euclid(TAU) * w.radius;
                r.number(&format!("{p}far"), far, Unit::Length);
                r.number(&format!("{p}time"), t, Unit::Seconds);
                r.event(t, What::Hit, i, 0.3);
            }
            // back where it started
            None if v < away => {
                let half = 1.0 / (2.0 / start - v * v / gm);
                let t = TAU * (half * half * half / gm).sqrt();
                r.number(&format!("{p}time"), t, Unit::Seconds);
                r.number(&format!("{p}high"), top - w.radius, Unit::Length);
                r.event(t, What::Pass, i, 0.6);
            }
            None => r.number(&format!("{p}gone"), 1.0, Unit::Count),
        }
        r.bodies.push(b);
    }
    r.number("lap", lap, Unit::Seconds);
    r.seconds = lap * 1.5;
    r.moment = lap;
    r.events.sort_by(|a, b| a.t.total_cmp(&b.t));
    r
}

/// A ball that is dropped and left alone until it lies still.
pub fn bounce(a: &Args) -> Run {
    let h = num(a, "from", 2.0).clamp(0.2, 50.0);
    let mut r = Run::default();
    r.number("height", h, Unit::Length);
    for (i, l) in lanes(a, "superball").iter().enumerate() {
        let p = pre(i);
        let e = if l.thing.bounce > 0.0 { l.thing.bounce } else { 0.5 };
        let every = 1.0 / 240.0;
        let mut b = Body::new(&l.thing.id, (l.thing.across, l.thing.across), every);
        let (mut from, mut t, mut count) = ([0.0, h, 0.0, 0.0], 0.0, 0);
        let (mut first, mut way, mut half) = (0.0, h, 0);
        loop {
            // evenly spaced places, although the bounces come when they want
            let dt = 1.0 / 4000.0;
            let mut high = 0f64;
            let begun = t;
            let (end, took) = until_ground(l, from, dt, &mut |s, y| {
                high = high.max(y[1]);
                while b.way.len() as f64 * every <= begun + s {
                    b.way.push(Pose { x: 0.0, y: y[1].max(0.0), turn: 0.0 });
                }
            });
            if count > 0 {
                way += 2.0 * high;
                if count == 1 {
                    first = high;
                }
                if high >= h / 2.0 {
                    half = count + 1;
                }
            }
            // a jump of less than a centimetre is a ball that lies there
            if count > 0 && high < 0.01 || count > 600 {
                break;
            }
            t += took;
            count += 1;
            r.event(t, What::Bounce, i, (-end[3] / (2.0 * l.world.gravity * h).sqrt()).max(0.02));
            from = [0.0, 0.0, 0.0, -end[3] * e];
        }
        b.way.push(Pose::default());
        let mut put = |k: &str, v: f64, u: Unit| r.number(&format!("{p}{k}"), v, u);
        put("bounces", count as f64, Unit::Count);
        put("time", t, Unit::Seconds);
        put("first", first, Unit::Length);
        put("way", way, Unit::Length);
        put("half", half.max(1) as f64, Unit::Count);
        r.bodies.push(b);
        r.seconds = r.seconds.max(t);
    }
    if r.bodies.len() > 1 {
        let (a, b) = (r.get("time"), r.get("b.time"));
        r.number("times", (a / b).max(b / a), Unit::Times);
    }
    r.events.sort_by(|a, b| a.t.total_cmp(&b.t));
    r.moment = r.events.first().map_or(0.0, |e| e.t);
    r
}

/// Straight through a world. Inside a ball of even stuff the pull gets weaker towards the
/// middle, in step with the way that is left (article "Gravity train").
pub fn tunnel(a: &Args) -> Run {
    let mut r = Run::default();
    let on = list(a, "on", "earth");
    let to = list(a, "to", "");
    for i in 0..on.len().max(to.len()).min(3) {
        let w = world(&on[i.min(on.len() - 1)]);
        let p = pre(i);
        // half of the way: through the middle, or between two cities
        let half = chord(&to[i.min(to.len() - 1)]).unwrap_or(1.0) * w.radius;
        let deep = w.radius - (w.radius * w.radius - half * half).max(0.0).sqrt();
        let k = w.gravity / w.radius;
        let time = PI / k.sqrt();
        let n = 2000usize;
        let every = time / n as f64;
        let mut b = Body::new("capsule", (3.0, 3.0), every);
        let (mut y, mut top) = ([-half, 0.0], 0f64);
        for _ in 0..=n {
            b.way.push(Pose { x: y[0] / w.radius, y: -(w.radius - deep) / w.radius, turn: 0.0 });
            for _ in 0..4 {
                y = rk4(&y, 0.0, every / 4.0, &|_, y: &[f64; 2]| [y[1], -k * y[0]]);
            }
            top = top.max(y[1]);
        }
        let mut put = |key: &str, v: f64, u: Unit| r.number(&format!("{p}{key}"), v, u);
        put("time", time, Unit::Seconds);
        put("speed", top, Unit::Speed);
        put("long", half * 2.0, Unit::Length);
        put("deep", deep, Unit::Length);
        put("half", time / 2.0, Unit::Seconds);
        r.event(time / 2.0, What::Pass, i, 1.0);
        r.event(time, What::Pass, i, 0.4);
        r.bodies.push(b);
        r.seconds = r.seconds.max(time);
    }
    r.moment = r.get("time") / 2.0;
    r.events.sort_by(|a, b| a.t.total_cmp(&b.t));
    r
}

/// "Paris-New York" -> half of the straight way between them, in radii of the world.
fn chord(to: &str) -> Option<f64> {
    let (a, b) = to.split_once('-')?;
    let (a, b) = (studio_domain::sky::city(a)?, studio_domain::sky::city(b)?);
    let p = |c: &studio_domain::sky::City| {
        let (u, v) = (f64::from(c.lat) * PI / 180.0, f64::from(c.lon) * PI / 180.0);
        [cos(u) * cos(v), cos(u) * sin(v), sin(u)]
    };
    let (a, b) = (p(a), p(b));
    Some((0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum::<f64>().sqrt() / 2.0)
}

/// The cable breaks. The person may jump shortly before the ground.
pub fn lift(a: &Args) -> Run {
    let h = height(a);
    let w = world(a.get("on").map_or("earth", String::as_str));
    // miles an hour are what people say: 7 of them are a jump of half a metre
    let jump = num(a, "jump", 0.0).clamp(0.0, 4.0);
    let rest = 1.5;
    let mut r = Run::default();
    let time = (2.0 * h / w.gravity).sqrt();
    let v = w.gravity * time;
    // the jump comes so late that head and ceiling do not meet
    let early = if jump > 0.0 { (0.35 / jump).min(time / 2.0) } else { 0.0 };
    let every = (time + rest) / 2400.0;
    let (mut cabin, mut man) = (Body::new("cabin", (1.8, 2.4), every), Body::new("person", (0.5, 1.75), every));
    for i in 0..=2400usize {
        let t = (i as f64 * every - rest).max(0.0);
        let y = (h - w.gravity * t * t / 2.0).max(0.0);
        cabin.way.push(Pose { x: 0.0, y, turn: 0.0 });
        // both fall alike, so inside the cabin the jump is a straight, even flight up
        let over = if t > time - early { jump * (t - (time - early)).min(early) } else { 0.0 };
        man.way.push(Pose { x: 0.0, y: y + over, turn: 0.0 });
    }
    r.bodies = vec![cabin, man];
    let left = v - jump;
    r.number("height", h, Unit::Length);
    r.number("time", time, Unit::Seconds);
    r.number("speed", v, Unit::Speed);
    r.number("jump", jump, Unit::Speed);
    r.number("left", left, Unit::Speed);
    // a fall from here is as fast as the fall with the jump
    r.number("like", left * left / (2.0 * w.gravity), Unit::Length);
    r.number("saved", h - left * left / (2.0 * w.gravity), Unit::Length);
    r.number("weight", 75.0, Unit::Kilos);
    r.event(rest, What::Break, 0, 0.8);
    if jump > 0.0 {
        r.event(rest + time - early, What::Pass, 1, 0.4);
    }
    r.event(rest + time, What::Hit, 0, 1.0);
    r.seconds = rest + time;
    r.moment = if a.contains_key("cut") { rest } else { rest + time };
    r
}
