//! The engine against the formulas of the textbook, and against itself.
use studio_sim::{Run, args, num, run, swing, touch};

fn go(s: &str) -> std::sync::Arc<Run> {
    run(&args(s)).unwrap()
}
fn near(got: f64, want: f64, part: f64, what: &str) {
    assert!((got - want).abs() <= want.abs() * part, "{what}: {got}, the formula says {want}");
}
const G: f64 = 9.80665;

#[test]
fn falling_without_air_is_the_formula() {
    for (on, g) in [("moon", 1.622), ("pluto", 0.62), ("earth", G)] {
        let r = go(&format!("fall what=bowling on={on} from=100 air=0"));
        near(r.get("time"), (2.0f64 * 100.0 / g).sqrt(), 0.001, on);
        near(r.get("speed"), (2.0f64 * 100.0 * g).sqrt(), 0.001, on);
        near(r.get("energy"), 7.26 * g * 100.0, 0.001, "energy");
        // half of the time is a quarter of the way
        let b = &r.bodies[0];
        near(100.0 - b.at(r.seconds / 2.0).y, 25.0, 0.01, "half time");
    }
}

#[test]
fn air_stops_things_from_getting_faster() {
    let r = go("fall what=person from=4000");
    near(r.get("speed"), 55.0, 0.01, "a skydiver");
    near(r.get("last"), 55.0, 0.001, "last speed");
    // the exact solution for a constant pull and constant air
    let r = go("fall what=cat from=100");
    let v = 26.8f64;
    let exact = v * (1.0 - (-2.0 * G * 100.0 / v / v).exp()).sqrt();
    near(r.get("speed"), exact, 0.01, "a cat from 100 m");
    assert!(go("fall what=feather|bowling from=pisa").get("times") > 3.0);
    near(go("fall what=feather|bowling from=pisa on=moon").get("times"), 1.0, 1e-6, "the Moon has no air");
}

#[test]
fn throwing_without_air_is_a_parabola() {
    let r = go("throw what=golfball speed=30 angle=45 air=0");
    // from 1.8 m up
    let vy = 30.0 * std::f64::consts::FRAC_1_SQRT_2;
    let t = (vy + (vy * vy + 2.0 * G * 1.8).sqrt()) / G;
    near(r.get("time"), t, 0.001, "time");
    near(r.get("far"), vy * t, 0.001, "far");
    assert!(go("throw what=golfball speed=30 angle=45").get("far") < r.get("far"));
}

#[test]
fn orbits_close_and_escape() {
    let r = go("orbit on=deimos speed=0.75|1|1.45");
    near(r.get("away") / r.get("around"), 2f64.sqrt(), 1e-9, "escape");
    near(r.get("away"), 5.556, 0.01, "the article says 5.556 m/s");
    assert!(r.numbers.contains_key("far") && !r.numbers.contains_key("b.far") && r.numbers.contains_key("c.gone"));
    // after one lap the ball is back
    let b = &r.bodies[1];
    let (p, q) = (b.at(0.0), b.at(r.get("lap")));
    assert!((p.x - q.x).hypot(p.y - q.y) < 0.01 * r.get("radius"), "{p:?} {q:?}");
}

/// Pull, size and escape speed of a world belong together. A pull that an article rounds to one
/// digit makes every number of a story wrong.
#[test]
fn the_numbers_of_every_world_fit_together() {
    let mut seen = 0;
    for w in &studio_sim::data::DATA.world {
        near((2.0 * w.gravity * w.radius).sqrt(), w.escape, 0.01, &w.name);
        seen += 1;
    }
    assert!(seen >= 9);
}

#[test]
fn bounces_lose_the_same_part_every_time() {
    let r = go("bounce what=basketball from=1.8 air=0");
    near(r.get("first"), 1.8 * 0.767 * 0.767, 0.01, "first bounce");
    // every bounce takes e times as long as the one before; 10 jumps are higher than a centimetre
    let e = 0.767f64;
    let jumps = (1..).take_while(|n| 1.8 * e.powi(2 * n) >= 0.01).count() as i32;
    let sum: f64 = (1..=jumps).map(|n| 2.0 * e.powi(n)).sum();
    near(r.get("time"), (2.0 * 1.8 / G).sqrt() * (1.0 + sum), 0.01, "until it lies still");
}

#[test]
fn a_tunnel_takes_as_long_as_the_article_says() {
    let r = go("tunnel on=earth");
    near(r.get("time"), 2530.3, 0.01, "42 minutes");
    near(r.get("speed"), 7910.0, 0.01, "speed in the middle");
    let b = go("tunnel on=earth to=paris-london");
    near(b.get("time"), r.get("time"), 1e-6, "every tunnel takes equally long");
    assert!(b.get("long") < 350_000.0 && b.get("long") > 340_000.0, "{}", b.get("long"));
}

