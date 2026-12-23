// Tiny synthesizer: island-style instruments (marimba, soft mallets, warm pads, log drums, shaker),
// a reverb, two looping music tracks and every sound effect. Everything is generated
// in code, so no audio files are shipped.

pub const SR: f32 = 44100.0;
use std::f32::consts::TAU;

pub fn midi(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

pub(crate) struct Rng(pub(crate) u32);
impl Rng {
    pub(crate) fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 & 0xffffff) as f32 / 16777216.0
    }
    pub(crate) fn noise(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
}

pub(crate) fn n(secs: f32) -> usize {
    (secs * SR) as usize
}

fn mix(buf: &mut Vec<f32>, at: usize, src: &[f32], gain: f32) {
    if buf.len() < at + src.len() {
        buf.resize(at + src.len(), 0.0);
    }
    for (i, s) in src.iter().enumerate() {
        buf[at + i] += s * gain;
    }
}

// ---------------------------------------------------------------- instruments
// Sleek sci-fi palette: glassy FM plucks and crystal bells, electronic drums, a reese bass.

/// Glassy FM pluck (the old "marimba" slot): bright metallic attack that melts into a pure tone.
pub fn marimba(f: f32, len: f32) -> Vec<f32> {
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let a = (t / 0.0015).min(1.0);
            let idx = 2.8 * (-t * 16.0).exp() + 0.3;
            let m = (TAU * f * 2.0 * t).sin() * idx;
            let c = (TAU * f * t + m).sin() + 0.5 * (TAU * f * 1.006 * t + m * 0.7).sin();
            let air = 0.18 * (TAU * f * 7.02 * t).sin() * (-t * 70.0).exp();
            a * (c * 0.7 * (-t * 5.0).exp() + air)
        })
        .collect()
}

/// Crystal FM bell: inharmonic shimmer with a long, clean ring.
pub(crate) fn bell(f: f32, len: f32, decay: f32) -> Vec<f32> {
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let a = (t / 0.001).min(1.0);
            let idx = 3.2 * (-t * decay * 1.2).exp();
            let m = (TAU * f * 3.5 * t).sin() * idx;
            let c = (TAU * f * t + m).sin() * (-t * decay * 0.6).exp();
            let hi = if f * 4.2 < SR * 0.45 { 0.2 * (TAU * f * 4.2 * t).sin() * (-t * decay * 2.0).exp() } else { 0.0 };
            a * (c + hi)
        })
        .collect()
}

/// Electronic tom: deep pitch-dive sine with a short FM bite.
pub(crate) fn log_drum(f: f32, len: f32) -> Vec<f32> {
    let mut ph = 0.0;
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let ff = f * (1.0 + 1.4 * (-t * 35.0).exp());
            ph += TAU * ff / SR;
            (ph + 1.5 * (-t * 60.0).exp() * (ph * 1.5).sin()).sin() * (-t * 8.0).exp() * (t / 0.001).min(1.0)
        })
        .collect()
}

/// Punchy modern kick: click transient, fast pitch drop, round sub tail, light saturation.
pub(crate) fn kick(len: f32) -> Vec<f32> {
    let mut ph = 0.0;
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let f = 46.0 + 210.0 * (-t * 38.0).exp();
            ph += TAU * f / SR;
            let click = (TAU * 3200.0 * t).sin() * (-t * 400.0).exp() * 0.35;
            ((ph.sin() * 1.8).tanh() * (-t * 6.0).exp() + click) * (t / 0.0005).min(1.0)
        })
        .collect()
}

/// Crisp hi-hat: noise through a 2-pole high-pass (the old shaker slot).
fn shaker(rng: &mut Rng, len: f32, bright: f32) -> Vec<f32> {
    let fc = 5500.0 + 3000.0 * bright;
    let g = 2.0 * (std::f32::consts::PI * fc / SR).sin();
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let x = rng.noise();
            lo += g * bp;
            let hi = x - lo - 0.7 * bp;
            bp += g * hi;
            hi * 0.6 * (t / 0.0008).min(1.0) * (-t * 60.0).exp()
        })
        .collect()
}

/// Reese bass: two detuned saws through a low-pass, a clean sine sub underneath.
pub(crate) fn bass(f: f32, len: f32) -> Vec<f32> {
    let (mut p1, mut p2) = (0.0f32, 0.5f32);
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let (d1, d2) = (f * 0.995 / SR, f * 1.005 / SR);
            p1 = (p1 + d1).fract();
            p2 = (p2 + d2).fract();
            let saw = (2.0 * p1 - 1.0 - poly_blep(p1, d1)) + (2.0 * p2 - 1.0 - poly_blep(p2, d2));
            let fc = 220.0 + 900.0 * (-t * 7.0).exp();
            let g = 2.0 * (std::f32::consts::PI * fc / SR).sin();
            lo += g * bp;
            let hi = saw * 0.5 - lo - 0.8 * bp;
            bp += g * hi;
            let sub = (TAU * f * t).sin();
            ((lo * 0.8 + sub) * 1.3).tanh() * (t / 0.003).min(1.0) * (-t * 2.4).exp()
        })
        .collect()
}

fn noise_burst(rng: &mut Rng, len: f32, cutoff: f32, decay: f32) -> Vec<f32> {
    let mut lp = 0.0;
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            lp += cutoff * (rng.noise() - lp);
            lp * (-t * decay).exp() * (t / 0.002).min(1.0)
        })
        .collect()
}

fn sweep(f0: f32, f1: f32, len: f32, decay: f32, square: f32) -> Vec<f32> {
    let mut ph = 0.0;
    let total = n(len);
    (0..total)
        .map(|i| {
            let t = i as f32 / SR;
            let k = i as f32 / total as f32;
            let f = f0 * (f1 / f0).powf(k);
            ph += TAU * f / SR;
            // a touch of FM gives sweeps a laser-like sheen
            let s = (ph + 0.6 * (ph * 2.0).sin()).sin();
            (s * (1.0 - square) + s.signum() * square * 0.5) * (-t * decay).exp() * (t / 0.003).min(1.0)
        })
        .collect()
}

// ---------------------------------------------------------------- effects
/// Lush hall reverb (Freeverb topology: pre-delay, 8 damped combs, 4 allpasses), returns
/// the wet signal. `size` 1.0 is a medium room; larger values give a longer, softer hall.
fn reverb(x: &[f32], size: f32, tail: usize) -> Vec<f32> {
    let len = x.len() + tail;
    let sc = SR / 44100.0;
    let pre = (SR * (0.008 + 0.010 * size)) as usize;
    let fb = (0.70 + 0.14 * size).min(0.9);
    let mut out = vec![0.0; len];
    for d in [1116usize, 1188, 1277, 1356, 1422, 1491, 1557, 1617] {
        let d = ((d as f32 * sc * (0.55 + 0.45 * size)) as usize).max(1);
        let mut line = vec![0.0f32; d];
        let mut idx = 0;
        let mut lp = 0.0;
        for i in 0..len {
            let inp = if i >= pre && i - pre < x.len() { x[i - pre] } else { 0.0 };
            let y = line[idx];
            lp += 0.32 * (y - lp); // damping: darker, silkier tail
            line[idx] = inp + lp * fb;
            idx = (idx + 1) % d;
            out[i] += y * 0.125;
        }
    }
    for d in [556usize, 441, 341, 225] {
        let d = ((d as f32 * sc) as usize).max(1);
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
}

/// Remove DC and sub-audible rumble (one-pole high-pass at `fc` Hz).
pub(crate) fn highpass(x: &mut [f32], fc: f32) {
    let a = 1.0 / (1.0 + TAU * fc / SR);
    let (mut px, mut py) = (0.0, 0.0);
    // warm the filter on the tail first, so a looping buffer has no seam click
    for &v in &x[x.len().saturating_sub(n(0.5))..] {
        py = a * (py + v - px);
        px = v;
    }
    for v in x.iter_mut() {
        let y = a * (py + *v - px);
        px = *v;
        py = y;
        *v = y;
    }
}

/// Normalise, then glue with a gentle tape-style soft clip so peaks round off smoothly.
fn master(x: &mut [f32], peak: f32, drive: f32) {
    highpass(x, 28.0);
    let m = x.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6);
    let norm = drive.tanh();
    for v in x.iter_mut() {
        *v = (*v / m * drive).tanh() / norm * peak;
    }
}

fn finish(mut x: Vec<f32>, wet: f32, peak: f32) -> Vec<f32> {
    if wet > 0.0 {
        let r = reverb(&x, 1.0, n(0.6));
        x.resize(r.len(), 0.0);
        for (a, b) in x.iter_mut().zip(r) {
            *a += b * wet;
        }
    }
    master(&mut x, peak, 0.7);
    // fade the very end to avoid clicks
    let len = x.len();
    let fade = n(0.01) as f32;
    for (i, v) in x.iter_mut().enumerate() {
        *v *= ((len - i) as f32 / fade).min(1.0);
    }
    x
}

// ---------------------------------------------------------------- music
// The music is built from three loops of identical length that play together:
// a calm bed, and two tension layers that fade in as a chain nears the black hole.

/// Modern warm pad: five detuned band-limited saws through a resonant low-pass whose
/// cutoff breathes slowly open, plus a pure sub sine underneath for weight.
fn pad(f: f32, len: f32) -> Vec<f32> {
    let total = n(len);
    let det = [-0.011f32, -0.005, 0.0, 0.006, 0.012];
    let mut ph = [0.13f32, 0.71, 0.37, 0.93, 0.52];
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    (0..total)
        .map(|i| {
            let t = i as f32 / SR;
            let a = (t / 1.4).min(1.0) * ((len - t) / 1.2).clamp(0.0, 1.0);
            let mut saw = 0.0;
            for k in 0..5 {
                let dt = f * (1.0 + det[k]) / SR;
                ph[k] = (ph[k] + dt).fract();
                saw += 2.0 * ph[k] - 1.0 - poly_blep(ph[k], dt);
            }
            // state-variable low-pass, cutoff swelling 700 Hz -> ~2 kHz with a slow drift
            let fc = (900.0 + 2600.0 * (t / 2.5).min(1.0) * (0.85 + 0.15 * (TAU * 0.21 * t).sin())).min(SR * 0.2);
            let g = 2.0 * (std::f32::consts::PI * fc / SR).sin();
            lo += g * bp;
            let hi = saw * 0.2 - lo - 0.6 * bp;
            bp += g * hi;
            (lo + 0.35 * (TAU * f * 0.5 * t).sin()) * a * 0.42
        })
        .collect()
}

