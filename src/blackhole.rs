// The black hole at the end of each track: a spinning accretion disk under the
// marbles, and the event horizon, photon ring and infalling sparks over them.
use crate::tex::{fbm, render, tex_from};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
use macroquad::prelude::*;
use std::f32::consts::TAU;

pub struct HoleTex {
    /// Spiral accretion disk, rotated at draw time. Inner edge at r = 0.22.
    pub disk: Texture2D,
    /// Fine, faint inner streaks drawn over the marbles as they fall in.
    pub swirl: Texture2D,
    /// Thin lensed photon ring with Doppler brightening on one side (not rotated).
    pub ring: Texture2D,
    /// Soft black falloff that swallows marbles near the horizon.
    pub shadow: Texture2D,
}

/// Temperature ramp: white-hot inside, through gold and orange, to deep ember red.
fn heat(t: f32) -> Vec3 {
    let stops = [
        (0.00, vec3(1.00, 0.97, 0.90)),
        (0.18, vec3(1.00, 0.82, 0.48)),
        (0.42, vec3(1.00, 0.52, 0.16)),
        (0.70, vec3(0.75, 0.20, 0.07)),
        (1.00, vec3(0.30, 0.05, 0.08)),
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

pub fn make_hole() -> HoleTex {
    const INNER: f32 = 0.22;
    let disk = render(320, |x, y| {
        let r = (x * x + y * y).sqrt();
        if r > 1.0 || r < INNER * 0.9 {
            return Vec4::ZERO;
        }
        let th = y.atan2(x);
        // log-spiral swirl: inner gas has wound up further than outer gas
        let sw = th + 2.6 * (r / INNER).ln();
        let (sx, sy) = (r * sw.cos(), r * sw.sin());
        let streak = fbm(sx * 7.0 + 11.0, sy * 7.0, 401);
        let fine = fbm(sx * 22.0, sy * 22.0 - 5.0, 402);
        let arms = (0.5 + 0.5 * (2.0 * sw + 3.0 * streak).sin()).powf(1.6);
        let t = (r - INNER) / (1.0 - INNER);
        // bright inner rim, long soft tail outward
        let rim = (1.0 - t).powf(2.2);
        let edge_in = ((r - INNER * 0.9) / (INNER * 0.25)).clamp(0.0, 1.0);
        let edge_out = (1.0 - t).powf(1.1);
        let dens = (0.2 + 0.8 * arms) * (0.45 + 1.1 * streak) * (0.75 + 0.5 * fine);
        let i = (rim * 1.8 + 0.6 * edge_out) * dens;
        let col = heat(t * 1.1 - 0.15 * fine + 0.25 * (1.0 - dens)) * (0.7 + 0.6 * i.min(1.0));
        let a = (i * edge_in * edge_out).clamp(0.0, 1.0);
        Vec4::new(col.x.min(1.0), col.y.min(1.0), col.z.min(1.0), a)
    });
    let swirl = render(192, |x, y| {
        let r = (x * x + y * y).sqrt();
        if r > 1.0 || r < 0.2 {
            return Vec4::ZERO;
        }
        let sw = y.atan2(x) + 3.4 * (r / 0.2).ln();
        let s = fbm(r * sw.cos() * 9.0, r * sw.sin() * 9.0, 411);
        let band = ((s - 0.45) * 4.0).clamp(0.0, 1.0);
        let fade = ((r - 0.2) / 0.15).clamp(0.0, 1.0) * (1.0 - r).powf(1.5);
        let col = heat(0.1 + 0.5 * r);
        Vec4::new(col.x, col.y, col.z, band * fade * 0.85)
    });
    let ring = render(256, |x, y| {
        let r = (x * x + y * y).sqrt();
        // Doppler beaming: gas coming toward the viewer (lower left) is brighter
        let beam = 0.55 + 0.45 * ((-x * 0.7 + y * 0.7) / r.max(1e-3)).max(-1.0);
        let thin = (-((r - 0.62) / 0.035).powi(2)).exp();
        let halo = (-((r - 0.66) / 0.16).powi(2)).exp() * 0.35;
        let outer = (-((r - 0.82) / 0.05).powi(2)).exp() * 0.12; // faint secondary image
        let i = (thin * beam * 1.2 + halo * beam + outer).min(1.0);
        let col = vec3(1.0, 0.93, 0.82).lerp(vec3(1.0, 0.62, 0.3), (1.0 - thin).clamp(0.0, 1.0));
        Vec4::new(col.x, col.y, col.z, i)
    });
    let shadow = render(128, |x, y| {
        let r = (x * x + y * y).sqrt();
        // fully opaque core, then a smooth fade: marbles dim as they cross it
        let a = if r < 0.55 { 1.0 } else { (1.0 - (r - 0.55) / 0.45).clamp(0.0, 1.0).powf(1.6) };
        Vec4::new(0.0, 0.0, 0.0, a)
    });
    HoleTex { disk: tex_from(&disk), swirl: tex_from(&swirl), ring: tex_from(&ring), shadow: tex_from(&shadow) }
}

fn spin(t: &Texture2D, p: Vec2, size: f32, rot: f32, c: Color) {
    draw_texture_ex(t, p.x - size / 2.0, p.y - size / 2.0, c, DrawTextureParams { dest_size: Some(vec2(size, size)), rotation: rot, ..Default::default() });
}

/// Under the marbles: lensing glow and the rotating accretion disk.
pub fn draw_disk(ht: &HoleTex, glow: &Texture2D, p: Vec2, sc: f32, time: f32, danger: f32) {
    let pulse = 1.0 + 0.05 * (time * (2.0 + danger * 6.0)).sin();
    let gc = Color::new(1.0, 0.55 - 0.3 * danger, 0.25 - 0.1 * danger, 0.40 + 0.3 * danger);
    let gs = 260.0 * sc * pulse;
    draw_texture_ex(glow, p.x - gs / 2.0, p.y - gs / 2.0, gc, DrawTextureParams { dest_size: Some(vec2(gs, gs)), ..Default::default() });
    let w = 1.0 + danger * 1.5; // spins faster as the chain closes in
    let hot = Color::new(1.0, 1.0 - 0.25 * danger, 1.0 - 0.4 * danger, 1.0);
    // differential rotation: outer gas lags, inner gas whips around
    spin(&ht.disk, p, 230.0 * sc, -time * 0.125 * w, Color::new(hot.r, hot.g, hot.b, 0.8));
    spin(&ht.disk, p, 165.0 * sc, -time * 0.3 * w + 1.7, hot);
    spin(&ht.disk, p, 118.0 * sc, -time * 0.65 * w + 4.1, hot);
}

/// Over the marbles: they fade into the dark, then the horizon and photon ring.
pub fn draw_horizon(ht: &HoleTex, glow: &Texture2D, p: Vec2, sc: f32, time: f32, danger: f32) {
    let w = 1.0 + danger * 1.5;
    spin(&ht.shadow, p, 50.0 * sc, 0.0, BLACK);
    spin(&ht.swirl, p, 96.0 * sc, -time * 1.1 * w, Color::new(1.0, 1.0, 1.0, 0.55));
    // infalling sparks on tightening spirals
    for k in 0..22 {
        let ph0 = (time * (0.11 + 0.015 * (k % 5) as f32) * w + k as f32 * 0.6180339).fract();
        // a short comet tail: each spark leaves fading dots behind it on its spiral
        for j in 0..4 {
            let ph = ph0 - j as f32 * 0.015;
            if ph < 0.0 {
                break;
            }
            let r = 80.0 * (1.0 - ph).powf(0.8) + 18.0;
            let a = -(k as f32 * TAU / 22.0 + ph * 6.0);
            let q = p + vec2(a.cos(), a.sin()) * r * sc;
            let fade = (ph * 5.0).min(1.0) * (1.0 - ph) * (1.0 - j as f32 * 0.25);
            let c = heat(0.05 + 0.7 * (1.0 - ph));
            let s = (7.0 + 5.0 * ph) * sc;
            draw_texture_ex(glow, q.x - s / 2.0, q.y - s / 2.0, Color::new(c.x, c.y, c.z, 0.95 * fade), DrawTextureParams { dest_size: Some(vec2(s, s)), ..Default::default() });
        }
    }
    // event horizon
    draw_circle(p.x, p.y, 24.0 * sc, BLACK);
    let rp = 0.92 + 0.08 * (time * (2.5 + danger * 7.0)).sin() * (0.3 + danger);
    let rc = Color::new(1.0, 0.95 - 0.35 * danger, 0.9 - 0.5 * danger, rp);
    spin(&ht.ring, p, 80.0 * sc, 0.0, rc);
}

const LENS_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec4 color;
varying highp vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}"#;

/// Gravitational lensing of the sky around a hole. Light seen at distance r from the
/// centre comes from r - E^2/r (a point lens, E the Einstein radius), so stars crowd
/// into a bright ring at E and the inner sky shows mirrored. Frame dragging twists it a
/// little. It fades back to the plain sky at `Outer`, so there's no seam.
const LENS_FRAGMENT: &str = r#"#version 100
precision highp float;
varying lowp vec4 color;
varying highp vec2 uv;
uniform sampler2D Texture;
uniform vec2 Center;
uniform vec2 Px;
uniform float Einstein;
uniform float Outer;
uniform float Swirl;
void main() {
    vec2 d = (uv - Center) * Px;
    float r = length(d);
    float e2 = Einstein * Einstein;
    float fade = 1.0 - smoothstep(Outer * 0.45, Outer, r);
    float rs = r - e2 / max(r, 1.0);
    float ang = Swirl * e2 / max(r * r, e2 * 0.3) * fade;
    vec2 dir = d / max(r, 0.001);
    float ca = cos(ang);
    float sa = sin(ang);
    dir = vec2(dir.x * ca - dir.y * sa, dir.x * sa + dir.y * ca);
    vec2 src = dir * mix(r, rs, fade);
    vec3 c = texture2D(Texture, Center + src / Px).rgb;
    // the Einstein ring: lensed starlight piles up there, faintly blue-white
    float q = (r - Einstein) / (Einstein * 0.22);
    float ring = exp(-q * q) * fade;
    c = c * (1.0 + 1.4 * ring) + vec3(0.30, 0.42, 0.60) * ring * 0.10;
    gl_FragColor = vec4(c, fade * color.a);
}"#;

pub fn lens_material() -> Material {
    load_material(
        ShaderSource::Glsl { vertex: LENS_VERTEX, fragment: LENS_FRAGMENT },
        MaterialParams {
            uniforms: vec![
                UniformDesc::new("Center", UniformType::Float2),
                UniformDesc::new("Px", UniformType::Float2),
                UniformDesc::new("Einstein", UniformType::Float1),
                UniformDesc::new("Outer", UniformType::Float1),
                UniformDesc::new("Swirl", UniformType::Float1),
            ],
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("lens shader")
}

/// Bend the sky (`bg`, drawn in screen rect `rect`) around a hole at screen point `p`.
/// `einstein` is the Einstein radius in screen pixels; `alpha` fades the whole effect.
pub fn draw_lens(mat: &Material, bg: &Texture2D, rect: Rect, p: Vec2, einstein: f32, swirl: f32, alpha: f32) {
    if alpha <= 0.0 || einstein <= 0.0 || rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let outer = einstein * 3.4;
    // the square around the hole, kept inside the sky
    let x0 = (p.x - outer).max(rect.x);
    let y0 = (p.y - outer).max(rect.y);
    let x1 = (p.x + outer).min(rect.x + rect.w);
    let y1 = (p.y + outer).min(rect.y + rect.h);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let (tw, th) = (bg.width(), bg.height());
    let src = Rect::new((x0 - rect.x) / rect.w * tw, (y0 - rect.y) / rect.h * th, (x1 - x0) / rect.w * tw, (y1 - y0) / rect.h * th);
    mat.set_uniform("Center", vec2((p.x - rect.x) / rect.w, (p.y - rect.y) / rect.h));
    mat.set_uniform("Px", vec2(rect.w, rect.h));
    mat.set_uniform("Einstein", einstein);
    mat.set_uniform("Outer", outer);
    mat.set_uniform("Swirl", swirl);
    gl_use_material(mat);
    draw_texture_ex(bg, x0, y0, Color::new(1.0, 1.0, 1.0, alpha), DrawTextureParams { dest_size: Some(vec2(x1 - x0, y1 - y0)), source: Some(src), ..Default::default() });
    gl_use_default_material();
}
