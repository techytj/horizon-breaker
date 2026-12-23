//! Progress and settings, kept in the person's own data folder.
use crate::game::Perks;
use crate::levels::{LevelId, WORLDS};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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
    pub name: String,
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
    /// The victories earned, by id, and the counts behind them.
    pub victories: Vec<String>,
    pub tally: crate::victory::Tally,
}

impl Default for Save {
    fn default() -> Self {
        Save {
            version: 1,
            name: String::new(),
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
            victories: vec![],
            tally: Default::default(),
        }
    }
}

/// How many people can keep their own progress.
pub const PLAYERS: usize = 3;
/// The longest name.
pub const NAME: usize = 12;

/// Everyone's progress, and who played last.
pub struct Players {
    pub saves: [Option<Save>; PLAYERS],
    pub last: usize,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Last {
    player: usize,
}

/// The folder everything is kept in.
pub fn folder() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    return crate::android::files_dir();
    #[allow(unreachable_code)]
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?
    };
    Some(dir.join("horizon-breaker"))
}

/// Player 1 keeps the file name from before there were players.
fn file(dir: &Path, slot: usize) -> PathBuf {
    dir.join(if slot == 0 { "progress.json".into() } else { format!("progress-{}.json", slot + 1) })
}

/// Write beside it, then swap, so a crash can't leave half a file.
fn write(p: &Path, text: &str) {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, p);
    }
}

impl Players {
    pub fn load(dir: &Path) -> Players {
        let note = dir.join("players.json");
        // Until 1.0 the game was called Horizon Breaker 2: carry on from where it left off.
        #[cfg(not(target_os = "android"))]
        if !note.exists() && (0..PLAYERS).all(|i| !file(dir, i).exists()) {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::copy(dir.with_file_name("horizon-breaker-2").join("progress.json"), file(dir, 0));
        }
        let mut saves: [Option<Save>; PLAYERS] = std::array::from_fn(|i| Save::read(&file(dir, i)));
        if saves.iter().all(|s| s.is_none()) {
            saves[0] = Some(Save::default());
        }
        let last = std::fs::read_to_string(note).ok().and_then(|t| serde_json::from_str::<Last>(&t).ok()).unwrap_or_default().player;
        let last = if saves.get(last).is_some_and(|s| s.is_some()) { last } else { saves.iter().position(|s| s.is_some()).unwrap_or(0) };
        Players { saves, last }
    }

    /// Nobody's real progress: for pictures and tests.
    pub fn blank() -> Players {
        Players { saves: [Some(Save::default()), None, None], last: 0 }
    }
}

/// Remember who is playing.
pub fn remember(dir: &Path, slot: usize) {
    if let Ok(t) = serde_json::to_string(&Last { player: slot }) {
        write(&dir.join("players.json"), &t);
    }
}

/// Erase a player's progress for good.
pub fn remove(dir: &Path, slot: usize) {
    let _ = std::fs::remove_file(file(dir, slot));
}

impl Save {
    fn read(p: &Path) -> Option<Save> {
        if !p.exists() {
            return None;
        }
        match std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Save>(&t).ok()) {
            Some(mut s) => {
                s.controls.check();
                s.best.resize(STOPS, Best::default());
                s.endless_best.resize(STOPS, 0);
                s.trial_best.resize(STOPS, 0.0);
                s.open = s.open.min(STOPS - 1);
                s.lives = s.lives.clamp(1, 9);
                s.perks.iter_mut().for_each(|p| *p = (*p).min(3));
                s.name = s.name.chars().filter(|c| !c.is_control()).take(NAME).collect();
                Some(s)
            }
            None => {
                // Keep the unreadable file rather than overwriting someone's progress.
                let _ = std::fs::rename(p, p.with_extension("damaged.json"));
                Some(Save::default())
            }
        }
    }

    pub fn store(&self, dir: &Path, slot: usize) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            write(&file(dir, slot), &text);
        }
    }

    /// What to call this player.
    pub fn called(&self, slot: usize) -> String {
        if self.name.is_empty() { format!("Player {}", slot + 1) } else { self.name.clone() }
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
    /// The last life is gone: the world you've reached starts over from its first track,
    /// with new lives and a new score. Stars, bests and earlier worlds are kept.
    pub fn out_of_lives(&mut self) -> LevelId {
        self.open -= self.open % 11;
        self.lives = 3;
        self.run_score = 0;
        LevelId::from_stop(self.open).unwrap_or(LevelId::Normal(0, 0))
    }
    pub fn worlds_cleared(&self) -> usize {
        (0..WORLDS).filter(|w| self.cleared(LevelId::Boss(*w))).count()
    }
}

