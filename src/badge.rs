// Power marbles: a machined titanium bezel around polished enamel in the meteor's own
// colour, with a sculpted gunmetal emblem of the power mounted on top. Built like the
// cannon and the gate: shaped, lit from the top left, textured and supersampled.
// The emblems are steel and white light only, so the one colour is the one to match.
use crate::game::Power;
use crate::tex::{fbm, render, worley};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

/// Half the badge's width, and half its emblem's, in marble radii.
pub const BADGE: f32 = 1.24;
pub const EMBLEM: f32 = 0.86;

pub struct BadgeTex {
    /// One bezel and enamel per marble colour.
    pub base: Vec<Texture2D>,
    /// One emblem per power, in the order of `Power::ALL`.
    pub emblem: Vec<Texture2D>,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn light() -> Vec3 {
    vec3(-0.45, -0.62, 0.64).normalize()
}

fn solid(c: Vec3, a: f32) -> Vec4 {
    c.clamp(Vec3::ZERO, Vec3::ONE).extend(a.clamp(0.0, 1.0))
}

// ----- the emblems' outlines: signed distances, negative inside -----

/// A bar from `a` to `b`, `w0` thick at one end and `w1` at the other.
fn bar(p: Vec2, a: Vec2, b: Vec2, w0: f32, w1: f32) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    (p - (a + ab * t)).length() - (w0 + (w1 - w0) * t)
}

fn slab(p: Vec2, c: Vec2, half: Vec2, round: f32) -> f32 {
    let q = (p - c).abs() - half + Vec2::splat(round);
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - round
}

fn polygon(p: Vec2, v: &[Vec2]) -> f32 {
    let mut d = f32::MAX;
    let mut s = 1.0;
    for i in 0..v.len() {
        let (a, b) = (v[i], v[(i + v.len() - 1) % v.len()]);
        let (e, w) = (b - a, p - a);
        d = d.min((w - e * (w.dot(e) / e.length_squared()).clamp(0.0, 1.0)).length_squared());
        let c = [p.y >= a.y, p.y < b.y, e.x * w.y > e.y * w.x];
        if c.iter().all(|x| *x) || c.iter().all(|x| !*x) {
            s = -s;
        }
    }
    s * d.sqrt()
}

/// `n` spikes round a centre, every other one `short` as long.
fn star(p: Vec2, n: f32, long: f32, short: f32, w: f32) -> f32 {
    let step = TAU / n;
    let a = p.y.atan2(p.x).rem_euclid(2.0 * step);
    let (a, len) = if a < step * 0.5 || a > step * 1.5 { ((a + step * 0.5).rem_euclid(2.0 * step) - step * 0.5, long) } else { (a - step, short) };
    bar(Vec2::from_angle(a) * p.length(), Vec2::ZERO, vec2(len, 0.0), w, 0.015)
}

/// Half the width of the hourglass at height `y`.
fn waist(y: f32) -> f32 {
    0.07 + 0.43 * smooth(0.02, 0.62, y.abs())
}

/// A small rocket, nose up.
fn rocket(p: Vec2) -> f32 {
    let body = bar(p, vec2(0.0, -0.12), vec2(0.0, 0.30), 0.17, 0.17);
    let nose = polygon(p, &[vec2(0.0, -0.58), vec2(0.17, -0.10), vec2(-0.17, -0.10)]);
    let fins = polygon(p, &[vec2(0.0, 0.0), vec2(0.36, 0.50), vec2(-0.36, 0.50)]);
    body.min(nose).min(fins)
}

/// `p` as seen by the rocket on the left (-1) or right (1) of a volley.
fn aside(p: Vec2, side: f32) -> Vec2 {
    Vec2::from_angle(-side * PI / 6.0).rotate(p - vec2(side * 0.56, 0.12)) / 0.78
}

/// The blobs a splash of paint throws out: direction, reach and size.
const DROPS: [(f32, f32, f32); 5] = [(0.15, 0.66, 0.25), (1.45, 0.72, 0.19), (2.55, 0.64, 0.26), (3.75, 0.74, 0.18), (4.95, 0.66, 0.25)];

