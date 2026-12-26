//! Things that swing, roll on a curve or knock against each other in a row. Exact enough
//! with Runge-Kutta, and every knock is worked out by itself.
use crate::num::{PI, TAU, cos, log, rk4, sin};
use crate::track::{Body, Pose, Run, Unit, What};
use crate::{Args, data, list, num};

const G: f64 = 9.80665;
const RAD: f64 = PI / 180.0;

/// Two arms, each a metre long, with equal weights at their ends: angles and speeds.
type Arms = [f64; 4];

fn arms(y: &Arms) -> Arms {
    let [a, b, u, v] = *y;
    let d = a - b;
    let low = 3.0 - cos(2.0 * d);
    let p = (-3.0 * G * sin(a) - G * sin(a - 2.0 * b) - 2.0 * sin(d) * (v * v + u * u * cos(d))) / low;
    let q = 2.0 * sin(d) * (2.0 * u * u + 2.0 * G * cos(a) + v * v * cos(d)) / low;
    [u, v, p, q]
}

pub fn arms_energy(y: &Arms) -> f64 {
    let [a, b, u, v] = *y;
    u * u + v * v / 2.0 + u * v * cos(a - b) - 2.0 * G * cos(a) - G * cos(b)
}

/// Double pendulums that start almost alike.
pub fn chaos(a: &Args) -> Run {
    let n = num(a, "n", 2.0).clamp(2.0, 40.0) as usize;
    let gap = num(a, "gap", 0.1).clamp(1e-9, 20.0);
    let from = num(a, "angle", 120.0).clamp(5.0, 179.0);
    let seconds = num(a, "time", 24.0).clamp(4.0, 60.0);
    let every = 1.0 / 120.0;
    let frames = (seconds / every) as usize;
    let mut r = Run::default();
    let mut tips: Vec<Vec<(f64, f64)>> = vec![];
    for i in 0..n {
        let mut y: Arms = [(from + gap * i as f64) * RAD, (from + 10.0) * RAD, 0.0, 0.0];
        // two bodies for every pendulum: the elbow and the tip; the turn is the arm's angle
        let (mut elbow, mut tip) = (Body::new("elbow", (0.1, 0.1), every), Body::new("tip", (0.14, 0.14), every));
        let mut over = 0;
        for f in 0..=frames {
            let e = (sin(y[0]), -cos(y[0]));
            elbow.way.push(Pose { x: e.0, y: e.1, turn: y[0] });
            tip.way.push(Pose { x: e.0 + sin(y[1]), y: e.1 - cos(y[1]), turn: y[1] });
            let round = |v: f64| ((v + PI) / TAU).floor();
            let before = round(y[1]);
            for _ in 0..10 {
                y = rk4(&y, 0.0, every / 10.0, &|_, y| arms(y));
            }
            if round(y[1]) != before {
                over += 1;
                if i < 2 {
                    r.event((f + 1) as f64 * every, What::Pass, i * 2 + 1, 0.4);
                }
            }
        }
        r.number(&format!("{}over", ["", "b."].get(i).copied().unwrap_or("z.")), f64::from(over), Unit::Count);
        tips.push(tip.way.iter().map(|p| (p.x, p.y)).collect());
        r.bodies.extend([elbow, tip]);
    }
    let far = |f: usize| {
        let far2 = |i: usize, j: usize| (tips[i][f].0 - tips[j][f].0).hypot(tips[i][f].1 - tips[j][f].1);
        (1..n).map(|j| far2(0, j)).fold(0.0, f64::max)
    };
    // "apart": as far from each other as one arm is long
    let apart = (0..=frames).find(|f| far(*f) > 1.0).unwrap_or(frames) as f64 * every;
    r.number("gap", gap, Unit::Degrees);
    r.number("n", n as f64, Unit::Count);
    r.number("angle", from, Unit::Degrees);
    r.number("apart", apart, Unit::Seconds);
    r.number("farthest", (0..=frames).map(far).fold(0.0, f64::max), Unit::Length);
    r.seconds = seconds;
    r.moment = apart;
    r.events.sort_by(|a, b| a.t.total_cmp(&b.t));
    r
}

