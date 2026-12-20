//! Victories: fifty things to aim for, kept separately for each player.
use crate::game::{Ev, Game, Load, Phase, Power};
use crate::levels::{LevelId, PER_WORLD, WORLDS};
use crate::path::Mount;
use crate::save::Save;
use serde::{Deserialize, Serialize};

pub const GROUPS: [&str; 5] = ["Adventure", "Skill", "Powers", "Modes", "Mastery"];

/// What a player has done, over every game played.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Tally {
    pub marbles: u32,
    pub powers: u32,
    pub gaps: u32,
    pub comets: u32,
    /// The best so far, in one go.
    pub best_match: u32,
    pub best_combo: u32,
    pub best_streak: u32,
    pub best_storm: u32,
    pub best_volley: u32,
    pub best_paint: u32,
    pub endless_stage: u32,
    pub iron_far: u32,
    pub rush_far: u32,
    /// One bit for each power set off, cannon won with and mode finished.
    pub kinds: u32,
    pub mounts: u32,
    pub modes: u32,
    pub saved_shot: bool,
    pub both_barrels: bool,
    pub late_rewind: bool,
    pub close_call: bool,
    pub no_swap: bool,
    pub no_power: bool,
    pub swift_boss: bool,
    pub swift_trial: bool,
}

pub struct Victory {
    /// Written in the save: never change one.
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub goal: u32,
    have: fn(&Save) -> u32,
}

impl Victory {
    /// How far along a player is, up to the goal.
    pub fn have(&self, s: &Save) -> u32 {
        if self.won(s) { self.goal } else { (self.have)(s).min(self.goal) }
    }
    pub fn won(&self, s: &Save) -> bool {
        s.victories.iter().any(|v| v == self.id)
    }
}

const fn v(id: &'static str, name: &'static str, about: &'static str, goal: u32, have: fn(&Save) -> u32) -> Victory {
    Victory { id, name, about, goal, have }
}

fn bosses(s: &Save) -> u32 {
    s.worlds_cleared() as u32
}
fn tracks(s: &Save) -> u32 {
    (0..WORLDS).flat_map(|w| (0..PER_WORLD).map(move |l| LevelId::Normal(w, l))).filter(|id| s.cleared(*id)).count() as u32
}
fn with_star(s: &Save, bit: u8) -> u32 {
    s.best.iter().filter(|b| b.stars & bit != 0).count() as u32
}
fn best_stage(s: &Save) -> u32 {
    s.best.chunks(PER_WORLD + 1).map(|w| w.iter().map(|b| b.stars.count_ones()).sum()).max().unwrap_or(0)
}

