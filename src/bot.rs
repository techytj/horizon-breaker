//! An automatic player. `--selftest` uses it to check that every level can be loaded and beaten.
use crate::game::{Ev, Game, Load, Perks, Phase, DT};
use crate::levels::{Level, LevelId};
use crate::path::{Mount, D, H, W};
use crate::rng::Rng;
use egui::{pos2, vec2, Pos2, Vec2};

/// How good it would be to place colour `c` at marble `i`.
fn worth(g: &Game, ti: usize, i: usize, ahead: bool, c: u8) -> f32 {
    let b = &g.tracks[ti].balls;
    let touch = |k: usize| b[k].s - b[k - 1].s < D + 1.5;
    let (mut lo, mut hi) = if ahead { (i as isize, i as isize + 1) } else { (i as isize - 1, i as isize) };
    let joined = if ahead { i + 1 < b.len() && touch(i + 1) } else { i > 0 && touch(i) };
    if !joined {
        if ahead { hi = isize::MAX } else { lo = -1 }
    }
    let mut n = 0;
    while lo >= 0 && b[lo as usize].c == c {
        n += 1;
        if lo == 0 || !touch(lo as usize) {
            lo = -1;
            break;
        }
        lo -= 1;
    }
    while hi != isize::MAX && (hi as usize) < b.len() && b[hi as usize].c == c {
        n += 1;
        hi += 1;
        if (hi as usize) >= b.len() || !touch(hi as usize) {
            hi = isize::MAX;
            break;
        }
    }
    let front = b[i].s / g.tracks[ti].path.len();
    if n >= 2 {
        let mut v = 10.0 + n as f32 + front * 6.0;
        // A match whose edges share a colour sets off another.
        if lo >= 0 && hi != isize::MAX && b[lo as usize].c == b[hi as usize].c {
            v += 8.0;
        }
        v
    } else if n == 1 {
        3.0 + front
    } else {
        -2.0 * front
    }
}

pub struct Bot {
    wait: f32,
    pace: f32,
    /// Share of shots that go a little astray, like a person's do.
    slip: f32,
    rng: Rng,
}

impl Bot {
    pub fn new(pace: f32, slip: f32, seed: u64) -> Bot {
        Bot { wait: 0.0, pace, slip, rng: Rng::new(seed) }
    }

    pub fn act(&mut self, g: &mut Game) {
        self.wait -= DT;
        if self.wait > 0.0 || !g.can_fire() {
            return;
        }
        if g.load == Load::Marble && g.spare != Load::Marble {
            g.swap();
        }
        let spots: Vec<(Pos2, Vec2)> = match g.level.mount {
            Mount::Fixed(_) | Mount::Twin(..) => std::iter::once(g.pos)
                .chain(g.other_stand())
                .flat_map(|p| {
                    (0..150).map(move |k| {
                        let a = k as f32 / 150.0 * std::f32::consts::TAU;
                        (p, vec2(a.cos(), a.sin()))
                    })
                })
                .collect(),
            Mount::Rail { y, x0, x1 } => (0..70).map(|k| (pos2(x0 + (x1 - x0) * k as f32 / 69.0, y), vec2(0.0, -1.0))).collect(),
            Mount::Column { x, y0, y1 } => {
                (0..80).map(|k| (pos2(x, y0 + (y1 - y0) * (k / 2) as f32 / 39.0), vec2(if k % 2 == 0 { -1.0 } else { 1.0 }, 0.0))).collect()
            }
        };
        let mut best: Option<(f32, Pos2, Vec2, bool)> = None;
        let mut offer = |v: f32, p: Pos2, d: Vec2, swap: bool| {
            // Hopping to the other stand has to be worth the trouble.
            let v = if matches!(g.level.mount, Mount::Twin(..)) && p != g.pos { v - 1.5 } else { v };
            if best.map_or(true, |b| v > b.0) {
                best = Some((v, p, d, swap));
            }
        };
        for (p, d) in spots {
            let hit = g.ray(p, d);
            if let Some(b) = &g.boss {
                let to = b.p - p;
                let along = to.dot(d);
                if along > 0.0 && (to - d * along).length() < 40.0 && hit.map_or(true, |h| h.0 > along) {
                    offer(40.0, p, d, false);
                }
            }
            if let Some((c, _)) = g.comet {
                let to = c - p;
                let along = to.dot(d);
                if along > 0.0 && (to - d * along).length() < 22.0 && hit.map_or(true, |h| h.0 > along) {
                    offer(16.0, p, d, false);
                }
            }
            let Some((dist, ti, i)) = hit else {
                offer(-3.0, p, d, false);
                continue;
            };
            if g.load != Load::Marble {
                offer(5.0 + g.tracks[ti].balls[i].s / g.tracks[ti].path.len(), p, d, false);
                continue;
            }
            let t = &g.tracks[ti];
            let at = p + d * dist;
            let ahead = (at - t.path.at(t.balls[i].s)).dot(t.path.dir(t.balls[i].s)) > 0.0;
            offer(worth(g, ti, i, ahead, g.cur), p, d, false);
            offer(worth(g, ti, i, ahead, g.next) - 0.5, p, d, true);
        }
        if let Some((_, p, d, swap)) = best {
            if matches!(g.level.mount, Mount::Twin(..)) && p != g.pos {
                g.hop();
                self.wait = 0.25;
                return;
            }
            if swap {
                g.swap();
            }
            if matches!(g.level.mount, Mount::Rail { .. } | Mount::Column { .. }) {
                g.pos = p;
            }
            g.dir = d;
            if self.rng.chance(self.slip) {
                let off = self.rng.range(-1.0, 1.0);
                match g.level.mount {
                    Mount::Rail { x0, x1, .. } => g.pos.x = (g.pos.x + off * 40.0).clamp(x0, x1),
                    Mount::Column { y0, y1, .. } => g.pos.y = (g.pos.y + off * 40.0).clamp(y0, y1),
                    _ => g.dir = Vec2::angled(d.angle() + off * 0.2),
                }
            }
            g.fire();
            self.wait = self.pace;
        }
    }
}

