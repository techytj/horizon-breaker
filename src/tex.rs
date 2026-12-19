// Procedural art: supersampled glass marbles, weapon sprites,
// gold medallions, background and glow, plus text helpers.
use crate::level::PALETTE;
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
use macroquad::prelude::*;

pub struct Tex {
    /// Meteors: per colour a surface map (left half colour, right half height and glow,
    /// longitude across, latitude down) and the shader that draws it as tumbling rock.
    pub meteor: Vec<Texture2D>,
    pub meteor_mat: Material,
    /// The original glass marbles (Settings > Marble style): flat face for icons, whole
    /// surface for rolling, and the shader that rolls it.
    pub marble: Vec<Texture2D>,
    pub sphere: Vec<Texture2D>,
    pub roll_mat: Material,
    /// Draw glass marbles instead of meteors (set from Settings each frame).
    pub glass: std::cell::Cell<bool>,
    pub shade: Texture2D,
    pub spec: Texture2D,
    pub bg: Texture2D,
    /// The sky being faded out while a new one (`bg`) fades in, and how far along (0..1)
    pub bg_prev: Option<Texture2D>,
    pub bg_fade: f32,
    /// bends the sky around each black hole (blackhole.rs)
    pub lens_mat: Material,
    pub glow: Texture2D,
    pub flame: Texture2D,
    pub plasma: Texture2D,
    pub crystal: Texture2D,
    #[allow(dead_code)]
    pub medal: Texture2D,
    /// The meteors that lanes tunnel through.
    pub rocks: crate::rocktex::RockTex,
    pub cannon: crate::cannontex::Cannon,
    pub hole: crate::blackhole::HoleTex,
    pub gate: crate::gate::GateTex,
    pub badge: crate::badge::BadgeTex,
    pub pads: crate::padtex::PadTex,
    pub boss: crate::bosses::BossTex,
    pub font: Font,
}

pub fn draw_marble(tex: &Tex, color: usize, p: Vec2, r: f32, rot: f32, alpha: f32) {
    if tex.glass.get() {
        if alpha <= 0.0 || r <= 0.0 {
            return;
        }
        let size = vec2(r * 2.0, r * 2.0);
        let wc = Color::new(1.0, 1.0, 1.0, alpha);
        draw_texture_ex(&tex.marble[color], p.x - r, p.y - r, wc, DrawTextureParams { dest_size: Some(size), rotation: rot, ..Default::default() });
        draw_texture_ex(&tex.shade, p.x - r, p.y - r, wc, DrawTextureParams { dest_size: Some(size), ..Default::default() });
        draw_texture_ex(&tex.spec, p.x - r, p.y - r, wc, DrawTextureParams { dest_size: Some(size), ..Default::default() });
        return;
    }
    draw_marble_rolled(tex, color, p, r, Quat::from_rotation_z(rot), alpha);
}

fn make_marble(ci: usize, base: Vec3) -> Image {
    render(128, |x, y| {
        let d = (x * x + y * y).sqrt();
        if d > 1.0 {
            return Vec4::ZERO;
        }
        // deep glass: brighter core, richer edge
        let deep = base * (0.55 + 0.6 * (1.0 - d * d));
        // swirling inner veins
        let n = fbm(x * 2.2 + 7.0 * ci as f32, y * 2.2, ci as i32 * 31);
        let vein = (1.0 - ((n * 9.0 + x * 2.0).sin()).abs()).powf(6.0);
        let mut col = deep.lerp(Vec3::ONE.lerp(base, 0.35), vein * 0.45);
        // cloudy depth
        col *= 0.88 + 0.24 * fbm(x * 4.0, y * 4.0, 99 + ci as i32);
        Vec4::new(col.x.min(1.0), col.y.min(1.0), col.z.min(1.0), 1.0)
    })
}

