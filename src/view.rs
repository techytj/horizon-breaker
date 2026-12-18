//! Effects that follow the game's events, and what the interface draws over the board.
use crate::art::{self, fade, hex, mix, smooth, C3, MARBLE, THEME};
use crate::game::{Ev, Game, Hex, Load, Phase, Power};
use crate::path::{D, H, W};
use crate::rng::Rng;
use egui::{
    self, epaint::Vertex, pos2, vec2, Align2, Color32, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureId, TextureOptions, Vec2,
};
use std::f32::consts::{PI, TAU};

/// Titles and highlights: pale ice. Body text: cool white.
pub const ICE: C3 = hex(0xA8E8FF);
pub const STEEL: C3 = hex(0xBDD1EB);
pub const CREAM: C3 = hex(0xEAF2FF);

pub fn title_font(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("title".into()))
}
pub fn strong(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("strong".into()))
}
pub fn body(s: f32) -> FontId {
    FontId::new(s, FontFamily::Proportional)
}

/// One of the game's own pictures, as the menus use it.
#[derive(Clone, Copy)]
pub struct Pic(pub TextureId, pub Vec2);
impl Pic {
    pub fn id(&self) -> TextureId {
        self.0
    }
}

pub struct Assets {
    pub glow: TextureHandle,
    pub star: TextureHandle,
    pub big: Vec<Pic>,
    pub bosses: Vec<Pic>,
    pub cannon: Pic,
}

impl Assets {
    pub fn new(ctx: &egui::Context, big: Vec<Pic>, bosses: Vec<Pic>, cannon: Pic) -> Assets {
        let t = |n: &str, im| ctx.load_texture(n, im, TextureOptions::LINEAR);
        Assets { glow: t("glow", art::glow_sprite()), star: t("star", art::star_sprite()), big, bosses, cannon }
    }
}

const FULL: Rect = Rect { min: Pos2 { x: 0.0, y: 0.0 }, max: Pos2 { x: 1.0, y: 1.0 } };

fn quad(m: &mut Mesh, c: Pos2, half: Vec2, angle: f32, uv: Rect, tint: Color32) {
    let (s, k) = angle.sin_cos();
    let at = |x: f32, y: f32| c + vec2(x * half.x * k - y * half.y * s, x * half.x * s + y * half.y * k);
    let i = m.vertices.len() as u32;
    for (x, y, u) in [(-1.0, -1.0, uv.left_top()), (1.0, -1.0, uv.right_top()), (1.0, 1.0, uv.right_bottom()), (-1.0, 1.0, uv.left_bottom())] {
        m.vertices.push(Vertex { pos: at(x, y), uv: u, color: tint });
    }
    m.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
}

pub fn sprite(p: &Painter, t: TextureId, c: Pos2, r: f32, angle: f32, tint: Color32) {
    let mut m = Mesh::with_texture(t);
    quad(&mut m, c, vec2(r, r), angle, FULL, tint);
    p.add(Shape::mesh(m));
}

/// A meteor of one colour, `r` across its rock (its glow reaches further).
pub fn meteor(p: &Painter, a: &Assets, k: usize, c: Pos2, r: f32, tint: Color32) {
    sprite(p, a.big[k].id(), c, r * 1.92, 0.0, tint);
}

/// Maps the 800 x 600 playfield onto the window.
#[derive(Clone, Copy)]
pub struct View {
    pub scale: f32,
    pub origin: Pos2,
}