pub struct Report {
    pub won: bool,
    pub time: f32,
    pub score: u32,
    pub combo: u32,
    pub peak: f32,
}

pub fn play(level: Level, seed: u64, pace: f32, slip: f32) -> Result<Report, String> {
    let mut g = Game::new(level, Perks::default(), false, seed);
    let mut bot = Bot::new(pace, slip, seed);
    let mut peak: f32 = 0.0;
    for n in 0..100 * 1500 {
        bot.act(&mut g);
        g.step();
        peak = peak.max(g.tracks.iter().map(|t| t.front_frac()).fold(0.0, f32::max));
        for e in g.events.drain(..) {
            if let Ev::Match { n, .. } = e {
                if n < 3 {
                    return Err("matched fewer than three".into());
                }
            }
        }
        if n % 20 == 0 {
            invariants(&g)?;
        }
        if matches!(g.phase, Phase::Won | Phase::Lost) {
            return Ok(Report { won: g.phase == Phase::Won, time: g.time, score: g.score, combo: g.best_combo, peak });
        }
    }
    Err(format!("never finished: {:?}, {} marbles, bar {}/{}", g.phase, g.tracks.iter().map(|t| t.balls.len()).sum::<usize>(), g.bar, g.target))
}

fn invariants(g: &Game) -> Result<(), String> {
    if g.phase == Phase::Play && !g.ammo_ok() {
        return Err(format!("the cannon holds a colour that isn't on the track at {:.1}s", g.time));
    }
    for (ti, t) in g.tracks.iter().enumerate() {
        if !g.spawning && g.phase == Phase::Play {
            if g.gate_ice.get(ti).map_or(true, |i| *i == 0.0) {
                return Err(format!("the bar is full but a gate is still open at {:.1}s", g.time));
            }
            if t.balls.first().is_some_and(|b| b.s < -1.0) {
                return Err(format!("a marble is inside a frozen gate at {:.1}s", g.time));
            }
        }
        for w in t.balls.windows(2) {
            let need = D * (w[0].grow + w[1].grow) * 0.5;
            if w[1].s - w[0].s < need - 0.6 {
                return Err(format!("marbles overlap: {:.2} apart, need {need:.2}", w[1].s - w[0].s));
            }
        }
        if t.balls.iter().any(|b| !b.s.is_finite() || b.c as usize >= g.colors) {
            return Err("bad marble".into());
        }
    }
    let inside = g.pos.x >= 0.0 && g.pos.x <= W && g.pos.y >= 0.0 && g.pos.y <= H;
    if inside { Ok(()) } else { Err("cannon left the field".into()) }
}

pub fn selftest() -> bool {
    let ids = LevelId::all();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let rows = std::sync::Mutex::new(vec![]);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(3).clamp(1, 12);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let Some(id) = ids.get(i) else { break };
                let row = match Level::load(*id) {
                    Err(e) => (i, false, e),
                    Ok(l) => {
                        let head = format!(
                            "{:<9} {:<18} {:<10} len {:>5.0} tries {:>3} tunnels {} comets {} col {} v {:>4.1} target {:>4} par {:>3.0}",
                            id.label(), id.title(), format!("{:?}", l.shape), l.paths.iter().map(|p| p.len()).sum::<f32>(), l.tries,
                            l.paths.iter().map(|p| p.tunnels.len()).sum::<usize>(), l.comets.len(), l.colors, l.speed, l.target, l.par
                        );
                        // (HB_RUNS=n plays more casual games, for a closer look at the difficulty)
                        let runs = crate::diag::setting("runs").and_then(|s| s.parse().ok()).unwrap_or(8);
                        let sharp: Vec<_> = (0..4).map(|k| play(l.clone(), k * 31 + 5, 0.6, 0.0)).collect();
                        let casual: Vec<_> = (0..runs).map(|k| play(l.clone(), k * 17 + 3, 1.15, 0.3)).collect();
                        let err = sharp.iter().chain(&casual).find_map(|r| r.as_ref().err().cloned());
                        let sum = |runs: &[Result<Report, String>]| {
                            let ok: Vec<&Report> = runs.iter().flatten().collect();
                            let k = ok.len().max(1) as f32;
                            let wins = ok.iter().filter(|r| r.won).count();
                            let avg = |f: fn(&Report) -> f32| ok.iter().map(|r| f(r)).sum::<f32>() / k;
                            (wins, format!("{wins}/{} {:>3.0}s {:>5.0}pts x{} peak {:.2}", runs.len(), avg(|r| r.time), avg(|r| r.score as f32), ok.iter().map(|r| r.combo).max().unwrap_or(0), avg(|r| r.peak)))
                        };
                        let (a, b) = (sum(&sharp), sum(&casual));
                        (i, err.is_none() && a.0 > 0, format!("{head} | sharp {} | casual {} {}", a.1, b.1, err.unwrap_or_default()))
                    }
                };
                rows.lock().unwrap().push(row);
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by_key(|r| r.0);
    let bad = rows.iter().filter(|r| !r.1).count();
    for (_, ok, line) in &rows {
        println!("{} {line}", if *ok { "ok  " } else { "FAIL" });
    }
    println!("{} levels, {} failed", rows.len(), bad);
    bad == 0
}
