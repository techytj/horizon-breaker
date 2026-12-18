// The four boss designs, drawn cartoon-style (ink outlines, cel-shaded bands,
// rim light and specular pops) with plenty of moving parts:
//   Nebula Kraken     – a cosmic squid with a tracking eye and bioluminescent spots
//   Hive Titan        – an armoured space beetle-queen with molten seams and mandibles
//   Dreadnought       – a mechanical sentinel ship with a turret ring and iris reactor
//   Star Eater        – a living dark star: obsidian body, many eyes, a fanged maw
// Bodies are pre-rendered textures; limbs, eyes and effects are drawn live.
use crate::tex::{fbm, render, tex_from};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BossKind {
    Kraken,
    Titan,
    Dreadnought,
    StarEater,
    /// Final boss, form 2: the Star Eater's shell in orbiting shards around a raw heart.
    Shardheart,
    /// Final boss, form 3: an eclipsed black sun with plasma arms and a vortex maw.
    Tyrant,
}

pub struct BossTex {
    kraken: Texture2D,
    titan: Texture2D,
    hull: Texture2D,
    eater: Texture2D,
    heart: Texture2D,
    corona: Texture2D,
    disk: Texture2D,
}

/// Everything a boss needs to animate itself, in screen space.
pub struct Pose {
    pub p: Vec2,
    pub sc: f32,
    pub t: f32,
    /// Where the player is (screen px): eyes and turrets follow it.
    pub aim: Vec2,
    /// 0 → 1 over the moment before an attack (wind-up).
    pub charge: f32,
    /// 1 right after an attack, falling to 0.
    pub recoil: f32,
    pub enraged: bool,
    pub flash: f32,
    /// Transformation progress 0 → 1 (1 = fully formed), and the form it is leaving.
    pub morph: f32,
    pub from: Option<BossKind>,
}

const INK: Color = Color::new(0.07, 0.04, 0.11, 1.0);
const INK3: Vec3 = vec3(0.07, 0.04, 0.11);

// ---------------------------------------------------------------- helpers
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash2(x: i32, y: i32, s: i32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ s.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

fn c3(c: Vec3, a: f32) -> Color {
    Color::new(c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), a)
}

fn light_dir() -> Vec3 {
    vec3(-0.45, -0.6, 0.66).normalize()
}

/// Cartoon shading: three crisp tone bands, a hard specular pop and a cool rim light.
fn cel(base: Vec3, n: Vec3) -> Vec3 {
    let d = n.dot(light_dir());
    let k = 0.5 + 0.28 * smooth(-0.14, -0.06, d) + 0.24 * smooth(0.5, 0.57, d);
    let mut c = base * k * 1.2;
    c += Vec3::splat(0.45 * smooth(0.965, 0.975, d));
    c += vec3(0.45, 0.55, 1.0) * 0.4 * (1.0 - n.z).powi(3) * smooth(0.1, -0.3, d);
    c
}

/// Paint an ink outline band over the last `w` units inside a shape edge.
fn inked(col: Vec3, sd: f32, w: f32) -> Vec4 {
    let a = 1.0 - smooth(-0.006, 0.006, sd);
    let ink = 1.0 - smooth(-w - 0.006, -w + 0.006, sd);
    let c = col.lerp(INK3, 1.0 - ink);
    Vec4::new(c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), a)
}

fn glow(g: &Texture2D, p: Vec2, size: f32, c: Color) {
    draw_texture_ex(g, p.x - size / 2.0, p.y - size / 2.0, c, DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
}

fn sprite(t: &Texture2D, p: Vec2, size: f32) {
    draw_texture_ex(t, p.x - size / 2.0, p.y - size / 2.0, WHITE, DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
}

fn shade(c: Vec3, k: f32) -> Color {
    c3(c * k, 1.0)
}

/// A cel-shaded ball: outline, shadow tone, mid tone, light tone and a highlight.
fn ball(p: Vec2, r: f32, base: Vec3, sc: f32) {
    draw_circle(p.x, p.y, r + 2.2 * sc, INK);
    draw_circle(p.x, p.y, r, shade(base, 0.62));
    draw_circle(p.x - 0.12 * r, p.y - 0.14 * r, r * 0.8, shade(base, 1.0));
    draw_circle(p.x - 0.3 * r, p.y - 0.33 * r, r * 0.42, shade(base.lerp(Vec3::ONE, 0.3), 1.0));
    draw_circle(p.x - 0.42 * r, p.y - 0.45 * r, r * 0.13, Color::new(1.0, 1.0, 1.0, 0.85));
}

/// A tapered, cel-shaded limb along `pts` with radii `rs` (outline, fill, light edge).
fn limb(pts: &[Vec2], rs: &[f32], base: Vec3, sc: f32) {
    let ink = 2.2 * sc;
    for i in 0..pts.len() {
        draw_circle(pts[i].x, pts[i].y, rs[i] + ink, INK);
        if i > 0 {
            let (a, b) = (pts[i - 1], pts[i]);
            draw_line(a.x, a.y, b.x, b.y, (rs[i - 1].min(rs[i]) + ink) * 2.0, INK);
        }
    }
    for i in 0..pts.len() {
        draw_circle(pts[i].x, pts[i].y, rs[i], shade(base, 0.7));
        if i > 0 {
            let (a, b) = (pts[i - 1], pts[i]);
            draw_line(a.x, a.y, b.x, b.y, rs[i - 1].min(rs[i]) * 2.0, shade(base, 0.7));
        }
    }
    // lit side: shifted toward the light, slimmer
    let off = vec2(-0.32, -0.38);
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1] + off * rs[i - 1], pts[i] + off * rs[i]);
        let w = rs[i - 1].min(rs[i]) * 1.0;
        draw_line(a.x, a.y, b.x, b.y, w, shade(base, 1.05));
    }
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1] + off * rs[i - 1] * 1.6, pts[i] + off * rs[i] * 1.6);
        draw_line(a.x, a.y, b.x, b.y, (rs[i].min(rs[i - 1]) * 0.25).max(0.6 * sc), c3(base.lerp(Vec3::ONE, 0.45), 0.8));
    }
}

/// An eye: ink rim, sclera, iris and pupil looking toward `aim`; `open` 0 shut … 1 open.
#[allow(clippy::too_many_arguments)]
fn eye(p: Vec2, r: f32, aim: Vec2, open: f32, sclera: Vec3, iris: Vec3, slit: f32, sc: f32, g: &Texture2D, glow_c: Option<Color>) {
    let h = r * open.clamp(0.0, 1.0);
    draw_ellipse(p.x, p.y, r + 2.2 * sc, h + 2.2 * sc, 0.0, INK);
    if open < 0.08 {
        draw_line(p.x - r, p.y, p.x + r, p.y, 2.0 * sc, INK);
        return;
    }
    draw_ellipse(p.x, p.y, r, h, 0.0, shade(sclera, 0.75));
    draw_ellipse(p.x - 0.1 * r, p.y - 0.12 * h, r * 0.85, h * 0.8, 0.0, shade(sclera, 1.0));
    let look = (aim - p).normalize_or_zero() * r * 0.38;
    let ip = p + vec2(look.x, look.y * open);
    let ir = r * 0.55;
    if let Some(gc) = glow_c {
        glow(g, ip, ir * 5.0, gc);
    }
    draw_ellipse(ip.x, ip.y, ir, ir * open.min(1.0), 0.0, shade(iris, 0.6));
    draw_ellipse(ip.x, ip.y, ir * 0.78, ir * 0.78 * open, 0.0, shade(iris, 1.0));
    draw_ellipse(ip.x, ip.y + ir * 0.2 * open, ir * 0.55, ir * 0.45 * open, 0.0, shade(iris.lerp(Vec3::ONE, 0.35), 1.0));
    draw_ellipse(ip.x, ip.y, ir * slit, ir * 0.85 * open, 0.0, INK);
    draw_circle(ip.x - ir * 0.35, ip.y - ir * 0.4 * open, ir * 0.22, Color::new(1.0, 1.0, 1.0, 0.95));
    draw_circle(ip.x + ir * 0.3, ip.y + ir * 0.3 * open, ir * 0.09, Color::new(1.0, 1.0, 1.0, 0.7));
}