impl View {
    pub fn fit(area: Rect) -> View {
        let scale = (area.width() / W).min(area.height() / H);
        View { scale, origin: area.center() - vec2(W, H) * scale * 0.5 }
    }
    pub fn to(&self, p: Pos2) -> Pos2 {
        self.origin + p.to_vec2() * self.scale
    }
    pub fn from(&self, p: Pos2) -> Pos2 {
        ((p - self.origin) / self.scale).to_pos2()
    }
    /// The same view with the screen shake added.
    pub fn shaken(&self, fx: &Fx) -> View {
        let shake = if fx.calm { 0.0 } else { fx.shake * fx.shake * 5.0 };
        View { origin: self.origin + vec2((fx.clock * 91.0).sin(), (fx.clock * 77.0).cos()) * shake * self.scale, ..*self }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Spark,
    Star,
    Ring,
    Glow,
}

pub struct Bit {
    pub p: Pos2,
    pub v: Vec2,
    pub t: f32,
    pub life: f32,
    pub r0: f32,
    pub r1: f32,
    pub c: C3,
    pub kind: Kind,
}

pub struct Note {
    pub p: Pos2,
    /// Offset down the screen, whichever way the field is turned.
    pub dy: f32,
    pub text: String,
    pub t: f32,
    pub life: f32,
    pub size: f32,
    pub c: C3,
}

pub struct Line {
    pub a: Pos2,
    pub b: Pos2,
    pub t: f32,
    pub c: C3,
    pub jag: bool,
    pub seed: u64,
}

/// Short-lived eye candy. Nothing here affects the rules.
pub struct Fx {
    pub bits: Vec<Bit>,
    pub notes: Vec<Note>,
    pub lines: Vec<Line>,
    pub shake: f32,
    pub clock: f32,
    pub open: f32,
    warm: f32,
    rng: Rng,
    pub calm: bool,
}

impl Fx {
    pub fn new(calm: bool) -> Fx {
        Fx { bits: vec![], notes: vec![], lines: vec![], shake: 0.0, clock: 0.0, open: 0.0, warm: 0.0, rng: Rng::new(5), calm }
    }

    fn bit(&mut self, p: Pos2, v: Vec2, life: f32, r0: f32, r1: f32, c: C3, kind: Kind) {
        if self.bits.len() < 900 {
            self.bits.push(Bit { p, v, t: 0.0, life, r0, r1, c, kind });
        }
    }
    fn burst(&mut self, p: Pos2, n: usize, speed: f32, c: C3, r: f32) {
        let n = if self.calm { n / 3 } else { n };
        for _ in 0..n {
            let v = Vec2::angled(self.rng.range(0.0, TAU)) * self.rng.range(0.25, 1.0) * speed;
            let life = self.rng.range(0.35, 0.8);
            let c = mix(c, [1.0; 3], self.rng.range(0.0, 0.5));
            let k = if self.rng.chance(0.2) { Kind::Star } else { Kind::Spark };
            let r = r * self.rng.range(0.5, 1.2);
            self.bit(p, v, life, r, 0.0, c, k);
        }
    }
    pub fn note(&mut self, p: Pos2, dy: f32, text: impl Into<String>, size: f32, c: C3) {
        self.notes.push(Note { p, dy, text: text.into(), t: 0.0, life: 1.25, size, c });
    }