/// The metal of an emblem.
fn shape(pw: Power, p: Vec2) -> f32 {
    match pw {
        Power::Bomb => star(p, 12.0, 0.95, 0.66, 0.17).min(p.length() - 0.42),
        Power::Slow => {
            let wall = if p.y.abs() < 0.72 { ((p.x.abs() - waist(p.y)) * 0.75).abs() - 0.055 } else { 1.0 };
            let caps = slab(vec2(p.x, p.y.abs()), vec2(0.0, 0.79), vec2(0.58, 0.115), 0.06);
            wall.min(caps)
        }
        Power::Reverse => {
            let q = vec2(p.x, p.y.abs());
            let arm = |x: f32| bar(q, vec2(x, 0.0), vec2(x + 0.56, 0.68), 0.15, 0.13);
            arm(-0.78).min(arm(-0.06))
        }
        Power::Aim => {
            let r = p.length();
            let q = p.abs();
            let q = if q.x > q.y { q } else { vec2(q.y, q.x) };
            ((r - 0.60).abs() - 0.095).min(bar(q, vec2(0.36, 0.0), vec2(0.92, 0.0), 0.05, 0.10)).min(r - 0.13)
        }
        Power::Cannon => {
            let c = vec2(-0.28, 0.28);
            let tails = bar(p, c, vec2(0.70, -0.70), 0.34, 0.02).min(bar(p, c + vec2(-0.14, -0.14), vec2(0.18, -0.72), 0.24, 0.02)).min(bar(p, c + vec2(0.14, 0.14), vec2(0.72, -0.18), 0.24, 0.02));
            tails.min((p - c).length() - 0.50)
        }
        Power::Rockets => {
            let jet = bar(p, vec2(0.0, 0.48), vec2(0.0, 0.88), 0.09, 0.03);
            rocket((p - vec2(0.0, -0.30)) / 1.05).min(rocket(aside(p, -1.0)) * 0.78).min(rocket(aside(p, 1.0)) * 0.78).min(jet)
        }
        Power::Paint => DROPS.iter().fold(p.length() - 0.46, |d, (a, r, w)| {
            let q = Vec2::from_angle(*a) * *r;
            d.min(bar(p, Vec2::ZERO, q, 0.24, w * 0.75)).min((p - q).length() - w)
        }),
        Power::Laser => bar(p, vec2(-0.64, 0.64), vec2(0.28, -0.28), 0.13, 0.13).min(star(p - vec2(0.34, -0.34), 8.0, 0.60, 0.36, 0.14)),
        Power::Lightning => {
            let v = [vec2(0.34, -0.96), vec2(-0.56, 0.14), vec2(-0.08, 0.14), vec2(-0.34, 0.96), vec2(0.58, -0.22), vec2(0.10, -0.22)];
            polygon(p, &v) - 0.03
        }
        Power::Double => {
            let p = p * 1.08;
            let x = p - vec2(-0.55, 0.22);
            let cross = bar(vec2(x.x.abs(), x.y.abs()), Vec2::ZERO, vec2(0.26, 0.30), 0.11, 0.11);
            // a 2: its bowl, the stroke down, the foot
            let c = vec2(0.40, -0.30);
            let q = p - c;
            let a = q.y.atan2(q.x);
            let bowl = if a < 0.62 && a > -PI + 0.15 { (q.length() - 0.33).abs() - 0.12 } else { 1.0 };
            let neck = c + Vec2::from_angle(0.62) * 0.33;
            let start = c + Vec2::from_angle(-PI + 0.15) * 0.33;
            cross.min(bowl).min((p - start).length() - 0.12).min(bar(p, neck, vec2(0.10, 0.60), 0.12, 0.12)).min(slab(p, vec2(0.41, 0.62), vec2(0.43, 0.115), 0.05))
        }
    }
}

