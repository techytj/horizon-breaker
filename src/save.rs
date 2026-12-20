//! Progress and settings, kept in the person's own data folder.
use crate::game::Perks;
use crate::levels::{LevelId, WORLDS};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const STOPS: usize = WORLDS * 11;

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Debug)]
pub struct Best {
    /// Bits: cleared, beat the swift time, never let the chain get close.
    pub stars: u8,
    pub score: u32,
    pub time: f32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Save {
    pub version: u32,
    /// Furthest stop open on the journey.
    pub open: usize,
    pub best: Vec<Best>,
    pub perks: [u8; 4],
    pub lives: u8,
    pub run_score: u32,
    pub journey_best: u32,
    pub endless_best: Vec<u32>,
    pub iron_best: u32,
    pub rush_best: f32,
    pub trial_best: Vec<f32>,
    pub music: f32,
    pub sfx: f32,
    /// The original glass marbles instead of meteors.
    pub glass: bool,
    pub calm: bool,
    pub fullscreen: bool,
    pub seen_help: bool,
    pub controls: crate::controls::Controls,
}

impl Default for Save {
    fn default() -> Self {
        Save {
            version: 1,
            open: 0,
            best: vec![Best::default(); STOPS],
            perks: [0; 4],
            lives: 3,
            run_score: 0,
            journey_best: 0,
            endless_best: vec![0; STOPS],
            iron_best: 0,
            rush_best: 0.0,
            trial_best: vec![0.0; STOPS],
            music: 0.6,
            sfx: 0.8,
            glass: false,
            calm: false,
            fullscreen: false,
            seen_help: false,
            controls: Default::default(),
        }
    }
}

impl Save {
    fn file() -> Option<PathBuf> {
        #[cfg(target_os = "android")]
        return crate::android::files_dir().map(|d| d.join("progress.json"));
        #[allow(unreachable_code)]
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let dir = if cfg!(windows) {
            var("APPDATA")?
        } else if cfg!(target_os = "macos") {
            var("HOME")?.join("Library/Application Support")
        } else {
            var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?
        };
        Some(dir.join("horizon-breaker").join("progress.json"))
    }

    pub fn load() -> Save {
        let Some(p) = Self::file() else { return Save::default() };
        // Until 1.0 the game was called Horizon Breaker 2: carry on from where it left off.
        #[cfg(not(target_os = "android"))]
        if !p.exists() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
                let _ = std::fs::copy(dir.with_file_name("horizon-breaker-2").join("progress.json"), &p);
            }
        }
        let Ok(text) = std::fs::read_to_string(&p) else { return Save::default() };
        match serde_json::from_str::<Save>(&text) {
            Ok(mut s) => {
                s.controls.check();
                s.best.resize(STOPS, Best::default());
                s.endless_best.resize(STOPS, 0);
                s.trial_best.resize(STOPS, 0.0);
                s.open = s.open.min(STOPS - 1);
                s.lives = s.lives.clamp(1, 9);
                s.perks.iter_mut().for_each(|p| *p = (*p).min(3));
                s
            }
            Err(_) => {
                // Keep the unreadable file rather than overwriting someone's progress.
                let _ = std::fs::rename(&p, p.with_extension("damaged.json"));
                Save::default()
            }
        }
    }

    pub fn store(&self) {
        let Some(p) = Self::file() else { return };
        let Ok(text) = serde_json::to_string_pretty(self) else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        // Write beside it, then swap, so a crash can't leave half a file.
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }

    pub fn stars(&self) -> u32 {
        self.best.iter().map(|b| b.stars.count_ones()).sum()
    }
    pub fn spent(&self) -> u32 {
        self.perks.iter().map(|n| (0..*n as u32).map(perk_cost).sum::<u32>()).sum()
    }
    pub fn free_stars(&self) -> u32 {
        self.stars().saturating_sub(self.spent())
    }
    pub fn perks(&self) -> Perks {
        Perks { comets: self.perks[0], comet_pts: self.perks[1], powers: self.perks[2], strength: self.perks[3] }
    }
    pub fn cleared(&self, id: LevelId) -> bool {
        self.best[id.stop()].stars & 1 == 1
    }
    pub fn worlds_cleared(&self) -> usize {
        (0..WORLDS).filter(|w| self.cleared(LevelId::Boss(*w))).count()
    }
}

pub fn perk_cost(level: u32) -> u32 {
    [6, 14, 26][level.min(2) as usize]
}