// ---------------------------------------------------------------- textures
pub fn make_boss_textures() -> BossTex {
    BossTex {
        kraken: tex_from(&kraken_mantle()),
        titan: tex_from(&titan_shell()),
        hull: tex_from(&sentinel_hull()),
        eater: tex_from(&eater_body()),
        heart: tex_from(&heart_body()),
        corona: tex_from(&tyrant_corona()),
        disk: tex_from(&eclipse_disk()),
    }
}

fn kraken_mantle() -> Image {
    render(256, |x, y| {
        let (cy, rx, ry) = (-0.14, 0.8, 0.84);
        let (ex, ey) = (x / rx, (y - cy) / ry);
        let e = (ex * ex + ey * ey).sqrt();
        // scalloped skirt along the bottom
        let skirt = 0.5 + 0.06 * (1.0 - (x * 11.0).sin().abs());
        let sd = ((e - 1.0) * 0.8).max(y - skirt);
        if sd > 0.01 {
            return Vec4::ZERO;
        }
        let nz = (1.0 - (e * e).min(1.0)).sqrt();
        let n = vec3(ex * 0.95, ey * 0.95, nz.max(0.15)).normalize();
        let tone = vec3(0.36, 0.17, 0.58).lerp(vec3(0.74, 0.24, 0.6), smooth(-0.8, 0.5, y));
        // meridian grooves converging on the crown
        let groove = ((ex / (1.15 - ey * 0.5).max(0.2)) * 8.0).sin();
        let mut c = cel(tone * (0.9 + 0.1 * groove), n);
        c *= 1.0 - 0.18 * smooth(0.75, 0.95, groove);
        // mottled skin
        c *= 0.9 + 0.2 * fbm(x * 6.0, y * 6.0, 71);
        // pale frilled fringe along the skirt
        c = c.lerp(cel(vec3(0.96, 0.62, 0.82), n), smooth(0.09, 0.03, skirt - y) * 0.85);
        // bioluminescent spots (glow, not shaded)
        let cell = 0.15;
        let (gx, gy) = (((x + 1.0) / cell).floor() as i32, ((y + 1.0) / cell).floor() as i32);
        for oy in -1..=1 {
            for ox in -1..=1 {
                let (cx, cyy) = (gx + ox, gy + oy);
                if hash2(cx, cyy, 7) < 0.45 {
                    continue;
                }
                let sp = vec2((cx as f32 + 0.2 + 0.6 * hash2(cx, cyy, 8)) * cell - 1.0, (cyy as f32 + 0.2 + 0.6 * hash2(cx, cyy, 9)) * cell - 1.0);
                if sp.y > skirt - 0.1 {
                    continue;
                }
                let r = 0.018 + 0.026 * hash2(cx, cyy, 10);
                let d = vec2(x, y).distance(sp);
                let halo = smooth(r * 2.6, r, d) * 0.45;
                let core = smooth(r, r * 0.6, d);
                c = c.lerp(vec3(0.35, 0.95, 1.0), halo.max(core));
                c = c.lerp(vec3(0.9, 1.0, 1.0), core * smooth(r * 0.5, 0.0, d));
            }
        }
        inked(c, sd, 0.035)
    })
}

fn titan_shell() -> Image {
    render(256, |x, y| {
        let (rx, ry) = (0.62, 0.84);
        let (ex, ey) = (x / rx, y / ry);
        let e = (ex * ex + ey * ey).sqrt();
        let th = y.atan2(x);
        // spikes along the flanks
        let spike = th.cos().abs().powf(0.6) * (th * 9.0).cos().max(0.0).powf(5.0) * 0.16;
        let outer = 1.0 + spike;
        let sd = (e - outer) * 0.6;
        if sd > 0.01 {
            return Vec4::ZERO;
        }
        if e > 1.0 {
            // spike: dark chitin with a hot tip
            let col = vec3(0.22, 0.1, 0.07).lerp(vec3(1.0, 0.5, 0.15), smooth(1.0, outer, e) * 0.8);
            return inked(col, sd, 0.03);
        }
        let nz = (1.0 - e * e).max(0.0).sqrt();
        let n = vec3(ex * 0.9, ey * 0.9, nz.max(0.2)).normalize();
        let mut base = vec3(0.30, 0.13, 0.09).lerp(vec3(0.55, 0.22, 0.1), 0.5 + 0.5 * fbm(x * 4.0, y * 4.0, 81));
        // plate rows with curved seams that glow with molten light
        let seams = [-0.62, -0.25, 0.12, 0.48];
        let mut seam_d = 9.0f32;
        let mut below = 0.0f32;
        for s in seams {
            let sy = s + 0.14 * ex * ex;
            let d = ey - sy;
            seam_d = seam_d.min(d.abs());
            if d > 0.0 && d < 0.12 {
                below = below.max(1.0 - d / 0.12);
            }
        }
        // each plate's upper lip catches the light
        base = base.lerp(vec3(0.85, 0.42, 0.2), below * 0.35);
        // central ridge
        let ridge = smooth(0.07, 0.02, ex.abs());
        base *= 1.0 - 0.3 * ridge;
        let mut c = cel(base, n);
        c += vec3(1.0, 0.7, 0.4) * smooth(-0.06, -0.035, ex) * smooth(-0.015, -0.035, ex) * 0.35;
        // pores
        let pore = fbm(x * 18.0, y * 18.0, 82);
        c *= 1.0 - 0.35 * smooth(0.68, 0.75, pore);
        // molten seams
        let hot = smooth(0.035, 0.0, seam_d);
        let halo = smooth(0.09, 0.0, seam_d) * 0.5;
        c = c.lerp(vec3(1.0, 0.42, 0.08), halo.max(hot));
        c = c.lerp(vec3(1.0, 0.9, 0.55), hot * smooth(0.015, 0.0, seam_d));
        inked(c, sd, 0.03)
    })
}

fn sentinel_hull() -> Image {
    render(256, |x, y| {
        let rr = 0.84;
        let m = ((x / rr).abs().powi(3) + (y / rr).abs().powi(3)).powf(1.0 / 3.0);
        let sd = (m - 1.0) * rr;
        if sd > 0.01 {
            return Vec4::ZERO;
        }
        // bevelled rim, flat deck
        let b = smooth(0.78, 1.0, m);
        let n = vec3(x * b * 1.4, y * b * 1.4, 1.0 - b * 0.6).normalize();
        let th = y.atan2(x);
        // panel tone varies a little per panel
        let ring = if m < 0.62 { 0 } else { 1 };
        let sector = ((th + PI) / (PI / 4.0)).floor() as i32;
        let pv = hash2(sector, ring, 31);
        let mut base = vec3(0.34, 0.36, 0.45) * (0.9 + 0.18 * pv);
        // hazard stripes around the reactor housing
        if (0.4..0.48).contains(&m) {
            let s = ((x + y) * 18.0).floor() as i32 % 2 == 0;
            base = if s { vec3(0.95, 0.75, 0.15) } else { vec3(0.12, 0.11, 0.12) };
        }
        let mut c = cel(base, n);
        // grime
        c *= 0.9 + 0.15 * fbm(x * 7.0, y * 7.0, 91);
        // panel lines
        let line = |d: f32| smooth(0.012, 0.004, d.abs());
        let mut pl = line(m - 0.62).max(line(m - 0.4)).max(line(m - 0.86));
        if m > 0.62 {
            let a = (th + PI).rem_euclid(PI / 4.0) - PI / 8.0;
            pl = pl.max(line(a * m * 0.9));
        }
        c *= 1.0 - 0.55 * pl;
        // rivets just outside the panel ring
        let ra = (th + PI).rem_euclid(PI / 12.0) - PI / 24.0;
        let rv = vec2(ra * 0.67, m - 0.67).length();
        c = c.lerp(vec3(0.75, 0.78, 0.85), smooth(0.016, 0.008, rv) * smooth(0.0, 0.01, -(m - 0.67) + 0.006));
        // lit windows around the outer band
        let wa = (th + PI).rem_euclid(PI / 8.0) - PI / 16.0;
        let win = smooth(0.03, 0.02, (wa * 0.9).abs()) * smooth(0.025, 0.015, (m - 0.92).abs());
        c = c.lerp(vec3(1.0, 0.85, 0.45), win);
        // side vents
        if y.abs() < 0.16 && (0.66..0.8).contains(&x.abs()) {
            c *= 0.55 + 0.45 * smooth(-0.2, 0.6, (y * 70.0).sin());
        }
        // dark reactor housing (the eye is drawn live on top)
        if m < 0.4 {
            c = cel(vec3(0.12, 0.11, 0.16), n) * (1.0 - 0.4 * smooth(0.36, 0.4, m));
        }
        inked(c, sd, 0.03)
    })
}

