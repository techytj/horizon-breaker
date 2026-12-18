// Procedural deep-space backdrop, generated fresh for each level: a faint
// galactic band with dust lanes, a coloured nebula, thousands of stars of real
// colour temperatures, distant galaxies, and one to three lit planets (gas
// giants with rings, earth-like worlds, ice, lava, desert and cratered rock).
// Uses its own RNG so it never disturbs the game's random sequence.
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

// ---------------------------------------------------------------- rng + noise
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn unit(&mut self) -> Vec3 {
        let z = self.r(-1.0, 1.0);
        let a = self.r(0.0, TAU);
        let s = (1.0 - z * z).sqrt();
        vec3(s * a.cos(), s * a.sin(), z)
    }
}

fn h3(x: i32, y: i32, z: i32, s: i32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ z.wrapping_mul(1_274_126_177) ^ s.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_103_515_245);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// 3D gradient (Perlin-style) noise mapped to roughly 0..1: smooth, no grid look.
fn vn3(p: Vec3, s: i32) -> f32 {
    let f = p.floor();
    let (x, y, z) = (f.x as i32, f.y as i32, f.z as i32);
    let t = p - f;
    let u = t * t * t * (t * (t * 6.0 - Vec3::splat(15.0)) + Vec3::splat(10.0));
    let g = |dx: i32, dy: i32, dz: i32| {
        // one of 12 edge directions of a cube, picked by hash
        let k = (h3(x + dx, y + dy, z + dz, s) * 12.0) as i32 % 12;
        let d = t - vec3(dx as f32, dy as f32, dz as f32);
        match k {
            0 => d.x + d.y,
            1 => -d.x + d.y,
            2 => d.x - d.y,
            3 => -d.x - d.y,
            4 => d.x + d.z,
            5 => -d.x + d.z,
            6 => d.x - d.z,
            7 => -d.x - d.z,
            8 => d.y + d.z,
            9 => -d.y + d.z,
            10 => d.y - d.z,
            _ => -d.y - d.z,
        }
    };
    let l = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let n = l(
        l(l(g(0, 0, 0), g(1, 0, 0), u.x), l(g(0, 1, 0), g(1, 1, 0), u.x), u.y),
        l(l(g(0, 0, 1), g(1, 0, 1), u.x), l(g(0, 1, 1), g(1, 1, 1), u.x), u.y),
        u.z,
    );
    (0.5 + 0.55 * n).clamp(0.0, 1.0)
}

pub(crate) fn fbm3(p: Vec3, oct: u32, s: i32) -> f32 {
    let (mut sum, mut amp, mut q, mut norm) = (0.0, 0.5, p, 0.0);
    for o in 0..oct {
        sum += amp * vn3(q, s + o as i32 * 17);
        norm += amp;
        amp *= 0.5;
        // rotate between octaves so the lattice never lines up
        q = vec3(q.x * 1.6 + q.z * 1.2, q.y * 2.0, q.z * 1.6 - q.x * 1.2) + Vec3::splat(19.1);
    }
    sum / norm
}

fn fbm2(x: f32, y: f32, oct: u32, s: i32) -> f32 {
    fbm3(vec3(x, y, 0.37 * s as f32), oct, s)
}

