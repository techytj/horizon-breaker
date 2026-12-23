//! The rules. No drawing and no sound in here: it runs at a fixed 100 steps a second and reports
//! what happened through `events`, so the same code is used for playing and for automatic tests.
use crate::levels::{Level, LevelId};
use crate::path::{Mount, Path, D, H, W};
use crate::rng::Rng;
use egui::{pos2, vec2, Pos2, Rect, Vec2};

pub const DT: f32 = 0.01;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power {
    Bomb,
    Slow,
    Reverse,
    Aim,
    Cannon,
    Laser,
    Lightning,
    Double,
    Rockets,
    Paint,
}

impl Power {
    pub const ALL: [Power; 10] =
        [Power::Bomb, Power::Slow, Power::Reverse, Power::Aim, Power::Cannon, Power::Laser, Power::Lightning, Power::Double, Power::Rockets, Power::Paint];
    pub fn name(self) -> &'static str {
        match self {
            Power::Bomb => "Burst",
            Power::Slow => "Slow",
            Power::Reverse => "Rewind",
            Power::Aim => "True Sight",
            Power::Cannon => "Nova Shot",
            Power::Laser => "Star Beam",
            Power::Lightning => "Ion Storm",
            Power::Double => "Double",
            Power::Rockets => "Rocket Volley",
            Power::Paint => "Paint Splash",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Power::Bomb => "Blows up every marble close by.",
            Power::Slow => "The chain slows to a crawl for a while.",
            Power::Reverse => "Rolls the whole chain backwards.",
            Power::Aim => "Faster shots and a guide line.",
            Power::Cannon => "Your next shot explodes on impact.",
            Power::Laser => "Four beams that each remove one marble.",
            Power::Lightning => "Clears every marble of the colour you hit.",
            Power::Double => "Doubles all points for a while.",
            Power::Rockets => "Three rockets: one ahead, two off to the sides.",
            Power::Paint => "Three on each side take the colour you hit.",
        }
    }
}

/// How far along the track a marble is fully clear of the gate it rolls out of.
const OUT: f32 = D * 1.5;

/// The stage (counted from 0) each special shot first turns up in, weakest first.
const ARRIVES: [(usize, Power); 5] =
    [(1, Power::Laser), (1, Power::Cannon), (2, Power::Paint), (3, Power::Rockets), (4, Power::Lightning)];

/// How far the two outer rockets of a volley turn away from the middle one.
pub const ROCKET_TURN: f32 = 22.0 * std::f32::consts::PI / 180.0;

/// A paint shot colours this many marbles on each side of the one it hits.
const PAINT_SIDE: usize = 3;

/// The most marbles of one colour that roll out in a row.
const RUN: u32 = 4;

#[derive(Clone)]
pub struct Ball {
    pub s: f32,
    pub c: u8,
    pub power: Option<(Power, f32)>,
    /// 0 to 1 while a fired marble squeezes into the chain.
    pub grow: f32,
    pub from: Pos2,
    /// How many chain reactions led to this marble being pulled back.
    pub combo: u32,
    pub pull: f32,
    /// Rolling offset so neighbours don't look identical.
    pub spin: f32,
    /// Gap bonus carried by the shot that became this marble.
    pub gap_bonus: u32,
    pub fired: bool,
    /// Finished squeezing in this step, so it is time to look for a match.
    settled: bool,
}

pub struct Track {
    pub path: Path,
    /// Rear first, front last.
    pub balls: Vec<Ball>,
    pub rushed: bool,
    pub knock: f32,
    last_c: u8,
    /// How many of that colour have come out in a row.
    run: u32,
}