fn eater_body() -> Image {
    render(256, |x, y| {
        let r = (x * x + y * y).sqrt() / 0.86;
        let sd = (r - 1.0) * 0.86;
        if sd > 0.01 {
            return Vec4::ZERO;
        }
        let n = vec3(x / 0.86, y / 0.86, (1.0 - r * r).max(0.0).sqrt().max(0.1)).normalize();
        let mut c = cel(vec3(0.17, 0.09, 0.25), n);
        c += vec3(0.7, 0.25, 0.9) * 0.6 * (1.0 - n.z).powi(3);
        // glassy facets
        c *= 0.85 + 0.3 * fbm(n.x * 5.0 + 3.0, n.y * 5.0, 101);
        // glowing fissures
        let f = fbm(n.x * 2.4 + n.z * 1.7, n.y * 2.4 - n.z, 102);
        let ridge = 1.0 - (f * 2.0 - 1.0).abs() * 9.0;
        let crack = smooth(0.4, 0.9, ridge);
        let halo = smooth(-1.5, 0.4, ridge) * 0.35;
        c = c.lerp(vec3(1.0, 0.25, 0.75), halo.max(crack));
        c = c.lerp(vec3(1.0, 0.85, 0.95), smooth(0.85, 1.0, ridge) * 0.8);
        inked(c, sd, 0.03)
    })
}

// ---------------------------------------------------------------- drawing
/// Draw a boss. `r` is its hit radius (world px).
pub fn draw(kind: BossKind, bt: &BossTex, g: &Texture2D, q: &Pose, r: f32) {
    if q.morph < 1.0 {
        return draw_morph(kind, bt, g, q, r);
    }
    draw_form(kind, bt, g, q, r);
    if q.flash > 0.0 {
        glow(g, q.p, 190.0 * r / 56.0 * q.sc, Color::new(1.0, 1.0, 1.0, (q.flash * 5.0).min(0.9)));
    }
}

fn draw_form(kind: BossKind, bt: &BossTex, g: &Texture2D, q: &Pose, r: f32) {
    let u = r / 56.0 * q.sc; // design units: 1 = 1 world px at the standard boss size
    // shadow under the body
    draw_ellipse(q.p.x + 6.0 * u, q.p.y + 14.0 * u, 62.0 * u, 50.0 * u, 0.0, Color::new(0.0, 0.0, 0.0, 0.35));
    match kind {
        BossKind::Kraken => kraken(bt, g, q, u),
        BossKind::Titan => titan(bt, g, q, u),
        BossKind::Dreadnought => dreadnought(bt, g, q, u),
        BossKind::StarEater => star_eater(bt, g, q, u),
        BossKind::Shardheart => shardheart(bt, g, q, u),
        BossKind::Tyrant => tyrant(bt, g, q, u),
    }
}

/// The transformation: the old form strains and cracks with light, bursts into
/// shards and a shockwave, energy rushes back in, and the new form swells out of it.
fn draw_morph(kind: BossKind, bt: &BossTex, g: &Texture2D, q: &Pose, r: f32) {
    let k = q.morph.clamp(0.0, 1.0);
    let u = r / 56.0 * q.sc;
    let p = q.p;
    let tint = match kind {
        BossKind::Shardheart => vec3(1.0, 0.25, 0.45),
        BossKind::Tyrant => vec3(1.0, 0.6, 0.2),
        _ => vec3(1.0, 0.3, 0.8),
    };
    const BREAK: f32 = 0.3;
    if k < BREAK {
        // straining: shaking harder, swelling, light spilling out
        let f = k / BREAK;
        let j = 6.0 * f * f * u;
        let jit = vec2((q.t * 61.0).sin(), (q.t * 47.0).cos()) * j;
        let old = q.from.unwrap_or(BossKind::StarEater);
        let pose = Pose { p: p + jit, charge: 1.0, enraged: true, flash: 0.0, morph: 1.0, from: None, ..*q };
        draw_form(old, bt, g, &pose, r * (1.0 + 0.12 * f));
        for i in 0..9 {
            let a = i as f32 * 2.4 + 0.3;
            let len = (20.0 + 50.0 * f) * u;
            let d = vec2(a.cos(), a.sin());
            let w = (1.0 + 3.0 * f) * u;
            draw_line(p.x + d.x * 10.0 * u, p.y + d.y * 10.0 * u, p.x + d.x * len, p.y + d.y * len, w * 2.5, c3(tint, 0.35 * f));
            draw_line(p.x + d.x * 10.0 * u, p.y + d.y * 10.0 * u, p.x + d.x * len, p.y + d.y * len, w, Color::new(1.0, 1.0, 1.0, 0.8 * f));
        }
        glow(g, p, (120.0 + 200.0 * f) * u, Color::new(1.0, 1.0, 1.0, 0.6 * f * f));
        return;
    }
    let f = (k - BREAK) / (1.0 - BREAK);
    // shockwave rings
    for i in 0..3 {
        let w = (f * 1.6 - i as f32 * 0.18).clamp(0.0, 1.0);
        if w > 0.0 && w < 1.0 {
            draw_circle_lines(p.x, p.y, (30.0 + 230.0 * w) * u, (6.0 * (1.0 - w) + 1.0) * u, c3(tint.lerp(Vec3::ONE, 0.4), 0.8 * (1.0 - w)));
        }
    }
    // shards of the old body flung outward, tumbling and fading
    for i in 0..16 {
        let a = hash2(i, 1, 5) * TAU;
        let sp = 90.0 + 160.0 * hash2(i, 2, 5);
        let dist = sp * (1.0 - (1.0 - f).powi(3)) * u;
        let sp_p = p + vec2(a.cos(), a.sin()) * dist;
        let rot = a + f * (4.0 + 6.0 * hash2(i, 3, 5));
        let sz = (5.0 + 8.0 * hash2(i, 4, 5)) * u * (1.0 - f * 0.6);
        let alpha = (1.0 - f).powf(0.7);
        if alpha > 0.02 {
            let v = |x: f32, y: f32| sp_p + Vec2::from_angle(rot).rotate(vec2(x, y)) * sz;
            draw_triangle(v(0.0, -1.4), v(1.1, 0.6), v(-0.9, 0.8), c3(INK3, alpha));
            draw_triangle(v(0.0, -1.0), v(0.8, 0.45), v(-0.6, 0.55), c3(vec3(0.2, 0.1, 0.28), alpha));
            draw_line(v(0.0, -1.0).x, v(0.0, -1.0).y, v(0.8, 0.45).x, v(0.8, 0.45).y, 1.5 * u, c3(tint, alpha));
        }
    }
    // energy rushing back into the centre
    if f < 0.75 {
        for i in 0..18 {
            let ph = (f / 0.75 + hash2(i, 9, 5)).fract();
            let a = hash2(i, 8, 5) * TAU + ph * 1.5;
            let rr = (150.0 * (1.0 - ph) + 10.0) * u;
            glow(g, p + vec2(a.cos(), a.sin()) * rr, 14.0 * u, c3(tint.lerp(Vec3::ONE, ph), 0.9 * ph));
        }
    }
    // the new form swells out with an overshoot
    let x = smooth(0.15, 1.0, f);
    let c1 = 1.9;
    let grow = (1.0 + (c1 + 1.0) * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)).max(0.0);
    glow(g, p, (260.0 * (1.0 - f) + 60.0) * u, c3(tint.lerp(Vec3::ONE, 0.5), 0.9 * (1.0 - f)));
    if grow > 0.02 {
        let pose = Pose { morph: 1.0, from: None, flash: 0.0, charge: 0.0, recoil: 0.0, ..*q };
        draw_form(kind, bt, g, &pose, r * grow);
        // still white-hot as it forms
        glow(g, p, 160.0 * u * grow, Color::new(1.0, 1.0, 1.0, 0.7 * (1.0 - f)));
    }
}

