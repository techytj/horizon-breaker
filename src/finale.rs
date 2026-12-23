//! The end of the adventure. The last black hole rages, then falls in on itself; the
//! singularity bursts, the sky cracks and shatters into shards of light, and through
//! the gap we fly at light speed to a new galaxy, where the credits roll.
//! Everything here is drawn natively under the interface; the words are in `app.rs`.
use crate::tex::{draw_marbles_batched, Tex};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

// The timeline, in seconds. The music (`synth::finale_score`) is written to the same marks.
/// The marbles fall in and the hole goes wild.
/// Before the start: the last boss's black hole grows to fill the screen, and the level
/// falls into it. The ending's clock runs from -PULL to 0 meanwhile.
pub const PULL: f32 = 3.6;
pub const COLLAPSE: f32 = 6.0;
/// The singularity bursts.
pub const FLASH: f32 = 8.0;
/// Cracks run out across the sky.
pub const CRACK: f32 = 8.45;
/// The sky breaks away.
pub const SHATTER: f32 = 10.6;
/// Light speed.
pub const FLY: f32 = 11.4;
/// Slowing into the new galaxy.
pub const ARRIVE: f32 = 20.0;
pub const CREDITS: f32 = 23.0;
pub const DEDICATION: f32 = 79.0;
pub const END: f32 = 96.0;
/// The sky of the galaxy beyond (HB_BEYOND=n tries another).
pub fn beyond_sky() -> u64 {
    crate::diag::setting("beyond").and_then(|s| s.parse().ok()).unwrap_or(200)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rgba(c: [f32; 3], a: f32) -> Color {
    Color::new(c[0], c[1], c[2], a)
}

const WHITE3: [f32; 3] = [1.0, 1.0, 1.0];
const ICE3: [f32; 3] = [0.66, 0.91, 1.0];
const BLUE3: [f32; 3] = [0.36, 0.60, 1.0];
const VIOLET3: [f32; 3] = [0.62, 0.48, 1.0];

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 & 0xffffff) as f32 / 16777216.0
    }
    fn s(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
}

struct Shard {
    /// Corners on the screen as it was cut, and where they sampled the sky.
    pts: Vec<Vec2>,
    uv: Vec<Vec2>,
    mid: Vec2,
    /// When it lets go, how it turns, and how hard it's flung.
    delay: f32,
    spin: f32,
    tilt: f32,
    push: f32,
}

struct Star {
    p: Vec3,
    tint: [f32; 3],
    bright: f32,
}

struct Speck {
    r: f32,
    a: f32,
    size: f32,
    c: [f32; 3],
    bright: f32,
}

/// How the hole looks at one moment. `near` runs from 0, in its level, to 1, the ending's.
struct Look {
    c: Vec2,
    sc: f32,
    lens: f32,
    swirl: f32,
    danger: f32,
    near: f32,
}

pub struct Cinema {
    add: Material,
    /// The last world's sky, as it was when the singularity burst, and where it lay.
    old: Option<(Texture2D, Rect)>,
    shards: Vec<Shard>,
    /// The cracks: each a jagged line from its end nearer the centre, with how far each
    /// end is from the centre.
    cracks: Vec<(Vec<Vec2>, f32, f32)>,
    reach: f32,
    stars: Vec<Star>,
    galaxy: Vec<Speck>,
    /// Light-speed travel so far, and the time it was worked out for.
    went: f32,
    last: f32,
    /// How far round the hole had already turned when it was taken over from the level.
    spin: Option<f32>,
}

const ADD_VERTEX: &str = r#"#version 100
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

const ADD_FRAGMENT: &str = r#"#version 100
precision mediump float;
varying lowp vec4 color;
varying highp vec2 uv;
uniform sampler2D Texture;
void main() {
    gl_FragColor = texture2D(Texture, uv) * color;
}"#;

/// Light that adds up: overlapping glows burn towards white, as light does.
fn additive() -> Material {
    load_material(
        ShaderSource::Glsl { vertex: ADD_VERTEX, fragment: ADD_FRAGMENT },
        MaterialParams {
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::One)),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("additive shader")
}

/// The bends of a crack from `a` to `b`: the same points whichever end it's asked from.
fn jag(a: Vec2, b: Vec2) -> Vec<Vec2> {
    let flip = (a.x, a.y) > (b.x, b.y);
    let (p, q) = if flip { (b, a) } else { (a, b) };
    let key = |v: Vec2| (v.x.round() as i32 as u32).wrapping_mul(73_856_093) ^ (v.y.round() as i32 as u32).wrapping_mul(19_349_663);
    let mut r = Rng(key(p) ^ key(q).rotate_left(16) | 1);
    let len = p.distance(q);
    let m = ((len / 34.0) as usize).clamp(1, 7);
    let side = (q - p).perp() / len.max(1.0);
    let mut out: Vec<Vec2> = (1..m).map(|i| p + (q - p) * ((i as f32 + r.s() * 0.25) / m as f32) + side * r.s() * len * 0.055).collect();
    if flip {
        out.reverse();
    }
    out
}