#[test]
fn the_elevator_and_the_jump() {
    let r = go("lift from=100 jump=3");
    near(r.get("speed"), (2.0 * G * 100.0f64).sqrt(), 1e-9, "speed");
    near(r.get("left"), r.get("speed") - 3.0, 1e-9, "left");
}

#[test]
fn a_pendulum_keeps_its_time() {
    // the exact period grows with the angle: elliptic integral, as a series
    let r = go("wave lap=60 n=15");
    let first = &r.bodies[0];
    let (a, b) = (first.at(0.0), first.at(60.0));
    assert!((a.x - b.x).abs() < 0.01 * a.x.abs(), "back after a minute: {} {}", a.x, b.x);
    let last = &r.bodies[14];
    assert!((last.at(0.0).turn - last.at(60.0).turn).abs() < 0.02);
    near(r.get("longest"), G * (60.0f64 / (std::f64::consts::TAU * 51.0)).powi(2), 0.01, "length");
}

/// The same strings on the Moon: slower by the root of the pull, and in line again.
#[test]
fn a_dance_on_the_moon_takes_longer() {
    let (e, m) = (go("wave"), go("wave on=moon"));
    near(m.get("lap") / e.get("lap"), (G / 1.622).sqrt(), 1e-9, "lap");
    assert_eq!(m.get("longest"), e.get("longest"));
    let lap = m.get("lap");
    for b in &m.bodies {
        assert!((b.at(0.0).turn - b.at(lap).turn).abs() < 0.02);
    }
}

#[test]
fn a_double_pendulum_keeps_its_energy() {
    let y0 = [2.0, 2.2, 0.0, 0.0];
    let r = swing::chaos(&args("chaos time=20"));
    let b = (&r.bodies[0], &r.bodies[1]);
    let dt = 1e-4;
    let _ = y0;
    let energy = |t: f64| {
        let (a, c) = (b.0.at(t).turn, b.1.at(t).turn);
        let u = (b.0.at(t + dt).turn - b.0.at(t - dt).turn) / 2.0 / dt;
        let v = (b.1.at(t + dt).turn - b.1.at(t - dt).turn) / 2.0 / dt;
        swing::arms_energy(&[a, c, u, v])
    };
    for i in 1..19 {
        // exactly at a stored moment both sides of the slope count
        let t = f64::from(i);
        assert!((energy(t) - energy(0.5)).abs() < 0.35, "{t}: {} {}", energy(t), energy(0.5));
    }
    assert!(r.get("apart") > 3.0 && r.get("apart") < 20.0, "{}", r.get("apart"));
}

#[test]
fn the_quickest_track_is_the_cycloid() {
    let r = go("race tracks=line|best|steep|circle");
    let best = r.get("best.time");
    for other in ["line", "steep", "circle"] {
        assert!(r.get(&format!("{other}.time")) > best, "{other}");
    }
    let line = (3.0f64 * 3.0 + 1.2 * 1.2).sqrt();
    // rolling: 5/7 of the pull along the slope
    near(r.get("line.time"), (2.0 * line * 7.0 / 5.0 / (G * 1.2 / line)).sqrt(), 0.001, "straight line");
    let s = go("race same=1");
    for i in 1..4 {
        near(s.get(&format!("from{i}.time")), s.get("from0.time"), 0.005, "same time from everywhere");
    }
}

#[test]
fn knocks_keep_momentum_and_count_pi() {
    for (d, want) in [(1, 3.0), (2, 31.0), (3, 314.0), (4, 3141.0)] {
        assert_eq!(go(&format!("pi digits={d}")).get("count"), want);
    }
    let r = go("cradle up=2 keep=1");
    assert_eq!(r.get("out"), 2.0);
    near(r.get("speed"), r.get("out_speed"), 0.01, "momentum");
    assert_eq!(go("cradle up=3 keep=1").get("out"), 3.0);
}

#[test]
fn balls_on_balls() {
    let r = go("tower from=1 ideal=2");
    near(r.get("shot_times"), 3.0, 0.02, "two ideal balls: three times the speed");
    near(go("tower from=1 ideal=3").get("shot_times"), 7.0, 0.03, "three: seven times");
    let r = go("tower from=1");
    assert!(r.get("high") > 2.0 && r.get("high") < 9.0, "{}", r.get("high"));
}

#[test]
fn pushing_in_the_rhythm_wins() {
    let r = go("swing");
    assert!(r.get("times") > 2.5, "{} against {}", r.get("angle"), r.get("b.angle"));
}

