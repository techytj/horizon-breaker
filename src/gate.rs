// The entry gate: a "white hole" — the black hole's opposite — where marbles are
// born. A cool nebula swirls outward behind a newborn star, ripples spread from
// the core, and sparks stream out past an ember rim that matches the rails.
use crate::tex::{fbm, render, tex_from};
use macroquad::prelude::*;
use std::f32::consts::TAU;

pub struct GateTex {
    /// Outward-spiralling nebula filling the portal.
    pub neb: Texture2D,
    /// Fine radial corona rays around the portal.
    pub corona: Texture2D,
    /// Sealed gate: a snowflake of ice frozen over the portal.
    pub ice: Texture2D,
    /// Frost that creeps in from the rim as the gate freezes.
    pub frost: Texture2D,
}

/// Ember colours shared with the rails.
pub const EMBER_DARK: Color = Color::new(0.85, 0.32, 0.10, 1.0);
pub const EMBER_LIGHT: Color = Color::new(1.0, 0.72, 0.38, 1.0);
/// The lane bed colour, used for the rim's bed so it reads as part of the track.
const BED: Color = Color::new(20.0 / 255.0, 18.0 / 255.0, 30.0 / 255.0, 1.0);

/// Cold ramp: white core, through ice-blue and violet, to deep magenta dust.
fn cold(t: f32) -> Vec3 {
    let stops = [
        (0.00, vec3(1.00, 1.00, 1.00)),
        (0.15, vec3(0.70, 0.90, 1.00)),
        (0.40, vec3(0.35, 0.55, 1.00)),
        (0.70, vec3(0.45, 0.25, 0.85)),
        (1.00, vec3(0.35, 0.08, 0.45)),
    ];
    let t = t.clamp(0.0, 1.0);
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if t <= b {
            return ca.lerp(cb, (t - a) / (b - a));
        }
    }
    stops[stops.len() - 1].1
}


/// Ice block texture half-size and how long the gate takes to freeze, in gate units / s.
const ICE_HALF: f32 = 46.0;
const FREEZE_TIME: f32 = 0.9;

fn hash2(x: f32, y: f32) -> f32 {
    ((x * 127.1 + y * 311.7).sin() * 43758.545).fract().abs()
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Signed distance to the snowflake's outline (negative inside), texture units: six
/// tapered arms, each with three pairs of side branches at 60 degrees, round a hexagonal
/// plate. Also returns the folded point, so shading can follow each arm.
fn flake(x: f32, y: f32) -> (f32, Vec2) {
    use std::f32::consts::PI;
    let r = (x * x + y * y).sqrt();
    let mut a = y.atan2(x).rem_euclid(PI / 3.0);
    if a > PI / 6.0 {
        a = PI / 3.0 - a;
    }
    let p = vec2(r * a.cos(), r * a.sin());
    let seg = |a: Vec2, b: Vec2, w0: f32, w1: f32| {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        (p - (a + ab * t)).length() - (w0 + (w1 - w0) * t)
    };
    // main arm, tapering to a point
    let mut d = seg(Vec2::ZERO, vec2(0.95, 0.0), 0.11, 0.02);
    let dir = vec2(0.5, 0.866);
    for (x0, len, w) in [(0.4, 0.3, 0.07), (0.62, 0.23, 0.06), (0.8, 0.13, 0.045)] {
        d = d.min(seg(vec2(x0, 0.0), vec2(x0, 0.0) + dir * len, w, 0.018));
    }
    // hexagonal centre plate (corners on the arms)
    d = d.min(r * (PI / 6.0 - a).cos() - 0.3);
    (d, p)
}

/// Height of the flake's surface: bevelled edges, a crest down each arm and branch, and
/// an engraved inner hexagon on the plate.
fn flake_height(x: f32, y: f32) -> f32 {
    use std::f32::consts::PI;
    let (d, p) = flake(x, y);
    if d > 0.0 {
        return 0.0;
    }
    let mut h = smooth(0.0, 0.05, -d);
    let crest = (1.0 - smooth(0.0, 0.03, p.y)) * smooth(0.12, 0.25, p.x);
    h += 0.35 * crest;
    let r = p.length();
    let a = p.y.atan2(p.x);
    let hex = r * (PI / 6.0 - a).cos();
    h -= 0.3 * (1.0 - smooth(0.0, 0.012, (hex - 0.18).abs()));
    h
}

/// A snowflake of clear ice: translucent blue body, frosted white at its edges, crested
/// arms that catch the top-left light, a few fine cracks and a dusting of rime.
fn make_ice() -> Image {
    let light = Vec3::new(-0.45, -0.6, 0.66).normalize();
    let half = (light + Vec3::Z).normalize();
    render(256, move |x, y| {
        let (d, p) = flake(x, y);
        if d > 0.0 {
            return Vec4::ZERO;
        }
        let inset = -d;
        let e = 1.5 / 256.0;
        let hx = (flake_height(x + e, y) - flake_height(x - e, y)) / (2.0 * e);
        let hy = (flake_height(x, y + e) - flake_height(x, y - e)) / (2.0 * e);
        let n = Vec3::new(-hx * 0.05, -hy * 0.05, 1.0).normalize();
        let diff = n.dot(light).max(0.0);
        let spec = n.dot(half).max(0.0).powf(50.0);
        // thin at the middle of each arm, milky where the edges bevel away
        let edge = 1.0 - smooth(0.0, 0.035, inset);
        let crest = (1.0 - smooth(0.0, 0.025, p.y)) * smooth(0.12, 0.25, p.x);
        let deep = Vec3::new(0.36, 0.64, 0.82);
        let pale = Vec3::new(0.86, 0.95, 1.0);
        let thick = (0.35 + 0.65 * edge + 0.5 * crest + 0.15 * fbm(x * 6.0, y * 6.0, 542)).min(1.0);
        let mut col = deep.lerp(pale, thick) * (0.62 + 0.5 * diff);
        let c1 = (fbm(x * 4.0 + 1.0, y * 4.0, 543) - 0.5).abs();
        let crack = (1.0 - smooth(0.0, 0.01, c1)) * (1.0 - edge);
        col = col.lerp(Vec3::new(0.95, 1.0, 1.0), crack * 0.5);
        let rime = smooth(0.5, 0.78, fbm(x * 10.0, y * 10.0, 545)) * (0.3 + 0.7 * edge);
        col = col.lerp(Vec3::new(0.95, 0.98, 1.0), rime * 0.6);
        col += Vec3::new(0.9, 0.97, 1.0) * spec;
        let a = (0.58 + 0.32 * thick + 0.25 * rime + spec * 0.4).min(0.97);
        let lip = 0.72 + 0.28 * smooth(0.0, 0.01, inset);
        let c = col * lip;
        Vec4::new(c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), a)
    })
}