/// Keep the side of the line through `m` facing away from `n` (one cut of a Voronoi cell).
fn clip(poly: &[Vec2], m: Vec2, n: Vec2) -> Vec<Vec2> {
    let side = |p: Vec2| (p - m).dot(n);
    let mut out = Vec::with_capacity(poly.len() + 2);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (da, db) = (side(a), side(b));
        if da <= 0.0 {
            out.push(a);
        }
        if (da <= 0.0) != (db <= 0.0) {
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out
}

impl Cinema {
    pub fn new() -> Cinema {
        let mut r = Rng(0x5EED_2026);
        let stars = (0..1300).map(|_| Star { p: vec3(r.s() * 2.2, r.s() * 1.4, 0.04 + r.f() * 1.6), tint: [ICE3, WHITE3, BLUE3, VIOLET3, ICE3][(r.f() * 5.0) as usize % 5], bright: 0.35 + 0.65 * r.f() }).collect();
        // a barred spiral: two main arms, a little ragged, hot white at the core
        let mut galaxy = vec![];
        for i in 0..2600 {
            let core = i < 520;
            let d = if core { r.f().powf(2.2) * 0.22 } else { 0.08 + r.f().powf(0.85) * 0.92 };
            let arm = (i % 2) as f32 * PI;
            let wrap = d.max(0.05).ln() * 2.15;
            let scatter = r.s() * (0.18 + 0.32 * (1.0 - d)) + r.s() * 0.08;
            let a = if core { r.f() * TAU } else { arm + wrap + scatter };
            let knot = !core && r.f() < 0.05;
            let c = if core {
                [1.0, 0.90 + 0.08 * r.f(), 0.78]
            } else if knot {
                [1.0, 0.55, 0.80]
            } else {
                let k = (d * 1.3).min(1.0);
                [1.0 - 0.45 * k, 0.88 - 0.18 * k, 0.80 + 0.2 * k]
            };
            galaxy.push(Speck { r: d, a, size: if knot { 2.4 } else { 0.7 + r.f() * 1.3 }, c, bright: if core { 0.5 } else { 0.25 + 0.6 * r.f() } });
        }
        // soft clouds of gas along the arms, so they read as one glowing sweep
        for i in 0..700 {
            let d = 0.06 + r.f().powf(0.9) * 0.9;
            let arm = (i % 2) as f32 * PI;
            let a = arm + d.max(0.05).ln() * 2.15 + r.s() * 0.22;
            let c = [[0.45, 0.62, 1.0], [0.62, 0.50, 1.0], [0.85, 0.55, 0.95], [0.55, 0.80, 1.0]][i % 4];
            galaxy.push(Speck { r: d, a, size: 6.0 + r.f() * 10.0 * (1.2 - d), c, bright: 0.08 + 0.09 * r.f() });
        }
        Cinema { add: additive(), old: None, shards: vec![], cracks: vec![], reach: 1.0, stars, galaxy, went: 0.0, last: 0.0, spin: None }
    }

    /// Carry on from a level's own hole, which has been turning for `clock` seconds.
    pub fn take_over(&mut self, clock: f32, t: f32) {
        self.spin.get_or_insert(clock - t * 0.7);
    }

    /// The hole on its way from its place in the level (`from`: where, and the artwork's
    /// scale there) to the middle of the screen, with `level` drawn between its disk and
    /// its dark heart. `t` runs from -PULL to 0, where it is exactly the ending's hole.
    pub fn pull(&self, tex: &Tex, sky: Rect, from: (Vec2, f32), danger: f32, t: f32, level: impl FnOnce(Mat4)) {
        let (sw, sh) = (screen_width(), screen_height());
        let s = sw.min(sh);
        let near = smooth(-PULL, 0.0, t);
        let c = from.0.lerp(vec2(sw / 2.0, sh / 2.0), near);
        // sizes grow by the same factor each moment, so it swells evenly
        let grow = |a: f32, b: f32| a * (b / a).powf(near);
        let look = Look { c, sc: grow(from.1, s * 0.78 / 190.0), lens: grow(64.0 * from.1, s * 0.33), swirl: 0.35 + 0.15 * near, danger: danger * (1.0 - near), near };
        self.back(tex, sky, s, t, &look);
        // the level shrinks and swirls into the hole, slowly at first
        let u = ((t + PULL) / (PULL * 0.8)).clamp(0.0, 1.0);
        let left = 1.0 - u * u * (3.0 - 2.0 * u);
        if left > 0.004 {
            level(Mat4::from_translation(c.extend(0.0)) * Mat4::from_rotation_z(2.6 * u * u * u) * Mat4::from_scale(vec3(left, left, 1.0)) * Mat4::from_translation(-from.0.extend(0.0)));
        }
        self.front(tex, s, t, &look);
    }

    /// The light-speed run: travel follows the speed, so the stars slow in step with it.
    fn speed(t: f32) -> f32 {
        let warp = smooth(FLY - 0.6, FLY + 1.6, t) * (1.0 - smooth(ARRIVE - 3.0, ARRIVE + 0.6, t));
        0.05 + 2.6 * warp * warp
    }

    pub fn advance(&mut self, t: f32) {
        let dt = (t - self.last).clamp(0.0, 0.1);
        self.last = t;
        let v = Self::speed(t);
        self.went += v * dt;
        let mut r = Rng(0x9E37_79B9 ^ (t * 1000.0) as u32);
        for s in &mut self.stars {
            s.p.z -= v * dt;
            if s.p.z < 0.04 {
                s.p = vec3(r.s() * 2.2, r.s() * 1.4, s.p.z + 1.6);
            }
        }
    }

    pub fn captured(&self) -> Option<Rect> {
        self.old.as_ref().map(|o| o.1)
    }

    /// Keep the sky the hole burst in, and cut it into shards along future cracks.
    pub fn capture(&mut self, sky: &Texture2D, rect: Rect) {
        if self.old.is_some() {
            return;
        }
        self.old = Some((sky.clone(), rect));
        let (sw, sh) = (screen_width(), screen_height());
        let c = vec2(sw / 2.0, sh / 2.0);
        let reach = c.length() * 1.04;
        self.reach = reach;
        let mut r = Rng(0xC0FF_EE11);
        // small pieces near the burst, big ones out at the edges
        let n = 78;
        let seeds: Vec<Vec2> = (0..n)
            .map(|k| {
                let u = (k as f32 + 0.5) / n as f32;
                let rad = reach * (u.powf(1.35) + 0.03 * r.s()).max(0.008);
                let a = k as f32 * 2.399_963 + r.s() * 0.35;
                c + vec2(a.cos() * rad, a.sin() * rad * (sh / sw).max(0.62))
            })
            .collect();
        let frame = vec![vec2(0.0, 0.0), vec2(sw, 0.0), vec2(sw, sh), vec2(0.0, sh)];
        let border = |q: Vec2| q.x < 0.5 || q.y < 0.5 || q.x > sw - 0.5 || q.y > sh - 0.5;
        let mut edges: Vec<Vec<Vec2>> = vec![];
        for (i, &p) in seeds.iter().enumerate() {
            let mut cell = frame.clone();
            for (j, &q) in seeds.iter().enumerate() {
                if i != j && !cell.is_empty() {
                    cell = clip(&cell, (p + q) / 2.0, q - p);
                }
            }
            if cell.len() < 3 {
                continue;
            }
            let mid = cell.iter().copied().sum::<Vec2>() / cell.len() as f32;
            // real cracks wander: every inner edge gets the same jagged line from both sides
            let mut rough = vec![];
            for k in 0..cell.len() {
                let (a, b) = (cell[k], cell[(k + 1) % cell.len()]);
                rough.push(a);
                if border(a) && border(b) {
                    continue;
                }
                let bend = jag(a, b);
                let same = |e: &Vec<Vec2>| {
                    let (x, y) = (e[0], e[e.len() - 1]);
                    (x.distance(b) < 0.5 && y.distance(a) < 0.5) || (x.distance(a) < 0.5 && y.distance(b) < 0.5)
                };
                if !edges.iter().any(same) {
                    edges.push(std::iter::once(a).chain(bend.iter().copied()).chain(std::iter::once(b)).collect());
                }
                rough.extend(bend);
            }
            let cell = rough;
            let uv = cell.iter().map(|&q| vec2((q.x - rect.x) / rect.w, (q.y - rect.y) / rect.h)).collect();
            let d = (mid - c).length() / reach;
            self.shards.push(Shard { pts: cell, uv, mid, delay: d * 0.85 + r.f() * 0.12, spin: r.s() * 2.4, tilt: 0.6 + r.f() * 2.2, push: 0.7 + r.f() * 0.6 });
        }
        // the cracks grow outwards: each runs from its nearer end
        self.cracks = edges
            .into_iter()
            .map(|mut e| {
                let (da, db) = ((e[0] - c).length(), (e[e.len() - 1] - c).length());
                if da > db {
                    e.reverse();
                }
                (e, da.min(db), da.max(db))
            })
            .collect();
        // inner shards go first, and the outer ones fly over them
        self.shards.sort_by(|a, b| b.delay.total_cmp(&a.delay));
    }

    /// Draw the scene for time `t` over the sky the board drew (`sky`, `a`: where and how solid).
    pub fn draw(&mut self, tex: &Tex, sky: Rect, t: f32) {
        let (sw, sh) = (screen_width(), screen_height());
        let s = sw.min(sh);
        let c = vec2(sw / 2.0, sh / 2.0);
        if t < FLASH {
            self.hole(tex, sky, c + Self::shake(t, s), s, t);
        }
        if t >= SHATTER - 0.3 {
            self.beyond(tex, c, s, t);
            self.shatter(c, s, t);
        }
        if t >= FLASH - 0.05 {
            self.cracking(tex, c, s, t);
        }
        self.burst(tex, c, s, t);
        // the frame closes in while the hole pulls, and the ending fades out
        let dark = smooth(COLLAPSE, FLASH - 0.15, t) * (1.0 - smooth(FLASH - 0.05, FLASH + 0.02, t)) * 0.75 + smooth(END - 3.0, END - 0.3, t);
        if dark > 0.0 {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, dark.min(1.0)));
        }
    }

    /// A rumble that builds with the hole, and kicks at the burst.
    pub fn shake(t: f32, s: f32) -> Vec2 {
        let amp = s * (0.0025 * smooth(1.5, COLLAPSE, t) + 0.006 * smooth(COLLAPSE, FLASH, t)) * (1.0 - smooth(FLASH - 0.1, FLASH, t)) + s * 0.016 * (-(t - FLASH).max(0.0) * 4.0).exp() * (t >= FLASH) as u8 as f32;
        vec2((t * 37.0).sin() + 0.6 * (t * 91.0).sin(), (t * 43.0).cos() + 0.6 * (t * 77.0).sin()) * amp
    }

    fn glows(&self, f: impl FnOnce()) {
        gl_use_material(&self.add);
        f();
        gl_use_default_material();
    }

    fn turned(&self, t: f32) -> f32 {
        let fall = smooth(COLLAPSE, FLASH - 0.05, t);
        self.spin.unwrap_or(0.0) + t * 0.7 + t.max(0.0).powi(2) * 0.08 + fall * fall * 14.0
    }

    /// The bent sky, the disk and the marbles on the far side.
    fn back(&self, tex: &Tex, sky: Rect, s: f32, t: f32, look: &Look) {
        crate::blackhole::draw_lens(&tex.lens_mat, &tex.bg, sky, look.c, look.lens, look.swirl, 1.0);
        if look.sc * 190.0 >= 1.0 {
            crate::blackhole::draw_disk(&tex.hole, &tex.glow, look.c, look.sc, self.turned(t), look.danger);
            Self::marbles(tex, s, t, look, false);
        }
    }

    /// The dark heart, and the marbles on the near side.
    fn front(&self, tex: &Tex, s: f32, t: f32, look: &Look) {
        crate::blackhole::draw_horizon(&tex.hole, &tex.glow, look.c, look.sc, self.turned(t), look.danger);
        Self::marbles(tex, s, t, look, true);
    }

    /// The last of the marbles spiral in, one after another.
    fn marbles(tex: &Tex, s: f32, t: f32, look: &Look, near: bool) {
        let mut list = vec![];
        for k in 0..14 {
            let kf = k as f32;
            let go = 0.4 + kf * 0.36;
            let left = 1.0 - smooth(go, go + 2.2, t);
            if left <= 0.02 {
                continue;
            }
            let r0 = s * 0.78 * (0.62 + 0.13 * (kf % 4.0));
            // (while the hole is still growing they come in from beyond the screen)
            let rad = (r0 * left.powf(1.4) + s * 0.04 * left) * (1.0 + 4.0 * (1.0 - look.near));
            let ang = kf * 2.399 + t * (0.35 + 1.6 * (1.0 - left)) / (0.6 + 0.13 * (kf % 4.0));
            let (x, y) = (ang.cos() * rad, ang.sin() * rad * 0.4);
            let (sn, cs) = (-0.24f32).sin_cos();
            let p = look.c + vec2(x * cs - y * sn, x * sn + y * cs);
            let z = ang.sin();
            if (z > 0.0) != near || (near && rad < 30.0 * look.sc) {
                continue;
            }
            let r = s * 0.045 * [1.0, 0.75, 1.2, 0.85, 1.05][k % 5] * (0.35 + 0.65 * left) * (1.0 + 0.2 * z);
            let q = Quat::from_rotation_z(ang) * Quat::from_rotation_y(-t * 1.3) * Quat::from_rotation_x(kf);
            list.push((k % 6, p, r, q, (0.75 + 0.25 * z.max(0.0)) * left.powf(0.3)));
        }
        list.sort_by(|a, b| a.2.total_cmp(&b.2));
        draw_marbles_batched(tex, &list);
    }

    /// The last black hole: the final marbles fall in, jets blaze, then it collapses.
    fn hole(&self, tex: &Tex, sky: Rect, c: Vec2, s: f32, t: f32) {
        let fall = smooth(COLLAPSE, FLASH - 0.05, t);
        let shrink = 1.0 - fall.powf(2.4);
        let size = s * (0.78 + 0.08 * smooth(0.0, COLLAPSE, t)) * shrink;
        let danger = smooth(0.5, COLLAPSE, t);
        let lens = s * 0.33 * (1.0 + 1.9 * fall) * (1.0 - fall.powf(8.0));
        let look = Look { c, sc: size / 190.0, lens, swirl: 0.5 + 3.5 * fall, danger, near: 1.0 };
        self.back(tex, sky, s, t, &look);
        if size < 1.0 {
            return;
        }
        self.front(tex, s, t, &look);
        // polar jets: twin beams of plasma that flicker and grow as it rages
        let jet = smooth(1.2, 4.8, t) * shrink;
        self.glows(|| {
            if jet > 0.0 {
                let axis = -0.24 + PI / 2.0;
                for side in [-1.0f32, 1.0] {
                    for (k, (w, l, a, col)) in [(0.26, 1.15, 0.22, VIOLET3), (0.13, 1.0, 0.35, BLUE3), (0.06, 0.85, 0.6, ICE3), (0.022, 0.7, 0.95, WHITE3)].into_iter().enumerate() {
                        let flick = 0.85 + 0.15 * (t * (23.0 + k as f32 * 7.0) + side).sin();
                        let len = s * 0.62 * l * jet * flick;
                        let dir = vec2(axis.cos(), axis.sin()) * side;
                        let mid = c + dir * len * 0.5;
                        let width = s * w * (0.6 + 0.4 * jet);
                        draw_texture_ex(&tex.glow, mid.x - width / 2.0, mid.y - len / 2.0, rgba(col, a * jet), DrawTextureParams { dest_size: Some(vec2(width, len)), rotation: axis - PI / 2.0, ..Default::default() });
                    }
                }
            }
            // as it falls, light rushes inwards in rings
            for k in 0..3 {
                let start = COLLAPSE + 0.35 + k as f32 * 0.45;
                let u = ((t - start) / 1.3).clamp(0.0, 1.0);
                if u > 0.0 && u < 1.0 {
                    let rad = s * 0.95 * (1.0 - u).powf(1.6);
                    soft_ring(c, rad, s * (0.05 - 0.03 * u), rgba(ICE3, 0.55 * (u * 4.0).min(1.0) * (1.0 - u)));
                }
            }
            // the heart of it, burning white as it shrinks to a point
            let core = fall * fall;
            if core > 0.0 {
                let g = s * (0.05 + 0.25 * core);
                draw_texture_ex(&tex.glow, c.x - g / 2.0, c.y - g / 2.0, rgba(WHITE3, core), DrawTextureParams { dest_size: Some(vec2(g, g)), ..Default::default() });
            }
        });
    }

    /// The sky as it was, with cracks of light spreading from where the hole was.
    fn cracking(&mut self, tex: &Tex, c: Vec2, s: f32, t: f32) {
        if self.old.is_none() || t >= SHATTER + 0.45 {
            return;
        }
        let after = 1.0 - smooth(SHATTER, SHATTER + 0.45, t);
        let grow = ((t - CRACK) / (SHATTER - CRACK - 0.25)).clamp(0.0, 1.0);
        let front = self.reach * (1.0 - (1.0 - grow).powf(2.2));
        let open = smooth(SHATTER - 1.3, SHATTER, t);
        let cracks = &self.cracks;
        self.glows(|| {
            // light leaks out of the wound in the sky
            let g = s * (0.35 + 0.9 * open);
            draw_texture_ex(&tex.glow, c.x - g / 2.0, c.y - g / 2.0, rgba(ICE3, (0.4 + 0.25 * open) * after), DrawTextureParams { dest_size: Some(vec2(g, g)), ..Default::default() });
            let g = s * 0.12;
            draw_texture_ex(&tex.glow, c.x - g / 2.0, c.y - g / 2.0, rgba(WHITE3, 0.95 * after), DrawTextureParams { dest_size: Some(vec2(g, g)), ..Default::default() });
            for (line, da, db) in cracks {
                if front <= *da {
                    continue;
                }
                // how much of it has run so far, measured along the crack
                let k = ((front - da) / (db - da).max(1.0)).min(1.0);
                let lens: Vec<f32> = line.windows(2).map(|w| w[0].distance(w[1])).collect();
                let mut left = lens.iter().sum::<f32>() * k;
                let mut run = vec![line[0]];
                for (i, &l) in lens.iter().enumerate() {
                    if left >= l {
                        run.push(line[i + 1]);
                        left -= l;
                    } else {
                        run.push(line[i] + (line[i + 1] - line[i]) * (left / l.max(0.001)));
                        break;
                    }
                }
                let tip = run[run.len() - 1];
                let near = 1.0 - (da / self.reach).min(1.0);
                let w = s * (0.0009 + 0.0014 * near + 0.0018 * open);
                ribbon(&run, w * 14.0, rgba(BLUE3, (0.22 + 0.2 * open) * after));
                ribbon(&run, w * 4.0, rgba(ICE3, (0.6 + 0.3 * open) * after));
                ribbon(&run, w * 1.6, rgba(WHITE3, 0.95 * after));
                // where three cracks meet, a knot of light
                soft_cap(run[0], w * 6.0, rgba(ICE3, 0.35 * after));
                if k < 1.0 {
                    // the running tip of a crack is the brightest point on it
                    let g = s * 0.03;
                    draw_texture_ex(&tex.glow, tip.x - g / 2.0, tip.y - g / 2.0, rgba(WHITE3, 0.8), DrawTextureParams { dest_size: Some(vec2(g, g)), ..Default::default() });
                }
            }
        });
    }

    /// What lies past the sky: blinding light, then stars streaming past at light speed.
    fn beyond(&self, tex: &Tex, c: Vec2, s: f32, t: f32) {
        let (sw, sh) = (screen_width(), screen_height());
        let blaze = smooth(SHATTER - 0.3, SHATTER + 0.3, t) * (1.0 - smooth(SHATTER + 0.6, FLY + 1.6, t));
        let arrive = smooth(ARRIVE - 2.5, ARRIVE + 1.0, t);
        let hyper = smooth(SHATTER, FLY + 0.8, t) * (1.0 - smooth(ARRIVE + 1.0, ARRIVE + 6.0, t));
        let f = s * 0.55;
        let v = Self::speed(t);
        self.glows(|| {
            if blaze > 0.0 {
                soft_dot(c, sw.max(sh) * (0.45 + 0.35 * blaze), rgba(ICE3, 0.5 * blaze));
                soft_dot(c, s * (0.2 + 0.2 * blaze), rgba(WHITE3, 0.9 * blaze));
            }
            if hyper > 0.0 {
                // the stars: streaks while at speed, points of light once slowed
                for st in &self.stars {
                    let z = st.p.z;
                    let p = c + vec2(st.p.x, st.p.y) / z * f;
                    if p.x < -40.0 || p.y < -40.0 || p.x > sw + 40.0 || p.y > sh + 40.0 {
                        continue;
                    }
                    let z2 = z + v * 0.09 + 0.004;
                    let q = c + vec2(st.p.x, st.p.y) / z2 * f;
                    let near = (1.0 - z / 1.6).clamp(0.0, 1.0);
                    let a = hyper * st.bright * near.powf(1.3) * smooth(0.0, 0.25, near);
                    let w = (s * 0.0022 / z.max(0.2)).clamp(1.2, s * 0.006);
                    streak(&tex.glow, q, p, w * 5.0, rgba(st.tint, a * 0.35));
                    streak(&tex.glow, q, p, w * 1.6, rgba(WHITE3, a * 0.9));
                }
                // rings of light we pass through, a gate every so far
                for k in 0..5 {
                    let z = 1.6 - ((self.went * 0.5 + k as f32 * 0.32) % 1.6);
                    if z < 0.06 {
                        continue;
                    }
                    let rad = f * 1.25 / z;
                    let a = hyper * smooth(1.6, 0.9, z) * smooth(0.06, 0.4, z) * smooth(0.6, 1.8, v) * 0.22;
                    let col = [ICE3, VIOLET3, BLUE3, ICE3, VIOLET3][k];
                    soft_ring(c, rad, s * 0.05 / z.max(0.3), rgba(col, a));
                }
                // where we're going: a point of light ahead
                let g = s * (0.18 + 0.1 * (t * 3.0).sin().abs() * hyper);
                draw_texture_ex(&tex.glow, c.x - g / 2.0, c.y - g / 2.0, rgba(WHITE3, 0.55 * hyper * (1.0 - arrive)), DrawTextureParams { dest_size: Some(vec2(g, g)), ..Default::default() });
            }
        });
        if arrive > 0.0 {
            self.galaxy(tex, c, s, t, arrive);
        }
    }

    /// The new galaxy, rushing up as we slow, then turning gently behind the credits.
    fn galaxy(&self, tex: &Tex, c: Vec2, s: f32, t: f32, arrive: f32) {
        let near = 0.12 + 0.88 * arrive.powf(0.7);
        let drift = smooth(ARRIVE, END, t);
        let rad = s * 0.47 * near * (1.0 + 0.18 * drift);
        let fade = arrive * (1.0 - 0.45 * smooth(DEDICATION - 2.0, DEDICATION + 2.0, t)) * (1.0 - 0.25 * smooth(CREDITS - 1.0, CREDITS + 3.0, t));
        let turn = t * 0.035;
        let (tilt, lean) = (0.46, -0.32f32);
        let (ls, lc) = lean.sin_cos();
        let at = c + vec2(0.0, -s * 0.02);
        self.glows(|| {
            // the glow of a hundred billion suns
            for (g, a, col) in [(1.5, 0.22, BLUE3), (0.75, 0.45, [1.0, 0.86, 0.7]), (0.28, 0.9, [1.0, 0.95, 0.88])] {
                let w = rad * g * 2.0;
                draw_texture_ex(&tex.glow, at.x - w / 2.0, at.y - w * tilt / 2.0 - w * 0.0, rgba(col, a * fade), DrawTextureParams { dest_size: Some(vec2(w, w * (tilt + 0.25))), rotation: lean, ..Default::default() });
            }
            for k in &self.galaxy {
                let a = k.a + turn * (1.2 - 0.5 * k.r);
                let (x, y) = (a.cos() * k.r * rad, a.sin() * k.r * rad * tilt);
                let p = at + vec2(x * lc - y * ls, x * ls + y * lc);
                let tw = 0.8 + 0.2 * (t * 1.7 + k.a * 13.0).sin();
                let size = (s * 0.0042 * k.size * near).max(2.0);
                draw_texture_ex(&tex.glow, p.x - size / 2.0, p.y - size / 2.0, rgba(k.c, k.bright * fade * tw), DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
            }
        });
    }

    /// The sky breaking away in shards, flung past us as we fly into the light.
    fn shatter(&self, c: Vec2, _s: f32, t: f32) {
        let Some((sky, _)) = &self.old else { return };
        if t < SHATTER || t > FLY + 5.5 {
            return;
        }
        let mut v = vec![];
        let mut i = vec![];
        let mut rims = vec![];
        for sh in &self.shards {
            let tau = (t - SHATTER - sh.delay * 0.7).max(0.0);
            let z = 1.0 - (tau * 0.13 + tau * tau * 0.085) * sh.push;
            if z < 0.07 {
                continue;
            }
            let fade = ((z - 0.07) / 0.3).clamp(0.0, 1.0);
            let (sa, ca) = (sh.spin * tau).sin_cos();
            let squash = (sh.tilt * tau).cos();
            let out = (sh.mid - c).normalize_or_zero() * tau * tau * 26.0 * sh.push;
            let place = |p: Vec2| {
                let d = p - sh.mid;
                let d = vec2(d.x * ca - d.y * sa, (d.x * sa + d.y * ca) * squash);
                c + (sh.mid + out + d - c) / z
            };
            let lit = (tau * 3.0).min(1.0);
            let shade = 1.0 + 0.5 * lit * (1.0 - squash.abs());
            if v.len() + sh.pts.len() + 1 > 60_000 {
                continue;
            }
            let base = v.len() as u16;
            let tint = Color::new(shade.min(1.6) * 0.9, shade.min(1.6) * 0.95, shade.min(1.6), fade);
            let (q, uv) = (place(sh.mid), sh.uv.iter().copied().sum::<Vec2>() / sh.uv.len() as f32);
            v.push(Vertex::new(q.x, q.y, 0.0, uv.x, uv.y, tint));
            for (p, uv) in sh.pts.iter().zip(&sh.uv) {
                let q = place(*p);
                v.push(Vertex::new(q.x, q.y, 0.0, uv.x, uv.y, tint));
            }
            let n = sh.pts.len() as u16;
            for k in 0..n {
                i.extend([base, base + 1 + k, base + 1 + (k + 1) % n]);
            }
            if tau > 0.0 || t >= SHATTER {
                let pts: Vec<Vec2> = sh.pts.iter().map(|&p| place(p)).collect();
                rims.push((pts, fade * (0.5 + 0.5 * lit) * (0.4 + 0.6 * (1.0 - squash.abs()))));
            }
        }
        if !v.is_empty() {
            draw_mesh(&Mesh { vertices: v, indices: i, texture: Some(sky.clone()) });
        }
        // their broken edges catch the light pouring through
        self.glows(|| {
            for (pts, a) in &rims {
                for k in 0..pts.len() {
                    let (p, q) = (pts[k], pts[(k + 1) % pts.len()]);
                    draw_line(p.x, p.y, q.x, q.y, 6.0, rgba(BLUE3, 0.25 * a));
                    draw_line(p.x, p.y, q.x, q.y, 2.0, rgba(ICE3, 0.9 * a));
                }
            }
        });
    }

    /// The singularity bursting: a white-out and shock waves racing across the sky.
    fn burst(&self, tex: &Tex, c: Vec2, s: f32, t: f32) {
        let u = t - FLASH;
        if !(-0.02..3.0).contains(&u) {
            return;
        }
        let (sw, sh) = (screen_width(), screen_height());
        let far = vec2(sw, sh).length() * 0.6;
        self.glows(|| {
            for (k, col) in [WHITE3, ICE3, VIOLET3, BLUE3].into_iter().enumerate() {
                let w = u - k as f32 * 0.09;
                if w <= 0.0 {
                    continue;
                }
                let rad = far * 1.4 * (1.0 - (-w * 1.9).exp()) + s * 0.6 * w;
                let a = (1.0 - w / 2.2).max(0.0).powf(1.5) * [0.95, 0.7, 0.45, 0.35][k];
                soft_ring(c, rad, s * (0.03 + 0.10 * w), rgba(col, a));
            }
            let g = s * (0.3 + 2.4 * (u.max(0.0) * 3.0).min(1.0));
            draw_texture_ex(&tex.glow, c.x - g / 2.0, c.y - g / 2.0, rgba(WHITE3, (1.0 - u / 1.2).clamp(0.0, 1.0)), DrawTextureParams { dest_size: Some(vec2(g, g)), ..Default::default() });
        });
        let white = if u < 0.0 { 0.0 } else { (-u * 2.6).exp() };
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.92, 0.97, 1.0, white));
    }
}

