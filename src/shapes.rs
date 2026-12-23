//! The tracks with a layout of their own: each belongs to one level and suits its name.
//! path.rs has the older families, and checks whatever comes out of here.
use crate::path::{smooth, Mount, Shape, H, W};
use crate::rng::Rng;
use egui::{pos2, vec2, Pos2, Vec2};
use std::f32::consts::{PI, TAU};

const MID: Pos2 = pos2(W / 2.0, H / 2.0);

fn cubic(a: Pos2, b: Pos2, c: Pos2, d: Pos2, n: usize) -> impl Iterator<Item = Pos2> {
    (0..=n).map(move |i| {
        let t = i as f32 / n as f32;
        let (p, q, r) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
        p.lerp(q, t).lerp(q.lerp(r, t), t)
    })
}

/// A round corner at `at`, taking up to `r` off each side.
fn corner(a: Pos2, at: Pos2, b: Pos2, r: f32) -> impl Iterator<Item = Pos2> {
    let r = r.min(a.distance(at) * 0.5).min(b.distance(at) * 0.5);
    let (u, v) = ((a - at).normalized(), (b - at).normalized());
    let turn = (-u.dot(v)).clamp(-1.0, 1.0).acos().max(0.01);
    let k = 1.0 - 4.0 / 3.0 * (turn / 4.0).tan() / (turn / 2.0).tan();
    cubic(at + u * r, at + u * r * k, at + v * r * k, at + v * r, 12)
}

/// A line through the points with its corners rounded off.
fn route(p: &[(f32, f32)], r: f32) -> Vec<Pos2> {
    let p: Vec<Pos2> = p.iter().map(|q| pos2(q.0, q.1)).collect();
    let mut out = vec![p[0]];
    for w in p.windows(3) {
        out.extend(corner(w[0], w[1], w[2], r));
    }
    out.push(p[p.len() - 1]);
    out
}

/// Lanes side by side, run there and back with a half circle at each turn.
fn lace(lanes: Vec<Vec<Pos2>>) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = vec![];
    for (i, mut l) in lanes.into_iter().enumerate() {
        if i % 2 == 1 {
            l.reverse();
        }
        if let [.., a, b] = out[..] {
            let k = b.distance(l[0]) * 0.66;
            out.extend(cubic(b, b + (b - a).normalized() * k, l[0] + (l[0] - l[1]).normalized() * k, l[0], 16));
        }
        out.extend(l);
    }
    out
}

/// A closed outline with round corners, sampled evenly corner by corner, so two outlines
/// with as many corners match up point for point.
fn ring(p: &[(f32, f32)], r: f32) -> Vec<Pos2> {
    let p: Vec<Pos2> = p.iter().map(|q| pos2(q.0, q.1)).collect();
    let n = p.len();
    let mut out: Vec<Pos2> = vec![];
    for i in 0..n {
        let c: Vec<Pos2> = corner(p[(i + n - 1) % n], p[i], p[(i + 1) % n], r).collect();
        let next = corner(p[i], p[(i + 1) % n], p[(i + 2) % n], r).next().unwrap();
        let end = c[c.len() - 1];
        out.extend(c);
        out.extend((1..16).map(|j| end.lerp(next, j as f32 / 16.0)));
    }
    out
}

/// Wind in from one outline to another.
fn wind(outer: &[Pos2], inner: &[Pos2], turns: f32, from: f32) -> Vec<Pos2> {
    let n = outer.len();
    let at = |v: &[Pos2], u: f32| {
        let x = u.rem_euclid(1.0) * n as f32;
        let i = x as usize % n;
        v[i].lerp(v[(i + 1) % n], x.fract())
    };
    let steps = (turns * 400.0) as usize;
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let u = from + t * turns;
            at(outer, u).lerp(at(inner, u), t)
        })
        .collect()
}

/// Wind in towards `c`, keeping the outline's shape.
fn shrink(p: &[(f32, f32)], r: f32, c: Pos2, k: f32, turns: f32, from: f32) -> Vec<Pos2> {
    let o = ring(p, r);
    let i: Vec<Pos2> = o.iter().map(|q| c + (*q - c) * k).collect();
    wind(&o, &i, turns, from)
}

fn mix(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    a + (b - a) * t
}

