// The landing pads of the hop levels: small hovering orbital platforms seen from
// above. Gunmetal deck plating with seams and rivets, an armoured ember-gold rim
// with eight docking clamps (matching the rails and gates), a painted landing
// ring and a recessed lens at the centre. Lights, holo rings and the hover glow
// are drawn live on top in `draw_pad`.
use crate::tex::{fbm, render, tex_from, Tex};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

pub struct PadTex {
    pub deck: Texture2D,
}

/// Height of the platform at (x, y) in -1..1; below -0.5 is empty space.
fn height(x: f32, y: f32) -> f32 {
    let r = (x * x + y * y).sqrt();
    let a = y.atan2(x);
    // eight docking clamps stick out of the rim
    let seg = TAU / 8.0;
    let ca = ((a + seg / 2.0).rem_euclid(seg) - seg / 2.0).abs(); // angle from nearest clamp
    let clamp = ca < 0.15 && r > 0.78 && r < 0.995;
    if r > 0.93 && !clamp {
        return -1.0;
    }
    if clamp {
        // bevelled block, highest in the middle
        let edge = ((0.15 - ca) / 0.05).min((0.995 - r) / 0.04).min(1.0);
        return 0.62 + 0.18 * edge;
    }
    if r > 0.84 {
        // armoured rim, rounded on top
        let t = (r - 0.84) / 0.09;
        return 0.55 + 0.15 * (t * PI).sin();
    }
    if r > 0.80 {
        return 0.22; // groove
    }
    if r > 0.30 {
        // deck plating: radial seams every 30 degrees and one ring seam
        let pa = ((a + TAU / 24.0).rem_euclid(TAU / 12.0) - TAU / 24.0).abs() * r;
        let mut h = 0.45;
        if pa < 0.012 || (r - 0.56).abs() < 0.008 {
            h -= 0.08;
        }
        // rivets near each plate's corners
        for rr in [0.36f32, 0.74] {
            let ra = (a + TAU / 24.0).rem_euclid(TAU / 12.0) - TAU / 24.0;
            for off in [-0.17f32, 0.17] {
                let d = vec2(r * ra.cos(), r * ra.sin()).distance(vec2(rr * off.cos(), rr * off.sin()));
                if d < 0.022 {
                    h += 0.06 * (1.0 - d / 0.022);
                }
            }
        }
        return h;
    }
    if r > 0.27 {
        return 0.55; // collar round the lens
    }
    0.28 // recessed lens well
}

fn make_deck() -> Image {
    render(256, |x, y| {
        let h = height(x, y);
        if h < -0.5 {
            return Vec4::ZERO;
        }
        let r = (x * x + y * y).sqrt();
        let a = y.atan2(x);
        let e = 0.01;
        let hx = (height(x + e, y).max(0.0) - height(x - e, y).max(0.0)) / (2.0 * e);
        let hy = (height(x, y + e).max(0.0) - height(x, y - e).max(0.0)) / (2.0 * e);
        let n = vec3(-hx * 0.3, -hy * 0.3, 1.0).normalize();
        let l = vec3(-0.5, -0.6, 0.62).normalize();
        let v = Vec3::Z;
        let diff = n.dot(l).max(0.0);
        let refl = 2.0 * n.dot(v) * n - v;
        let env = 0.45 + 0.8 * ((-refl.y) * 0.5 + 0.5).powf(1.6);
        let spec = (2.0 * n.dot(l) * n - l).dot(v).max(0.0).powf(36.0);
        let rim = r > 0.80;
        let (lo, hi) = if rim {
            (vec3(0.42, 0.16, 0.05), vec3(1.0, 0.68, 0.34)) // ember gold, like the rails
        } else if r < 0.27 {
            (vec3(0.02, 0.05, 0.10), vec3(0.10, 0.28, 0.42)) // dark glassy lens
        } else {
            (vec3(0.10, 0.11, 0.15), vec3(0.50, 0.55, 0.64)) // gunmetal plating
        };
        let mut c = lo.lerp(hi, (0.3 + 0.6 * diff).min(1.0)) * env;
        c += vec3(1.0, 0.96, 0.9) * spec * if rim { 0.9 } else { 0.55 };
        if !rim && r >= 0.30 {
            // brushed, slightly weathered plates
            c *= 0.9 + 0.14 * fbm(a * 40.0, r * 3.0, 611) - 0.08 * fbm(x * 9.0, y * 9.0, 612);
            // painted landing ring: twelve dashes, amber
            let dash = ((a / TAU * 12.0).rem_euclid(1.0) - 0.5).abs() < 0.3;
            if (r - 0.66).abs() < 0.03 && dash {
                c = c.lerp(vec3(1.0, 0.62, 0.18) * (0.55 + 0.45 * diff), 0.65);
            }
            // hazard chevrons on the collar side of the plates, pointing in
            let ca = ((a + TAU / 8.0).rem_euclid(TAU / 4.0) - TAU / 8.0).abs() * r;
            let chev = r > 0.36 && r < 0.50 && (ca - (r - 0.36) * 0.6).abs() < 0.02;
            if chev {
                c = c.lerp(vec3(0.9, 0.92, 1.0) * (0.5 + 0.5 * diff), 0.6);
            }
        }
        if r < 0.27 {
            // a faint lens sheen
            c += vec3(0.3, 0.6, 0.9) * (1.0 - r / 0.27).powf(2.0) * 0.25;
        }
        // dark contact shadow at seams of the rim and lens
        if (r - 0.80).abs() < 0.012 || (r - 0.27).abs() < 0.01 {
            c *= 0.45;
        }
        Vec4::new(c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), 1.0)
    })
}

