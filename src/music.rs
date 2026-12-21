// The six world songs. Each world has its own tune in true stereo: instruments are placed
// across the field, the reverb is a stereo hall, and leads echo from side to side. Every
// song is 32 bars long (verse, answer, bridge, verse again) and comes as three stems of the
// same length: the calm song itself, then a driving layer and an urgent layer that fade in
// as a chain nears the hole.

use crate::synth::{bell, highpass, kick, log_drum, mallet, midi, n, poly_blep, taiko, woodblock, Rng, Stem, SR};
use std::f32::consts::{PI, TAU};

pub const SONG_BARS: usize = 32;

// ---------------------------------------------------------------- instruments

fn env_ar(t: f32, len: f32, att: f32, rel: f32) -> f32 {
    (t / att).min(1.0) * ((len - t) / rel).clamp(0.0, 1.0)
}

/// Plucked string (Karplus-Strong with a fractional-delay tuner): harp, guitar, koto.
fn pluck(f: f32, len: f32, t60: f32, bright: f32, seed: u32) -> Vec<f32> {
    let mut r = Rng(seed.wrapping_mul(2654435761) | 1);
    let p = SR / f;
    let nn = (p - 0.5).floor().max(2.0);
    let d = p - 0.5 - nn;
    let c = (1.0 - d) / (1.0 + d);
    let nn = nn as usize;
    let mut line: Vec<f32> = (0..nn).map(|_| r.noise()).collect();
    let mut lp = 0.0;
    for v in line.iter_mut() {
        lp += (0.25 + 0.75 * bright) * (*v - lp);
        *v = lp;
    }
    let mean = line.iter().sum::<f32>() / nn as f32;
    let peak = line.iter().fold(1e-6f32, |m, v| m.max((v - mean).abs()));
    for v in line.iter_mut() {
        *v = (*v - mean) / peak;
    }
    let g = 10f32.powf(-3.0 / (t60 * f));
    let total = n(len);
    let (mut idx, mut prev, mut ax, mut ay) = (0usize, 0.0f32, 0.0f32, 0.0f32);
    (0..total)
        .map(|i| {
            let x = line[idx];
            let avg = 0.5 * (x + prev);
            prev = x;
            let y = c * avg + ax - c * ay;
            ax = avg;
            ay = y;
            line[idx] = y * g;
            idx = (idx + 1) % nn;
            x * ((total - i) as f32 / n(0.03) as f32).min(1.0)
        })
        .collect()
}

/// Warm breathy flute: a near-sine with a little body, delayed vibrato and a hint of air.
fn flute(f: f32, hold: f32, seed: u32) -> Vec<f32> {
    let mut r = Rng(seed | 1);
    let len = hold + 0.35;
    let mut ph = 0.0f32;
    let mut air = 0.0f32;
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let vib = 1.0 + 0.0055 * ((t - 0.22) / 0.4).clamp(0.0, 1.0) * (TAU * 5.1 * t).sin();
            ph += TAU * f * vib / SR;
            air += 0.08 * (r.noise() - air);
            let a = (t / 0.045).min(1.0) * ((hold + 0.3 - t) / 0.3).clamp(0.0, 1.0) * (1.0 - 0.18 * (t / 1.5).min(1.0));
            (ph.sin() + 0.26 * (2.0 * ph).sin() + 0.1 * (3.0 * ph).sin() + 0.04 * (4.0 * ph).sin() + air * 0.5 * (-t * 6.0).exp() + air * 0.12) * a
        })
        .collect()
}

/// Analog-style lead: two detuned saws and a sub through a gliding low-pass.
fn saw_lead(f: f32, hold: f32) -> Vec<f32> {
    let len = hold + 0.3;
    let (mut p1, mut p2, mut p3) = (0.0f32, 0.37f32, 0.0f32);
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let vib = 1.0 + 0.004 * ((t - 0.25) / 0.4).clamp(0.0, 1.0) * (TAU * 5.4 * t).sin();
            let (d1, d2) = (f * 0.996 * vib / SR, f * 1.004 * vib / SR);
            p1 = (p1 + d1).fract();
            p2 = (p2 + d2).fract();
            p3 = (p3 + f * 0.5 / SR).fract();
            let saw = (2.0 * p1 - 1.0 - poly_blep(p1, d1)) + (2.0 * p2 - 1.0 - poly_blep(p2, d2));
            let fc = (f * 2.5 + 2600.0 * (-t * 3.0).exp() + 500.0).min(SR * 0.22);
            let g = 2.0 * (PI * fc / SR).sin();
            lo += g * bp;
            let hi = saw * 0.4 - lo - 0.9 * bp;
            bp += g * hi;
            (lo + 0.25 * (TAU * p3).sin()) * env_ar(t, hold + 0.28, 0.012, 0.28)
        })
        .collect()
}

/// Short filtered saw blip, for synth arpeggios.
fn saw_pluck(f: f32, len: f32, open: f32) -> Vec<f32> {
    let (mut p1, mut p2) = (0.0f32, 0.5f32);
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let (d1, d2) = (f * 0.997 / SR, f * 1.003 / SR);
            p1 = (p1 + d1).fract();
            p2 = (p2 + d2).fract();
            let saw = (2.0 * p1 - 1.0 - poly_blep(p1, d1)) + (2.0 * p2 - 1.0 - poly_blep(p2, d2));
            let fc = (f * 1.5 + open * 4000.0 * (-t * 14.0).exp()).min(SR * 0.22);
            let g = 2.0 * (PI * fc / SR).sin();
            lo += g * bp;
            let hi = saw * 0.4 - lo - 0.7 * bp;
            bp += g * hi;
            lo * (t / 0.002).min(1.0) * (-t * 7.0).exp() * ((len - t) / 0.02).clamp(0.0, 1.0)
        })
        .collect()
}

/// Music-box celesta: a pure tone with a soft inharmonic glint.
fn celesta(f: f32, len: f32) -> Vec<f32> {
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let a = (t / 0.002).min(1.0) * ((len - t) / 0.05).clamp(0.0, 1.0);
            let hi = if f * 5.4 < SR * 0.45 { 0.12 * (TAU * f * 5.4 * t).sin() * (-t * 18.0).exp() } else { 0.0 };
            a * ((TAU * f * t).sin() * (-t * 1.6).exp() + 0.18 * (TAU * f * 2.0 * t).sin() * (-t * 4.0).exp() + 0.1 * (TAU * f * 3.0 * t).sin() * (-t * 7.0).exp() + hi)
        })
        .collect()
}

/// Glassy FM pluck with a soft attack, for crystalline melodies.
fn glass(f: f32, len: f32) -> Vec<f32> {
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let idx = 2.0 * (-t * 12.0).exp() + 0.25;
            let m = (TAU * f * 3.0 * t).sin() * idx;
            let c = (TAU * f * t + m).sin() + 0.4 * (TAU * f * 1.004 * t + 0.6 * m).sin();
            c * (t / 0.003).min(1.0) * (-t * 3.2).exp() * ((len - t) / 0.03).clamp(0.0, 1.0)
        })
        .collect()
}

/// Lush stereo-ready pad voice: five detuned saws, slow-opening low-pass, sub underneath.
/// Each `seed` gives the oscillators different phases and drift, so two voices make width.
fn pad_voice(f: f32, len: f32, bright: f32, seed: u32) -> Vec<f32> {
    let mut r = Rng(seed.wrapping_mul(747796405) | 1);
    let total = n(len);
    let det: Vec<f32> = (0..5).map(|k| (k as f32 - 2.0) * 0.0055 + r.noise() * 0.0015).collect();
    let mut ph: Vec<f32> = (0..5).map(|_| r.next()).collect();
    let drift = 0.15 + r.next() * 0.15;
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    (0..total)
        .map(|i| {
            let t = i as f32 / SR;
            let a = (t / 0.9).min(1.0) * ((len - t) / 0.9).clamp(0.0, 1.0);
            let mut saw = 0.0;
            for k in 0..5 {
                let dt = f * (1.0 + det[k]) / SR;
                ph[k] = (ph[k] + dt).fract();
                saw += 2.0 * ph[k] - 1.0 - poly_blep(ph[k], dt);
            }
            let fc = ((900.0 + 3200.0 * bright) * (0.6 + 0.4 * (t / 2.0).min(1.0)) * (0.88 + 0.12 * (TAU * drift * t).sin())).min(SR * 0.2);
            let g = 2.0 * (PI * fc / SR).sin();
            lo += g * bp;
            let hi = saw * 0.2 - lo - 0.7 * bp;
            bp += g * hi;
            (lo + 0.2 * (TAU * f * 0.5 * t).sin()) * a * 0.45
        })
        .collect()
}