/// Sharp ridges (1 at the crest), for dust lanes, cracks and filaments.
fn ridged3(p: Vec3, oct: u32, s: i32) -> f32 {
    1.0 - (fbm3(p, oct, s) * 2.0 - 1.0).abs()
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn ramp(stops: &[(f32, Vec3)], t: f32) -> Vec3 {
    let t = t.clamp(stops[0].0, stops[stops.len() - 1].0);
    for w in stops.windows(2) {
        if t <= w[1].0 {
            return w[0].1.lerp(w[1].1, (t - w[0].0) / (w[1].0 - w[0].0).max(1e-6));
        }
    }
    stops[stops.len() - 1].1
}

thread_local!(static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// Paint a sky while a game is being played: on fewer cores, and only with time the
/// game doesn't need (with every core busy, a TV box dropped frames).
pub fn space_image_quietly(seed: u64, w: usize, h: usize) -> Image {
    QUIET.with(|q| q.set(true));
    step_back();
    space_image(seed, w, h)
}

/// Give this thread the lowest priority.
fn step_back() {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        extern "C" {
            fn setpriority(which: i32, who: u32, prio: i32) -> i32;
        }
        // (on Linux, process 0 means just the calling thread)
        unsafe {
            setpriority(0, 0, 19);
        }
    }
}

/// Fill a w-wide image row by row on every core: `f(x, y, pixel)`.
pub(crate) fn par_rows<T: Send>(buf: &mut [T], w: usize, f: impl Fn(usize, usize, &mut T) + Sync) {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(32);
    let quiet = QUIET.with(|q| q.get());
    let threads = if quiet { cores.saturating_sub(2).clamp(1, 8) } else { cores };
    let h = buf.len() / w;
    let rows = h.div_ceil(threads).max(1);
    std::thread::scope(|sc| {
        for (ci, chunk) in buf.chunks_mut(rows * w).enumerate() {
            let f = &f;
            sc.spawn(move || {
                if quiet {
                    step_back();
                }
                for (i, px) in chunk.iter_mut().enumerate() {
                    f(i % w, ci * rows + i / w, px);
                }
            });
        }
    });
}

// ---------------------------------------------------------------- scene
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Gas,
    Terran,
    Ice,
    Lava,
    Desert,
    Rock,
}

struct Planet {
    c: Vec2, // centre, px
    r: f32,  // radius, px
    kind: Kind,
    seed: i32,
    /// object-space rotation (columns), so features sit at a random tilt
    rot: Mat3,
    pal: [Vec3; 5],
    atmo: Vec3,
    atmo_h: f32,
    ring: Option<(f32, f32, f32, f32)>, // inner, outer (× r), tilt (minor/major), angle
    craters: Vec<(Vec3, f32)>,
    storm: Option<(Vec3, f32)>,
}

const GAS_PALS: [[Vec3; 5]; 4] = [
    // banded amber giant
    [vec3(0.93, 0.86, 0.72), vec3(0.80, 0.60, 0.42), vec3(0.62, 0.38, 0.24), vec3(0.90, 0.78, 0.60), vec3(0.50, 0.30, 0.22)],
    // pale gold ringed giant
    [vec3(0.92, 0.85, 0.66), vec3(0.85, 0.74, 0.52), vec3(0.76, 0.64, 0.44), vec3(0.95, 0.90, 0.75), vec3(0.70, 0.58, 0.40)],
    // deep-blue ice giant
    [vec3(0.30, 0.48, 0.85), vec3(0.22, 0.36, 0.75), vec3(0.45, 0.62, 0.92), vec3(0.18, 0.28, 0.62), vec3(0.60, 0.75, 0.95)],
    // teal ice giant
    [vec3(0.55, 0.82, 0.85), vec3(0.45, 0.74, 0.80), vec3(0.62, 0.88, 0.88), vec3(0.40, 0.66, 0.74), vec3(0.70, 0.90, 0.90)],
];