/// White-hot light set into an emblem, 0 to 1.
fn lit(pw: Power, p: Vec2, d: f32) -> f32 {
    let spot = |c: Vec2, r: f32| 1.0 - smooth(r * 0.55, r, (p - c).length());
    let line = |d: f32, w: f32| 1.0 - smooth(w * 0.35, w, d);
    match pw {
        Power::Bomb => spot(Vec2::ZERO, 0.27),
        Power::Slow => {
            // sand: a heap below, the last of it above, a thread between
            let (x, y) = (p.x.abs(), p.y);
            let inside = smooth(0.0, 0.05, waist(y) - 0.10 - x);
            let heap = smooth(0.0, 0.04, y - 0.26 - x * 0.45) * smooth(0.0, 0.03, 0.66 - y);
            let top = smooth(0.0, 0.04, y + 0.40 - x * 0.2) * smooth(0.0, 0.04, -0.06 - y);
            (inside * heap.max(top)).max(line(x, 0.05) * smooth(-0.2, -0.1, y) * smooth(0.5, 0.3, y))
        }
        Power::Reverse | Power::Double => 0.0,
        Power::Aim => spot(Vec2::ZERO, 0.11),
        Power::Rockets => spot(vec2(0.0, -0.36), 0.12).max(line(bar(p, vec2(0.0, 0.50), vec2(0.0, 0.84), 0.0, 0.0), 0.07)),
        Power::Paint => spot(vec2(-0.12, -0.14), 0.26),
        Power::Cannon => spot(vec2(-0.28, 0.28), 0.30),
        Power::Laser => line(bar(p, vec2(-0.62, 0.62), vec2(0.30, -0.30), 0.0, 0.0), 0.065).max(spot(vec2(0.34, -0.34), 0.20)),
        Power::Lightning => smooth(0.11, 0.17, -d),
    }
}

fn make_emblem(pw: Power) -> Image {
    let sun = light();
    let half = (sun + Vec3::Z).normalize();
    render(128, move |x, y| {
        let p = vec2(x, y);
        let d = shape(pw, p);
        // the shadow it casts on the enamel, and a thin dark seat all round it
        let cast = (1.0 - smooth(-0.04, 0.13, shape(pw, p - vec2(0.05, 0.075)))) * 0.50;
        let seat = 1.0 - smooth(0.02, 0.06, d);
        let glow = lit(pw, p, d);
        if d > 0.0 && glow <= 0.0 {
            // the hourglass is glazed: smoked glass with a gleam
            if let (Power::Slow, true) = (pw, y.abs() < 0.70 && x.abs() < waist(y)) {
                let gleam = (1.0 - smooth(0.0, 0.05, (x + waist(y) * 0.55).abs())) * 0.45;
                return solid(vec3(0.05, 0.07, 0.11) + Vec3::splat(gleam), 0.72);
            }
            return solid(vec3(0.015, 0.02, 0.04), seat.max(cast));
        }
        // a wide chamfer up to a flat face
        let h = |q: Vec2| smooth(0.0, 0.115, -shape(pw, q));
        let e = 0.012;
        let n = vec3(h(p - vec2(e, 0.0)) - h(p + vec2(e, 0.0)), h(p - vec2(0.0, e)) - h(p + vec2(0.0, e)), 2.0 * e / 0.10).normalize();
        let diff = n.dot(sun).max(0.0);
        let spec = n.dot(half).max(0.0).powf(28.0);
        let slope = 1.0 - n.z;
        // brushed gunmetal, darker towards the foot; the chamfer is polished bright
        let grain = 0.80 + 0.30 * fbm((x + y) * 2.5, (x - y) * 34.0, 811) + 0.10 * fbm(x * 16.0, y * 16.0, 815);
        let face = vec3(0.10, 0.12, 0.17) * (1.25 - 0.45 * y) * grain;
        let cut = vec3(0.02, 0.025, 0.045).lerp(vec3(0.86, 0.92, 1.0), smooth(0.42, 1.0, diff));
        let mut c = face.lerp(cut, smooth(0.04, 0.35, slope));
        c += Vec3::splat(spec * 0.35 * smooth(0.04, 0.3, slope));
        // fine wear
        c += Vec3::splat(0.10 * smooth(0.70, 0.80, fbm(x * 9.0 + 3.0, y * 9.0, 821)));
        c *= 0.35 + 0.65 * smooth(0.0, 0.03, -d);
        if d > 0.0 {
            c = vec3(0.05, 0.07, 0.11);
        }
        let hot = vec3(0.62, 0.80, 1.0).lerp(Vec3::ONE, smooth(0.3, 0.9, glow));
        let sand = if pw == Power::Slow { 0.80 + 0.35 * fbm(x * 26.0, y * 26.0, 831) } else { 1.0 };
        solid(c.lerp(hot * sand, glow), 1.0)
    })
}