/// Round sub bass with a touch of harmonics so it carries on small speakers.
fn sub(f: f32, hold: f32) -> Vec<f32> {
    let len = hold + 0.08;
    let mut ph = 0.0f32;
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            ph += TAU * f / SR;
            let x = ph.sin() + 0.22 * (2.0 * ph).sin() + 0.08 * (3.0 * ph).sin();
            (x * 1.5).tanh() * env_ar(t, len, 0.006, 0.07) * (0.75 + 0.25 * (-t * 3.0).exp())
        })
        .collect()
}

/// Plucky synth bass: a filtered saw with a sine sub, for driving patterns.
fn pulse_bass(f: f32, hold: f32) -> Vec<f32> {
    let len = hold + 0.05;
    let mut p = 0.0f32;
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let dt = f / SR;
            p = (p + dt).fract();
            let saw = 2.0 * p - 1.0 - poly_blep(p, dt);
            let fc = (180.0 + 1400.0 * (-t * 18.0).exp()).min(SR * 0.2);
            let g = 2.0 * (PI * fc / SR).sin();
            lo += g * bp;
            let hi = saw * 0.5 - lo - 0.8 * bp;
            bp += g * hi;
            ((lo + 0.8 * (TAU * p).sin()) * 1.3).tanh() * env_ar(t, len, 0.003, 0.04)
        })
        .collect()
}

/// Snare: a tuned body and a bright noise rattle.
fn snare(r: &mut Rng, len: f32, crisp: f32) -> Vec<f32> {
    let (mut lp, mut ph) = (0.0f32, 0.0f32);
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            ph += TAU * (180.0 + 70.0 * (-t * 45.0).exp()) / SR;
            let x = r.noise();
            lp += 0.35 * (x - lp);
            let rattle = (x - lp) * (-t * (22.0 - 8.0 * crisp)).exp();
            (0.55 * ph.sin() * (-t * 28.0).exp() + 0.75 * rattle) * (t / 0.0008).min(1.0)
        })
        .collect()
}

/// Hand clap: three quick noise bursts and a short tail.
fn clap(r: &mut Rng, len: f32) -> Vec<f32> {
    let fc = 1300.0;
    let g = 2.0 * (PI * fc / SR).sin();
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let x = r.noise();
            lo += g * bp;
            let hi = x - lo - 0.9 * bp;
            bp += g * hi;
            let e = [0.0f32, 0.011, 0.022].iter().map(|&s| if t >= s { (-(t - s) * 180.0).exp() } else { 0.0 }).sum::<f32>() + 0.6 * (-t * 14.0).exp() * (t > 0.03) as u8 as f32;
            bp * e
        })
        .collect()
}

/// Hi-hat: high-passed noise with a metallic edge. `decay` sets closed (60) or open (12).
fn hat(r: &mut Rng, len: f32, decay: f32) -> Vec<f32> {
    let g = 2.0 * (PI * 7800.0 / SR).sin();
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let x = r.noise();
            lo += g * bp;
            let hi = x - lo - 0.6 * bp;
            bp += g * hi;
            hi * 0.6 * (t / 0.0006).min(1.0) * (-t * decay).exp() * ((len - t) / 0.01).clamp(0.0, 1.0)
        })
        .collect()
}

/// Soft cymbal swell at the start of a section.
fn crash(r: &mut Rng, len: f32) -> Vec<f32> {
    let g = 2.0 * (PI * 5200.0 / SR).sin();
    let (mut lo, mut bp, mut ph) = (0.0f32, 0.0f32, 0.0f32);
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let x = r.noise();
            lo += g * bp;
            let hi = x - lo - 0.5 * bp;
            bp += g * hi;
            ph += TAU * 3711.0 / SR;
            (hi * 0.5 + 0.08 * (ph + 2.0 * (ph * 1.47).sin()).sin()) * (t / 0.002).min(1.0) * (-t * 1.4).exp() * ((len - t) / 0.2).clamp(0.0, 1.0)
        })
        .collect()
}

/// Rising filtered noise into the next section.
fn riser(r: &mut Rng, len: f32) -> Vec<f32> {
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    let total = n(len);
    (0..total)
        .map(|i| {
            let k = i as f32 / total as f32;
            let fc = 250.0 * (40.0f32).powf(k);
            let g = 2.0 * (PI * fc.min(SR * 0.2) / SR).sin();
            lo += g * bp;
            let hi = r.noise() - lo - 0.5 * bp;
            bp += g * hi;
            bp * k * k * ((total - i) as f32 / n(0.02) as f32).min(1.0)
        })
        .collect()
}

// ---------------------------------------------------------------- the stereo mix

/// A stereo mix with sends to a stereo hall and a ping-pong echo, plus a "pumped" bus
/// that ducks under the kick (for pads and chords in the livelier songs).
struct Bus {
    l: Vec<f32>,
    r: Vec<f32>,
    pl: Vec<f32>,
    pr: Vec<f32>,
    verb: Vec<f32>,
    echo: Vec<f32>,
}

impl Bus {
    fn new(len: usize) -> Bus {
        Bus { l: vec![0.0; len], r: vec![0.0; len], pl: vec![0.0; len], pr: vec![0.0; len], verb: vec![0.0; len], echo: vec![0.0; len] }
    }
    /// Place a sound at `t` seconds: gain, pan (-1 left .. 1 right), hall send, echo send.
    fn put(&mut self, t: f32, x: &[f32], g: f32, pan: f32, verb: f32, echo: f32) {
        self.put_to(false, t, x, g, pan, verb, echo);
    }
    fn put_pumped(&mut self, t: f32, x: &[f32], g: f32, pan: f32, verb: f32) {
        self.put_to(true, t, x, g, pan, verb, 0.0);
    }
    fn put_to(&mut self, pumped: bool, t: f32, x: &[f32], g: f32, pan: f32, verb: f32, echo: f32) {
        let at = n(t.max(0.0));
        let end = at + x.len();
        if end > self.l.len() {
            for b in [&mut self.l, &mut self.r, &mut self.pl, &mut self.pr, &mut self.verb, &mut self.echo] {
                b.resize(end, 0.0);
            }
        }
        let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
        let (gl, gr) = (a.cos() * std::f32::consts::SQRT_2 * g, a.sin() * std::f32::consts::SQRT_2 * g);
        let (l, r) = if pumped { (&mut self.pl, &mut self.pr) } else { (&mut self.l, &mut self.r) };
        for (i, &s) in x.iter().enumerate() {
            l[at + i] += s * gl;
            r[at + i] += s * gr;
            self.verb[at + i] += s * g * verb;
            self.echo[at + i] += s * g * echo;
        }
    }
    /// A sound with its own two voices, one per side (for pads).
    fn put_wide(&mut self, t: f32, xl: &[f32], xr: &[f32], g: f32, verb: f32, pumped: bool) {
        self.put_to(pumped, t, xl, g, -1.0, verb * 0.5, 0.0);
        self.put_to(pumped, t, xr, g, 1.0, verb * 0.5, 0.0);
    }
}