/// PolyBLEP correction for a saw edge (removes aliasing).
pub(crate) fn poly_blep(p: f32, dt: f32) -> f32 {
    if p < dt {
        let x = p / dt;
        x + x - x * x - 1.0
    } else if p > 1.0 - dt {
        let x = (p - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Soft FM electric-piano key: warm bell-tone attack, smooth sustain.
pub(crate) fn mallet(f: f32, len: f32) -> Vec<f32> {
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let a = (t / 0.003).min(1.0);
            let m = (TAU * f * t).sin() * (1.6 * (-t * 6.0).exp() + 0.2);
            let tine = 0.15 * (TAU * f * 14.0 * t).sin() * (-t * 50.0).exp();
            a * ((TAU * f * t + m).sin() * (-t * 2.4).exp() + if f * 14.0 < SR * 0.45 { tine } else { 0.0 })
        })
        .collect()
}

/// Cinematic sub hit: a huge low boom with a distorted body and a dark noise crack.
pub(crate) fn taiko(len: f32) -> Vec<f32> {
    let mut ph = 0.0;
    let mut r = Rng(77);
    let mut lp = 0.0;
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let f = 42.0 + 110.0 * (-t * 22.0).exp();
            ph += TAU * f / SR;
            lp += 0.12 * (r.noise() - lp);
            ((ph.sin() * 2.2).tanh() * (-t * 3.5).exp() + lp * 1.8 * (-t * 30.0).exp()) * (t / 0.001).min(1.0)
        })
        .collect()
}

/// Digital tick: a tiny FM blip.
pub(crate) fn woodblock(len: f32) -> Vec<f32> {
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            (TAU * 1700.0 * t + 2.0 * (TAU * 2550.0 * t).sin() * (-t * 90.0).exp()).sin() * (-t * 80.0).exp()
        })
        .collect()
}

pub struct Song {
    pub bpm: f32,
    pub chords: [[f32; 3]; 4], // midi notes, 2 bars each
    pub boss: bool,
    pub seed: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Stem {
    Calm,
    Tension,
    Danger,
}

const BARS: usize = 16;

fn loop_len(song: &Song) -> usize {
    n(60.0 / song.bpm * 4.0 * BARS as f32)
}

/// Fold a signal (with tails past the end) into one seamless loop and normalise.
fn seal_loop(sig: Vec<f32>, total: usize, wet: f32, gain: f32) -> Vec<f32> {
    let rv = reverb(&sig, 1.3, n(2.0));
    let mut out = vec![0.0f32; total];
    for i in 0..rv.len().max(sig.len()) {
        let d = if i < sig.len() { sig[i] } else { 0.0 };
        let w = if i < rv.len() { rv[i] } else { 0.0 };
        out[i % total] += d + w * wet;
    }
    master(&mut out, gain * 0.68, 1.0);
    out
}

pub fn compose_stem(song: &Song, stem: Stem) -> Vec<f32> {
    let mut rng = Rng(song.seed ^ stem as u32 * 7919);
    let beat = 60.0 / song.bpm;
    let bar = beat * 4.0;
    let total = loop_len(song);
    let mut sig = vec![0.0f32; total];
    for b in 0..BARS {
        let chord = song.chords[(b / 2) % 4];
        let t0 = b as f32 * bar;
        match stem {
            Stem::Calm => {
                // pad holds each chord for two bars
                if b % 2 == 0 {
                    for &m in &chord {
                        mix(&mut sig, n(t0), &pad(midi(m), bar * 2.0 + 0.8), 0.16);
                    }
                }
                // gentle mallet melody, mostly quarter notes, low and round
                let mut k = 0.0;
                while k < 4.0 {
                    let step = if rng.next() < 0.3 { 0.5 } else { 1.0 };
                    if rng.next() < 0.8 {
                        let note = chord[(rng.next() * 3.0) as usize] + if rng.next() < 0.4 { 12.0 } else { 0.0 };
                        let vel = if k == 0.0 { 0.32 } else { 0.22 };
                        mix(&mut sig, n(t0 + k * beat), &mallet(midi(note + 12.0 - if song.boss { 12.0 } else { 0.0 }), 1.4), vel);
                    }
                    k += step;
                }
                // shimmering eighth-note arpeggio of glass plucks, rising through the chord
                for e in 0..8 {
                    let note = chord[e % 3] + 12.0 * ((e / 3) % 2) as f32 + 12.0;
                    mix(&mut sig, n(t0 + e as f32 * beat / 2.0), &marimba(midi(note), 0.5), if e % 2 == 0 { 0.09 } else { 0.06 });
                }
                // soft round bass on the downbeat
                mix(&mut sig, n(t0), &bass(midi(chord[0] - 24.0), 1.8), 0.35);
                // light shaker on the off-beats
                for q in 0..4 {
                    mix(&mut sig, n(t0 + (q as f32 + 0.5) * beat), &shaker(&mut rng, 0.07, 0.9), 0.05);
                }
                if song.boss {
                    for q in [0.0, 1.0, 2.0, 2.5, 3.0] {
                        mix(&mut sig, n(t0 + q * beat), &taiko(0.6), 0.35);
                    }
                }
            }
            Stem::Tension => {
                // pulsing eighth-note bass ostinato and soft hand drums
                for e in 0..8 {
                    let m = chord[0] - 24.0 + if e % 4 == 3 { 7.0 } else { 0.0 };
                    let mut x = bass(midi(m), 0.3);
                    for (i, v) in x.iter_mut().enumerate() {
                        *v *= (-(i as f32) / SR * 8.0).exp();
                    }
                    mix(&mut sig, n(t0 + e as f32 * beat / 2.0), &x, if e % 2 == 0 { 0.5 } else { 0.32 });
                }
                for &(p, f) in &[(0.0, 110.0), (1.5, 147.0), (2.0, 110.0), (3.5, 131.0)] {
                    mix(&mut sig, n(t0 + p * beat), &log_drum(f, 0.4), 0.28);
                }
                for q in 0..16 {
                    mix(&mut sig, n(t0 + q as f32 * beat / 4.0), &shaker(&mut rng, 0.05, 0.9), if q % 2 == 1 { 0.05 } else { 0.03 });
                }
            }
            Stem::Danger => {
                // deep drums, a low trembling drone that swells each phrase, ticking woodblock
                for q in [0.0, 0.75, 1.5, 2.0, 3.0, 3.5] {
                    mix(&mut sig, n(t0 + q * beat), &taiko(0.7), 0.5);
                }
                for e in 0..8 {
                    mix(&mut sig, n(t0 + e as f32 * beat / 2.0), &woodblock(0.08), 0.07);
                }
                if b % 2 == 0 {
                    let len = bar * 2.0;
                    let root = midi(chord[0] - 24.0);
                    let drone: Vec<f32> = (0..n(len))
                        .map(|i| {
                            let t = i as f32 / SR;
                            let swell = (t / len).powf(1.5);
                            let trem = 0.6 + 0.4 * (TAU * 7.0 * t).sin();
                            ((TAU * root * t).sin() + 0.5 * (TAU * root * 1.5 * t).sin() + 0.3 * (TAU * root * 2.0 * t).sin()) * trem * swell * ((len - t) / 0.05).clamp(0.0, 1.0)
                        })
                        .collect();
                    mix(&mut sig, n(t0), &drone, 0.2);
                }
            }
        }
    }
    // modern pulse: duck the tension bed on every beat and lay a soft sub kick under it
    if stem == Stem::Tension {
        let bn = n(beat);
        for (i, v) in sig.iter_mut().enumerate() {
            let p = (i % bn) as f32 / bn as f32;
            *v *= 1.0 - 0.45 * (-p * 9.0).exp();
        }
        for q in 0..BARS * 4 {
            mix(&mut sig, n(q as f32 * beat), &kick(0.35), 0.42);
        }
    }
    // cinematic lift: a filtered noise riser into every phrase
    if stem == Stem::Danger {
        let len = bar * 2.0;
        for b in (0..BARS).step_by(2) {
            let mut lp = 0.0;
            let mut bp = 0.0;
            let rise: Vec<f32> = (0..n(len))
                .map(|i| {
                    let t = i as f32 / SR;
                    let k = t / len;
                    let g = 2.0 * (std::f32::consts::PI * (300.0 + 4500.0 * k * k) / SR).sin();
                    lp += g * bp;
                    let hi = rng.noise() - lp - 0.5 * bp;
                    bp += g * hi;
                    bp * k.powf(2.2) * ((len - t) / 0.03).clamp(0.0, 1.0)
                })
                .collect();
            mix(&mut sig, n(b as f32 * bar), &rise, 0.06);
        }
    }
    let (wet, gain) = match stem {
        Stem::Calm => (0.55, 0.8),
        Stem::Tension => (0.25, 0.75),
        Stem::Danger => (0.2, 0.8),
    };
    seal_loop(sig, total, wet, gain)
}

pub fn boss_song() -> Song {
    // D minor, steadier and darker: Dm - Bb - C - A
    Song { bpm: 104.0, chords: [[50.0, 53.0, 57.0], [46.0, 50.0, 53.0], [48.0, 52.0, 55.0], [45.0, 49.0, 52.0]], boss: true, seed: 0x7654321 }
}


// ---------------------------------------------------------------- sci-fi sfx building blocks

/// Noise through a resonant band-pass whose centre glides f0 -> f1 (whooshes, air, jets).
fn whoosh(r: &mut Rng, len: f32, f0: f32, f1: f32, res: f32) -> Vec<f32> {
    let total = n(len);
    let (mut lo, mut bp) = (0.0f32, 0.0f32);
    (0..total)
        .map(|i| {
            let k = i as f32 / total as f32;
            let fc = (f0 * (f1 / f0).powf(k)).min(SR * 0.2);
            let g = 2.0 * (std::f32::consts::PI * fc / SR).sin();
            lo += g * bp;
            let hi = r.noise() - lo - res * bp;
            bp += g * hi;
            bp * (k * 12.0).min(1.0) * (1.0 - k).powf(1.2)
        })
        .collect()
}

/// Deep sub impact: a sine diving f0 -> f1, saturated for weight.
fn sub_drop(f0: f32, f1: f32, len: f32, decay: f32) -> Vec<f32> {
    let mut ph = 0.0;
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            let f = f1 + (f0 - f1) * (-t * 14.0).exp();
            ph += TAU * f / SR;
            (ph.sin() * 1.6).tanh() * (-t * decay).exp() * (t / 0.001).min(1.0)
        })
        .collect()
}