fn make_base(ci: usize) -> Image {
    let sun = light();
    let half = (sun + Vec3::Z).normalize();
    let (r, g, b) = crate::level::PALETTE[ci];
    let hue = vec3(r as f32, g as f32, b as f32) / 255.0;
    const RIM: f32 = 0.775; // where the enamel ends
    render(128, move |x, y| {
        let r = (x * x + y * y).sqrt();
        let out = if r > 0.0 { vec2(x, y) / r } else { Vec2::ZERO };
        if r > 1.0 {
            return Vec4::ZERO;
        }
        if r > RIM {
            // the bezel: a rounded titanium ring, turned on a lathe, with eight machined slots
            let t = (r - RIM) / (0.965 - RIM);
            if t > 1.0 || t < 0.14 {
                return solid(vec3(0.02, 0.03, 0.05), 1.0);
            }
            let tilt = ((t - 0.14) / 0.86 * 2.0 - 1.0) * 0.85;
            let n = vec3(out.x * tilt, out.y * tilt, (1.0 - tilt * tilt).sqrt());
            let a = y.atan2(x);
            let turned = 0.86 + 0.28 * fbm(r * 70.0, a * 1.5 + 9.0, 841);
            let diff = n.dot(sun).max(0.0);
            let spec = n.dot(half).max(0.0).powf(22.0);
            let mut c = vec3(0.13, 0.16, 0.22).lerp(vec3(0.84, 0.90, 1.0), diff.powf(1.1)) * turned + Vec3::splat(spec * 0.40);
            let across = ((a / (PI / 4.0) + 0.5).rem_euclid(1.0) - 0.5).abs() * (PI / 4.0) * r;
            let slot = (1.0 - smooth(0.018, 0.032, across)) * smooth(0.30, 0.40, t) * (1.0 - smooth(0.78, 0.88, t));
            c = c.lerp(vec3(0.03, 0.04, 0.07), slot * 0.9);
            return solid(c, 1.0);
        }
        // enamel: a shallow dome of the meteor's colour, its molten veins showing through
        let u = r / RIM;
        let n = vec3(x * 0.75, y * 0.75, 1.0).normalize();
        let diff = n.dot(sun).max(0.0);
        let (f1, f2) = worley(vec3(x * 3.1 + 5.0, y * 3.1, ci as f32 * 3.7), 851);
        let vein = 1.0 - smooth(0.0, 0.09, f2 - f1);
        let cloud = 0.86 + 0.28 * fbm(x * 5.0, y * 5.0, 853 + ci as i32);
        let mut c = hue * (0.62 + 0.50 * diff) * cloud;
        c = c.lerp(hue.lerp(Vec3::ONE, 0.45), vein * 0.42);
        // sunk below the bezel: shaded under its top left edge, catching light opposite
        let side = out.dot(vec2(-0.59, -0.81));
        c *= 1.0 - 0.60 * smooth(0.80, 1.0, u) * (0.55 + 0.45 * side);
        c += hue * 0.45 * smooth(0.86, 0.97, u) * (-side).max(0.0);
        // a soft window of light on the polish
        let sheen = (1.0 - smooth(0.52, 0.60, (vec2(x, y) - vec2(-0.10, -0.16)).length())) * smooth(0.60, 0.68, (vec2(x, y) - vec2(0.08, 0.16)).length());
        c = c.lerp(Vec3::ONE, sheen * 0.38);
        solid(c, 1.0)
    })
}

/// Badges are drawn from tiny to large, so they carry smaller copies of themselves.
fn upload(img: &Image) -> Texture2D {
    let t = crate::tex::tex_from(img);
    let gl = unsafe { get_internal_gl() };
    let id = t.raw_miniquad_id();
    gl.quad_context.texture_generate_mipmaps(id);
    gl.quad_context.texture_set_min_filter(id, miniquad::FilterMode::Linear, miniquad::MipmapFilterMode::Linear);
    t
}

pub fn make_badges() -> BadgeTex {
    BadgeTex {
        base: (0..crate::level::PALETTE.len()).map(|c| upload(&make_base(c))).collect(),
        emblem: Power::ALL.iter().map(|p| upload(&make_emblem(*p))).collect(),
    }
}

/// A power marble of radius `r`; `on` (0 to 1) lights its emblem.
pub fn draw_badge(t: &BadgeTex, pw: Power, colour: usize, p: Vec2, r: f32, alpha: f32, on: f32) {
    let i = Power::ALL.iter().position(|x| *x == pw).unwrap_or(0);
    let white = |a: f32| Color::new(1.0, 1.0, 1.0, a);
    crate::tex::sprite(&t.base[colour], p, Vec2::splat(2.0 * BADGE * r), 0.0, white(alpha));
    crate::tex::sprite(&t.emblem[i], p, Vec2::splat(2.0 * EMBLEM * r), 0.0, white(alpha * on));
}
