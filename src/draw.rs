//! Drawing shared by the board and the artwork: glows, and the monorail the marbles
//! ride on. The rail is built once per level as a mesh and drawn with one transform,
//! which is a large part of what keeps a TV box at 60 frames a second.
use crate::level::*;
use crate::tex::*;
use macroquad::prelude::*;

pub const STEP: f32 = 2.0;
pub const RAIL_FADE_OUT: f32 = 128.0;
pub const RAIL_FADE_IN: f32 = 20.0;

/// A track in the artwork's units.
pub struct Lane {
    pub pts: Vec<Vec2>,
    pub len: f32,
    pub buried: Vec<(f32, f32)>,
}

impl Lane {
    pub fn at(&self, s: f32) -> Vec2 {
        let f = (s / STEP).clamp(0.0, (self.pts.len() - 1) as f32);
        let i = (f as usize).min(self.pts.len() - 2);
        self.pts[i].lerp(self.pts[i + 1], f - i as f32)
    }
    pub fn tangent(&self, s: f32) -> Vec2 {
        (self.at((s + STEP).min(self.len)) - self.at((s - STEP).max(0.0))).normalize_or_zero()
    }
    pub fn buried(&self, s: f32) -> bool {
        self.buried.iter().any(|b| s > b.0 && s < b.1)
    }
    /// Where the final run into the black hole begins.
    pub fn tail(&self) -> f32 {
        let end = self.at(self.len);
        let mut i = self.pts.len();
        while i > 0 && self.pts[i - 1].distance(end) < RAIL_FADE_OUT {
            i -= 1;
        }
        i as f32 * STEP
    }
}

pub fn glow(tex: &Tex, p: Vec2, size: f32, c: Color) {
    draw_texture_ex(&tex.glow, p.x - size / 2.0, p.y - size / 2.0, c, DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
}

/// (performance experiments) HB_SKIP=lens,balls,...: leave those parts of the frame out
pub(crate) fn skip(name: &str) -> bool {
    static SKIP: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    SKIP.get_or_init(|| crate::diag::setting("skip").map(|v| v.split(',').map(String::from).collect()).unwrap_or_default()).iter().any(|s| s == name)
}

/// Triangles in board space, split into pieces that each fit one draw call.
struct MeshParts {
    done: Vec<Mesh>,
    v: Vec<Vertex>,
    i: Vec<u16>,
}

impl MeshParts {
    fn new() -> Self {
        MeshParts { done: vec![], v: vec![], i: vec![] }
    }

    /// Make room for `nv` more vertices in the current piece.
    fn room(&mut self, nv: usize, ni: usize) {
        if self.v.len() + nv > 9000 || self.i.len() + ni > 14000 {
            self.flush();
        }
    }

    fn flush(&mut self) {
        if !self.v.is_empty() {
            self.done.push(Mesh { vertices: std::mem::take(&mut self.v), indices: std::mem::take(&mut self.i), texture: None });
        }
    }

    fn vert(&mut self, p: Vec2, c: Color) -> u16 {
        self.v.push(Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, c));
        (self.v.len() - 1) as u16
    }

    /// A band along `side` pairs (left, right), as one strip.
    fn strip(&mut self, side: &[(Vec2, Vec2)], c: Color) {
        let mut k = 0;
        while k + 1 < side.len() {
            // as many quads as fit, sharing the pair where a piece ends
            let n = (side.len() - k).min(2000);
            self.room(n * 2, (n - 1) * 6);
            let base = self.v.len() as u16;
            for &(l, r) in &side[k..k + n] {
                self.vert(l, c);
                self.vert(r, c);
            }
            for q in 0..(n - 1) as u16 {
                let a = base + q * 2;
                self.i.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
            }
            k += n - 1;
        }
    }

    /// A filled half disc at `p`, facing `dir`, to round off a band's end.
    fn cap(&mut self, p: Vec2, dir: Vec2, r: f32, c: Color) {
        const N: usize = 10;
        self.room(N + 2, N * 3);
        let centre = self.vert(p, c);
        let a0 = dir.y.atan2(dir.x) - std::f32::consts::FRAC_PI_2;
        for k in 0..=N {
            let a = a0 + k as f32 / N as f32 * std::f32::consts::PI;
            self.vert(p + vec2(a.cos(), a.sin()) * r, c);
        }
        for k in 0..N as u16 {
            self.i.extend_from_slice(&[centre, centre + 1 + k, centre + 2 + k]);
        }
    }

    fn quad(&mut self, a: Vec2, b: Vec2, half: f32, c: Color) {
        let n = (b - a).perp().normalize_or_zero() * half;
        self.strip(&[(a + n, a - n), (b + n, b - n)], c);
    }
}