/// FM zap: a carrier glide with a bright modulator, the classic energy-weapon timbre.
fn fm_zap(f0: f32, f1: f32, len: f32, ratio: f32, index: f32, decay: f32) -> Vec<f32> {
    let total = n(len);
    let (mut pc, mut pm) = (0.0f32, 0.0f32);
    (0..total)
        .map(|i| {
            let t = i as f32 / SR;
            let k = i as f32 / total as f32;
            let f = f0 * (f1 / f0).powf(k);
            pc += TAU * f / SR;
            pm += TAU * f * ratio / SR;
            (pc + index * (1.0 - k * 0.7) * pm.sin()).sin() * (-t * decay).exp() * (t / 0.001).min(1.0)
        })
        .collect()
}

/// Time-reverse a sound (a swell that sucks in towards a hit).
fn reversed(mut x: Vec<f32>) -> Vec<f32> {
    x.reverse();
    x
}

// ---------------------------------------------------------------- sound effects
/// Launch: a tight FM "pew" with an air burst and a little sub kick behind it.
pub fn sfx_shoot() -> Vec<f32> {
    let mut r = Rng(11);
    let mut x = fm_zap(1500.0, 380.0, 0.16, 1.5, 2.2, 16.0);
    mix(&mut x, 0, &whoosh(&mut r, 0.12, 6000.0, 1500.0, 0.6), 0.35);
    mix(&mut x, 0, &sub_drop(180.0, 60.0, 0.12, 30.0), 0.45);
    finish(x, 0.18, 0.6)
}

/// Sample rate used for the marble click, high enough to keep the glassy "tink".
pub const SR_HI: f32 = 44100.0;

/// One glass-on-glass contact: a sub-millisecond pressure pulse that rings the
/// marbles' high, quickly-damped modes.
fn glass_tick(buf: &mut [f32], at: usize, amp: f32, modes: &[(f32, f32, f32)], r: &mut Rng) {
    // contact pulse: ~0.15 ms half-sine (the hard "tick")
    let pulse = (0.00015 * SR_HI) as usize + 2;
    for i in 0..pulse {
        if at + i < buf.len() {
            buf[at + i] += amp * 0.9 * (std::f32::consts::PI * i as f32 / pulse as f32).sin();
        }
    }
    // ringing of the glass (each mode: frequency, level, decay time)
    for &(f, g, tau) in modes {
        let f = f * (1.0 + (r.next() - 0.5) * 0.04);
        let ph0 = r.next() * TAU;
        let len = (tau * 6.0 * SR_HI) as usize;
        for i in 0..len {
            let j = at + i;
            if j >= buf.len() {
                break;
            }
            let t = i as f32 / SR_HI;
            buf[j] += amp * g * (TAU * f * t + ph0).sin() * (-t / tau).exp();
        }
    }
    // a whisper of grit from the surfaces
    for i in 0..(0.002 * SR_HI) as usize {
        if at + i < buf.len() {
            buf[at + i] += amp * 0.12 * r.noise() * (-(i as f32) / (0.0004 * SR_HI)).exp();
        }
    }
}

/// Energy-orb contact at 44.1 kHz: a crisp glassy tick plus a tiny FM "ping" of force-field
/// energy and a soft low tap, rippling down the chain like a Newton's cradle. `variant`
/// changes the orb "size" and the follow-up knocks so repeated hits never sound identical.
pub fn sfx_marble_click(variant: u32) -> Vec<f32> {
    let mut r = Rng(0x9e3779b9 ^ (variant.wrapping_mul(2654435761) | 1));
    let base = 2600.0 + r.next() * 900.0;
    let modes = [(base, 1.0, 0.008), (base * 1.57, 0.55, 0.006), (base * 2.29, 0.35, 0.004), (base * 3.11, 0.2, 0.003)];
    let mut x = vec![0.0f32; (0.12 * SR_HI) as usize];
    let ping = |x: &mut Vec<f32>, at: usize, amp: f32, f: f32| {
        // FM blip with a small downward chirp: the "energy" in each contact
        let (mut pc, mut pm) = (0.0f32, 0.0f32);
        for i in 0..(0.05 * SR_HI) as usize {
            let j = at + i;
            if j >= x.len() {
                break;
            }
            let t = i as f32 / SR_HI;
            let ff = f * (1.0 + 0.25 * (-t * 120.0).exp());
            pc += TAU * ff / SR_HI;
            pm += TAU * ff * 1.5 / SR_HI;
            x[j] += amp * (pc + 1.8 * (-t * 90.0).exp() * pm.sin()).sin() * (-t * 75.0).exp() * (t / 0.0003).min(1.0);
        }
        // soft low tap gives each hit some body
        let mut ph = 0.0;
        for i in 0..(0.03 * SR_HI) as usize {
            let j = at + i;
            if j >= x.len() {
                break;
            }
            let t = i as f32 / SR_HI;
            ph += TAU * (160.0 + 260.0 * (-t * 90.0).exp()) / SR_HI;
            x[j] += amp * 0.35 * ph.sin() * (-t * 80.0).exp();
        }
    };
    let f = base * 0.5;
    glass_tick(&mut x, 0, 0.7, &modes, &mut r);
    ping(&mut x, 0, 0.8, f);
    let t1 = 0.006 + r.next() * 0.006;
    let a1 = 0.38 + r.next() * 0.12;
    glass_tick(&mut x, (t1 * SR_HI) as usize, a1 * 0.7, &modes, &mut r);
    ping(&mut x, (t1 * SR_HI) as usize, a1 * 0.8, f * 1.06);
    let t2 = t1 + 0.008 + r.next() * 0.01;
    let a2 = 0.14 + r.next() * 0.08;
    glass_tick(&mut x, (t2 * SR_HI) as usize, a2 * 0.7, &modes, &mut r);
    ping(&mut x, (t2 * SR_HI) as usize, a2 * 0.8, f * 1.12);
    // short metallic chamber so it sits inside the ship, not in a void
    let mut out = x.clone();
    for (d, g) in [(0.0023, 0.12), (0.0047, 0.08), (0.0071, 0.06), (0.0113, 0.04)] {
        let ds = (d * SR_HI) as usize;
        for i in ds..out.len() {
            out[i] += x[i - ds] * g;
        }
    }
    let m = out.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6);
    let len = out.len();
    out.iter().enumerate().map(|(i, v)| v / m * 0.75 * ((len - i) as f32 / 300.0).min(1.0)).collect()
}

/// Match pop: a crystal shatter. A bright FM chime pair, a sparkle of shards and a soft
/// sub thump; `step` raises the pitch for chain reactions.
pub fn sfx_pop(step: usize) -> Vec<f32> {
    let mut r = Rng(13 + step as u32);
    let base = [76.0, 79.0, 81.0, 84.0, 88.0][step.min(4)];
    let mut x = bell(midi(base), 0.6, 6.0);
    mix(&mut x, 0, &bell(midi(base + 7.0), 0.5, 8.0), 0.5);
    mix(&mut x, 0, &marimba(midi(base + 12.0), 0.3), 0.3);
    mix(&mut x, 0, &whoosh(&mut r, 0.09, 9000.0, 4000.0, 0.4), 0.45);
    for k in 0..4 {
        let at = n(0.015 + k as f32 * 0.022 + r.next() * 0.01);
        mix(&mut x, at, &bell(midi(base + 19.0 + (r.next() * 5.0).floor()), 0.15, 30.0), 0.12);
    }
    mix(&mut x, 0, &sub_drop(160.0, 70.0, 0.15, 25.0), 0.3);
    finish(x, 0.35, 0.6)
}

/// Chain reactions: a bright crystal tone played over the burst, one step higher on a
/// rising scale for every link (2nd link, 3rd, ...), so a domino run climbs as it goes.
pub fn sfx_chain_tone(step: usize) -> Vec<f32> {
    const SCALE: [f32; 10] = [0.0, 2.0, 4.0, 7.0, 9.0, 12.0, 14.0, 16.0, 19.0, 21.0];
    let k = step.min(SCALE.len() - 1);
    let f = midi(74.0 + SCALE[k]);
    // a quick upward glide into the note, then the ringing note, its fifth and octave
    let mut x = fm_zap(f * 0.5, f, 0.07, 1.0, 0.6, 25.0);
    for v in x.iter_mut() {
        *v *= 0.35;
    }
    mix(&mut x, n(0.02), &bell(f, 0.8, 4.5 - 0.15 * k as f32), 0.75);
    mix(&mut x, n(0.02), &bell(f * 1.5, 0.55, 7.0), 0.22);
    mix(&mut x, n(0.02), &bell(f * 2.0, 0.45, 9.0), 0.28 + 0.03 * k as f32);
    finish(x, 0.32 + 0.02 * k as f32, 0.5)
}

/// Asteroid burst: a quick suck-in, a heavy sub impact, a crunching plasma blast, then a
/// spray of metallic debris pinging away. `step` (chain reactions) makes it bigger and brighter.
pub fn sfx_rock_pop(step: usize) -> Vec<f32> {
    let mut r = Rng(71 + step as u32 * 7);
    let k = step.min(4) as f32;
    let pre = n(0.03);
    let mut x = reversed(whoosh(&mut r, 0.03, 900.0, 5000.0, 0.4));
    for v in x.iter_mut() {
        *v *= 0.4;
    }
    mix(&mut x, pre, &sub_drop(200.0 + 10.0 * k, 55.0 + 6.0 * k, 0.45, 10.0), 0.9);
    mix(&mut x, pre, &whoosh(&mut r, 0.28, 3500.0 + 400.0 * k, 400.0, 0.25), 1.4);
    mix(&mut x, pre, &noise_burst(&mut r, 0.2, 0.32 + 0.04 * k, 16.0), 0.6);
    // debris: tiny FM pings scattering over the first third of a second
    let grains = 16 + 3 * step.min(4);
    for _ in 0..grains {
        let at = r.next().powf(1.6) * 0.32;
        let amp = (0.4 - at * 1.0).max(0.05) * (0.5 + r.next() * 0.5);
        let f = 1800.0 + r.next() * 3200.0 + 300.0 * k;
        mix(&mut x, pre + n(at), &fm_zap(f, f * 0.8, 0.025, 1.41, 1.5, 140.0), amp);
    }
    finish(x, 0.25, 0.75)
}