/// Pendulums whose lengths are chosen so that they all meet again after "lap" seconds.
pub fn wave(a: &Args) -> Run {
    let n = num(a, "n", 15.0).clamp(5.0, 24.0) as usize;
    let lap = num(a, "lap", 60.0).clamp(10.0, 120.0);
    let least = num(a, "swings", 51.0 * lap / 60.0).round();
    let up = 14.0 * RAD;
    // the strings are cut for the Earth; on the Moon the same row takes its time
    let g = data::world(a.get("on").map_or("earth", String::as_str)).gravity;
    let slow = (G / g).sqrt();
    let every = slow / 60.0;
    let frames = (lap * 1.05 * 60.0) as usize;
    let mut r = Run::default();
    for i in 0..n {
        let swings = least + i as f64;
        // a wide swing takes a little longer; the string is shorter to make up for it
        let wide = 1.0 + up * up / 16.0 + 11.0 * up.powi(4) / 3072.0;
        let long = G * (lap / (TAU * swings * wide)).powi(2);
        let mut b = Body::new("bob", (0.05, 0.05), every);
        let mut y = [up, 0.0];
        for _ in 0..=frames {
            b.way.push(Pose { x: long * sin(y[0]), y: -long * cos(y[0]), turn: y[0] });
            for _ in 0..4 {
                y = rk4(&y, 0.0, every / 4.0, &|_, y: &[f64; 2]| [y[1], -g / long * sin(y[0])]);
            }
        }
        if i == 0 {
            r.number("longest", long, Unit::Length);
        }
        r.number("shortest", long, Unit::Length);
        r.bodies.push(b);
    }
    let lap = lap * slow;
    r.number("n", n as f64, Unit::Count);
    r.number("lap", lap, Unit::Seconds);
    r.number("half", lap / 2.0, Unit::Seconds);
    r.number("least", least, Unit::Count);
    r.number("most", least + n as f64 - 1.0, Unit::Count);
    r.event(lap / 2.0, What::Pass, 0, 0.5);
    r.event(lap, What::Pass, 0, 1.0);
    r.seconds = lap * 1.05;
    r.moment = lap;
    r
}

/// The curves a ball can take from the start to the goal.
fn track(name: &str, w: f64, h: f64) -> Vec<(f64, f64)> {
    let n = 2000;
    let at = |i: usize| i as f64 / n as f64;
    match name {
        "line" => (0..=n).map(|i| (w * at(i), h * (1.0 - at(i)))).collect(),
        // straight down first, then flat
        "steep" => (0..=n).map(at).map(|q| (w * q * q, h * (1.0 - q) * (1.0 - q))).collect(),
        // a quarter of a circle, squeezed to fit
        "circle" => (0..=n).map(|i| at(i) * PI / 2.0).map(|q| (w * (1.0 - cos(q)), h * (1.0 - sin(q)))).collect(),
        // the cycloid that starts straight down and ends in the goal
        _ => {
            // (t - sin t) / (1 - cos t) = w / h
            let (mut lo, mut hi) = (1e-6, TAU - 1e-6);
            for _ in 0..80 {
                let m = (lo + hi) / 2.0;
                if (m - sin(m)) / (1.0 - cos(m)) < w / h { lo = m } else { hi = m }
            }
            let end = (lo + hi) / 2.0;
            let k = h / (1.0 - cos(end));
            (0..=n).map(|i| at(i) * end).map(|t| (k * (t - sin(t)), h - k * (1.0 - cos(t)))).collect()
        }
    }
}

/// A ball rolls along the points from a height it starts at rest: the time at every point.
/// It turns while it rolls, which takes 2 of 7 parts of the energy.
fn roll(line: &[(f64, f64)], from: usize) -> Vec<f64> {
    let top = line[from].1;
    let fast = |y: f64| (10.0 / 7.0 * G * (top - y).max(0.0)).sqrt();
    let mut t = vec![0.0; from + 1];
    for p in line[from..].windows(2) {
        let (v, u) = (fast(p[0].1), fast(p[1].1));
        let long = (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1);
        t.push(t[t.len() - 1] + if v + u > 0.0 { 2.0 * long / (v + u) } else { 0.0 });
    }
    t
}

fn along(line: &[(f64, f64)], times: &[f64], every: f64, end: f64) -> Body {
    let mut b = Body::new("ball", (0.09, 0.09), every);
    let mut i = 0;
    let mut way = 0.0;
    let mut last = line[0];
    for f in 0..=(end / every).ceil() as usize {
        let t = f as f64 * every;
        while i + 1 < times.len() && times[i + 1] <= t {
            i += 1;
        }
        let p = if i + 1 >= times.len() { line[line.len() - 1] } else {
            let q = (t - times[i]) / (times[i + 1] - times[i]).max(1e-12);
            (line[i].0 + (line[i + 1].0 - line[i].0) * q, line[i].1 + (line[i + 1].1 - line[i].1) * q)
        };
        way += (p.0 - last.0).hypot(p.1 - last.1);
        last = p;
        b.way.push(Pose { x: p.0, y: p.1, turn: -way / 0.045 });
    }
    b
}