/// Frost creeping inward: feathery crystal growth thickest at the rim, a ring with a
/// clear centre (it is drawn shrinking in as the gate freezes).
fn make_frost() -> Image {
    render(256, |x, y| {
        let r = (x * x + y * y).sqrt();
        if r > 1.0 {
            return Vec4::ZERO;
        }
        // branching crystal veins: ridged noise on warped coordinates
        let wx = x + 0.25 * fbm(x * 3.0, y * 3.0, 554);
        let wy = y + 0.25 * fbm(x * 3.0 + 8.0, y * 3.0, 555);
        let ridge = |f: f32, seed: i32| (1.0 - (2.0 * fbm(wx * f, wy * f, seed) - 1.0).abs()).powf(7.0);
        let veins = (ridge(5.0, 551) + 0.6 * ridge(11.0, 552)).min(1.0);
        // thickest at the rim, reaching unevenly inward
        let th = y.atan2(x);
        let reach = 0.3 + 0.35 * fbm(th.cos() * 3.0 + 2.0, th.sin() * 3.0, 553);
        let body = smooth(1.0 - reach, 0.97, r) * (1.0 - smooth(0.97, 1.0, r));
        let dust = smooth(0.55, 0.8, fbm(x * 20.0, y * 20.0, 556)) * 0.35;
        let i = (body * (0.18 + 0.82 * veins + dust)).min(1.0);
        Vec4::new(0.9, 0.97, 1.0, i)
    })
}

