//! Numbers as people say them and as a display shows them. Spoken: miles and feet, as in the
//! other videos; shown: both, because half of the world drives in kilometers.
use crate::track::Unit;

const FOOT: f64 = 0.3048;
const MILE: f64 = 1609.344;
const POUND: f64 = 0.453_592_37;

/// "12345.6" -> "12,300" with three digits that count.
pub fn digits(v: f64, count: i32) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let size = v.abs().log10().floor() as i32;
    let k = 10f64.powi(count - 1 - size);
    let round = (v * k).round() / k;
    let after = (count - 1 - round.abs().log10().floor() as i32).max(0) as usize;
    let s = format!("{round:.after$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    commas(&s)
}

/// "1234567.5" -> "1,234,567.5"
pub fn commas(s: &str) -> String {
    let (whole, rest) = s.split_once('.').map_or((s, String::new()), |(a, b)| (a, format!(".{b}")));
    let (sign, whole) = whole.strip_prefix('-').map_or(("", whole), |w| ("-", w));
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}{rest}")
}

/// Small numbers with one place after the point, larger ones without.
fn easy(v: f64) -> String {
    if v < 0.095 { digits(v, 1) } else if v < 9.95 { digits((v * 10.0).round() / 10.0, 3) } else if v < 1000.0 { digits(v.round(), 4) } else { digits(v, 3) }
}

/// "272 million", "24.5 billion"
fn large(v: f64) -> String {
    for (size, name) in [(1e12, "trillion"), (1e9, "billion"), (1e6, "million")] {
        if v >= size * 0.9995 {
            return format!("{} {name}", digits(v / size, 3));
        }
    }
    if (v - v.round()).abs() < 1e-9 { digits(v, 7) } else { easy(v) }
}

fn with(n: String, one: &str, more: &str) -> String {
    let word = if n == "1" { one } else { more };
    format!("{n} {word}")
}

/// For the voice: "8.5 seconds", "101 miles an hour", "1,080 feet".
pub fn say(v: f64, u: Unit) -> String {
    match u {
        Unit::Seconds if v < 99.5 => with(easy(v), "second", "seconds"),
        Unit::Seconds if v < 600.0 => {
            let (m, s) = ((v.round() / 60.0).floor(), v.round() % 60.0);
            let min = with(format!("{m}"), "minute", "minutes");
            if s == 0.0 { min } else { format!("{min} and {}", with(format!("{s}"), "second", "seconds")) }
        }
        Unit::Seconds if v < 5400.0 => with(format!("{:.0}", v / 60.0), "minute", "minutes"),
        Unit::Seconds if v < 172_800.0 => with(easy(v / 3600.0), "hour", "hours"),
        Unit::Seconds => with(easy(v / 86_400.0), "day", "days"),
        Unit::Length if v < 0.6 => with(easy(v / FOOT * 12.0), "inch", "inches"),
        Unit::Length if v < 1.4 * MILE => with(easy(v / FOOT), "foot", "feet"),
        Unit::Length => with(easy(v / MILE), "mile", "miles"),
        Unit::Speed => with(easy(v / MILE * 3600.0), "mile an hour", "miles an hour"),
        Unit::Energy => format!("{} joules", digits(v, 2)),
        Unit::Kilos if v < 0.3 => with(easy(v / POUND * 16.0), "ounce", "ounces"),
        Unit::Kilos if v < 2000.0 * POUND => with(easy(v / POUND), "pound", "pounds"),
        Unit::Kilos => with(easy(v / POUND / 2000.0), "ton", "tons"),
        Unit::Count => large(v),
        Unit::Times => with(large(v), "time", "times"),
        Unit::Percent => format!("{v:.0} percent"),
        Unit::Degrees => with(if v < 0.095 { digits(v, 1) } else { easy(v) }, "degree", "degrees"),
    }
}