/// Asteroid against asteroid: a heavy armoured-plate clunk, an FM metal ring and a little grit.
pub fn sfx_rock_click(variant: u32) -> Vec<f32> {
    let mut r = Rng(0x51ed27 ^ (variant.wrapping_mul(2654435761) | 1));
    let base = 520.0 + r.next() * 300.0;
    let modes = [(base, 1.0, 0.004), (base * 1.83, 0.6, 0.003), (base * 2.94, 0.38, 0.0022)];
    let mut x = vec![0.0f32; (0.1 * SR_HI) as usize];
    let clunk = |x: &mut Vec<f32>, at: usize, amp: f32, f: f32| {
        let (mut pc, mut pm, mut ps) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..(0.06 * SR_HI) as usize {
            let j = at + i;
            if j >= x.len() {
                break;
            }
            let t = i as f32 / SR_HI;
            pc += TAU * f / SR_HI;
            pm += TAU * f * 1.41 / SR_HI;
            ps += TAU * (90.0 + 200.0 * (-t * 70.0).exp()) / SR_HI;
            let metal = (pc + 2.5 * (-t * 60.0).exp() * pm.sin()).sin() * (-t * 55.0).exp();
            let body = (ps.sin() * 1.5).tanh() * (-t * 45.0).exp();
            x[j] += amp * (0.55 * metal + 0.7 * body) * (t / 0.0003).min(1.0);
        }
    };
    glass_tick(&mut x, 0, 0.5, &modes, &mut r);
    clunk(&mut x, 0, 1.0, base);
    let t1 = 0.007 + r.next() * 0.006;
    let a1 = 0.3 + r.next() * 0.1;
    glass_tick(&mut x, (t1 * SR_HI) as usize, a1 * 0.5, &modes, &mut r);
    clunk(&mut x, (t1 * SR_HI) as usize, a1, base * 1.05);
    // grit: rough noise scraping for a few milliseconds
    let mut lp = 0.0;
    for i in 0..(0.018 * SR_HI) as usize {
        let t = i as f32 / SR_HI;
        lp += 0.45 * (r.noise() - lp);
        x[i] += lp * 0.4 * (-t * 220.0).exp();
    }
    let m = x.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6);
    let len = x.len();
    x.iter().enumerate().map(|(i, v)| v / m * 0.75 * ((len - i) as f32 / 300.0).min(1.0)).collect()
}

pub fn sfx_combo() -> Vec<f32> {
    let mut r = Rng(19);
    let mut x = vec![];
    for (k, m) in [81.0, 84.0, 88.0, 93.0].iter().enumerate() {
        mix(&mut x, n(k as f32 * 0.055), &marimba(midi(*m), 0.5), 0.45);
        mix(&mut x, n(k as f32 * 0.055), &bell(midi(*m + 12.0), 0.4, 10.0), 0.15);
    }
    mix(&mut x, 0, &reversed(whoosh(&mut r, 0.22, 1500.0, 7000.0, 0.5)), 0.2);
    finish(x, 0.35, 0.6)
}

/// Swapping the two marbles in the cannon: a smooth, airy swoosh that passes by like a
/// Doppler fly-past (filtered air sweeping up and back down), with two soft glass tones
/// crossing as the marbles trade places and a gentle, low "seat" as they lock in.
pub fn sfx_swap() -> Vec<f32> {
    let mut r = Rng(20);
    let len = 0.28;
    let total = n(len);
    // the air: noise through a gentle band-pass whose centre rises and falls
    let air = |r: &mut Rng, lo_f: f32, hi_f: f32, peak_at: f32, q: f32| -> Vec<f32> {
        let (mut lo, mut bp) = (0.0f32, 0.0f32);
        (0..total)
            .map(|i| {
                let k = i as f32 / total as f32;
                // a bell that rises fast and falls away slowly
                let env = if k < peak_at { (k / peak_at).powf(0.8) } else { ((1.0 - k) / (1.0 - peak_at)).powf(1.8) };
                let env = env * env * (3.0 - 2.0 * env);
                let fc = lo_f * (hi_f / lo_f).powf(env);
                let g = 2.0 * (std::f32::consts::PI * fc / SR).sin();
                lo += g * bp;
                let hi = r.noise() - lo - q * bp;
                bp += g * hi;
                bp * env
            })
            .collect()
    };
    let mut x = air(&mut r, 420.0, 2400.0, 0.2, 0.55);
    mix(&mut x, 0, &air(&mut r, 1100.0, 4600.0, 0.23, 0.9), 0.28);
    // two soft tones a fifth apart crossing as the marbles change places
    for &(f0, f1, g) in &[(660.0f32, 990.0f32, 0.10f32), (990.0, 660.0, 0.08)] {
        let mut ph = 0.0f32;
        let tone: Vec<f32> = (0..total)
            .map(|i| {
                let k = i as f32 / total as f32;
                let f = f0 * (f1 / f0).powf(k * k * (3.0 - 2.0 * k));
                ph += TAU * f / SR;
                let w = (std::f32::consts::PI * k).sin().powf(2.0);
                (ph.sin() + 0.18 * (2.0 * ph).sin()) * w
            })
            .collect();
        mix(&mut x, 0, &tone, g);
    }
    // the marbles seat in the breech: a soft low thump and a tiny glassy tick
    mix(&mut x, n(0.14), &sub_drop(190.0, 95.0, 0.09, 40.0), 0.22);
    mix(&mut x, n(0.14), &fm_zap(3100.0, 2900.0, 0.03, 1.5, 0.6, 120.0), 0.05);
    finish(x, 0.22, 0.42)
}

/// UI click: a crisp, tiny digital tick with a soft body.
pub fn sfx_click() -> Vec<f32> {
    let mut r = Rng(14);
    let mut x = fm_zap(2200.0, 1800.0, 0.04, 1.5, 1.0, 90.0);
    mix(&mut x, 0, &sub_drop(400.0, 200.0, 0.05, 60.0), 0.5);
    mix(&mut x, 0, &shaker(&mut r, 0.02, 1.0), 0.3);
    finish(x, 0.1, 0.45)
}

pub fn sfx_power() -> Vec<f32> {
    let mut r = Rng(21);
    let mut x = vec![];
    mix(&mut x, 0, &reversed(whoosh(&mut r, 0.25, 800.0, 6000.0, 0.4)), 0.25);
    for (k, m) in [88.0, 91.0, 93.0, 96.0, 100.0].iter().enumerate() {
        mix(&mut x, n(0.18 + k as f32 * 0.045), &bell(midi(*m), 0.6, 6.0), 0.45);
    }
    mix(&mut x, n(0.18), &sub_drop(200.0, 55.0, 0.4, 8.0), 0.35);
    finish(x, 0.45, 0.6)
}

/// A power-up marble comes out onto the board: a quick rising whoosh, a bright
/// "ding-DING!" a fifth apart (the classic "look here" call), then a sparkling
/// shimmer that twinkles away, so the ear knows something good just appeared.
pub fn sfx_power_in() -> Vec<f32> {
    let mut r = Rng(31);
    let mut x = vec![];
    // the whoosh: an airy noise swell under a rising tone
    let air = noise_burst(&mut r, 0.22, 0.35, 6.0);
    let rise: Vec<f32> = air.iter().enumerate().map(|(i, v)| v * (i as f32 / air.len() as f32).powf(1.5)).collect();
    mix(&mut x, 0, &rise, 0.35);
    mix(&mut x, 0, &sweep(420.0, 1900.0, 0.2, 2.0, 0.1), 0.18);
    // ding-DING: two bells a fifth apart, the second louder, each doubled an octave up
    for (k, (m, g)) in [(88.0, 0.55), (95.0, 0.8)].iter().enumerate() {
        let at = n(0.16 + k as f32 * 0.11);
        mix(&mut x, at, &bell(midi(*m), 0.9, 4.5), *g);
        mix(&mut x, at, &bell(midi(*m + 12.0), 0.5, 9.0), g * 0.35);
        mix(&mut x, at, &marimba(midi(*m - 12.0), 0.4), g * 0.4);
    }
    // the shimmer: quick twinkles up the scale, fading
    let notes = [100.0, 103.0, 107.0, 105.0, 108.0, 112.0, 110.0, 115.0];
    for (k, m) in notes.iter().enumerate() {
        let at = n(0.33 + k as f32 * 0.045);
        mix(&mut x, at, &bell(midi(*m), 0.35, 14.0), 0.22 * (1.0 - k as f32 / notes.len() as f32 * 0.7));
    }
    finish(x, 0.45, 0.7)
}

/// A struck coin's ring: the inharmonic partials of a thin metal disc.
fn coin_ring(f: f32, len: f32, decay: f32) -> Vec<f32> {
    let parts = [(1.0, 1.0), (2.32, 0.6), (4.25, 0.35), (6.63, 0.2)];
    (0..n(len))
        .map(|i| {
            let t = i as f32 / SR;
            // (overtones past what the sample rate can carry would alias, so they're left out)
            parts.iter().filter(|(m, _)| f * m < SR * 0.45).map(|(m, g)| g * (TAU * f * m * t).sin() * (-t * decay * m.sqrt()).exp()).sum::<f32>() * (t / 0.0005).min(1.0)
        })
        .collect()
}

