//! Sun, Earth and Moon in numbers: how long a day is, when the sun sets on the
//! clock, how the axis stands. The drawings (art/world.rs) use these numbers, so
//! what a video shows is what really happens. Formulas: NOAA solar calculator.
use std::f32::consts::{PI, TAU};

/// The Earth's axis leans by this angle.
pub const TILT: f32 = 23.44;
/// From new moon to new moon, in days.
pub const MONTH: f32 = 29.53;

/// Who puts the clock forward in summer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Summer {
    No,
    Europe,
    America,
    South,
}
use Summer::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct City {
    pub name: &'static str,
    pub lat: f32,
    pub lon: f32,
    /// Hours before London in winter.
    pub zone: f32,
    pub summer: Summer,
}

const fn c(name: &'static str, lat: f32, lon: f32, zone: f32, summer: Summer) -> City {
    City { name, lat, lon, zone, summer }
}

pub const CITIES: &[City] = &[
    c("Paris", 48.86, 2.35, 1.0, Europe), c("London", 51.51, -0.13, 0.0, Europe), c("Madrid", 40.42, -3.7, 1.0, Europe), c("Berlin", 52.52, 13.4, 1.0, Europe), c("Rome", 41.9, 12.5, 1.0, Europe),
    c("Amsterdam", 52.37, 4.9, 1.0, Europe), c("Stockholm", 59.33, 18.07, 1.0, Europe), c("Oslo", 59.91, 10.75, 1.0, Europe), c("Helsinki", 60.17, 24.94, 2.0, Europe), c("Reykjavik", 64.15, -21.94, 0.0, No),
    c("Tromso", 69.65, 18.96, 1.0, Europe), c("Lisbon", 38.72, -9.14, 0.0, Europe), c("Athens", 37.98, 23.73, 2.0, Europe), c("Istanbul", 41.01, 28.98, 3.0, No), c("Moscow", 55.76, 37.62, 3.0, No), c("Vigo", 42.24, -8.72, 1.0, Europe),
    c("Singapore", 1.35, 103.82, 8.0, No), c("Hanoi", 21.03, 105.85, 7.0, No), c("Saigon", 10.78, 106.7, 7.0, No), c("Bangkok", 13.76, 100.5, 7.0, No), c("Jakarta", -6.21, 106.85, 7.0, No), c("Manila", 14.6, 120.98, 8.0, No),
    c("Tokyo", 35.68, 139.69, 9.0, No), c("Seoul", 37.57, 126.98, 9.0, No), c("Beijing", 39.9, 116.41, 8.0, No), c("Shanghai", 31.23, 121.47, 8.0, No), c("Hong Kong", 22.32, 114.17, 8.0, No), c("Delhi", 28.61, 77.21, 5.5, No),
    c("Mumbai", 19.08, 72.88, 5.5, No), c("Dubai", 25.2, 55.27, 4.0, No), c("Nairobi", -1.29, 36.82, 3.0, No), c("Quito", -0.18, -78.47, -5.0, No), c("New York", 40.71, -74.01, -5.0, America), c("Los Angeles", 34.05, -118.24, -8.0, America),
    c("Chicago", 41.88, -87.63, -6.0, America), c("Toronto", 43.65, -79.38, -5.0, America), c("Miami", 25.76, -80.19, -5.0, America), c("Anchorage", 61.22, -149.9, -9.0, America), c("Rio", -22.91, -43.17, -3.0, No), c("Cape Town", -33.92, 18.42, 2.0, No),
    c("Sydney", -33.87, 151.21, 10.0, South), c("Melbourne", -37.81, 144.96, 10.0, South), c("Perth", -31.95, 115.86, 8.0, No), c("Auckland", -36.85, 174.76, 12.0, South),
];

fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphabetic()).collect::<String>().to_lowercase()
}

pub fn city(name: &str) -> Option<&'static City> {
    let n = plain(name);
    CITIES.iter().find(|c| plain(c.name) == n)
}

