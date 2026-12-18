// The shooter: a space rail-cannon turret seen from above, built procedurally like
// the meteors (supersampled, shaded, textured). Three layers:
//  - base: a fixed armoured mount with an energy ring, vents and running lights,
//  - carriage: two armoured pods with fins, energy strips and a power conduit (turns to aim),
//  - barrel: gunmetal rail barrel with glowing magnetic coils, a power core and a
//    vented muzzle shroud (recoils).
// Rotating layers are lit from straight above so they look right at any angle.
use crate::tex::{fbm, render, tex_from};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Half-size of the rotating layers in world px (texture -1..1 maps to ±this).
pub const CANNON_HALF: f32 = 56.0;
/// Distance from the pivot to the muzzle, in world px.
pub const MUZZLE: f32 = CANNON_HALF * 0.97;

pub struct Cannon {
    pub base: Texture2D,
    pub carriage: Texture2D,
    pub barrel: Texture2D,
    /// Inside of the slot cut along the barrel (drawn under the next marble).
    pub bore: Texture2D,
}

fn v4(c: Vec3, a: f32) -> Vec4 {
    Vec4::new(c.x.clamp(0.0, 1.0), c.y.clamp(0.0, 1.0), c.z.clamp(0.0, 1.0), a.clamp(0.0, 1.0))
}

/// Dark gunmetal armour, lit by `lit` (0..1 facing the light).
fn metal(lit: f32) -> Vec3 {
    vec3(0.035, 0.04, 0.055).lerp(vec3(0.50, 0.55, 0.64), lit.clamp(0.0, 1.0))
}

/// Deep navy painted armour panels.
fn armour(lit: f32) -> Vec3 {
    vec3(0.03, 0.04, 0.08).lerp(vec3(0.24, 0.30, 0.44), lit.clamp(0.0, 1.0))
}

/// Brass trim, matching the lily pads and the gold of the HUD.
fn brass(lit: f32) -> Vec3 {
    vec3(0.22, 0.13, 0.05).lerp(vec3(1.0, 0.80, 0.45), lit.clamp(0.0, 1.0).powf(0.8))
}

/// Cyan energy, `t` 0 (edge) .. 1 (white-hot core).
fn energy(t: f32) -> Vec3 {
    let t = t.clamp(0.0, 1.0);
    vec3(0.05, 0.35, 0.85).lerp(vec3(0.45, 0.92, 1.0), (t * 1.6).min(1.0)).lerp(vec3(0.92, 1.0, 1.0), ((t - 0.6) * 2.5).max(0.0))
}

/// Fine brushed-metal streaks running along x (or y).
fn brushed(x: f32, y: f32, seed: i32, along_x: bool) -> f32 {
    let (a, b) = if along_x { (x, y) } else { (y, x) };
    0.88 + 0.16 * fbm(a * 3.0, b * 60.0, seed) + 0.06 * fbm(x * 12.0, y * 12.0, seed + 5)
}

/// Rounded-top shading for a plate: 1 in the middle, darker at the edges.
fn bevel(dist_to_edge: f32, w: f32) -> f32 {
    let t = (dist_to_edge / w).clamp(0.0, 1.0);
    0.5 + 0.5 * (1.0 - (1.0 - t).powf(2.0))
}

/// A brass hex-head bolt of radius `r` at `c`, lit from the top left.
fn hexbolt(p: Vec2, c: Vec2, r: f32) -> Option<Vec4> {
    let q = (p - c).abs();
    let d = (q.x * 0.866 + q.y * 0.5).max(q.y) / r;
    if d < 0.62 {
        // the flat top with a socket
        let lit = 0.75 - 0.25 * ((p - c).x + (p - c).y) / r;
        let sock = (p - c).length() / r < 0.26;
        Some(v4(if sock { Vec3::splat(0.05) } else { brass(lit) }, 1.0))
    } else if d < 1.0 {
        // chamfered sides: bright facing the light, dark away
        let n = (p - c).normalize_or_zero();
        let lit = 0.45 - 0.45 * (n.x + n.y) * 0.7;
        Some(v4(brass(lit), 1.0))
    } else if d < 1.3 {
        Some(v4(Vec3::splat(0.02), 0.75))
    } else {
        None
    }
}