/// Balls race down differently bent tracks; or, with "same=1", from different heights down
/// the same one (articles "Brachistochrone curve" and "Tautochrone curve").
pub fn race(a: &Args) -> Run {
    let (w, h) = (num(a, "wide", 3.0).clamp(1.0, 8.0), num(a, "high", 1.2).clamp(0.3, 5.0));
    let same = a.contains_key("same");
    let names = list(a, "tracks", "line|best|steep");
    let mut r = Run::default();
    let mut times = vec![];
    if same {
        // half an arch of the cycloid ends flat, so every start takes equally long
        let k = w / PI;
        let line: Vec<(f64, f64)> = (0..=4000).map(|i| f64::from(i) / 4000.0 * PI).map(|t| (k * (t - sin(t)), k * (1.0 + cos(t)))).collect();
        for from in [0usize, 1400, 2400, 3200] {
            times.push((line.clone(), roll(&line, from), from));
        }
        r.lines.push(line);
    } else {
        for name in names.iter().take(4) {
            let line = track(name, w, h);
            r.lines.push(line.clone());
            let t = roll(&line, 0);
            times.push((line, t, 0));
        }
    }
    let ends: Vec<f64> = times.iter().map(|t| t.1[t.1.len() - 1]).collect();
    let (long, quick) = (ends.iter().copied().fold(0.0, f64::max), ends.iter().copied().fold(1e9, f64::min));
    for (i, (line, t, from)) in times.iter().enumerate() {
        let mut b = along(&line[*from..], &t[*from..], 1.0 / 240.0, long * 1.15);
        b.what = if same { "ball".into() } else { names[i].clone() };
        r.bodies.push(b);
        r.event(ends[i], What::Hit, i, if ends[i] == quick { 0.8 } else { 0.4 });
        let far: f64 = line[*from..].windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum();
        let key = if same { format!("from{i}") } else { names[i].clone() };
        r.number(&format!("{key}.time"), ends[i], Unit::Seconds);
        r.number(&format!("{key}.long"), far, Unit::Length);
        r.number(&format!("{key}.high"), line[*from].1 - line[line.len() - 1].1, Unit::Length);
    }
    r.number("wide", w, Unit::Length);
    r.number("speed", (10.0 / 7.0 * G * h).sqrt(), Unit::Speed);
    r.number("quick", quick, Unit::Seconds);
    r.number("slow", long, Unit::Seconds);
    r.number("lead", long - quick, Unit::Seconds);
    r.number("n", times.len() as f64, Unit::Count);
    r.events.sort_by(|a, b| a.t.total_cmp(&b.t));
    r.seconds = long * 1.15;
    r.moment = quick;
    r
}