/// The day of the year for a month or a season; June and December mean the
/// longest and the shortest day.
pub fn day_of(word: &str) -> Option<u32> {
    const DAYS: [(&str, u32); 16] = [
        ("january", 15), ("february", 46), ("march", 79), ("april", 105), ("may", 135), ("june", 172), ("july", 196), ("august", 227), ("september", 266), ("october", 288), ("november", 319), ("december", 355), ("summer", 172), ("winter", 355), ("spring", 79), ("autumn", 266),
    ];
    let w = plain(word);
    DAYS.iter().find(|d| d.0 == w).map(|d| d.1)
}

/// "21 June"
pub fn date(day: u32) -> String {
    const MONTHS: [(&str, u32); 12] = [("January", 31), ("February", 28), ("March", 31), ("April", 30), ("May", 31), ("June", 30), ("July", 31), ("August", 31), ("September", 30), ("October", 31), ("November", 30), ("December", 31)];
    let mut d = day.clamp(1, 365);
    for (m, n) in MONTHS {
        if d <= n {
            return format!("{d} {m}");
        }
        d -= n;
    }
    String::new()
}

/// How far north the sun stands (degrees), and how much the sundial is ahead of
/// the clock (minutes).
pub fn sun(day: u32) -> (f32, f32) {
    let g = TAU / 365.0 * (day as f32 - 1.0);
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin() - 0.002697 * (3.0 * g).cos() + 0.00148 * (3.0 * g).sin();
    let ahead = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
    (decl.to_degrees(), ahead)
}

/// From sunrise to sunset, in hours. Air bends the light a little, so the sun is
/// seen when its middle is still 0.83 degrees below the horizon.
pub fn hours(lat: f32, day: u32) -> f32 {
    let (l, d) = (lat.to_radians(), sun(day).0.to_radians());
    let x = (90.833f32.to_radians().cos() - l.sin() * d.sin()) / (l.cos() * d.cos()).max(1e-6);
    if x <= -1.0 { 24.0 } else if x >= 1.0 { 0.0 } else { x.acos() / PI * 24.0 }
}

/// Is the clock put forward on this day?
pub fn forward(c: &City, day: u32) -> bool {
    match c.summer {
        No => false,
        Europe => (88..298).contains(&day),
        America => (67..305).contains(&day),
        South => !(96..277).contains(&day),
    }
}

/// Sunrise and sunset on the clock on the wall. With sun all day: 0 and 24.
pub fn daylight(c: &City, day: u32) -> (f32, f32) {
    let h = hours(c.lat, day);
    if h >= 24.0 {
        return (0.0, 24.0);
    }
    let noon = 12.0 - c.lon / 15.0 - sun(day).1 / 60.0 + c.zone + f32::from(forward(c, day));
    (noon - h / 2.0, noon + h / 2.0)
}

/// "9:58 PM"
pub fn clock(h: f32) -> String {
    let m = ((h.rem_euclid(24.0)) * 60.0).round() as u32 % 1440;
    let (h, m) = (m / 60, m % 60);
    format!("{}:{m:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" })
}

/// The name of the moon at an age in days.
pub fn moon_name(age: f32) -> &'static str {
    let k = (age / MONTH).rem_euclid(1.0) * 8.0;
    ["New moon", "Waxing crescent", "First quarter", "Waxing gibbous", "Full moon", "Waning gibbous", "Last quarter", "Waning crescent"][(k + 0.5) as usize % 8]
}

/// Sets that are drawings of how something works. They fill the stage by
/// themselves: nobody stands in front of them.
pub const DRAWINGS: [&str; 17] = ["globe", "daylight", "orbit", "moon", "river", "fall", "curve", "kick", "pitch", "wave", "wheel", "double", "chance", "swing", "traffic", "birthday", "sim"];

pub fn is_drawing(bg: &str) -> bool {
    DRAWINGS.contains(&bg) || bg == "map"
}

/// Rivers the map can draw: name, middle (longitude, latitude) and how many
/// degrees show all of it.
pub const RIVERS: &[(&str, f32, f32, f32)] = &[
    ("amazon", -62.0, -7.0, 44.0), ("nile", 32.0, 16.0, 44.0), ("yangtze", 106.0, 30.0, 42.0), ("mekong", 101.0, 21.0, 38.0), ("huang", 107.0, 36.0, 34.0), ("ganges", 84.0, 26.0, 24.0), ("indus", 73.0, 30.0, 26.0),
    ("mississippi", -91.0, 38.0, 32.0), ("volga", 42.0, 53.0, 34.0), ("danube", 19.0, 46.5, 30.0), ("congo", 21.0, -3.0, 32.0), ("niger", 1.0, 11.0, 28.0), ("murray", 143.0, -35.0, 20.0), ("red", 104.0, 22.5, 14.0),
];