fn make_base() -> Image {
    let light = vec3(-0.45, -0.6, 0.66).normalize();
    render(160, move |x, y| {
        let p = vec2(x, y);
        let d = p.length();
        if d > 1.0 {
            return Vec4::ZERO;
        }
        let a = y.atan2(x);
        // outer armour collar in 12 segments, rolled over at the edge
        if d > 0.86 {
            let t = (d - 0.86) / 0.14;
            let nrm = vec3(x / d * (t - 0.4) * 1.8, y / d * (t - 0.4) * 1.8, 1.0).normalize();
            let lit = nrm.dot(light).max(0.0);
            let mut c = metal(0.12 + 0.75 * lit) * brushed(a * 3.0, d, 3, false) + Vec3::splat(lit.powf(30.0) * 0.45);
            let seg = (a / TAU * 12.0).rem_euclid(1.0);
            let seam = seg.min(1.0 - seg) * TAU / 12.0 * d;
            if seam < 0.008 {
                c *= 0.25;
            }
            // a bolt either side of each seam, and a running light in every other segment
            for k in 0..12 {
                let sa = k as f32 * TAU / 12.0;
                for off in [-0.07f32, 0.07] {
                    if let Some(b) = hexbolt(p, vec2((sa + off).cos(), (sa + off).sin()) * 0.93, 0.03) {
                        return b;
                    }
                }
                if k % 2 == 0 {
                    let la = sa + TAU / 24.0;
                    let lp = vec2(la.cos(), la.sin()) * 0.93;
                    let ld = (p - lp).length() / 0.026;
                    if ld < 1.0 {
                        return v4(vec3(1.0, 0.7, 0.3).lerp(Vec3::ONE, (1.0 - ld) * 0.7), 1.0);
                    }
                }
            }
            return v4(c, 1.0);
        }
        // the glowing energy ring the turret floats on
        if d > 0.79 {
            let t = 1.0 - ((d - 0.825) / 0.035).abs();
            let c = if (d - 0.825).abs() < 0.035 { energy(t) } else { Vec3::splat(0.02) };
            return v4(c, 1.0);
        }
        // recessed vent ring: radial slots with a faint glow at the bottom
        if d > 0.66 {
            let slot = (a / TAU * 32.0).rem_euclid(1.0);
            let inslot = (slot - 0.5).abs() < 0.22 && d > 0.69 && d < 0.76;
            let c = if inslot {
                Vec3::splat(0.015) + energy(0.2) * 0.35 * (1.0 - ((d - 0.725) / 0.035).abs())
            } else {
                let r = 1.0 - ((d - 0.725) / 0.065).abs();
                metal(0.1 + 0.35 * r) * (0.9 + 0.2 * (-(x + y) * 0.5))
            };
            return v4(c, 1.0);
        }
        // brass trim ring
        if d > 0.6 {
            let lit = 1.0 - ((d - 0.63) / 0.03).abs();
            return v4(brass(0.25 + 0.75 * lit - 0.15 * (x + y)), 1.0);
        }
        // the deck: navy armour plates in hexagons, panel lines and a dished centre
        let hp = p * 6.0;
        let hy = hp.y / 0.866;
        let row = hy.floor();
        let hx = hp.x + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
        let fx = hx.fract() - 0.5;
        let fy = hy.fract() - 0.5;
        let edge = 0.5 - fx.abs().max(fy.abs() * 0.95);
        let mut c = armour(0.35 + 0.4 * (1.0 - d / 0.6) + 0.15 * (-(x + y))) * (0.92 + 0.12 * fbm(hx.floor(), row, 21));
        if edge < 0.06 {
            c *= 0.45;
        }
        v4(c, 1.0)
    })
}