/// A bent line of light, soft across its width, its corners mitred so the bends don't show.
fn ribbon(pts: &[Vec2], w: f32, col: Color) {
    if pts.len() < 2 || col.a <= 0.003 {
        return;
    }
    let clear = Color::new(col.r, col.g, col.b, 0.0);
    let dir = |i: usize| (pts[i + 1] - pts[i]).normalize_or_zero();
    let mut v = Vec::with_capacity(pts.len() * 3);
    let mut idx = Vec::with_capacity(pts.len() * 12);
    for i in 0..pts.len() {
        let (d0, d1) = (dir(i.saturating_sub(1).min(pts.len() - 2)), dir(i.min(pts.len() - 2)));
        let n = (d0.perp() + d1.perp()).normalize_or_zero();
        let side = n * (w / 2.0) / n.dot(d0.perp()).max(0.5);
        for (p, c) in [(pts[i] - side, clear), (pts[i], col), (pts[i] + side, clear)] {
            v.push(Vertex::new(p.x, p.y, 0.0, 0.5, 0.5, c));
        }
        if i > 0 {
            let (a, b) = ((i as u16 - 1) * 3, i as u16 * 3);
            idx.extend([a, a + 1, b, a + 1, b + 1, b, a + 1, a + 2, b + 1, a + 2, b + 2, b + 1]);
        }
    }
    draw_mesh(&Mesh { vertices: v, indices: idx, texture: None });
}

