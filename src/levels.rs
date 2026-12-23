//! Worlds, levels and difficulty.
use crate::path::{self, Mount, Path, Shape, H, W};
use crate::rng::Rng;
use egui::{pos2, Pos2};

pub const WORLDS: usize = 6;
pub const PER_WORLD: usize = 10;

pub struct World {
    pub name: &'static str,
    pub line: &'static str,
    pub boss: &'static str,
    pub boss_line: &'static str,
    pub hint: &'static str,
}

pub const WORLD: [World; WORLDS] = [
    World { name: "First Light", line: "Open space, young stars", boss: "The Kraken", boss_line: "The deep has many arms.", hint: "Its sparks jam your cannon. Keep moving." },
    World { name: "Drift Nebula", line: "Slow gas and broken hulls", boss: "The Titan", boss_line: "Nothing passes my armour.", hint: "Break its plates before they grow back." },
    World { name: "Violet Expanse", line: "Old wars, still burning", boss: "The Dreadnought", boss_line: "Can you trust your own colours?", hint: "Its guns scramble your loaded marble." },
    World { name: "Shatter Reach", line: "A world in pieces", boss: "The Shardheart", boss_line: "I have more edges than you have shots.", hint: "Aim through the gap in the spinning shield." },
    World { name: "Frozen Halo", line: "Cold rings, dead light", boss: "The Star Eater", boss_line: "Slow. Slower. Still.", hint: "Its shots follow you and slow yours." },
    World { name: "Eclipse Crown", line: "Where light ends", boss: "The Tyrant", boss_line: "I was here before the light.", hint: "It changes shape twice. Watch closely." },
];

/// The sky painted behind each region, and behind the menus.
pub const SKY: [u64; WORLDS] = [11, 22, 33, 44, 10, 66];
pub const MENU_SKY: u64 = 55;

const NAMES: [[&str; PER_WORLD]; WORLDS] = [
    ["Launch Window", "Low Orbit", "Solar Bloom", "Long Haul", "Supply Line", "Near Corner", "Two Moons", "Slingshot", "Twin Comets", "Escape Velocity"],
    ["Gas Giant", "Slow Spiral", "Debris Field", "Nebula Bloom", "Cargo Run", "Quiet Sector", "Two Wrecks", "Tangled Drift", "Split Current", "Deep Fog"],
    ["Ion Petals", "Violet Coil", "Flak Wall", "Broadside", "Patrol Route", "Blind Corner", "Two Beacons", "Dogfight", "Crossfire", "Last Stand"],
    ["Fault Lines", "Glass Coil", "Starburst", "Fragments", "Crystal Run", "Cut Corner", "Two Mirrors", "Broken Orbit", "Twin Fractures", "Heart of Glass"],
    ["Cold Start", "Frozen Eye", "Frost Flower", "Glacier Drift", "Sled Run", "Cold Corner", "Two Lanterns", "Polar Lights", "Split Ice", "Absolute Zero"],
    ["Penumbra", "Dark Matter", "Corona", "Shadow Corner", "Accretion Line", "Gravity Wall", "Binary Star", "Solar Loops", "Twin Flares", "Event Horizon"],
];

/// Which track each level uses: no two levels share one. Every world opens gently and ends
/// on something big.
const PLAN: [[Shape; PER_WORLD]; WORLDS] = {
    use Shape::*;
    [
        [Spiral, Dome, Flower, Switchback, Snake, Corner, Twin, Sling, Double, Drop],
        [Offset, Disc, Rock, Wreath, Chevron, Fan, Stack, Coaster, SplitRows, Box],
        [Trefoil, Tilt, Bastion, Broadside, Fingers, Notch, Between, Coils, Sides, Diamond],
        [BrokenBox, Triangle, Burst, Cog, Zigzag, Diagonal, Mirror, Star, Halves, Heart],
        [Hex, Eye, Petals, Horseshoe, Funnel, Steps, Peanut, Braid, HalfRings, Zero],
        [Rainbow, Rows, Rays, Waves, Maze, Wall, Eight, Loops, Flares, Disk],
    ]
};