fn make_planet(rng: &mut Rng, c: Vec2, r: f32, kind: Kind) -> Planet {
    let seed = rng.pick(100_000) as i32;
    // random orientation: axis tilt plus spin
    let tilt = rng.r(-0.5, 0.5);
    let spin = rng.r(0.0, TAU);
    let rot = Mat3::from_rotation_z(tilt) * Mat3::from_rotation_y(spin);
    let pal = match kind {
        Kind::Gas => GAS_PALS[rng.pick(GAS_PALS.len())],
        _ => [Vec3::ZERO; 5],
    };
    let (atmo, atmo_h) = match kind {
        Kind::Gas => (pal[2].lerp(vec3(0.7, 0.8, 1.0), 0.5), 0.05),
        Kind::Terran => (vec3(0.35, 0.6, 1.0), 0.07),
        Kind::Ice => (vec3(0.6, 0.8, 1.0), 0.03),
        Kind::Lava => (vec3(1.0, 0.35, 0.1), 0.04),
        Kind::Desert => (vec3(0.95, 0.6, 0.4), 0.035),
        Kind::Rock => (Vec3::ZERO, 0.0),
    };
    let ring = if kind == Kind::Gas && rng.f() < 0.6 { Some((rng.r(1.25, 1.4), rng.r(1.9, 2.4), rng.r(0.16, 0.34), rng.r(-0.6, 0.6))) } else { None };
    let craters = if matches!(kind, Kind::Rock | Kind::Desert | Kind::Ice) {
        (0..rng.r(40.0, 80.0) as usize).map(|_| (rng.unit(), rng.r(0.02, 0.09).powf(1.0) * if rng.f() < 0.12 { 3.0 } else { 1.0 })).collect()
    } else {
        vec![]
    };
    let storm = if kind == Kind::Gas && rng.f() < 0.7 { Some((vec3(rng.r(-1.0, 1.0), rng.r(-0.45, 0.45), 1.0).normalize(), rng.r(0.12, 0.22))) } else { None };
    Planet { c, r, kind, seed, rot, pal, atmo, atmo_h, ring, craters, storm }
}

