//! Track geometry: our own parametric shapes, smoothed and resampled so one unit of `s` is one
//! logical pixel. The playfield is 800 x 600.
use crate::rng::Rng;
use egui::{pos2, vec2, Pos2, Vec2};
use std::f32::consts::{PI, TAU};

pub const W: f32 = 800.0;
pub const H: f32 = 600.0;
/// Marble diameter.
pub const D: f32 = 32.0;

#[derive(Clone, Default)]
pub struct Path {
    pub pts: Vec<Pos2>,
    /// Stretches that run underneath another part of the track.
    pub tunnels: Vec<(f32, f32)>,
}

impl Path {
    pub fn len(&self) -> f32 {
        (self.pts.len() - 1) as f32
    }
    pub fn at(&self, s: f32) -> Pos2 {
        let n = self.pts.len();
        if s <= 0.0 {
            return self.pts[0] + self.dir(0.0) * s;
        }
        let i = (s as usize).min(n - 2);
        let f = (s - i as f32).min(1.0);
        self.pts[i] + (self.pts[i + 1] - self.pts[i]) * f
    }
    pub fn dir(&self, s: f32) -> Vec2 {
        let n = self.pts.len();
        let i = (s.max(0.0) as usize).min(n - 1);
        let (a, b) = (i.saturating_sub(3), (i + 3).min(n - 1));
        (self.pts[b] - self.pts[a]).normalized()
    }
    pub fn hidden(&self, s: f32) -> bool {
        s < 2.0 || self.tunnels.iter().any(|t| s > t.0 && s < t.1)
    }
    /// 1 in the open, falling to 0 as a marble slips under a bridge.
    pub fn openness(&self, s: f32) -> f32 {
        let mut o = ((s - 2.0) / 16.0).clamp(0.0, 1.0);
        for t in &self.tunnels {
            let d = if s < t.0 { t.0 - s } else if s > t.1 { s - t.1 } else { 0.0 };
            o = o.min((d / 12.0).clamp(0.0, 1.0));
        }
        o
    }
}

/// What the cannon can do on a level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mount {
    Fixed(Pos2),
    /// Slides left and right, always firing up.
    Rail { y: f32, x0: f32, x1: f32 },
    /// Slides up and down the middle, firing to either side.
    Column { x: f32, y0: f32, y1: f32 },
    /// Two stands; tap the empty one to hop over.
    Twin(Pos2, Pos2),
}