/// A swing gets the same small push again and again: in its own rhythm, or in a wrong one.
pub fn swing(a: &Args) -> Run {
    let long = num(a, "long", 2.5).clamp(0.5, 50.0);
    let push = num(a, "push", 0.35).clamp(0.02, 3.0);
    let count = num(a, "pushes", 14.0).clamp(1.0, 60.0) as usize;
    let wrong = num(a, "wrong", 1.35).clamp(0.3, 3.0);
    let mut r = Run::default();
    let on = list(a, "on", "earth");
    let period = |g: f64| TAU * (long / g).sqrt();
    let lanes: Vec<(f64, f64)> = if on.len() > 1 { on.iter().take(2).map(|w| (data::world(w).gravity, 1.0)).collect() } else { vec![(data::world(&on[0]).gravity, 1.0), (data::world(&on[0]).gravity, wrong)] };
    let seconds = lanes.iter().map(|l| period(l.0)).fold(0.0, f64::max) * (count as f64 + 1.5);
    let every = 1.0 / 60.0;
    for (i, (g, beat)) in lanes.iter().enumerate() {
        let p = ["", "b."][i];
        let one = period(*g) * beat;
        let mut b = Body::new("swing", (0.5, 0.5), every);
        let (mut y, mut best, mut given, mut next) = ([0.0, 0.0], 0f64, 0usize, 0.3f64);
        let mut first = 0f64;
        for f in 0..=(seconds / every) as usize {
            b.way.push(Pose { x: long * sin(y[0]), y: -long * cos(y[0]), turn: y[0] });
            for k in 0..8 {
                let t = f as f64 * every + f64::from(k) * every / 8.0;
                // the friend who knows how to push waits for the moment when it swings forward
                // through the middle; the other one only counts
                let ready = if *beat == 1.0 { t >= next && (given == 0 || (y[0].abs() < 0.04 && y[1] > 0.0)) } else { t >= next };
                if given < count && ready {
                    y[1] += push / long;
                    given += 1;
                    next = t + if *beat == 1.0 { period(*g) * 0.6 } else { one };
                    r.event(t, What::Bounce, i, 0.3);
                }
                // the air and the hinge take a little of every swing
                y = rk4(&y, 0.0, every / 8.0, &|_, y: &[f64; 2]| [y[1], -g / long * sin(y[0]) - 0.012 * y[1]]);
                best = best.max(y[0].abs());
                if given == 1 {
                    first = first.max(y[0].abs());
                }
            }
        }
        r.number(&format!("{p}angle"), best / RAD, Unit::Degrees);
        r.number(&format!("{p}first"), first / RAD, Unit::Degrees);
        r.number(&format!("{p}high"), long * (1.0 - cos(best)), Unit::Length);
        r.number(&format!("{p}period"), period(*g), Unit::Seconds);
        r.bodies.push(b);
    }
    r.number("pushes", count as f64, Unit::Count);
    r.number("push", push, Unit::Speed);
    r.number("long", long, Unit::Length);
    r.number("times", r.get("angle") / r.get("b.angle").max(1e-9), Unit::Times);
    r.number("more", r.get("angle") / r.get("first").max(1e-9), Unit::Times);
    r.events.sort_by(|a, b| a.t.total_cmp(&b.t));
    r.seconds = seconds;
    r.moment = period(lanes[0].0) * count as f64;
    r
}

/// Newton's cradle: balls in a row on strings.
pub fn cradle(a: &Args) -> Run {
    let n = num(a, "n", 5.0).clamp(2.0, 9.0) as usize;
    let up = num(a, "up", 1.0).clamp(1.0, n as f64 - 1.0) as usize;
    // the first ball can weigh more than the others
    let heavy = num(a, "heavy", 1.0).clamp(0.1, 20.0);
    let keep = num(a, "keep", 0.995).clamp(0.3, 1.0);
    let long = 0.3;
    let seconds = num(a, "time", 9.0).clamp(1.0, 60.0);
    let every = 1.0 / 240.0;
    let mass: Vec<f64> = (0..n).map(|i| if i < up { heavy } else { 1.0 }).collect();
    let mut y: Vec<[f64; 2]> = (0..n).map(|i| [if i < up { -40.0 * RAD } else { 0.0 }, 0.0]).collect();
    let mut r = Run::default();
    let mut bodies: Vec<Body> = (0..n).map(|_| Body::new("steel", (0.04, 0.04), every)).collect();
    let (mut knocks, mut out, mut last) = (0usize, 0usize, -1.0);
    for f in 0..=(seconds / every) as usize {
        for (i, b) in bodies.iter_mut().enumerate() {
            b.way.push(Pose { x: i as f64 * 0.04 + long * sin(y[i][0]), y: -long * cos(y[i][0]), turn: y[i][0] });
        }
        for k in 0..10 {
            let t = f as f64 * every + f64::from(k) * every / 10.0;
            for s in &mut y {
                *s = rk4(s, 0.0, every / 10.0, &|_, y: &[f64; 2]| [y[1], -G / long * sin(y[0])]);
            }
            // a knock runs through the whole row at once
            let before: Vec<f64> = y.iter().map(|s| s[1]).collect();
            let mut any = false;
            for _ in 0..n * n * 4 {
                let mut calm = true;
                for i in 0..n - 1 {
                    if y[i][0] >= y[i + 1][0] - 1e-9 && y[i][1] - y[i + 1][1] > 1e-6 {
                        let (p, q, u, v) = (mass[i], mass[i + 1], y[i][1], y[i + 1][1]);
                        let mid = (p * u + q * v) / (p + q);
                        y[i][1] = mid - q * keep * (u - v) / (p + q);
                        y[i + 1][1] = mid + p * keep * (u - v) / (p + q);
                        calm = false;
                        any = any || u - v > 0.5;
                    }
                }
                if calm {
                    break;
                }
            }
            if any && t - last > 0.05 {
                knocks += 1;
                if knocks == 1 {
                    let fast = before.iter().fold(0f64, |m, v| m.max(v.abs()));
                    out = y.iter().filter(|s| s[1] > 0.5 * fast * if heavy > 1.0 { 0.3 } else { 1.0 }).count();
                    r.number("speed", fast * long, Unit::Speed);
                    r.number("out_speed", y[n - 1][1] * long, Unit::Speed);
                    r.moment = t;
                }
                r.event(t, What::Hit, 0, (0.9 - knocks as f64 * 0.03).max(0.3));
                last = t;
            }
        }
    }
    r.bodies = bodies;
    r.number("n", n as f64, Unit::Count);
    r.number("up", up as f64, Unit::Count);
    r.number("rest", (n - up) as f64, Unit::Count);
    r.number("out", out as f64, Unit::Count);
    r.number("knocks", knocks as f64, Unit::Count);
    r.seconds = seconds;
    r
}