/// Stereo hall (Freeverb with the right side's delays spread apart). Returns (left, right).
fn hall(x: &[f32], size: f32, tail: usize) -> (Vec<f32>, Vec<f32>) {
    let len = x.len() + tail;
    let pre = n(0.012 + 0.012 * size);
    let fb = (0.72 + 0.13 * size).min(0.9);
    let side = |spread: usize| {
        let mut out = vec![0.0f32; len];
        for d in [1116usize, 1188, 1277, 1356, 1422, 1491, 1557, 1617] {
            let d = (((d + spread) as f32 * (0.6 + 0.45 * size)) as usize).max(1);
            let mut line = vec![0.0f32; d];
            let (mut idx, mut lp) = (0usize, 0.0f32);
            for i in 0..len {
                let inp = if i >= pre && i - pre < x.len() { x[i - pre] } else { 0.0 };
                let y = line[idx];
                lp += 0.3 * (y - lp);
                line[idx] = inp + lp * fb;
                idx = (idx + 1) % d;
                out[i] += y * 0.125;
            }
        }
        for d in [556usize, 441, 341, 225] {
            let d = d + spread;
            let mut line = vec![0.0f32; d];
            let mut idx = 0;
            for v in out.iter_mut() {
                let b = line[idx];
                let y = -*v + b;
                line[idx] = *v + b * 0.5;
                idx = (idx + 1) % d;
                *v = y * 0.5;
            }
        }
        out
    };
    (side(0), side(23))
}

/// Ping-pong echo: repeats bounce left, right, left, each a little darker.
fn ping_pong(x: &[f32], delay: f32, fb: f32, tail: usize) -> (Vec<f32>, Vec<f32>) {
    let len = x.len() + tail;
    let d = n(delay).max(1);
    let (mut bl, mut br) = (vec![0.0f32; len], vec![0.0f32; len]);
    let (mut ol, mut or) = (vec![0.0f32; len], vec![0.0f32; len]);
    let mut lp = 0.0f32;
    for i in 0..len {
        let a = if i >= d { bl[i - d] } else { 0.0 };
        let b = if i >= d { br[i - d] } else { 0.0 };
        lp += 0.45 * (b - lp);
        bl[i] = x.get(i).copied().unwrap_or(0.0) + lp * fb;
        br[i] = a;
        ol[i] = a;
        or[i] = b;
    }
    (ol, or)
}

// ---------------------------------------------------------------- writing music down

/// "C#5" -> midi note number.
fn pitch(s: &str) -> f32 {
    let b = s.as_bytes();
    let mut pc = match b[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => panic!("bad note {s}"),
    };
    let mut i = 1;
    match b.get(1) {
        Some(b'#') => (pc, i) = (pc + 1, 2),
        Some(b'b') => (pc, i) = (pc - 1, 2),
        _ => {}
    }
    let oct: i32 = s[i..].parse().unwrap_or_else(|_| panic!("bad note {s}"));
    ((oct + 1) * 12 + pc) as f32
}

/// One section's tune: "E5/1.5 F#5/.5 r/2 | ..." (note/beats, r = rest, bars split by |).
/// Returns (beat from the section start, midi or None for a rest, length in beats).
fn tune(s: &str) -> Vec<(f32, Option<f32>, f32)> {
    let mut out = vec![];
    for (b, bar) in s.split('|').enumerate() {
        let mut at = 0.0;
        for tok in bar.split_whitespace() {
            let (p, d) = tok.split_once('/').unwrap_or_else(|| panic!("bad token {tok}"));
            let d: f32 = d.parse().unwrap_or_else(|_| panic!("bad length {tok}"));
            out.push((b as f32 * 4.0 + at, if p == "r" { None } else { Some(pitch(p)) }, d));
            at += d;
        }
    }
    out
}

/// "F#m9" -> (root pitch class, intervals).
fn chord(s: &str) -> (i32, &'static [i32]) {
    let cut = if matches!(s.as_bytes().get(1), Some(b'#') | Some(b'b')) { 2 } else { 1 };
    let root = pitch(&format!("{}0", &s[..cut])) as i32 % 12;
    let q = &s[cut..];
    let iv: &'static [i32] = match q {
        "" => &[0, 4, 7],
        "m" => &[0, 3, 7],
        "7" => &[0, 4, 7, 10],
        "maj7" => &[0, 4, 7, 11],
        "m7" => &[0, 3, 7, 10],
        "m9" => &[0, 3, 7, 10, 14],
        "maj9" => &[0, 4, 7, 11, 14],
        "add9" => &[0, 4, 7, 14],
        "sus4" => &[0, 5, 7],
        "sus2" => &[0, 2, 7],
        "6" => &[0, 4, 7, 9],
        _ => panic!("bad chord {s}"),
    };
    (root, iv)
}