impl Track {
    fn need(&self, i: usize) -> f32 {
        D * (self.balls[i - 1].grow + self.balls[i].grow) * 0.5
    }
    fn touching(&self, i: usize) -> bool {
        self.balls[i].s - self.balls[i - 1].s <= self.need(i) + 0.8
    }
    pub fn front(&self) -> f32 {
        self.balls.last().map_or(0.0, |b| b.s)
    }
    pub fn front_frac(&self) -> f32 {
        self.front() / self.path.len()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Load {
    Marble,
    Cannon,
    Laser(u8),
    Lightning,
    Rockets,
    Paint,
}

pub struct Shot {
    pub p: Pos2,
    pub v: Vec2,
    pub c: u8,
    pub kind: Load,
    gaps: Vec<(usize, usize, f32)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hex {
    Jam,
    Scramble,
    Drag,
}

pub struct BossShot {
    pub p: Pos2,
    pub v: Vec2,
    pub hex: Hex,
    pub homing: bool,
    pub wave: f32,
    pub t: f32,
}

pub struct Shutter {
    pub rect: Rect,
    pub hp: u8,
    pub regrow: f32,
}

pub struct Boss {
    pub kind: usize,
    pub hp: f32,
    pub p: Pos2,
    pub hurt: f32,
    pub shots: Vec<BossShot>,
    pub shutters: Vec<Shutter>,
    /// Angle of the shield's opening, if it has one.
    pub shield: Option<f32>,
    pub phase: usize,
    pub t: f32,
    goal: f32,
    hover: f32,
    fire: f32,
    /// Seconds since it last attacked.
    fired: f32,
}

impl Boss {
    /// For drawing: 0 to 1 as it winds up to attack, and 1 to 0 just after.
    pub fn mood(&self) -> (f32, f32) {
        ((1.0 - self.fire / 0.8).clamp(0.0, 1.0), (1.0 - self.fired / 0.35).clamp(0.0, 1.0))
    }
}

pub const SHIELD_R: f32 = 76.0;
pub const SHIELD_OPEN: f32 = 1.25;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Intro,
    Play,
    /// Level beaten; bonus lights run from the last marble cleared to the black hole.
    Sweep,
    Won,
    Losing,
    Lost,
}

#[derive(Clone, Copy, Debug)]
pub enum Ev {
    /// A gate or a black hole froze shut.
    Frozen(Pos2),
    Fire(Load),
    Swap,
    /// The cannon moved to the other pad.
    Hop,
    /// A special shot landed, and cleared this many marbles.
    Hit(Load, u32),
    Insert(Pos2),
    Pop(Pos2, u8),
    Match { p: Pos2, n: usize, combo: u32, pts: u32 },
    Gap(Pos2, u32, usize),
    Streak(u32),
    Got(Power, Pos2),
    Blast(Pos2, f32),
    /// A marble took on a new colour.
    Painted(Pos2, u8),
    /// The shot that did it landed.
    Splash(Pos2, u8),
    Beam(Pos2, Pos2),
    Bolt(Pos2, Pos2),
    Comet,
    CometHit(Pos2, u32),
    BarFull,
    LevelUp,
    ClearSky,
    Spark(Pos2),
    Won,
    Doom,
    Lost,
    BossHit(Pos2, u32),
    BossBlock(Pos2),
    BossFire,
    BossPhase,
    BossDown(Pos2),
    Hexed(Hex),
    Clack(Pos2),
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Perks {
    pub comets: u8,
    pub comet_pts: u8,
    pub powers: u8,
    pub strength: u8,
}

pub struct Game {
    pub level: Level,
    pub perks: Perks,
    pub endless: bool,
    pub tracks: Vec<Track>,
    pub phase: Phase,
    pub phase_t: f32,
    pub time: f32,
    pub pos: Pos2,
    pub dir: Vec2,
    pub twin: usize,
    pub cur: u8,
    pub next: u8,
    pub load: Load,
    /// The colour of the power marble a special shot came from.
    pub load_c: u8,
    /// A special shot kept for later, in place of the waiting marble.
    pub spare: Load,
    pub spare_c: u8,
    pub reload: f32,
    pub recoil: f32,
    pub shots: Vec<Shot>,
    pub score: u32,
    pub bar: u32,
    pub target: u32,
    pub spawning: bool,
    /// For each track, the seconds since its gate froze shut (no more marbles to come)
    /// and since its black hole did (track cleared); 0 while they're open.
    pub gate_ice: Vec<f32>,
    pub hole_ice: Vec<f32>,
    /// The adventure's last boss: its black hole stays open, and the ending grows out of it.
    pub last: bool,
    /// A shot has been fired: from here on, quitting an Adventure track costs a life.
    pub begun: bool,
    pub stage: u32,
    pub colors: usize,
    pub speed: f32,
    pub slow: f32,
    pub reverse: f32,
    pub aim: f32,
    pub double: f32,
    pub comet: Option<(Pos2, f32)>,
    pub streak: u32,
    pub best_combo: u32,
    pub cleared: u32,
    pub boss: Option<Boss>,
    pub jam: f32,
    pub drag: f32,
    pub scramble: f32,
    pub events: Vec<Ev>,
    /// How far the bonus lights have run along each track.
    sweep: Vec<f32>,
    /// Where each track's front marble last was, so the lights start where it was cleared.
    last_front: Vec<f32>,
    comet_t: f32,
    power_t: f32,
    last_power: Option<Power>,
    rng: Rng,
}

impl Load {
    /// The power marble that loads this.
    pub fn power(self) -> Option<Power> {
        match self {
            Load::Marble => None,
            Load::Cannon => Some(Power::Cannon),
            Load::Laser(_) => Some(Power::Laser),
            Load::Lightning => Some(Power::Lightning),
            Load::Rockets => Some(Power::Rockets),
            Load::Paint => Some(Power::Paint),
        }
    }
}

impl Game {
    pub fn new(level: Level, perks: Perks, endless: bool, seed: u64) -> Game {
        let mut rng = Rng::new(seed);
        let tracks: Vec<Track> = level
            .paths
            .iter()
            .map(|p| Track { path: p.clone(), balls: vec![], rushed: false, knock: 0.0, last_c: 0 , run: 0})
            .collect();
        let boss = match level.id {
            LevelId::Boss(k) => Some(Boss {
                kind: k,
                hp: 100.0,
                p: pos2(400.0, 96.0),
                hurt: 0.0,
                shots: vec![],
                shutters: if k == 1 { shutters() } else { vec![] },
                shield: (k == 3).then_some(1.5),
                phase: 0,
                t: 0.0,
                goal: 400.0,
                hover: 1.0,
                fire: 3.0,
                fired: 9.0,
            }),
            _ => None,
        };
        let colors = if endless { 4 } else { level.colors };
        let many = level.paths.len() > 1;
        let speed = if endless { if many { 26.0 } else { 42.0 } } else { level.speed };
        Game {
            pos: level.mount.start(),
            dir: level.mount.facing(),
            cur: rng.int(0, colors as i32 - 1) as u8,
            next: rng.int(0, colors as i32 - 1) as u8,
            target: if endless { 600 } else { level.target },
            colors,
            speed,
            tracks,
            boss,
            level,
            perks,
            endless,
            phase: Phase::Intro,
            phase_t: 0.0,
            time: 0.0,
            twin: 0,
            load: Load::Marble,
            load_c: 0,
            spare: Load::Marble,
            spare_c: 0,
            reload: 0.0,
            recoil: 0.0,
            shots: vec![],
            score: 0,
            bar: 0,
            spawning: true,
            gate_ice: vec![],
            hole_ice: vec![],
            last: false,
            begun: false,
            stage: 1,
            slow: 0.0,
            reverse: 0.0,
            aim: 0.0,
            double: 0.0,
            comet: None,
            streak: 0,
            best_combo: 0,
            cleared: 0,
            jam: 0.0,
            drag: 0.0,
            scramble: 0.0,
            events: vec![],
            sweep: vec![],
            last_front: vec![],
            comet_t: 12.0,
            power_t: 9.0,
            last_power: None,
            rng,
        }
    }

    pub fn danger(&self) -> f32 {
        let f = self.tracks.iter().map(|t| t.front_frac()).fold(0.0, f32::max);
        ((f - 0.74) / 0.22).clamp(0.0, 1.0)
    }

    pub fn shot_speed(&self) -> f32 {
        let v = if self.aim > 0.0 { 1500.0 } else { 950.0 };
        if self.drag > 0.0 { v * 0.42 } else { v }
    }

    // ----- what the player can do -----

    pub fn aim_at(&mut self, to: Pos2, dt: f32) {
        match self.level.mount {
            Mount::Fixed(_) | Mount::Twin(..) => {
                let d = to - self.pos;
                if d.length() > 6.0 {
                    self.dir = d.normalized();
                }
            }
            Mount::Rail { x0, x1, .. } => {
                let go = to.x.clamp(x0, x1) - self.pos.x;
                let m = 2600.0 * dt;
                self.pos.x += go.clamp(-m, m);
                self.dir = vec2(0.0, -1.0);
            }
            Mount::Column { x, y0, y1 } => {
                let go = to.y.clamp(y0, y1) - self.pos.y;
                let m = 2600.0 * dt;
                self.pos.y += go.clamp(-m, m);
                if (to.x - x).abs() > 12.0 {
                    self.face(to.x - x);
                }
            }
        }
    }

    /// Turn a cannon on a middle column left (below 0) or right. One at the edge of the
    /// field always faces the track.
    pub fn face(&mut self, side: f32) {
        if self.level.mount.two_sided() {
            self.dir = vec2(side.signum(), 0.0);
        }
    }

    /// The unused stand on two-stand levels.
    pub fn other_stand(&self) -> Option<Pos2> {
        match self.level.mount {
            Mount::Twin(a, b) => Some(if self.twin == 0 { b } else { a }),
            _ => None,
        }
    }

    pub fn hop(&mut self) {
        if let Some(p) = self.other_stand() {
            self.pos = p;
            self.twin ^= 1;
            self.events.push(Ev::Hop);
        } else if self.level.mount.two_sided() {
            self.face(-self.dir.x);
            self.events.push(Ev::Hop);
        }
    }

    /// What's in the muzzle trades places with what's waiting behind it: two marbles, or a
    /// special shot to keep for later, which stays put until it's swapped back.
    pub fn swap(&mut self) {
        let same = self.load == Load::Marble && self.spare == Load::Marble && self.cur == self.next;
        if self.phase == Phase::Play && !same {
            std::mem::swap(&mut self.cur, &mut self.next);
            std::mem::swap(&mut self.load, &mut self.spare);
            std::mem::swap(&mut self.load_c, &mut self.spare_c);
            self.events.push(Ev::Swap);
        }
    }

    pub fn can_fire(&self) -> bool {
        self.phase == Phase::Play && self.reload <= 0.0 && self.jam <= 0.0
    }

    pub fn fire(&mut self) -> bool {
        if !self.can_fire() {
            return false;
        }
        let kind = self.load;
        self.begun = true;
        self.events.push(Ev::Fire(kind));
        self.recoil = 1.0;
        if let Load::Laser(n) = kind {
            self.reload = 0.16;
            self.load = if n > 1 { Load::Laser(n - 1) } else { Load::Marble };
            self.beam();
            return true;
        }
        self.reload = 0.19;
        let turns: &[f32] = if kind == Load::Rockets { &[0.0, -ROCKET_TURN, ROCKET_TURN] } else { &[0.0] };
        for a in turns {
            let d = Vec2::angled(self.dir.angle() + a);
            self.shots.push(Shot { p: self.pos + d * 30.0, v: d * self.shot_speed(), c: self.cur, kind, gaps: vec![] });
        }
        if kind == Load::Marble {
            self.cur = self.next;
            self.next = self.draw_color();
        } else {
            self.load = Load::Marble;
        }
        true
    }

    /// First visible marble along a ray, as (distance, track, index).
    pub fn ray(&self, from: Pos2, dir: Vec2) -> Option<(f32, usize, usize)> {
        let mut best: Option<(f32, usize, usize)> = None;
        for (ti, t) in self.tracks.iter().enumerate() {
            for (i, b) in t.balls.iter().enumerate() {
                if t.path.hidden(b.s) {
                    continue;
                }
                let d = t.path.at(b.s) - from;
                let along = d.dot(dir);
                let off = (d - dir * along).length();
                if along > 0.0 && off < D * 0.94 {
                    let hit = along - (D * D * 0.8836 - off * off).max(0.0).sqrt();
                    if best.map_or(true, |x| hit < x.0) {
                        best = Some((hit, ti, i));
                    }
                }
            }
        }
        best
    }

    fn beam(&mut self) {
        let (from, dir) = (self.pos, self.dir);
        let mut end = from + dir * 1100.0;
        // A thin ray: only a marble squarely in the way counts.
        let mut best: Option<(f32, usize, usize)> = None;
        for (ti, t) in self.tracks.iter().enumerate() {
            for (i, b) in t.balls.iter().enumerate() {
                let d = t.path.at(b.s) - from;
                let along = d.dot(dir);
                if !t.path.hidden(b.s) && along > 0.0 && (d - dir * along).length() < D * 0.5 && best.map_or(true, |x| along < x.0) {
                    best = Some((along, ti, i));
                }
            }
        }
        let reach = best.map_or(1100.0, |b| b.0);
        if let Some((p, _)) = self.comet {
            let d = p - from;
            let along = d.dot(dir);
            if along > 0.0 && along < reach && (d - dir * along).length() < 24.0 {
                self.hit_comet();
                self.events.push(Ev::Beam(from, p));
                return;
            }
        }
        if let Some((along, ti, i)) = best {
            end = from + dir * along;
            let b = self.tracks[ti].balls.remove(i);
            self.mark_gap(ti, i, 0);
            self.events.push(Ev::Pop(end, b.c));
            self.add(10);
            self.cleared += 1;
            if let Some((p, _)) = b.power {
                self.activate(p, end, b.c);
            }
        } else if let Some(b) = &self.boss {
            let d = b.p - from;
            let along = d.dot(dir);
            if along > 0.0 && (d - dir * along).length() < 44.0 {
                end = from + dir * (along - 30.0);
                self.hurt_boss(end, 0.5);
            }
        }
        self.events.push(Ev::Beam(from, end));
    }

    // ----- helpers -----

    /// Both marbles in the cannon match something on the track (or a shot about to land).
    pub fn ammo_ok(&self) -> bool {
        let out = |c: u8| self.tracks.iter().any(|t| t.balls.iter().any(|b| b.s > OUT && b.c == c));
        !(0..8).any(out) || [self.cur, self.next].iter().all(|&c| out(c) || self.shots.iter().any(|s| s.c == c))
    }

    /// The colours on the track, not counting marbles still inside the gate.
    fn present(&self) -> Vec<u8> {
        let mut seen = [false; 8];
        for t in &self.tracks {
            for b in &t.balls {
                if b.s > OUT {
                    seen[b.c as usize] = true;
                }
            }
        }
        (0..8u8).filter(|c| seen[*c as usize]).collect()
    }

    fn draw_color(&mut self) -> u8 {
        let v = self.present();
        if v.is_empty() {
            // nothing is out yet: the colour that will be first
            let first = self.tracks.iter().filter_map(|t| t.balls.last()).max_by(|a, b| a.s.total_cmp(&b.s)).map(|b| b.c);
            return first.unwrap_or_else(|| self.rng.int(0, self.colors as i32 - 1) as u8);
        }
        // Lean towards colours near the front, where help is needed most.
        if self.rng.chance(0.3) {
            let ti = self.rng.int(0, self.tracks.len() as i32 - 1) as usize;
            let n = self.tracks[ti].balls.len();
            if n > 0 {
                let k = self.rng.int(0, (n as i32 - 1).min(11)) as usize;
                let b = &self.tracks[ti].balls[n - 1 - k];
                if b.s > OUT {
                    return b.c;
                }
            }
        }
        self.rng.pick(&v)
    }

    fn add(&mut self, pts: u32) -> u32 {
        self.add2(pts, pts)
    }

    /// Score and light for the Zenith bar; a long chain reaction earns more score than light.
    fn add2(&mut self, pts: u32, light: u32) -> u32 {
        let p = if self.double > 0.0 { pts * 2 } else { pts };
        self.score += p;
        self.bar += light;
        if self.boss.is_none() && self.bar >= self.target && self.spawning {
            if self.endless {
                self.stage += 1;
                self.bar = 0;
                self.target = 600 + self.stage * 80;
                self.colors = (4 + (self.stage as usize) / 4).min(6);
                self.speed *= 1.055;
                self.reverse = self.reverse.max(1.2);
                self.events.push(Ev::LevelUp);
            } else {
                self.spawning = false;
                self.bar = self.target;
                self.reverse = self.reverse.max(0.9);
                self.events.push(Ev::BarFull);
            }
        }
        p
    }

    fn mark_gap(&mut self, ti: usize, at: usize, combo: u32) {
        if let Some(b) = self.tracks[ti].balls.get_mut(at) {
            b.combo = combo;
            b.pull = 0.0;
        }
    }

    fn hit_comet(&mut self) {
        if let Some((p, _)) = self.comet.take() {
            let pts = 300 + 150 * self.perks.comet_pts as u32 + 50 * self.level.id.world() as u32;
            let pts = self.add2(pts, 120);
            self.events.push(Ev::CometHit(p, pts));
        }
    }

    fn check_match(&mut self, ti: usize, i: usize, combo: u32) -> bool {
        let t = &self.tracks[ti];
        if i >= t.balls.len() {
            return false;
        }
        let c = t.balls[i].c;
        let (mut lo, mut hi) = (i, i);
        while lo > 0 && t.balls[lo - 1].c == c && t.touching(lo) {
            lo -= 1;
        }
        while hi + 1 < t.balls.len() && t.balls[hi + 1].c == c && t.touching(hi + 1) {
            hi += 1;
        }
        let n = hi - lo + 1;
        if n < 3 {
            return false;
        }
        let t = &mut self.tracks[ti];
        let gone: Vec<Ball> = t.balls.drain(lo..=hi).collect();
        let spots: Vec<Pos2> = gone.iter().map(|b| t.path.at(b.s)).collect();
        let mid = spots[n / 2];
        let gap: u32 = gone.iter().map(|b| b.gap_bonus).sum();
        let fired = gone.iter().any(|b| b.fired);
        self.mark_gap(ti, lo, combo + 1);
        for (b, p) in gone.iter().zip(&spots) {
            self.events.push(Ev::Pop(*p, b.c));
        }
        if fired {
            self.streak += 1;
        }
        self.cleared += n as u32;
        self.best_combo = self.best_combo.max(combo + 1);
        let streak = if fired && self.streak >= 4 { 50 + 10 * (self.streak - 4).min(20) } else { 0 };
        let pts = self.add2((n as u32 * 10 + combo * 30) * (combo + 1) + gap + streak, n as u32 * 10 + combo * 15 + gap / 4);
        self.events.push(Ev::Match { p: mid, n, combo, pts });
        if streak > 0 {
            self.events.push(Ev::Streak(self.streak));
        }
        for (b, p) in gone.iter().zip(&spots) {
            if let Some((pw, _)) = b.power {
                self.activate(pw, *p, b.c);
            }
        }
        true
    }

    fn activate(&mut self, p: Power, at: Pos2, c: u8) {
        if matches!(p, Power::Cannon | Power::Laser | Power::Lightning | Power::Rockets | Power::Paint) {
            // (one that's still loaded moves back to make room, if there is any)
            if self.load != Load::Marble && self.spare == Load::Marble {
                (self.spare, self.spare_c) = (self.load, self.load_c);
            }
            self.load_c = c;
        }
        self.events.push(Ev::Got(p, at));
        let k = 1.0 + 0.2 * self.perks.strength as f32;
        match p {
            Power::Bomb => {
                self.blast(at, 88.0 * (1.0 + 0.1 * self.perks.strength as f32));
            }
            Power::Slow => self.slow = 8.0 * k,
            Power::Reverse => self.reverse = 2.6 * k,
            Power::Aim => self.aim = 12.0 * k,
            Power::Cannon => self.load = Load::Cannon,
            Power::Laser => self.load = Load::Laser(4 + self.perks.strength / 2),
            Power::Lightning => self.load = Load::Lightning,
            Power::Rockets => self.load = Load::Rockets,
            Power::Paint => self.load = Load::Paint,
            Power::Double => self.double = 14.0 * k,
        }
    }

    /// Remove every marble for which `f` is true.
    fn clear_where(&mut self, f: impl Fn(&Ball, Pos2) -> bool) -> u32 {
        let mut n = 0;
        let mut powers = vec![];
        for ti in 0..self.tracks.len() {
            let t = &mut self.tracks[ti];
            let mut i = 0;
            let mut gap = false;
            while i < t.balls.len() {
                let p = t.path.at(t.balls[i].s);
                if !t.path.hidden(t.balls[i].s) && f(&t.balls[i], p) {
                    let b = t.balls.remove(i);
                    self.events.push(Ev::Pop(p, b.c));
                    if let Some((pw, _)) = b.power {
                        powers.push((pw, p, b.c));
                    }
                    n += 1;
                    gap = true;
                } else {
                    if gap {
                        t.balls[i].combo = 1;
                        t.balls[i].pull = 0.0;
                        gap = false;
                    }
                    i += 1;
                }
            }
        }
        self.cleared += n;
        for (pw, p, c) in powers {
            self.activate(pw, p, c);
        }
        n
    }

    /// Spread the colour of the marble that was hit to its neighbours.
    fn paint(&mut self, at: Pos2, ti: usize, i: usize) {
        let c = self.tracks[ti].balls[i].c;
        self.events.push(Ev::Splash(at, c));
        let t = &mut self.tracks[ti];
        let hi = (i + PAINT_SIDE).min(t.balls.len() - 1);
        for b in &mut t.balls[i.saturating_sub(PAINT_SIDE)..=hi] {
            b.c = c;
            if !t.path.hidden(b.s) {
                self.events.push(Ev::Painted(t.path.at(b.s), c));
            }
        }
    }

    fn blast(&mut self, at: Pos2, r: f32) -> u32 {
        self.events.push(Ev::Blast(at, r));
        let n = self.clear_where(|_, p| p.distance(at) < r);
        self.add(n * 10);
        n
    }

    /// One blow that ends it, for pictures and tests.
    pub fn beat_boss(&mut self) {
        if let Some(p) = self.boss.as_ref().map(|b| b.p) {
            self.hurt_boss(p, 1000.0);
        }
    }

    fn hurt_boss(&mut self, at: Pos2, k: f32) {
        const HIT: [f32; 6] = [17.0, 16.0, 13.0, 17.0, 13.0, 11.5];
        let Some(b) = &mut self.boss else { return };
        if b.hp <= 0.0 {
            return;
        }
        b.hp = (b.hp - HIT[b.kind] * k).max(0.0);
        b.hurt = 1.0;
        b.hover = 0.0;
        let (hp, kind, p) = (b.hp, b.kind, b.p);
        let pts = self.add(150);
        self.events.push(Ev::BossHit(at, pts));
        if hp <= 0.0 {
            self.events.push(Ev::BossDown(p));
            self.spawning = false;
            let bonus = 2000 + 1000 * kind as u32;
            self.score += bonus;
            for t in &mut self.tracks {
                for b in &t.balls {
                    if !t.path.hidden(b.s) {
                        self.events.push(Ev::Pop(t.path.at(b.s), b.c));
                    }
                }
                t.balls.clear();
            }
            self.set(Phase::Sweep);
            return;
        }
        let Some(b) = &mut self.boss else { return };
        if kind == 5 {
            let ph = if hp > 66.0 { 0 } else if hp > 33.0 { 1 } else { 2 };
            if ph != b.phase {
                b.phase = ph;
                b.shield = (ph == 1).then_some(1.5);
                b.shutters = if ph == 2 { shutters() } else { vec![] };
                b.fire = 2.2;
                self.events.push(Ev::BossPhase);
            }
        }
    }

    fn set(&mut self, p: Phase) {
        self.phase = p;
        self.phase_t = 0.0;
    }

    // ----- one step of time -----

    pub fn step(&mut self) {
        self.phase_t += DT;
        for t in [&mut self.reload, &mut self.slow, &mut self.aim, &mut self.double, &mut self.jam, &mut self.drag, &mut self.scramble] {
            *t = (*t - DT).max(0.0);
        }
        self.recoil = (self.recoil - DT * 6.0).max(0.0);
        match self.phase {
            Phase::Intro => {
                self.step_chains();
                if self.phase_t > 1.7 {
                    self.set(Phase::Play);
                }
                // (with only one colour out so far, wait a moment for a choice)
                if self.phase == Phase::Play || self.present().len() > 1 {
                    self.refresh_colors();
                }
            }
            Phase::Play => {
                self.time += DT;
                if self.scramble > 0.0 && (self.time / 0.45).fract() < DT / 0.45 {
                    let v = self.present();
                    if let Some(&c) = v.iter().find(|&&c| c > self.cur).or(v.first()) {
                        self.cur = c;
                    }
                }
                self.step_chains();
                self.step_shots();
                self.step_extras();
                self.step_boss();
                self.refresh_colors();
                self.last_front.resize(self.tracks.len(), 0.0);
                for (at, t) in self.last_front.iter_mut().zip(&self.tracks) {
                    // (marbles still inside the gate freeze with it, so they don't count)
                    if t.front() >= D {
                        *at = t.front();
                    }
                }
                if self.phase == Phase::Play && self.boss.is_none() && !self.spawning && self.tracks.iter().all(|t| t.balls.is_empty()) {
                    self.set(Phase::Sweep);
                    self.sweep = self.last_front.clone();
                    self.shots.clear();
                    self.comet = None;
                }
            }
            Phase::Sweep => self.step_sweep(),
            Phase::Losing => self.step_losing(),
            Phase::Won | Phase::Lost => {}
        }
        self.step_ice();
    }

    /// Never leave the player holding a colour with nothing to match: swap it for one
    /// that's on the track. (A shot in the air counts: it's about to land.)
    fn refresh_colors(&mut self) {
        let v = self.present();
        if v.is_empty() {
            return;
        }
        let useful = |g: &Game, c: u8| v.contains(&c) || g.shots.iter().any(|s| s.c == c);
        if !useful(self, self.cur) {
            self.cur = self.draw_color();
        }
        if !useful(self, self.next) {
            self.next = self.draw_color();
        }
    }

    fn step_chains(&mut self) {
        self.reverse = (self.reverse - DT).max(0.0);
        for ti in 0..self.tracks.len() {
            self.spawn(ti);
            let slow = if self.slow > 0.0 { 0.36 } else { 1.0 };
            let (speed, reverse, frozen) = (self.speed, self.reverse > 0.0, !self.spawning);
            let t = &mut self.tracks[ti];
            if t.balls.is_empty() {
                t.rushed = false;
                continue;
            }
            let f = t.front_frac();
            if f > 0.27 {
                t.rushed = true;
            }
            let rear = t.balls[0].s;
            let mut v = speed * slow;
            if !t.rushed {
                v = speed.max(45.0) * (2.0 + 9.0 * (1.0 - f / 0.27).max(0.0));
            } else if f < 0.4 {
                v *= 1.25;
            } else if f > 0.75 {
                // The last stretch is slower: tense, but fair.
                v *= 1.0 - 0.45 * ((f - 0.75) / 0.15).min(1.0);
            }
            if reverse {
                for b in &mut t.balls {
                    b.s -= 105.0 * DT;
                }
            } else {
                t.balls[0].s += v * DT;
            }
            // Momentum from a pulled-back section slamming into the rest.
            if t.knock > 0.0 {
                let mut i = 0;
                while i < t.balls.len() && (i == 0 || t.touching(i)) {
                    i += 1;
                }
                let d = t.knock * DT;
                t.balls[..i].iter_mut().for_each(|b| b.s -= d);
                t.knock = (t.knock - 420.0 * DT).max(0.0);
            }
            // Nothing is pushed back into a frozen gate: the chain bunches up in front of it.
            if frozen {
                let b = &mut t.balls[0];
                b.s = b.s.max(OUT.min(rear + 160.0 * DT));
            }
            // Sections whose ends share a colour are drawn back together.
            let n = t.balls.len();
            let mut i = 1;
            while i < n {
                if !t.touching(i) && t.balls[i].c == t.balls[i - 1].c {
                    let mut j = i + 1;
                    while j < n && t.touching(j) {
                        j += 1;
                    }
                    let room = t.balls[i].s - t.balls[i - 1].s - t.need(i);
                    t.balls[i].pull = (t.balls[i].pull + 900.0 * DT).clamp(90.0, 620.0);
                    let d = (t.balls[i].pull * DT).min(room);
                    t.balls[i..j].iter_mut().for_each(|b| b.s -= d);
                    i = j;
                } else {
                    i += 1;
                }
            }
            for b in &mut t.balls {
                if b.grow < 1.0 {
                    b.grow = (b.grow + DT / 0.11).min(1.0);
                    b.settled = b.grow >= 1.0;
                }
            }
            // Rear pushes front.
            for i in 1..n {
                let min = t.balls[i - 1].s + t.need(i);
                if t.balls[i].s < min {
                    t.balls[i].s = min;
                }
            }
            // Pulled sections that have arrived.
            let mut i = 1;
            while i < self.tracks[ti].balls.len() {
                let t = &mut self.tracks[ti];
                if t.balls[i].pull > 0.0 && t.touching(i) {
                    let (combo, pull) = (t.balls[i].combo, t.balls[i].pull);
                    t.balls[i].pull = 0.0;
                    let p = t.path.at(t.balls[i].s);
                    let same = t.balls[i].c == t.balls[i - 1].c;
                    if !(same && self.check_match(ti, i, combo)) {
                        self.events.push(Ev::Clack(p));
                        self.tracks[ti].knock = (pull * 0.28).min(150.0);
                    }
                } else {
                    i += 1;
                }
            }
            // Fired marbles that have just settled in.
            while let Some(i) = self.tracks[ti].balls.iter().position(|b| b.settled) {
                self.tracks[ti].balls[i].settled = false;
                if !self.check_match(ti, i, 0) {
                    self.streak = 0;
                    let b = &mut self.tracks[ti].balls[i];
                    b.fired = false;
                    b.gap_bonus = 0;
                }
            }
            let t = &self.tracks[ti];
            if t.front() >= t.path.len() - 4.0 && matches!(self.phase, Phase::Play) {
                self.set(Phase::Losing);
                self.events.push(Ev::Doom);
                self.shots.clear();
                self.comet = None;
                return;
            }
        }
    }

    fn spawn(&mut self, ti: usize) {
        if !self.spawning {
            return;
        }
        if self.tracks[ti].balls.is_empty() && self.phase == Phase::Play && self.time > 3.0 && self.boss.is_none() && self.tracks.len() == 1 {
            self.events.push(Ev::ClearSky);
            self.score += 250;
        }
        while self.tracks[ti].balls.first().map_or(true, |b| b.s >= 0.0) {
            let t = &self.tracks[ti];
            let s = t.balls.first().map_or(-1.0, |b| b.s - D);
            let (last, run, n) = (t.last_c.min(self.colors as u8 - 1), t.run, self.colors as i32);
            // the same colour again, or any of the others; never more than RUN in a row
            let again = self.level.repeat;
            let c = if run == 0 {
                self.rng.int(0, n - 1) as u8
            } else if run < RUN && self.rng.chance(again) {
                last
            } else {
                (last + self.rng.int(1, n - 1) as u8) % n as u8
            };
            let spin = self.rng.range(0.0, 100.0);
            let t = &mut self.tracks[ti];
            t.run = if c == last { run + 1 } else { 1 };
            t.last_c = c;
            t.balls.insert(0, Ball { s, c, power: None, grow: 1.0, from: Pos2::ZERO, combo: 0, pull: 0.0, spin, gap_bonus: 0, fired: false, settled: false });
        }
    }

    fn step_shots(&mut self) {
        let mut k = 0;
        while k < self.shots.len() {
            let s = &mut self.shots[k];
            s.p += s.v * DT;
            let (p, v, kind) = (s.p, s.v, s.kind);
            if p.x < -60.0 || p.x > W + 60.0 || p.y < -60.0 || p.y > H + 60.0 {
                if kind != Load::Rockets {
                    self.streak = 0;
                }
                self.shots.remove(k);
                continue;
            }
            if self.comet.is_some_and(|(c, _)| c.distance(p) < 36.0) {
                self.hit_comet();
                self.shots.remove(k);
                continue;
            }
            if self.shot_meets_boss(p, v, kind) {
                self.shots.remove(k);
                continue;
            }
            // Nearest visible marble in reach.
            let mut best: Option<(f32, usize, usize)> = None;
            for (ti, t) in self.tracks.iter().enumerate() {
                for (i, b) in t.balls.iter().enumerate() {
                    if t.path.hidden(b.s) {
                        continue;
                    }
                    let d = t.path.at(b.s).distance(p);
                    if d < D * 0.94 && best.map_or(true, |x| d < x.0) {
                        best = Some((d, ti, i));
                    }
                }
            }
            if let Some((_, ti, i)) = best {
                let s = self.shots.remove(k);
                match s.kind {
                    Load::Cannon => {
                        self.blast(p, 78.0 * (1.0 + 0.1 * self.perks.strength as f32));
                    }
                    Load::Rockets => {
                        let n = self.blast(p, 56.0 * (1.0 + 0.1 * self.perks.strength as f32));
                        self.events.push(Ev::Hit(s.kind, n));
                    }
                    Load::Paint => self.paint(p, ti, i),
                    Load::Lightning => {
                        let c = self.tracks[ti].balls[i].c;
                        let from = self.pos;
                        for t in &self.tracks {
                            for b in t.balls.iter().filter(|b| b.c == c && !t.path.hidden(b.s)) {
                                self.events.push(Ev::Bolt(from, t.path.at(b.s)));
                            }
                        }
                        let n = self.clear_where(|b, _| b.c == c);
                        self.add(n * 10);
                        self.events.push(Ev::Hit(s.kind, n));
                    }
                    _ => self.insert(s, ti, i),
                }
                continue;
            }
            self.note_gaps(k);
            k += 1;
        }
    }

    fn insert(&mut self, s: Shot, ti: usize, i: usize) {
        let mut gap = 0;
        if !s.gaps.is_empty() {
            let width = s.gaps.iter().map(|g| g.2).fold(f32::MAX, f32::min);
            let base = (200.0 - width * 0.4).clamp(50.0, 200.0) as u32 / 10 * 10;
            gap = base * s.gaps.len() as u32;
            self.events.push(Ev::Gap(s.p, gap, s.gaps.len()));
        }
        let spin = self.rng.range(0.0, 100.0);
        let t = &mut self.tracks[ti];
        let b = &t.balls[i];
        let ahead = (s.p - t.path.at(b.s)).dot(t.path.dir(b.s)) > 0.0;
        let (at, pos) = if ahead { (i + 1, b.s + D * 0.5) } else { (i, b.s - D * 0.5) };
        // A new marble never takes part in an old pull.
        if let Some(b) = t.balls.get_mut(at) {
            if b.pull > 0.0 && !ahead {
                b.pull = 0.0;
            }
        }
        t.balls.insert(at, Ball { s: pos, c: s.c, power: None, grow: 0.02, from: s.p, combo: 0, pull: 0.0, spin, gap_bonus: gap, fired: true, settled: false });
        self.events.push(Ev::Insert(s.p));
    }

    /// Remember every opening in the chain this shot flies through.
    fn note_gaps(&mut self, k: usize) {
        let p = self.shots[k].p;
        for (ti, t) in self.tracks.iter().enumerate() {
            let mut best = (f32::MAX, 0usize);
            for j in (0..t.path.pts.len()).step_by(4) {
                let d = t.path.pts[j].distance_sq(p);
                if d < best.0 {
                    best = (d, j);
                }
            }
            if best.0 > 64.0 {
                continue;
            }
            let s = best.1 as f32;
            let i = t.balls.partition_point(|b| b.s < s);
            if i == 0 || i >= t.balls.len() || t.path.hidden(s) {
                continue;
            }
            let width = t.balls[i].s - t.balls[i - 1].s - D;
            let left = t.balls.len() - i;
            let g = &mut self.shots[k].gaps;
            if width < 420.0 && !g.iter().any(|x| x.0 == ti && x.1 == left) {
                g.push((ti, left, width));
            }
        }
    }

    fn step_extras(&mut self) {
        // Comets.
        match &mut self.comet {
            Some((_, t)) => {
                *t -= DT;
                if *t <= 0.0 {
                    self.comet = None;
                }
            }
            None if self.boss.is_none() && !self.level.comets.is_empty() && self.spawning => {
                self.comet_t -= DT;
                if self.comet_t <= 0.0 {
                    let p = self.rng.pick(&self.level.comets);
                    self.comet = Some((p, 9.0 + self.perks.comets as f32));
                    self.comet_t = self.rng.range(17.0, 27.0) * (1.0 - 0.13 * self.perks.comets as f32);
                    self.events.push(Ev::Comet);
                }
            }
            _ => {}
        }
        // Power marbles.
        for t in &mut self.tracks {
            for b in &mut t.balls {
                if let Some((_, left)) = &mut b.power {
                    *left -= DT;
                    if *left <= 0.0 {
                        b.power = None;
                    }
                }
            }
        }
        self.power_t -= DT;
        if self.power_t > 0.0 {
            return;
        }
        let pace = 1.0 - 0.12 * self.perks.powers as f32;
        self.power_t = if self.boss.is_some() { self.rng.range(5.0, 8.0) } else { self.rng.range(6.5, 11.0) } * pace;
        let world = if self.endless { 5 } else { self.level.id.world() };
        let mut pool = vec![Power::Bomb, Power::Bomb, Power::Slow, Power::Reverse, Power::Aim];
        // (the more marbles one can clear, the later it turns up)
        for (from, p) in ARRIVES {
            if world >= from {
                pool.push(p);
            }
        }
        if self.endless {
            pool.push(Power::Double);
        }
        pool.retain(|p| Some(*p) != self.last_power);
        let p = self.rng.pick(&pool);
        self.last_power = Some(p);
        let ti = self.rng.int(0, self.tracks.len() as i32 - 1) as usize;
        let t = &mut self.tracks[ti];
        let limit = t.path.len() * 0.92;
        let ok: Vec<usize> = (0..t.balls.len())
            .filter(|i| {
                let b = &t.balls[*i];
                b.s > 120.0 && b.s < limit && b.power.is_none() && b.grow >= 1.0 && !t.path.hidden(b.s)
            })
            .collect();
        if !ok.is_empty() {
            let i = self.rng.pick(&ok);
            t.balls[i].power = Some((p, 14.0));
        }
    }

    /// The gate freezes over the moment the bar is full, with any marbles still inside it;
    /// the black hole once the track is clear.
    fn step_ice(&mut self) {
        self.gate_ice.resize(self.tracks.len(), 0.0);
        self.hole_ice.resize(self.tracks.len(), 0.0);
        for ti in 0..self.tracks.len() {
            let clear = matches!(self.phase, Phase::Sweep | Phase::Won);
            let shut = !self.spawning && self.phase != Phase::Losing;
            if shut && self.gate_ice[ti] == 0.0 {
                self.tracks[ti].balls.retain(|b| b.s >= D);
            }
            let t = &self.tracks[ti];
            let swept = clear && !self.last && if self.boss.is_some() { self.phase_t > 0.5 } else { self.sweep.get(ti).is_some_and(|s| *s >= t.path.len()) };
            let ends = [t.path.at(0.0), t.path.at(t.path.len())];
            for (ice, now, p) in [(&mut self.gate_ice[ti], shut, ends[0]), (&mut self.hole_ice[ti], swept, ends[1])] {
                if *ice > 0.0 {
                    *ice += DT;
                } else if now {
                    *ice = DT;
                    self.events.push(Ev::Frozen(p));
                }
            }
        }
    }

    fn step_sweep(&mut self) {
        if self.boss.is_some() {
            if self.phase_t > 2.2 {
                self.set(Phase::Won);
                self.events.push(Ev::Won);
            }
            return;
        }
        // Only the stretch from the last marble cleared to the black hole pays out.
        let mut busy = false;
        for ti in 0..self.tracks.len() {
            let path = &self.tracks[ti].path;
            let before = (self.sweep[ti] / 90.0) as i32;
            self.sweep[ti] += 1500.0 * DT;
            if self.sweep[ti] < path.len() {
                busy = true;
                if (self.sweep[ti] / 90.0) as i32 != before {
                    let p = path.at(self.sweep[ti]);
                    self.score += 10;
                    self.events.push(Ev::Spark(p));
                }
            }
        }
        // (a moment to see the black hole freeze over)
        if !busy && self.phase_t > 1.6 && self.hole_ice.iter().all(|t| *t > 1.1) {
            self.set(Phase::Won);
            self.events.push(Ev::Won);
        }
    }

    fn step_losing(&mut self) {
        let v = 350.0 + 900.0 * self.phase_t;
        let mut left = false;
        for t in &mut self.tracks {
            let len = t.path.len();
            for b in &mut t.balls {
                b.s += v * DT;
            }
            t.balls.retain(|b| b.s < len);
            left |= !t.balls.is_empty();
        }
        if !left && self.phase_t > 1.0 {
            self.set(Phase::Lost);
            self.events.push(Ev::Lost);
        }
    }

    // ----- bosses -----

    fn shot_meets_boss(&mut self, p: Pos2, v: Vec2, kind: Load) -> bool {
        // (the boss's own shots can't be shot down: marbles pass straight through them)
        let Some(b) = &mut self.boss else { return false };
        let k = if kind == Load::Cannon { 2 } else { 1 };
        if let Some(w) = b.shutters.iter_mut().find(|w| w.hp > 0 && w.rect.expand(14.0).contains(p)) {
            w.hp = w.hp.saturating_sub(k);
            if w.hp == 0 {
                w.regrow = 11.0;
            }
            self.events.push(Ev::BossBlock(p));
            return true;
        }
        let d = p - b.p;
        if let Some(a) = b.shield {
            let r = d.length();
            if r < SHIELD_R + 14.0 && r > SHIELD_R - 16.0 && d.dot(v) < 0.0 {
                let off = (d.angle() - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                if off.abs() > SHIELD_OPEN / 2.0 + 0.12 {
                    self.events.push(Ev::BossBlock(p));
                    return true;
                }
            }
        }
        if d.length() < 56.0 {
            self.hurt_boss(p, if kind == Load::Cannon { 2.0 } else { 1.0 });
            return true;
        }
        false
    }

    fn step_boss(&mut self) {
        let me = self.pos;
        let Some(b) = &mut self.boss else { return };
        b.t += DT;
        b.hurt = (b.hurt - DT * 2.5).max(0.0);
        let rage = 1.0 - b.hp / 100.0;
        let style = if b.kind == 5 { [0, 3, 2][b.phase] } else { b.kind };

        // Movement.
        let speed = [95.0, 80.0, 115.0, 70.0, 60.0, 120.0][b.kind] * (1.0 + 0.5 * rage);
        let go = b.goal - b.p.x;
        if b.hover > 0.0 {
            b.hover -= DT;
        } else if go.abs() < 4.0 {
            b.hover = self.rng.range(0.6, 1.8) * (1.0 - 0.4 * rage);
            b.goal = self.rng.range(130.0, 670.0);
        } else {
            b.p.x += go.signum() * (speed * DT).min(go.abs());
        }
        b.p.y = 96.0 + (b.t * 1.7).sin() * 7.0;

        if let Some(a) = &mut b.shield {
            *a = (*a + DT * (1.15 + 0.7 * rage)).rem_euclid(std::f32::consts::TAU);
        }
        for w in &mut b.shutters {
            if w.hp == 0 {
                w.regrow -= DT;
                if w.regrow <= 0.0 {
                    w.hp = 2;
                }
            }
        }

        // Attacks.
        b.fire -= DT;
        b.fired += DT;
        if b.fire <= 0.0 {
            let aim = (me - b.p).normalized();
            let q = b.p + vec2(0.0, 40.0);
            let mut go = |v: Vec2, hex: Hex, homing: bool, wave: f32| b.shots.push(BossShot { p: q, v, hex, homing, wave, t: 0.0 });
            match style {
                0 => go(aim * 250.0, Hex::Jam, false, 0.0),
                1 => {
                    go((aim + vec2(-0.16, 0.0)) * 235.0, Hex::Jam, false, 0.0);
                    go((aim + vec2(0.16, 0.0)) * 235.0, Hex::Jam, false, 0.0);
                }
                2 => {
                    go(vec2(-40.0, 250.0), Hex::Scramble, false, 0.0);
                    go(vec2(40.0, 250.0), Hex::Scramble, false, 0.0);
                }
                3 => {
                    for k in -1..=1 {
                        go((aim + vec2(k as f32 * 0.3, 0.0)) * 260.0, Hex::Jam, false, if b.kind == 5 { 70.0 } else { 0.0 });
                    }
                }
                _ => go(vec2(self.rng.range(-60.0, 60.0), 170.0), Hex::Drag, true, 0.0),
            }
            b.fire = [3.0, 3.4, 3.4, 3.6, 3.2, 2.6][b.kind] * self.rng.range(0.85, 1.2) * (1.0 - 0.35 * rage);
            b.fired = 0.0;
            self.events.push(Ev::BossFire);
        }
        let mut hit = None;
        for s in &mut b.shots {
            s.t += DT;
            if s.homing && s.t < 3.0 {
                let want = (me - s.p).normalized() * 190.0;
                s.v += (want - s.v) * (1.6 * DT);
            }
            s.p += s.v * DT;
            s.p.x += (s.t * 6.0).cos() * s.wave * DT * 2.0;
            if s.p.distance(me) < 34.0 {
                hit = Some(s.hex);
                s.p.y = 9999.0;
            }
        }
        b.shots.retain(|s| s.p.y < H + 60.0 && s.p.x > -60.0 && s.p.x < W + 60.0);
        if let Some(h) = hit {
            match h {
                Hex::Jam => self.jam = 1.5,
                Hex::Scramble => self.scramble = 4.5,
                Hex::Drag => self.drag = 5.0,
            }
            self.events.push(Ev::Hexed(h));
        }
    }
}

fn shutters() -> Vec<Shutter> {
    [(110.0, 385.0), (415.0, 690.0)]
        .iter()
        .map(|(a, b)| Shutter { rect: Rect::from_min_max(pos2(*a, 158.0), pos2(*b, 172.0)), hp: 2, regrow: 0.0 })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> Game {
        let mut g = Game::new(Level::load(LevelId::Normal(0, 0)).unwrap(), Perks::default(), false, 1);
        while g.phase != Phase::Play || g.tracks[0].balls.iter().filter(|b| b.s > D * 2.0).count() < 12 {
            g.step();
        }
        g
    }

    #[test]
    fn sliding_cannons_face_the_track() {
        let mut columns = 0;
        for id in LevelId::all() {
            let mut g = Game::new(Level::load(id).unwrap(), Perks::default(), false, 1);
            let Mount::Column { x, .. } = g.level.mount else { continue };
            columns += 1;
            // before any input there is track straight ahead, level with the cannon
            let ahead = |g: &Game| g.level.paths.iter().flat_map(|p| &p.pts).any(|q| (q.y - g.pos.y).abs() < 4.0 && (q.x - x) * g.dir.x > 0.0);
            assert!(g.dir.y == 0.0 && ahead(&g), "{id:?} faces {:?}", g.dir);
            // and still after pointing or turning either way
            for side in [-1.0, 1.0] {
                g.aim_at(pos2(x + side * 40.0, 300.0), 1.0);
                assert!(ahead(&g), "{id:?}");
                g.hop();
                assert!(ahead(&g), "{id:?}");
            }
        }
        assert!(columns >= 3);
    }

    /// Can a shot from here leave the field without touching a track full of marbles?
    fn gets_out(l: &Level, from: Pos2, dir: Vec2) -> bool {
        l.paths.iter().all(|p| {
            (0..p.pts.len()).step_by(3).all(|i| {
                let d = p.pts[i] - from;
                let along = d.dot(dir);
                p.hidden(i as f32) || along < 0.0 || (d - dir * along).length() >= D * 0.94
            })
        })
    }

    #[test]
    fn a_sliding_cannon_can_always_throw_a_marble_away() {
        for id in LevelId::all() {
            let l = Level::load(id).unwrap();
            let (a, b) = match l.mount {
                Mount::Rail { y, x0, x1 } => (pos2(x0, y), pos2(x1, y)),
                Mount::Column { x, y0, y1 } => (pos2(x, y0), pos2(x, y1)),
                _ => continue,
            };
            // even with the whole track full, at least one end of the slide is clear of it
            let d = l.mount.facing();
            assert!(gets_out(&l, a, d) || gets_out(&l, b, d), "{id:?} {:?}", l.shape);
            if l.mount.two_sided() {
                assert!(gets_out(&l, a, -d) || gets_out(&l, b, -d), "{id:?} {:?}", l.shape);
            }
        }
    }

    #[test]
    fn a_volley_is_three_rockets_22_degrees_apart() {
        let mut g = playing();
        g.load = Load::Rockets;
        assert!(g.fire());
        let a: Vec<f32> = g.shots.iter().map(|s| (s.v.angle() - g.dir.angle()).to_degrees().round().rem_euclid(360.0)).collect();
        assert_eq!(a, [0.0, 338.0, 22.0]);
        assert!(g.load == Load::Marble);
    }

    #[test]
    fn a_special_shot_can_wait_its_turn() {
        let mut g = playing();
        (g.cur, g.next) = (0, 1);
        g.activate(Power::Rockets, Pos2::ZERO, 2);
        g.swap();
        // the waiting marble comes up, the rockets take its place
        assert!((g.load, g.cur, g.spare, g.spare_c) == (Load::Marble, 1, Load::Rockets, 2));
        // and they stay there while marbles are fired
        g.reload = 0.0;
        assert!(g.fire() && g.shots.len() == 1 && g.spare == Load::Rockets);
        // a second one goes in front; with both, the swap trades them
        g.activate(Power::Laser, Pos2::ZERO, 3);
        assert!(matches!(g.load, Load::Laser(_)) && g.spare == Load::Rockets);
        g.swap();
        assert!(g.load == Load::Rockets && matches!(g.spare, Load::Laser(_)));
        // earned while one is loaded: the loaded one moves back
        g.spare = Load::Marble;
        g.activate(Power::Paint, Pos2::ZERO, 1);
        assert!(g.load == Load::Paint && g.spare == Load::Rockets);
    }

    #[test]
    fn paint_colours_the_marble_hit_and_three_each_side() {
        let mut g = playing();
        let n = g.tracks[0].balls.len();
        let i = n - 5;
        let old: Vec<u8> = g.tracks[0].balls.iter().map(|b| b.c).collect();
        g.paint(Pos2::ZERO, 0, i);
        let new: Vec<u8> = g.tracks[0].balls.iter().map(|b| b.c).collect();
        assert!(new[i - 3..=i + 3].iter().all(|c| *c == old[i]));
        assert_eq!((&new[..i - 3], &new[i + 4..]), (&old[..i - 3], &old[i + 4..]));
        assert_eq!(n, new.len());
    }

    #[test]
    fn bonus_lights_start_at_the_last_marble_cleared() {
        let id = LevelId::all().into_iter().find(|id| !matches!(id, LevelId::Boss(_))).unwrap();
        let mut g = Game::new(Level::load(id).unwrap(), Perks::default(), false, 1);
        while g.phase != Phase::Play || g.tracks.iter().any(|t| t.front() < D * 4.0) {
            g.step();
        }
        g.spawning = false;
        g.step();
        let from: Vec<f32> = g.tracks.iter().map(|t| t.front()).collect();
        // the last visible marbles go, leaving one in the gate that must not count
        for t in &mut g.tracks {
            t.balls.truncate(1);
            t.balls[0].s = 0.0;
        }
        g.gate_ice.fill(0.0);
        g.step();
        g.step();
        assert!(g.phase == Phase::Sweep);
        let mut lights = 0;
        g.events.clear();
        while g.phase == Phase::Sweep {
            for (at, f) in g.sweep.iter().zip(&from) {
                assert!(*at >= *f - 2.0, "lights at {at}, last marble at {f}");
            }
            g.step();
            lights += g.events.drain(..).filter(|e| matches!(e, Ev::Spark(_))).count();
        }
        let most: f32 = g.tracks.iter().zip(&from).map(|(t, f)| (t.path.len() - f) / 90.0 + 1.0).sum();
        assert!(g.phase == Phase::Won && lights > 0 && lights as f32 <= most);
    }
}