fn make_carriage() -> Image {
    render(192, |x, y| {
        let p = vec2(x, y);
        let ay = y.abs();
        let mut out = Vec4::ZERO;
        // the power conduit across the turret (under everything): a tube with a glowing core
        if x.abs() < 0.06 && ay < 0.72 {
            let n = x / 0.06;
            let c = if n.abs() < 0.3 { energy(1.0 - n.abs() / 0.3) } else { metal(0.2 + 0.7 * (1.0 - n * n)) };
            out = v4(c, 1.0);
        }
        // back plate joining the two pods
        if x > -0.62 && x < -0.46 && ay < 0.5 {
            let e = (x + 0.62).min(-0.46 - x).min(0.5 - ay);
            let mut c = metal(0.55 * bevel(e, 0.05)) * brushed(x, y, 9, false);
            // three heat-sink ribs
            if ((y * 14.0).rem_euclid(1.0) - 0.5).abs() < 0.12 && ay < 0.42 && e > 0.03 {
                c *= 0.45;
            }
            if e < 0.008 {
                c *= 0.3;
            }
            out = v4(c, 1.0);
        }
        // armoured side pods (the shoulders of the turret), chamfered at the corners
        let (px0, px1, py0, py1) = (-0.58, 0.18, 0.42, 0.7);
        let ch = 0.1; // chamfer
        let inside = x > px0 && x < px1 && ay > py0 && ay < py1 && (x - px0) + (py1 - ay) > ch && (px1 - x) + (py1 - ay) > ch;
        if inside {
            let e = (x - px0).min(px1 - x).min(ay - py0).min(py1 - ay).min(((x - px0) + (py1 - ay) - ch) * 0.7).min(((px1 - x) + (py1 - ay) - ch) * 0.7);
            let roll = 1.0 - (((ay - 0.56) / 0.14).abs()).powf(2.0);
            let mut c = armour(0.2 + 0.6 * roll) * bevel(e, 0.05) * brushed(x, y, 11, true);
            // panel seams across the pod
            for sx in [-0.28f32, -0.02] {
                if (x - sx).abs() < 0.006 {
                    c *= 0.3;
                }
            }
            // cooling fins at the back of the pod
            if x > -0.52 && x < -0.34 && ay > 0.46 && ay < 0.66 {
                let f = ((x * 40.0).rem_euclid(1.0) - 0.5).abs();
                c = if f < 0.18 { Vec3::splat(0.03) + energy(0.1) * 0.25 } else { metal(0.3 + 0.5 * roll) };
            }
            // a glowing energy strip down the outer edge
            if ay > 0.615 && ay < 0.645 && x > -0.24 && x < 0.08 {
                c = energy(1.0 - ((ay - 0.63) / 0.015).abs());
            }
            // brass hex bolts at the corners
            for b in [vec2(-0.16, 0.48), vec2(0.1, 0.48)] {
                if let Some(v) = hexbolt(vec2(x, ay), b, 0.032) {
                    return v;
                }
            }
            // amber running light at the front of each pod
            let ld = (vec2(x, ay) - vec2(0.12, 0.6)).length() / 0.026;
            if ld < 1.0 {
                return v4(vec3(1.0, 0.68, 0.28).lerp(Vec3::ONE, (1.0 - ld) * 0.7), 1.0);
            }
            if e < 0.008 {
                c *= 0.3;
            }
            out = v4(c, 1.0);
        }
        // small thruster nozzles on the outside of the pods
        let nz = (vec2(x, ay) - vec2(-0.2, 0.74)).length();
        if nz < 0.055 && ay > 0.7 {
            let t = nz / 0.055;
            let c = if t < 0.5 { energy(0.5 - t) * 0.8 } else { metal(0.6 * (1.0 - t) + 0.2) };
            out = v4(c, 1.0);
        }
        let _ = p;
        out
    })
}