pub fn make_gate() -> GateTex {
    let neb = render(256, |x, y| {
        let r = (x * x + y * y).sqrt();
        if r > 1.0 {
            return Vec4::ZERO;
        }
        // opposite winding to the black hole: gas unwinds outward
        let sw = y.atan2(x) - 2.2 * (r + 0.05).ln();
        let (sx, sy) = (r * sw.cos(), r * sw.sin());
        let cloud = fbm(sx * 4.0 + 3.0, sy * 4.0, 501);
        let fine = fbm(sx * 12.0, sy * 12.0 + 9.0, 502);
        // dark dust lanes cut through the glow
        let lanes = (1.0 - ((fbm(sx * 6.0, sy * 6.0, 503) - 0.5) * 9.0).abs()).clamp(0.0, 1.0).powf(3.0);
        let arms = (0.5 + 0.5 * (3.0 * sw + 4.0 * cloud).sin()).powf(1.4);
        let i = (0.35 + 0.65 * arms) * (0.5 + cloud) * (0.8 + 0.4 * fine) * (1.0 - 0.6 * lanes);
        let col = cold(r * 0.9 + 0.25 * (1.0 - cloud)) * (0.55 + 0.7 * i);
        // bright knots of new stars
        let knot = ((fine - 0.68) * 12.0).clamp(0.0, 1.0) * (1.0 - r);
        let col = col.lerp(Vec3::ONE, knot * 0.8);
        let a = (0.55 + 0.45 * i).clamp(0.0, 1.0) * (1.0 - r.powf(6.0));
        Vec4::new(col.x.min(1.0), col.y.min(1.0), col.z.min(1.0), a)
    });
    let corona = render(256, |x, y| {
        let r = (x * x + y * y).sqrt();
        if r > 1.0 || r < 0.05 {
            return Vec4::ZERO;
        }
        let th = y.atan2(x);
        // many fine rays of uneven length, seamless around the circle
        let ray = fbm(th.cos() * 9.0 + 4.0, th.sin() * 9.0, 511);
        let ray2 = fbm(th.cos() * 25.0, th.sin() * 25.0 - 3.0, 512);
        let len = 0.35 + 0.65 * ray;
        let fall = ((len - r) / len).clamp(0.0, 1.0).powf(1.8);
        let streak = (0.4 + 0.6 * ray2).powf(2.0);
        let a = fall * streak * 0.9;
        let col = cold(0.1 + 0.5 * r);
        Vec4::new(col.x, col.y, col.z, a)
    });
    GateTex { neb: tex_from(&neb), corona: tex_from(&corona), ice: tex_from(&make_ice()), frost: tex_from(&make_frost()) }
}

fn spin(t: &Texture2D, p: Vec2, size: f32, rot: f32, c: Color) {
    draw_texture_ex(t, p.x - size / 2.0, p.y - size / 2.0, c, DrawTextureParams { dest_size: Some(vec2(size, size)), rotation: rot, ..Default::default() });
}