pub fn perk_cost(level: u32) -> u32 {
    [6, 14, 26][level.min(2) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hb-test-{}-{name}", std::process::id())).join("horizon-breaker");
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn losing_every_life_starts_the_world_over() {
        for (open, back) in [(0, 0), (7, 0), (11, 11), (21, 11), (60, 55), (STOPS - 1, 55)] {
            let mut s = Save { open, lives: 0, run_score: 900, ..Default::default() };
            s.best[open].stars = 7;
            assert_eq!(s.out_of_lives().stop(), back);
            assert!(s.open == back && s.lives == 3 && s.run_score == 0 && s.best[open].stars == 7);
        }
    }

    #[test]
    fn an_older_save_becomes_player_one() {
        let d = temp("old");
        std::fs::write(d.join("progress.json"), r#"{"open":30,"lives":3,"perks":[2,1,0,0],"seen_help":true}"#).unwrap();
        let p = Players::load(&d);
        let s = p.saves[0].as_ref().unwrap();
        assert!(p.last == 0 && s.open == 30 && s.perks == [2, 1, 0, 0] && s.called(0) == "Player 1");
        assert!(p.saves[1].is_none() && p.saves[2].is_none());
        std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
    }

    #[test]
    fn players_are_kept_apart() {
        let d = temp("apart");
        let p = Players::load(&d);
        assert!(p.saves[0].is_some() && p.saves[1].is_none(), "there is always someone to play as");
        for (slot, name, open) in [(0, "Ann", 5), (1, "Bo", 20), (2, "Cy", 40)] {
            let mut s = Save { name: name.into(), open, ..Save::default() };
            s.tally.marbles = open as u32;
            s.victories.push(format!("v{slot}"));
            s.store(&d, slot);
        }
        remember(&d, 2);
        let p = Players::load(&d);
        assert_eq!(p.last, 2);
        let got: Vec<_> = p.saves.iter().flatten().map(|s| (s.name.as_str(), s.open, s.tally.marbles, s.victories.join(","))).collect();
        assert_eq!(got, [("Ann", 5, 5, "v0".into()), ("Bo", 20, 20, "v1".into()), ("Cy", 40, 40, "v2".into())]);
        // erasing one leaves the others, and the game opens on someone who is still there
        remove(&d, 2);
        let p = Players::load(&d);
        assert!(p.last == 0 && p.saves[2].is_none() && p.saves[1].as_ref().unwrap().open == 20);
        // a file that can't be read is kept, and doesn't touch anyone else's
        std::fs::write(d.join("progress-2.json"), "{oops").unwrap();
        let p = Players::load(&d);
        assert!(p.saves[1].as_ref().unwrap().open == 0 && p.saves[0].as_ref().unwrap().open == 5);
        assert!(d.join("progress-2.damaged.json").exists());
        std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
    }

    #[test]
    fn erasing_player_one_does_not_bring_an_old_copy_back() {
        let d = temp("erase");
        let two = d.with_file_name("horizon-breaker-2");
        std::fs::create_dir_all(&two).unwrap();
        std::fs::write(two.join("progress.json"), r#"{"open":9}"#).unwrap();
        assert_eq!(Players::load(&d).saves[0].as_ref().unwrap().open, 9, "carried over once");
        Save::default().store(&d, 1);
        remember(&d, 1);
        remove(&d, 0);
        let p = Players::load(&d);
        assert!(p.saves[0].is_none() && p.last == 1);
        std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
    }
}