/// A round glow that falls off smoothly (a mesh, so a big one shows no banding).
fn soft_dot(c: Vec2, r: f32, col: Color) {
    disc(c, r, col, &[(0.0, 1.0), (0.12, 0.78), (0.28, 0.46), (0.48, 0.2), (0.72, 0.06), (1.0, 0.0)]);
}

/// A round end for a `soft_line`: the same straight fall-off, so the joins don't show.
fn soft_cap(c: Vec2, r: f32, col: Color) {
    disc(c, r, col, &[(0.0, 1.0), (0.5, 0.5), (1.0, 0.0)]);
}

fn disc(c: Vec2, r: f32, col: Color, rings: &[(f32, f32)]) {
    if col.a <= 0.003 || r <= 0.0 {
        return;
    }
    let n = ((r * 0.2) as usize).clamp(16, 96);
    let mut v = vec![Vertex::new(c.x, c.y, 0.0, 0.5, 0.5, col)];
    for &(k, a) in &rings[1..] {
        for j in 0..n {
            let ang = j as f32 / n as f32 * TAU;
            let p = c + vec2(ang.cos(), ang.sin()) * r * k;
            v.push(Vertex::new(p.x, p.y, 0.0, 0.5, 0.5, Color::new(col.r, col.g, col.b, col.a * a)));
        }
    }
    let mut idx = vec![];
    for j in 0..n as u16 {
        let jn = (j + 1) % n as u16;
        idx.extend([0, 1 + j, 1 + jn]);
        for ring in 0..rings.len() as u16 - 2 {
            let (a, b) = (1 + ring * n as u16, 1 + (ring + 1) * n as u16);
            idx.extend([a + j, b + j, a + jn, a + jn, b + j, b + jn]);
        }
    }
    draw_mesh(&Mesh { vertices: v, indices: idx, texture: None });
}