fn kraken(bt: &BossTex, g: &Texture2D, q: &Pose, u: f32) {
    let (p, t) = (q.p, q.t);
    let rage = if q.enraged { 1.0 } else { 0.0 };
    let pulse = 0.5 + 0.5 * (t * (2.0 + 3.0 * rage)).sin();
    glow(g, p, 300.0 * u, Color::new(0.4 + 0.5 * rage, 0.3, 0.9 - 0.4 * rage, 0.28 + 0.15 * pulse));
    let skin = vec3(0.55, 0.2, 0.6).lerp(vec3(0.75, 0.18, 0.3), rage);
    // eight tentacles; the four at the back are darker and drawn first
    for pass in 0..2 {
        for k in 0..8 {
            if k % 2 != pass {
                continue;
            }
            let fk = k as f32 - 3.5;
            let root = p + vec2(fk * 10.5, 30.0) * u;
            let mut a = PI / 2.0 + fk * 0.3;
            let mut pts = vec![root];
            let mut rs = vec![(10.0 - fk.abs() * 0.6) * u];
            let n = 15;
            for i in 1..=n {
                let f = i as f32 / n as f32;
                a += (t * (1.6 + 0.8 * rage) + k as f32 * 0.9 - i as f32 * 0.42).sin() * 0.13 + fk * 0.012 + f * f * 0.12 * fk.signum();
                let last = *pts.last().unwrap();
                pts.push(last + vec2(a.cos(), a.sin()) * 6.4 * u);
                rs.push(rs[0] * (1.0 - f).powf(0.85) + 1.3 * u);
            }
            let tone = if pass == 0 { skin * 0.72 } else { skin };
            limb(&pts, &rs, tone, u);
            // suckers on the underside
            for i in (2..n).step_by(2) {
                let d = (pts[i + 1] - pts[i - 1]).normalize_or_zero();
                let side = vec2(-d.y, d.x) * if fk > 0.0 { 1.0 } else { -1.0 };
                let sp = pts[i] + side * rs[i] * 0.55;
                draw_circle(sp.x, sp.y, rs[i] * 0.36, c3(vec3(0.98, 0.72, 0.86) * if pass == 0 { 0.75 } else { 1.0 }, 1.0));
                draw_circle(sp.x, sp.y, rs[i] * 0.16, c3(skin * 0.5, 1.0));
            }
            // glowing tips
            let tip = pts[n];
            glow(g, tip, 18.0 * u, Color::new(0.35, 0.95, 1.0, 0.6 + 0.4 * pulse));
        }
    }
    sprite(&bt.kraken, p - vec2(0.0, 6.0) * u, 150.0 * u);
    // the spots pulse together, brighter while winding up
    glow(g, p - vec2(0.0, 30.0) * u, 120.0 * u, Color::new(0.3, 0.9, 1.0, 0.12 + 0.25 * q.charge + 0.1 * pulse));
    // eye with a blink
    let ph = (t * 0.23).fract();
    let blink = if ph < 0.05 { 1.0 - (ph / 0.025 - 1.0).abs() } else { 0.0 };
    let open = (1.0 - blink) * (0.8 + 0.2 * q.charge);
    let iris = if q.enraged { vec3(1.0, 0.35, 0.15) } else { vec3(0.25, 0.9, 0.85) };
    let ec = Color::new(iris.x, iris.y, iris.z, 0.35 + 0.6 * q.charge);
    eye(p + vec2(0.0, 6.0) * u, 21.0 * u, q.aim, open, vec3(1.0, 0.95, 0.78), iris, 0.18 + 0.35 * q.charge, u, g, Some(ec));
    if q.enraged {
        // angry brow
        let b = p + vec2(0.0, -14.0) * u;
        for sx in [-1.0f32, 1.0] {
            draw_line(b.x + sx * 4.0 * u, b.y + 4.0 * u, b.x + sx * 22.0 * u, b.y - 4.0 * u, 5.0 * u, INK);
        }
    }
}

fn titan(bt: &BossTex, g: &Texture2D, q: &Pose, u: f32) {
    let (p, t) = (q.p, q.t);
    let rage = if q.enraged { 1.0 } else { 0.0 };
    let pulse = 0.5 + 0.5 * (t * (3.0 + 4.0 * rage)).sin();
    glow(g, p, 300.0 * u, Color::new(1.0, 0.45, 0.12, 0.25 + 0.15 * pulse + 0.1 * rage));
    let chitin = vec3(0.32, 0.15, 0.1);
    // six jointed legs, scuttling
    for side in [-1.0f32, 1.0] {
        for k in 0..3 {
            let ph = t * (5.0 + 3.0 * rage) + k as f32 * 2.1 + if side > 0.0 { PI } else { 0.0 };
            let root = p + vec2(side * 30.0, -24.0 + k as f32 * 24.0) * u;
            let knee = root + vec2(side * (30.0 + 4.0 * ph.sin()), -22.0 + k as f32 * 6.0 + 5.0 * ph.cos()) * u;
            let foot = knee + vec2(side * (16.0 + 3.0 * ph.sin()), 34.0 - k as f32 * 4.0 + 4.0 * ph.sin().max(0.0)) * u;
            limb(&[root, knee], &[7.0 * u, 5.5 * u], chitin, u);
            limb(&[knee, foot], &[5.5 * u, 2.2 * u], chitin * 1.15, u);
            ball(knee, 5.0 * u, vec3(0.75, 0.32, 0.12), u);
            draw_triangle(foot, foot + vec2(side * 6.0, -4.0) * u, foot + vec2(side * -1.0, -7.0) * u, INK);
        }
    }
    sprite(&bt.titan, p - vec2(0.0, 6.0) * u, 145.0 * u);
    // molten core showing through the back plate
    let core = p - vec2(0.0, 10.0) * u;
    glow(g, core, (50.0 + 30.0 * q.charge) * u, Color::new(1.0, 0.55, 0.15, 0.5 + 0.4 * pulse));
    draw_ellipse(core.x, core.y, 6.0 * u, 13.0 * u, 0.0, INK);
    draw_ellipse(core.x, core.y, 4.0 * u, 11.0 * u, 0.0, c3(vec3(1.0, 0.6 + 0.3 * pulse, 0.2), 1.0));
    draw_ellipse(core.x, core.y, 1.6 * u, 8.0 * u, 0.0, c3(vec3(1.0, 0.95, 0.7), 1.0));
    // head with mandibles that open on the wind-up and snap after a shot
    let head = p + vec2(0.0, 50.0) * u;
    let open = 0.25 + 0.6 * q.charge - 0.3 * q.recoil;
    for side in [-1.0f32, 1.0] {
        let a0 = PI / 2.0 + side * (0.55 + open * 0.6);
        let mut pts = vec![head + vec2(side * 10.0, 8.0) * u];
        let mut rs = vec![7.5 * u];
        let mut a = a0;
        for i in 1..7 {
            a -= side * 0.22;
            let l = *pts.last().unwrap();
            pts.push(l + vec2(a.cos(), a.sin()) * 7.5 * u);
            rs.push((7.5 - i as f32 * 1.0).max(1.6) * u);
        }
        limb(&pts, &rs, vec3(0.62, 0.28, 0.14), u);
        // antennae
        let mut ap = vec![head + vec2(side * 9.0, -6.0) * u];
        let mut aa = -PI / 2.0 + side * 1.9;
        for i in 0..6 {
            aa += side * (0.12 + 0.06 * (t * 3.0 + i as f32).sin());
            let l = *ap.last().unwrap();
            ap.push(l + vec2(aa.cos(), aa.sin()) * 6.0 * u);
        }
        limb(&ap, &[2.2 * u, 2.0 * u, 1.8 * u, 1.6 * u, 1.4 * u, 1.2 * u, 1.0 * u], chitin * 1.4, u);
        glow(g, *ap.last().unwrap(), 14.0 * u, Color::new(1.0, 0.6, 0.2, 0.7 + 0.3 * pulse));
    }
    ball(head, 18.0 * u, vec3(0.45, 0.19, 0.11), u);
    // cluster of four glowing eyes
    let ec = if q.enraged { vec3(1.0, 0.2, 0.1) } else { vec3(1.0, 0.78, 0.2) };
    for (dx, dy, er) in [(-7.0, -2.0, 4.6), (7.0, -2.0, 4.6), (-12.0, 6.0, 2.8), (12.0, 6.0, 2.8)] {
        let e = head + vec2(dx, dy) * u;
        glow(g, e, er * 6.0 * u, c3(ec, 0.5 + 0.4 * pulse));
        draw_circle(e.x, e.y, (er + 1.6) * u, INK);
        draw_circle(e.x, e.y, er * u, c3(ec, 1.0));
        let look = (q.aim - e).normalize_or_zero() * er * 0.3 * u;
        draw_circle(e.x + look.x, e.y + look.y, er * 0.45 * u, c3(ec * 0.35, 1.0));
        draw_circle(e.x - er * 0.35 * u, e.y - er * 0.35 * u, er * 0.25 * u, WHITE);
    }
    // embers drifting up from the seams
    for k in 0..10 {
        let f = (t * 0.5 + k as f32 * 0.137).fract();
        let x = ((k as f32 * 12.9898).sin() * 43758.545).fract() * 70.0 - 35.0;
        let e = p + vec2(x + (t * 2.0 + k as f32).sin() * 4.0, 10.0 - f * 90.0) * u;
        glow(g, e, 8.0 * u, Color::new(1.0, 0.55, 0.15, (1.0 - f) * 0.9));
    }
}