/// The whole surface of glass marble colour `ci`: the same glass, veins and clouds as
/// make_marble, worked out on the sphere itself so it rolls without a seam.
fn make_sphere(ci: usize, base: Vec3) -> Image {
    const W: u32 = 128;
    const H: u32 = 64;
    const SS: u32 = 3;
    let mut img = Image::gen_image_color(W as u16, H as u16, BLACK);
    let off = vec3(7.0 * ci as f32, 3.1 * ci as f32, 0.0);
    for y in 0..H {
        for x in 0..W {
            let mut acc = Vec3::ZERO;
            for sy in 0..SS {
                for sx in 0..SS {
                    let lon = ((x * SS + sx) as f32 + 0.5) / (W * SS) as f32 * std::f32::consts::TAU - std::f32::consts::PI;
                    let lat = ((y * SS + sy) as f32 + 0.5) / (H * SS) as f32 * std::f32::consts::PI - std::f32::consts::FRAC_PI_2;
                    let p = vec3(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
                    let n = crate::space::fbm3(p * 1.4 + off, 5, ci as i32 * 31);
                    let vein = (1.0 - ((n * 14.0 + p.x * 2.0).sin()).abs()).powf(6.0);
                    let mut col = base.lerp(Vec3::ONE.lerp(base, 0.35), vein * 0.5);
                    col *= 0.86 + 0.28 * crate::space::fbm3(p * 2.6 + off, 4, 99 + ci as i32);
                    acc += col;
                }
            }
            let c = acc / (SS * SS) as f32;
            img.set_pixel(x, y, Color::new(c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), 1.0));
        }
    }
    img
}

// Glass marble: each pixel of the disc is a point on the facing half of the sphere;
// turning it back by the marble's orientation (quaternion q) gives the surface point.
const ROLL_FRAGMENT: &str = r#"#version 100
precision highp float;
varying lowp vec4 color;
varying highp vec2 uv;
varying highp vec4 q;
uniform sampler2D Texture;
void main() {
    vec2 p = uv * 2.0 - 1.0;
    float d2 = dot(p, p);
    if (d2 > 1.0) discard;
    vec3 n = vec3(p, -sqrt(1.0 - d2));
    vec3 a = -q.xyz;
    vec3 b = n + 2.0 * cross(a, cross(a, n) + q.w * n);
    float lon = atan(b.y, b.x) / 6.2831853 + 0.5;
    float lat = asin(clamp(b.z, -1.0, 1.0)) / 3.1415927 + 0.5;
    vec3 c = texture2D(Texture, vec2(lon, lat)).rgb * (0.55 + 0.6 * (1.0 - d2));
    float edge = 1.0 - smoothstep(0.93, 1.0, sqrt(d2));
    gl_FragColor = vec4(min(c, vec3(1.0)), color.a * edge);
}"#;

/// Draw a square sprite centred on `p`, `size` wide, rotated.
pub fn sprite(t: &Texture2D, p: Vec2, size: Vec2, rot: f32, c: Color) {
    draw_texture_ex(t, p.x - size.x / 2.0, p.y - size.y / 2.0, c, DrawTextureParams { dest_size: Some(size), rotation: rot, ..Default::default() });
}

/// The size a text is rendered at, and the scale it's drawn with, for a wanted size.
/// The font makes a fresh set of letter images for every size it's asked for, and
/// that takes a while: text that grows or shrinks would make new ones every frame
/// (a stutter). So sizes come from a fixed ladder, the step at or just above the
/// wanted size, scaled down to it, and each step's letters are made only once.
pub fn fq(size: u16) -> (u16, f32) {
    const LADDER: [u16; 39] = [6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 26, 28, 30, 32, 36, 40, 44, 48, 54, 60, 66, 72, 80, 88, 96, 108, 120, 136, 152, 176, 200, 232, 272, 320];
    let size = size.max(1);
    match LADDER.iter().find(|&&q| q >= size) {
        Some(&q) => (q, size as f32 / q as f32),
        None => (size, 1.0),
    }
}

pub fn text_left(tex: &Tex, t: &str, p: Vec2, size: f32, c: Color) {
    let fs = size.round().max(6.0) as u16;
    draw_text_ex(t, p.x, p.y, TextParams { font: Some(&tex.font), font_size: fq(fs).0, font_scale: fq(fs).1, color: c, ..Default::default() });
}

pub(crate) fn tex_from(img: &Image) -> Texture2D {
    let t = Texture2D::from_image(img);
    t.set_filter(FilterMode::Linear);
    t
}