/// A gold coin appears: the thumb flick that sends it up ("ting!"), the shimmering
/// flutter as it spins in the air, and the soft clink as it's caught.
pub fn sfx_coin_in() -> Vec<f32> {
    let mut r = Rng(47);
    let mut x = vec![];
    // the flick: a click of nail on metal and a bright ping
    mix(&mut x, 0, &noise_burst(&mut r, 0.015, 0.8, 300.0), 0.5);
    mix(&mut x, 0, &coin_ring(2350.0, 0.6, 7.0), 0.7);
    // spinning: the ring flutters faster and faster as it tumbles, with a faint whirr
    let spin = coin_ring(2350.0 * 1.02, 0.55, 2.5);
    let mut ph = 0.0f32;
    let flutter: Vec<f32> = spin
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let t = i as f32 / SR;
            ph += TAU * (11.0 + 26.0 * t) / SR;
            v * (0.5 + 0.5 * ph.sin()).powf(2.0) * (1.0 - t / 0.55).max(0.0)
        })
        .collect();
    mix(&mut x, n(0.03), &flutter, 0.45);
    // the catch: two quick, softer clinks
    mix(&mut x, n(0.56), &coin_ring(1980.0, 0.3, 14.0), 0.35);
    mix(&mut x, n(0.6), &coin_ring(2600.0, 0.25, 18.0), 0.22);
    finish(x, 0.25, 0.65)
}

/// Weapon armed: a charging FM rise into a heavy "lock" hit and a bright chord.
pub fn sfx_weapon() -> Vec<f32> {
    let mut r = Rng(22);
    let mut x = fm_zap(200.0, 1600.0, 0.3, 3.0, 2.5, 2.0);
    mix(&mut x, 0, &reversed(whoosh(&mut r, 0.3, 600.0, 5000.0, 0.3)), 0.3);
    let at = n(0.28);
    mix(&mut x, at, &sub_drop(220.0, 50.0, 0.5, 6.0), 0.6);
    mix(&mut x, at, &shaker(&mut r, 0.06, 0.6), 0.35);
    for (k, m) in [69.0, 76.0, 81.0, 88.0].iter().enumerate() {
        mix(&mut x, at + n(k as f32 * 0.03), &bell(midi(*m), 0.8, 4.0), 0.35);
    }
    finish(x, 0.4, 0.68)
}

/// Plasma bolt: a roaring band-passed jet sweeping down over a growling FM core.
pub fn sfx_fireball() -> Vec<f32> {
    let mut r = Rng(15);
    let mut x = whoosh(&mut r, 0.6, 4000.0, 400.0, 0.25);
    for v in x.iter_mut() {
        *v *= 2.2;
    }
    mix(&mut x, 0, &fm_zap(160.0, 55.0, 0.55, 1.41, 3.0, 4.0), 0.45);
    mix(&mut x, 0, &sub_drop(120.0, 45.0, 0.4, 6.0), 0.4);
    finish(x, 0.3, 0.72)
}

/// Goo splat: a wet, squelchy filtered slap and a few bubbly droplet blips.
pub fn sfx_splat() -> Vec<f32> {
    let mut r = Rng(29);
    let mut x = whoosh(&mut r, 0.2, 2200.0, 300.0, 0.2);
    for v in x.iter_mut() {
        *v *= 2.0;
    }
    mix(&mut x, 0, &sub_drop(160.0, 70.0, 0.2, 18.0), 0.6);
    for (k, f) in [(0.05f32, 900.0f32), (0.09, 1300.0), (0.14, 800.0), (0.2, 1500.0)] {
        mix(&mut x, n(k), &fm_zap(f * 0.6, f * 1.3, 0.05, 1.0, 1.5, 45.0), 0.18);
    }
    finish(x, 0.2, 0.7)
}

/// Missile volley: a launch thump, then a rising rocket jet that streaks away.
pub fn sfx_missile() -> Vec<f32> {
    let mut r = Rng(23);
    let mut x = whoosh(&mut r, 0.9, 500.0, 5000.0, 0.3);
    for v in x.iter_mut() {
        *v *= 2.0;
    }
    mix(&mut x, 0, &kick(0.3), 0.9);
    mix(&mut x, 0, &fm_zap(90.0, 300.0, 0.7, 2.01, 1.5, 3.0), 0.3);
    finish(x, 0.3, 0.75)
}

/// Electric zap: crackling arcs over a buzzing, wobbling FM discharge.
pub fn sfx_zap() -> Vec<f32> {
    let mut r = Rng(16);
    let total = n(0.55);
    let (mut pc, mut pm) = (0.0f32, 0.0f32);
    let x: Vec<f32> = (0..total)
        .map(|i| {
            let t = i as f32 / SR;
            let f = 120.0 * (1.0 + 0.3 * (TAU * 23.0 * t).sin());
            pc += TAU * f / SR;
            pm += TAU * f * 7.3 / SR;
            let buzz = (pc + 4.0 * pm.sin()).sin() * 0.5;
            let crack = if r.next() < 0.03 { r.noise() * 1.5 } else { 0.0 };
            (buzz + crack) * (-t * 5.0).exp() * (t / 0.002).min(1.0)
        })
        .collect();
    finish(x, 0.3, 0.68)
}

pub fn sfx_laser() -> Vec<f32> {
    let x = fm_zap(2400.0, 600.0, 0.12, 0.5, 3.0, 16.0);
    finish(x, 0.18, 0.4)
}

/// Explosion: a reversed suck-in, a massive sub hit, a cracking blast and a long rumble.
pub fn sfx_boom() -> Vec<f32> {
    let mut r = Rng(17);
    let pre = n(0.06);
    let mut x = reversed(whoosh(&mut r, 0.06, 800.0, 4000.0, 0.4));
    mix(&mut x, pre, &sub_drop(160.0, 38.0, 1.2, 3.2), 1.0);
    mix(&mut x, pre, &whoosh(&mut r, 0.35, 5000.0, 600.0, 0.3), 0.8);
    mix(&mut x, pre, &noise_burst(&mut r, 1.3, 0.05, 3.0), 0.9);
    finish(x, 0.4, 0.85)
}

/// The boss is struck: a heavy metallic FM clang over a sub thud.
pub fn sfx_boss_hit() -> Vec<f32> {
    let mut r = Rng(24);
    let mut x = fm_zap(180.0, 150.0, 0.9, 1.41, 4.0, 4.0);
    mix(&mut x, 0, &bell(midi(57.0), 0.8, 4.0), 0.4);
    mix(&mut x, 0, &sub_drop(140.0, 50.0, 0.5, 8.0), 0.8);
    mix(&mut x, 0, &whoosh(&mut r, 0.1, 6000.0, 2000.0, 0.5), 0.3);
    finish(x, 0.35, 0.65)
}

pub fn sfx_boss_die() -> Vec<f32> {
    let mut r = Rng(25);
    let mut x = sfx_boom();
    mix(&mut x, n(0.1), &whoosh(&mut r, 1.6, 300.0, 6000.0, 0.3), 0.3);
    for (k, m) in [57.0, 64.0, 69.0, 72.0, 76.0, 81.0].iter().enumerate() {
        mix(&mut x, n(0.4 + k as f32 * 0.09), &bell(midi(*m), 1.4, 2.5), 0.35);
    }
    for m in [57.0, 64.0, 69.0] {
        mix(&mut x, n(0.4), &pad(midi(m), 2.0), 0.35);
    }
    finish(x, 0.45, 0.85)
}

pub fn sfx_orb() -> Vec<f32> {
    let mut r = Rng(26);
    let mut x = fm_zap(180.0, 700.0, 0.32, 2.0, 1.6, 5.0);
    mix(&mut x, 0, &whoosh(&mut r, 0.3, 800.0, 3500.0, 0.6), 0.25);
    finish(x, 0.3, 0.45)
}

/// Stun: a woozy, wobbling FM tone sliding down with a sparkly halo.
pub fn sfx_stun() -> Vec<f32> {
    let (mut pc, mut pm) = (0.0f32, 0.0f32);
    let mut x: Vec<f32> = (0..n(0.7))
        .map(|i| {
            let t = i as f32 / SR;
            let f = 620.0 * (1.0 - t * 0.7) * (1.0 + 0.1 * (TAU * 9.0 * t).sin());
            pc += TAU * f / SR;
            pm += TAU * f * 3.0 / SR;
            (pc + 1.2 * pm.sin()).sin() * (-t * 3.0).exp()
        })
        .collect();
    for k in 0..5 {
        mix(&mut x, n(k as f32 * 0.09), &bell(midi(96.0 + (k % 3) as f32 * 3.0), 0.2, 20.0), 0.15);
    }
    finish(x, 0.3, 0.55)
}

pub fn sfx_hop() -> Vec<f32> {
    let mut r = Rng(27);
    let mut x = fm_zap(260.0, 820.0, 0.16, 1.0, 1.4, 12.0);
    mix(&mut x, 0, &whoosh(&mut r, 0.14, 1200.0, 4500.0, 0.6), 0.2);
    finish(x, 0.18, 0.42)
}

pub fn sfx_heartbeat() -> Vec<f32> {
    let mut x = sub_drop(110.0, 48.0, 0.3, 12.0);
    mix(&mut x, n(0.2), &sub_drop(100.0, 44.0, 0.3, 12.0), 0.7);
    finish(x, 0.08, 0.8)
}

pub fn sfx_lose() -> Vec<f32> {
    let mut r = Rng(28);
    let mut x = vec![];
    for (k, m) in [72.0, 69.0, 67.0, 64.0, 60.0, 57.0].iter().enumerate() {
        mix(&mut x, n(k as f32 * 0.12), &mallet(midi(*m), 0.9), 0.45);
    }
    mix(&mut x, 0, &fm_zap(800.0, 60.0, 0.9, 1.41, 1.5, 2.5), 0.2);
    mix(&mut x, n(0.72), &sub_drop(140.0, 36.0, 0.9, 4.0), 0.8);
    mix(&mut x, n(0.72), &whoosh(&mut r, 0.6, 2000.0, 200.0, 0.3), 0.4);
    finish(x, 0.45, 0.7)
}

/// The hole swallows a marble: a warping downward pull and a deep impact;
/// `k` = 1 first, 2+ harsher with a sci-fi alarm.
pub fn sfx_swallow(k: u32) -> Vec<f32> {
    let mut r = Rng(40 + k);
    let hard = (k.max(1) - 1) as f32;
    let mut x = fm_zap(340.0 - 60.0 * hard, 40.0, 0.8, 1.5, 2.0 + 1.5 * hard, 3.0);
    mix(&mut x, 0, &whoosh(&mut r, 0.7, 3000.0, 150.0, 0.25), 0.6);
    mix(&mut x, n(0.02), &sub_drop(150.0, 34.0 - 4.0 * hard, 0.9, 4.0), 1.0);
    if k >= 2 {
        for i in 0..4 {
            let (a, b) = if i % 2 == 0 { (880.0, 990.0) } else { (660.0, 600.0) };
            mix(&mut x, n(0.35 + i as f32 * 0.16), &fm_zap(a, b, 0.14, 1.0, 0.8, 8.0), 0.3);
        }
    }
    finish(x, 0.3, 0.85)
}