/// For a display, in both worlds: "101 mph · 162 km/h".
pub fn show(v: f64, u: Unit) -> String {
    match u {
        Unit::Seconds if v < 99.95 => format!("{v:.1} s"),
        // rounded, not cut: the voice says "3 minutes and 54 seconds" for 233.7
        Unit::Seconds if v < 6000.0 => { let s = v.round(); format!("{}:{:02.0} min", (s / 60.0).floor(), s % 60.0) }
        Unit::Seconds => { let m = (v / 60.0).round(); format!("{}:{:02.0} h", (m / 60.0).floor(), m % 60.0) }
        Unit::Length if v < 1.0 => format!("{} in · {} cm", easy(v / FOOT * 12.0), easy(v * 100.0)),
        Unit::Length if v < 1.4 * MILE => format!("{} ft · {} m", easy(v / FOOT), easy(v)),
        Unit::Length => format!("{} mi · {} km", easy(v / MILE), easy(v / 1000.0)),
        Unit::Speed if v < 0.02 => "0 mph · 0 km/h".into(),
        // "9.7 mph", as the voice says it
        Unit::Speed if v / MILE * 3600.0 < 9.95 => format!("{} mph · {} km/h", easy(v / MILE * 3600.0), easy(v * 3.6)),
        Unit::Speed => format!("{} mph · {} km/h", commas(&format!("{:.0}", v / MILE * 3600.0)), commas(&format!("{:.0}", v * 3.6))),
        Unit::Energy => format!("{} J", digits(v, 2)),
        Unit::Kilos if v < 1.0 => format!("{} oz · {} g", easy(v / POUND * 16.0), easy(v * 1000.0)),
        Unit::Kilos => format!("{} lb · {} kg", easy(v / POUND), easy(v)),
        Unit::Count => large(v),
        Unit::Times => format!("x {}", large(v)),
        Unit::Percent => format!("{v:.0}%"),
        Unit::Degrees => format!("{}°", easy(v)),
    }
}

/// The first half of [show], for narrow places.
pub fn brief(v: f64, u: Unit) -> String {
    show(v, u).split(" · ").next().unwrap_or("").to_string()
}

/// The number in "101 miles an hour" or "4,460 ft", how many places it has after the point,
/// and its unit without the plural.
fn read(s: &str) -> Option<(f64, usize, &str)> {
    let (n, unit) = s.split_once(' ').unwrap_or((s, ""));
    let v: f64 = n.replace(',', "").parse().ok()?;
    Some((v, n.split_once('.').map_or(0, |x| x.1.len()), unit))
}

/// "miles an hour" and "mile an hour", "feet" and "foot" are the same unit.
fn alike(a: &str, b: &str) -> bool {
    let one = |u: &str| u.split(' ').map(|w| if w == "feet" { "foot" } else if w == "inches" { "inch" } else { w.trim_end_matches('s') }).collect::<Vec<_>>().join(" ");
    one(a) == one(b)
}

/// a - b, worked out from the rounded numbers that people hear or see: 193 - 7 is 186, also
/// when the exact speeds are 193.4 and 6.7. "way" is [say] or [brief].
pub fn minus(a: f64, b: f64, u: Unit, way: fn(f64, Unit) -> String) -> Option<String> {
    let (x, y) = (way(a, u), way(b, u));
    let Some(((p, dp, up), (q, dq, uq))) = read(&x).zip(read(&y)).filter(|(p, q)| alike(p.2, q.2) && !p.2.contains(" and ")) else {
        return Some(way((a - b).abs(), u));
    };
    let after = dp.max(dq);
    let left = format!("{:.after$}", (p - q).abs());
    let left = if after > 0 { left.trim_end_matches('0').trim_end_matches('.').to_string() } else { left };
    let one = left == "1";
    // nothing is left: that is no number to talk about
    (left != "0").then(|| format!("{} {}", commas(&left), if one && way(1.0, u).split_once(' ').is_some_and(|x| alike(x.1, up)) { way(1.0, u).split_once(' ').map_or(String::new(), |x| x.1.to_string()) } else if p > q { up.to_string() } else { uq.to_string() }).trim().to_string())
}

/// How many times as much a is, so that it also fits the rounded numbers: "1.4 times",
/// "13 times", and "more than 6 times" when the two do not agree.
pub fn times(a: f64, b: f64, u: Unit) -> Option<String> {
    let exact = a / b;
    let heard = read(&say(a, u)).zip(read(&say(b, u))).filter(|(p, q)| alike(p.2, q.2) && q.0 > 0.0).map_or(exact, |(p, q)| p.0 / q.0);
    if !exact.is_finite() || heard < 1.05 {
        return None;
    }
    if heard < 2.95 {
        return Some(say(heard, Unit::Times));
    }
    let (x, y) = (exact.round(), heard.round());
    Some(if (x - y).abs() < 0.5 || x > 200.0 { say(if x > 200.0 { exact } else { x }, Unit::Times) } else { format!("more than {}", say(exact.min(heard).floor(), Unit::Times)) })
}

/// "193 - 7 = 186 mph": a sum in the picture, that is right as it stands there.
pub fn sum(a: f64, b: f64, u: Unit) -> String {
    let bare = |v: f64| brief(v, u).split(' ').next().unwrap_or("").to_string();
    format!("{} - {} = {}", bare(a), bare(b), minus(a, b, u, brief).unwrap_or_else(|| "0".into()))
}