fn dreadnought(bt: &BossTex, g: &Texture2D, q: &Pose, u: f32) {
    let (p, t) = (q.p, q.t);
    let rage = if q.enraged { 1.0 } else { 0.0 };
    let metal = vec3(0.4, 0.42, 0.52);
    glow(g, p, 300.0 * u, Color::new(0.55, 0.35, 1.0, 0.25 + 0.15 * q.charge));
    // swept wings with stripes and nav lights
    for side in [-1.0f32, 1.0] {
        let w = [p + vec2(side * 40.0, -18.0) * u, p + vec2(side * 92.0, -40.0) * u, p + vec2(side * 98.0, -26.0) * u, p + vec2(side * 46.0, 22.0) * u];
        let grow = |v: Vec2, k: f32| p + (v - p) * k;
        draw_triangle(grow(w[0], 1.03), grow(w[1], 1.03), grow(w[2], 1.03), INK);
        draw_triangle(grow(w[0], 1.03), grow(w[2], 1.03), grow(w[3], 1.03), INK);
        draw_triangle(w[0], w[1], w[2], shade(metal, 0.8));
        draw_triangle(w[0], w[2], w[3], shade(metal, 0.65));
        let s0 = w[0].lerp(w[1], 0.55);
        let s1 = w[3].lerp(w[2], 0.55);
        draw_line(s0.x, s0.y, s1.x, s1.y, 4.0 * u, c3(vec3(0.6, 0.35, 1.0), 1.0));
        draw_line(w[0].x, w[0].y, w[1].x, w[1].y, 1.6 * u, c3(metal * 1.5, 1.0));
        let on = (t * 2.0 + if side > 0.0 { 0.5 } else { 0.0 }).fract() < 0.25;
        let nc = if side < 0.0 { vec3(1.0, 0.2, 0.2) } else { vec3(0.2, 1.0, 0.4) };
        let tip = w[2] - vec2(side * 3.0, 0.0) * u;
        draw_circle(tip.x, tip.y, 2.6 * u, c3(nc * if on { 1.0 } else { 0.35 }, 1.0));
        if on {
            glow(g, tip, 26.0 * u, c3(nc, 0.9));
        }
    }
    // rear thrusters (top) with flickering plasma
    for sx in [-1.0f32, 1.0] {
        let n0 = p + vec2(sx * 22.0, -58.0) * u;
        let fl = 1.0 + 0.25 * (t * 30.0 + sx * 7.0).sin() + 0.4 * q.recoil;
        glow(g, n0 - vec2(0.0, 14.0 * fl) * u, 50.0 * u * fl, Color::new(0.5, 0.6, 1.0, 0.8));
        draw_triangle(n0 + vec2(-7.0, 0.0) * u, n0 + vec2(7.0, 0.0) * u, n0 - vec2(0.0, 30.0 * fl) * u, Color::new(0.6, 0.75, 1.0, 0.9));
        draw_triangle(n0 + vec2(-3.5, 0.0) * u, n0 + vec2(3.5, 0.0) * u, n0 - vec2(0.0, 18.0 * fl) * u, Color::new(0.95, 0.97, 1.0, 1.0));
        draw_rectangle(n0.x - 10.0 * u, n0.y - 2.0 * u, 20.0 * u, 14.0 * u, INK);
        draw_rectangle(n0.x - 8.0 * u, n0.y, 16.0 * u, 10.0 * u, shade(metal, 0.7));
        draw_rectangle(n0.x - 8.0 * u, n0.y, 6.0 * u, 10.0 * u, shade(metal, 1.1));
    }
    sprite(&bt.hull, p, 140.0 * u);
    // rotating turret ring; the turrets swing to track the player
    for k in 0..6 {
        let a = t * 0.35 + k as f32 * TAU / 6.0;
        let tp = p + vec2(a.cos(), a.sin()) * 52.0 * u;
        let dir = (q.aim - tp).normalize_or_zero();
        let bt0 = tp + dir * 4.0 * u;
        let bt1 = tp + dir * (16.0 - 5.0 * q.recoil) * u;
        draw_line(bt0.x, bt0.y, bt1.x, bt1.y, 7.0 * u, INK);
        draw_line(bt0.x, bt0.y, bt1.x, bt1.y, 3.6 * u, shade(metal, 0.9));
        ball(tp, 7.5 * u, metal * 1.1, u);
        draw_circle(tp.x, tp.y, 2.2 * u, c3(vec3(0.75, 0.5, 1.0), 1.0));
    }
    // radar dish on top, sweeping
    let dish = p + vec2(0.0, -48.0) * u;
    let sw = (t * 1.5).sin();
    draw_ellipse(dish.x, dish.y, (11.0 * sw.abs() + 3.0 + 2.2) * u, 6.2 * u, 0.0, INK);
    draw_ellipse(dish.x, dish.y, (11.0 * sw.abs() + 3.0) * u, 4.0 * u, 0.0, shade(metal, 1.15));
    // reactor eye: an iris aperture that opens to fire
    let c = p;
    let look = (q.aim - c).normalize_or_zero() * 5.0 * u;
    let core_c = if q.enraged { vec3(1.0, 0.25, 0.3) } else { vec3(0.7, 0.4, 1.0) };
    glow(g, c + look, (60.0 + 50.0 * q.charge) * u, c3(core_c, 0.6 + 0.3 * q.charge));
    draw_circle(c.x, c.y, 27.0 * u, INK);
    draw_circle(c.x, c.y, 24.5 * u, shade(vec3(0.2, 0.2, 0.26), 1.0));
    draw_circle(c.x + look.x, c.y + look.y, 15.0 * u, c3(core_c, 1.0));
    draw_circle(c.x + look.x, c.y + look.y, 9.0 * u, c3(core_c.lerp(Vec3::ONE, 0.5), 1.0));
    draw_circle(c.x + look.x, c.y + look.y, 4.0 * u, WHITE);
    let ap = 4.0 + 15.0 * (q.charge * 0.8 + 0.2 + q.recoil * 0.5).min(1.0); // aperture radius
    let spin = t * 0.2 + q.charge * 1.2;
    for k in 0..7 {
        let a = spin + k as f32 * TAU / 7.0;
        let a1 = a + TAU / 7.0;
        let o0 = c + vec2(a.cos(), a.sin()) * 24.0 * u;
        let o1 = c + vec2(a1.cos(), a1.sin()) * 24.0 * u;
        let i0 = c + vec2((a + 0.9).cos(), (a + 0.9).sin()) * ap * u;
        draw_triangle(o0, o1, i0, shade(metal, 0.55 + 0.08 * (k % 2) as f32));
        draw_line(o0.x, o0.y, i0.x, i0.y, 1.2 * u, INK);
    }
    draw_circle_lines(c.x, c.y, 25.0 * u, 2.6 * u, INK);
    draw_circle_lines(c.x, c.y, 22.5 * u, 1.4 * u, c3(metal * 1.6, 1.0));
    // battle damage: sparks once it's hurt
    if rage > 0.0 {
        for k in 0..4 {
            let f = (t * 3.0 + k as f32 * 0.37).fract();
            if f < 0.4 {
                let sp = p + vec2([-38.0, 30.0, -20.0, 44.0][k], [22.0, -30.0, 40.0, 10.0][k]) * u + vec2(f * 10.0, -f * 14.0) * u;
                glow(g, sp, 16.0 * u, Color::new(1.0, 0.8, 0.4, 1.0 - f * 2.5));
                draw_circle(sp.x, sp.y, 1.4 * u, WHITE);
            }
        }
    }
}