/// Ten to a group, in the order of `GROUPS`.
pub const ALL: [Victory; 50] = [
    v("track-1", "Lift-Off", "Clear your first track.", 1, tracks),
    v("boss-1", "Giant Down", "Beat your first boss.", 1, bosses),
    v("stars-25", "Stargazer", "Earn 25 stars.", 25, Save::stars),
    v("boss-3", "Monster Hunter", "Beat three different bosses.", 3, bosses),
    v("track-30", "Deep Space", "Clear 30 Adventure tracks.", 30, tracks),
    v("stars-100", "Star Collector", "Earn 100 stars.", 100, Save::stars),
    v("stage-full", "Perfect Stage", "Earn every star in one stage.", 33, best_stage),
    v("track-60", "Edge of Space", "Clear all 60 Adventure tracks.", 60, tracks),
    v("boss-6", "Horizon Broken", "Beat all six bosses.", 6, bosses),
    v("stars-all", "Constellation", "Earn all 198 stars.", 198, Save::stars),
    //
    v("match-6", "Big Handful", "Clear six marbles in one match.", 6, |s| s.tally.best_match),
    v("match-9", "Cluster", "Clear nine marbles in one match.", 9, |s| s.tally.best_match),
    v("combo-3", "Domino", "Set off a chain of x3.", 3, |s| s.tally.best_combo),
    v("combo-5", "Chain Reaction", "Set off a chain of x5.", 5, |s| s.tally.best_combo),
    v("streak-10", "In the Zone", "Make ten matches in a row without a miss.", 10, |s| s.tally.best_streak),
    v("gap-1", "Thread the Needle", "Shoot through a gap and make a match.", 1, |s| s.tally.gaps),
    v("gap-100", "Needle Master", "Match through a gap 100 times.", 100, |s| s.tally.gaps),
    v("close-call", "Close Call", "Win after the chain has all but reached the black hole.", 1, |s| s.tally.close_call as u32),
    v("no-swap", "No Second Thoughts", "Clear a track without swapping.", 1, |s| s.tally.no_swap as u32),
    v("swift-boss", "Giant Slayer", "Beat a boss within its swift time.", 1, |s| s.tally.swift_boss as u32),
    //
    v("power-1", "Power Up", "Set off a power marble.", 1, |s| s.tally.powers),
    v("power-100", "Power Hungry", "Set off 100 power marbles.", 100, |s| s.tally.powers),
    v("power-all", "Full Set", "Set off all ten powers. Double is in Endless.", 10, |s| s.tally.kinds.count_ones()),
    v("power-saved", "Rainy Day", "Save a power, then fire it later.", 1, |s| s.tally.saved_shot as u32),
    v("power-two", "Both Barrels", "Hold two powers in the cannon at once.", 1, |s| s.tally.both_barrels as u32),
    v("storm-10", "Perfect Storm", "Clear ten marbles with one Ion Storm.", 10, |s| s.tally.best_storm),
    v("volley-3", "Three for Three", "Hit with all three rockets of a volley.", 3, |s| s.tally.best_volley),
    v("paint-7", "Fresh Paint", "Match seven marbles soon after a Paint Splash.", 7, |s| s.tally.best_paint),
    v("rewind-late", "Turn Back Time", "Set off Rewind when the chain is close to the end.", 1, |s| s.tally.late_rewind as u32),
    v("power-none", "Bare Hands", "Clear a track without setting off a power.", 1, |s| s.tally.no_power as u32),
    //
    v("trial-1", "On the Clock", "Set a time in Against the Clock.", 1, trials),
    v("trial-swift", "Faster Than Light", "Beat a swift time in Against the Clock.", 1, |s| s.tally.swift_trial as u32),
    v("trial-20", "Timekeeper", "Set a time on 20 tracks.", 20, trials),
    v("endless-5", "Going the Distance", "Reach stage 5 in Endless.", 5, |s| s.tally.endless_stage),
    v("endless-10", "No End in Sight", "Reach stage 10 in Endless.", 10, |s| s.tally.endless_stage),
    v("endless-tracks", "Change of Scenery", "Play Endless on five different tracks.", 5, |s| s.endless_best.iter().filter(|b| **b > 0).count() as u32),
    v("iron-5", "Still Standing", "Clear five Unbroken tracks in one run.", 5, |s| s.tally.iron_far),
    v("iron-10", "Unbroken", "Clear all ten Unbroken tracks in one run.", 10, |s| s.tally.iron_far),
    v("rush-3", "Back to Back", "Beat three bosses in one Boss Run.", 3, rush),
    v("rush-6", "Boss of Bosses", "Finish a Boss Run.", 6, rush),
    //
    v("marbles-1000", "Marble Mover", "Clear 1,000 marbles.", 1000, |s| s.tally.marbles),
    v("marbles-10000", "Meteor Storm", "Clear 10,000 marbles.", 10_000, |s| s.tally.marbles),
    v("comet-1", "Comet Catcher", "Shoot down a comet.", 1, |s| s.tally.comets),
    v("comet-100", "Comet Chaser", "Shoot down 100 comets.", 100, |s| s.tally.comets),
    v("cannons", "Every Angle", "Win with a turning, a hopping and a sliding cannon.", 3, |s| s.tally.mounts.count_ones()),
    v("modes", "Grand Tour", "Play a game to its end in all five modes.", 5, |s| s.tally.modes.count_ones()),
    v("swift-10", "Quick Hands", "Earn ten Swift stars.", 10, |s| with_star(s, 2)),
    v("untouched-10", "Untouchable", "Earn ten Untouched stars.", 10, |s| with_star(s, 4)),
    v("upgrade-1", "Tinkerer", "Buy an upgrade in the Workshop.", 1, |s| s.perks.iter().map(|p| *p as u32).sum()),
    v("upgrade-3", "Fully Charged", "Take one upgrade all the way.", 3, |s| s.perks.iter().map(|p| *p as u32).max().unwrap_or(0)),
];