/// The monorail the marbles ride on: one raised beam under the chain (narrower than
/// the marbles, so it shows between neighbours), drawn over the black hole's disk and
/// under the marbles, pinching in at the very end. Built in board space.
pub fn rail_mesh(path: &Lane, tail_s: f32) -> Vec<Mesh> {
    let end = path.at(path.len);
    // (centre, unit normal, pinched normal, width) at every sample; None over a tunnel's buried stretch
    let mut pts: Vec<Option<(Vec2, Vec2, Vec2, f32)>> = Vec::with_capacity((path.len / (STEP * 2.0)) as usize + 2);
    let mut s = 0.0;
    while s <= path.len {
        let p = path.at(s);
        if path.buried(s) {
            pts.push(None);
            s += STEP * 2.0;
            continue;
        }
        // distance to the hole only matters on the final run
        let d = if s < tail_s { f32::MAX } else { p.distance(end) };
        if d < 8.0 {
            break; // the rest is inside the event horizon, which is drawn over it
        }
        let w = 0.7 + 0.3 * ((d - RAIL_FADE_IN) / 50.0).clamp(0.0, 1.0);
        let pinch = 0.78 + 0.22 * ((d - 8.0) / 34.0).clamp(0.0, 1.0);
        let t = path.tangent(s);
        let n = vec2(-t.y, t.x);
        pts.push(Some((p, n, n * pinch, w)));
        s += STEP * 2.0;
    }
    let runs: Vec<Vec<(Vec2, Vec2, Vec2, f32)>> = pts.split(|q| q.is_none()).map(|r| r.iter().flatten().copied().collect::<Vec<_>>()).filter(|r| r.len() >= 2).collect();
    let mut m = MeshParts::new();
    // a single raised monorail beam: steel side walls, a titanium deck, an icy energy
    // strip down the middle, and segment joints with a light node every few metres
    let hw = R * 0.62; // the beam's half width
    let band = |m: &mut MeshParts, off: Vec2, half: f32, col: Color| {
        for run in &runs {
            let side: Vec<(Vec2, Vec2)> = run.iter().map(|&(p, n, _, w)| (p + off + n * half * w, p + off - n * half * w)).collect();
            m.strip(&side, col);
            // round ends, as the beam had before
            let (a, b) = (run[0], run[run.len() - 1]);
            m.cap(a.0 + off, -vec2(a.1.y, -a.1.x), half * a.3, col);
            m.cap(b.0 + off, vec2(b.1.y, -b.1.x), half * b.3, col);
        }
    };
    // the underside, seen past the beam's lower edge, then the side walls
    band(&mut m, vec2(1.5, 2.6), hw + 1.6, Color::new(0.01, 0.015, 0.03, 1.0));
    band(&mut m, vec2(0.0, 0.0), hw, Color::new(0.30, 0.36, 0.46, 1.0));
    band(&mut m, vec2(-0.4, -0.6), hw - 1.2, Color::new(0.62, 0.70, 0.80, 1.0));
    // the deck
    band(&mut m, vec2(0.0, 0.0), hw - 2.4, Color::new(0.11, 0.13, 0.18, 1.0));
    band(&mut m, vec2(-0.3, -0.4), hw - 4.2, Color::new(0.15, 0.18, 0.24, 1.0));
    // the energy strip: a soft glow, the strip, a white-hot core
    band(&mut m, vec2(0.0, 0.0), 2.6, Color::new(0.35, 0.75, 1.0, 0.16));
    band(&mut m, vec2(0.0, 0.0), 1.1, Color::new(0.45, 0.82, 1.0, 0.85));
    band(&mut m, vec2(0.0, 0.0), 0.45, Color::new(0.88, 0.97, 1.0, 1.0));
    // segment joints across the deck
    for (k, q) in pts.iter().enumerate() {
        let Some((p, _, n, w)) = *q else { continue };
        if k % 16 != 8 {
            continue;
        }
        let r = hw - 1.4;
        m.quad(p + n * r, p - n * r, 0.8 * w, Color::new(0.03, 0.04, 0.07, 1.0));
    }
    m.flush();
    m.done
}

/// The soft shadow a raised lane drops on the sky, up to where the black hole begins.
pub fn shadow_mesh(path: &Lane, tail_s: f32) -> Vec<Mesh> {
    let end = path.at(path.len);
    let mut m = MeshParts::new();
    let mut run: Vec<(Vec2, Vec2)> = vec![];
    let mut runs = vec![];
    let mut s = 0.0;
    while s <= path.len {
        let p = path.at(s);
        if path.buried(s) || (s >= tail_s && p.distance(end) < 60.0) {
            runs.push(std::mem::take(&mut run));
        } else {
            let t = path.tangent(s);
            run.push((p + vec2(7.0, 12.0), vec2(-t.y, t.x)));
        }
        s += STEP * 2.0;
    }
    runs.push(run);
    for (half, a) in [(R + 7.0, 0.13), (R + 3.0, 0.16), (R - 2.0, 0.20), (R - 8.0, 0.20)] {
        for r in runs.iter().filter(|r| r.len() > 1) {
            let side: Vec<(Vec2, Vec2)> = r.iter().map(|(p, n)| (*p + *n * half, *p - *n * half)).collect();
            m.strip(&side, Color::new(0.0, 0.0, 0.0, a));
        }
    }
    m.flush();
    m.done
}