fn round(c: Pos2, m: Vec2, a: f32) -> Pos2 {
    c + vec2(a.cos() * m.x, a.sin() * m.y)
}

/// `n` steps from `a` to `b`.
fn span(a: f32, b: f32, n: usize) -> impl Iterator<Item = f32> {
    (0..=n).map(move |i| a + (b - a) * i as f32 / n as f32)
}

/// A zigzag from left to right, level at both ends.
fn saw(x0: f32, x1: f32, y: f32, amp: f32, teeth: usize, r: f32) -> Vec<Pos2> {
    let n = teeth * 2;
    let (a, b) = (x0 + 34.0, x1 - 34.0);
    let mut p = vec![(x0, y)];
    p.extend((0..=n).map(|i| (a + (b - a) * i as f32 / n as f32, if i % 2 == 0 { y } else { y + amp })));
    p.push((x1, y));
    route(&p, r)
}

pub fn draw(shape: Shape, r: &mut Rng) -> (Vec<Vec<Pos2>>, Mount) {
    let rail = Mount::Rail { y: 545.0, x0: 10.0, x1: 790.0 };
    let from = r.range(0.0, 1.0);
    let flat = |p: &[(f32, f32)]| p.iter().map(|q| pos2(q.0, q.1)).collect::<Vec<_>>();
    let (p, mount) = match shape {
        // ----- first levels -----
        Shape::Offset => {
            // bunched up on the cannon's side, wide open on the other
            let c = pos2(r.range(252.0, 262.0), 300.0);
            let (t, a0) = (r.range(1.9, 2.05), from * TAU);
            let p = span(0.0, 1.0, 600).map(|t1| round(MID.lerp(c, t1), mix(vec2(352.0, 254.0), vec2(110.0, 108.0), t1), a0 + t1 * t * TAU)).collect();
            (p, Mount::Fixed(c))
        }
        Shape::Trefoil => {
            let s = r.range(90.0, 97.0);
            let c = pos2(400.0, 300.0 + s * 0.42);
            let (a0, w) = (from * TAU, r.range(1.22, 1.3));
            let p = span(a0, a0 + TAU * r.range(0.9, 0.94), 900).map(|t| c + vec2((t.sin() + 2.0 * (2.0 * t).sin()) * s * w, (t.cos() - 2.0 * (2.0 * t).cos()) * s)).collect();
            (p, Mount::Fixed(c))
        }
        Shape::BrokenBox => {
            let g = r.range(95.0, 120.0);
            let lanes = [(350.0, 250.0), (252.0, 190.0), (152.0, 130.0)]
                .map(|(x, y)| route(&[(400.0 + x, 300.0 - g * y / 250.0), (400.0 + x, 300.0 - y), (400.0 - x, 300.0 - y), (400.0 - x, 300.0 + y), (400.0 + x, 300.0 + y), (400.0 + x, 300.0 + g * y / 250.0)], 34.0));
            (lace(lanes.into()), Mount::Fixed(MID))
        }
        Shape::Hex => {
            let k = r.range(180.0, 200.0);
            let o = [(26.0, 300.0), (400.0 - k, 46.0), (400.0 + k, 46.0), (774.0, 300.0), (400.0 + k, 554.0), (400.0 - k, 554.0)];
            (shrink(&o, 34.0, MID, r.range(0.42, 0.46), r.range(2.2, 2.5), from), Mount::Fixed(MID))
        }
        Shape::Rainbow => {
            let c = pos2(400.0, 505.0);
            let lanes = span(0.0, 1.0, 3).map(|t| {
                let m = mix(vec2(350.0, 455.0), vec2(128.0, 165.0), t);
                let mut l = vec![pos2(c.x - m.x, 528.0)];
                l.extend(span(PI, TAU, 80).map(|a| round(c, m, a)));
                l.push(pos2(c.x + m.x, 528.0));
                l
            });
            (lace(lanes.collect()), Mount::Fixed(c))
        }
        // ----- second levels -----
        Shape::Dome => {
            let c = pos2(400.0, r.range(345.0, 360.0));
            let mut o: Vec<(f32, f32)> = span(PI, TAU, 10).map(|a| round(pos2(400.0, 440.0), vec2(352.0, 392.0), a)).map(|q| (q.x, q.y)).collect();
            o.extend([(752.0, 552.0), (48.0, 552.0)]);
            (shrink(&o, 60.0, c, 0.47, r.range(2.0, 2.2), from), Mount::Fixed(c))
        }
        Shape::Disc => {
            let c = pos2(400.0 + r.range(-70.0, 70.0), 300.0);
            let (t, a0) = (r.range(2.7, 2.95), from * TAU);
            (span(0.0, 1.0, 900).map(|u| round(c, Vec2::splat(254.0 + (108.0 - 254.0) * u), a0 + u * t * TAU)).collect(), Mount::Fixed(c))
        }
        Shape::Tilt => {
            let (lean, a0, t) = (Vec2::angled(-r.range(0.46, 0.56)), from * TAU, r.range(2.0, 2.2));
            let p = span(0.0, 1.0, 700)
                .map(|u| {
                    let q = round(Pos2::ZERO, mix(vec2(372.0, 208.0), vec2(190.0, 98.0), u), a0 + u * t * TAU);
                    MID + lean * q.x + lean.rot90() * q.y
                })
                .collect();
            (p, Mount::Fixed(MID))
        }
        Shape::Triangle => {
            let c = pos2(400.0, 352.0);
            (shrink(&[(400.0, -10.0), (800.0, 556.0), (0.0, 556.0)], 120.0, c, 0.48, r.range(1.95, 2.15), from), Mount::Fixed(c))
        }
        Shape::Eye => {
            // two wide arcs meeting in a point at either side
            let lid = |a: f32, b: f32, s: f32| span(a, b, 9).map(move |x| (400.0 + x, 300.0 + s * 262.0 * (1.0 - (x / 400.0).powi(2))));
            let mut o = vec![(-6.0, 300.0)];
            o.extend(lid(-300.0, 300.0, -1.0));
            o.push((806.0, 300.0));
            o.extend(lid(300.0, -300.0, 1.0));
            (shrink(&o, 60.0, MID, r.range(0.41, 0.45), r.range(2.2, 2.6), from), Mount::Fixed(MID))
        }
        Shape::Rows => {
            let y = [50.0, 111.0, 172.0];
            let p = route(&[(90.0, y[0]), (690.0, y[0]), (690.0, y[1]), (60.0, y[1]), (60.0, y[2]), (752.0, y[2]), (752.0, 550.0), (60.0, 550.0), (60.0, 489.0), (690.0, 489.0), (690.0, 428.0), (90.0, 428.0)], 30.0);
            (p, Mount::Fixed(pos2(400.0, 300.0)))
        }
        // ----- third levels -----
        Shape::Rock => {
            let a0 = r.range(0.0, TAU);
            let o: Vec<(f32, f32)> = (0..9)
                .map(|i| {
                    let a = a0 + (i as f32 + r.range(-0.25, 0.25)) / 9.0 * TAU;
                    let q = round(MID, vec2(372.0, 270.0) * r.range(0.78, 1.0), a);
                    (q.x, q.y)
                })
                .collect();
            (shrink(&o, 26.0, MID, r.range(0.44, 0.5), r.range(1.9, 2.2), from), Mount::Fixed(MID))
        }
        Shape::Bastion => {
            let (dx, dy) = (r.range(110.0, 150.0), r.range(62.0, 72.0));
            let o = [(34.0, 34.0), (400.0, 48.0 + dy), (766.0, 34.0), (748.0 - dx, 300.0), (766.0, 566.0), (400.0, 552.0 - dy), (34.0, 566.0), (52.0 + dx, 300.0)];
            (shrink(&o, 110.0, MID, 0.5, r.range(1.65, 1.85), from), Mount::Fixed(MID))
        }
        Shape::Burst => {
            let c = pos2(400.0, 318.0);
            let o: Vec<(f32, f32)> = (0..10).map(|i| round(c, vec2(395.0, 300.0) * if i % 2 == 0 { 1.0 } else { 0.6 }, -PI / 2.0 + i as f32 * PI / 5.0)).map(|q| (q.x, q.y)).collect();
            (shrink(&o, 55.0, c, r.range(0.5, 0.54), r.range(1.6, 1.85), from), Mount::Fixed(c))
        }
        Shape::Petals => {
            let (k, amp, t, a0) = (6.0, r.range(0.12, 0.15), r.range(1.7, 1.95), from * TAU);
            let p = span(0.0, 1.0, 900)
                .map(|u| {
                    let a = a0 + u * t * TAU;
                    round(MID, mix(vec2(352.0, 254.0), vec2(190.0, 130.0), u) / (1.0 + amp) * (1.0 + amp * (k * a).cos()), a)
                })
                .collect();
            (p, Mount::Fixed(MID))
        }
        Shape::Rays => {
            let n = 14;
            let a0 = r.range(0.0, TAU);
            let mut o = vec![];
            for i in 0..n {
                let a = a0 + i as f32 * TAU / n as f32;
                let (out, inn) = (round(MID, vec2(362.0, 262.0), a), round(MID, vec2(158.0, 118.0), a));
                let two = if i % 2 == 0 { [out, inn] } else { [inn, out] };
                o.extend(two.map(|q| (q.x, q.y)));
            }
            (route(&o, 32.0), Mount::Fixed(MID))
        }
        // ----- fourth levels -----
        Shape::Wreath => {
            let (a0, w) = (from * TAU, r.range(56.0, 64.0));
            let p = span(a0, a0 + 2.0 * TAU * r.range(0.93, 0.96), 1400).map(|a| round(MID, vec2(262.0, 184.0) + vec2(1.2, 1.0) * w * (3.5 * (a - a0) + 1.0).sin(), a)).collect();
            (p, Mount::Fixed(MID))
        }
        Shape::Broadside => {
            let c = pos2(84.0, 300.0);
            let lanes = span(0.0, 1.0, 3).map(|t| span(-PI / 2.0, PI / 2.0, 90).map(|a| round(c, mix(vec2(664.0, 252.0), vec2(200.0, 98.0), t), a)).collect());
            (lace(lanes.collect()), Mount::Fixed(c))
        }
        Shape::Cog => {
            let d = r.range(120.0, 145.0);
            let (a, b) = (52.0 + d, 548.0 - d);
            let p = [
                (112.0, 50.0), (185.0, 50.0), (185.0, a), (255.0, a), (255.0, 50.0), (545.0, 50.0), (545.0, a), (615.0, a), (615.0, 50.0), (750.0, 50.0),
                (750.0, 265.0), (575.0, 265.0), (575.0, 335.0), (750.0, 335.0), (750.0, 550.0), (615.0, 550.0), (615.0, b), (545.0, b), (545.0, 550.0),
                (255.0, 550.0), (255.0, b), (185.0, b), (185.0, 550.0), (50.0, 550.0), (50.0, 335.0), (225.0, 335.0), (225.0, 265.0), (50.0, 265.0), (50.0, 180.0),
            ];
            (route(&p, 34.0), Mount::Fixed(MID))
        }
        Shape::Horseshoe => {
            let c = pos2(400.0, r.range(205.0, 235.0));
            let lanes = [(350.0, 550.0), (250.0, 456.0), (150.0, 362.0)].map(|(x, y)| route(&[(400.0 - x, 92.0), (400.0 - x, y), (400.0 + x, y), (400.0 + x, 92.0)], 110.0));
            (lace(lanes.into()), Mount::Fixed(c))
        }
        Shape::Waves => {
            let c = pos2(105.0, 490.0);
            let k = r.range(2.6, 3.2);
            let lanes = span(0.0, 1.0, 3).map(|t| {
                let m = mix(vec2(640.0, 432.0), vec2(222.0, 182.0), t);
                span(-PI / 2.0, 0.0, 90).map(|a| round(c, m + Vec2::splat(17.0 * (a * 2.0 * k).sin() * (a * 2.0).sin().abs().sqrt()), a)).collect()
            });
            (lace(lanes.collect()), Mount::Fixed(c))
        }
        // ----- fifth levels -----
        Shape::Chevron => {
            let dip = r.range(85.0, 110.0);
            let lanes = (0..4).map(|i| 52.0 + i as f32 * 82.0).map(|y| route(&[(95.0, y), (400.0, y + dip), (705.0, y)], 70.0));
            (lace(lanes.collect()), rail)
        }
        Shape::Fingers => {
            let n = 8;
            let sep = 670.0 / (n - 1) as f32;
            let lanes = (0..n).map(|i| vec![pos2(65.0 + i as f32 * sep, 95.0), pos2(65.0 + i as f32 * sep, r.range(385.0, 415.0))]);
            (lace(lanes.collect()), rail)
        }
        Shape::Zigzag => {
            let amp = r.range(84.0, 96.0);
            let lanes = (0..4).map(|i| saw(90.0, 710.0, 50.0 + i as f32 * 86.0, amp, 3, 34.0));
            (lace(lanes.collect()), rail)
        }
        Shape::Funnel => {
            let lanes = span(0.0, 1.0, 5).map(|t| {
                let (x, y) = (312.0 - 232.0 * t, 52.0 + 340.0 * t);
                vec![pos2(400.0 - x, y), pos2(400.0 + x, y)]
            });
            (lace(lanes.collect()), rail)
        }
        Shape::Maze => {
            // from the middle outwards, so the front of the chain ends up nearest the cannon
            let p = [
                (290.0, 245.0), (620.0, 245.0), (620.0, 180.0), (180.0, 180.0), (180.0, 310.0), (685.0, 310.0), (685.0, 115.0), (115.0, 115.0),
                (115.0, 375.0), (750.0, 375.0), (750.0, 50.0), (50.0, 50.0), (50.0, 440.0), (750.0, 440.0),
            ];
            (route(&p, 31.0), rail)
        }
        // ----- sixth levels -----
        Shape::Fan => {
            let c = pos2(95.0, 505.0);
            let mut o = vec![];
            for (i, a) in span(0.02, PI / 2.0 - 0.02, 5).enumerate() {
                let d = vec2(a.cos(), -a.sin());
                let far = (655.0 / a.cos().max(0.01)).min(455.0 / a.sin().max(0.01)).min(630.0);
                let two = if i % 2 == 0 { [c + d * far, c + d * 180.0] } else { [c + d * 180.0, c + d * far] };
                o.extend(two.map(|q| (q.x, q.y)));
            }
            (route(&o, 46.0), Mount::Fixed(c))
        }
        Shape::Notch => {
            let p = [
                (50.0, 60.0), (590.0, 60.0), (590.0, 220.0), (750.0, 220.0), (750.0, 545.0), (210.0, 545.0), (210.0, 380.0), (50.0, 380.0), (50.0, 130.0),
                (520.0, 130.0), (520.0, 290.0), (680.0, 290.0), (680.0, 475.0), (280.0, 475.0), (280.0, 310.0), (120.0, 310.0), (120.0, 200.0), (450.0, 200.0), (450.0, 360.0), (600.0, 360.0),
            ];
            (route(&p, 34.0), Mount::Twin(pos2(100.0, 480.0), pos2(700.0, 120.0)))
        }
        Shape::Diagonal => {
            let c = pos2(100.0, 500.0);
            let (x0, x1, y0, y1) = (54.0, 746.0, 52.0, 546.0);
            let mut o = vec![];
            for (i, s) in span(1.42, 0.5, 5).enumerate() {
                // where the line across the corner meets the edges of the field
                let (w, h) = ((x1 - x0) * s, (y1 - y0) * s);
                let top = if s > 1.0 { (x0 + w * (1.0 - 1.0 / s), y0) } else { (x0, y1 - h) };
                let low = if s > 1.0 { (x1, y1 - h * (1.0 - 1.0 / s)) } else { (x0 + w, y1) };
                o.extend(if i % 2 == 0 { [top, low] } else { [low, top] });
            }
            (route(&o, 63.0), Mount::Fixed(c))
        }
        Shape::Steps => {
            let lanes = (0..5).rev().map(|i| (i as f32 * 98.0, i as f32 * 60.0)).map(|(x, y)| {
                route(&[(88.0, 298.0 - y), (130.0 + x, 298.0 - y), (130.0 + x, 368.0 - y), (205.0 + x, 368.0 - y), (205.0 + x, 438.0 - y), (290.0 + x, 438.0 - y), (290.0 + x, 522.0)], 34.0)
            });
            (lace(lanes.collect()), Mount::Fixed(pos2(100.0, 500.0)))
        }
        Shape::Wall => {
            let (k, ph) = (r.range(1.2, 1.6), r.range(0.0, TAU));
            let lanes = span(715.0, 205.0, 6).map(|x| span(0.0, 1.0, 40).map(|u| pos2(x + 17.0 * (u * k * TAU + ph).sin(), 80.0 + 398.0 * u)).collect());
            (lace(lanes.collect()), Mount::Column { x: 66.0, y0: 60.0, y1: 556.0 })
        }
        // ----- seventh levels -----
        Shape::Stack => {
            let p = [
                (50.0, 50.0), (750.0, 50.0), (750.0, 550.0), (50.0, 550.0), (50.0, 120.0), (245.0, 120.0), (245.0, 300.0), (555.0, 300.0), (555.0, 480.0), (680.0, 480.0), (680.0, 120.0), (530.0, 120.0), (530.0, 222.0),
            ];
            (route(&p, 44.0), Mount::Twin(pos2(390.0, 175.0), pos2(400.0, 425.0)))
        }
        Shape::Between => {
            let lanes = span(190.0, 610.0, 6).map(|x| vec![pos2(x, 90.0), pos2(x, 510.0)]);
            (lace(lanes.collect()), Mount::Twin(pos2(85.0, 300.0), pos2(715.0, 300.0)))
        }
        Shape::Mirror => {
            let end = r.range(380.0, 470.0);
            let a = route(&[(342.0, 50.0), (45.0, 50.0), (45.0, 550.0), (365.0, 550.0), (365.0, 120.0), (112.0, 120.0), (112.0, end)], 44.0);
            let b: Vec<Pos2> = a.iter().map(|q| pos2(W - q.x, q.y)).collect();
            return (vec![smooth(&a, 8.0, 1), smooth(&b, 8.0, 1)], Mount::Twin(pos2(232.0, 310.0), pos2(568.0, 310.0)));
        }
        Shape::Peanut => {
            let o = [(48.0, 140.0), (150.0, 46.0), (290.0, 46.0), (400.0, 128.0), (510.0, 46.0), (650.0, 46.0), (752.0, 140.0), (752.0, 460.0), (650.0, 554.0), (510.0, 554.0), (400.0, 472.0), (290.0, 554.0), (150.0, 554.0), (48.0, 460.0)];
            let i = [(128.0, 205.0), (172.0, 150.0), (275.0, 150.0), (400.0, 212.0), (525.0, 150.0), (628.0, 150.0), (672.0, 205.0), (672.0, 395.0), (628.0, 450.0), (525.0, 450.0), (400.0, 388.0), (275.0, 450.0), (172.0, 450.0), (128.0, 395.0)];
            (wind(&ring(&o, 60.0), &ring(&i, 60.0), r.range(1.55, 1.7), from), Mount::Twin(pos2(220.0, 300.0), pos2(580.0, 300.0)))
        }
        Shape::Eight => {
            // once round the outside, then a figure of eight about the two stands
            let (a, b) = (r.range(288.0, 300.0), r.range(132.0, 144.0));
            let mut p: Vec<Pos2> = span(PI + r.range(1.15, 1.4), 3.0 * PI, 300)
                .map(|q| {
                    let k = ((q - 3.0 * PI + 0.85) / 0.85).clamp(0.0, 1.0);
                    round(MID, vec2(352.0 + (a - 352.0) * k * k * (3.0 - 2.0 * k), 254.0), q)
                })
                .collect();
            p.extend(span(0.02, TAU - 1.0, 500).map(|t| MID + vec2(-a * t.cos(), -b * (2.0 * t).sin())));
            (p, Mount::Twin(pos2(195.0, 300.0), pos2(605.0, 300.0)))
        }
        // ----- ninth levels: two tracks at once -----
        Shape::SplitRows => {
            let a = lace((0..6).map(|i| 55.0 + i as f32 * 67.0).map(|y| vec![pos2(84.0, y), pos2(332.0, y)]).collect());
            let b: Vec<Pos2> = a.iter().map(|q| pos2(W - q.x, q.y)).collect();
            return (vec![smooth(&a, 6.0, 1), smooth(&b, 6.0, 1)], rail);
        }
        Shape::Halves => {
            let amp = r.range(20.0, 30.0);
            let a = lace((0..3).map(|i| saw(88.0, 712.0, 46.0 + i as f32 * 62.0, amp, 4, 30.0)).collect());
            let b: Vec<Pos2> = a.iter().map(|q| pos2(W - q.x, H - q.y)).collect();
            return (vec![smooth(&a, 8.0, 1), smooth(&b, 8.0, 1)], Mount::Fixed(MID));
        }
        Shape::HalfRings => {
            let c = pos2(466.0, 300.0);
            let a = lace(span(0.0, 1.0, 2).map(|t| span(-PI / 2.0, PI / 2.0, 70).map(|a| round(c, mix(vec2(284.0, 252.0), vec2(100.0, 108.0), t), a)).collect()).collect());
            let b: Vec<Pos2> = a.iter().map(|q| pos2(W - q.x, H - q.y)).collect();
            return (vec![smooth(&a, 8.0, 1), smooth(&b, 8.0, 1)], Mount::Fixed(MID));
        }
        Shape::Flares => {
            let l = r.range(68.0, 76.0);
            let mut a = vec![pos2(54.0, 40.0)];
            a.extend(span(0.0, 1.0, 240).map(|u| pos2(54.0 + l - l * (u * 3.0 * TAU).cos(), 72.0 + 420.0 * u + l * (u * 3.0 * TAU).sin())));
            a.push(pos2(54.0, 522.0));
            let b: Vec<Pos2> = a.iter().map(|q| pos2(W - q.x, 562.0 - q.y)).collect();
            return (vec![smooth(&a, 8.0, 1), smooth(&b, 8.0, 1)], Mount::Column { x: 400.0, y0: 80.0, y1: 558.0 });
        }
        // ----- last levels -----
        Shape::Drop => {
            let c = pos2(312.0, 300.0);
            let mut o: Vec<(f32, f32)> = span(1.1, TAU - 1.1, 12).map(|a| round(pos2(304.0, 300.0), Vec2::splat(256.0), a)).map(|q| (q.x, q.y)).collect();
            o.push((800.0, 300.0));
            (shrink(&o, 50.0, c, 0.43, r.range(2.4, 2.7), from), Mount::Fixed(c))
        }
        Shape::Box => {
            let o = ring(&[(50.0, 50.0), (750.0, 50.0), (750.0, 550.0), (50.0, 550.0)], 36.0);
            let i = ring(&[(245.0, 198.0), (555.0, 198.0), (555.0, 402.0), (245.0, 402.0)], 36.0);
            (wind(&o, &i, r.range(2.1, 2.4), from), Mount::Fixed(MID))
        }
        Shape::Diamond => (shrink(&[(400.0, 14.0), (792.0, 300.0), (400.0, 586.0), (8.0, 300.0)], 60.0, MID, 0.45, r.range(2.1, 2.35), from), Mount::Fixed(MID)),
        Shape::Heart => {
            let c = pos2(400.0, 305.0);
            let o = [(400.0, 122.0), (290.0, 38.0), (150.0, 38.0), (44.0, 140.0), (44.0, 285.0), (400.0, 600.0), (756.0, 285.0), (756.0, 140.0), (650.0, 38.0), (510.0, 38.0)];
            (shrink(&o, 60.0, c, 0.5, r.range(1.75, 1.9), from), Mount::Fixed(c))
        }
        Shape::Zero => {
            let (a0, t) = (from * TAU, r.range(2.0, 2.2));
            (span(0.0, 1.0, 800).map(|u| round(MID, mix(vec2(232.0, 256.0), vec2(98.0, 150.0), u), a0 + u * t * TAU)).collect(), Mount::Fixed(MID))
        }
        Shape::Disk => {
            // round the hole, then along the bright disc that cuts across it
            let (big, flat) = (r.range(238.0, 250.0), vec2(354.0, r.range(104.0, 112.0)));
            let start = r.range(0.95, 1.15);
            let p = span(start, 2.0 * TAU - r.range(0.95, 1.15), 900)
                .map(|a| {
                    let k = ((a - 1.5 * PI) / (PI / 2.0)).clamp(0.0, 1.0);
                    let m = if a < TAU { vec2(big + (flat.x - big) * k * k * (3.0 - 2.0 * k), big) } else { flat };
                    round(MID, m, a)
                })
                .collect();
            (p, Mount::Fixed(MID))
        }
        _ => (flat(&[]), rail),
    };
    (vec![smooth(&p, 8.0, 2)], mount)
}