/// Two blocks and a wall, without friction. The knocks count the digits of pi: a block that
/// weighs 1, 100, 10,000 times as much gives 3, 31, 314 (G. Galperin, 2003).
pub fn pi(a: &Args) -> Run {
    let digits = num(a, "digits", 3.0).clamp(1.0, 6.0) as i32;
    let heavy = 100f64.powi(digits - 1);
    let side = [0.5, (0.5 * heavy.powf(0.12)).min(2.2)];
    let (mut x, mut v) = ([2.0, 4.0], [0.0, -1.0]);
    // from the wall to the left side of each block; the small one is half a metre wide
    let every = 1.0 / 240.0;
    let mut small = Body::new("block", (side[0], side[0]), every);
    let mut big = Body::new("heavy", (side[1], side[1]), every);
    let mut r = Run::default();
    let (mut t, mut count) = (0.0, 0u64);
    let mut top = 0f64;
    let mut nearest = f64::MAX;
    let mut first = 0.0;
    // between two knocks both blocks move evenly: since when, from where, how fast
    let mut legs = vec![(0.0, x, v)];
    loop {
        // time to the wall, and time until the blocks meet
        let wall = if v[0] < -1e-12 { -x[0] / v[0] } else { f64::MAX };
        let room = x[1] - x[0] - side[0];
        let meet = if v[0] - v[1] > 1e-12 { room.max(0.0) / (v[0] - v[1]) } else { f64::MAX };
        let next = wall.min(meet);
        if next == f64::MAX {
            break;
        }
        t += next;
        x = [x[0] + v[0] * next, x[1] + v[1] * next];
        count += 1;
        if count == 1 {
            first = t;
        }
        r.event(t, What::Hit, usize::from(meet <= wall), 0.4);
        if wall < meet {
            v[0] = -v[0];
            x[0] = 0.0;
        } else {
            let mid = (v[0] + heavy * v[1]) / (1.0 + heavy);
            v = [2.0 * mid - v[0], 2.0 * mid - v[1]];
            x[1] = x[0] + side[0];
        }
        top = top.max(v[0].abs());
        nearest = nearest.min(x[1]);
        legs.push((t, x, v));
    }
    let seconds = t + 1.5;
    let mut leg = 0;
    for f in 0..=(seconds / every) as usize {
        let now = f as f64 * every;
        while leg + 1 < legs.len() && legs[leg + 1].0 <= now {
            leg += 1;
        }
        let (since, x, v) = legs[leg];
        for (i, b) in [&mut small, &mut big].into_iter().enumerate() {
            b.way.push(Pose { x: x[i] + v[i] * (now - since) + side[i] / 2.0, y: side[i] / 2.0, turn: 0.0 });
        }
    }
    r.bodies = vec![small, big];
    r.number("count", count as f64, Unit::Count);
    r.number("mass", heavy, Unit::Kilos);
    r.number("digits", f64::from(digits), Unit::Count);
    r.number("top", top, Unit::Speed);
    r.number("near", nearest - side[0], Unit::Length);
    r.number("knock_time", t - first, Unit::Seconds);
    r.seconds = seconds;
    r.moment = t;
    r
}