/// Surface of planet `p` at object-space point `q` (unit sphere):
/// albedo, emitted light (glows on the night side), specular strength, night lights.
fn surface(p: &Planet, q: Vec3, detail: u32) -> (Vec3, Vec3, f32, f32) {
    let s = p.seed;
    let crater = |h: &mut f32| {
        for (c, cr) in &p.craters {
            let d = q.dot(*c).clamp(-1.0, 1.0).acos() / cr;
            if d < 1.4 {
                *h -= 0.32 * (1.0 - d * d).max(0.0);
                *h += 0.26 * (-((d - 1.0) / 0.12).powi(2)).exp();
            }
        }
    };
    match p.kind {
        Kind::Gas => {
            let warp = fbm3(q * vec3(2.0, 7.0, 2.0), detail, s) - 0.5;
            let fine = fbm3(q * vec3(6.0, 22.0, 6.0), detail, s + 3) - 0.5;
            let t = q.y * 5.5 + warp * 1.1 + fine * 0.35;
            let band = (t * 0.5).rem_euclid(1.0) * 5.0;
            let i = band as usize % 5;
            let mut col = p.pal[i].lerp(p.pal[(i + 1) % 5], smooth(0.55, 1.0, band.fract()));
            col *= 0.9 + 0.2 * fbm3(q * 14.0, detail, s + 7);
            if let Some((sc, sr)) = p.storm {
                let d = q.dot(sc).clamp(-1.0, 1.0).acos() / sr;
                let oval = (1.0 - d * d * 1.0).max(0.0);
                let swirl = 0.5 + 0.5 * (d * 14.0 + fine * 6.0).sin();
                col = col.lerp(vec3(0.78, 0.42, 0.30).lerp(vec3(0.95, 0.85, 0.75), swirl * 0.4), smooth(0.0, 0.5, oval));
            }
            (col, Vec3::ZERO, 0.0, 0.0)
        }
        Kind::Terran => {
            let w = vec3(fbm3(q * 1.5, 4, s + 11), fbm3(q * 1.5, 4, s + 12), fbm3(q * 1.5, 4, s + 13)) - 0.5;
            let h = fbm3(q * 2.2 + w * 1.4, detail + 1, s);
            let sea = 0.52;
            let lat = q.y.abs();
            let mut col;
            let mut spec = 0.0;
            let mut lights = 0.0;
            if h < sea {
                let depth = smooth(sea - 0.18, sea, h);
                col = vec3(0.01, 0.04, 0.14).lerp(vec3(0.05, 0.22, 0.38), depth);
                spec = 0.6;
            } else {
                let e = smooth(sea, 0.8, h);
                let dry = smooth(0.15, 0.45, fbm3(q * 4.0, 4, s + 5)) * (1.0 - smooth(0.4, 0.7, lat));
                col = vec3(0.10, 0.22, 0.07).lerp(vec3(0.55, 0.45, 0.28), dry).lerp(vec3(0.42, 0.38, 0.34), smooth(0.3, 0.8, e));
                col *= 0.85 + 0.3 * fbm3(q * 18.0, detail, s + 9);
                lights = smooth(0.62, 0.8, fbm3(q * 30.0, 4, s + 21)) * (1.0 - smooth(0.5, 0.8, lat)) * smooth(sea + 0.01, sea + 0.06, h);
            }
            // polar caps
            let ice = smooth(0.78, 0.86, lat + 0.08 * (fbm3(q * 6.0, 4, s + 4) - 0.5));
            col = col.lerp(vec3(0.92, 0.95, 1.0), ice);
            // clouds swirl over everything
            let cw = vec3(fbm3(q * 3.0, 4, s + 31), fbm3(q * 3.0, 4, s + 32), 0.0) - 0.5;
            let cl = smooth(0.5, 0.75, fbm3(q * vec3(3.0, 5.0, 3.0) + cw * 2.0, detail + 1, s + 33));
            col = col.lerp(vec3(0.97, 0.97, 1.0), cl * 0.9);
            (col, Vec3::ZERO, spec * (1.0 - cl), lights * (1.0 - cl))
        }
        Kind::Ice => {
            let mut h = fbm3(q * 3.0, detail, s);
            crater(&mut h);
            let cracks = smooth(0.93, 0.99, ridged3(q * 4.0, 5, s + 2));
            let col = vec3(0.70, 0.80, 0.88).lerp(vec3(0.92, 0.95, 0.98), h) * (1.0 - 0.45 * cracks) + vec3(-0.15, -0.05, 0.05) * cracks;
            (col.max(Vec3::ZERO), Vec3::ZERO, 0.15, 0.0)
        }
        Kind::Lava => {
            let mut h = fbm3(q * 3.0, detail, s);
            crater(&mut h);
            let r = ridged3(q * 3.5 + Vec3::splat(fbm3(q * 2.0, 3, s + 1)), 5, s + 2);
            let crack = smooth(0.94, 0.995, r);
            let col = vec3(0.07, 0.06, 0.06).lerp(vec3(0.20, 0.17, 0.15), h);
            let glow = vec3(1.0, 0.35, 0.05).lerp(vec3(1.0, 0.85, 0.4), smooth(0.97, 1.0, r)) * crack * 1.3;
            (col, glow, 0.0, 0.0)
        }
        Kind::Desert => {
            let mut h = fbm3(q * 2.5, detail, s);
            crater(&mut h);
            let col = ramp(&[(0.0, vec3(0.35, 0.14, 0.07)), (0.45, vec3(0.62, 0.30, 0.14)), (0.65, vec3(0.78, 0.50, 0.30)), (1.0, vec3(0.88, 0.68, 0.48))], h);
            let cap = smooth(0.86, 0.92, q.y.abs() + 0.05 * (fbm3(q * 8.0, 3, s + 6) - 0.5));
            (col.lerp(vec3(0.95, 0.93, 0.92), cap), Vec3::ZERO, 0.0, 0.0)
        }
        Kind::Rock => {
            let mut h = fbm3(q * 3.0, detail, s);
            crater(&mut h);
            // dark lava plains ('seas') and bright highlands
            let maria = smooth(0.52, 0.64, fbm3(q * 1.4, 4, s + 8));
            let col = vec3(0.20, 0.19, 0.19).lerp(vec3(0.70, 0.68, 0.64), h.clamp(0.0, 1.0)) * (1.0 - 0.45 * maria);
            (col, Vec3::ZERO, 0.0, 0.0)
        }
    }
}