/// Level clear: a rising sparkle into a bright crystal fanfare over a wide synth chord.
pub fn sfx_clear() -> Vec<f32> {
    let mut r = Rng(18);
    let mut x = vec![];
    mix(&mut x, 0, &reversed(whoosh(&mut r, 0.45, 600.0, 7000.0, 0.4)), 0.3);
    for (k, m) in [69.0, 72.0, 74.0, 76.0, 79.0, 81.0].iter().enumerate() {
        mix(&mut x, n(k as f32 * 0.07), &marimba(midi(*m), 0.8), 0.4);
    }
    let at = n(0.45);
    for (k, m) in [81.0, 84.0, 88.0, 93.0].iter().enumerate() {
        mix(&mut x, at + n(k as f32 * 0.04), &bell(midi(*m), 1.5, 2.5), 0.25);
    }
    for m in [57.0, 64.0, 69.0, 72.0, 76.0] {
        mix(&mut x, at, &pad(midi(m), 2.0), 0.3);
    }
    mix(&mut x, at, &sub_drop(200.0, 55.0, 0.8, 4.0), 0.5);
    finish(x, 0.5, 0.75)
}

/// An achievement unlocked: a suck-in swell, then a bright rising crystal fanfare.
pub fn sfx_achieve() -> Vec<f32> {
    let mut r = Rng(30);
    let mut x = reversed(whoosh(&mut r, 0.24, 700.0, 6000.0, 0.4));
    for v in x.iter_mut() {
        *v *= 0.3;
    }
    for (k, m) in [76.0, 79.0, 83.0, 88.0].iter().enumerate() {
        mix(&mut x, n(0.2 + k as f32 * 0.075), &bell(midi(*m), 1.3, 3.2), 0.3);
    }
    for m in [64.0, 71.0, 76.0] {
        mix(&mut x, n(0.24), &pad(midi(m), 1.3), 0.2);
    }
    mix(&mut x, n(0.2), &sub_drop(220.0, 60.0, 0.5, 6.0), 0.35);
    mix(&mut x, n(0.5), &coin_ring(midi(91.0), 0.9, 5.0), 0.12);
    finish(x, 0.45, 0.7)
}

pub fn sfx_game_over() -> Vec<f32> {
    let mut r = Rng(32);
    let mut x = vec![];
    for (k, m) in [64.0, 63.0, 62.0, 57.0].iter().enumerate() {
        mix(&mut x, n(k as f32 * 0.3), &mallet(midi(*m), 1.2), 0.5);
        mix(&mut x, n(k as f32 * 0.3), &sub_drop(120.0, 45.0, 0.4, 8.0), 0.4);
    }
    mix(&mut x, n(0.9), &pad(midi(45.0), 2.0), 0.4);
    mix(&mut x, 0, &whoosh(&mut r, 1.8, 4000.0, 200.0, 0.3), 0.15);
    finish(x, 0.55, 0.7)
}

/// 16-bit stereo WAV file bytes.
pub fn wav(samples: &[f32]) -> Vec<u8> {
    wav_sr(samples, SR)
}

/// Spread a mono signal into a wide, mono-compatible stereo image: lows stay centred,
/// while a decorrelated (allpass-diffused) copy of the mids/highs goes to the sides.
fn widen(x: &[f32], rate: f32, width: f32) -> Vec<(f32, f32)> {
    let a = 1.0 / (1.0 + TAU * 220.0 / rate);
    let (mut px, mut py) = (0.0, 0.0);
    let mut side: Vec<f32> = x
        .iter()
        .map(|&v| {
            py = a * (py + v - px);
            px = v;
            py
        })
        .collect();
    for d in [0.0031f32, 0.0077, 0.0113] {
        let d = ((d * rate) as usize).max(1);
        let mut line = vec![0.0f32; d];
        let mut idx = 0;
        for v in side.iter_mut() {
            let b = line[idx];
            let y = -0.6 * *v + b;
            line[idx] = *v + 0.6 * y;
            idx = (idx + 1) % d;
            *v = y;
        }
    }
    let lr: Vec<(f32, f32)> = x.iter().zip(&side).map(|(&m, &s)| (m + width * s, m - width * s)).collect();
    let pk = lr.iter().fold(0.0f32, |p, &(l, r)| p.max(l.abs()).max(r.abs()));
    let k = if pk > 0.98 { 0.98 / pk } else { 1.0 };
    lr.into_iter().map(|(l, r)| (l * k, r * k)).collect()
}