/// The slot cut along the top of the barrel: x range and half-width (texture units).
pub const SLOT_X0: f32 = -0.32;
pub const SLOT_X1: f32 = 0.74;
pub const SLOT_W: f32 = 0.2;
/// Where the next marble rests in the slot (texture units along the barrel).
pub const SLOT_BALL: f32 = 0.16;

/// Signed distance to the slot outline (negative inside), with rounded ends.
fn slot_sd(x: f32, y: f32) -> f32 {
    let cx = x.clamp(SLOT_X0 + SLOT_W, SLOT_X1 - SLOT_W);
    vec2(x - cx, y).length() - SLOT_W
}

fn make_bore() -> Image {
    render(192, |x, y| {
        let sd = slot_sd(x, y);
        if sd > 0.02 {
            return Vec4::ZERO;
        }
        // the magnetic rail channel: dark walls, glowing guide rails along the floor
        let t = (y.abs() / (SLOT_W + 0.02)).clamp(0.0, 1.0);
        let floor = (1.0 - t * t).sqrt();
        let mut c = vec3(0.01, 0.015, 0.03).lerp(vec3(0.08, 0.12, 0.2), floor) * (0.85 + 0.3 * fbm(x * 10.0, y * 10.0, 71));
        if (y.abs() - 0.09).abs() < 0.014 {
            c = energy(0.7 - (y.abs() - 0.09).abs() * 20.0);
        }
        // cross ribs every so often
        if ((x * 12.0).rem_euclid(1.0) - 0.5).abs() < 0.06 && y.abs() < 0.075 {
            c = vec3(0.12, 0.14, 0.18);
        }
        v4(c, 1.0)
    })
}

/// Magnetic coils around the barrel: (centre, half-width).
const COILS: [(f32, f32); 3] = [(-0.3, 0.05), (0.06, 0.045), (0.42, 0.04)];

/// Radius of the barrel at position x along it (0 = not barrel).
fn barrel_r(x: f32) -> f32 {
    if !(-0.6..=0.97).contains(&x) {
        return 0.0;
    }
    // a heavy breech block, then a slim rail barrel
    let t = ((x + 0.6) / 1.4).clamp(0.0, 1.0);
    let mut r = 0.32 - 0.07 * t;
    if x < -0.44 {
        r = 0.39;
    }
    for (c, w) in COILS {
        if (x - c).abs() < w {
            r += 0.04;
        }
    }
    // muzzle shroud
    if x > 0.76 {
        let s = ((x - 0.76) / 0.1).clamp(0.0, 1.0);
        r += 0.08 * (s * PI * 0.5).sin();
    }
    r
}