/// Composite planet `p` over `bg` at pixel (x, y), lit from `sun`.
fn shade_planet(p: &Planet, x: f32, y: f32, sun: Vec3, bg: Vec3) -> Vec3 {
    let d = (vec2(x, y) - p.c) / p.r;
    let r = d.length();
    let mut out = bg;
    let detail = if p.r > 150.0 { 7 } else if p.r > 50.0 { 6 } else { 5 };

    // ring sample (in the ring plane: undo its angle and tilt)
    let ring = p.ring.and_then(|(ri, ro, tilt, ang)| {
        let (s, c) = ang.sin_cos();
        let rx = d.x * c + d.y * s;
        let ry = -d.x * s + d.y * c;
        let rho = (rx * rx + (ry / tilt).powi(2)).sqrt();
        if rho < ri || rho > ro {
            return None;
        }
        let t = (rho - ri) / (ro - ri);
        let bands = fbm2(rho * 26.0, 0.5, 4, p.seed + 40);
        let gap = 1.0 - 0.9 * (-((t - 0.62) / 0.025).powi(2)).exp();
        let a = (0.25 + 0.75 * bands) * smooth(0.0, 0.06, t) * smooth(1.0, 0.85, t) * gap * 0.85;
        let col = vec3(0.86, 0.80, 0.68).lerp(vec3(0.60, 0.52, 0.42), bands) * (0.35 + 0.65 * sun.z.abs().max(0.3));
        Some((col, a, ry > 0.0))
    });
    if let Some((rc, a, false)) = ring {
        out = out.lerp(rc, a);
    }

    // atmosphere halo just outside the limb, brightest toward the sun
    if p.atmo_h > 0.0 && r > 1.0 && r < 1.0 + p.atmo_h * 3.0 {
        let t = (r - 1.0) / (p.atmo_h * 3.0);
        let lit = smooth(-0.4, 0.6, (d / r).dot(sun.truncate()));
        out += p.atmo * (1.0 - t).powi(3) * 0.8 * lit;
    }

    if r < 1.0 + 1.5 / p.r {
        let rr = r.min(1.0);
        let n = vec3(d.x, d.y, (1.0 - rr * rr).max(0.0).sqrt()).normalize();
        let q = p.rot * n;
        let (alb, emit, spec, lights) = surface(p, q, detail);
        let dl = n.dot(sun);
        let lit = smooth(-0.06, 0.45, dl) * (0.25 + 0.75 * dl.max(0.0));
        let mut col = alb * (lit + 0.012);
        if p.kind == Kind::Gas {
            col *= 0.45 + 0.55 * n.z.powf(0.4); // limb darkening
        }
        if spec > 0.0 {
            let hv = (sun + Vec3::Z).normalize();
            col += Vec3::splat(spec * n.dot(hv).max(0.0).powf(70.0) * 0.8 * smooth(0.0, 0.2, dl));
        }
        let night = 1.0 - smooth(-0.15, 0.1, dl);
        col += emit * (0.35 + 0.65 * night);
        col += vec3(1.0, 0.75, 0.4) * lights * night * 0.6;
        // atmosphere scattering at the limb
        if p.atmo_h > 0.0 {
            col += p.atmo * (1.0 - n.z).powf(2.5) * smooth(-0.25, 0.4, dl) * 0.7;
        }
        let cov = ((1.0 - r) * p.r + 0.5).clamp(0.0, 1.0);
        out = out.lerp(col, cov);
    }

    if let Some((rc, a, true)) = ring {
        out = out.lerp(rc, a);
    }
    out
}

/// Star colour by temperature, 0 = hot blue-white … 1 = cool red.
fn star_col(t: f32) -> Vec3 {
    ramp(&[(0.0, vec3(0.65, 0.75, 1.0)), (0.3, vec3(0.92, 0.95, 1.0)), (0.55, vec3(1.0, 0.95, 0.82)), (0.8, vec3(1.0, 0.80, 0.55)), (1.0, vec3(1.0, 0.60, 0.42))], t)
}