/// 16-bit stereo WAV file bytes at a chosen sample rate.
pub fn wav_sr(samples: &[f32], rate: f32) -> Vec<u8> {
    let lr = widen(samples, rate, 0.45);
    let data_len = (lr.len() * 4) as u32;
    let sr = rate as u32;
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
    let mut dither = Rng(0x9e3779b9);
    for (l, r) in lr {
        for s in [l, r] {
            // triangular dither keeps quiet reverb tails smooth instead of grainy
            let d = (dither.next() - dither.next()) / 32767.0;
            v.extend_from_slice(&(((s + d).clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
        }
    }
    v
}

// ---------------------------------------------------------------- the ending
fn shaped(mut x: Vec<f32>, f: impl Fn(f32) -> f32) -> Vec<f32> {
    for (i, v) in x.iter_mut().enumerate() {
        *v *= f(i as f32 / SR);
    }
    x
}

fn rise(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The level falling into the last boss's black hole: `PULL` seconds that build to the
/// moment it fills the screen, then a tail that rings on under the start of the ending's
/// score, in the same D minor. A choir-like drone opens out while the level is torn loose
/// (groans sliding down, debris spiralling in faster and faster), everything is sucked
/// backwards into one point, and the hole lands with a boom.
pub fn pull_score() -> Vec<f32> {
    let hit = crate::finale::PULL - 0.35;
    let total = n(crate::finale::PULL + 4.4);
    let mut r = Rng(0x0B1A_C401);
    let mut dry = vec![0.0f32; total];
    let mut hall = vec![0.0f32; total];

    // the ground gives way: a soft deep hit, then the drone, opening upwards as it grows
    mix(&mut dry, 0, &sub_drop(82.0, 34.0, 2.2, 1.6), 0.6);
    for (m, g, from) in [(26.0, 0.6, 0.0), (38.0, 0.5, 0.0), (45.0, 0.34, 0.3), (50.0, 0.28, 0.9), (53.0, 0.22, 1.5), (57.0, 0.18, 2.0), (62.0, 0.14, 2.4)] {
        let len = crate::finale::PULL + 3.6;
        let p = shaped(pad(midi(m), len), |t| rise(from, hit, t).powf(1.2).max(0.12 * rise(0.0, 0.6, t)) * (1.0 - 0.45 * rise(hit, hit + 0.8, t)) * (1.0 - rise(hit + 0.9, len - 0.1, t)));
        mix(&mut hall, 0, &p, g);
    }
    let wind = shaped(whoosh(&mut r, hit + 0.1, 60.0, 1500.0, 0.45), |t| rise(0.0, hit, t).powf(1.6) * (1.0 - rise(hit - 0.02, hit + 0.1, t)));
    mix(&mut dry, 0, &wind, 0.8);

    // the rails and the gate tear loose: metal groaning downwards
    for (t, f0, f1, len, g) in [(0.35, 294.0, 73.0, 1.5, 0.16), (1.1, 440.0, 82.0, 1.4, 0.15), (1.75, 587.0, 98.0, 1.2, 0.14)] {
        let groan = shaped(fm_zap(f0, f1, len, 1.41, 2.2, 0.8), |x| rise(0.0, 0.25, x) * (1.0 - rise(len - 0.4, len, x)));
        mix(&mut hall, n(t), &groan, g);
    }
    // debris spiralling in: struck glass and stone falling through D minor, ever quicker
    let notes = [86.0, 81.0, 77.0, 74.0, 69.0, 65.0, 62.0, 57.0];
    let (mut t, mut gap, mut k) = (0.5f32, 0.26f32, 0usize);
    while t < hit - 0.12 {
        let u = t / hit;
        let m = notes[k % 8] + if k % 3 == 0 { 12.0 } else { 0.0 };
        mix(&mut hall, n(t), &bell(midi(m), 0.9, 3.0), 0.05 + 0.08 * u);
        if k % 2 == 0 {
            mix(&mut dry, n(t), &log_drum(midi(m - 36.0), 0.3), 0.10 + 0.22 * u);
        }
        t += gap;
        gap = (gap * 0.93).max(0.055);
        k += 1;
    }
    // a heartbeat under it, racing
    let (mut t, mut gap) = (0.7f32, 0.62f32);
    while t < hit - 0.15 {
        mix(&mut dry, n(t), &sub_drop(76.0, 38.0, 0.5, 6.0), 0.35 + 0.45 * t / hit);
        t += gap;
        gap = (gap * 0.82).max(0.17);
    }
    // the last breath rushes backwards into the hole
    let mut swell = bell(midi(62.0), 1.7, 0.9);
    for (m, g) in [(65.0, 0.7), (69.0, 0.7), (74.0, 0.6), (81.0, 0.35)] {
        mix(&mut swell, 0, &bell(midi(m), 1.7, 0.9), g);
    }
    mix(&mut swell, 0, &noise_burst(&mut r, 1.7, 0.4, 1.8), 0.8);
    let swell = reversed(swell);
    mix(&mut hall, n(hit).saturating_sub(swell.len()), &swell, 0.42);
    // a blink of near silence, so the landing hits harder
    for i in n(hit - 0.09)..n(hit) {
        let k = 1.0 - 0.85 * rise(hit - 0.09, hit - 0.03, i as f32 / SR);
        dry[i] *= k;
        hall[i] *= k;
    }

    // it fills the screen
    mix(&mut dry, n(hit), &sub_drop(105.0, 29.0, 4.0, 0.9), 1.25);
    mix(&mut dry, n(hit), &kick(1.0), 0.7);
    mix(&mut hall, n(hit), &noise_burst(&mut r, 2.4, 0.22, 2.2), 0.45);
    for (m, g) in [(38.0, 0.3), (50.0, 0.22), (57.0, 0.16), (62.0, 0.1)] {
        mix(&mut hall, n(hit), &bell(midi(m), 4.0, 0.9), g);
    }

    let mut send = hall.clone();
    for (s, d) in send.iter_mut().zip(&dry) {
        *s += d * 0.25;
    }
    let verb = reverb(&send, 2.4, n(4.0));
    let mut out = dry;
    for ((o, h), v) in out.iter_mut().zip(&hall).zip(&verb) {
        *o += h + v * 0.45;
    }
    out.truncate(total);
    master(&mut out, 0.92, 0.9);
    let end = total as f32 / SR;
    shaped(out, |t| 1.0 - rise(end - 2.6, end, t))
}

/// The ending's score, written to the marks in `finale.rs`: a drone that builds while
/// the black hole rages, a swell sucked into its collapse, the burst, the sky cracking
/// and shattering like glass, a light-speed run, then a warm theme for the credits and
/// a tender close for the dedication. About a minute and a half, mono (widened later).
pub fn finale_score() -> Vec<f32> {
    let mut r = Rng(0x00F1_A1E5);
    let total = n(97.0);
    let mut dry = vec![0.0f32; total];
    // what goes to the big hall
    let mut hall = vec![0.0f32; total];
    let at = |s: f32| n(s);

    // ---- 0-8 s: the hole rages. A low D minor drone swells, a pulse quickens.
    for (m, g) in [(26.0, 0.55), (38.0, 0.5), (45.0, 0.32), (50.0, 0.22), (53.0, 0.16), (56.0, 0.08)] {
        let p = shaped(pad(midi(m), 8.2), |t| rise(0.0, 7.0, t).powf(1.3) * (1.0 - rise(7.75, 8.0, t)));
        mix(&mut hall, 0, &p, g);
    }
    let rumble = shaped(whoosh(&mut r, 8.0, 50.0, 420.0, 0.25), |t| rise(0.5, 7.5, t) * (1.0 - rise(7.8, 8.0, t)));
    mix(&mut dry, 0, &rumble, 0.9);
    let mut beat_t: f32 = 0.6;
    let mut gap = 0.95;
    while beat_t < 7.7 {
        let k = (beat_t / 7.7).powf(1.5);
        mix(&mut dry, at(beat_t), &sub_drop(70.0, 38.0, 0.6, 6.0), 0.35 + 0.5 * k);
        mix(&mut hall, at(beat_t), &log_drum(midi(33.0), 0.5), 0.2 + 0.3 * k);
        beat_t += gap;
        gap = (gap * 0.9).max(0.19);
    }
    // the collapse: everything rushes backwards into one point at 8.0
    let mut swell = bell(midi(62.0), 2.0, 0.8);
    mix(&mut swell, 0, &bell(midi(69.0), 2.0, 0.8), 0.8);
    mix(&mut swell, 0, &bell(midi(74.0), 2.0, 0.8), 0.6);
    mix(&mut swell, 0, &noise_burst(&mut r, 2.0, 0.35, 1.5), 0.9);
    let swell = reversed(swell);
    mix(&mut hall, at(8.0) - swell.len(), &swell, 0.55);
    let up = shaped(sweep(70.0, 2400.0, 1.9, 0.0, 0.15), |t| rise(0.0, 1.85, t) * (1.0 - rise(1.84, 1.9, t)));
    mix(&mut dry, at(6.1), &up, 0.22);
    // a breath of silence just before the burst
    for (i, v) in dry.iter_mut().zip(hall.iter_mut()).enumerate().take(at(8.0)).skip(at(7.84)) {
        let k = 1.0 - rise(7.84, 7.97, i as f32 / SR);
        *v.0 *= k;
        *v.1 *= k;
    }

    // ---- 8.0: the singularity bursts
    mix(&mut dry, at(8.0), &sub_drop(120.0, 30.0, 4.5, 0.8), 1.3);
    mix(&mut dry, at(8.0), &kick(1.0), 0.8);
    mix(&mut hall, at(8.0), &noise_burst(&mut r, 3.0, 0.55, 1.6), 0.7);
    for (m, g) in [(74.0, 0.3), (81.0, 0.25), (86.0, 0.2), (93.0, 0.14), (98.0, 0.1)] {
        mix(&mut hall, at(8.0), &bell(midi(m), 6.0, 0.7), g);
    }
    // awe: a wide D major chord opens up after it
    for (m, g) in [(38.0, 0.4), (50.0, 0.3), (57.0, 0.24), (62.0, 0.2), (66.0, 0.16), (69.0, 0.12)] {
        mix(&mut hall, at(8.2), &shaped(pad(midi(m), 3.4), |t| 1.0 - rise(2.2, 3.4, t)), g);
    }

    // ---- 8.45-10.6: cracks run through the sky, glass under strain
    for k in 0..70 {
        let u = (k as f32 / 70.0).powf(0.6);
        let t = 8.45 + u * 2.1 + r.next() * 0.04;
        let f = 2400.0 + r.next() * 5200.0;
        mix(&mut hall, at(t), &bell(f, 0.35, 14.0 + r.next() * 10.0), 0.05 + 0.08 * u);
        if k % 3 == 0 {
            mix(&mut dry, at(t), &noise_burst(&mut r, 0.05, 0.6, 70.0), 0.12 + 0.15 * u);
        }
    }
    let strain = shaped(whoosh(&mut r, 2.2, 900.0, 5000.0, 0.8), |t| rise(0.0, 2.1, t));
    mix(&mut hall, at(8.45), &strain, 0.18);

    // ---- 10.6: the sky shatters
    mix(&mut dry, at(10.6), &sub_drop(90.0, 36.0, 2.5, 1.4), 0.9);
    mix(&mut hall, at(10.6), &noise_burst(&mut r, 1.8, 0.8, 3.0), 0.55);
    for k in 0..110 {
        let t = 10.6 + (r.next().powf(2.0)) * 1.4;
        let f = 1600.0 + r.next() * 7000.0;
        let g = 0.16 * (1.0 - (t - 10.6) / 1.5) + 0.02;
        mix(&mut hall, at(t), &bell(f, 0.6, 6.0 + r.next() * 12.0), g * if k < 20 { 1.4 } else { 1.0 });
    }

    // ---- 11.4-20: light speed. A driving arpeggio over Dm Bb F C at 120 beats a minute.
    let jet = shaped(whoosh(&mut r, 9.0, 180.0, 4200.0, 0.55), |t| rise(0.0, 1.5, t) * (1.0 - rise(8.2, 9.0, t)));
    mix(&mut dry, at(11.2), &jet, 0.5);
    let chords: [[f32; 3]; 4] = [[50.0, 53.0, 57.0], [46.0, 50.0, 53.0], [53.0, 57.0, 60.0], [48.0, 52.0, 55.0]];
    let six = 0.125;
    for bar in 0..4 {
        let t0 = 11.4 + bar as f32 * 2.0;
        let ch = chords[bar];
        for (m, g) in [(ch[0] - 12.0, 0.22), (ch[0], 0.16), (ch[1], 0.14), (ch[2], 0.14)] {
            mix(&mut hall, at(t0), &pad(midi(m), 2.3), g);
        }
        let shape = [0, 1, 2, 4, 2, 1, 3, 5, 0, 2, 4, 5, 4, 2, 3, 1];
        for (k, &s) in shape.iter().enumerate() {
            let m = ch[s % 3] + 12.0 * (1 + s / 3) as f32;
            let build = 0.5 + 0.5 * (bar as f32 / 3.0);
            mix(&mut dry, at(t0 + k as f32 * six), &marimba(midi(m), 0.4), 0.13 * build * if k % 4 == 0 { 1.3 } else { 1.0 });
        }
        for k in 0..8 {
            let t = t0 + k as f32 * 0.25;
            mix(&mut dry, at(t), &bass(midi(ch[0] - 24.0), 0.24), 0.32);
        }
        for b in 0..4 {
            let t = t0 + b as f32 * 0.5;
            if bar >= 1 {
                mix(&mut dry, at(t), &kick(0.4), 0.5);
            }
            mix(&mut dry, at(t + 0.25), &shaker(&mut r, 0.08, 0.6), 0.25 + 0.1 * bar as f32);
            if bar >= 2 {
                mix(&mut dry, at(t + 0.125), &shaker(&mut r, 0.05, 0.9), 0.12);
                mix(&mut dry, at(t + 0.375), &shaker(&mut r, 0.05, 0.9), 0.12);
            }
        }
    }
    // the last stretch: a riser into the arrival
    let riser = shaped(sweep(220.0, 3600.0, 1.6, 0.0, 0.0), |t| rise(0.0, 1.6, t).powf(2.0));
    mix(&mut hall, at(18.4), &riser, 0.16);
    let mut air = noise_burst(&mut r, 1.6, 0.5, 0.6);
    air = reversed(air);
    mix(&mut hall, at(18.4), &air, 0.4);
    let mut beat_t: f32 = 19.4;
    while beat_t < 19.95 {
        mix(&mut dry, at(beat_t), &log_drum(midi(40.0 + (beat_t - 19.4) * 20.0), 0.2), 0.35);
        beat_t += 0.0625;
    }

    // ---- 20: arrival. A huge warm D major, and the galaxy opens out
    mix(&mut dry, at(20.0), &sub_drop(80.0, 36.0, 3.0, 1.0), 0.9);
    mix(&mut dry, at(20.0), &kick(0.8), 0.6);
    for (m, g) in [(38.0, 0.45), (50.0, 0.32), (54.0, 0.26), (57.0, 0.24), (62.0, 0.2), (66.0, 0.14), (69.0, 0.12)] {
        mix(&mut hall, at(20.0), &pad(midi(m), 3.6), g);
    }
    for (m, g, d) in [(81.0, 0.22, 0.0), (86.0, 0.18, 0.12), (90.0, 0.15, 0.24), (93.0, 0.12, 0.36)] {
        mix(&mut hall, at(20.0 + d), &bell(midi(m), 4.0, 1.0), g);
    }

    // ---- 23-77: the credits theme. D A Bm G at 80 beats a minute, three seconds a bar.
    let prog: [[f32; 4]; 4] = [[50.0, 54.0, 57.0, 62.0], [45.0, 49.0, 52.0, 57.0], [47.0, 50.0, 54.0, 59.0], [43.0, 47.0, 50.0, 55.0]];
    let tune: [&[(f32, f32, f32)]; 8] = [
        &[(78.0, 0.0, 1.5), (76.0, 1.5, 0.5), (74.0, 2.0, 1.0), (69.0, 3.0, 1.0)],
        &[(73.0, 0.0, 1.5), (74.0, 1.5, 0.5), (76.0, 2.0, 2.0)],
        &[(74.0, 0.0, 1.5), (73.0, 1.5, 0.5), (71.0, 2.0, 1.0), (66.0, 3.0, 1.0)],
        &[(67.0, 0.0, 1.0), (69.0, 1.0, 1.0), (71.0, 2.0, 1.0), (74.0, 3.0, 1.0)],
        &[(78.0, 0.0, 1.5), (79.0, 1.5, 0.5), (81.0, 2.0, 2.0)],
        &[(76.0, 0.0, 1.5), (78.0, 1.5, 0.5), (76.0, 2.0, 1.0), (73.0, 3.0, 1.0)],
        &[(74.0, 0.0, 1.0), (71.0, 1.0, 1.0), (78.0, 2.0, 2.0)],
        &[(76.0, 0.0, 1.5), (74.0, 1.5, 0.5), (73.0, 2.0, 1.0), (69.0, 3.0, 1.0)],
    ];
    let bt = 0.75;
    let bars = 18;
    for bar in 0..bars {
        let t0 = 23.0 + bar as f32 * 3.0;
        let ch = prog[bar % 4];
        // the shape of the piece: it gathers to bar 15, then settles
        let lift = rise(0.0, 4.0, bar as f32) * (1.0 - 0.5 * rise(14.0, 17.5, bar as f32));
        let full = rise(7.0, 9.0, bar as f32) * (1.0 - rise(15.0, 17.0, bar as f32));
        for (k, &m) in ch.iter().enumerate() {
            mix(&mut hall, at(t0), &pad(midi(m), 3.5), [0.2, 0.15, 0.14, 0.11][k] * (0.75 + 0.25 * lift));
        }
        mix(&mut hall, at(t0), &pad(midi(ch[0] - 12.0), 3.5), 0.2);
        for k in 0..2 {
            mix(&mut dry, at(t0 + k as f32 * 1.5), &bass(midi(ch[0] - 12.0), 1.4), 0.2 * lift);
        }
        if bar >= 2 && bar < 17 {
            for k in 0..8 {
                let m = ch[[0, 2, 3, 1, 2, 3, 1, 2][k]] + 12.0;
                mix(&mut hall, at(t0 + k as f32 * bt / 2.0), &marimba(midi(m), 0.5), (0.05 + 0.04 * full) * lift);
            }
        }
        if bar >= 4 && bar < 16 {
            for b in 0..4 {
                let t = t0 + b as f32 * bt;
                if b % 2 == 0 {
                    mix(&mut dry, at(t), &kick(0.5), 0.32 + 0.12 * full);
                } else {
                    mix(&mut hall, at(t), &noise_burst(&mut r, 0.25, 0.5, 18.0), 0.10 + 0.08 * full);
                }
                if full > 0.0 {
                    mix(&mut dry, at(t + bt / 2.0), &shaker(&mut r, 0.07, 0.5), 0.14 * full);
                }
            }
        }
        // the melody comes in at bar 2 and climbs an octave for its second time round
        if (1..17).contains(&bar) {
            let line = tune[(bar - 1) % 8];
            let up = if bar >= 9 { 12.0 } else { 0.0 };
            for &(m, b, len) in line {
                let f = midi(m + up * 0.0 + if bar >= 9 && m < 74.0 { 12.0 } else { 0.0 });
                let g = 0.17 + 0.05 * full;
                mix(&mut hall, at(t0 + b * bt), &bell(f, (len * bt + 1.2).min(3.5), 1.6), g);
                mix(&mut dry, at(t0 + b * bt), &marimba(f, 0.6), g * 0.45);
            }
        }
    }
    // bridge into the dedication
    mix(&mut hall, at(77.0), &shaped(pad(midi(45.0), 2.6), |t| 1.0 - rise(1.6, 2.6, t)), 0.2);
    mix(&mut hall, at(77.0), &shaped(pad(midi(57.0), 2.6), |t| 1.0 - rise(1.6, 2.6, t)), 0.15);
    mix(&mut hall, at(77.0), &bell(midi(76.0), 2.5, 1.8), 0.12);

    // ---- 79-96: the dedication. Just pads and a music-box bell, tender and slow.
    let close: [([f32; 4], &[(f32, f32)]); 5] = [
        ([38.0, 50.0, 57.0, 66.0], &[(69.0, 0.3), (74.0, 1.1), (78.0, 1.9)]),
        ([35.0, 47.0, 54.0, 62.0], &[(78.0, 0.3), (76.0, 1.3), (74.0, 2.1)]),
        ([31.0, 43.0, 55.0, 62.0], &[(71.0, 0.3), (74.0, 1.1), (79.0, 1.9)]),
        ([33.0, 45.0, 52.0, 61.0], &[(78.0, 0.3), (76.0, 1.3), (73.0, 2.1)]),
        ([38.0, 50.0, 57.0, 64.0], &[(74.0, 0.4), (78.0, 1.4), (81.0, 2.4), (86.0, 3.6)]),
    ];
    for (k, (ch, notes)) in close.iter().enumerate() {
        let t0 = 79.0 + k as f32 * 3.2;
        let last = k == close.len() - 1;
        let len = if last { 17.0 - 3.2 * 4.0 } else { 3.6 };
        for (j, &m) in ch.iter().enumerate() {
            let p = shaped(pad(midi(m), len), |t| if last { 1.0 - rise(len - 3.0, len, t) } else { 1.0 });
            mix(&mut hall, at(t0), &p, [0.22, 0.16, 0.13, 0.11][j]);
        }
        for &(m, b) in notes.iter() {
            mix(&mut hall, at(t0 + b), &bell(midi(m), if last { 4.5 } else { 3.0 }, 1.2), 0.15);
        }
    }

    // the hall, then the master
    let mut send = hall.clone();
    for (s, d) in send.iter_mut().zip(&dry) {
        *s += d * 0.25;
    }
    let verb = reverb(&send, 2.4, n(4.0));
    let mut out = dry;
    out.resize(verb.len(), 0.0);
    for ((o, h), v) in out.iter_mut().zip(hall.iter().chain(std::iter::repeat(&0.0))).zip(&verb) {
        *o += h + v * 0.42;
    }
    out.truncate(total);
    // the credits and the dedication sit closer, so they don't feel far off after the burst
    for (i, v) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *v *= 1.0 + 0.45 * rise(21.5, 25.0, t) + 0.25 * rise(77.0, 80.0, t);
    }
    master(&mut out, 0.92, 0.9);
    let fade = n(1.2);
    let len = out.len();
    for (i, v) in out.iter_mut().enumerate().skip(len - fade) {
        *v *= (len - i) as f32 / fade as f32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fall into the last black hole: builds, holds its breath, lands, and is gone
    /// before the ending's own music needs the room. (HB_WAV_PULL=file.wav writes the two joined.)
    #[test]
    fn pull_score_builds_and_lands() {
        use crate::finale::PULL;
        let x = pull_score();
        assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 0.93));
        let rms = |a: f32, b: f32| {
            let s = &x[n(a)..n(b).min(x.len())];
            (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
        };
        let hit = PULL - 0.35;
        for k in 0..16 {
            let a = k as f32 * 0.5;
            if n(a + 0.1) < x.len() {
                println!("{a:.1}s: rms {:.3}", rms(a, a + 0.5));
            }
        }
        println!("breath {:.3}, landing {:.3}", rms(hit - 0.03, hit), rms(hit, hit + 0.4));
        assert!(rms(2.4, 3.0) > rms(0.4, 1.0) * 1.3, "doesn't build");
        assert!(rms(hit, hit + 0.4) > rms(2.4, 3.0) * 1.1, "the landing is weak");
        assert!(rms(hit - 0.03, hit) < rms(hit, hit + 0.4) * 0.5, "no breath before the landing");
        assert!(x[x.len() - 200..].iter().all(|v| v.abs() < 0.01), "cut off");
        if let Ok(f) = std::env::var("HB_WAV_PULL") {
            let mut j = finale_score();
            j.truncate(n(14.0));
            let mut both = vec![0.0; n(PULL) + j.len()];
            mix(&mut both, 0, &x, 1.0);
            mix(&mut both, n(PULL), &j, 1.0);
            let peak = both.iter().take(n(PULL + 7.0)).fold(0.0f32, |m, v| m.max(v.abs()));
            println!("joined peak {peak:.2}");
            std::fs::write(f, wav(&both)).unwrap();
        }
    }

    /// The ending's score: the right length, clean, loud where the picture is loud and
    /// hushed in the breath before the burst. (HB_WAV=file.wav also writes it out.)
    #[test]
    fn finale_score_is_clean() {
        let x = finale_score();
        assert!((x.len() as f32 / SR - 97.0).abs() < 0.1, "length {}", x.len() as f32 / SR);
        assert!(x.iter().all(|v| v.is_finite()));
        let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak <= 0.93, "peak {peak}");
        let rms = |a: f32, b: f32| {
            let s = &x[n(a)..n(b)];
            (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
        };
        for (name, a, b) in [("rage", 2.0, 6.0), ("burst", 8.0, 9.0), ("flight", 13.0, 19.0), ("credits", 30.0, 70.0), ("dedication", 80.0, 92.0)] {
            println!("{name:>10}: rms {:.3}", rms(a, b));
            assert!(rms(a, b) > 0.02, "{name} is silent");
        }
        println!("    breath: rms {:.3}", rms(7.9, 7.98));
        assert!(rms(7.9, 7.98) < rms(8.0, 8.5) * 0.5, "no hush before the burst");
        assert!(rms(96.5, 97.0) < 0.01, "doesn't fade out");
        if let Ok(f) = std::env::var("HB_WAV") {
            std::fs::write(f, wav(&x)).unwrap();
        }
    }
}