fn dot(glow: &Texture2D, q: Vec2, size: f32, c: Color) {
    draw_texture_ex(glow, q.x - size / 2.0, q.y - size / 2.0, c, DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
}

/// Draw the gate centred on `p` (screen px) at view scale `sc`.
pub fn draw_gate(gt: &GateTex, glow: &Texture2D, p: Vec2, sc: f32, time: f32) {
    // cool halo and slowly turning corona
    dot(glow, p, 210.0 * sc, Color::new(0.45, 0.55, 1.0, 0.5));
    dot(glow, p, 110.0 * sc, Color::new(0.6, 0.45, 1.0, 0.45));
    spin(&gt.corona, p, 190.0 * sc, time * 0.05, Color::new(1.0, 1.0, 1.0, 0.9));
    spin(&gt.corona, p, 140.0 * sc, -time * 0.08 + 1.3, Color::new(0.85, 0.8, 1.0, 0.7));

    // rim shadow and bed
    draw_circle(p.x + 3.0 * sc, p.y + 5.0 * sc, 35.0 * sc, Color::new(0.0, 0.0, 0.0, 0.35));
    draw_circle(p.x, p.y, 34.0 * sc, BED);

    // portal: deep space, then the nebula turning outward
    draw_circle(p.x, p.y, 25.0 * sc, Color::new(0.02, 0.02, 0.06, 1.0));
    spin(&gt.neb, p, 50.0 * sc, time * 0.35, WHITE);
    spin(&gt.neb, p, 36.0 * sc, time * 0.8 + 2.0, Color::new(1.0, 1.0, 1.0, 0.55));

    // ripples spreading out from the core
    for k in 0..5 {
        let f = (time * 0.35 + k as f32 / 5.0).fract();
        let r = 4.0 + 21.0 * f;
        let a = 0.55 * (1.0 - f) * (f * 6.0).min(1.0);
        draw_circle_lines(p.x, p.y, r * sc, 1.1 * sc, Color::new(0.75, 0.9, 1.0, a));
    }

    // newborn star with diffraction spikes
    let beat = 1.0 + 0.12 * (time * 2.4).sin();
    dot(glow, p, 34.0 * sc * beat, Color::new(0.7, 0.85, 1.0, 0.9));
    dot(glow, p, 14.0 * sc * beat, WHITE);
    for (k, len) in [(0, 15.0), (1, 15.0), (2, 8.0), (3, 8.0)] {
        let a = k as f32 * TAU / 8.0 * 2.0 + if k >= 2 { TAU / 8.0 } else { 0.0 };
        let d = vec2(a.cos(), a.sin()) * len * beat * sc;
        let c = Color::new(0.85, 0.93, 1.0, if k >= 2 { 0.45 } else { 0.8 });
        draw_line(p.x - d.x, p.y - d.y, p.x + d.x, p.y + d.y, 1.0 * sc, c);
    }
    draw_circle(p.x, p.y, 2.6 * sc, WHITE);

    // ember rim, two-tone like the rails, on both edges of the bed
    draw_circle_lines(p.x, p.y, 32.7 * sc, 2.6 * sc, EMBER_DARK);
    draw_circle_lines(p.x, p.y, 30.2 * sc, 2.6 * sc, EMBER_LIGHT);
    draw_circle_lines(p.x, p.y, 26.4 * sc, 1.6 * sc, EMBER_LIGHT);
    draw_circle_lines(p.x, p.y, 24.8 * sc, 1.6 * sc, EMBER_DARK);

    // beacons set into the rim, lighting in a chasing sequence
    let n = 9;
    for k in 0..n {
        let a = time * 0.15 + k as f32 * TAU / n as f32;
        let u = vec2(a.cos(), a.sin());
        let q = p + u * 28.4 * sc;
        let lit = (1.0 - ((time * 1.4 - k as f32 / n as f32 * 3.0).rem_euclid(3.0) - 0.0).min(1.0)).max(0.0);
        let s = 2.1 * sc;
        let t = vec2(-u.y, u.x);
        // small diamond facing outward
        let (a1, a2, b1, b2) = (q + u * s * 1.4, q - u * s * 1.4, q + t * s, q - t * s);
        dot(glow, q, (9.0 + 9.0 * lit) * sc, Color::new(0.55, 0.8, 1.0, 0.5 + 0.5 * lit));
        draw_triangle(a1, b1, b2, EMBER_LIGHT);
        draw_triangle(a2, b1, b2, EMBER_LIGHT);
        draw_circle(q.x, q.y, 0.9 * sc, Color::new(0.85, 0.95, 1.0, 0.4 + 0.6 * lit));
    }

    // sparks streaming out of the portal and drifting off into space
    for k in 0..16 {
        let ph = (time * (0.16 + 0.02 * (k % 4) as f32) + k as f32 * 0.6180339).fract();
        for j in 0..3 {
            let ph = ph - j as f32 * 0.012;
            if ph < 0.0 {
                break;
            }
            let r = 6.0 + 58.0 * ph.powf(1.3);
            let a = k as f32 * TAU / 16.0 + ph * 2.5 + time * 0.1;
            let q = p + vec2(a.cos(), a.sin()) * r * sc;
            let fade = (ph * 6.0).min(1.0) * (1.0 - ph) * (1.0 - j as f32 * 0.3);
            let c = cold(0.05 + 0.6 * ph);
            let s = (12.0 - 4.0 * ph) * sc;
            dot(glow, q, s, Color::new(c.x, c.y, c.z, fade));
            if j == 0 {
                draw_circle(q.x, q.y, (1.3 - 0.5 * ph) * sc, Color::new(0.9, 0.97, 1.0, fade));
            }
        }
    }
}

/// The gate frozen over, `t` seconds after it sealed: frost creeps in from the rim with
/// a cold glow, the block of ice sets with a crack of light and a spray of ice chips,
/// then the light inside dims to a cold glimmer while glints twinkle on its facets.
pub fn draw_ice(gt: &GateTex, glow: &Texture2D, p: Vec2, sc: f32, time: f32, t: f32) {
    let cold = |r: f32, g: f32, b: f32, a: f32| Color::new(r, g, b, a);
    let k = (t / FREEZE_TIME).clamp(0.0, 1.0);
    let set = smooth(0.45, 1.0, k); // the block itself
    let size = 2.0 * ICE_HALF * sc;

    // icy mist around the gate
    dot(glow, p, 150.0 * sc, cold(0.55, 0.8, 1.0, 0.28 * k));
    // frost: grows from beyond the rim inwards, then stays as a rime halo
    let fs = (1.3 - 0.3 * smooth(0.0, 0.8, k)) * ICE_HALF * sc;
    spin(&gt.frost, p, 2.0 * fs, 0.4, Color::new(1.0, 1.0, 1.0, 0.85 * smooth(0.0, 0.35, k) * (1.0 - 0.6 * set)));

    if set > 0.0 {
        // the block, with its shadow; it settles in from slightly larger
        let grow = 1.0 + 0.08 * (1.0 - set);
        // the portal under a frozen sheet: milky ice with a cold sheen
        draw_circle(p.x, p.y, 35.0 * sc, Color::new(0.45, 0.68, 0.88, 0.66 * set));
        spin(&gt.frost, p, 72.0 * sc, 1.3, Color::new(1.0, 1.0, 1.0, 0.75 * set));
        draw_circle_lines(p.x, p.y, 35.0 * sc, 1.6 * sc, Color::new(0.9, 0.97, 1.0, 0.7 * set));
        // a slow turn, as a falling flake would; the shadow follows its shape
        let rot = 0.12 * (time * 0.25).sin() + (1.0 - set) * 0.6;
        spin(&gt.ice, p + vec2(4.0, 6.0) * sc, size * grow, rot, Color::new(0.0, 0.0, 0.0, 0.35 * set));
        spin(&gt.ice, p, size * grow, rot, Color::new(1.0, 1.0, 1.0, set));
        // the white hole still glows faintly through the ice
        let beat = 0.8 + 0.2 * (time * 1.3).sin();
        dot(glow, p, 46.0 * sc * beat, cold(0.6, 0.85, 1.0, 0.28 * set));
        // a slow gleam sliding across the surface
        let ph = (time * 0.18).fract();
        if ph < 0.35 {
            let g = ph / 0.35;
            let a = (g * std::f32::consts::PI).sin();
            let c = p + vec2(-1.0 + 2.0 * g, -1.0 + 2.0 * g) * 22.0 * sc;
            let d = vec2(0.7071, -0.7071);
            for w in [-1.0f32, 0.0, 1.0] {
                let q = c + vec2(0.7071, 0.7071) * w * 3.0 * sc;
                let l = (26.0 - 6.0 * w.abs()) * sc * (1.0 - (g * 2.0 - 1.0).abs() * 0.4);
                draw_line(q.x - d.x * l, q.y - d.y * l, q.x + d.x * l, q.y + d.y * l, 2.2 * sc, Color::new(1.0, 1.0, 1.0, 0.13 * a * set * (1.0 - 0.5 * w.abs())));
            }
        }
        // glints twinkling on facet corners
        for i in 0..7 {
            let a = i as f32 * 2.399 + 0.9;
            let rr = (10.0 + 24.0 * hash2(i as f32, 21.0)) * sc;
            let q = p + vec2(a.cos(), a.sin()) * rr;
            let tw = ((time * (0.7 + 0.4 * hash2(i as f32, 5.0)) + hash2(i as f32, 9.0)).fract() * TAU).sin().max(0.0).powf(14.0);
            if tw > 0.02 {
                let l = 7.0 * sc * tw;
                dot(glow, q, 14.0 * sc * tw, cold(0.8, 0.95, 1.0, 0.8 * tw * set));
                draw_line(q.x - l, q.y, q.x + l, q.y, 1.1 * sc, Color::new(1.0, 1.0, 1.0, tw * set));
                draw_line(q.x, q.y - l, q.x, q.y + l, 1.1 * sc, Color::new(1.0, 1.0, 1.0, tw * set));
            }
        }
    }

    // the moment it sets: a flash of cold light and a spray of ice chips
    let f = ((t - FREEZE_TIME * 0.55) / 0.7).clamp(0.0, 1.0);
    if f > 0.0 && f < 1.0 {
        let fade = (1.0 - f).powf(1.5);
        dot(glow, p, 160.0 * sc * (0.7 + 0.3 * f), cold(0.8, 0.95, 1.0, 0.7 * fade));
        draw_circle_lines(p.x, p.y, (40.0 + 30.0 * f) * sc, 2.0 * sc * fade + 0.4, cold(0.85, 0.96, 1.0, 0.7 * fade));
        for i in 0..14 {
            let a = i as f32 / 14.0 * TAU + hash2(i as f32, 2.0) * 0.4;
            let dir = vec2(a.cos(), a.sin());
            let dist = (38.0 + (26.0 + 30.0 * hash2(i as f32, 4.0)) * f.powf(0.6)) * sc;
            let q = p + dir * dist + vec2(0.0, 18.0 * f * f * sc);
            let s = (2.2 + 2.0 * hash2(i as f32, 6.0)) * sc * fade;
            let rot = a + f * 6.0 * (hash2(i as f32, 8.0) - 0.5);
            let (u, v) = (vec2(rot.cos(), rot.sin()) * s, vec2(-rot.sin(), rot.cos()) * s * 0.6);
            draw_triangle(q + u, q - u + v, q - u - v, Color::new(0.88, 0.97, 1.0, 0.9 * fade));
        }
    }
}