fn star_eater(bt: &BossTex, g: &Texture2D, q: &Pose, u: f32) {
    let (p, t) = (q.p, q.t);
    let rage = if q.enraged { 1.0 } else { 0.0 };
    let pulse = 0.5 + 0.5 * (t * (2.0 + 3.0 * rage)).sin();
    glow(g, p, 340.0 * u, Color::new(0.9, 0.2, 0.8, 0.3 + 0.15 * pulse + 0.15 * q.charge));
    // orbiting debris behind the body
    let rock = |k: usize, front: bool| {
        let a = t * (0.5 + 0.07 * k as f32) + k as f32 * TAU / 7.0;
        if (a.sin() > 0.0) != front {
            return;
        }
        let rp = p + vec2(a.cos() * 86.0, a.sin() * 26.0 - 6.0) * u;
        let rr = (3.5 + (k % 3) as f32 * 1.8) * u * (0.85 + 0.15 * a.sin());
        ball(rp, rr, vec3(0.45, 0.38, 0.5), u * 0.6);
        draw_circle(rp.x + rr * 0.25, rp.y + rr * 0.2, rr * 0.25, c3(vec3(0.2, 0.15, 0.25), 1.0));
    };
    for k in 0..7 {
        rock(k, false);
    }
    // corona of writhing flame tendrils
    for k in 0..14 {
        let base_a = k as f32 * TAU / 14.0 + t * 0.15;
        let len = 26.0 + 10.0 * (t * 1.7 + k as f32 * 1.3).sin() + 10.0 * rage;
        let mut pts = vec![p + vec2(base_a.cos(), base_a.sin()) * 50.0 * u];
        let mut rs = vec![7.0 * u];
        let mut a = base_a;
        for i in 1..8 {
            a += (t * 3.0 + k as f32 + i as f32 * 0.7).sin() * 0.18;
            let l = *pts.last().unwrap();
            pts.push(l + vec2(a.cos(), a.sin()) * len / 7.0 * u);
            rs.push(7.0 * (1.0 - i as f32 / 8.0) * u + 0.8 * u);
        }
        for (i, pt) in pts.iter().enumerate() {
            let f = i as f32 / 7.0;
            glow(g, *pt, rs[i] * 4.5, c3(vec3(1.0, 0.3, 0.8).lerp(vec3(0.5, 0.2, 1.0), f), 0.45 * (1.0 - f * 0.6)));
        }
        limb(&pts, &rs, vec3(0.95, 0.3, 0.75).lerp(vec3(0.55, 0.15, 0.85), (k % 3) as f32 * 0.3), u);
    }
    // bone horns
    for (dx, a, l) in [(-26.0, -2.2, 30.0), (-10.0, -1.85, 38.0), (10.0, -1.29, 38.0), (26.0, -0.94, 30.0)] {
        let root = p + vec2(dx, -40.0) * u;
        let mut pts = vec![root];
        let mut rs = vec![7.0 * u];
        let mut aa: f32 = a;
        for i in 1..7 {
            aa += if dx < 0.0 { 0.12 } else { -0.12 };
            let lp = *pts.last().unwrap();
            pts.push(lp + vec2(aa.cos(), aa.sin()) * l / 6.0 * u);
            rs.push((7.0 - i as f32 * 1.05).max(1.0) * u);
        }
        limb(&pts, &rs, vec3(0.9, 0.84, 0.74), u);
    }
    sprite(&bt.eater, p, 124.0 * u);
    // many eyes that open and close on their own rhythms
    for (k, (dx, dy, er)) in [(-24.0, -16.0, 11.0), (24.0, -18.0, 12.0), (0.0, -32.0, 8.0), (-38.0, 6.0, 7.0), (38.0, 4.0, 7.5), (-9.0, -2.0, 5.5), (10.0, -3.0, 6.0)].iter().enumerate() {
        let o = (t * (0.6 + 0.13 * k as f32) + k as f32 * 1.7).sin();
        let open = if q.enraged { 1.0 } else { smooth(-0.2, 0.5, o) };
        eye(p + vec2(*dx, *dy) * u, er * u, q.aim, open, vec3(0.95, 1.0, 0.7), vec3(1.0, 0.25, 0.6), 0.2, u, g, None);
    }
    // the maw opens on the wind-up and stays agape a moment after the shot
    let m = p + vec2(0.0, 22.0) * u;
    let open = 6.0 + 18.0 * (q.charge.max(q.recoil * 0.8));
    draw_ellipse(m.x, m.y, 30.0 * u, (open + 3.0) * u, 0.0, INK);
    draw_ellipse(m.x, m.y, 27.0 * u, open * u, 0.0, BLACK);
    // a vortex swirling inside the mouth
    for k in 0..12 {
        let f = (t * 0.8 + k as f32 / 12.0).fract();
        let a = k as f32 * 2.4 + f * 6.0;
        let vp = m + vec2(a.cos() * 22.0 * (1.0 - f), a.sin() * open * 0.8 * (1.0 - f)) * u;
        glow(g, vp, 9.0 * u, Color::new(1.0, 0.4, 0.9, f * 0.9));
    }
    glow(g, m, 26.0 * u, Color::new(1.0, 0.3, 0.8, 0.25 + 0.6 * q.charge));
    // jagged teeth, top and bottom rows
    for k in 0..7 {
        let fx = (k as f32 - 3.0) / 3.5;
        let x = m.x + fx * 24.0 * u;
        let lip = (1.0 - fx * fx).max(0.0).sqrt();
        let len = (6.0 + 2.0 * ((k * 7 % 3) as f32)) * u;
        let top = m.y - open * lip * u;
        let bot = m.y + open * lip * u;
        for (y0, dir) in [(top, 1.0f32), (bot, -1.0)] {
            let a = vec2(x - 3.2 * u, y0);
            let b = vec2(x + 3.2 * u, y0);
            let c = vec2(x, y0 + dir * len);
            draw_triangle(a - vec2(1.2 * u, 0.0), b + vec2(1.2 * u, 0.0), c + vec2(0.0, dir * 1.6 * u), INK);
            draw_triangle(a, b, c, c3(vec3(0.96, 0.92, 0.82), 1.0));
            draw_triangle(a, (a + b) * 0.5, c, c3(vec3(1.0, 1.0, 0.95), 1.0));
        }
    }
    for k in 0..7 {
        rock(k, true);
    }
}

// ---------------------------------------------------------------- final boss, forms 2 and 3
fn heart_body() -> Image {
    render(256, |x, y| {
        let r = (x * x + y * y).sqrt() / 0.88;
        let sd = (r - 1.0) * 0.88;
        if sd > 0.01 {
            return Vec4::ZERO;
        }
        let n = vec3(x / 0.88, y / 0.88, (1.0 - r * r).max(0.0).sqrt().max(0.1)).normalize();
        // raw, lumpy flesh
        let lump = fbm(n.x * 4.0 + 2.0, n.y * 4.0, 121);
        let mut c = cel(vec3(0.62, 0.08, 0.2) * (0.8 + 0.4 * lump), n);
        c += vec3(1.0, 0.3, 0.5) * 0.45 * (1.0 - n.z).powi(3);
        // glowing veins
        let v = fbm(n.x * 3.0 + n.z, n.y * 3.0 - n.z * 1.5, 122);
        let ridge = 1.0 - (v * 2.0 - 1.0).abs() * 7.0;
        c = c.lerp(vec3(1.0, 0.45, 0.75), smooth(0.3, 0.9, ridge) * 0.9);
        c = c.lerp(vec3(1.0, 0.9, 0.95), smooth(0.85, 1.0, ridge) * 0.6);
        inked(c, sd, 0.03)
    })
}

fn tyrant_corona() -> Image {
    render(256, |x, y| {
        let r = (x * x + y * y).sqrt();
        if r > 1.0 || r < 0.4 {
            return Vec4::ZERO;
        }
        let th = y.atan2(x);
        let ray = fbm(th.cos() * 7.0 + 2.0, th.sin() * 7.0, 131);
        let fine = fbm(th.cos() * 22.0, th.sin() * 22.0, 132);
        let reach = 0.5 + 0.5 * ray;
        let a = ((reach - r) / (reach - 0.4)).clamp(0.0, 1.0).powf(1.6) * (0.5 + 0.5 * fine);
        let c = vec3(1.0, 0.95, 0.85).lerp(vec3(1.0, 0.45, 0.1), smooth(0.42, 0.7, r)).lerp(vec3(0.8, 0.1, 0.2), smooth(0.65, 0.95, r));
        Vec4::new(c.x, c.y, c.z, a)
    })
}