    pub fn event(&mut self, e: &Ev, g: &Game) {
        let th = &THEME[g.level.id.world()];
        let hi = |c: u8| MARBLE[c as usize][2];
        match *e {
            Ev::Pop(p, c) => {
                self.burst(p, 9, 190.0, hi(c), 5.0);
                self.bit(p, Vec2::ZERO, 0.28, 14.0, 34.0, MARBLE[c as usize][0], Kind::Glow);
                self.bit(p, Vec2::ZERO, 0.34, 10.0, 30.0, hi(c), Kind::Ring);
            }
            Ev::Match { p, n, combo, pts } => {
                let size = 19.0 + (combo as f32 * 5.0).min(18.0) + (n as f32 - 3.0).clamp(0.0, 6.0) * 1.5;
                let c = if combo > 0 { ICE } else { CREAM };
                let t = if combo > 0 { format!("+{pts}  chain x{}", combo + 1) } else { format!("+{pts}") };
                self.note(p, 0.0, t, size, c);
            }
            Ev::Gap(p, pts, n) => self.note(p, 28.0, format!("{} +{pts}", ["", "Threaded", "Double thread", "Triple thread"][n.min(3)]), 22.0, hex(0x9FE8FF)),
            Ev::Streak(n) => self.note(g.pos, -76.0, format!("{n} in a row"), 19.0, th.glow),
            Ev::Got(pw, p) => {
                self.note(p, -32.0, pw.name(), 25.0, power_color(pw));
                self.bit(p, Vec2::ZERO, 0.6, 12.0, 85.0, power_color(pw), Kind::Ring);
            }
            Ev::Blast(p, r) => {
                self.bit(p, Vec2::ZERO, 0.45, r * 0.4, r * 1.5, hex(0xFFB060), Kind::Glow);
                self.bit(p, Vec2::ZERO, 0.5, r * 0.3, r * 1.2, hex(0xFFE7B0), Kind::Ring);
                self.burst(p, 34, 420.0, hex(0xFF9A40), 7.0);
                self.shake = 1.0;
            }
            Ev::Beam(a, b) => {
                self.lines.push(Line { a, b, t: 0.0, c: hex(0xFF6C7C), jag: false, seed: 0 });
                self.burst(b, 8, 200.0, hex(0xFFB0B8), 5.0);
            }
            Ev::Bolt(a, b) => {
                let seed = self.rng.next();
                self.lines.push(Line { a, b, t: 0.0, c: hex(0xA9C8FF), jag: true, seed });
                self.shake = self.shake.max(0.6);
            }
            Ev::CometHit(p, pts) => {
                self.burst(p, 30, 330.0, hex(0xBFEFFF), 7.0);
                self.bit(p, Vec2::ZERO, 0.6, 20.0, 90.0, hex(0x9FE8FF), Kind::Ring);
                self.note(p, 0.0, format!("Comet +{pts}"), 26.0, hex(0xBFEFFF));
            }
            Ev::Spark(p) => {
                self.bit(p, Vec2::ZERO, 0.7, 26.0, 4.0, th.glow, Kind::Glow);
                self.burst(p, 4, 110.0, th.glow, 5.0);
            }
            Ev::Insert(p) => self.burst(p, 3, 80.0, CREAM, 3.0),
            Ev::Clack(p) => self.burst(p, 5, 120.0, ICE, 3.5),
            Ev::BossHit(p, pts) => {
                self.burst(p, 26, 330.0, th.glow, 7.0);
                self.bit(p, Vec2::ZERO, 0.4, 20.0, 90.0, [1.0; 3], Kind::Glow);
                self.note(p, 34.0, format!("+{pts}"), 24.0, ICE);
                self.shake = 0.8;
            }
            Ev::BossBlock(p) => {
                self.burst(p, 8, 170.0, th.metal, 4.0);
                self.bit(p, Vec2::ZERO, 0.25, 8.0, 34.0, th.metal, Kind::Ring);
            }
            Ev::BossDown(p) => {
                for k in 0..4 {
                    self.bit(p, Vec2::ZERO, 0.8 + k as f32 * 0.25, 20.0, 120.0 + 90.0 * k as f32, mix(th.glow, [1.0; 3], 0.4), Kind::Ring);
                }
                self.bit(p, Vec2::ZERO, 1.2, 80.0, 320.0, th.glow, Kind::Glow);
                self.burst(p, 120, 520.0, th.glow, 9.0);
                self.shake = 1.6;
            }
            Ev::BossPhase => {
                if let Some(b) = &g.boss {
                    self.bit(b.p, Vec2::ZERO, 0.9, 30.0, 260.0, th.glow, Kind::Ring);
                    self.note(b.p, 96.0, "It changes", 26.0, th.glow);
                }
                self.shake = 1.0;
            }
            Ev::Hexed(h) => {
                let (t, c) = match h {
                    Hex::Jam => ("Jammed", hex(0xFFB040)),
                    Hex::Scramble => ("Scrambled", hex(0xFF9AE0)),
                    Hex::Drag => ("Slowed", hex(0xA9DCFF)),
                };
                self.note(g.pos, -78.0, t, 26.0, c);
                self.burst(g.pos, 18, 240.0, c, 6.0);
                self.shake = 0.8;
            }
            Ev::Doom => self.shake = 1.4,
            Ev::ClearSky => self.note(pos2(W / 2.0, H / 2.0), -90.0, "Clear space +250", 30.0, ICE),
            _ => {}
        }
    }