impl Mount {
    pub fn start(&self) -> Pos2 {
        match *self {
            Mount::Fixed(p) | Mount::Twin(p, _) => p,
            Mount::Rail { y, x0, x1 } => pos2((x0 + x1) / 2.0, y),
            Mount::Column { x, y0, y1 } => pos2(x, (y0 + y1) / 2.0),
        }
    }
    /// Which way the cannon points when a level starts: at the track, on a column.
    pub fn facing(&self) -> Vec2 {
        match *self {
            Mount::Column { x, .. } if x > W / 2.0 + 1.0 => vec2(-1.0, 0.0),
            Mount::Column { .. } => vec2(1.0, 0.0),
            _ => vec2(0.0, -1.0),
        }
    }
    /// A column in the middle of the field, with track on both sides of it.
    pub fn two_sided(&self) -> bool {
        matches!(*self, Mount::Column { x, .. } if (x - W / 2.0).abs() < 1.0)
    }
    pub fn distance(&self, p: Pos2) -> f32 {
        match *self {
            Mount::Fixed(a) => a.distance(p),
            Mount::Twin(a, b) => a.distance(p).min(b.distance(p)),
            Mount::Rail { y, x0, x1 } => p.distance(pos2(p.x.clamp(x0, x1), y)),
            Mount::Column { x, y0, y1 } => p.distance(pos2(x, p.y.clamp(y0, y1))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Spiral,
    Flower,
    Polygon,
    Switchback,
    Snake,
    Corner,
    Twin,
    Loops,
    Double,
    Sides,
    /// Once round the cannon and away again, crossing its own path.
    Sling,
    /// Rows of roller-coaster loops.
    Coaster,
    /// A coil round each of two stands, joined in the middle.
    Coils,
    Star,
    /// Tall waves there and back, woven through each other.
    Braid,
    Boss,
    // one-off layouts, drawn in shapes.rs
    Offset,
    Trefoil,
    BrokenBox,
    Hex,
    Rainbow,
    Dome,
    Disc,
    Tilt,
    Triangle,
    Eye,
    Rows,
    Rock,
    Bastion,
    Burst,
    Petals,
    Rays,
    Wreath,
    Broadside,
    Cog,
    Horseshoe,
    Waves,
    Chevron,
    Fingers,
    Zigzag,
    Funnel,
    Maze,
    Fan,
    Notch,
    Diagonal,
    Steps,
    Wall,
    Stack,
    Between,
    Mirror,
    Peanut,
    Eight,
    SplitRows,
    Halves,
    HalfRings,
    Flares,
    Drop,
    Box,
    Diamond,
    Heart,
    Zero,
    Disk,
}

impl Shape {
    /// Does the track cross itself?
    pub fn crosses(self) -> bool {
        matches!(self, Shape::Loops | Shape::Sling | Shape::Coaster | Shape::Star | Shape::Braid | Shape::Trefoil | Shape::Wreath | Shape::Eight | Shape::Flares | Shape::Disk)
    }

    /// Some only look right the right way up.
    fn upright(self) -> bool {
        matches!(self, Shape::Heart | Shape::Dome | Shape::Triangle | Shape::Burst)
    }
}

pub fn smooth(raw: &[Pos2], radius: f32, rounds: usize) -> Vec<Pos2> {
    const STEP: f32 = 4.0;
    let mut p = resample(raw, STEP);
    let w = (radius / STEP) as isize;
    for _ in 0..rounds {
        let n = p.len() as isize;
        let q: Vec<Pos2> = (0..n)
            .map(|i| {
                // Shrink the window near the ends so they stay put.
                let k = w.min(i).min(n - 1 - i);
                let mut a = vec2(0.0, 0.0);
                for j in -k..=k {
                    a += p[(i + j) as usize].to_vec2();
                }
                (a / (2 * k + 1) as f32).to_pos2()
            })
            .collect();
        p = q;
    }
    resample(&p, 1.0)
}

fn resample(p: &[Pos2], step: f32) -> Vec<Pos2> {
    let mut out = vec![p[0]];
    let mut need = step;
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = a.distance(b);
        if l < 1e-6 {
            continue;
        }
        let mut at = need;
        while at <= l {
            out.push(a + (b - a) * (at / l));
            at += step;
        }
        need = at - l;
    }
    out
}

fn spiral(c: Pos2, turns: f32, phase: f32, inner: Vec2, outer: Vec2, radial: impl Fn(f32) -> f32) -> Vec<Pos2> {
    let n = 700;
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let a = phase + t * turns * TAU;
            let m = outer + (inner - outer) * t;
            // Outer turns are centred on the field, inner turns on the cannon.
            let o = pos2(W / 2.0, H / 2.0) + (c - pos2(W / 2.0, H / 2.0)) * t;
            let r = radial(a);
            o + vec2(a.cos() * m.x * r, a.sin() * m.y * r)
        })
        .collect()
}

/// A rounded corner at `at`, on the way from `a` to `b`.
fn bend(a: Pos2, at: Pos2, b: Pos2, r: f32) -> impl Iterator<Item = Pos2> {
    let (a, b) = (at + (a - at).normalized() * r, at + (b - at).normalized() * r);
    (0..=12).map(move |i| {
        let t = i as f32 / 12.0;
        a.lerp(at, t).lerp(at.lerp(b, t), t)
    })
}

fn squircle(n: f32) -> impl Fn(f32) -> f32 {
    move |a: f32| (a.cos().abs().powf(n) + a.sin().abs().powf(n)).powf(-1.0 / n)
}