pub fn make_pads() -> PadTex {
    PadTex { deck: tex_from(&make_deck()) }
}

/// One platform: `p` centre, `r` radius on screen, `on` when the shooter stands on it,
/// `k` its index (staggers the animation), `t` time.
pub fn draw_pad(tex: &Tex, p: Vec2, r: f32, on: bool, k: usize, t: f32) {
    let glow = |q: Vec2, size: f32, c: Color| {
        draw_texture_ex(&tex.glow, q.x - size / 2.0, q.y - size / 2.0, c, DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
    };
    let ph = k as f32 * 1.7;
    let cool = Color::new(0.35, 0.8, 1.0, 1.0);
    let warm = Color::new(1.0, 0.72, 0.35, 1.0);
    let tint = if on { warm } else { cool };
    // hover field: a soft glow under the platform, flickering with the thrusters
    let fl = 0.85 + 0.15 * (t * 23.0 + ph).sin() * (t * 7.0 + ph).sin();
    glow(p + vec2(0.0, r * 0.12), r * 3.4, Color::new(tint.r, tint.g, tint.b, (if on { 0.30 } else { 0.22 }) * fl));
    // four thruster flares peeking out between the clamps
    for i in 0..4 {
        let a = TAU / 4.0 * i as f32 + TAU / 16.0;
        let q = p + vec2(a.cos(), a.sin()) * r * 0.97;
        glow(q, r * 0.7 * fl, Color::new(0.5, 0.85, 1.0, 0.35 * fl));
    }
    let s = r * 2.0;
    draw_texture_ex(&tex.pads.deck, p.x - r, p.y - r, WHITE, DrawTextureParams { dest_size: Some(vec2(s, s)), ..Default::default() });
    // landing lights between the clamps: a chase on the live pad, a slow blink elsewhere
    for i in 0..8 {
        let a = TAU / 8.0 * (i as f32 + 0.5);
        let q = p + vec2(a.cos(), a.sin()) * r * 0.885;
        let lv = if on {
            let head = (t * 6.0).rem_euclid(8.0);
            let d = ((i as f32 - head).rem_euclid(8.0)).min(8.0 - (i as f32 - head).rem_euclid(8.0));
            (1.0 - d / 3.0).max(0.25)
        } else {
            0.35 + 0.65 * (0.5 + 0.5 * (t * 2.2 + ph).sin()).powf(3.0)
        };
        glow(q, r * 0.42, Color::new(tint.r, tint.g, tint.b, 0.7 * lv));
        draw_circle(q.x, q.y, r * 0.035, Color::new(1.0, 1.0, 1.0, 0.6 + 0.4 * lv));
    }
    // holo landing ring turning over the deck; the free pads also show a beacon in the lens
    let spin = t * if on { 0.6 } else { -0.9 } + ph;
    let seg = 16;
    for i in 0..seg {
        if i % 2 == 1 {
            continue;
        }
        let a0 = spin + TAU / seg as f32 * i as f32;
        let a1 = a0 + TAU / seg as f32 * 0.8;
        let steps = 4;
        for j in 0..steps {
            let b0 = a0 + (a1 - a0) * j as f32 / steps as f32;
            let b1 = a0 + (a1 - a0) * (j + 1) as f32 / steps as f32;
            let q0 = p + vec2(b0.cos(), b0.sin()) * r * 0.74;
            let q1 = p + vec2(b1.cos(), b1.sin()) * r * 0.74;
            draw_line(q0.x, q0.y, q1.x, q1.y, (r * 0.03).max(1.0), Color::new(tint.r, tint.g, tint.b, if on { 0.55 } else { 0.45 }));
        }
    }
    if !on {
        let beat = 0.5 + 0.5 * (t * 3.0 + ph).sin();
        glow(p, r * (0.9 + 0.3 * beat), Color::new(0.4, 0.85, 1.0, 0.45 + 0.3 * beat));
        draw_circle(p.x, p.y, r * 0.07, Color::new(0.85, 0.97, 1.0, 0.9));
        // an expanding ping that says "you can land here"
        let w = (t * 0.7 + ph * 0.3).fract();
        draw_circle_lines(p.x, p.y, r * (0.28 + 0.62 * w), (r * 0.025).max(1.0), Color::new(0.5, 0.9, 1.0, 0.5 * (1.0 - w)));
    }
}