fn trials(s: &Save) -> u32 {
    s.trial_best.iter().filter(|t| **t > 0.0).count() as u32
}
fn rush(s: &Save) -> u32 {
    // (a finished run from before victories were counted still shows in the best time)
    if s.rush_best > 0.0 { 6 } else { s.tally.rush_far }
}

/// Note every victory newly earned, and say which.
pub fn award(s: &mut Save) -> Vec<usize> {
    let new: Vec<usize> = (0..ALL.len()).filter(|i| !ALL[*i].won(s) && (ALL[*i].have)(s) >= ALL[*i].goal).collect();
    s.victories.extend(new.iter().map(|i| ALL[*i].id.to_string()));
    new
}

pub fn count(s: &Save) -> usize {
    ALL.iter().filter(|v| v.won(s)).count()
}

/// Which mode a game was, for the tally.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Journey,
    Endless,
    Trial,
    Iron,
    Rush,
}

/// Watches one game being played.
#[derive(Default)]
pub struct Run {
    cleared: u32,
    swaps: u32,
    powers: u32,
    /// Rockets of the latest volley that have hit.
    volley: u32,
    /// Until when a match still counts as following a Paint Splash.
    paint: f32,
    /// A power has been put aside, and (second) a marble fired since.
    aside: bool,
    waited: bool,
}

impl Run {
    /// What just happened. Call it after each step or two, with the events since the last.
    pub fn see(&mut self, ev: &[Ev], g: &Game, t: &mut Tally) {
        for e in ev {
            match *e {
                Ev::Match { n, combo, .. } => {
                    let n = n as u32;
                    t.best_match = t.best_match.max(n);
                    t.best_combo = t.best_combo.max(combo + 1);
                    if g.time < self.paint {
                        t.best_paint = t.best_paint.max(n);
                    }
                }
                Ev::Streak(n) => t.best_streak = t.best_streak.max(n),
                Ev::Gap(..) => t.gaps += 1,
                Ev::CometHit(..) => t.comets += 1,
                Ev::Swap => {
                    self.swaps += 1;
                    if g.spare != Load::Marble && !self.aside {
                        (self.aside, self.waited) = (true, false);
                    }
                }
                Ev::Fire(Load::Marble) => self.waited = true,
                Ev::Fire(k) => {
                    if self.aside && g.spare == Load::Marble {
                        t.saved_shot |= self.waited;
                        self.aside = false;
                    }
                    if k == Load::Rockets {
                        self.volley = 0;
                    }
                }
                Ev::Hit(Load::Rockets, _) => {
                    self.volley += 1;
                    t.best_volley = t.best_volley.max(self.volley.min(3));
                }
                Ev::Hit(Load::Lightning, n) => t.best_storm = t.best_storm.max(n),
                Ev::Splash(..) => self.paint = g.time + 12.0,
                Ev::Got(p, _) => {
                    self.powers += 1;
                    t.powers += 1;
                    t.kinds |= 1 << Power::ALL.iter().position(|q| *q == p).unwrap_or(0);
                    t.late_rewind |= p == Power::Reverse && g.tracks.iter().any(|t| t.front_frac() > 0.7);
                }
                _ => {}
            }
        }
        t.both_barrels |= g.load != Load::Marble && g.spare != Load::Marble;
        t.marbles += g.cleared.saturating_sub(self.cleared);
        self.cleared = g.cleared;
        if g.endless {
            t.endless_stage = t.endless_stage.max(g.stage);
        }
    }