    pub fn step(&mut self, dt: f32, g: &Game) {
        self.clock += dt;
        self.shake = (self.shake - dt * 3.2).max(0.0);
        let d = if matches!(g.phase, Phase::Losing | Phase::Lost) { 1.0 } else { g.danger() };
        self.open += (d - self.open) * (dt * 4.0).min(1.0);
        self.warm += (g.bar as f32 / g.target as f32 - self.warm) * (dt * 5.0).min(1.0);
        for b in &mut self.bits {
            b.t += dt;
            b.p += b.v * dt;
            b.v *= 1.0 - (3.2 * dt).min(0.9);
        }
        self.bits.retain(|b| b.t < b.life);
        for n in &mut self.notes {
            n.t += dt;
            n.dy -= 30.0 * dt * (1.0 - n.t / n.life).max(0.0);
        }
        self.notes.retain(|n| n.t < n.life);
        for l in &mut self.lines {
            l.t += dt;
        }
        self.lines.retain(|l| l.t < 0.3);
        for s in &g.shots {
            let c = if s.kind == Load::Marble { MARBLE[s.c as usize][2] } else { load_color(s.kind) };
            if !self.calm {
                self.bits.push(Bit { p: s.p, v: Vec2::ZERO, t: 0.0, life: 0.22, r0: 15.0, r1: 2.0, c: art::mul(c, 0.45), kind: Kind::Glow });
            }
        }
        if let Some((p, _)) = g.comet {
            if self.rng.chance((dt * 34.0).min(1.0)) {
                let v = vec2(self.rng.range(-40.0, 40.0), self.rng.range(-40.0, 40.0));
                self.bit(p, v, 0.8, 6.0, 0.0, hex(0xBFEFFF), Kind::Star);
            }
        }
    }

    pub fn bar(&self) -> f32 {
        self.warm.clamp(0.0, 1.0)
    }
}

pub fn power_color(p: Power) -> C3 {
    match p {
        Power::Bomb => hex(0xFFB35A),
        Power::Slow => hex(0x9FD8FF),
        Power::Reverse => hex(0xC9A8FF),
        Power::Aim => hex(0xA8FFB8),
        Power::Cannon => hex(0xFF8F5A),
        Power::Laser => hex(0xFF7C8C),
        Power::Lightning => hex(0xB8D0FF),
        Power::Double => hex(0xFFE27A),
    }
}
pub fn load_color(l: Load) -> C3 {
    match l {
        Load::Cannon => power_color(Power::Cannon),
        Load::Laser(_) => power_color(Power::Laser),
        Load::Lightning => power_color(Power::Lightning),
        Load::Marble => CREAM,
    }
}

/// Small line icon for a power.
pub fn power_icon(p: &Painter, pw: Power, c: Pos2, r: f32, color: Color32) {
    let s = Stroke::new((r * 0.20).max(1.2), color);
    let at = |x: f32, y: f32| c + vec2(x, y) * r;
    let line = |v: Vec<Pos2>| {
        p.add(Shape::line(v, s));
    };
    match pw {
        Power::Bomb => {
            p.circle_filled(c, r * 0.36, color);
            for k in 0..8 {
                let d = Vec2::angled(k as f32 * TAU / 8.0);
                p.line_segment([c + d * r * 0.55, c + d * r * if k % 2 == 0 { 1.0 } else { 0.8 }], s);
            }
        }
        Power::Slow => {
            line(vec![at(-0.6, -0.85), at(0.6, -0.85), at(-0.6, 0.85), at(0.6, 0.85), at(-0.6, -0.85)]);
        }
        Power::Reverse => {
            for x in [-0.15, 0.6] {
                line(vec![at(x, -0.7), at(x - 0.65, 0.0), at(x, 0.7)]);
            }
        }
        Power::Aim => {
            p.circle_stroke(c, r * 0.6, s);
            for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                p.line_segment([at(x, y), at(x * 0.35, y * 0.35)], s);
            }
        }
        Power::Cannon => {
            p.circle_stroke(c, r * 0.85, s);
            p.circle_filled(c, r * 0.42, color);
        }
        Power::Laser => {
            line(vec![at(-0.85, 0.85), at(0.5, -0.5)]);
            for k in 0..4 {
                let d = Vec2::angled(k as f32 * TAU / 4.0);
                p.line_segment([at(0.55, -0.55) + d * r * 0.12, at(0.55, -0.55) + d * r * 0.45], s);
            }
        }
        Power::Lightning => {
            line(vec![at(0.3, -1.0), at(-0.4, 0.1), at(0.3, -0.05), at(-0.3, 1.0)]);
        }
        Power::Double => {
            p.text(c, Align2::CENTER_CENTER, "x2", strong(r * 1.35), color);
        }
    }
}