fn make_barrel() -> Image {
    render(192, |x, y| {
        let p = vec2(x, y);
        // the power core at the back: a glowing orb in a brass cradle
        let core = (p - vec2(-0.72, 0.0)).length();
        if core < 0.13 {
            let t = core / 0.13;
            if t < 0.72 {
                let z = (1.0 - (t / 0.72).powi(2)).max(0.0).sqrt();
                return v4(energy(0.35 + 0.65 * z) + Vec3::splat((z.powf(8.0)) * 0.2), 1.0);
            }
            let q = (p - vec2(-0.72, 0.0)).normalize_or_zero();
            return v4(brass(0.5 - 0.4 * (q.x + q.y) * 0.7), 1.0);
        }
        let r = barrel_r(x);
        if r <= 0.0 || y.abs() > r {
            return Vec4::ZERO;
        }
        // the slot is a hole: the bore layer and the next marble show through
        let sd = slot_sd(x, y);
        if sd < 0.0 {
            return Vec4::ZERO;
        }
        let ny = y / r;
        let nz = (1.0 - ny * ny).sqrt();
        let coil = COILS.iter().find(|(c, w)| (x - c).abs() < *w).copied();
        let mut c = if let Some((cc, w)) = coil {
            // brass coil windings with a glowing gap in the middle
            let u = (x - cc) / w;
            if u.abs() < 0.22 {
                energy(1.0 - u.abs() / 0.22 * 0.6) * (0.6 + 0.4 * nz)
            } else {
                let wind = 0.85 + 0.15 * ((y * 90.0).sin() * 0.5 + 0.5);
                brass(0.15 + 0.85 * nz) * wind
            }
        } else if x < -0.44 {
            // breech block: armour with a panel line
            let mut c = armour(0.2 + 0.75 * nz) * brushed(x, y, 13, true);
            if (x + 0.52).abs() < 0.006 {
                c *= 0.3;
            }
            c
        } else {
            metal(0.15 + 0.8 * nz) * brushed(x, y, 17, true)
        };
        // glowing lip along the cut, with a dark line where it drops away
        if sd < 0.035 {
            let lip = 1.0 - sd / 0.035;
            c = c.lerp(energy(0.8), lip * 0.6);
            if sd < 0.008 {
                c *= 0.3;
            }
            return v4(c, 1.0);
        }
        // polished highlight along the top and a cool rim light low down
        c += vec3(0.75, 0.85, 1.0) * (nz.powf(40.0) * 0.45) + vec3(0.2, 0.5, 0.9) * (1.0 - ((ny.abs() - 0.82) / 0.1).abs()).max(0.0) * 0.12;
        // shadowed steps where the radius changes
        let step = (barrel_r(x - 0.012) - barrel_r(x + 0.012)).abs();
        if step > 0.01 {
            c *= 0.4;
        }
        // muzzle shroud: vents, an energy ring, and the dark emitter face
        if x > 0.78 {
            if (x - 0.84).abs() < 0.015 {
                c = energy(1.0 - (x - 0.84).abs() / 0.015) * (0.5 + 0.5 * nz);
            } else if x > 0.95 {
                c *= 0.45;
            } else if x > 0.87 && ((y * 22.0).rem_euclid(1.0) - 0.5).abs() < 0.16 {
                c *= 0.35;
            }
        }
        v4(c, 1.0)
    })
}

pub fn make_cannon() -> Cannon {
    Cannon { base: tex_from(&make_base()), carriage: tex_from(&make_carriage()), barrel: tex_from(&make_barrel()), bore: tex_from(&make_bore()) }
}

fn layer(t: &Texture2D, c: Vec2, half: f32, rot: f32, col: Color) {
    let size = vec2(half * 2.0, half * 2.0);
    draw_texture_ex(t, c.x - half, c.y - half, col, DrawTextureParams { dest_size: Some(size), rotation: rot, ..Default::default() });
}

/// Draw the cannon at screen point `sp`, aiming `angle`, world→screen scale `sc`.
/// `recoil` 0..1 slides the barrel back after a shot.
#[allow(dead_code)]
pub fn draw_cannon(c: &Cannon, sp: Vec2, angle: f32, sc: f32, base_r: f32, recoil: f32) {
    draw_cannon_with(c, sp, angle, sc, base_r, recoil, |_| {});
}

/// Like `draw_cannon`, but calls `inside(slot_centre)` after the bore and
/// before the barrel, so a marble drawn there sits inside the cut.
pub fn draw_cannon_with(c: &Cannon, sp: Vec2, angle: f32, sc: f32, base_r: f32, recoil: f32, inside: impl FnOnce(Vec2)) {
    let dir = vec2(angle.cos(), angle.sin());
    let shadow = Color::new(0.0, 0.0, 0.0, 0.45);
    let off = vec2(4.0, 8.0) * sc;
    layer(&c.base, sp + off * 0.6, base_r * sc, 0.0, shadow);
    layer(&c.base, sp, base_r * sc, 0.0, WHITE);
    let h = CANNON_HALF * sc;
    layer(&c.carriage, sp + off, h, angle, shadow);
    layer(&c.carriage, sp, h, angle, WHITE);
    let bp = sp - dir * recoil * 7.0 * sc;
    layer(&c.barrel, bp + off, h, angle, shadow);
    layer(&c.bore, bp, h, angle, WHITE);
    inside(bp + dir * SLOT_BALL * h);
    layer(&c.barrel, bp, h, angle, WHITE);
}