/// A star streaking past: the glow drawn out from `q` to `p`, tapered at both ends.
fn streak(glow: &Texture2D, q: Vec2, p: Vec2, w: f32, col: Color) {
    let d = p - q;
    let len = d.length() + w;
    let mid = (p + q) / 2.0;
    draw_texture_ex(glow, mid.x - len / 2.0, mid.y - w / 2.0, col, DrawTextureParams { dest_size: Some(vec2(len, w)), rotation: d.y.atan2(d.x), ..Default::default() });
}

/// A soft ring of light: bright down its middle, fading to nothing on both sides.
fn soft_ring(c: Vec2, r: f32, w: f32, col: Color) {
    if col.a <= 0.003 || r <= 0.0 {
        return;
    }
    let n = ((r * 0.25) as usize).clamp(48, 160);
    let mut v = Vec::with_capacity(n * 3);
    let mut idx = Vec::with_capacity(n * 12);
    let clear = Color::new(col.r, col.g, col.b, 0.0);
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        let d = vec2(a.cos(), a.sin());
        for (rr, cc) in [((r - w).max(0.0), clear), (r, col), (r + w, clear)] {
            let p = c + d * rr;
            v.push(Vertex::new(p.x, p.y, 0.0, 0.5, 0.5, cc));
        }
        let (a0, b0) = ((k * 3) as u16, (((k + 1) % n) * 3) as u16);
        for j in 0..2u16 {
            idx.extend([a0 + j, b0 + j, a0 + j + 1, b0 + j, b0 + j + 1, a0 + j + 1]);
        }
    }
    draw_mesh(&Mesh { vertices: v, indices: idx, texture: None });
}