#[test]
fn piles_stand_until_one_push_too_much() {
    for n in [1, 3, 5, 8] {
        let half: f64 = (1..=n).map(|k| 0.5 / k as f64).sum();
        let r = go(&format!("stack n={n}"));
        assert_eq!(r.get("stands"), 1.0, "{n} blocks");
        near(r.get("widths"), half * 0.985, 1e-9, "overhang");
        assert_eq!(go(&format!("stack n={n} more=0.04")).get("stands"), 0.0, "{n} blocks, a little more");
    }
    assert_eq!((touch::blocks_for(1.0), touch::blocks_for(2.0), touch::blocks_for(3.0)), (4.0, 31.0, 227.0));
}

#[test]
fn dominoes_fall_in_a_row() {
    let r = go("dominoes n=13 grow=1.5");
    assert_eq!(r.get("fell"), 13.0);
    let times: Vec<f64> = (0..13).filter_map(|i| r.events.iter().find(|e| e.who == i && e.what == studio_sim::What::Topple).map(|e| e.t)).collect();
    assert!(times.len() == 13 && times.windows(2).all(|w| w[0] < w[1]), "{times:?}");
}

#[test]
fn the_board_makes_a_bell() {
    let r = go("galton rows=10 balls=200");
    let bins: Vec<f64> = (0..11).map(|i| r.get(&format!("bin{i:02}"))).collect();
    assert_eq!(bins.iter().sum::<f64>(), 200.0, "{bins:?}");
    assert!((r.get("mean") - 5.0).abs() < 0.5, "{bins:?}");
    assert!(r.get("middle") > 90.0 && r.get("edges") < 12.0, "{bins:?}");
}

const ALL: [&str; 24] = [
    "fall what=piano|feather on=mars|moon", "fall what=cat from=burj", "dominoes n=9 grow=1.5", "dominoes n=6 grow=2", "throw what=baseball on=earth|moon", "orbit on=deimos", "orbit on=phobos speed=1.2",
    "bounce what=superball|basketball", "galton balls=60", "galton balls=60 seed=8", "chaos", "chaos n=12 gap=0.001", "wave", "race", "race same=1", "stack", "stack more=0.03", "cradle", "cradle up=3", "lift jump=3", "tunnel on=earth|moon", "swing", "pi", "tower",
];

#[test]
fn the_same_experiment_gives_the_same_bits() {
    let once = |s: &str| {
        let a = args(s);
        (studio_sim::which(&a).unwrap().run)(&a).print()
    };
    let first: Vec<u64> = ALL.iter().map(|s| once(s)).collect();
    // again, in the other order and on eight threads
    let next = std::sync::atomic::AtomicUsize::new(0);
    let again = std::sync::Mutex::new(vec![0u64; ALL.len()]);
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= ALL.len() {
                    break;
                }
                let j = ALL.len() - 1 - i;
                let v = once(ALL[j]);
                again.lock().unwrap()[j] = v;
            });
        }
    });
    let again = again.into_inner().unwrap();
    for i in 0..ALL.len() {
        assert_eq!(first[i], again[i], "{}", ALL[i]);
    }
}

#[test]
fn every_way_is_finite_and_can_be_read_anywhere() {
    for s in ALL {
        let r = go(s);
        assert!(r.seconds > 0.0 && r.moment > 0.0 && r.moment <= r.seconds + 1e-9, "{s}: {} of {}", r.moment, r.seconds);
        assert!(r.events.windows(2).all(|e| e[0].t <= e[1].t), "{s}: events in order");
        for b in &r.bodies {
            for t in [-1.0, 0.0, r.seconds * 0.37, r.seconds, r.seconds * 9.0] {
                let p = b.at(t);
                assert!(p.x.is_finite() && p.y.is_finite() && p.turn.is_finite(), "{s}");
            }
        }
    }
}

#[test]
fn the_clock_runs_in_round_numbers() {
    for s in ["fall what=piano hit=5 slow=8", "tunnel on=earth hit=6", "bounce what=superball hit=1.5 rest=6", "stack hit=4 slow=4", "pi hit=2 rest=5"] {
        let a = args(s);
        let r = run(&a).unwrap();
        let c = studio_sim::Clock::new(&r, &a);
        let hit = num(&a, "hit", 0.0);
        near(c.at(hit), r.moment, 0.001, s);
        near(c.screen(r.moment).unwrap(), hit, 0.001, s);
        let mut last = -1.0;
        for i in 0..200 {
            let t = c.at(f64::from(i) * 0.1);
            assert!(t >= last, "{s} runs backwards");
            last = t;
        }
    }
    assert_eq!(studio_sim::clock::label(20.0), "sped up x20");
    assert_eq!(studio_sim::clock::label(0.125), "slow motion x8");
}