/// Balls on top of each other are dropped together (article "Galilean cannon").
pub fn tower(a: &Args) -> Run {
    let h = num(a, "from", 1.0).clamp(0.2, 20.0);
    let names = list(a, "balls", "basketball|tennisball");
    let ideal = num(a, "ideal", 0.0);
    // ideal: every ball far lighter than the one below, and nothing is lost
    let balls: Vec<(String, f64, f64, f64)> = if ideal > 0.0 {
        (0..ideal.clamp(1.0, 12.0) as i32).map(|i| ("ball".to_string(), 1000f64.powi(-i), 0.24 * 0.72f64.powi(i), 1.0)).collect()
    } else {
        names.iter().take(5).filter_map(|n| data::thing(n)).map(|t| (t.id.clone(), t.mass, t.across, t.bounce)).collect()
    };
    let n = balls.len();
    let e = |i: usize| balls[i].3;
    let dt: f64 = 1.0 / 48_000.0;
    let every: f64 = 1.0 / 240.0;
    let inner = (every / dt).round() as usize;
    let mut y: Vec<f64> = vec![];
    for i in 0..n {
        // a hair of air between them, so the knocks come one after the other
        y.push(y.last().map_or(h, |b: &f64| b + balls[i - 1].2 + 0.004));
    }
    let start = y.clone();
    let mut v = vec![0.0; n];
    let mut r = Run::default();
    let mut bodies: Vec<Body> = balls.iter().map(|b| Body::new(&b.0, (b.2, b.2), every)).collect();
    let (mut high, mut fast) = (vec![0f64; n], vec![0f64; n]);
    let fall = (2.0 * h / G).sqrt();
    let mut seconds = fall * 2.0;
    let mut f = 0usize;
    let mut before = 0.0;
    while f as f64 * every <= seconds && f < 240 * 40 {
        for i in 0..n {
            bodies[i].way.push(Pose { x: 0.0, y: y[i] + balls[i].2 / 2.0, turn: 0.0 });
        }
        for k in 0..inner {
            let t = f as f64 * every + k as f64 * dt;
            for i in 0..n {
                y[i] += v[i] * dt - G * dt * dt / 2.0;
                v[i] -= G * dt;
            }
            if y[0] <= 0.0 && v[0] < 0.0 {
                before = v[0];
                v[0] = -v[0] * e(0);
                y[0] = 0.0;
                r.event(t, What::Bounce, 0, (-before / (2.0 * G * h).sqrt()).min(1.0));
            }
            for i in 1..n {
                if y[i] <= y[i - 1] + balls[i - 1].2 && v[i] < v[i - 1] {
                    let (p, q, u, w) = (balls[i - 1].1, balls[i].1, v[i - 1], v[i]);
                    let mid = (p * u + q * w) / (p + q);
                    let keep = e(i - 1).min(e(i));
                    v[i - 1] = mid - q * keep * (u - w) / (p + q);
                    v[i] = mid + p * keep * (u - w) / (p + q);
                    if t < fall * 1.4 {
                        r.event(t, What::Hit, i, 0.6);
                    }
                }
            }
            for i in 0..n {
                fast[i] = fast[i].max(v[i]);
                if t > fall {
                    high[i] = high[i].max(y[i]);
                }
            }
        }
        // long enough to see the light one come to its highest point
        seconds = seconds.max(fall + 1.25 * fast[n - 1] / G);
        f += 1;
    }
    let speed = -before.min(-(2.0 * G * h).sqrt());
    r.number("height", h, Unit::Length);
    r.number("speed", (2.0 * G * h).sqrt(), Unit::Speed);
    r.number("n", n as f64, Unit::Count);
    r.number("shot", fast[n - 1], Unit::Speed);
    r.number("shot_times", fast[n - 1] / speed, Unit::Times);
    r.number("high", high[n - 1], Unit::Length);
    r.number("high_times", high[n - 1] / start[n - 1].max(1e-9), Unit::Times);
    // the same ball without friends
    let alone = h * e(n - 1) * e(n - 1);
    r.number("alone", alone, Unit::Length);
    r.number("times", high[n - 1] / alone, Unit::Times);
    // ideal balls: the top one leaves with (2^n - 1) times the speed
    let away = data::world("earth").escape;
    r.number("space", (log(away / (2.0 * G * h).sqrt() + 1.0) / log(2.0)).ceil(), Unit::Count);
    r.number("away", away, Unit::Speed);
    r.bodies = bodies;
    r.events.sort_by(|a, b| a.t.total_cmp(&b.t));
    r.seconds = seconds;
    r.moment = fall;
    r
}