// ---------------------------------------------------------------- noise
fn hash(x: i32, y: i32, seed: i32) -> f32 {
    let mut h = (x.wrapping_mul(374761393)) ^ (y.wrapping_mul(668265263)) ^ seed.wrapping_mul(1442695041);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

fn vnoise(x: f32, y: f32, seed: i32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(fx), s(fy));
    let a = hash(xi, yi, seed);
    let b = hash(xi + 1, yi, seed);
    let c = hash(xi, yi + 1, seed);
    let d = hash(xi + 1, yi + 1, seed);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

pub(crate) fn fbm(x: f32, y: f32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for o in 0..5 {
        sum += amp * vnoise(x * f, y * f, seed + o);
        f *= 2.0;
        amp *= 0.5;
    }
    sum
}

/// `f(0) .. f(n-1)`, worked out on every core at once.
pub(crate) fn par_map<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map(|t| t.get()).unwrap_or(4).min(n.max(1));
    let mut got: Vec<(usize, T)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| {
                    let mut mine = vec![];
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        if k >= n {
                            break mine;
                        }
                        mine.push((k, f(k)));
                    }
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    got.sort_by_key(|(k, _)| *k);
    got.into_iter().map(|(_, t)| t).collect()
}

/// Build an N×N image by averaging 3×3 samples per pixel (smooth edges).
/// `f(x, y)` gets coordinates in -1..1 and returns straight (non-premultiplied) RGBA.
/// (Rows are shared out over every core: on a TV box this is most of the startup time.)
pub(crate) fn render<F: Fn(f32, f32) -> Vec4 + Sync>(n: u16, f: F) -> Image {
    let mut img = Image::gen_image_color(n, n, Color::new(0.0, 0.0, 0.0, 0.0));
    const SS: usize = 3;
    let mut px = vec![[0u8; 4]; n as usize * n as usize];
    crate::space::par_rows(&mut px, n as usize, |x, y, out| {
        let (x, y) = (x as u16, y as u16);
        {
            let mut acc = Vec3::ZERO;
            let mut a = 0.0;
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = (x as f32 + (sx as f32 + 0.5) / SS as f32) / n as f32 * 2.0 - 1.0;
                    let py = (y as f32 + (sy as f32 + 0.5) / SS as f32) / n as f32 * 2.0 - 1.0;
                    let c = f(px, py);
                    acc += c.truncate() * c.w;
                    a += c.w;
                }
            }
            let k = (SS * SS) as f32;
            let col = if a > 0.0 { acc / a } else { Vec3::ZERO };
            *out = Color::new(col.x, col.y, col.z, a / k).into();
        }
    });
    img.bytes = px.concat();
    img
}


/// 3D cellular noise: distance to the nearest and second-nearest feature point.
pub(crate) fn worley(p: Vec3, seed: i32) -> (f32, f32) {
    let c = p.floor();
    let (mut f1, mut f2) = (9.0f32, 9.0f32);
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let cell = c + vec3(dx as f32, dy as f32, dz as f32);
                let (ix, iy, iz) = (cell.x as i32, cell.y as i32, cell.z as i32);
                let h = |k: i32| hash(ix.wrapping_mul(31).wrapping_add(iz.wrapping_mul(977)), iy, seed.wrapping_add(k * 7919));
                let fp = cell + vec3(h(1), h(2), h(3));
                let d = fp.distance(p);
                if d < f1 {
                    f2 = f1;
                    f1 = d;
                } else if d < f2 {
                    f2 = d;
                }
            }
        }
    }
    (f1, f2)
}

