// Meteor rock: procedural meteors (heavily cratered, charcoal grey) that the lower
// lane tunnels through where two lanes cross.
use crate::tex::{fbm, render};
use macroquad::prelude::*;

pub struct RockTex {
    /// Big meteors that the lower lane tunnels through, one per bridge (by variant).
    pub meteors: Vec<Texture2D>,
}

/// Meteor variants made at start-up, and their texture size.
pub const METEORS: usize = 4;
const METEOR_SIZE: u16 = 288;


struct Crater {
    c: Vec2,
    r: f32,
}

fn h1(k: u32, seed: u32) -> f32 {
    let mut h = k.wrapping_mul(0x9E37_79B9) ^ seed.wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.0
}

/// Distance from the centre to the rock's edge in direction `a`: lumpy, not round.
fn edge(a: f32, seed: i32) -> f32 {
    let (c, s) = (a.cos(), a.sin());
    0.74 + 0.22 * (fbm(c * 1.3 + 7.0, s * 1.3 + 3.0, seed) - 0.5) * 2.0 + 0.05 * (fbm(c * 4.0, s * 4.0, seed + 9) - 0.5)
}

/// Surface height at (x, y) (-1..1), or None outside the silhouette.
fn height(x: f32, y: f32, seed: i32, craters: &[Crater]) -> Option<f32> {
    let d = (x * x + y * y).sqrt();
    let r = edge(y.atan2(x), seed);
    if d >= r {
        return None;
    }
    let t = d / r;
    // a squashed dome, with rough lumps and fine grit
    let mut h = (1.0 - t * t).max(0.0).sqrt() * 0.75;
    h += 0.16 * fbm(x * 2.2 + 11.0, y * 2.2, seed + 3);
    h += 0.04 * fbm(x * 9.0, y * 9.0, seed + 5);
    // impact craters: a bowl with a raised rim
    for c in craters {
        let k = (vec2(x, y) - c.c).length() / c.r;
        if k < 1.0 {
            h -= 0.16 * c.r * 4.0 * (1.0 - k * k);
        } else if k < 1.45 {
            let e = (k - 1.0) / 0.45;
            h += 0.07 * c.r * 4.0 * (1.0 - e) * (1.0 - e);
        }
    }
    Some(h)
}

/// A rock: `n` craters, `size` px square.
fn make_rock(seed: i32, n: usize, size: u16) -> Image {
    let craters: Vec<Crater> = (0..n)
        .map(|k| {
            let a = h1(k as u32, seed as u32) * std::f32::consts::TAU;
            let d = 0.15 + 0.4 * h1(k as u32, seed as u32 + 1);
            // a few big impacts and many small pocks
            let big = k < 2;
            Crater { c: vec2(a.cos(), a.sin()) * d, r: if big { 0.16 + 0.1 * h1(k as u32, seed as u32 + 2) } else { 0.06 + 0.07 * h1(k as u32, seed as u32 + 2) } }
        })
        .collect();
    let light = vec3(-0.55, -0.7, 0.9).normalize();
    render(size, |x, y| {
        let Some(h) = height(x, y, seed, &craters) else { return Vec4::ZERO };
        let e = 2.0 / size as f32;
        let hx = height(x + e, y, seed, &craters).unwrap_or(h - 0.04);
        let hy = height(x, y + e, seed, &craters).unwrap_or(h - 0.04);
        let nrm = vec3(-(hx - h) / e * 0.35, -(hy - h) / e * 0.35, 1.0).normalize();
        let diff = nrm.dot(light).max(0.0);
        // charcoal: dark grey mottled with lighter ash grey, a cool (never warm) tint
        let m = fbm(x * 3.0 + 20.0, y * 3.0, seed + 7);
        let mut col = vec3(0.15, 0.155, 0.17).lerp(vec3(0.33, 0.335, 0.35), (m * 1.6 - 0.3).clamp(0.0, 1.0));
        let fleck = fbm(x * 14.0, y * 14.0, seed + 11);
        if fleck > 0.74 {
            col = col.lerp(vec3(0.48, 0.48, 0.5), ((fleck - 0.74) * 5.0).min(0.5));
        }
        // crater floors are darker, scorched
        let pit = craters.iter().map(|c| 1.0 - ((vec2(x, y) - c.c).length() / c.r).min(1.0)).fold(0.0, f32::max);
        col *= 1.0 - 0.45 * pit;
        let spec = nrm.dot((light + vec3(0.0, 0.0, 1.0)).normalize()).max(0.0).powf(18.0) * 0.25;
        let mut lit = col * (0.28 + 1.05 * diff) + Vec3::splat(spec);
        // darker toward the silhouette, so each rock reads as a solid lump
        let d = (x * x + y * y).sqrt() / edge(y.atan2(x), seed);
        lit *= 1.0 - 0.35 * d.powi(4);
        vec4(lit.x.min(1.0), lit.y.min(1.0), lit.z.min(1.0), 1.0)
    })
}

pub fn make_rocks() -> RockTex {
    // the meteors: rounder, more cratered (many small pocks over a few big impacts)
    let meteors = (0..METEORS)
        .map(|v| {
            let t = Texture2D::from_image(&make_rock(900 + v as i32 * 53, 14, METEOR_SIZE));
            t.set_filter(FilterMode::Linear);
            t
        })
        .collect();
    RockTex { meteors }
}

/// The meteor's edge, as a share of its half size, in direction `a` (screen angle).
pub fn meteor_edge(v: usize, a: f32) -> f32 {
    edge(a, 900 + (v % METEORS) as i32 * 53)
}