/// "map nile amazon" -> "map river=nile|amazon lon=.. lat=.. span=.."
fn rivers(words: &[&str]) -> Option<String> {
    let found: Vec<_> = words.iter().skip(1).filter_map(|w| { let w = if plain(w) == "yellow" { "huang".into() } else { plain(w) }; RIVERS.iter().find(|r| r.0 == w) }).collect();
    if found.is_empty() {
        return None;
    }
    let edge = |s: f32| found.iter().map(|r| r.1 + s * r.3 / 2.0).fold(f32::NAN, |a, b| if s > 0.0 { a.max(b) } else { a.min(b) });
    let (a, b) = (edge(-1.0), edge(1.0));
    let lat = found.iter().map(|r| r.2).sum::<f32>() / found.len() as f32;
    Some(format!("map river=\"{}\" lon={:.0} lat={lat:.0} span={:.0}", found.iter().map(|r| r.0).collect::<Vec<_>>().join("|"), (a + b) / 2.0, b - a))
}

/// "map madrid london berlin": a map with these cities.
fn pins(marks: &[&str]) -> Option<String> {
    let c: Vec<_> = marks.iter().filter_map(|m| city(m)).collect();
    let (first, n) = (c.first()?, c.len() as f32);
    let far = |f: fn(&City) -> f32| c.iter().map(|x| f(x)).fold(f(first), f32::max) - c.iter().map(|x| f(x)).fold(f(first), f32::min);
    let mid = |f: fn(&City) -> f32| c.iter().map(|x| f(x)).fold(f(first), f32::max) - far(f) / 2.0;
    let span = (far(|x| x.lon) * 1.45).max(far(|x| x.lat) * 1.6).max(18.0) + 6.0 * (n - 1.0).min(1.0);
    let pin: Vec<String> = c.iter().map(|c| format!("{},{},{}", c.lon, c.lat, c.name)).collect();
    Some(format!("map pin=\"{}\" lon={:.0} lat={:.0} span={span:.0}", pin.join("|"), mid(|x| x.lon), mid(|x| x.lat)))
}

/// Sets that explain something. Their words are turned into numbers:
/// "globe june paris singapore" -> globe day=172 mark="Paris|Singapore".
pub fn scene(name: &str) -> Option<String> {
    let words: Vec<&str> = name.split(|c: char| c.is_whitespace() || c == ',' || c == ':').filter(|w| !w.is_empty()).collect();
    let first = words.first()?.to_lowercase();
    // written by hand: "globe day=80 spin=20"
    if words.iter().any(|w| w.contains('=')) && is_drawing(&first) {
        return Some(name.to_string());
    }
    let has = |l: &[&str]| words.iter().skip(1).any(|w| l.contains(&plain(w).as_str()));
    let day = words.iter().find_map(|w| day_of(w)).unwrap_or(172);
    let mut marks: Vec<&str> = vec![];
    for i in 1..words.len() {
        // "new york" is two words
        if let Some(c) = words.get(i..i + 2).and_then(|w| city(&w.concat())).or_else(|| city(words[i])) {
            if !marks.contains(&c.name) {
                marks.push(c.name);
            }
        }
    }
    marks.truncate(4);
    let mark = if marks.is_empty() { String::new() } else { format!(" mark=\"{}\"", marks.join("|")) };
    Some(match first.as_str() {
        "map" => return rivers(&words).or_else(|| pins(&marks)),
        "globe" | "earth" => format!("globe day={day}{mark}{}", if has(&["tilt", "axis", "lean"]) { " tilt=1" } else { "" }),
        "daylight" | "sunset" => format!("daylight day={day}{}", if mark.is_empty() { " mark=\"Paris|Singapore\"".into() } else { mark }),
        "orbit" | "planets" | "solar" if has(&["without", "straight"]) => "orbit show=earth off=1.4 stop=4.6".into(),
        "orbit" | "planets" | "solar" => format!("orbit show={}", if has(&["cannon", "cannonball", "newton", "falling"]) { "cannon" } else if has(&["seasons", "season", "tilt", "year"]) { "seasons" } else if has(&["gravity", "speed", "pull"]) { "earth forces=1" } else if has(&["earth", "moon"]) { "earth" } else { "all names=1" }),
        "moon" => {
            let age = [("new", 0.0), ("quarter", 0.25), ("half", 0.25), ("full", 0.5), ("last", 0.75)].iter().rev().find(|x| has(&[x.0])).map(|x| x.1 * MONTH);
            age.map_or("moon run=1".into(), |a| format!("moon age={a:.1}"))
        }
        "river" => {
            let at = [("source", 0.0), ("spring", 0.0), ("glacier", 0.0), ("mountain", 0.0), ("stream", 0.22), ("streams", 0.22), ("valley", 0.42), ("plain", 0.66), ("city", 0.66), ("delta", 1.0), ("mouth", 1.0), ("ocean", 1.0)].iter().find(|x| has(&[x.0])).map(|x| x.1);
            if has(&["cycle", "rain", "clouds"]) { "river show=cycle".into() } else { at.map_or("river show=all".into(), |a| format!("river at={a}")) }
        }
        _ => return crate::physics::scene(&words, &has),
    })
}