/// One attempt at a shape; `None`-worthy results are weeded out by `check`.
fn attempt(shape: Shape, r: &mut Rng) -> (Vec<Vec<Pos2>>, Mount) {
    let c = pos2(400.0 + r.range(-45.0, 45.0), 300.0 + r.range(-25.0, 25.0));
    let outer = vec2(348.0, 252.0);
    match shape {
        Shape::Spiral => {
            let n = r.range(2.0, 3.6);
            let t = r.range(2.1, 2.75);
            let p = spiral(c, t, r.range(0.0, TAU), vec2(r.range(125.0, 165.0), r.range(100.0, 112.0)), outer, squircle(n));
            (vec![smooth(&p, 12.0, 2)], Mount::Fixed(c))
        }
        Shape::Flower => {
            let k = r.int(3, 7) as f32;
            let amp = r.range(0.05, 0.1);
            let ph = r.range(0.0, TAU);
            let p = spiral(c, r.range(1.9, 2.4), r.range(0.0, TAU), vec2(150.0, 112.0), outer * (1.0 / (1.0 + amp)), move |a| 1.0 + amp * (a * k + ph).cos());
            (vec![smooth(&p, 14.0, 2)], Mount::Fixed(c))
        }
        Shape::Polygon => {
            let k = r.int(3, 6) as f32;
            let ph = r.range(0.0, TAU);
            let f = move |a: f32| {
                let seg = TAU / k;
                let m = (a + ph).rem_euclid(seg) - seg / 2.0;
                ((PI / k).cos() / m.cos()).max(0.0) * 0.45 + 0.55
            };
            let p = spiral(c, r.range(2.0, 2.6), r.range(0.0, TAU), vec2(160.0, 118.0), outer, f);
            (vec![smooth(&p, 20.0, 3)], Mount::Fixed(c))
        }
        Shape::Switchback => {
            // Arcs that sweep almost all the way round, then double back on a tighter ring.
            let rings = 3;
            let gap = r.range(0.55, 1.1);
            let mid = r.range(0.0, TAU);
            let mut p = vec![];
            for i in 0..rings {
                let t = i as f32 / (rings - 1) as f32;
                let m = outer + (vec2(165.0, 116.0) - outer) * t;
                let sq = squircle(2.0 + (1.0 - t) * 1.2);
                for j in 0..=160 {
                    let mut u = j as f32 / 160.0;
                    if i % 2 == 1 {
                        u = 1.0 - u;
                    }
                    let a = mid + gap / 2.0 + u * (TAU - gap);
                    let o = pos2(400.0, 300.0) + (c - pos2(400.0, 300.0)) * t;
                    p.push(o + vec2(a.cos() * m.x, a.sin() * m.y) * sq(a));
                }
            }
            (vec![smooth(&p, 16.0, 3)], Mount::Fixed(c))
        }
        Shape::Snake => {
            let rows = r.int(4, 5);
            let (amp, k) = (r.range(0.0, 20.0), r.range(1.0, 2.6));
            let sep = 330.0 / (rows - 1) as f32;
            let ph = r.range(0.0, TAU);
            let mut p = vec![];
            for i in 0..rows {
                for j in 0..=60 {
                    let mut u = j as f32 / 60.0;
                    if i % 2 == 1 {
                        u = 1.0 - u;
                    }
                    p.push(pos2(55.0 + u * 690.0, 72.0 + i as f32 * sep + amp * (u * k * TAU + ph).sin()));
                }
            }
            (vec![smooth(&p, 20.0, 3)], Mount::Rail { y: 545.0, x0: 50.0, x1: 750.0 })
        }
        Shape::Corner => {
            let c = pos2(105.0, 490.0);
            let rings = 5;
            let bow = r.range(2.0, 2.9);
            let mut p = vec![];
            for i in 0..rings {
                let t = i as f32 / (rings - 1) as f32;
                let m = vec2(645.0, 440.0) + (vec2(205.0, 165.0) - vec2(645.0, 440.0)) * t;
                for j in 0..=70 {
                    let mut u = j as f32 / 70.0;
                    if i % 2 == 1 {
                        u = 1.0 - u;
                    }
                    let a = -PI / 2.0 - 0.12 + u * (PI / 2.0 + 0.24);
                    p.push(c + vec2(a.cos() * m.x, a.sin() * m.y) * squircle(bow)(a));
                }
            }
            (vec![smooth(&p, 16.0, 3)], Mount::Fixed(c))
        }
        Shape::Twin => {
            // Once around both stands, then an S that weaves between them.
            let k = r.range(-45.0, 45.0);
            let (a, b) = (pos2(215.0, 300.0 + k * 0.4), pos2(585.0, 300.0 - k * 0.4));
            let y0 = r.range(48.0, 58.0);
            let p = [
                pos2(48.0, y0), pos2(752.0, y0), pos2(752.0, 552.0), pos2(48.0, 552.0), pos2(48.0, 122.0 + y0 - 48.0),
                pos2(400.0 - k, 122.0 + y0 - 48.0), pos2(400.0 + k, 478.0), pos2(680.0, 478.0), pos2(680.0, 130.0 + y0 - 48.0), pos2(500.0, 130.0 + y0 - 48.0),
            ];
            (vec![smooth(&p, 34.0, 3)], Mount::Twin(a, b))
        }
        Shape::Loops => {
            // A ring with loops thrown outwards; each loop passes under itself.
            let n = r.int(2, 5) as f32;
            let ph = r.range(0.0, TAU);
            let l = r.range(46.0, 96.0);
            let base = r.range(130.0, 248.0 - l);
            let wide = r.range(1.2, 1.4);
            let (from, to) = (r.range(0.0, 1.0), r.range(0.80, 0.95));
            let steps = 1100;
            let p: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let a = (from + i as f32 / steps as f32 * to) * TAU;
                    let q = vec2(base * a.cos() + l * (n * a).cos(), base * a.sin() - l * (n * a).sin());
                    let (s, c) = ph.sin_cos();
                    let q = vec2(q.x * c - q.y * s, q.x * s + q.y * c);
                    pos2(400.0, 300.0) + vec2(q.x * wide, q.y)
                })
                .collect();
            (vec![smooth(&p, 8.0, 1)], Mount::Fixed(pos2(400.0, 300.0)))
        }
        Shape::Double => {
            let t = r.range(1.1, 1.45);
            let ph = r.range(0.0, TAU);
            let n = r.range(2.0, 3.2);
            let inner = vec2(165.0, 116.0);
            let a = spiral(c, t, ph, inner, outer, squircle(n));
            let b = spiral(c, t, ph + PI, inner, outer, squircle(n));
            (vec![smooth(&a, 12.0, 2), smooth(&b, 12.0, 2)], Mount::Fixed(c))
        }
        Shape::Sides => {
            let cols = 4;
            let amp = r.range(0.0, 10.0);
            let mut two = vec![];
            for side in [-1.0f32, 1.0] {
                let mut p = vec![];
                for i in 0..cols {
                    for j in 0..=40 {
                        let mut u = j as f32 / 40.0;
                        if i % 2 == 1 {
                            u = 1.0 - u;
                        }
                        let u2 = if side > 0.0 { 1.0 - u } else { u };
                        let x = 350.0 - i as f32 * 75.0 + amp * (u * TAU).sin();
                        p.push(pos2(400.0 + side * x, 60.0 + u2 * 480.0));
                    }
                }
                two.push(smooth(&p, 18.0, 3));
            }
            (two, Mount::Column { x: 400.0, y0: 90.0, y1: 510.0 })
        }
        Shape::Sling => {
            let c = pos2(400.0, r.range(225.0, 250.0));
            let (w, h) = (r.range(150.0, 185.0), c.y - r.range(46.0, 60.0));
            let low = r.range(535.0, 550.0);
            let mut p = vec![pos2(50.0, 60.0), pos2(50.0, low), pos2(190.0, low)];
            // up the right of the cannon, over the top and down its left
            for i in 0..=80 {
                let a = 0.45 - i as f32 / 80.0 * (PI + 0.9);
                p.push(c + vec2(a.cos() * w, a.sin() * h));
            }
            p.extend([pos2(610.0, low), pos2(750.0, low), pos2(750.0, 60.0)]);
            (vec![smooth(&p, 24.0, 3)], Mount::Fixed(c))
        }
        Shape::Coaster => {
            let n = 3.0;
            let l = r.range(76.0, 84.0);
            let top = r.range(46.0, 56.0);
            let drop = 2.0 * l + r.range(52.0, 60.0);
            let mut p = vec![];
            for row in 0..2 {
                let y = top + row as f32 * drop;
                let flip = |x: f32| if row == 0 { x } else { W - x };
                let (edge, next) = (pos2(748.0, top), pos2(748.0, top + drop));
                if row == 0 {
                    p.push(pos2(52.0, y));
                } else {
                    p.extend(bend(edge, next, pos2(690.0, y), 38.0));
                }
                for i in 0..=240 {
                    let u = i as f32 / 240.0;
                    let a = u * n * TAU;
                    p.push(pos2(flip(110.0 + 580.0 * u + l * a.sin()), y + l - l * a.cos()));
                }
                if row == 0 {
                    p.extend(bend(pos2(690.0, y), edge, next, 38.0));
                } else {
                    p.push(pos2(52.0, y));
                }
            }
            (vec![smooth(&p, 10.0, 2)], Mount::Rail { y: 545.0, x0: 50.0, x1: 750.0 })
        }
        Shape::Coils => {
            // Drawn round the right-hand stand, then turned half way round for the left.
            let half = 190.0;
            let (big, small) = (r.range(162.0, 167.0), r.range(98.0, 106.0));
            let turns = (big - small) / r.range(45.5, 48.0);
            let tall = r.range(1.3, 1.38);
            let leave = PI - (big / half).acos();
            let one: Vec<Vec2> = (0..=200)
                .map(|i| {
                    let t = i as f32 / 200.0;
                    let a = leave - (1.0 - t) * turns * TAU;
                    let m = small + (big - small) * t;
                    vec2(half + a.cos() * m, a.sin() * m * tall)
                })
                .collect();
            let o = pos2(400.0, 300.0);
            let p: Vec<Pos2> = one.iter().map(|q| o + *q).chain(one.iter().rev().map(|q| o - *q)).collect();
            (vec![smooth(&p, 12.0, 2)], Mount::Twin(o + vec2(half, 0.0), o - vec2(half, 0.0)))
        }
        Shape::Star => {
            let ph = r.range(0.0, TAU);
            let m = vec2(r.range(340.0, 385.0), r.range(255.0, 285.0));
            let tip = |i: i32| pos2(400.0, 300.0) + vec2((ph + i as f32 * 2.0 * TAU / 7.0).cos() * m.x, (ph + i as f32 * 2.0 * TAU / 7.0).sin() * m.y);
            // (the last side breaks off half way, well clear of the gate)
            let mut p: Vec<Pos2> = (0..7).map(tip).collect();
            p[0] = p[0] + (p[1] - p[0]) * 0.06;
            p.push(p[6] + (tip(7) - p[6]) * r.range(0.48, 0.54));
            (vec![smooth(&p, 24.0, 3)], Mount::Fixed(pos2(400.0, 300.0)))
        }
        Shape::Braid => {
            let amp = r.range(118.0, 134.0);
            let y = amp + r.range(46.0, 54.0);
            let wave = |u: f32, s: f32| pos2(80.0 + 640.0 * u, y + s * amp * (u * 2.0 * TAU).cos());
            let mut p: Vec<Pos2> = (0..=160).map(|i| wave(i as f32 / 160.0, -1.0)).collect();
            let (hi, lo) = (pos2(756.0, y - amp), pos2(756.0, y + amp));
            p.extend(bend(pos2(720.0, hi.y), hi, lo, 34.0));
            p.extend(bend(hi, lo, pos2(720.0, lo.y), 34.0));
            p.extend((0..=160).rev().map(|i| wave(i as f32 / 160.0, 1.0)));
            // and once more underneath
            let low = y + amp + r.range(88.0, 104.0);
            let dip = r.range(8.0, 24.0);
            let (hi, lo) = (pos2(44.0, y + amp), pos2(44.0, low));
            p.extend(bend(pos2(80.0, hi.y), hi, lo, 34.0));
            p.extend(bend(hi, lo, pos2(90.0, lo.y), 34.0));
            p.extend((0..=60).map(|i| i as f32 / 60.0).map(|u| pos2(90.0 + 655.0 * u, low - dip * (u * 2.0 * TAU).sin())));
            (vec![smooth(&p, 10.0, 2)], Mount::Rail { y: 545.0, x0: 50.0, x1: 750.0 })
        }
        Shape::Boss => {
            // Rows with open columns at the sides, so there is always a way up to the boss.
            let a = r.range(-25.0, 25.0);
            let dip = r.range(0.0, 26.0);
            let p = [
                pos2(50.0, 205.0), pos2(300.0, 205.0 + dip), pos2(585.0 + a, 205.0), pos2(585.0 + a, 285.0), pos2(400.0, 285.0 + dip),
                pos2(200.0 + a, 285.0), pos2(200.0 + a, 365.0), pos2(450.0, 365.0 + dip), pos2(745.0, 365.0), pos2(745.0, 448.0), pos2(400.0, 448.0), pos2(95.0, 440.0),
            ];
            (vec![smooth(&p, 24.0, 3)], Mount::Rail { y: 548.0, x0: 60.0, x1: 740.0 })
        }
        _ => crate::shapes::draw(shape, r),
    }
}