fn eclipse_disk() -> Image {
    render(256, |x, y| {
        let r = (x * x + y * y).sqrt();
        if !(0.45..=1.0).contains(&r) {
            return Vec4::ZERO;
        }
        let th = y.atan2(x);
        let streak = fbm(th.cos() * 5.0 + r * 9.0, th.sin() * 5.0 + r * 9.0, 141);
        let t = (r - 0.45) / 0.55;
        let i = (1.0 - t).powf(1.5) * (0.5 + 0.8 * streak) * smooth(0.45, 0.5, r);
        let c = vec3(1.0, 0.95, 0.8).lerp(vec3(1.0, 0.5, 0.12), smooth(0.0, 0.4, t)).lerp(vec3(0.6, 0.08, 0.2), smooth(0.4, 1.0, t));
        Vec4::new(c.x, c.y, c.z, i.min(1.0))
    })
}

fn shardheart(bt: &BossTex, g: &Texture2D, q: &Pose, u: f32) {
    let (p, t) = (q.p, q.t);
    let rage = if q.enraged { 1.0 } else { 0.0 };
    // a double heartbeat
    let ph = (t * (1.1 + 0.6 * rage)).fract();
    let beat = (-((ph - 0.08) / 0.05).powi(2)).exp() + 0.7 * (-((ph - 0.24) / 0.05).powi(2)).exp();
    glow(g, p, (320.0 + 40.0 * beat) * u, Color::new(1.0, 0.15, 0.35, 0.3 + 0.2 * beat + 0.15 * q.charge));
    // four clawed tendrils whipping around
    for k in 0..4 {
        let base: f32 = [2.4, 0.74, 3.6, -0.5][k];
        let mut a = base;
        let mut pts = vec![p + vec2(base.cos(), base.sin()) * 30.0 * u];
        let mut rs = vec![9.0 * u];
        for i in 1..12 {
            a += (t * (2.2 + rage) + k as f32 * 1.7 - i as f32 * 0.45).sin() * 0.2;
            let l = *pts.last().unwrap();
            pts.push(l + vec2(a.cos(), a.sin()) * 7.0 * u);
            rs.push((9.0 - i as f32 * 0.62) * u);
        }
        limb(&pts, &rs, vec3(0.42, 0.06, 0.16), u);
        // hooked claws at the tip
        let tip = *pts.last().unwrap();
        let d = (tip - pts[pts.len() - 2]).normalize_or_zero();
        for c in [-0.7f32, 0.0, 0.7] {
            let cd = Vec2::from_angle(c).rotate(d);
            let side = vec2(-cd.y, cd.x);
            let a0 = tip + side * 2.5 * u;
            let a1 = tip - side * 2.5 * u;
            let pt = tip + cd * 11.0 * u + side * 3.0 * u;
            draw_triangle(a0 + side * 1.5 * u, a1 - side * 1.5 * u, pt + cd * 1.8 * u, INK);
            draw_triangle(a0, a1, pt, c3(vec3(0.95, 0.88, 0.8), 1.0));
        }
    }
    // shards of the old shell, orbiting; the far ones first
    let shard = |k: usize, front: bool| {
        let a = t * (0.6 + 0.5 * rage) + k as f32 * TAU / 8.0;
        if (a.sin() > 0.0) != front {
            return None;
        }
        let pull = 1.0 - 0.25 * q.charge;
        let c = p + vec2(a.cos() * 70.0, a.sin() * 46.0 - 4.0) * u * pull;
        let rot = t * (1.0 + 0.3 * k as f32) + k as f32;
        let s = (1.0 + 0.12 * a.sin()) * u * (0.85 + 0.3 * hash2(k as i32, 0, 77));
        let v = |x: f32, y: f32| c + Vec2::from_angle(rot).rotate(vec2(x, y)) * s;
        let pts = [v(0.0, -15.0), v(10.0, -3.0), v(5.0, 14.0), v(-9.0, 7.0), v(-6.0, -6.0)];
        let ctr = c;
        for i in 0..5 {
            let (a0, a1) = (pts[i], pts[(i + 1) % 5]);
            let gr = |v: Vec2| ctr + (v - ctr) * 1.18;
            draw_triangle(ctr, gr(a0), gr(a1), INK);
        }
        for i in 0..5 {
            let (a0, a1) = (pts[i], pts[(i + 1) % 5]);
            let lit = ((a0 + a1) * 0.5 - ctr).normalize_or_zero().dot(vec2(-0.6, -0.8));
            draw_triangle(ctr, a0, a1, c3(vec3(0.2, 0.1, 0.28) * (0.8 + 0.5 * lit.max(0.0)), 1.0));
        }
        // glowing fissure across the shard
        draw_line(pts[0].x, pts[0].y, pts[2].x, pts[2].y, 3.5 * u, c3(vec3(1.0, 0.3, 0.75), 0.5));
        draw_line(pts[0].x, pts[0].y, pts[2].x, pts[2].y, 1.2 * u, c3(vec3(1.0, 0.85, 0.95), 1.0));
        Some(c)
    };
    for k in 0..8 {
        shard(k, false);
    }
    // the raw heart
    let hs = 100.0 * u * (1.0 + 0.06 * beat);
    sprite(&bt.heart, p, hs);
    glow(g, p, hs * 0.9, Color::new(1.0, 0.3, 0.5, 0.15 + 0.25 * beat));
    // veins radiating from the great eye
    for i in 0..10 {
        let a = i as f32 * TAU / 10.0 + 0.3;
        let mut l = p + vec2(a.cos(), a.sin()) * 22.0 * u;
        let mut aa = a;
        for j in 0..3 {
            aa += ((i * 7 + j * 3) % 5) as f32 * 0.12 - 0.24;
            let n = l + vec2(aa.cos(), aa.sin()) * 7.0 * u;
            draw_line(l.x, l.y, n.x, n.y, (2.0 - j as f32 * 0.5) * u, c3(vec3(0.35, 0.02, 0.08), 1.0));
            l = n;
        }
    }
    let iris = if q.enraged { vec3(1.0, 0.85, 0.2) } else { vec3(1.0, 0.25, 0.2) };
    eye(p, 20.0 * u, q.aim, 0.9 + 0.1 * q.charge, vec3(1.0, 0.92, 0.85), iris, 0.14 + 0.3 * q.charge, u, g, Some(c3(iris, 0.4 + 0.5 * q.charge)));
    // lightning leaping from the heart to the near shards
    for k in 0..8 {
        if let Some(c) = shard(k, true) {
            let flick = (t * 9.0 + k as f32 * 0.37).fract();
            if flick < 0.35 + 0.4 * q.charge {
                let seed = (t * 9.0 + k as f32 * 0.37).floor() as i32;
                let from = p + (c - p).normalize_or_zero() * 44.0 * u;
                let mut last = from;
                for j in 1..=5 {
                    let f = j as f32 / 5.0;
                    let off = if j < 5 { (hash2(seed, j, k as i32) - 0.5) * 14.0 * u } else { 0.0 };
                    let d = (c - from).normalize_or_zero();
                    let n = from.lerp(c, f) + vec2(-d.y, d.x) * off;
                    draw_line(last.x, last.y, n.x, n.y, 4.0 * u, Color::new(1.0, 0.3, 0.7, 0.45));
                    draw_line(last.x, last.y, n.x, n.y, 1.3 * u, Color::new(1.0, 0.9, 1.0, 1.0));
                    last = n;
                }
            }
        }
    }
}

