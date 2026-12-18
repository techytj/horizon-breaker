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
    GateTex { neb: tex_from(&neb), corona: tex_from(&corona) }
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