fn mirror(p: Pos2, fx: bool, fy: bool) -> Pos2 {
    pos2(if fx { W - p.x } else { p.x }, if fy { H - p.y } else { p.y })
}

fn mirror_mount(m: Mount, fx: bool, fy: bool) -> Mount {
    match m {
        Mount::Fixed(p) => Mount::Fixed(mirror(p, fx, fy)),
        Mount::Twin(a, b) => Mount::Twin(mirror(a, fx, fy), mirror(b, fx, fy)),
        Mount::Column { x, y0, y1 } if fx => Mount::Column { x: W - x, y0, y1 },
        m => m,
    }
}

/// Find places where the track crosses itself and turn the earlier pass into a tunnel.
fn find_tunnels(p: &mut Path) -> Result<(), String> {
    let step = 4usize;
    let q: Vec<Pos2> = p.pts.iter().step_by(step).copied().collect();
    let n = q.len();
    let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
    for i in 0..n - 1 {
        for j in i + 12..n - 1 {
            if q[i].distance_sq(q[j]) > 100.0 {
                continue;
            }
            let (r, s, d) = (q[i + 1] - q[i], q[j + 1] - q[j], q[j] - q[i]);
            let k = cross(r, s);
            if k.abs() < 1e-4 {
                continue;
            }
            let (t, u) = (cross(d, s) / k, cross(d, r) / k);
            if (0.0..1.0).contains(&t) && (0.0..1.0).contains(&u) {
                let sin = (k / (r.length() * s.length())).abs();
                if sin < 0.6 {
                    return Err(format!("crossing too shallow ({sin:.2})"));
                }
                let at = (i * step) as f32;
                let half = 24.0 / sin;
                p.tunnels.push((at - half, at + half));
            }
        }
    }
    Ok(())
}