/// "the piano" -> "The piano"
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// The same for every sentence of a text: "It loses. the piano wins." -> "It loses. The piano wins."
pub fn capitals(s: &str) -> String {
    let (mut new, mut stop) = (true, false);
    s.chars().map(|c| {
        new |= stop && c.is_whitespace();
        stop = matches!(c, '.' | '!' | '?');
        let first = new && c.is_alphanumeric();
        new &= !first;
        if first { c.to_uppercase().to_string() } else { c.to_string() }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_said_as_people_say_them() {
        for (v, u, want) in [
            (8.49, Unit::Seconds, "8.5 seconds"), (1.0, Unit::Seconds, "1 second"), (37.4, Unit::Seconds, "37 seconds"), (144.0, Unit::Seconds, "2 minutes and 24 seconds"), (2532.0, Unit::Seconds, "42 minutes"), (9087.0, Unit::Seconds, "2.5 hours"),
            (330.0, Unit::Length, "1,080 feet"), (55.86, Unit::Length, "183 feet"), (0.05, Unit::Length, "2 inches"), (12_742_000.0, Unit::Length, "7,920 miles"), (1.77, Unit::Length, "5.8 feet"),
            (45.1, Unit::Speed, "101 miles an hour"), (7904.0, Unit::Speed, "17,700 miles an hour"), (4.336, Unit::Speed, "9.7 miles an hour"),
            (480.0, Unit::Kilos, "1,060 pounds"), (18770.0, Unit::Kilos, "21 tons"), (0.0025, Unit::Kilos, "0.09 ounces"),
            (272_400_600.0, Unit::Count, "272 million"), (3141.0, Unit::Count, "3,141"), (24_509_909_803.0, Unit::Times, "24.5 billion times"), (6.4, Unit::Times, "6.4 times"), (0.1, Unit::Degrees, "0.1 degrees"), (0.001, Unit::Degrees, "0.001 degrees"),
        ] {
            assert_eq!(say(v, u), want);
        }
        assert_eq!(show(45.1, Unit::Speed), "101 mph · 162 km/h");
        assert_eq!(capitals("^a ball. it takes 2.5 seconds! the end"), "^A ball. It takes 2.5 seconds! The end");
        assert_eq!(times(1360.8, 103.56, Unit::Length).unwrap(), "13 times");
        assert_eq!(times(3.552, 0.555, Unit::Length).unwrap(), "6 times");
        assert_eq!(times(3.4, 0.62, Unit::Length).unwrap(), "more than 5 times");
        assert_eq!(times(49.1, 35.0, Unit::Speed).unwrap(), "1.4 times");
        assert_eq!(times(49.1, 49.0, Unit::Speed), None);
        assert_eq!(show(2532.2, Unit::Seconds), "42:12 min");
        assert_eq!((show(233.7, Unit::Seconds), say(233.7, Unit::Seconds)), ("3:54 min".into(), "3 minutes and 54 seconds".into()));
        assert_eq!((show(3.487, Unit::Speed), say(3.487, Unit::Speed)), ("7.8 mph · 13 km/h".into(), "7.8 miles an hour".into()));
        assert_eq!(brief(330.0, Unit::Length), "1,080 ft");
    }

    /// What is shown must add up, whatever the exact numbers are.
    #[test]
    fn sums_are_right_as_they_stand_there() {
        // the picture and the voice do the same sum
        assert_eq!(sum(86.4446, 3.12928, Unit::Speed), "193 - 7 = 186 mph");
        assert_eq!(minus(86.4446, 3.12928, Unit::Speed, say).as_deref(), Some("186 miles an hour"));
        assert_eq!(sum(86.4446, 3.0, Unit::Speed), "193 - 6.7 = 186.3 mph");
        assert_eq!(minus(86.4446, 3.0, Unit::Speed, say).as_deref(), Some("186.3 miles an hour"));
        let mut r = crate::num::Rng(5);
        let mut checked = 0;
        for _ in 0..4000 {
            let (a, b) = (r.unit() * 400.0, r.unit() * 60.0);
            let s = sum(a, b, Unit::Speed);
            let n: Vec<f64> = s.replace(',', "").split([' ', '=']).filter_map(|w| w.parse().ok()).collect();
            assert!(((n[0] - n[1]).abs() - n[2]).abs() < 1e-9, "{s}");
            for u in [Unit::Speed, Unit::Seconds, Unit::Length] {
                let Some(d) = minus(a, b, u, say) else { continue };
                let (x, y, z) = (say(a, u), say(b, u), d.clone());
                if let (Some(x), Some(y), Some(z)) = (read(&x), read(&y), read(&z)) {
                    if alike(x.2, y.2) && !z.2.contains("and") && !x.2.contains("and") && !y.2.contains("and") {
                        assert!(((x.0 - y.0).abs() - z.0).abs() < 1e-6 && alike(x.2, z.2), "{x:?} - {y:?} = {d}");
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 5000, "{checked}");
    }
}
