//! The interface's colours and its few soft sprites: steel, deep blue and icy light,
//! with one accent for each of the six regions of space.
use egui::{Color32, ColorImage};

pub type C3 = [f32; 3];
type C4 = [f32; 4];

pub const fn hex(v: u32) -> C3 {
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}
pub fn mix(a: C3, b: C3, t: f32) -> C3 {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
pub fn mul(a: C3, k: f32) -> C3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn col(c: C3) -> Color32 {
    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    Color32::from_rgb(f(c[0]), f(c[1]), f(c[2]))
}
pub fn fade(c: C3, a: f32) -> Color32 {
    let a = a.clamp(0.0, 1.0);
    let f = |v: f32| (v.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
    Color32::from_rgba_premultiplied(f(c[0]), f(c[1]), f(c[2]), (a * 255.0 + 0.5) as u8)
}
/// A colour that adds light instead of covering.
pub fn light(c: C3, a: f32) -> Color32 {
    let f = |v: f32| (v.clamp(0.0, 1.0) * a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    Color32::from_rgba_premultiplied(f(c[0]), f(c[1]), f(c[2]), 0)
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(2).clamp(1, 12)
}

fn rows<T: Send>(data: &mut [T], w: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let h = data.len() / w;
    let chunk = h.div_ceil(threads());
    std::thread::scope(|s| {
        for (i, part) in data.chunks_mut(chunk * w).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (j, row) in part.chunks_mut(w).enumerate() {
                    f(i * chunk + j, row);
                }
            });
        }
    });
}

/// Render a picture; `f` gets coordinates from -1 to 1 and returns a premultiplied colour.
fn paint(w: usize, h: usize, f: impl Fn(f32, f32) -> C4 + Sync) -> ColorImage {
    let mut px = vec![Color32::TRANSPARENT; w * h];
    rows(&mut px, w, |y, row| {
        for (x, out) in row.iter_mut().enumerate() {
            let c = f((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, (y as f32 + 0.5) / h as f32 * 2.0 - 1.0);
            let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            *out = Color32::from_rgba_premultiplied(q(c[0]), q(c[1]), q(c[2]), q(c[3]));
        }
    });
    ColorImage::new([w, h], px)
}

// ----- noise -----

fn hash(x: i32, y: i32, s: i32) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ s.wrapping_mul(1_274_126_177)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFF_FFFF) as f32 / 16_777_216.0
}
fn noise(x: f32, y: f32, s: i32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (ix as i32, iy as i32);
    let a = hash(i, j, s) + (hash(i + 1, j, s) - hash(i, j, s)) * ux;
    let b = hash(i, j + 1, s) + (hash(i + 1, j + 1, s) - hash(i, j + 1, s)) * ux;
    a + (b - a) * uy
}
fn fbm(mut x: f32, mut y: f32, s: i32, oct: i32) -> f32 {
    let (mut v, mut a, mut sum) = (0.0, 0.5, 0.0);
    for i in 0..oct {
        v += a * noise(x, y, s + i * 31);
        sum += a;
        a *= 0.5;
        (x, y) = (x * 1.6 - y * 1.2 + 5.3, x * 1.2 + y * 1.6 + 1.7);
    }
    v / sum
}

// ----- themes -----

pub struct Theme {
    pub lo: C3,
    pub metal: C3,
    /// Accent used for glows and the interface.
    pub glow: C3,
    pub deep: C3,
}

pub const THEME: [Theme; 6] = [
    Theme { lo: hex(0x2C4A6E), metal: hex(0xBDD1EB), glow: hex(0x8FD8FF), deep: hex(0x060B16) },
    Theme { lo: hex(0x2A5A66), metal: hex(0xB9D6DE), glow: hex(0x74F0E0), deep: hex(0x05100F) },
    Theme { lo: hex(0x4A3A78), metal: hex(0xC9C6E8), glow: hex(0xB9A2FF), deep: hex(0x0B0818) },
    Theme { lo: hex(0x6A3350), metal: hex(0xDCC6D4), glow: hex(0xFF9CCB), deep: hex(0x13070F) },
    Theme { lo: hex(0x35568C), metal: hex(0xCBDCF2), glow: hex(0xA6CBFF), deep: hex(0x060D1C) },
    Theme { lo: hex(0x6A3A2C), metal: hex(0xD6CBC8), glow: hex(0xFF9468), deep: hex(0x120706) },
];

/// Meteor colours: main, dark, light.
pub const MARBLE: [[C3; 3]; 6] = [
    [hex(0xFF2626), hex(0x7C0C12), hex(0xFF9A8E)],
    [hex(0x1E78FF), hex(0x0B2F8C), hex(0x8AC8FF)],
    [hex(0x28EB46), hex(0x075228), hex(0xA4FFB0)],
    [hex(0xFFC800), hex(0x8A5A04), hex(0xFFEC96)],
    [hex(0xEB32E1), hex(0x68107A), hex(0xFFAEF8)],
    [hex(0xEBF0FF), hex(0x8A94B0), hex(0xFFFFFF)],
];

// ----- sprites -----

pub fn glow_sprite() -> ColorImage {
    paint(128, 128, |x, y| {
        let d = (x * x + y * y).sqrt();
        let a = (1.0 - d).max(0.0).powf(2.2);
        [a, a, a, a]
    })
}

pub fn star_sprite() -> ColorImage {
    paint(128, 128, |x, y| {
        let d = (x * x + y * y).sqrt();
        let arm = |u: f32, v: f32| (-(v / 0.035).powi(2)).exp() * (1.0 - u.abs()).max(0.0).powi(2);
        let a = (arm(x, y) + arm(y, x) + (1.0 - d * 2.6).max(0.0).powi(2)).min(1.0);
        [a, a, a, a]
    })
}