/// Meteor surface for colour `ci`: a scorched crust broken into plates with molten
/// seams glowing in the colour, thumbprint dimples and a few craters; left half RGB,
/// right half R = lump height, G = glow.
fn make_meteor(ci: usize) -> Image {
    const W: u32 = 160;
    const H: u32 = 80;
    const SS: u32 = 2;
    let (tr, tg, tb) = PALETTE[ci];
    let hue = vec3(tr as f32, tg as f32, tb as f32) / 255.0;
    let mut img = Image::gen_image_color((W * 2) as u16, H as u16, BLACK);
    let off = vec3(11.0 * ci as f32, 5.3 * ci as f32, 2.0);
    for y in 0..H {
        for x in 0..W {
            let (mut col, mut hgt, mut glo) = (Vec3::ZERO, 0.0, 0.0);
            for sy in 0..SS {
                for sx in 0..SS {
                    let lon = ((x * SS + sx) as f32 + 0.5) / (W * SS) as f32 * std::f32::consts::TAU - std::f32::consts::PI;
                    let lat = ((y * SS + sy) as f32 + 0.5) / (H * SS) as f32 * std::f32::consts::PI - std::f32::consts::FRAC_PI_2;
                    let p = vec3(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
                    // plates: the seam between two cells glows, wobbled so it isn't geometric
                    let wob = vec3(crate::space::fbm3(p * 3.0 + off, 3, 5), crate::space::fbm3(p * 3.0 + off, 3, 6), 0.0) * 0.35;
                    let (a1, a2) = worley(p * 2.4 + off + wob, 11);
                    let seam = (1.0 - ((a2 - a1) / 0.15)).clamp(0.0, 1.0).powf(1.3);
                    // thumbprint dimples (regmaglypts) shade each plate
                    let (b1, _) = worley(p * 6.0 + off * 1.7, 23);
                    let dimple = (b1 * 1.4).min(1.0);
                    // a few small craters with bright rims
                    let (c1, _) = worley(p * 3.3 + off * 0.6, 37);
                    let crater = if c1 < 0.16 { 0.45 } else if c1 < 0.2 { -0.25 } else { 0.0 };
                    let grain = crate::space::fbm3(p * 9.0 + off, 3, 51);
                    let crust = vec3(0.17, 0.15, 0.14).lerp(hue * 0.7, 0.6) * (0.55 + 0.6 * dimple + 0.35 * grain) * (1.0 - crater);
                    // molten seams and crater floors burn in the full colour, a little hotter at the core
                    let heat = (seam + if c1 < 0.12 { 0.5 } else { 0.0 }).min(1.0);
                    let molten = hue.lerp(Vec3::ONE, 0.25 * seam * seam);
                    col += crust.lerp(molten, heat);
                    hgt += crate::space::fbm3(p * 1.3 + off * 0.5, 3, 7);
                    glo += heat;
                }
            }
            let k = (SS * SS) as f32;
            let c = col / k;
            img.set_pixel(x, y, Color::new(c.x.min(1.0), c.y.min(1.0), c.z.min(1.0), 1.0));
            img.set_pixel(x + W, y, Color::new((hgt / k).clamp(0.0, 1.0), (glo / k).clamp(0.0, 1.0), 0.0, 1.0));
        }
    }
    img
}

// A lumpy rock: the outline at each edge direction comes from the height of the
// surface point there, the face is lit from the top left, cracks glow unlit.
const METEOR_FRAGMENT: &str = r#"#version 100
precision highp float;
varying lowp vec4 color;
varying highp vec2 uv;
varying highp vec4 q;
uniform sampler2D Texture;
vec3 back(vec3 n) { vec3 a = -q.xyz; return n + 2.0 * cross(a, cross(a, n) + q.w * n); }
vec2 ll(vec3 b) { return vec2(atan(b.y, b.x) / 6.2831853 + 0.5, asin(clamp(b.z, -1.0, 1.0)) / 3.1415927 + 0.5); }
void main() {
    vec2 p = (uv * 2.0 - 1.0) * 1.08;
    float d = length(p);
    vec2 e = d > 0.0001 ? p / d : vec2(1.0, 0.0);
    vec2 eu = ll(back(vec3(e, 0.0)));
    float h = texture2D(Texture, vec2(eu.x * 0.5 + 0.5, eu.y)).r;
    float lim = 0.74 + 0.36 * h;
    if (d > lim) discard;
    float k = d / lim;
    vec3 n = vec3(p / lim, -sqrt(max(1.0 - k * k, 0.0)));
    vec2 t = ll(back(normalize(n)));
    vec3 c = texture2D(Texture, vec2(t.x * 0.5, t.y)).rgb;
    float glo = texture2D(Texture, vec2(t.x * 0.5 + 0.5, t.y)).g;
    vec3 L = normalize(vec3(-0.5, -0.6, -0.62));
    float diff = max(dot(n, L), 0.0);
    vec3 lit = c * (0.38 + 0.95 * diff);
    vec3 outc = mix(lit, c * 1.15, glo);
    float edge = 1.0 - smoothstep(0.92, 1.0, k);
    gl_FragColor = vec4(min(outc, vec3(1.0)), color.a * edge);
}"#;

const ROLL_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying lowp vec4 color;
varying highp vec2 uv;
varying highp vec4 q;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
    q = normal;
}"#;