/// Fold pitch classes into one octave starting at `low`, sorted: smooth voice leading.
fn voicing(root: i32, iv: &[i32], low: i32) -> Vec<f32> {
    let mut v: Vec<i32> = iv.iter().map(|&i| low + (root + i - low).rem_euclid(12)).collect();
    v.sort();
    v.dedup();
    v.into_iter().map(|m| m as f32).collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Lead {
    Flute,
    Keys,
    Saw,
    Glass,
    Celesta,
}

#[derive(Clone, Copy, PartialEq)]
enum Comp {
    Harp,
    Rhodes,
    SawArp,
    GlassSync,
    MusicBox,
    Pulse,
}

#[derive(Clone, Copy, PartialEq)]
enum Groove {
    Pop,
    Lofi,
    Drive,
    Glass,
    Halftime,
    Epic,
}

pub struct Theme {
    #[allow(dead_code)]
    pub name: &'static str,
    bpm: f32,
    swing: f32,
    seed: u32,
    verse: [&'static str; 8],
    bridge: [&'static str; 8],
    a: &'static str,
    a2: &'static str,
    b: &'static str,
    lead: Lead,
    comp: Comp,
    groove: Groove,
    bright: f32,
    wet: f32,
    room: f32,
    pump: f32,
}

/// The six worlds' songs.
pub fn theme(w: usize) -> Theme {
    match w {
        // First Light: open space, young stars. Bright, hopeful, a harp and a flute.
        0 => Theme {
            name: "First Light",
            bpm: 98.0,
            swing: 0.0,
            seed: 0x51f1,
            verse: ["Dadd9", "A", "Bm7", "Gmaj7", "Dadd9", "A", "Gmaj7", "Asus4"],
            bridge: ["Em7", "F#m7", "Gmaj7", "A", "Em7", "F#m7", "Gmaj7", "A7"],
            a: "F#5/1 A5/1 B5/.5 A5/1.5 | E5/1.5 F#5/.5 E5/1 C#5/1 | D5/1 F#5/1 B4/2 | r/1 D5/.5 E5/.5 G5/1 F#5/1 |
                F#5/1 A5/1 D6/1 C#6/.5 B5/.5 | A5/2 E5/1 C#5/1 | B5/1.5 A5/.5 G5/1 F#5/1 | E5/3 r/1",
            a2: "F#5/1 A5/1 B5/.5 A5/1.5 | E5/1.5 F#5/.5 E5/1 C#5/1 | D5/1 F#5/1 B4/2 | r/1 D5/.5 E5/.5 G5/1 F#5/1 |
                 F#5/1 A5/1 D6/1 C#6/.5 B5/.5 | A5/1 G5/.5 F#5/.5 E5/2 | D5/1 E5/1 G5/1 B5/1 | A5/2 r/2",
            b: "B4/1.5 D5/.5 E5/2 | C#5/1.5 E5/.5 F#5/2 | D5/1 F#5/1 B5/1 A5/1 | A5/3 r/1 |
                G5/1.5 F#5/.5 E5/1 D5/1 | C#5/1.5 D5/.5 E5/2 | F#5/1 G5/1 B5/1 D6/1 | C#6/2 r/2",
            lead: Lead::Flute,
            comp: Comp::Harp,
            groove: Groove::Pop,
            bright: 0.7,
            wet: 0.32,
            room: 1.2,
            pump: 0.25,
        },
        // Drift Nebula: slow gas and broken hulls. Dreamy, swung, a soft electric piano.
        1 => Theme {
            name: "Drift Nebula",
            bpm: 84.0,
            swing: 0.09,
            seed: 0xd21f,
            verse: ["Fmaj7", "Em7", "Dm7", "Cmaj7", "Bbmaj7", "Am7", "Gm7", "C7"],
            bridge: ["Bbmaj7", "C", "Am7", "Dm7", "Bbmaj7", "C", "Gm7", "C7"],
            a: "r/.5 A5/.5 C6/1 E5/1.5 F5/.5 | E5/1.5 D5/.5 B4/2 | r/.5 A4/.5 C5/.5 D5/.5 F5/1 E5/1 | G5/3 r/1 |
                r/.5 D5/.5 F5/.5 A5/1.5 G5/1 | E5/1.5 C5/.5 A4/2 | Bb4/1 D5/1 F5/1 A5/1 | G5/2.5 r/1.5",
            a2: "r/.5 A5/.5 C6/1 E5/1.5 F5/.5 | E5/1.5 D5/.5 B4/2 | r/.5 A4/.5 C5/.5 D5/.5 F5/1 E5/1 | G5/3 r/1 |
                 r/.5 D6/.5 C6/.5 A5/1.5 F5/1 | E5/1.5 G5/.5 C6/2 | Bb5/1 A5/1 G5/1 F5/1 | E5/1 C5/1 r/2",
            b: "F5/1.5 A5/.5 D6/2 | C6/1.5 G5/.5 E5/2 | A5/1 G5/1 E5/1 C5/1 | D5/3 r/1 |
                F5/1.5 A5/.5 Bb5/1 A5/1 | G5/1.5 E5/.5 C5/1 E5/1 | D5/1 F5/1 Bb5/1 A5/1 | G5/2 r/2",
            lead: Lead::Keys,
            comp: Comp::Rhodes,
            groove: Groove::Lofi,
            bright: 0.35,
            wet: 0.4,
            room: 1.5,
            pump: 0.0,
        },
        // Violet Expanse: old wars, still burning. Nostalgic synthwave, a singing saw lead.
        2 => Theme {
            name: "Violet Expanse",
            bpm: 100.0,
            swing: 0.0,
            seed: 0x7a10,
            verse: ["Am", "F", "C", "G", "Am", "F", "C", "E"],
            bridge: ["F", "G", "Em7", "Am", "F", "G", "Am", "E"],
            a: "E5/1.5 A5/.5 C6/1 B5/1 | A5/2 C6/1 A5/1 | G5/1.5 E5/.5 C5/2 | D5/1 G5/1 B5/1 D6/1 |
                E6/1.5 D6/.5 C6/1 B5/1 | C6/1.5 A5/.5 F5/2 | E5/1 G5/1 C6/1 E6/1 | D6/1 B5/1 G#5/2",
            a2: "E5/1.5 A5/.5 C6/1 B5/1 | A5/2 C6/1 A5/1 | G5/1.5 E5/.5 C5/2 | D5/1 G5/1 B5/1 D6/1 |
                 E6/1 C6/1 A5/1 C6/1 | F6/1.5 E6/.5 C6/2 | G5/1 C6/1 E6/1 D6/1 | B5/2 G#5/1 E5/1",
            b: "C5/1.5 F5/.5 A5/2 | B5/1.5 A5/.5 G5/2 | E5/1 G5/1 B5/1 D6/1 | C6/3 r/1 |
                A5/1.5 C6/.5 F6/2 | D6/1.5 B5/.5 G5/2 | A5/1 B5/1 C6/1 E6/1 | G#5/2 B5/2",
            lead: Lead::Saw,
            comp: Comp::SawArp,
            groove: Groove::Drive,
            bright: 0.55,
            wet: 0.34,
            room: 1.4,
            pump: 0.45,
        },
        // Shatter Reach: a world in pieces. Crystal plucks in syncopated 3+3+2, glinting everywhere.
        3 => Theme {
            name: "Shatter Reach",
            bpm: 108.0,
            swing: 0.0,
            seed: 0x5a77,
            verse: ["F#m9", "Dmaj7", "A", "E", "F#m9", "Dmaj7", "A", "Esus4"],
            bridge: ["Bm7", "C#m7", "Dmaj7", "E", "Bm7", "C#m7", "Dmaj7", "E"],
            a: "C#6/.75 B5/.75 A5/.5 G#5/1 E5/1 | F#5/.75 A5/.75 C#6/.5 r/2 | E6/.75 C#6/.75 A5/.5 B5/1 C#6/1 | B5/1.5 G#5/.5 E5/2 |
                C#6/.75 B5/.75 A5/.5 G#5/1 A5/1 | F#6/.75 E6/.75 C#6/.5 A5/2 | C#6/.75 E6/.75 A6/.5 G#6/1 E6/1 | B5/3 r/1",
            a2: "C#6/.75 B5/.75 A5/.5 G#5/1 E5/1 | F#5/.75 A5/.75 C#6/.5 r/2 | E6/.75 C#6/.75 A5/.5 B5/1 C#6/1 | B5/1.5 G#5/.5 E5/2 |
                 A5/.75 C#6/.75 E6/.5 F#6/2 | E6/.75 C#6/.75 A5/.5 F#5/2 | E5/.75 A5/.75 C#6/.5 B5/1 A5/1 | B5/2 E5/2",
            b: "D5/1 F#5/1 A5/1 B5/1 | E5/1 G#5/1 B5/1 C#6/1 | F#6/1.5 E6/.5 C#6/1 A5/1 | B5/2 G#5/2 |
                A5/.75 B5/.75 D6/.5 F#6/2 | E6/.75 C#6/.75 B5/.5 G#5/2 | A5/1 C#6/1 E6/1 F#6/1 | G#6/2 r/2",
            lead: Lead::Glass,
            comp: Comp::GlassSync,
            groove: Groove::Glass,
            bright: 0.6,
            wet: 0.3,
            room: 1.1,
            pump: 0.35,
        },
        // Frozen Halo: cold rings, dead light. Airy and still, a music box under a shimmering hall.
        4 => Theme {
            name: "Frozen Halo",
            bpm: 88.0,
            swing: 0.0,
            seed: 0xf20e,
            verse: ["Dm9", "Bbmaj7", "Fmaj7", "C", "Dm9", "Bbmaj7", "Gm7", "Asus4"],
            bridge: ["Gm7", "Am7", "Bbmaj7", "C", "Gm7", "Am7", "Bbmaj7", "A7"],
            a: "A5/1 E6/1 D6/1 A5/1 | F5/1.5 A5/.5 D6/2 | C6/1 A5/1 E6/2 | G5/3 r/1 |
                A5/1 E6/1 F6/1 E6/1 | D6/1.5 C6/.5 A5/2 | Bb5/1 A5/1 G5/1 F5/1 | E5/3 r/1",
            a2: "A5/1 E6/1 D6/1 A5/1 | F5/1.5 A5/.5 D6/2 | C6/1 A5/1 E6/2 | G5/3 r/1 |
                 F6/1 E6/1 D6/1 A5/1 | Bb5/1.5 A5/.5 F5/2 | G5/1 Bb5/1 D6/1 F6/1 | E6/2 A5/2",
            b: "D6/2 Bb5/2 | C6/2 A5/2 | D6/1 F6/1 A6/2 | G6/2 E6/2 |
                F6/1 D6/1 Bb5/2 | E6/1 C6/1 A5/2 | F6/1 D6/1 A5/1 F5/1 | E5/1 G5/1 C#6/2",
            lead: Lead::Celesta,
            comp: Comp::MusicBox,
            groove: Groove::Halftime,
            bright: 0.45,
            wet: 0.5,
            room: 1.9,
            pump: 0.0,
        },
        // Eclipse Crown: where light ends. Dark, driving and grand, but still a song you hum.
        _ => Theme {
            name: "Eclipse Crown",
            bpm: 112.0,
            swing: 0.0,
            seed: 0xec11,
            verse: ["Cm", "Ab", "Eb", "Bb", "Cm", "Ab", "Fm7", "G"],
            bridge: ["Abmaj7", "Bb", "Gm7", "Cm", "Abmaj7", "Bb", "Cm", "G"],
            a: "G5/1 Eb6/1 D6/1 C6/1 | C6/1.5 Bb5/.5 Ab5/2 | G5/1 Bb5/1 Eb6/1 D6/1 | D6/1.5 C6/.5 Bb5/2 |
                G5/1 C6/1 Eb6/1 G6/1 | F6/1.5 Eb6/.5 C6/2 | Ab5/1 C6/1 Eb6/1 F6/1 | D6/2 B5/2",
            a2: "G5/1 Eb6/1 D6/1 C6/1 | C6/1.5 Bb5/.5 Ab5/2 | G5/1 Bb5/1 Eb6/1 D6/1 | D6/1.5 C6/.5 Bb5/2 |
                 Eb6/1 D6/1 C6/1 G5/1 | Ab5/1.5 C6/.5 Eb6/2 | F6/1 Eb6/1 C6/1 Ab5/1 | G5/1 B5/1 D6/2",
            b: "Eb5/1.5 G5/.5 C6/2 | D6/1.5 C6/.5 Bb5/2 | Bb5/1 G5/1 D6/1 F6/1 | Eb6/3 r/1 |
                C6/1.5 Eb6/.5 G6/2 | F6/1.5 D6/.5 Bb5/2 | C6/1 D6/1 Eb6/1 G6/1 | B5/2 D6/2",
            lead: Lead::Saw,
            comp: Comp::Pulse,
            groove: Groove::Epic,
            bright: 0.4,
            wet: 0.36,
            room: 1.6,
            pump: 0.4,
        },
    }
}

// ---------------------------------------------------------------- composing

pub fn song_len(w: usize) -> usize {
    n(60.0 / theme(w).bpm * 4.0 * SONG_BARS as f32)
}

/// One stem of a world's song as (left, right), exactly one loop long.
pub fn world_stem(w: usize, stem: Stem) -> (Vec<f32>, Vec<f32>) {
    let th = theme(w);
    let mut rng = Rng(th.seed.wrapping_mul(2246822519) ^ (stem as u32 + 1).wrapping_mul(0x9e37));
    let beat = 60.0 / th.bpm;
    let bar = beat * 4.0;
    let total = song_len(w);
    let mut bus = Bus::new(total);
    // when a beat lands, in seconds (off-beat eighths lean late when the song swings)
    let at = |b: usize, pos: f32| -> f32 {
        let swing = if ((pos * 2.0).fract().abs() < 1e-3) && ((pos.fract() - 0.5).abs() < 1e-3) { th.swing } else { 0.0 };
        b as f32 * bar + (pos + swing) * beat
    };
    // the form: verse, answer, bridge, last verse
    let chords: Vec<(i32, &'static [i32])> = (0..SONG_BARS).map(|b| chord(if b / 8 == 2 { th.bridge[b % 8] } else { th.verse[b % 8] })).collect();
    let melodies = [tune(th.a), tune(th.a2), tune(th.b), tune(th.a2)];
    let shake = |r: &mut Rng, k: f32| 1.0 + (r.next() - 0.5) * k;

    for b in 0..SONG_BARS {
        let sec = b / 8;
        let bi = b % 8;
        let (root, iv) = chords[b];
        let new_chord = b == 0 || chords[b - 1] != chords[b];
        let pad_notes = voicing(root, iv, 53);
        let arp_notes = {
            let mut v = voicing(root, iv, 62);
            let up: Vec<f32> = v.iter().map(|m| m + 12.0).collect();
            v.extend(up);
            v
        };
        let bass_note = midi(voicing(root, &[0], 33)[0]);
        let lift = [0.8, 0.95, 0.85, 1.0][sec];
        let breakdown = sec == 2 && bi < 4;

        match stem {
            Stem::Calm => {
                // pads: held while the chord lasts, two voices per note spread wide
                if new_chord {
                    let mut run = 1;
                    while b + run < SONG_BARS && chords[b + run] == chords[b] && (b + run) % 8 != 0 {
                        run += 1;
                    }
                    let len = run as f32 * bar + 0.9;
                    let g = 0.16 / (pad_notes.len() as f32).sqrt();
                    for (k, &m) in pad_notes.iter().enumerate() {
                        let s = th.seed ^ (b * 31 + k) as u32;
                        bus.put_wide(at(b, 0.0), &pad_voice(midi(m), len, th.bright, s), &pad_voice(midi(m), len, th.bright, s ^ 0xabcd), g, 0.5, th.pump > 0.0);
                    }
                }
                comp(&mut bus, &mut rng, &th, b, &at, &arp_notes, &pad_notes, lift, breakdown);
                // bass
                if !(breakdown && bi < 2) {
                    let hits: &[(f32, f32)] = match th.groove {
                        Groove::Pop => &[(0.0, 1.4), (1.5, 0.4), (2.0, 1.4), (3.5, 0.4)],
                        Groove::Lofi => &[(0.0, 2.2), (2.5, 1.3)],
                        Groove::Drive => &[(0.0, 0.4), (0.5, 0.4), (1.0, 0.4), (1.5, 0.4), (2.0, 0.4), (2.5, 0.4), (3.0, 0.4), (3.5, 0.4)],
                        Groove::Glass => &[(0.0, 0.6), (0.75, 0.6), (1.5, 0.9), (2.5, 0.6), (3.25, 0.6)],
                        Groove::Halftime => &[(0.0, 3.6)],
                        Groove::Epic => &[(0.0, 0.4), (0.5, 0.4), (1.0, 0.4), (1.5, 0.4), (2.0, 0.4), (2.5, 0.4), (3.0, 0.4), (3.5, 0.4)],
                    };
                    for (k, &(p, d)) in hits.iter().enumerate() {
                        let oct = if matches!(th.groove, Groove::Drive | Groove::Epic) && k % 2 == 1 { 2.0 } else { 1.0 };
                        let x = if matches!(th.groove, Groove::Drive | Groove::Epic) { pulse_bass(bass_note * oct, d * beat) } else { sub(bass_note, d * beat) };
                        bus.put(at(b, p), &x, 0.25 * shake(&mut rng, 0.1), 0.0, 0.0, 0.0);
                    }
                }
                drums(&mut bus, &mut rng, &th, b, &at, lift, breakdown, false);
                // section marks: a soft cymbal at each section, a riser into the bridge and back
                if bi == 0 {
                    bus.put(at(b, 0.0), &crash(&mut rng, 3.5), 0.09 * lift, 0.25, 0.4, 0.0);
                }
                if bi == 6 && (sec == 1 || sec == 3) {
                    bus.put(at(b, 0.0), &riser(&mut rng, bar * 2.0), 0.08, -0.2, 0.4, 0.0);
                }
                // the melody
                for &(pos, note, d) in melodies[sec].iter().filter(|m| (m.0 / 4.0) as usize == bi) {
                    let Some(m) = note else { continue };
                    let p = pos - bi as f32 * 4.0;
                    let t = at(b, p);
                    let hold = d * beat * 0.92;
                    let (x, g, echo) = match th.lead {
                        Lead::Flute => (flute(midi(m), hold, b as u32 * 7 + p as u32), 0.2, 0.22),
                        Lead::Keys => (mallet(midi(m), hold + 1.2), 0.3, 0.3),
                        Lead::Saw => (saw_lead(midi(m), hold), 0.2, 0.25),
                        Lead::Glass => (glass(midi(m), 1.6), 0.3, 0.3),
                        Lead::Celesta => (celesta(midi(m), 2.6), 0.3, 0.35),
                    };
                    let v = shake(&mut rng, 0.08) * if p == 0.0 { 1.05 } else { 1.0 };
                    bus.put(t, &x, g * v, 0.0, 0.35, echo);
                    // the last verse: a bell an octave up shines on top
                    if sec == 3 {
                        bus.put(t, &bell(midi(m + 12.0), 1.4, 3.0), 0.045 * v, 0.35, 0.5, 0.3);
                    }
                    // the bridge: a quiet harmony a sixth below on the long notes
                    if sec == 2 && d >= 2.0 && th.lead != Lead::Saw {
                        let low = pad_notes.iter().flat_map(|q| [q + 12.0, q + 24.0]).filter(|&q| q <= m - 3.0).fold(f32::NEG_INFINITY, f32::max);
                        if !low.is_finite() {
                            continue;
                        }
                        bus.put(t, &celesta(midi(low), 2.0), 0.08 * v, -0.4, 0.5, 0.2);
                    }
                }
            }
            Stem::Tension => {
                // a steady kick under everything, sixteenth hats, a pulsing octave bass and a high arp
                for q in 0..4 {
                    bus.put(at(b, q as f32), &kick(0.32), 0.42, 0.0, 0.0, 0.0);
                }
                for s in 0..16 {
                    let pos = s as f32 / 4.0;
                    let acc = if s % 4 == 2 { 1.0 } else if s % 2 == 1 { 0.55 } else { 0.35 };
                    bus.put(at(b, pos), &hat(&mut rng, 0.06, 70.0), 0.09 * acc * shake(&mut rng, 0.2), if s % 2 == 0 { 0.35 } else { -0.35 }, 0.0, 0.0);
                }
                for e in 0..8 {
                    let f = bass_note * if e % 2 == 1 { 2.0 } else { 1.0 };
                    bus.put(at(b, e as f32 / 2.0), &pulse_bass(f, beat * 0.4), if e % 2 == 0 { 0.32 } else { 0.22 }, 0.0, 0.0, 0.0);
                }
                for s in 0..16 {
                    let m = arp_notes[(s * 3 / 2) % arp_notes.len()] + 12.0;
                    let x = match th.lead {
                        Lead::Glass | Lead::Celesta => glass(midi(m), 0.3),
                        _ => saw_pluck(midi(m), 0.22, 0.6),
                    };
                    bus.put(at(b, s as f32 / 4.0), &x, 0.06 * if s % 4 == 0 { 1.2 } else { 0.85 }, if s % 2 == 0 { -0.55 } else { 0.55 }, 0.2, 0.1);
                }
                if bi % 2 == 1 {
                    bus.put(at(b, 1.0), &clap(&mut rng, 0.3), 0.16, 0.1, 0.25, 0.0);
                }
                bus.put(at(b, 3.0), &clap(&mut rng, 0.3), 0.16, -0.1, 0.25, 0.0);
            }
            Stem::Danger => {
                // deep hits, ticking, a trembling drone that swells over each pair of bars, a riser
                for q in [0.0, 0.75, 1.5, 2.0, 3.0, 3.5] {
                    bus.put(at(b, q), &taiko(0.7), 0.45, if q == 1.5 { -0.3 } else if q == 3.5 { 0.3 } else { 0.0 }, 0.15, 0.0);
                }
                for e in 0..8 {
                    bus.put(at(b, e as f32 / 2.0), &woodblock(0.08), 0.06, if e % 2 == 0 { -0.6 } else { 0.6 }, 0.1, 0.0);
                }
                if bi % 2 == 0 {
                    let len = bar * 2.0;
                    let r0 = midi(voicing(root, &[0], 33)[0]);
                    let drone: Vec<f32> = (0..n(len))
                        .map(|i| {
                            let t = i as f32 / SR;
                            let swell = (t / len).powf(1.5);
                            let trem = 0.6 + 0.4 * (TAU * 7.0 * t).sin();
                            ((TAU * r0 * t).sin() + 0.5 * (TAU * r0 * 1.5 * t).sin() + 0.3 * (TAU * r0 * 2.0 * t).sin()) * trem * swell * ((len - t) / 0.05).clamp(0.0, 1.0)
                        })
                        .collect();
                    bus.put(at(b, 0.0), &drone, 0.2, 0.0, 0.1, 0.0);
                    bus.put(at(b, 0.0), &riser(&mut rng, len), 0.12, if bi % 4 == 0 { -0.5 } else { 0.5 }, 0.3, 0.0);
                }
                for (k, &m) in arp_notes.iter().take(3).enumerate() {
                    bus.put(at(b, 2.0 + k as f32 * 0.5), &saw_pluck(midi(m), 0.25, 0.3), 0.05, -0.5 + 0.5 * k as f32, 0.3, 0.2);
                }
            }
        }
    }

    // mixdown: pump, hall, echo, fold the tails into one seamless loop, then master
    let bn = n(beat);
    let depth = if stem == Stem::Calm { th.pump } else { 0.0 };
    let len = bus.l.len();
    let (vl, vr) = hall(&bus.verb, th.room, n(3.0));
    let (el, er) = ping_pong(&bus.echo, beat * 0.75, 0.42, n(3.0));
    let wet = th.wet * if stem == Stem::Calm { 1.0 } else { 0.6 };
    let mut l = vec![0.0f32; total];
    let mut r = vec![0.0f32; total];
    for i in 0..len.max(vl.len()).max(el.len()) {
        let duck = if depth > 0.0 { 1.0 - depth * (-((i % bn) as f32 / bn as f32) * 7.0).exp() } else { 1.0 };
        let dry_l = if i < len { bus.l[i] + bus.pl[i] * duck } else { 0.0 };
        let dry_r = if i < len { bus.r[i] + bus.pr[i] * duck } else { 0.0 };
        let wl = vl.get(i).copied().unwrap_or(0.0) * wet + el.get(i).copied().unwrap_or(0.0) * 0.55;
        let wr = vr.get(i).copied().unwrap_or(0.0) * wet + er.get(i).copied().unwrap_or(0.0) * 0.55;
        l[i % total] += dry_l + wl;
        r[i % total] += dry_r + wr;
    }
    highpass(&mut l, 30.0);
    highpass(&mut r, 30.0);
    // a gentle high shelf for air and presence
    for x in [&mut l, &mut r] {
        let mut hi = x.clone();
        highpass(&mut hi, 2200.0);
        highpass(&mut hi, 2200.0);
        for (v, h) in x.iter_mut().zip(&hi) {
            *v += 1.0 * h;
        }
    }
    let peak = match stem {
        Stem::Calm => 0.56,
        Stem::Tension => 0.5,
        Stem::Danger => 0.54,
    };
    let m = l.iter().chain(&r).fold(1e-6f32, |m, v| m.max(v.abs()));
    let drive = 1.1f32;
    let norm = drive.tanh();
    for v in l.iter_mut().chain(r.iter_mut()) {
        *v = (*v / m * drive).tanh() / norm * peak;
    }
    (l, r)
}

/// The chords' accompaniment, per world.
#[allow(clippy::too_many_arguments)]
fn comp(bus: &mut Bus, rng: &mut Rng, th: &Theme, b: usize, at: &dyn Fn(usize, f32) -> f32, arp: &[f32], pad: &[f32], lift: f32, breakdown: bool) {
    let bi = b % 8;
    match th.comp {
        Comp::Harp => {
            // flowing eighths, up and back down the chord, side to side
            let order = [0usize, 1, 2, 3, 4, 3, 2, 1];
            for (e, &k) in order.iter().enumerate() {
                let m = arp[k.min(arp.len() - 1)];
                let s = (b * 8 + e) as u32 ^ th.seed;
                bus.put(at(b, e as f32 / 2.0), &pluck(midi(m), 1.6, 1.6, 0.85, s), 0.13 * lift * sh(rng, 0.15), -0.5 + (e as f32 / 7.0), 0.3, 0.0);
            }
        }
        Comp::Rhodes => {
            // lazy chord stabs: on the one and on the and of two, gently panned
            for (p, g) in [(0.0, 1.0), (1.5, 0.7), (2.5, 0.8)] {
                if breakdown && p > 0.0 {
                    continue;
                }
                let pan = if p == 0.0 { -0.25 } else { 0.25 };
                for &m in pad.iter() {
                    bus.put(at(b, p) + rng.next() * 0.012, &mallet(midi(m + 12.0), 1.6), 0.07 * g * lift * sh(rng, 0.15), pan, 0.4, 0.0);
                }
            }
            // and a soft high arp walking down every other bar
            if bi % 2 == 1 {
                for (k, &m) in arp.iter().rev().take(4).enumerate() {
                    bus.put(at(b, 2.0 + k as f32 * 0.5), &bell(midi(m), 1.2, 3.5), 0.035 * sh(rng, 0.2), 0.5 - 0.3 * k as f32, 0.5, 0.3);
                }
            }
        }
        Comp::SawArp => {
            // a classic sixteenth arpeggio, bouncing between the speakers through the echo
            for s in 0..16 {
                if breakdown && s % 2 == 1 {
                    continue;
                }
                let m = arp[[0usize, 1, 2, 3, 2, 1, 3, 4][s % 8].min(arp.len() - 1)];
                bus.put_pumped(at(b, s as f32 / 4.0), &saw_pluck(midi(m), 0.2, 0.5 + 0.4 * (s % 4 == 0) as u8 as f32), 0.07 * lift * sh(rng, 0.1), if s % 2 == 0 { -0.4 } else { 0.4 }, 0.2);
            }
        }
        Comp::GlassSync => {
            // 3+3+2: crystal plucks on the off-pulse, scattered across the field like shards
            for (k, p) in [0.0f32, 0.75, 1.5, 2.0, 2.75, 3.5].iter().enumerate() {
                let m = arp[(k * 2 + bi) % arp.len()];
                let pan = rng.noise() * 0.8;
                bus.put(at(b, *p), &glass(midi(m), 0.9), 0.1 * lift * sh(rng, 0.2), pan, 0.35, 0.15);
            }
            if bi % 2 == 0 {
                let m = arp[arp.len() - 1] + 12.0;
                bus.put(at(b, 3.75), &bell(midi(m), 1.0, 4.0), 0.03, rng.noise() * 0.9, 0.6, 0.4);
            }
        }
        Comp::MusicBox => {
            // slow falling music box notes, far away in the hall
            for (k, p) in [0.0f32, 1.0, 2.0, 3.0].iter().enumerate() {
                let m = arp[(arp.len() - 1).saturating_sub((k + bi) % arp.len())];
                bus.put(at(b, *p), &celesta(midi(m + 12.0), 2.0), 0.06 * sh(rng, 0.2), if k % 2 == 0 { -0.55 } else { 0.55 }, 0.7, 0.25);
            }
            // and a breathy flute shadow of the chord, held
            if bi % 2 == 0 {
                bus.put(at(b, 0.0), &flute(midi(pad[pad.len() / 2] + 12.0), bar_len(th) * 1.8, b as u32), 0.045, -0.3, 0.6, 0.0);
            }
        }
        Comp::Pulse => {
            // pulsing eighth-note chords, ducking with the kick
            for e in 0..8 {
                if breakdown && e % 2 == 1 {
                    continue;
                }
                for &m in pad.iter().take(3) {
                    bus.put_pumped(at(b, e as f32 / 2.0), &saw_pluck(midi(m + 12.0), 0.26, 0.35), 0.05 * lift * sh(rng, 0.08), if e % 2 == 0 { -0.3 } else { 0.3 }, 0.25);
                }
            }
            // low toms that roll into every fourth bar
            if bi % 4 == 3 {
                for (k, p) in [3.0f32, 3.25, 3.5, 3.75].iter().enumerate() {
                    bus.put(at(b, *p), &log_drum(150.0 - 18.0 * k as f32, 0.4), 0.2, 0.4 - 0.25 * k as f32, 0.3, 0.0);
                }
            }
        }
    }
}

fn sh(r: &mut Rng, k: f32) -> f32 {
    1.0 + (r.next() - 0.5) * k
}

fn bar_len(th: &Theme) -> f32 {
    240.0 / th.bpm
}

/// The calm stem's own drums: gentle, but enough to nod along to.
#[allow(clippy::too_many_arguments)]
fn drums(bus: &mut Bus, rng: &mut Rng, th: &Theme, b: usize, at: &dyn Fn(usize, f32) -> f32, lift: f32, breakdown: bool, _loud: bool) {
    let bi = b % 8;
    let (kicks, snares, hats, open): (&[f32], &[f32], f32, bool) = match th.groove {
        Groove::Pop => (&[0.0, 1.5, 2.0], &[1.0, 3.0], 0.5, true),
        Groove::Lofi => (&[0.0, 1.75, 2.5], &[1.0, 3.0], 0.5, false),
        Groove::Drive => (&[0.0, 1.0, 2.0, 3.0], &[1.0, 3.0], 0.5, true),
        Groove::Glass => (&[0.0, 0.75, 2.0, 2.75], &[1.0, 3.0], 0.25, false),
        Groove::Halftime => (&[0.0, 2.5], &[2.0], 0.5, false),
        Groove::Epic => (&[0.0, 1.0, 2.0, 3.0], &[1.0, 3.0], 0.25, true),
    };
    let soft = matches!(th.groove, Groove::Lofi | Groove::Halftime);
    // each loop opens gently: the first four bars keep only the downbeat and the hats
    let intro = b < 4;
    if !breakdown {
        for &k in kicks.iter().filter(|&&k| !intro || k == 0.0) {
            bus.put(at(b, k), &kick(0.4), if soft { 0.24 } else { 0.3 } * lift, 0.0, 0.0, 0.0);
        }
        for &s in snares.iter().filter(|_| !intro) {
            let x = if th.groove == Groove::Glass { clap(rng, 0.35) } else { snare(rng, 0.35, if soft { 0.0 } else { 0.6 }) };
            bus.put(at(b, s), &x, if soft { 0.14 } else { 0.2 } * lift, 0.05, if th.groove == Groove::Drive { 0.6 } else { 0.25 }, 0.0);
        }
    }
    let mut pos = 0.0f32;
    while pos < 4.0 - 1e-3 {
        let accent = if (pos.fract() - 0.5).abs() < 1e-3 { 1.0 } else { 0.6 };
        let g = (if soft { 0.1 } else { 0.13 }) * accent * (0.85 + 0.3 * rng.next());
        let x = if open && (pos - 3.5).abs() < 1e-3 && bi % 2 == 1 { hat(rng, 0.4, 9.0) } else { hat(rng, 0.08, 55.0) };
        bus.put(at(b, pos) + rng.next() * 0.004, &x, g * if breakdown { 0.7 } else { 1.0 }, if (pos * 2.0).fract() < 1e-3 { 0.35 } else { 0.55 }, 0.05, 0.0);
        pos += hats;
    }
    // a little fill into each new section
    if bi == 7 && !soft {
        for (j, p) in [3.0f32, 3.25, 3.5, 3.75].iter().enumerate() {
            bus.put(at(b, *p), &snare(rng, 0.2, 0.5), 0.07 + 0.03 * j as f32, -0.3 + 0.2 * j as f32, 0.3, 0.0);
        }
    }
    if soft && bi % 2 == 1 {
        // a soft shaker and a rim click keep the lazy songs moving
        for e in 0..8 {
            bus.put(at(b, e as f32 / 2.0), &hat(rng, 0.05, 90.0), 0.03, -0.45, 0.05, 0.0);
        }
        bus.put(at(b, 3.5), &woodblock(0.06), 0.04, 0.4, 0.3, 0.0);
    }
}

/// A stereo stem as 16-bit WAV bytes (dithered), ready for the mixer.
pub fn wav_lr(l: &[f32], r: &[f32]) -> Vec<u8> {
    let frames = l.len().min(r.len());
    let data_len = (frames * 4) as u32;
    let sr = SR as u32;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&sr.to_le_bytes());
    v.extend_from_slice(&(sr * 4).to_le_bytes());
    v.extend_from_slice(&4u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    let mut d = Rng(0x2545f491);
    for i in 0..frames {
        for s in [l[i], r[i]] {
            let dith = (d.next() - d.next()) / 32767.0;
            v.extend_from_slice(&(((s + dith).clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
        }
    }
    v
}

const STEMS: [&str; 3] = ["calm", "tension", "danger"];

/// Write every stem of every world's song as WAV files into `dir` (for tools/render-music.sh).
pub fn render_all(dir: &std::path::Path) {
    std::fs::create_dir_all(dir).expect("music folder");
    let jobs: Vec<_> = (0..6)
        .flat_map(|w| {
            [Stem::Calm, Stem::Tension, Stem::Danger].map(|st| {
                let path = dir.join(format!("{}-{}.wav", w + 1, STEMS[st as usize]));
                std::thread::spawn(move || {
                    let (l, r) = world_stem(w, st);
                    std::fs::write(&path, wav_lr(&l, &r)).expect("write song");
                })
            })
        })
        .collect();
    for j in jobs {
        j.join().expect("music thread");
    }
}

/// The world songs as shipped: made ahead of time with `world_stem`, stored as Ogg Vorbis.
/// On Linux and Mac they're built into the game. On Android they sit once in the APK's assets
/// (the game itself is in there twice, once per kind of processor), and on Windows in a
/// "music" folder beside the game (which also has a twin in "software").
#[cfg(not(any(target_os = "android", target_os = "windows")))]
macro_rules! song {
    ($w:literal) => {
        [
            include_bytes!(concat!("../assets/music/", $w, "-calm.ogg")).as_slice(),
            include_bytes!(concat!("../assets/music/", $w, "-tension.ogg")).as_slice(),
            include_bytes!(concat!("../assets/music/", $w, "-danger.ogg")).as_slice(),
        ]
    };
}
#[cfg(not(any(target_os = "android", target_os = "windows")))]
static SHIPPED: [[&[u8]; 3]; 6] = [song!("1"), song!("2"), song!("3"), song!("4"), song!("5"), song!("6")];

/// Unpack a shipped Ogg stem into (left, right) samples.
/// (A missing or damaged file gives a moment of silence rather than a crash.)
fn decode(ogg: &[u8]) -> (Vec<i16>, Vec<i16>) {
    let quiet = || (vec![0i16; SR as usize], vec![0i16; SR as usize]);
    let Ok(mut rd) = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(ogg)) else {
        eprintln!("music: a song could not be read");
        return quiet();
    };
    let (mut l, mut r) = (vec![], vec![]);
    while let Ok(Some(p)) = rd.read_dec_packet_generic::<Vec<Vec<i16>>>() {
        if p.len() == 2 {
            l.extend_from_slice(&p[0]);
            r.extend_from_slice(&p[1]);
        }
    }
    if l.is_empty() {
        eprintln!("music: a song could not be read");
        return quiet();
    }
    (l, r)
}

fn wav_i16(l: &[i16], r: &[i16]) -> Vec<u8> {
    let frames = l.len().min(r.len());
    let data_len = (frames * 4) as u32;
    let sr = SR as u32;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&sr.to_le_bytes());
    v.extend_from_slice(&(sr * 4).to_le_bytes());
    v.extend_from_slice(&4u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        v.extend_from_slice(&l[i].to_le_bytes());
        v.extend_from_slice(&r[i].to_le_bytes());
    }
    v
}

/// A world's three stems, as shipped (Ogg files).
pub async fn shipped(w: usize) -> [Vec<u8>; 3] {
    #[cfg(not(any(target_os = "android", target_os = "windows")))]
    return SHIPPED[w.min(5)].map(|b| b.to_vec());
    #[cfg(target_os = "windows")]
    {
        let exe = std::env::current_exe().unwrap_or_default();
        let here = exe.parent().map(|d| d.to_path_buf()).unwrap_or_default();
        let dirs = [here.join("music"), here.join("..").join("music")];
        STEMS.map(|s| {
            let name = format!("{}-{s}.ogg", w.min(5) + 1);
            dirs.iter().find_map(|d| std::fs::read(d.join(&name)).ok()).unwrap_or_else(|| {
                eprintln!("music: {name} not found beside the game");
                vec![]
            })
        })
    }
    #[cfg(target_os = "android")]
    {
        let mut v = vec![];
        for s in STEMS {
            v.push(macroquad::file::load_file(&format!("music/{}-{s}.ogg", w.min(5) + 1)).await.unwrap_or_default());
        }
        v.try_into().unwrap()
    }
}

/// All three stems of a world's song as WAV bytes, unpacked on three threads at once.
pub fn world_song_wavs(oggs: [Vec<u8>; 3]) -> [Vec<u8>; 3] {
    let jobs = oggs.map(|ogg| {
        std::thread::spawn(move || {
            let (l, r) = decode(&ogg);
            wav_i16(&l, &r)
        })
    });
    jobs.map(|j| j.join().expect("music thread"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bar_of_every_tune_is_four_beats() {
        for w in 0..6 {
            let th = theme(w);
            for (name, s) in [("a", th.a), ("a2", th.a2), ("b", th.b)] {
                let bars: Vec<&str> = s.split('|').collect();
                assert_eq!(bars.len(), 8, "{} {name}: 8 bars", th.name);
                for (i, bar) in bars.iter().enumerate() {
                    let sum: f32 = bar.split_whitespace().map(|t| t.split_once('/').unwrap().1.parse::<f32>().unwrap()).sum();
                    assert!((sum - 4.0).abs() < 1e-4, "{} {name} bar {}: {sum} beats", th.name, i + 1);
                }
                tune(s);
            }
            for c in th.verse.iter().chain(&th.bridge) {
                chord(c);
            }
        }
    }

    /// The shipped files unpack to exactly one loop each, so the songs repeat without a seam.
    #[test]
    fn shipped_songs_loop_exactly() {
        for w in 0..6 {
            for ogg in SHIPPED[w] {
                let (l, r) = decode(ogg);
                assert_eq!(l.len(), song_len(w), "{}", theme(w).name);
                assert_eq!(r.len(), l.len());
            }
        }
    }

    #[test]
    fn chords_and_notes_read_right() {
        assert_eq!(pitch("A4"), 69.0);
        assert_eq!(pitch("C#5"), 73.0);
        assert_eq!(pitch("Bb3"), 58.0);
        assert_eq!(chord("F#m9"), (6, &[0, 3, 7, 10, 14][..]));
        assert_eq!(chord("Bbmaj7"), (10, &[0, 4, 7, 11][..]));
        assert_eq!(chord("Eb"), (3, &[0, 4, 7][..]));
        assert_eq!(chord("Ab"), (8, &[0, 4, 7][..]));
        assert_eq!(chord("Abmaj7"), (8, &[0, 4, 7, 11][..]));
        assert_eq!(chord("Asus4"), (9, &[0, 5, 7][..]));
        assert_eq!(chord("Am"), (9, &[0, 3, 7][..]));
        assert_eq!(chord("Bm7"), (11, &[0, 3, 7, 10][..]));
    }

    /// Every song is clean: the right length, no clipping, stereo, and each section sounds.
    #[test]
    fn world_songs_are_clean() {
        let jobs: Vec<_> = (0..6).flat_map(|w| [Stem::Calm, Stem::Tension, Stem::Danger].map(|st| std::thread::spawn(move || check(w, st)))).collect();
        for j in jobs {
            j.join().unwrap();
        }
    }

    fn check(w: usize, st: Stem) {
        {
            {
                let (l, r) = world_stem(w, st);
                assert_eq!(l.len(), song_len(w));
                assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() <= 0.6));
                let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
                let side: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a - b) * 0.5).collect();
                let mid: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a + b) * 0.5).collect();
                // width is judged above the bass, which belongs in the middle
                let (mut sh, mut mh) = (side.clone(), mid.clone());
                for _ in 0..2 {
                    highpass(&mut sh, 250.0);
                    highpass(&mut mh, 250.0);
                }
                let width = rms(&sh) / rms(&mh);
                let q = l.len() / 8;
                let quiet = (0..8).map(|k| rms(&mid[k * q..(k + 1) * q])).fold(1.0f32, f32::min);
                eprintln!("{} {:?}: rms {:.3}, width {:.2}, quietest eighth {:.3}", theme(w).name, st as u8, rms(&mid), width, quiet);
                assert!(width > 0.1 && width < 0.9, "{} stereo width {width}", theme(w).name);
                assert!(quiet > 0.02, "{} has a silent stretch", theme(w).name);
                if let Ok(dir) = std::env::var("HB_SONGS") {
                    std::fs::write(format!("{dir}/{}-{}.wav", w + 1, ["calm", "tension", "danger"][st as usize]), wav_lr(&l, &r)).unwrap();
                }
            }
        }
    }
}