const IRON: [Shape; 10] = {
    use Shape::*;
    [Spiral, Corner, Twin, Flower, Double, Switchback, Polygon, Sides, Loops, Spiral]
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LevelId {
    /// World, level.
    Normal(usize, usize),
    Boss(usize),
    Iron(usize),
}

impl LevelId {
    pub fn world(&self) -> usize {
        match *self {
            LevelId::Normal(w, _) | LevelId::Boss(w) => w,
            LevelId::Iron(i) => i * WORLDS / 10,
        }
    }
    pub fn title(&self) -> String {
        match *self {
            LevelId::Normal(w, l) => NAMES[w][l].into(),
            LevelId::Boss(w) => WORLD[w].boss.into(),
            LevelId::Iron(i) => format!("Unbroken {}", i + 1),
        }
    }
    pub fn label(&self) -> String {
        match *self {
            LevelId::Normal(w, l) => format!("{}-{}", w + 1, l + 1),
            LevelId::Boss(w) => format!("{}-Boss", w + 1),
            LevelId::Iron(i) => format!("{} of 10", i + 1),
        }
    }
    /// Place in the adventure: 11 stops per world, the last one a boss.
    pub fn stop(&self) -> usize {
        match *self {
            LevelId::Normal(w, l) => w * 11 + l,
            LevelId::Boss(w) => w * 11 + 10,
            LevelId::Iron(i) => i,
        }
    }
    pub fn from_stop(n: usize) -> Option<LevelId> {
        let (w, l) = (n / 11, n % 11);
        (w < WORLDS).then(|| if l == 10 { LevelId::Boss(w) } else { LevelId::Normal(w, l) })
    }
    pub fn all() -> Vec<LevelId> {
        (0..WORLDS * 11).filter_map(LevelId::from_stop).chain((0..10).map(LevelId::Iron)).collect()
    }
}

#[derive(Clone)]
pub struct Level {
    pub id: LevelId,
    pub shape: Shape,
    pub paths: Vec<Path>,
    pub mount: Mount,
    pub colors: usize,
    /// Cruising speed, pixels a second.
    pub speed: f32,
    /// Points needed before no more marbles roll in.
    pub target: u32,
    /// Chance the next marble is the same colour as the last.
    pub repeat: f32,
    /// Seconds for the swift star.
    pub par: f32,
    /// Places a comet can appear.
    pub comets: Vec<Pos2>,
    pub tries: u32,
}

/// Some layouts are harder to cover than others, so they run slower. (Tuned with --selftest
/// to stay close to how hard each level was before it had its own track.)
fn pace(shape: Shape) -> f32 {
    match shape {
        Shape::Fan => 0.71,
        Shape::Mirror | Shape::Fingers => 0.77,
        Shape::Halves => 0.82,
        Shape::Rays => 0.85,
        Shape::Trefoil | Shape::Between | Shape::Flares => 0.9,
        Shape::Eye | Shape::Waves | Shape::Zero | Shape::Steps => 0.93,
        Shape::Bastion | Shape::Tilt | Shape::Rows | Shape::Rainbow => 0.95,
        _ => 1.0,
    }
}

impl Level {
    pub fn load(id: LevelId) -> Result<Level, String> {
        let (shape, seed, t) = match id {
            LevelId::Normal(w, l) => (PLAN[w][l], (w * 100 + l) as u64 + 11, (w as f32 + l as f32 / 12.0) / 6.0),
            LevelId::Boss(w) => (Shape::Boss, w as u64 + 900, w as f32 / 6.0),
            LevelId::Iron(i) => (IRON[i], i as u64 + 5000, 0.35 + i as f32 * 0.065),
        };
        let (paths, mount, tries) = path::build(shape, seed).map_err(|e| format!("{id:?} {shape:?}: {e}"))?;
        let boss = matches!(id, LevelId::Boss(_));
        let many = paths.len() > 1;
        let colors = if boss { 4 } else if t < 0.30 { 4 } else if t < 0.68 { 5 } else { 6 };
        let mut speed = 40.0 + 30.0 * t;
        if many {
            speed *= 0.60 - 0.06 * t;
        }
        if shape.crosses() || shape == Shape::Coils {
            speed *= 0.9 - 0.12 * t;
        } else if matches!(mount, Mount::Rail { .. }) {
            speed *= 0.9;
        }
        speed *= pace(shape);
        if boss {
            speed = 34.0 + 12.0 * t;
        }
        let target = (1000.0 + 2300.0 * t) as u32 / 50 * 50;
        // Short strings early on, where four colours already make matches easy; later
        // tracks have more colours. Bosses need longer ones: shots at them come through
        // gaps. (Tuned with --selftest: much lower and late tracks or bosses can't be won.)
        let repeat = if boss { 0.67 } else { 0.42 + 0.18 * t };
        let length: f32 = paths.iter().map(|p| p.len()).sum();
        let par = if boss { 45.0 + 75.0 * t } else { 45.0 + 70.0 * t }.round();
        let mut r = Rng::new(seed + 77);
        let mut comets: Vec<Pos2> = vec![];
        for _ in 0..4000 {
            if comets.len() == 5 || boss {
                break;
            }
            let c = pos2(r.range(26.0, W - 26.0), r.range(26.0, H - 26.0));
            let clear = paths.iter().flat_map(|p| p.pts.iter().step_by(6)).all(|q| q.distance(c) > 37.0);
            if clear && mount.distance(c) > 70.0 && comets.iter().all(|q| q.distance(c) > 110.0) {
                comets.push(c);
            }
        }
        debug_assert!(length > 0.0);
        Ok(Level { id, shape, paths, mount, colors, speed, target, repeat, par, comets, tries })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_levels_share_a_track() {
        let all: Vec<Shape> = PLAN.iter().flatten().copied().collect();
        for (i, s) in all.iter().enumerate() {
            assert!(!all[..i].contains(s), "{s:?} is used twice");
        }
    }
}