    /// The game has ended. `worst` is the closest the chain came, from 0 to 1.
    pub fn done(&mut self, kind: Kind, g: &Game, worst: f32, t: &mut Tally) {
        t.modes |= 1 << kind as u32;
        if g.phase != Phase::Won {
            return;
        }
        let boss = matches!(g.level.id, LevelId::Boss(_));
        t.mounts |= match g.level.mount {
            Mount::Fixed(_) => 1,
            Mount::Twin(..) => 2,
            Mount::Rail { .. } | Mount::Column { .. } => 4,
        };
        t.close_call |= worst >= 0.9;
        t.no_swap |= !boss && self.swaps == 0;
        t.no_power |= !boss && self.powers == 0;
        t.swift_boss |= boss && g.time <= g.level.par;
        match (kind, g.level.id) {
            (Kind::Trial, _) => t.swift_trial |= g.time <= g.level.par,
            (Kind::Iron, LevelId::Iron(i)) => t.iron_far = t.iron_far.max(i as u32 + 1),
            (Kind::Rush, LevelId::Boss(w)) => t.rush_far = t.rush_far.max(w as u32 + 1),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::Bot;
    use crate::game::{Perks, DT};
    use crate::levels::Level;
    use crate::save::Best;
    use egui::Pos2;

    fn game(id: LevelId) -> Game {
        Game::new(Level::load(id).unwrap(), Perks::default(), false, 1)
    }

    #[test]
    fn fifty_different_ones_that_can_all_be_earned() {
        for (i, v) in ALL.iter().enumerate() {
            assert!(v.goal > 0);
            assert!(ALL[..i].iter().all(|w| w.id != v.id && w.name != v.name), "{} twice", v.name);
        }
        assert_eq!(ALL.len(), GROUPS.len() * 10);
        let mut s = Save::default();
        assert!(award(&mut s).is_empty(), "a new player starts with none");
        s.best.fill(Best { stars: 7, score: 1, time: 1.0 });
        s.perks = [3; 4];
        s.trial_best.fill(9.0);
        s.endless_best.fill(9);
        let n = 20_000;
        s.tally = Tally {
            marbles: n, powers: n, gaps: n, comets: n, best_match: n, best_combo: n, best_streak: n, best_storm: n, best_volley: 3, best_paint: n,
            endless_stage: n, iron_far: 10, rush_far: 6, kinds: (1 << Power::ALL.len()) - 1, mounts: 7, modes: 31,
            saved_shot: true, both_barrels: true, late_rewind: true, close_call: true, no_swap: true, no_power: true, swift_boss: true, swift_trial: true,
        };
        assert_eq!(award(&mut s).len(), 50);
        assert!(award(&mut s).is_empty(), "each is earned once");
        // and they stay earned
        s.perks = [0; 4];
        assert!(ALL.iter().all(|v| v.have(&s) == v.goal) && count(&s) == 50);
    }

    #[test]
    fn a_power_saved_and_fired_later_counts() {
        let (mut g, mut r, mut t) = (game(LevelId::Normal(0, 0)), Run::default(), Tally::default());
        // fired straight away: no
        r.see(&[Ev::Fire(Load::Cannon)], &g, &mut t);
        assert!(!t.saved_shot);
        // put aside and taken straight back: no
        g.spare = Load::Cannon;
        r.see(&[Ev::Swap], &g, &mut t);
        (g.load, g.spare) = (Load::Cannon, Load::Marble);
        r.see(&[Ev::Swap], &g, &mut t);
        r.see(&[Ev::Fire(Load::Cannon)], &g, &mut t);
        assert!(!t.saved_shot);
        // put aside, a marble fired, then used: yes
        (g.load, g.spare) = (Load::Marble, Load::Cannon);
        r.see(&[Ev::Swap], &g, &mut t);
        r.see(&[Ev::Fire(Load::Marble)], &g, &mut t);
        // (firing a newer one in front leaves the saved one where it is)
        r.see(&[Ev::Fire(Load::Paint)], &g, &mut t);
        assert!(!t.saved_shot && !t.both_barrels);
        g.spare = Load::Marble;
        r.see(&[Ev::Swap, Ev::Fire(Load::Cannon)], &g, &mut t);
        assert!(t.saved_shot);
        (g.load, g.spare) = (Load::Paint, Load::Cannon);
        r.see(&[], &g, &mut t);
        assert!(t.both_barrels);
    }

    #[test]
    fn rockets_paint_and_storms_count() {
        let (mut g, mut r, mut t) = (game(LevelId::Normal(0, 0)), Run::default(), Tally::default());
        let hit = Ev::Hit(Load::Rockets, 2);
        let m = |n| Ev::Match { p: Pos2::ZERO, n, combo: 1, pts: 0 };
        r.see(&[Ev::Fire(Load::Rockets), hit, hit], &g, &mut t);
        r.see(&[Ev::Fire(Load::Rockets), hit], &g, &mut t);
        assert_eq!(t.best_volley, 2, "two volleys don't add up");
        r.see(&[Ev::Fire(Load::Rockets), hit, hit, hit, Ev::Hit(Load::Lightning, 12)], &g, &mut t);
        assert_eq!((t.best_volley, t.best_storm), (3, 12));
        r.see(&[m(8)], &g, &mut t);
        assert_eq!((t.best_match, t.best_combo, t.best_paint), (8, 2, 0));
        g.time = 20.0;
        r.see(&[Ev::Splash(Pos2::ZERO, 1), m(7)], &g, &mut t);
        g.time = 40.0;
        r.see(&[m(9)], &g, &mut t);
        assert_eq!((t.best_paint, t.best_match), (7, 9));
    }

    #[test]
    fn the_end_of_a_game_counts() {
        let mut t = Tally::default();
        let mut g = game(LevelId::Boss(2));
        g.phase = Phase::Lost;
        Run::default().done(Kind::Rush, &g, 1.0, &mut t);
        assert_eq!(t, Tally { modes: 16, ..Default::default() }, "losing only counts as having played");
        (g.phase, g.time) = (Phase::Won, 5.0);
        Run::default().done(Kind::Rush, &g, 0.5, &mut t);
        assert!(t.rush_far == 3 && t.swift_boss && !t.no_swap && !t.no_power && !t.close_call);
        let mut g = game(LevelId::Iron(4));
        (g.phase, g.time) = (Phase::Won, 5000.0);
        Run { swaps: 1, ..Default::default() }.done(Kind::Iron, &g, 0.95, &mut t);
        assert!(t.iron_far == 5 && t.close_call && !t.no_swap && t.no_power && !t.swift_trial);
        assert_eq!(t.modes, 24);
    }

    /// How hard are they? Run with: cargo test --release how_hard -- --ignored --nocapture
    #[test]
    #[ignore]
    fn how_hard() {
        for (who, pace, slip) in [("sharp", 0.6, 0.0), ("casual", 1.15, 0.3)] {
            let mut s = Save::default();
            let mut at = vec![];
            for (n, stop) in (0..66).chain(0..66).enumerate() {
                let endless = n >= 66;
                if endless && stop % 6 != 0 {
                    continue;
                }
                let id = LevelId::from_stop(stop).unwrap();
                let mut g = Game::new(Level::load(id).unwrap(), Perks::default(), endless, n as u64 + 3);
                let (mut b, mut r, mut worst) = (Bot::new(pace, slip, n as u64), Run::default(), 0.0f32);
                for _ in 0..(600.0 / DT) as usize {
                    b.act(&mut g);
                    g.step();
                    worst = worst.max(g.tracks.iter().map(|t| t.front_frac()).fold(0.0, f32::max));
                    let ev: Vec<Ev> = g.events.drain(..).collect();
                    r.see(&ev, &g, &mut s.tally);
                    if matches!(g.phase, Phase::Won | Phase::Lost) {
                        break;
                    }
                }
                r.done(if endless { Kind::Endless } else { Kind::Journey }, &g, worst, &mut s.tally);
                if !endless && g.phase == Phase::Won {
                    s.best[stop].stars |= 1 | if g.time <= g.level.par { 2 } else { 0 } | if worst < 0.74 { 4 } else { 0 };
                }
                at.extend(award(&mut s).into_iter().map(|i| format!("{}@{}", ALL[i].name, n + 1)));
            }
            println!("{who}: {} earned\n  {}\n  {:?}", at.len(), at.join(", "), s.tally);
        }
    }
}