pub fn check(paths: &[Path], mount: &Mount) -> Result<(), String> {
    let step = 6;
    for p in paths {
        if p.len() < 1100.0 {
            return Err(format!("too short ({:.0})", p.len()));
        }
        for q in &p.pts {
            if q.x < 24.0 || q.x > W - 24.0 || q.y < 24.0 || q.y > H - 24.0 {
                return Err(format!("leaves the field at {q:?}"));
            }
            if mount.distance(*q) < 76.0 {
                return Err(format!("{:.0} from the cannon", mount.distance(*q)));
            }
        }
        // Bends must be gentle enough for marbles to sit side by side.
        for i in (20..p.pts.len() - 20).step_by(step) {
            let (a, b) = ((p.pts[i] - p.pts[i - 14]).normalized(), (p.pts[i + 14] - p.pts[i]).normalized());
            if a.dot(b) < 0.62 {
                return Err(format!("bend too tight at {:?}", p.pts[i]));
            }
        }
        for (k, a) in p.tunnels.iter().enumerate() {
            if a.0 < 60.0 || a.1 > p.len() - 60.0 || p.tunnels[k + 1..].iter().any(|b| (a.0 - b.1).max(b.0 - a.1) < 40.0) {
                return Err("tunnels too close together".into());
            }
        }
    }
    for (ia, a) in paths.iter().enumerate() {
        for (ib, b) in paths.iter().enumerate().skip(ia) {
            for i in (0..a.pts.len()).step_by(step) {
                let from = if ia == ib { i + 110 } else { 0 };
                for j in (from..b.pts.len()).step_by(step) {
                    let d = a.pts[i].distance(b.pts[j]);
                    if d < 43.0 {
                        // Crossings are allowed, and so is the approach to one.
                        let near = ia == ib && a.tunnels.iter().any(|t| (i as f32) > t.0 - 60.0 && (i as f32) < t.1 + 60.0);
                        if !near {
                            return Err(format!("lanes {d:.0} apart at {:?}", a.pts[i]));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Build a track for a shape. Tries variations from the seed until one passes every check, so the
/// same seed always gives the same track.
pub fn build(shape: Shape, seed: u64) -> Result<(Vec<Path>, Mount, u32), String> {
    let mut last = String::new();
    for n in 0..4000u32 {
        let mut r = Rng::new(seed.wrapping_mul(7919).wrapping_add(n as u64 * 104_729 + 17));
        let (raw, mut mount) = attempt(shape, &mut r);
        let fx = r.chance(0.5);
        let fy = r.chance(0.5) && matches!(mount, Mount::Fixed(_) | Mount::Twin(..)) && !shape.upright();
        mount = mirror_mount(mount, fx, fy);
        let mut ok = true;
        let mut paths = vec![];
        for q in raw {
            let mut p = Path { pts: q.into_iter().map(|p| mirror(p, fx, fy)).collect(), tunnels: vec![] };
            if let Err(e) = find_tunnels(&mut p) {
                last = e;
                ok = false;
            } else if p.tunnels.is_empty() == shape.crosses() {
                last = "wrong number of crossings".into();
                ok = false;
            }
            paths.push(p);
        }
        if !ok {
            continue;
        }
        match check(&paths, &mount) {
            Ok(()) => return Ok((paths, mount, n)),
            Err(e) => last = e,
        }
    }
    Err(last)
}