fn tyrant(bt: &BossTex, g: &Texture2D, q: &Pose, u: f32) {
    let (p, t) = (q.p, q.t);
    let rage = if q.enraged { 1.0 } else { 0.0 };
    let pulse = 0.5 + 0.5 * (t * (2.5 + 3.0 * rage)).sin();
    glow(g, p, 380.0 * u, Color::new(1.0, 0.35, 0.1, 0.3 + 0.12 * pulse + 0.15 * q.charge));
    // a fiery ring tilted behind it, with sparks racing round
    let tilt = 0.32;
    draw_texture_ex(&bt.disk, p.x - 135.0 * u, p.y - 135.0 * tilt * u, WHITE, DrawTextureParams { dest_size: Some(vec2(270.0 * u, 270.0 * tilt * u)), ..Default::default() });
    let spark = |front: bool| {
        for k in 0..20 {
            let a = t * (1.2 + 0.05 * (k % 5) as f32) + k as f32 * TAU / 20.0;
            if (a.sin() > 0.0) != front {
                continue;
            }
            let rr = (78.0 + 40.0 * hash2(k, 1, 91)) * u;
            let sp = p + vec2(a.cos() * rr, a.sin() * rr * tilt);
            glow(g, sp, 10.0 * u, Color::new(1.0, 0.8, 0.5, 0.9));
        }
    };
    spark(false);
    // matter spiralling in
    for k in 0..18 {
        let ph = (t * 0.35 + k as f32 * 0.6180339).fract();
        let a = k as f32 * 2.1 - ph * 4.0;
        let rr = (150.0 * (1.0 - ph).powf(0.8) + 40.0) * u;
        glow(g, p + vec2(a.cos(), a.sin()) * rr, (6.0 + 6.0 * ph) * u, Color::new(1.0, 0.55 + 0.4 * ph, 0.3, 0.8 * ph));
    }
    // four plasma arms with claws, flung wide on the wind-up
    for k in 0..4 {
        let side = if k % 2 == 0 { -1.0f32 } else { 1.0 };
        let low = if k < 2 { 1.0f32 } else { -1.0 };
        let spread = 0.25 + 0.35 * q.charge;
        let base = if side < 0.0 { PI } else { 0.0 } + side * low * (0.45 + spread);
        let root = p + vec2(base.cos(), base.sin()) * 38.0 * u;
        let flex = (t * (1.6 + rage) + k as f32 * 1.3).sin();
        let elbow = root + Vec2::from_angle(base - side * low * 0.3 * flex) * 34.0 * u;
        let hand = elbow + Vec2::from_angle(base + side * low * (0.8 + 0.3 * flex)) * 30.0 * u;
        limb(&[root, elbow], &[9.0 * u, 7.0 * u], vec3(0.1, 0.06, 0.12), u);
        limb(&[elbow, hand], &[7.0 * u, 5.0 * u], vec3(0.1, 0.06, 0.12), u);
        // molten veins along the arm
        for (a, b) in [(root, elbow), (elbow, hand)] {
            draw_line(a.x, a.y, b.x, b.y, 2.0 * u, Color::new(1.0, 0.45, 0.1, 0.9));
        }
        ball(elbow, 6.5 * u, vec3(0.16, 0.1, 0.16), u);
        let d = (hand - elbow).normalize_or_zero();
        for c in [-0.6f32, 0.0, 0.6] {
            let cd = Vec2::from_angle(c + 0.25 * flex * side).rotate(d);
            let sd = vec2(-cd.y, cd.x);
            let tip = hand + cd * (14.0 + 4.0 * q.charge) * u + sd * 4.0 * u;
            draw_triangle(hand + sd * 4.0 * u, hand - sd * 4.0 * u, tip + cd * 2.0 * u, INK);
            draw_triangle(hand + sd * 2.6 * u, hand - sd * 2.6 * u, tip, c3(vec3(0.25, 0.08, 0.1), 1.0));
            glow(g, tip, 10.0 * u, Color::new(1.0, 0.4, 0.1, 0.9));
        }
    }
    // crown of jagged spikes
    for k in 0..9 {
        let a = -PI / 2.0 + (k as f32 - 4.0) * 0.27;
        let len = (26.0 + 14.0 * ((k * 5 % 4) as f32) / 3.0 + 6.0 * rage) * u * (1.0 - (k as f32 - 4.0).abs() * 0.05);
        let d = vec2(a.cos(), a.sin());
        let sd = vec2(-d.y, d.x);
        let b0 = p + d * 40.0 * u;
        let tip = p + d * (40.0 * u + len);
        draw_triangle(b0 + sd * 8.0 * u, b0 - sd * 8.0 * u, tip + d * 2.5 * u, INK);
        draw_triangle(b0 + sd * 6.0 * u, b0 - sd * 6.0 * u, tip, c3(vec3(0.12, 0.07, 0.14), 1.0));
        draw_triangle(b0 + sd * 6.0 * u, b0 + sd * 2.0 * u, tip, c3(vec3(1.0, 0.4, 0.12), 0.85));
    }
    // the eclipsed sun: black disc, blazing corona, a bright 'diamond' on the rim
    let cs = (220.0 + 24.0 * pulse + 36.0 * rage) * u;
    glow(g, p, cs * 0.75, Color::new(1.0, 0.5, 0.15, 0.55));
    draw_texture_ex(&bt.corona, p.x - cs / 2.0, p.y - cs / 2.0, WHITE, DrawTextureParams { dest_size: Some(vec2(cs, cs)), rotation: t * 0.1, ..Default::default() });
    draw_texture_ex(&bt.corona, p.x - cs * 0.42, p.y - cs * 0.42, Color::new(1.0, 1.0, 1.0, 0.9), DrawTextureParams { dest_size: Some(vec2(cs * 0.84, cs * 0.84)), rotation: -t * 0.17 + 1.0, ..Default::default() });
    draw_circle(p.x, p.y, 44.0 * u, BLACK);
    draw_circle_lines(p.x, p.y, 44.0 * u, 3.0 * u, Color::new(1.0, 0.75 + 0.2 * rage, 0.45 + 0.4 * rage, 1.0));
    let da = t * 0.4;
    let dia = p + vec2(da.cos(), da.sin()) * 44.0 * u;
    glow(g, dia, 40.0 * u, Color::new(1.0, 0.95, 0.85, 0.9));
    draw_circle(dia.x, dia.y, 2.6 * u, WHITE);
    // slit eyes, white-hot
    let look = (q.aim - p).normalize_or_zero() * 3.0 * u;
    for sx in [-1.0f32, 1.0] {
        // slanted down toward the middle: a scowl
        let e = p + vec2(sx * 16.0, -10.0) * u + look;
        glow(g, e, (40.0 + 24.0 * q.charge) * u, Color::new(1.0, 0.3, 0.05, 0.9));
        draw_ellipse(e.x, e.y, 15.0 * u, 4.6 * u, -sx * 28.0, Color::new(1.0, 0.45, 0.12, 1.0));
        draw_ellipse(e.x, e.y, 11.5 * u, 2.4 * u, -sx * 28.0, Color::new(1.0, 0.97, 0.88, 1.0));
        // a heavy dark brow cutting across the glow
        let b = e + vec2(sx * 1.0, -7.0) * u;
        let d = Vec2::from_angle((-sx * 28.0f32).to_radians());
        draw_line(b.x - d.x * 17.0 * u, b.y - d.y * 17.0 * u, b.x + d.x * 17.0 * u, b.y + d.y * 17.0 * u, 5.0 * u, BLACK);
    }
    // vortex maw: teeth wound on a spiral, turning inward
    let m = p + vec2(0.0, 19.0) * u;
    let open = 0.75 + 0.35 * q.charge.max(q.recoil);
    glow(g, m, 70.0 * u * open, Color::new(1.0, 0.3, 0.05, 0.7));
    draw_ellipse(m.x, m.y, 28.0 * u * open, 13.0 * u * open, 0.0, Color::new(1.0, 0.35, 0.08, 1.0));
    draw_ellipse(m.x, m.y, 25.0 * u * open, 10.5 * u * open, 0.0, BLACK);
    for i in 0..22 {
        let f = i as f32 / 22.0;
        let a = f * TAU * 2.0 - t * 2.0;
        let rr = (1.0 - f * 0.85) * open;
        let tp = m + vec2(a.cos() * 23.0, a.sin() * 9.5) * rr * u;
        let inward = (m - tp).normalize_or_zero();
        let sd = vec2(-inward.y, inward.x);
        let sz = (4.0 - f * 2.5) * u;
        draw_triangle(tp + sd * sz * 0.6, tp - sd * sz * 0.6, tp + inward * sz * 1.6, c3(vec3(0.98, 0.9, 0.8) * (1.0 - f * 0.6), 1.0));
    }
    glow(g, m, 20.0 * u, Color::new(1.0, 0.4, 0.1, 0.4 + 0.5 * q.charge));
    spark(true);
}