/// Draw a chain marble rolled to orientation `q` (the body-to-screen rotation, with
/// x right, y down and z into the screen), then its fixed shading and highlights.
pub fn draw_marble_rolled(tex: &Tex, color: usize, p: Vec2, r: f32, q: Quat, alpha: f32) {
    if alpha <= 0.0 || r <= 0.0 {
        return;
    }
    let glass = tex.glass.get();
    if !glass {
        // a soft glow in its colour, so the colour reads at a glance, then the rock
        let (cr, cg, cb) = PALETTE[color];
        crate::draw::glow(tex, p, r * 3.8, Color::new(cr as f32 / 255.0, cg as f32 / 255.0, cb as f32 / 255.0, 0.9 * alpha));
    }
    let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
    let qn = Vec4::new(q.x, q.y, q.z, q.w);
    let v = |x: f32, y: f32, u: f32, w: f32| Vertex { position: vec3(x, y, 0.0), uv: vec2(u, w), color: [255, 255, 255, a], normal: qn };
    let mesh = Mesh {
        vertices: vec![v(p.x - r, p.y - r, 0.0, 0.0), v(p.x + r, p.y - r, 1.0, 0.0), v(p.x + r, p.y + r, 1.0, 1.0), v(p.x - r, p.y + r, 0.0, 1.0)],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: Some(if glass { tex.sphere[color].clone() } else { tex.meteor[color].clone() }),
    };
    gl_use_material(if glass { &tex.roll_mat } else { &tex.meteor_mat });
    draw_mesh(&mesh);
    gl_use_default_material();
    if glass {
        // glass: fixed shading and highlights over the turning surface
        let size = vec2(r * 2.0, r * 2.0);
        let wc = Color::new(1.0, 1.0, 1.0, alpha);
        draw_texture_ex(&tex.shade, p.x - r, p.y - r, wc, DrawTextureParams { dest_size: Some(size), ..Default::default() });
        draw_texture_ex(&tex.spec, p.x - r, p.y - r, wc, DrawTextureParams { dest_size: Some(size), ..Default::default() });
    }
}

/// A whole chain of plain marbles, (colour, centre, radius, turn, alpha) each, drawn
/// in a handful of batches instead of two or three draw calls apiece: all the glows,
/// then the surfaces one colour at a time, then the glass shading and highlights.
/// Looks the same as `draw_marble_rolled` on each (marbles in a chain barely overlap).
pub fn draw_marbles_batched(tex: &Tex, list: &[(usize, Vec2, f32, Quat, f32)]) {
    let glass = tex.glass.get();
    if !glass && !crate::draw::skip("mglow") {
        for &(color, p, r, _, alpha) in list {
            let (cr, cg, cb) = PALETTE[color];
            crate::draw::glow(tex, p, r * 3.8, Color::new(cr as f32 / 255.0, cg as f32 / 255.0, cb as f32 / 255.0, 0.9 * alpha.clamp(0.0, 1.0)));
        }
    }
    gl_use_material(if glass { &tex.roll_mat } else { &tex.meteor_mat });
    for c in 0..PALETTE.len() {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        for &(color, p, r, q, alpha) in list {
            if color != c || alpha <= 0.0 || r <= 0.0 || crate::draw::skip("mrock") {
                continue;
            }
            let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
            let qn = Vec4::new(q.x, q.y, q.z, q.w);
            let v = |x: f32, y: f32, u: f32, w: f32| Vertex { position: vec3(x, y, 0.0), uv: vec2(u, w), color: [255, 255, 255, a], normal: qn };
            let n = vertices.len() as u16;
            vertices.extend([v(p.x - r, p.y - r, 0.0, 0.0), v(p.x + r, p.y - r, 1.0, 0.0), v(p.x + r, p.y + r, 1.0, 1.0), v(p.x - r, p.y + r, 0.0, 1.0)]);
            indices.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
            if vertices.len() >= 4000 {
                let texture = Some(if glass { tex.sphere[c].clone() } else { tex.meteor[c].clone() });
                draw_mesh(&Mesh { vertices: std::mem::take(&mut vertices), indices: std::mem::take(&mut indices), texture });
            }
        }
        if !vertices.is_empty() {
            let texture = Some(if glass { tex.sphere[c].clone() } else { tex.meteor[c].clone() });
            draw_mesh(&Mesh { vertices, indices, texture });
        }
    }
    gl_use_default_material();
    if glass {
        for t in [&tex.shade, &tex.spec] {
            for &(_, p, r, _, alpha) in list {
                if alpha <= 0.0 || r <= 0.0 {
                    continue;
                }
                draw_texture_ex(t, p.x - r, p.y - r, Color::new(1.0, 1.0, 1.0, alpha), DrawTextureParams { dest_size: Some(vec2(r * 2.0, r * 2.0)), ..Default::default() });
            }
        }
    }
}