/// What stands next to a river on the map.
pub fn river_name(id: &str) -> String {
    match id {
        "huang" => "Yellow River".into(),
        "red" => "Red River".into(),
        "bluenile" => "Blue Nile".into(),
        _ => id[..1].to_uppercase() + &id[1..],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sunsets_are_the_ones_in_the_almanac() {
        // published times for the June solstice, in minutes after midnight
        for (name, rise, set) in [("Paris", 5 * 60 + 47, 21 * 60 + 58), ("London", 4 * 60 + 43, 21 * 60 + 21), ("Singapore", 7 * 60, 19 * 60 + 12), ("New York", 5 * 60 + 25, 20 * 60 + 31), ("Sydney", 7 * 60, 16 * 60 + 54)] {
            let (a, b) = daylight(city(name).unwrap(), 172);
            assert!((a * 60.0 - rise as f32).abs() < 4.0, "{name} rises at {}", clock(a));
            assert!((b * 60.0 - set as f32).abs() < 4.0, "{name} sets at {}", clock(b));
        }
        assert_eq!(hours(69.65, 172), 24.0);
        assert_eq!(hours(69.65, 355), 0.0);
        assert!((sun(172).0 - TILT).abs() < 0.1 && (sun(355).0 + TILT).abs() < 0.1);
    }

    #[test]
    fn words_become_numbers() {
        assert_eq!(scene("globe june paris singapore").unwrap(), "globe day=172 mark=\"Paris|Singapore\"");
        assert_eq!(scene("daylight december New York, Sydney").unwrap(), "daylight day=355 mark=\"New York|Sydney\"");
        assert_eq!(scene("orbit seasons").unwrap(), "orbit show=seasons");
        assert_eq!(scene("moon full").unwrap(), "moon age=14.8");
        assert_eq!(scene("river delta").unwrap(), "river at=1");
        assert_eq!(scene("globe day=80").unwrap(), "globe day=80");
        assert_eq!(scene("map Nile").unwrap(), "map river=\"nile\" lon=32 lat=16 span=44");
        assert_eq!(scene("map"), None);
        assert!(scene("map madrid berlin").unwrap().starts_with("map pin=\"-3.7,40.42,Madrid|13.4,52.52,Berlin\" lon=5 lat=46"));
        assert_eq!(scene("orbit planets").unwrap(), "orbit show=all names=1");
        assert_eq!(scene("kitchen"), None);
        assert_eq!((moon_name(0.0), moon_name(7.4), moon_name(29.4)), ("New moon", "First quarter", "New moon"));
        assert_eq!((date(172).as_str(), clock(21.97).as_str(), clock(0.05).as_str()), ("21 June", "9:58 PM", "12:03 AM"));
    }
}
