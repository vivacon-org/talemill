//! Worlds, heights and things with their numbers (packs/experiments/*.toml). The files are
//! part of the program, so an experiment needs no disk and always knows the same.
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct World {
    pub id: String,
    pub name: String,
    /// "on the Moon"
    pub on: String,
    pub names: Vec<String>,
    /// Metres per second faster after every second.
    pub gravity: f64,
    /// Kilograms per cubic metre at the ground.
    pub air: f64,
    /// Metres up until the air has a third of its strength.
    pub thin: f64,
    pub radius: f64,
    pub escape: f64,
    pub sky: String,
    pub ground: String,
    pub source: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Place {
    pub id: String,
    pub names: Vec<String>,
    pub say: String,
    pub height: f64,
    pub shape: String,
    /// It stands only there.
    pub world: String,
    pub source: String,
    pub hidden: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Thing {
    pub id: String,
    pub names: Vec<String>,
    pub say: String,
    pub the: String,
    pub short: String,
    pub icon: String,
    pub mass: f64,
    pub across: f64,
    pub drag: f64,
    pub settles: f64,
    pub bounce: f64,
    pub alive: bool,
    pub how: String,
    pub source: String,
    pub joke: Vec<String>,
    pub last: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Mark {
    pub v: f64,
    pub say: String,
    pub source: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Car {
    pub mass: f64,
    pub source: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Data {
    #[serde(default)]
    pub world: Vec<World>,
    #[serde(default)]
    pub place: Vec<Place>,
    #[serde(default)]
    pub thing: Vec<Thing>,
    #[serde(default)]
    pub speed: Vec<Mark>,
    #[serde(default)]
    pub height: Vec<Mark>,
    #[serde(default)]
    pub car: Car,
}

const FILES: [&str; 4] = [
    include_str!("../../../packs/experiments/worlds.toml"),
    include_str!("../../../packs/experiments/places.toml"),
    include_str!("../../../packs/experiments/things.toml"),
    include_str!("../../../packs/experiments/compare.toml"),
];

/// All data. A mistake in a file is found by the tests, never by a user.
pub static DATA: LazyLock<Data> = LazyLock::new(|| {
    let read = |i: usize| toml::from_str::<Data>(FILES[i]).unwrap_or_else(|e| { log::warn!("packs/experiments: {e}"); Data::default() });
    let compare = read(3);
    let mut worlds = read(0).world;
    // not every article names it; it follows from the pull and the size
    for w in worlds.iter_mut().filter(|w| w.escape <= 0.0) {
        w.escape = (2.0 * w.gravity * w.radius).sqrt();
    }
    Data { world: worlds, place: read(1).place, thing: read(2).thing, speed: compare.speed, height: compare.height, car: compare.car }
});

/// The files can be read; for the tests.
pub fn mistakes() -> Vec<String> {
    FILES.iter().filter_map(|f| toml::from_str::<Data>(f).err().map(|e| e.to_string())).collect()
}

/// A world by its id or name; the Earth when nothing is said.
pub fn world(name: &str) -> &'static World {
    let n = name.trim().to_lowercase();
    static NOWHERE: LazyLock<World> = LazyLock::new(World::default);
    DATA.world.iter().find(|w| w.id == n || w.name.to_lowercase() == n).or(DATA.world.first()).unwrap_or(&NOWHERE)
}
pub fn place(name: &str) -> Option<&'static Place> {
    let n = name.trim().to_lowercase();
    DATA.place.iter().find(|p| p.id == n || p.names.contains(&n))
}
pub fn thing(name: &str) -> Option<&'static Thing> {
    let n = name.trim().to_lowercase();
    DATA.thing.iter().find(|p| p.id == n || p.names.contains(&n))
}

impl World {
    /// How strongly it pulls at a height, and how thick the air is there.
    pub fn pull(&self, y: f64) -> f64 {
        let k = self.radius / (self.radius + y.max(0.0));
        self.gravity * k * k
    }
    pub fn thick(&self, y: f64) -> f64 {
        if self.air > 0.0 { self.air * crate::num::exp(-y.max(0.0) / self.thin) } else { 0.0 }
    }
}

impl Thing {
    /// Drag coefficient times area, in square metres.
    pub fn grip(&self) -> f64 {
        if self.settles > 0.0 {
            // at this speed the air pushes as strongly as the Earth pulls
            let earth = world("earth");
            return 2.0 * self.mass * earth.gravity / (earth.air * self.settles * self.settles);
        }
        self.drag * crate::num::PI * self.across * self.across / 4.0
    }
}