/// A distinct shape for each marble colour, for anyone who finds the colours hard to tell apart.
pub fn symbol(p: &Painter, c: u8, at: Pos2, r: f32) {
    let (ink, edge) = (Color32::from_white_alpha(245), Color32::from_black_alpha(190));
    let poly = |n: usize, turn: f32, inner: f32| -> Vec<Pos2> {
        let m = if inner > 0.0 { n * 2 } else { n };
        (0..m)
            .map(|i| {
                let k = if inner > 0.0 && i % 2 == 1 { inner } else { 1.0 };
                at + Vec2::angled(i as f32 * TAU / m as f32 + turn) * r * k
            })
            .collect()
    };
    let draw = |v: Vec<Pos2>| {
        p.add(Shape::closed_line(v.clone(), Stroke::new(r * 0.62, edge)));
        p.add(Shape::closed_line(v, Stroke::new(r * 0.32, ink)));
    };
    match c {
        0 => draw(poly(20, 0.0, 0.0)),
        1 => draw(poly(3, -PI / 2.0, 0.0)),
        2 => draw(poly(4, PI / 4.0, 0.0)),
        3 => {
            for s in [(r * 0.62, edge), (r * 0.32, ink)] {
                p.line_segment([at - vec2(r, 0.0), at + vec2(r, 0.0)], Stroke::new(s.0, s.1));
                p.line_segment([at - vec2(0.0, r), at + vec2(0.0, r)], Stroke::new(s.0, s.1));
            }
        }
        4 => draw(poly(5, -PI / 2.0, 0.45)),
        _ => {
            for s in [(r * 0.62, edge), (r * 0.32, ink)] {
                p.line_segment([at - vec2(r, 0.0), at + vec2(r, 0.0)], Stroke::new(s.0, s.1));
            }
        }
    }
}

/// The parts of a running level drawn by the interface, over the board (board.rs):
/// the marks on marbles, and the words that float up.
pub fn draw(p: &Painter, v: &View, g: &Game, fx: &Fx, symbols: bool) {
    let (time, k) = (fx.clock, v.scale);
    let v = &v.shaken(fx);
    for t in &g.tracks {
        for q in &t.balls {
            let open = t.path.openness(q.s);
            if open < 0.6 || (q.power.is_none() && !symbols) || q.s < D * 0.4 {
                continue;
            }
            let mut at = t.path.at(q.s);
            if q.grow < 1.0 {
                at = q.from + (at - q.from) * smooth(0.0, 1.0, q.grow);
            }
            let at = v.to(at);
            match q.power {
                Some((pw, left)) => power_icon(p, pw, at, 6.4 * k, fade(mix(power_color(pw), [1.0; 3], 0.6), blink(left, time))),
                None => symbol(p, q.c, at, 6.0 * k),
            }
        }
    }
    if symbols && g.load == Load::Marble {
        let d = g.dir * (crate::board::MUZZLE - crate::board::kick(g) * 7.0);
        symbol(p, g.cur, v.to(g.pos + d), 6.0 * k);
        symbol(p, g.next, v.to(g.pos + g.dir * crate::board::SLOT), 4.0 * k);
    }
    for n in &fx.notes {
        let u = n.t / n.life;
        let f = smooth(0.0, 0.08, u) * smooth(1.0, 0.65, u);
        let pop = 1.0 + 0.35 * smooth(0.14, 0.0, u);
        // whole sizes only: every new size has to be drawn into the font texture
        let font = title_font((n.size * k * pop / 2.0).round().max(6.0) * 2.0);
        let mut at = v.to(n.p) + vec2(0.0, n.dy * k);
        let w = p.layout_no_wrap(n.text.clone(), font.clone(), Color32::WHITE).size().x / 2.0 + 8.0;
        let c = p.clip_rect();
        at.x = at.x.clamp(c.left() + w, (c.right() - w).max(c.left() + w));
        shade_text(p, at, Align2::CENTER_CENTER, &n.text, font, fade(n.c, f), f);
    }
}

/// A power about to fade flickers.
pub fn blink(left: f32, time: f32) -> f32 {
    if left < 3.0 { 0.45 + 0.55 * (time * 12.0).sin().abs() } else { 1.0 }
}

/// Text with a soft dark edge so it stays readable on any floor.
pub fn shade_text(p: &Painter, at: Pos2, al: Align2, t: &str, f: FontId, c: Color32, alpha: f32) {
    let d = (f.size * 0.055).max(1.0);
    for (x, y) in [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d), (d, d * 1.6)] {
        p.text(at + vec2(x, y), al, t, f.clone(), Color32::from_black_alpha((120.0 * alpha) as u8));
    }
    p.text(at, al, t, f, c);
}