/// Build every picture the game uses, showing progress on `load` between the steps.
pub async fn make_textures(load: &mut Loading) -> Tex {
    // every colour's meteor, marble and rolling-sphere pictures at once, one per core
    let tint = |&(r, g, b): &(u8, u8, u8)| vec3(r as f32, g as f32, b as f32) / 255.0;
    let nc = PALETTE.len();
    let mut imgs = par_map(nc * 3, |k| {
        let ci = k % nc;
        match k / nc {
            0 => make_meteor(ci),
            1 => make_marble(ci, tint(&PALETTE[ci])),
            _ => make_sphere(ci, tint(&PALETTE[ci])),
        }
    })
    .into_iter()
    .map(|i| tex_from(&i));
    let meteor: Vec<Texture2D> = imgs.by_ref().take(nc).collect();
    let marble: Vec<Texture2D> = imgs.by_ref().take(nc).collect();
    let sphere: Vec<Texture2D> = imgs.collect();
    load.show(0.25).await;
    let meteor_mat = load_material(
        ShaderSource::Glsl { vertex: ROLL_VERTEX, fragment: METEOR_FRAGMENT },
        MaterialParams {
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("meteor shader");
    let roll_mat = load_material(
        ShaderSource::Glsl { vertex: ROLL_VERTEX, fragment: ROLL_FRAGMENT },
        MaterialParams {
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("marble roll shader");

    let light = vec3(-0.45, -0.6, 0.66).normalize();
    let half = vec3(light.x, light.y, light.z + 1.0).normalize();
    let shade = render(128, |x, y| {
        let d2 = x * x + y * y;
        if d2 > 1.0 {
            return Vec4::ZERO;
        }
        let n = vec3(x, y, (1.0 - d2).sqrt());
        let diff = n.dot(light).max(0.0);
        let rim = (1.0 - n.z).powf(2.5);
        let dark = ((1.0 - diff) * 0.55 + rim * 0.35).clamp(0.0, 0.85);
        Vec4::new(0.0, 0.0, 0.0, dark)
    });
    let spec = render(128, |x, y| {
        let d2 = x * x + y * y;
        if d2 > 1.0 {
            return Vec4::ZERO;
        }
        let n = vec3(x, y, (1.0 - d2).sqrt());
        // sharp key highlight + soft bloom around it
        let hot = n.dot(half).max(0.0).powf(90.0) * 1.3 + n.dot(half).max(0.0).powf(12.0) * 0.18;
        // window reflection: a soft curved band near the top
        let band = {
            let by = y + 0.62 - 0.25 * x * x;
            (1.0 - (by / 0.09).abs()).clamp(0.0, 1.0) * (1.0 - (x / 0.55).abs()).clamp(0.0, 1.0) * 0.28
        };
        // caustic: light focused through the glass onto the far side
        let caustic = {
            let cx = x - 0.38;
            let cy = y - 0.45;
            (1.0 - (cx * cx + cy * cy).sqrt() / 0.42).clamp(0.0, 1.0).powf(2.0) * 0.32
        };
        // thin fresnel rim
        let rim = ((1.0 - n.z).powf(5.0) * 0.5) * (0.5 + 0.5 * (-y));
        Vec4::new(1.0, 1.0, 1.0, (hot + band + caustic + rim).clamp(0.0, 1.0))
    });

    // fireball: turbulent teardrop flame pointing up (-y); tail below
    let flame = render(128, |x, y| {
        let ty = (y + 1.0) / 2.0; // 0 top .. 1 bottom
        let width = 0.06 + 0.6 * (ty * 3.14).sin().max(0.0).powf(0.8) * (1.0 - ty * 0.35);
        let n = fbm(x * 3.0, y * 2.5 - 3.0, 5);
        let edge = 1.0 - (x.abs() / width.max(0.05)) + (n - 0.5) * 0.9;
        let core = (1.0 - ((x * x) * 6.0 + (y - 0.25).powi(2) * 3.0)).clamp(0.0, 1.0);
        let a = (edge * 2.0).clamp(0.0, 1.0) * (1.0 - (y - 0.9).max(0.0) * 8.0).clamp(0.0, 1.0) * ((y + 1.0) / 0.45).clamp(0.0, 1.0);
        let heat = (core * 1.2 + edge * 0.3).clamp(0.0, 1.0);
        let col = vec3(1.0, 0.25, 0.05).lerp(vec3(1.0, 0.75, 0.2), heat).lerp(vec3(1.0, 1.0, 0.9), (heat - 0.75).max(0.0) * 4.0);
        Vec4::new(col.x, col.y, col.z, a)
    });

    // plasma orb: electric blue sphere with crackling filaments
    let plasma = render(128, |x, y| {
        let d = (x * x + y * y).sqrt();
        if d > 1.0 {
            return Vec4::ZERO;
        }
        let ang = y.atan2(x);
        let n = fbm(ang.cos() * 2.0 + d * 3.0, ang.sin() * 2.0 + d * 3.0, 17);
        let fil = (1.0 - ((n * 14.0).sin()).abs()).powf(6.0) * (1.0 - d).powf(0.3) * 1.4;
        let core = (1.0 - d / 0.45).clamp(0.0, 1.0).powf(1.5);
        let halo = (1.0 - d).powf(1.6) * 0.85;
        let col = vec3(0.25, 0.55, 1.0).lerp(vec3(0.85, 0.95, 1.0), (core + fil).min(1.0));
        Vec4::new(col.x, col.y, col.z, (halo + fil * 0.9 + core).clamp(0.0, 1.0))
    });

    // laser crystal: faceted ruby hexagon
    let crystal = render(128, |x, y| {
        let hex = (x.abs() * 0.866 + y.abs() * 0.5).max(y.abs());
        if hex > 0.8 {
            return Vec4::ZERO;
        }
        let ang = y.atan2(x);
        let facet = ((ang * 3.0 / std::f32::consts::PI).floor() * 1.7).sin() * 0.5 + 0.5;
        let inner = hex < 0.42;
        let mut col = vec3(0.75, 0.05, 0.15).lerp(vec3(1.0, 0.45, 0.55), if inner { 0.6 } else { facet * 0.7 });
        if (hex - 0.42).abs() < 0.03 || (hex - 0.79).abs() < 0.02 {
            col = vec3(1.0, 0.85, 0.85);
        }
        let shine = (1.0 - ((x + 0.25).powi(2) + (y + 0.3).powi(2)).sqrt() / 0.3).clamp(0.0, 1.0);
        col = col.lerp(Vec3::ONE, shine * 0.8);
        Vec4::new(col.x, col.y, col.z, 1.0)
    });

    // gold medallion: bevelled coin with a dark enamel centre
    let medal = render(128, |x, y| {
        let d = (x * x + y * y).sqrt();
        if d > 1.0 {
            return Vec4::ZERO;
        }
        let lit = 0.5 - 0.35 * (x + y) / d.max(0.01);
        let gold = vec3(0.62, 0.43, 0.16).lerp(vec3(1.0, 0.88, 0.55), lit.clamp(0.0, 1.0));
        let col = if d > 0.72 {
            gold
        } else if d > 0.64 {
            vec3(0.45, 0.3, 0.1)
        } else {
            let e = 0.10 + 0.08 * (1.0 - d);
            vec3(e, e * 1.05, e * 1.6) + Vec3::splat(((1.0 - ((x + 0.25).powi(2) + (y + 0.3).powi(2)).sqrt() / 0.35).clamp(0.0, 1.0)) * 0.25)
        };
        Vec4::new(col.x, col.y, col.z, 1.0)
    });

    // the sky is painted separately (main.rs) and set here once it's ready
    let bg = Texture2D::from_rgba8(1, 1, &[6, 8, 18, 255]);

    let glow = render(96, |x, y| {
        let a = (1.0 - (x * x + y * y).sqrt()).clamp(0.0, 1.0).powf(2.2);
        Vec4::new(1.0, 1.0, 1.0, a)
    });

    load.show(0.35).await;
    let rocks = crate::rocktex::make_rocks();
    load.show(0.5).await;
    let cannon = crate::cannontex::make_cannon();
    let hole = crate::blackhole::make_hole();
    let gate = crate::gate::make_gate();
    let badge = crate::badge::make_badges();
    load.show(0.62).await;
    let pads = crate::padtex::make_pads();
    let boss = crate::bosses::make_boss_textures();
    load.show(0.75).await;
    let font = load.font.clone();
    Tex {
        meteor,
        meteor_mat,
        marble,
        sphere,
        roll_mat,
        glass: std::cell::Cell::new(false),
        shade: tex_from(&shade),
        spec: tex_from(&spec),
        bg,
        bg_prev: None,
        bg_fade: 1.0,
        lens_mat: crate::blackhole::lens_material(),
        glow: tex_from(&glow),
        flame: tex_from(&flame),
        plasma: tex_from(&plasma),
        crystal: tex_from(&crystal),
        medal: tex_from(&medal),
        rocks,
        cannon,
        hole,
        gate,
        badge,
        pads,
        boss,
        font,
    }
}

/// The screen shown while the game builds its pictures and sounds: the name in
/// brushed steel and a thin icy progress line, on the deep navy of space. (On a TV
/// box this takes several seconds; the window would otherwise stay black.)
pub struct Loading {
    pub font: Font,
    shown: f32,
}

impl Loading {
    pub fn new() -> Loading {
        let font = load_ttf_font_from_bytes(include_bytes!("../assets/NotoSans-Bold.ttf")).expect("font");
        Loading { font, shown: 0.0 }
    }

    /// Draw one frame at progress `frac` (0..1).
    pub async fn show(&mut self, frac: f32) {
        self.shown = self.shown.max(frac.clamp(0.0, 1.0));
        self.draw();
        next_frame().await;
    }

    pub fn draw(&self) {
        let (sw, sh) = (screen_width(), screen_height());
        let u = (sw.min(sh) / 720.0).max(0.5);
        clear_background(Color::from_rgba(5, 7, 16, 255));
        // a faint lift towards the centre
        for k in 0..12 {
            let f = k as f32 / 11.0;
            let r = sw.max(sh) * (0.75 - 0.5 * f);
            draw_circle(sw / 2.0, sh * 0.48, r, Color::new(0.05, 0.08, 0.16, 0.06));
        }
        let title = "HORIZON BREAKER 2";
        let fs = (34.0 * u).round() as u16;
        let spacing = 9.0 * u;
        let widths: Vec<f32> = title.chars().map(|c| measure_text(&c.to_string(), Some(&self.font), fq(fs).0, fq(fs).1).width).collect();
        let total = widths.iter().sum::<f32>() + spacing * (widths.len() - 1) as f32;
        let (mut x, y) = (sw / 2.0 - total / 2.0, sh * 0.47);
        for (c, w) in title.chars().zip(&widths) {
            let s = c.to_string();
            draw_text_ex(&s, x, y + 2.0 * u, TextParams { font: Some(&self.font), font_size: fq(fs).0, font_scale: fq(fs).1, color: Color::new(0.0, 0.0, 0.0, 0.6), ..Default::default() });
            draw_text_ex(&s, x, y, TextParams { font: Some(&self.font), font_size: fq(fs).0, font_scale: fq(fs).1, color: Color::new(0.80, 0.85, 0.91, 1.0), ..Default::default() });
            x += w + spacing;
        }
        // the progress line, with a soft glow at its head
        let (bw, bh) = (total.max(260.0 * u), (3.0 * u).max(2.0));
        let (bx, by) = (sw / 2.0 - bw / 2.0, y + 30.0 * u);
        draw_rectangle(bx, by, bw, bh, Color::new(0.55, 0.62, 0.72, 0.18));
        let fw = bw * self.shown;
        draw_rectangle(bx, by, fw, bh, Color::new(0.55, 0.82, 1.0, 0.95));
        for k in 0..10 {
            let r = bh * (1.0 + k as f32 * 0.55);
            draw_circle(bx + fw, by + bh / 2.0, r, Color::new(0.55, 0.85, 1.0, 0.045));
        }
    }
}