/// The backdrop as a picture to upload with `upload_space`. Pure computation (no
/// graphics calls), so it can be painted on a worker thread while the game runs.
pub fn space_image(seed: u64, w: usize, h: usize) -> Image {
    let mut rng = Rng::new(seed);
    let l = w.max(h) as f32; // the long side: every size below scales with it
    let mut buf = vec![Vec3::ZERO; w * h];

    // galactic band: a line across the frame with dust lanes along it
    let band_a = rng.r(0.0, PI);
    let band_n = vec2(-band_a.sin(), band_a.cos());
    let band_c = vec2(w as f32, h as f32) * 0.5 + band_n * rng.r(-0.25, 0.25) * l;
    let band_w = rng.r(0.10, 0.18) * l;
    // nebula: two tones, a soft blob somewhere off centre
    const NEB: [(Vec3, Vec3); 5] = [
        (vec3(0.10, 0.55, 0.60), vec3(0.65, 0.15, 0.55)),
        (vec3(0.75, 0.18, 0.12), vec3(0.95, 0.55, 0.20)),
        (vec3(0.20, 0.30, 0.85), vec3(0.55, 0.20, 0.80)),
        (vec3(0.15, 0.55, 0.35), vec3(0.80, 0.65, 0.25)),
        (vec3(0.70, 0.20, 0.45), vec3(0.25, 0.35, 0.80)),
    ];
    let (nc1, nc2) = NEB[rng.pick(NEB.len())];
    let neb_c = vec2(rng.r(0.15, 0.85) * w as f32, rng.r(0.15, 0.85) * h as f32);
    let neb_r = rng.r(0.35, 0.55) * l;
    let neb_i = rng.r(0.30, 0.45);
    let ns = rng.pick(10_000) as i32;

    par_rows(&mut buf, w, |x, y, px| {
        let p = vec2(x as f32, y as f32);
        let u = p / l;
        // faint large-scale colour variation of empty space
        let base = vec3(0.004, 0.006, 0.016) + vec3(0.006, 0.006, 0.014) * fbm2(u.x * 2.0, u.y * 2.0, 4, ns);
        // galactic band
        let bd = (p - band_c).dot(band_n) / band_w;
        let bw = (-bd * bd).exp();
        let mut col = base;
        if bw > 0.01 {
            let glow = fbm2(u.x * 5.0, u.y * 5.0, 6, ns + 1);
            let dust = smooth(0.55, 0.9, ridged3(vec3(u.x * 7.0, u.y * 7.0, 1.0), 6, ns + 2));
            col += vec3(0.13, 0.115, 0.105) * bw * (0.3 + glow) * (1.0 - 0.8 * dust);
        }
        // nebula: domain-warped clouds with bright filaments
        let nd = (p - neb_c).length() / neb_r;
        if nd < 1.6 {
            let q = vec2(fbm2(u.x * 3.0, u.y * 3.0, 5, ns + 3), fbm2(u.x * 3.0 + 5.2, u.y * 3.0 + 1.3, 5, ns + 4));
            let n = fbm2(u.x * 3.0 + 4.0 * q.x, u.y * 3.0 + 4.0 * q.y, 7, ns + 5);
            let mask = (1.0 - nd / 1.6).max(0.0).powf(1.5);
            let dens = smooth(0.35, 0.85, n) * mask;
            let fil = smooth(0.9, 0.99, ridged3(vec3(u.x * 6.0 + q.x * 2.0, u.y * 6.0 + q.y * 2.0, 2.0), 6, ns + 6)) * mask;
            let tone = nc1.lerp(nc2, smooth(0.3, 0.7, q.x));
            let dust = smooth(0.6, 0.95, ridged3(vec3(u.x * 9.0, u.y * 9.0, 3.0), 5, ns + 7)) * mask;
            col += tone * (dens * neb_i + fil * neb_i * 0.8);
            col *= 1.0 - 0.6 * dust;
        }
        *px = col;
    });

    // stars: power-law brightness, denser along the galactic band
    let px_scale = l / 1600.0;
    let n_stars = (w * h) as f32 / 150.0;
    let add = |buf: &mut Vec<Vec3>, cx: f32, cy: f32, sig: f32, c: Vec3| {
        let rad = (sig * 3.0).ceil() as i32;
        let (ix, iy) = (cx as i32, cy as i32);
        for yy in (iy - rad).max(0)..=(iy + rad).min(h as i32 - 1) {
            for xx in (ix - rad).max(0)..=(ix + rad).min(w as i32 - 1) {
                let dx = xx as f32 + 0.5 - cx;
                let dy = yy as f32 + 0.5 - cy;
                let g = (-(dx * dx + dy * dy) / (2.0 * sig * sig)).exp();
                buf[yy as usize * w + xx as usize] += c * g;
            }
        }
    };
    // (how many stars there are depends on the screen size, so they have their own
    // dice: the planets land in the same places on every screen)
    let mut star_rng = Rng::new(seed ^ 0x57A2);
    let mut placed = 0;
    let mut tries = 0;
    while placed < n_stars as usize && tries < n_stars as usize * 6 {
        tries += 1;
        let (x, y) = (star_rng.r(0.0, w as f32), star_rng.r(0.0, h as f32));
        let bd = (vec2(x, y) - band_c).dot(band_n) / band_w;
        let keep = 0.35 + 0.65 * (-bd * bd).exp();
        if star_rng.f() > keep {
            continue;
        }
        placed += 1;
        let b = star_rng.f().powf(9.0); // most stars faint, a few bright
        let c = star_col(star_rng.f().powf(0.8));
        let sig = (0.42 + 0.8 * b) * px_scale.max(0.7);
        add(&mut buf, x, y, sig, c * (0.10 + 1.6 * b));
    }
    // a handful of truly bright stars with halos and diffraction spikes
    for _ in 0..rng.r(5.0, 12.0) as usize {
        let (x, y) = (rng.r(0.0, w as f32), rng.r(0.0, h as f32));
        let k = rng.r(0.2, 1.0).powf(1.5);
        let c = star_col(rng.f().powf(0.7));
        let sig = (0.9 + 0.6 * k) * px_scale.max(0.7);
        add(&mut buf, x, y, sig, c * (1.4 + 1.6 * k));
        add(&mut buf, x, y, sig * 6.0, c * 0.04 * (0.5 + k));
        let len = (10.0 + 45.0 * k) * px_scale;
        for (ax, ay) in [(1.0, 0.0), (0.0, 1.0)] {
            let steps = (len * 2.0) as i32;
            for i in -steps..=steps {
                let t = i as f32 / 2.0;
                let f = (1.0 - t.abs() / len).max(0.0).powi(3);
                let (sx, sy) = (x + ax * t, y + ay * t);
                if sx >= 0.0 && sy >= 0.0 && (sx as usize) < w && (sy as usize) < h {
                    buf[sy as usize * w + sx as usize] += c * f * 0.25 * (0.4 + k);
                }
            }
        }
    }

    // distant galaxies: tiny tilted spirals
    for _ in 0..rng.r(3.0, 7.0) as usize {
        let (gx, gy) = (rng.r(0.0, w as f32), rng.r(0.0, h as f32));
        let size = rng.r(5.0, 22.0) * px_scale;
        let incl = rng.r(0.25, 1.0);
        let ang = rng.r(0.0, PI);
        let bright = rng.r(0.25, 0.6);
        let (sa, ca) = ang.sin_cos();
        let rad = (size * 2.5) as i32;
        for yy in (gy as i32 - rad).max(0)..(gy as i32 + rad).min(h as i32) {
            for xx in (gx as i32 - rad).max(0)..(gx as i32 + rad).min(w as i32) {
                let (dx, dy) = (xx as f32 - gx, yy as f32 - gy);
                let (u, v) = ((dx * ca + dy * sa) / size, (-dx * sa + dy * ca) / (size * incl));
                let r = (u * u + v * v).sqrt();
                let th = v.atan2(u);
                let arms = 0.5 + 0.5 * (2.0 * th - 4.0 * (r + 0.05).ln()).cos();
                let disk = (-r * 2.8).exp() * (0.35 + 0.65 * arms);
                let core = (-r * r * 25.0).exp();
                buf[yy as usize * w + xx as usize] += (vec3(0.6, 0.7, 1.0) * disk + vec3(1.0, 0.9, 0.7) * core) * bright;
            }
        }
    }

    // planets: one large world near an edge or corner, plus up to two smaller ones
    let sun = vec3(rng.r(-1.0, 1.0), rng.r(-1.0, 1.0), rng.r(0.15, 0.6)).normalize();
    let kinds = [Kind::Gas, Kind::Terran, Kind::Ice, Kind::Lava, Kind::Desert, Kind::Rock];
    let mut planets: Vec<Planet> = vec![];
    let edge = |rng: &mut Rng, m: f32| -> Vec2 {
        // a point in the outer band of the frame
        loop {
            let (x, y) = (rng.r(-m, 1.0 + m), rng.r(-m, 1.0 + m));
            if !(0.22..=0.78).contains(&x) || !(0.22..=0.78).contains(&y) {
                return vec2(x * w as f32, y * h as f32);
            }
        }
    };
    let big_kind = if rng.f() < 0.45 { Kind::Gas } else { kinds[rng.pick(kinds.len())] };
    let big_r = rng.r(0.11, 0.2) * l;
    let c = edge(&mut rng, 0.04);
    planets.push(make_planet(&mut rng, c, big_r, big_kind));
    let extra = rng.pick(3);
    for _ in 0..extra {
        for _ in 0..30 {
            let r = rng.r(0.012, 0.045) * l;
            let c = edge(&mut rng, 0.0);
            let reach = |p: &Planet| p.r * p.ring.map(|r| r.1).unwrap_or(1.0 + p.atmo_h * 3.0);
            if planets.iter().all(|p| p.c.distance(c) > reach(p) + r * 2.5 + 0.04 * l) {
                let k = kinds[1 + rng.pick(kinds.len() - 1)];
                planets.push(make_planet(&mut rng, c, r, k));
                break;
            }
        }
    }
    // far ones first so nearer (bigger) planets cover them
    planets.sort_by(|a, b| a.r.partial_cmp(&b.r).unwrap());
    par_rows(&mut buf, w, |x, y, px| {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        for p in &planets {
            let reach = p.r * p.ring.map(|r| r.1).unwrap_or(1.0 + p.atmo_h * 3.0).max(1.0 + p.atmo_h * 3.0) + 2.0;
            if (vec2(fx, fy) - p.c).length_squared() < reach * reach {
                *px = shade_planet(p, fx, fy, sun, *px) * 0.92;
            }
        }
    });

    // to 8-bit with a soft shoulder so bright stars don't clip harshly
    let mut bytes = vec![0u8; w * h * 4];
    for (i, c) in buf.iter().enumerate() {
        let m = Vec3::ONE - (-*c * 1.15).exp();
        let g = m.powf(1.0 / 1.1);
        bytes[i * 4] = (g.x * 255.0) as u8;
        bytes[i * 4 + 1] = (g.y * 255.0) as u8;
        bytes[i * 4 + 2] = (g.z * 255.0) as u8;
        bytes[i * 4 + 3] = 255;
    }
    Image { bytes, width: w as u16, height: h as u16 }
}

pub fn upload_space(img: &Image) -> Texture2D {
    let t = Texture2D::from_image(img);
    t.set_filter(FilterMode::Linear);
    t
}

/// Backdrop size for the current window: its shape, at screen resolution (capped).
pub fn backdrop_size() -> (usize, usize) {
    let dpi = screen_dpi_scale().max(1.0);
    let (sw, sh) = (screen_width() * dpi, screen_height() * dpi);
    let k = (2400.0 / sw.max(sh)).min(1.0);
    ((sw * k).max(64.0) as usize, (sh * k).max(64.0) as usize)
}
