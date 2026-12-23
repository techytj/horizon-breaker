//! Draws a running level with Horizon Breaker's art: the sky bent around each black
//! hole, the monorail, the meteors on it, the cannon, the bosses, light and sparks.
//! Everything that doesn't change in a level is built once, and what does is drawn in
//! as few draw calls as possible.
use crate::bosses::{BossKind, Pose};
use crate::draw::{glow, rail_mesh, shadow_mesh, skip, Lane, STEP};
use crate::game::{Game, Hex, Load, Phase, Power, ROCKET_TURN, SHIELD_OPEN, SHIELD_R};
use crate::level::*;
use crate::levels::LevelId;
use crate::path::{Mount, Path, D};
use crate::rng::Rng;
use crate::tex::{draw_marble, draw_marbles_batched, Tex};
use crate::view::{blink, load_color, power_color, Fx, Kind, View};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};
use std::sync::mpsc::{channel, Receiver};

/// How far from the cannon's middle the loaded and the waiting marble sit, field px.
pub const MUZZLE: f32 = crate::cannontex::MUZZLE;
pub const SLOT: f32 = crate::cannontex::SLOT_BALL * crate::cannontex::CANNON_HALF;
const DARK: Color = Color::new(0.10, 0.13, 0.18, 1.0);
const STEEL: Color = Color::new(0.62, 0.70, 0.80, 1.0);

/// Which boss guards each region.
pub const BOSSES: [BossKind; 6] = [BossKind::Kraken, BossKind::Titan, BossKind::Dreadnought, BossKind::Shardheart, BossKind::StarEater, BossKind::Tyrant];

/// How far back the cannon is kicked, 0 to 1.
pub fn kick(g: &Game) -> f32 {
    g.recoil * g.recoil
}

fn c3(c: [f32; 3], a: f32) -> Color {
    Color::new(c[0], c[1], c[2], a)
}
fn v2(p: egui::Pos2) -> Vec2 {
    vec2(p.x, p.y)
}

struct Track {
    lane: Lane,
    shadow: Vec<Mesh>,
    rail: Vec<Mesh>,
    /// Marbles past here are inside the event horizon.
    stop: f32,
    /// Meteors the lane dives through: picture, middle, half size.
    rocks: Vec<(usize, Vec2, f32)>,
    /// Cave mouths: where, and which way is in.
    mouths: Vec<(Vec2, Vec2)>,
}

impl Track {
    /// Everything is in the artwork's units: the field's divided by ART.
    fn new(path: &Path, n: usize) -> Track {
        let len = path.len() / ART;
        let count = (len / STEP) as usize + 1;
        let pts = (0..=count).map(|i| v2(path.at((i as f32 * STEP * ART).min(path.len()))) / ART).collect();
        let lane = Lane { pts, len, buried: path.tunnels.iter().map(|t| (t.0 / ART, t.1 / ART)).collect() };
        let tail = lane.tail();
        let (mut rocks, mut mouths) = (vec![], vec![]);
        for (k, &(a, b)) in lane.buried.iter().enumerate() {
            let (p, q) = (lane.at(a), lane.at(b));
            let mid = (p + q) / 2.0;
            let kind = (n * 7 + k * 3) % crate::rocktex::METEORS;
            let mut half = 0.0f32;
            for m in [p, q] {
                let d = m - mid;
                half = half.max((d.length() + R * 1.7) / crate::rocktex::meteor_edge(kind, d.y.atan2(d.x)).max(0.3));
            }
            rocks.push((kind, mid, half));
            mouths.push((p, lane.tangent(a)));
            mouths.push((q, -lane.tangent(b)));
        }
        let end = lane.at(lane.len);
        let mut stop = lane.len;
        while stop > 0.0 && lane.at(stop).distance(end) < 8.0 {
            stop -= STEP;
        }
        Track { shadow: shadow_mesh(&lane, tail), rail: rail_mesh(&lane, tail), lane, stop, rocks, mouths }
    }
}

pub struct Board {
    pub tex: Tex,
    tracks: Vec<Track>,
    built: Option<LevelId>,
    /// Which sky is up, and one on its way.
    sky: u64,
    coming: Option<(u64, (usize, usize), Receiver<Image>)>,
    size: (usize, usize),
    /// A finished sky on its way to the graphics chip, and the rows sent so far.
    sending: Option<(Texture2D, Image, usize)>,
    /// The ending, while it plays.
    pub cine: Option<crate::finale::Cinema>,
    t: f32,
}

impl Board {
    pub fn new(tex: Tex, sky: u64) -> Board {
        Board { tex, tracks: vec![], built: None, sky, coming: None, size: crate::space::backdrop_size(), sending: None, cine: None, t: 0.0 }
    }

    /// Ask for a sky: painted on another thread, then faded in.
    pub fn want_sky(&mut self, seed: u64, dt: f32) {
        self.t += dt;
        if self.coming.is_none() && self.tex.bg_prev.is_none() {
            let size = crate::space::backdrop_size();
            let grown = size.0 > self.size.0 * 5 / 4 || size.1 > self.size.1 * 5 / 4;
            let reshaped = (size.0 as f32 / size.1 as f32 - self.size.0 as f32 / self.size.1 as f32).abs() > 0.15;
            if seed != self.sky || grown || reshaped {
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    let _ = tx.send(crate::space::space_image_quietly(seed, size.0, size.1));
                });
                self.coming = Some((seed, size, rx));
            }
        }
        if let Some((_, _, rx)) = &self.coming {
            if let Ok(img) = rx.try_recv() {
                self.sending = Some((blank(&img), img, 0));
            }
        }
        // a whole sky is 8 MB: sent to the graphics chip a strip at a time, over a few
        // frames, so none of them runs late
        if let Some((tex, img, row)) = &mut self.sending {
            let (w, h) = (img.width as usize, img.height as usize);
            let n = 48.min(h - *row);
            let gl = unsafe { get_internal_gl() };
            gl.quad_context.texture_update_part(tex.raw_miniquad_id(), 0, *row as i32, w as i32, n as i32, &img.bytes[*row * w * 4..(*row + n) * w * 4]);
            *row += n;
            if *row == h {
                let new = tex.clone();
                self.sending = None;
                if let Some((seed, size, _)) = self.coming.take() {
                    (self.sky, self.size) = (seed, size);
                }
                self.tex.bg_prev = Some(std::mem::replace(&mut self.tex.bg, new));
                self.tex.bg_fade = 0.0;
            }
        }
        if self.tex.bg_prev.is_some() {
            self.tex.bg_fade += dt / 0.6;
            if self.tex.bg_fade >= 1.0 {
                self.tex.bg_prev = None;
            }
        }
    }

    /// Wait for the sky asked for (pictures and the first frame).
    pub fn settle(&mut self) {
        if let Some((seed, size, rx)) = self.coming.take() {
            if let Ok(img) = rx.recv() {
                self.tex.bg = crate::space::upload_space(&img);
                (self.sky, self.size) = (seed, size);
            }
        }
        self.tex.bg_prev = None;
    }

    /// The sky, filling the window. Returns where it landed and how solid it is.
    /// Where the sky lies on the screen, unmoved.
    fn sky_rect(&self) -> Rect {
        let (sw, sh, t) = (screen_width(), screen_height(), &self.tex.bg);
        let k = (sw / t.width()).max(sh / t.height());
        Rect::new((sw - t.width() * k) / 2.0, (sh - t.height() * k) / 2.0, t.width() * k, t.height() * k)
    }

    fn draw_sky(&self, drift: Vec2) -> (Rect, f32) {
        self.draw_sky_a(drift, 1.0)
    }

    fn draw_sky_a(&self, drift: Vec2, alpha: f32) -> (Rect, f32) {
        self.draw_sky_z(drift, alpha, if drift == Vec2::ZERO { 1.0 } else { 1.05 })
    }

    /// `zoom` leaves spare sky past the edges for it to drift by.
    fn draw_sky_z(&self, drift: Vec2, alpha: f32, zoom: f32) -> (Rect, f32) {
        let (sw, sh) = (screen_width(), screen_height());
        let place = |t: &Texture2D| {
            let k = (sw / t.width()).max(sh / t.height()) * zoom;
            let (w, h) = (t.width() * k, t.height() * k);
            Rect::new((sw - w) / 2.0 + drift.x * sw, (sh - h) / 2.0 + drift.y * sw, w, h)
        };
        let put = |t: &Texture2D, a: f32| {
            let r = place(t);
            draw_texture_ex(t, r.x, r.y, Color::new(1.0, 1.0, 1.0, a * alpha), DrawTextureParams { dest_size: Some(vec2(r.w, r.h)), ..Default::default() });
            r
        };
        if let Some(old) = &self.tex.bg_prev {
            put(old, 1.0);
        }
        let a = if self.tex.bg_prev.is_some() { self.tex.bg_fade } else { 1.0 };
        (put(&self.tex.bg, a), a)
    }

    /// The ending of the adventure, `t` seconds in.
    pub fn finale(&mut self, t: f32) {
        use crate::finale::*;
        if self.cine.is_none() {
            self.settle();
            self.cine = Some(Cinema::new());
        }
        let mut cine = self.cine.take().unwrap();
        cine.advance(t);
        let s = screen_width().min(screen_height());
        let mut sky = Rect::default();
        if t < SHATTER {
            let shake = Cinema::shake(t, s);
            sky = self.draw_sky_z(shake / screen_width(), 1.0, 1.0 + 0.05 * crate::art::smooth(0.0, 1.5, t)).0;
            if t >= FLASH {
                cine.capture(&self.tex.bg, sky);
            }
        } else if cine.captured().is_none() {
            // (jumped in past the burst, for pictures: cut the sky up anyway)
            sky = self.sky_rect();
            cine.capture(&self.tex.bg, sky);
        }
        if t >= SHATTER && self.sky == beyond_sky() && self.tex.bg_prev.is_none() {
            let a = crate::art::smooth(ARRIVE - 1.5, ARRIVE + 3.0, t) * (1.0 - 0.3 * crate::art::smooth(DEDICATION - 2.0, DEDICATION + 2.0, t));
            if a > 0.0 {
                sky = self.draw_sky_a(Vec2::ZERO, a).0;
            }
        }
        cine.draw(&self.tex, sky, t);
        self.cine = Some(cine);
    }

    /// Behind the menus: the sky, and on the title screen a black hole swallowing meteors.
    pub fn menu(&self, hole: Option<(Vec2, f32)>, calm: bool) {
        let drift = if calm { Vec2::ZERO } else { vec2((self.t * 0.05).sin(), (self.t * 0.04).cos()) * 0.012 };
        let (sky, a) = self.draw_sky(drift);
        let Some((c, size)) = hole else {
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.01, 0.02, 0.05, 0.45));
            return;
        };
        let (tex, t) = (&self.tex, self.t + 40.0);
        crate::blackhole::draw_lens(&tex.lens_mat, &tex.bg, sky, c, size * 0.42, 0.5, a);
        let sc = size / 190.0;
        crate::blackhole::draw_disk(&tex.hole, &tex.glow, c, sc, t * 0.7, 0.0);
        // meteors on tilted orbits: the far half behind the hole, the near half in front
        let orbit = |k: usize| {
            let k = k as f32;
            let r = size * (0.60 + 0.135 * (k % 4.0));
            let ang = k * 2.399 + t * 0.30 / (0.6 + 0.135 * (k % 4.0)).powf(1.5);
            let (x, y) = (ang.cos() * r, ang.sin() * r * 0.40);
            let (s, cs) = (-0.24f32).sin_cos();
            (c + vec2(x * cs - y * s, x * s + y * cs), ang.sin(), ang)
        };
        let half = |near: bool| {
            let mut list = vec![];
            for k in 0..11 {
                // a tail of dust along its orbit
                let (p, z, ang) = orbit(k);
                if (z > 0.0) != near {
                    continue;
                }
                let r = size * [0.060, 0.044, 0.074, 0.052, 0.066][k % 5] * (1.0 + 0.22 * z);
                let q = Quat::from_rotation_z(ang) * Quat::from_rotation_y(-t * (0.5 + 0.1 * (k % 3) as f32)) * Quat::from_rotation_x(k as f32);
                list.push((k % 6, p, r, q, 0.72 + 0.28 * z.max(0.0) + 0.14 * (1.0 + z.min(0.0))));
            }
            list.sort_by(|a, b| a.2.total_cmp(&b.2));
            draw_marbles_batched(tex, &list);
        };
        half(false);
        crate::blackhole::draw_horizon(&tex.hole, &tex.glow, c, sc, t * 0.7, 0.0);
        half(true);
    }

    /// The level itself.
    /// `pull` is the ending's clock (below 0) while the last level falls into its black hole.
    pub fn draw(&mut self, v: &View, g: &Game, fx: &Fx, pull: Option<f32>) {
        // the last boss: get the ending ready as the level opens, so nothing stalls when it starts
        let mut cine = g.last.then(|| self.cine.take().unwrap_or_else(crate::finale::Cinema::new));
        if let (Some(c), Some(t)) = (&mut cine, pull) {
            c.take_over(fx.clock, t);
        }
        self.level(v, g, fx, cine.as_ref().zip(pull));
        self.cine = cine;
    }

    fn level(&mut self, v: &View, g: &Game, fx: &Fx, pull: Option<(&crate::finale::Cinema, f32)>) {
        if self.built != Some(g.level.id) {
            self.built = Some(g.level.id);
            self.tracks = g.tracks.iter().enumerate().map(|(i, t)| Track::new(&t.path, g.level.id.stop() + i)).collect();
        }
        let tex = &self.tex;
        let time = fx.clock;
        let v = &v.shaken(fx);
        let k = v.scale;
        // the artwork's scale, and field to screen
        let sc = k * ART;
        let art = |p: Vec2| vec2(v.origin.x, v.origin.y) + p * sc;
        let (sw, sh) = (screen_width(), screen_height());
        let danger = fx.open;

        let (sky, a) = if skip("sky") { (Rect::default(), 0.0) } else { self.draw_sky(Vec2::ZERO) };
        if let (Some((cine, t)), Some(track)) = (pull, self.tracks.first()) {
            let from = (art(track.lane.at(track.lane.len)), sc);
            cine.pull(tex, sky, from, danger, t, |m| {
                unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
                self.pieces(v, g, fx, true);
                unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
            });
            return;
        }
        for (i, t) in self.tracks.iter().enumerate() {
            let swirl = 0.35 + 0.5 * danger + 0.06 * (time * 0.7 + i as f32).sin();
            if !skip("lens") {
                crate::blackhole::draw_lens(&tex.lens_mat, &tex.bg, sky, art(t.lane.at(t.lane.len)), (64.0 + 24.0 * danger) * sc, swirl, a);
            }
        }
        if danger > 0.02 {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.8, 0.05, 0.05, danger * (0.09 + 0.07 * (time * 8.0).sin())));
        }

        self.pieces(v, g, fx, false);
    }

    /// Everything in the level but the sky; `falling` leaves out the black hole too.
    fn pieces(&self, v: &View, g: &Game, fx: &Fx, falling: bool) {
        let tex = &self.tex;
        let time = fx.clock;
        let k = v.scale;
        let sc = k * ART;
        let at = |p: egui::Pos2| v2(v.to(p));
        let art = |p: Vec2| vec2(v.origin.x, v.origin.y) + p * sc;
        let (sw, sh) = (screen_width(), screen_height());
        let danger = if falling { 0.0 } else { fx.open };

        let meshes = |pick: &dyn Fn(&Track) -> &Vec<Mesh>, t: &Track| {
            unsafe { get_internal_gl() }.quad_gl.push_model_matrix(Mat4::from_translation(vec3(v.origin.x, v.origin.y, 0.0)) * Mat4::from_scale(vec3(sc, sc, 1.0)));
            for m in pick(t) {
                draw_mesh(m);
            }
            unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        };
        if !skip("track") {
            for t in &self.tracks {
                meshes(&|t| &t.shadow, t);
            }
            for t in &self.tracks {
                for &(kind, c, half) in &t.rocks {
                    let (pic, c, size) = (&tex.rocks.meteors[kind], art(c), half * 2.0 * sc);
                    let put = |p: Vec2, size: f32, col: Color| draw_texture_ex(pic, p.x - size / 2.0, p.y - size / 2.0, col, DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
                    put(c + vec2(8.0, 13.0) * sc, size * 1.04, Color::new(0.0, 0.0, 0.0, 0.45));
                    put(c, size, Color::new(0.95, 0.97, 1.0, 1.0));
                }
            }
            // under every rail, so the lane on top crosses unbroken
            for &(p, d) in self.tracks.iter().flat_map(|t| &t.mouths) {
                mouth(p, d, sc, &art);
            }
        }
        for t in &self.tracks {
            if !falling && !skip("hole") {
                crate::blackhole::draw_disk(&tex.hole, &tex.glow, art(t.lane.at(t.lane.len)), sc, time, danger);
            }
            if !skip("rails") {
                meshes(&|t| &t.rail, t);
            }
        }

        self.stand(v, g, time);
        self.sight(v, g, time);
        if !skip("balls") {
            self.chain(v, g, time);
        }
        for (ti, t) in self.tracks.iter().enumerate() {
            if !skip("gate") {
                crate::gate::draw_gate(&tex.gate, &tex.glow, art(t.lane.at(0.0)), sc, time);
                if let Some(&ice) = g.gate_ice.get(ti).filter(|t| **t > 0.0) {
                    crate::gate::draw_ice(&tex.gate, &tex.glow, art(t.lane.at(0.0)), sc, time, ice);
                }
            }
            if !falling && !skip("horizon") {
                let p = art(t.lane.at(t.lane.len));
                crate::blackhole::draw_horizon(&tex.hole, &tex.glow, p, sc, time, danger);
                if let Some(&ice) = g.hole_ice.get(ti).filter(|t| **t > 0.0) {
                    crate::gate::draw_ice(&tex.gate, &tex.glow, p, sc * 1.15, time, ice);
                }
            }
        }
        if danger > 0.02 {
            // the edges of the screen glow red as the chain closes in
            let a = danger * (0.30 + 0.18 * (time * 7.0).sin());
            for i in 0..10 {
                let w = sh * 0.011;
                let o = i as f32 * w;
                let c = Color::new(1.0, 0.08, 0.10, a * (1.0 - i as f32 / 10.0).powi(2));
                draw_rectangle(0.0, o, sw, w, c);
                draw_rectangle(0.0, sh - o - w, sw, w, c);
                draw_rectangle(o, 0.0, w, sh, c);
                draw_rectangle(sw - o - w, 0.0, w, sh, c);
            }
        }

        if let Some((c, left)) = g.comet {
            let (p, f) = (at(c), (left * 2.0).min(1.0));
            let bob = 1.0 + 0.08 * (time * 6.0).sin();
            glow(tex, p, 150.0 * k * bob, Color::new(0.35, 0.75, 1.0, 0.75 * f));
            draw_marble(tex, 5, p, 13.0 * k * bob, time * 1.6, f);
            glow(tex, p, 52.0 * k * bob, Color::new(0.85, 0.97, 1.0, 0.75 * f));
            for i in 0..2 {
                let r = (21.0 + 6.0 * ((time * 1.3 + i as f32 * 0.5) % 1.0)) * k;
                draw_circle_lines(p.x, p.y, r, 1.4 * k, Color::new(0.62, 0.91, 1.0, 0.5 * f * (1.0 - (time * 1.3 + i as f32 * 0.5) % 1.0)));
            }
        }
        self.boss(v, g, time);
        self.cannon(v, g, time);
        for q in &g.shots {
            if q.p.distance(g.pos) < MUZZLE - 6.0 {
                continue; // still inside the barrel
            }
            let p = at(q.p);
            let d = vec2(q.v.x, q.v.y).normalize_or_zero();
            if q.kind == Load::Marble {
                draw_marble(tex, q.c as usize, p, D * 0.5 * k, time * 9.0, 1.0);
            } else {
                self.orb(q.kind, p, d, k, time);
            }
        }
        if !skip("sparks") {
            self.light(v, fx);
        }
    }

    /// What the cannon stands on: a rail to slide along, or two pads to hop between.
    fn stand(&self, v: &View, g: &Game, time: f32) {
        let k = v.scale;
        let at = |x: f32, y: f32| v2(v.to(egui::pos2(x, y)));
        let (a, b, lit) = match g.level.mount {
            Mount::Rail { y, x0, x1 } => (at(x0 - 22.0, y), at(x1 + 22.0, y), vec2(0.0, -1.5) * k),
            Mount::Column { x, y0, y1 } => (at(x, y0 - 22.0), at(x, y1 + 22.0), vec2(-1.5, 0.0) * k),
            Mount::Twin(a, b) => {
                for (i, p) in [a, b].into_iter().enumerate() {
                    crate::padtex::draw_pad(&self.tex, at(p.x, p.y), 56.0 * k, i == g.twin, i, time);
                }
                return;
            }
            _ => return,
        };
        draw_line(a.x, a.y + 5.0 * k, b.x, b.y + 5.0 * k, 13.0 * k, Color::new(0.0, 0.0, 0.0, 0.4));
        draw_line(a.x, a.y, b.x, b.y, 10.0 * k, DARK);
        let (p, q) = (a + lit, b + lit);
        draw_line(p.x, p.y, q.x, q.y, 4.0 * k, STEEL);
        draw_line(a.x - lit.x, a.y - lit.y, b.x - lit.x, b.y - lit.y, 1.2 * k, Color::new(0.45, 0.82, 1.0, 0.8));
        for p in [a, b] {
            draw_circle(p.x, p.y, 10.0 * k, DARK);
            draw_circle(p.x, p.y, 7.0 * k, STEEL);
            draw_circle(p.x, p.y, 2.6 * k, Color::new(0.66, 0.91, 1.0, 1.0));
        }
    }

    fn sight(&self, v: &View, g: &Game, time: f32) {
        if !matches!(g.phase, Phase::Play | Phase::Intro) || g.jam > 0.0 {
            return;
        }
        let (p, k) = (v2(v.to(g.pos)), v.scale);
        let strong = g.aim > 0.0;
        let c = if g.load == Load::Marble { crate::art::MARBLE[g.cur as usize][2] } else { load_color(g.load) };
        let turns: &[f32] = if g.load == Load::Rockets { &[0.0, -ROCKET_TURN, ROCKET_TURN] } else { &[0.0] };
        for a in turns {
            let way = egui::Vec2::angled(g.dir.angle() + a);
            let d = vec2(way.x, way.y);
            let hit = g.ray(g.pos, way).map_or(900.0, |h| h.0);
            let reach = hit.min(if strong { 900.0 } else { 230.0 });
            let mut x = 78.0 + (time * 40.0) % 16.0;
            while x < reach {
                let f = if strong { 0.9 } else { 0.7 * (1.0 - x / 240.0) };
                let q = p + d * x * k;
                draw_circle(q.x, q.y, if strong { 2.5 } else { 2.0 } * k, c3(c, f));
                x += 16.0;
            }
            if strong && hit < 900.0 {
                let q = p + d * hit * k;
                draw_circle_lines(q.x, q.y, D * 0.5 * k, 1.8 * k, c3(c, 0.95));
            }
        }
    }

    fn chain(&self, v: &View, g: &Game, time: f32) {
        let k = v.scale;
        let r = D * 0.5 * k;
        for (t, art) in g.tracks.iter().zip(&self.tracks) {
            let len = t.path.len();
            let mut list = Vec::with_capacity(t.balls.len());
            let mut powers = vec![];
            for q in &t.balls {
                let fade = t.path.openness(q.s) * ((q.s + D * 0.5) / D).clamp(0.0, 1.0);
                if fade <= 0.01 || q.s / ART > art.stop {
                    continue;
                }
                let mut p = t.path.at(q.s);
                if q.grow < 1.0 {
                    let e = q.grow * q.grow * (3.0 - 2.0 * q.grow);
                    p = q.from + (p - q.from) * e;
                }
                let p = v2(v.to(p));
                let sink = ((len - q.s) / (2.0 * D)).clamp(0.0, 1.0);
                let rr = r * (0.4 + 0.6 * sink);
                // it rolls the way the lane runs; its own offset turns it about all axes
                let turn = Quat::from_rotation_z(t.path.dir(q.s).angle()) * Quat::from_rotation_y(-q.s / (D * 0.5)) * Quat::from_rotation_x(q.spin) * Quat::from_rotation_z(q.spin * 1.7);
                draw_circle(p.x + 2.0 * k, p.y + 4.0 * k, rr, Color::new(0.0, 0.0, 0.0, 0.35 * fade));
                list.push((q.c as usize, p, rr, turn, fade));
                if let Some((pw, left)) = q.power {
                    powers.push((pw, left, p, rr, fade, q.c as usize));
                }
            }
            draw_marbles_batched(&self.tex, &list);
            // a power is a badge in its meteor's own colour, so it's plain what to match
            for (pw, left, p, rr, fade, colour) in powers {
                let (m, on) = (pal(colour), blink(left, time));
                glow(&self.tex, p, rr * (5.4 + 0.8 * (time * 5.0).sin()), Color::new(m.r, m.g, m.b, 0.9 * on * fade));
                crate::badge::draw_badge(&self.tex.badge, pw, colour, p, rr, fade, on);
            }
        }
    }

    /// A special shot, in the cannon or in flight.
    fn orb(&self, l: Load, p: Vec2, d: Vec2, k: f32, time: f32) {
        let tex = &self.tex;
        match l {
            Load::Cannon => {
                let size = vec2(44.0, 70.0) * k * (1.0 + 0.08 * (time * 40.0).sin());
                glow(tex, p, 115.0 * k, Color::new(1.0, 0.45, 0.1, 0.7));
                crate::tex::sprite(&tex.flame, p - d * size.y * 0.12, size, (-d.x).atan2(d.y), WHITE);
                glow(tex, p, 34.0 * k, Color::new(1.0, 0.95, 0.8, 0.9));
            }
            Load::Rockets => {
                let (side, size) = (d.perp(), vec2(20.0, 36.0) * k * (1.0 + 0.10 * (time * 50.0).sin()));
                glow(tex, p - d * 14.0 * k, 80.0 * k, Color::new(1.0, 0.55, 0.15, 0.75));
                crate::tex::sprite(&tex.flame, p - d * 24.0 * k, size, (-d.x).atan2(d.y), WHITE);
                let red = Color::new(0.90, 0.22, 0.16, 1.0);
                draw_triangle(p - d * 3.0 * k, p - d * 15.0 * k + side * 10.0 * k, p - d * 15.0 * k - side * 10.0 * k, red);
                let (tail, neck) = (p - d * 13.0 * k, p + d * 6.0 * k);
                draw_line(tail.x, tail.y, neck.x, neck.y, 10.5 * k, DARK);
                draw_line(tail.x, tail.y, neck.x, neck.y, 8.0 * k, Color::new(0.86, 0.90, 0.96, 1.0));
                draw_triangle(p + d * 17.0 * k, neck + side * 5.2 * k, neck - side * 5.2 * k, red);
                draw_circle(p.x, p.y, 2.2 * k, Color::new(0.35, 0.75, 1.0, 1.0));
            }
            Load::Paint => {
                // runs through the colours: it takes on that of the marble it hits
                let i = (time * 9.0) as usize % 5;
                glow(tex, p, 96.0 * k, c3(crate::art::MARBLE[i][2], 0.85));
                draw_marble(tex, i, p, D * 0.5 * k, time * 9.0, 1.0);
            }
            _ => {
                glow(tex, p, 100.0 * k, Color::new(0.35, 0.6, 1.0, 0.75));
                crate::tex::sprite(&tex.plasma, p, vec2(46.0, 46.0) * k * (1.0 + 0.06 * (time * 23.0).sin()), time * 3.0, WHITE);
            }
        }
    }

    fn cannon(&self, v: &View, g: &Game, time: f32) {
        let tex = &self.tex;
        let (p, d, k) = (v2(v.to(g.pos)), vec2(g.dir.x, g.dir.y), v.scale);
        let jam = g.jam > 0.0;
        let c = if jam { Color::new(1.0, 0.3, 0.2, 0.4) } else if g.load != Load::Marble { c3(load_color(g.load), 0.45) } else { Color::new(0.4, 0.6, 1.0, 0.25) };
        glow(tex, p, 220.0 * k, c);
        let back = kick(g);
        let slot = (crate::cannontex::SLOT_W * crate::cannontex::CANNON_HALF + 2.5) * k;
        crate::cannontex::draw_cannon_with(&tex.cannon, p, d.y.atan2(d.x), k, SHOOTER_R, back, |q| match g.spare.power() {
            Some(pw) => crate::badge::draw_badge(&tex.badge, pw, g.spare_c as usize, q, slot, 1.0, 1.0),
            None => draw_marble(tex, g.next as usize, q, slot, 0.0, 1.0),
        });
        let m = p + d * (MUZZLE - back * 7.0) * k;
        if back > 0.3 {
            glow(tex, m + d * 10.0 * k, 90.0 * k * back, Color::new(0.7, 0.9, 1.0, 0.6 * back));
        }
        if let Some(pw) = g.load.power() {
            // a special shot: the badge of the marble it came from
            let r = D * 0.56 * k;
            glow(tex, m, 84.0 * k, c3(load_color(g.load), 0.6 + 0.15 * (time * 5.0).sin()));
            crate::badge::draw_badge(&tex.badge, pw, g.load_c as usize, m, r, 1.0, 1.0);
            if let Load::Laser(n) = g.load {
                // how many beams are left
                let q = m + vec2(0.95, 0.95) * r;
                draw_circle(q.x, q.y, 9.5 * k, c3(load_color(g.load), 1.0));
                draw_circle(q.x, q.y, 8.2 * k, Color::new(0.04, 0.06, 0.10, 1.0));
                crate::tex::text_mid(tex, &n.to_string(), q, 13.0 * k, WHITE);
            }
        } else if matches!(g.phase, Phase::Play | Phase::Intro) {
            let ready = 1.0 - (g.reload / 0.19).clamp(0.0, 1.0);
            draw_marble(tex, g.cur as usize, m, D * 0.5 * k * (0.6 + 0.4 * ready), 0.0, 1.0);
        }
        // what's affecting the cannon, as rings that run down
        let mut r = 64.0;
        for (left, full, c) in [
            (g.aim, 12.0, power_color(Power::Aim)),
            (g.slow, 8.0, power_color(Power::Slow)),
            (g.double, 14.0, power_color(Power::Double)),
            (g.drag, 5.0, [0.66, 0.86, 1.0]),
            (g.scramble, 4.5, [1.0, 0.60, 0.88]),
            (g.jam, 1.5, [1.0, 0.69, 0.25]),
        ] {
            if left > 0.0 {
                let f = (left / full).min(1.0);
                arc(p, r * k, -PI / 2.0, f * TAU, 5.5 * k, Color::new(0.02, 0.03, 0.06, 0.55));
                arc(p, r * k, -PI / 2.0, f * TAU, 2.8 * k, c3(c, 0.95));
                r += 6.5;
            }
        }
        if jam {
            for i in 0..5 {
                let a = time * 5.0 + i as f32 * TAU / 5.0;
                let q = p + vec2(a.cos() * 36.0, a.sin() * 36.0) * k;
                glow(tex, q, 26.0 * k, Color::new(1.0, 0.7, 0.3, 0.9));
            }
        }
    }

    fn boss(&self, v: &View, g: &Game, time: f32) {
        let Some(b) = &g.boss else { return };
        let (tex, k) = (&self.tex, v.scale);
        let th = &crate::art::THEME[b.kind];
        for w in &b.shutters {
            let (p, q) = (v2(v.to(w.rect.min)), v2(v.to(w.rect.max)));
            let (s, c) = (q - p, (p + q) / 2.0);
            let upright = s.y > s.x;
            if w.hp == 0 {
                // where it will grow back
                let f = 1.0 - (w.regrow / 11.0).clamp(0.0, 1.0);
                let s = if upright { vec2(3.0 * k, s.y * f) } else { vec2(s.x * f, 3.0 * k) };
                draw_rectangle(c.x - s.x / 2.0, c.y - s.y / 2.0, s.x, s.y, c3(th.glow, 0.4));
                continue;
            }
            let m = if w.hp > 1 { 1.0 } else { 0.66 };
            draw_rectangle(p.x + 4.0 * k, p.y + 7.0 * k, s.x, s.y, Color::new(0.0, 0.0, 0.0, 0.4));
            draw_rectangle(p.x, p.y, s.x, s.y, Color::new(0.12, 0.15, 0.21, 1.0));
            let i = 1.6 * k;
            draw_rectangle(p.x + i, p.y + i, s.x - i * 2.0, s.y - i * 2.0, Color::new(0.62 * m, 0.70 * m, 0.80 * m, 1.0));
            let i = 4.0 * k;
            draw_rectangle(p.x + i, p.y + i, s.x - i * 2.0, s.y - i * 2.0, Color::new(0.30 * m, 0.36 * m, 0.45 * m, 1.0));
            // a lit seam along the middle, and bolts
            let (a, z) = if upright { (vec2(c.x, p.y + 10.0 * k), vec2(c.x, q.y - 10.0 * k)) } else { (vec2(p.x + 10.0 * k, c.y), vec2(q.x - 10.0 * k, c.y)) };
            draw_line(a.x, a.y, z.x, z.y, 4.5 * k, c3(th.glow, 0.25 * m));
            draw_line(a.x, a.y, z.x, z.y, 1.6 * k, c3(th.glow, 0.95 * m));
            for e in [a, z] {
                draw_circle(e.x, e.y, 3.2 * k, Color::new(0.10, 0.13, 0.18, 1.0));
                draw_circle(e.x, e.y, 1.9 * k, STEEL);
            }
            if w.hp == 1 {
                let j = if upright { vec2(s.x * 0.5, 0.0) } else { vec2(0.0, s.y * 0.5) };
                let l = if upright { vec2(0.0, 5.0 * k) } else { vec2(5.0 * k, 0.0) };
                for (u, w) in [(c - j, c - j * 0.2 + l), (c - j * 0.2 + l, c + j * 0.3 - l), (c + j * 0.3 - l, c + j)] {
                    draw_line(u.x, u.y, w.x, w.y, 2.4 * k, Color::new(0.02, 0.02, 0.04, 0.95));
                }
            }
        }
        if b.hp <= 0.0 {
            return;
        }
        let p = v2(v.to(b.p));
        let (charge, recoil) = b.mood();
        let pose = Pose { p, sc: k, t: time, aim: v2(v.to(g.pos)), charge, recoil, enraged: b.phase == 2, flash: b.hurt, morph: 1.0, from: None };
        // the final boss changes shape with each phase
        let kind = if b.kind == 5 { [BossKind::StarEater, BossKind::Shardheart, BossKind::Tyrant][b.phase.min(2)] } else { BOSSES[b.kind] };
        crate::bosses::draw(kind, &tex.boss, &tex.glow, &pose, BOSS_R);
        if let Some(open) = b.shield {
            let (from, span) = (open + SHIELD_OPEN / 2.0, TAU - SHIELD_OPEN);
            let r = SHIELD_R * k;
            arc(p, r, from, span, 15.0 * k, c3(th.glow, 0.16));
            arc(p, r, from, span, 9.0 * k, Color::new(0.12, 0.15, 0.21, 0.95));
            arc(p, r, from, span, 6.0 * k, Color::new(0.62, 0.70, 0.80, 0.95));
            arc(p, r, from, span, 2.0 * k, c3(th.glow, 1.0));
            for a in [from, from + span] {
                let q = p + vec2(a.cos(), a.sin()) * r;
                glow(tex, q, 34.0 * k, c3(th.glow, 0.7));
                draw_circle(q.x, q.y, 7.0 * k, DARK);
                draw_circle(q.x, q.y, 5.0 * k, STEEL);
                draw_circle(q.x, q.y, 2.0 * k, c3(th.glow, 1.0));
            }
        }
        for q in &b.shots {
            let c = match q.hex {
                Hex::Jam => [1.0, 0.60, 0.22],
                Hex::Scramble => [1.0, 0.50, 0.86],
                Hex::Drag => [0.55, 0.82, 1.0],
            };
            for i in 1..5 {
                let o = v2(v.to(q.p - q.v * 0.028 * i as f32));
                glow(tex, o, (58.0 - 8.0 * i as f32) * k, c3(c, 0.45 - 0.08 * i as f32));
            }
            let o = v2(v.to(q.p));
            glow(tex, o, 78.0 * k, c3(c, 0.9));
            crate::tex::sprite(&tex.plasma, o, vec2(34.0, 34.0) * k, q.t * 4.0, c3(crate::art::mix(c, [1.0; 3], 0.35), 1.0));
            draw_circle(o.x, o.y, 5.0 * k, c3(crate::art::mix(c, [1.0; 3], 0.75), 1.0));
        }
    }

    /// Beams, bolts and sparks: one mesh for every glow on screen.
    fn light(&self, v: &View, fx: &Fx) {
        let (tex, k) = (&self.tex, v.scale);
        for q in &fx.lines {
            let f = (1.0 - q.t / 0.3).max(0.0);
            let (a, b) = (v2(v.to(q.a)), v2(v.to(q.b)));
            let mut pts = vec![a];
            if q.jag {
                let mut r = Rng::new(q.seed + (q.t * 30.0) as u64);
                let n = ((b - a).length() / (22.0 * k)).max(2.0) as usize;
                let side = (b - a).normalize_or_zero().perp();
                pts.extend((1..n).map(|i| a.lerp(b, i as f32 / n as f32) + side * r.range(-9.0, 9.0) * k));
            }
            pts.push(b);
            for (w, c) in [(16.0, c3(q.c, 0.18 * f)), (9.0, c3(q.c, 0.45 * f)), (3.0, Color::new(1.0, 1.0, 1.0, 0.95 * f))] {
                for s in pts.windows(2) {
                    draw_line(s[0].x, s[0].y, s[1].x, s[1].y, w * k * (0.4 + 0.6 * f), c);
                }
            }
            glow(tex, b, 90.0 * k * f, c3(q.c, 0.8 * f));
        }
        let (mut vs, mut is) = (Vec::with_capacity(fx.bits.len() * 4), Vec::with_capacity(fx.bits.len() * 6));
        let mut quad = |p: Vec2, r: Vec2, c: Color| {
            let n = vs.len() as u16;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                vs.push(Vertex::new(p.x + x * r.x, p.y + y * r.y, 0.0, x * 0.5 + 0.5, y * 0.5 + 0.5, c));
            }
            is.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
        };
        for q in &fx.bits {
            let u = q.t / q.life;
            let r = (q.r0 + (q.r1 - q.r0) * (1.0 - (1.0 - u) * (1.0 - u))) * k;
            let p = v2(v.to(q.p));
            match q.kind {
                Kind::Spark => {
                    quad(p, Vec2::splat(r * 1.7), c3(q.c, 0.9 * (1.0 - u * u)));
                    quad(p, Vec2::splat(r * 0.7), Color::new(1.0, 1.0, 1.0, 1.0 - u * u));
                }
                Kind::Glow => quad(p, Vec2::splat(r * 1.3), c3(q.c, 0.85 * (1.0 - u))),
                Kind::Star => {
                    quad(p, vec2(r * 3.2, r * 0.45), c3(q.c, 1.0 - u));
                    quad(p, vec2(r * 0.45, r * 3.2), c3(q.c, 1.0 - u));
                }
                Kind::Ring => draw_circle_lines(p.x, p.y, r, 2.6 * k * (1.0 - u) + 0.6, c3(q.c, (1.0 - u) * 0.85)),
            }
        }
        if !vs.is_empty() {
            draw_mesh(&Mesh { vertices: vs, indices: is, texture: Some(tex.glow.clone()) });
        }
    }
}

/// Part of a ring, as joined strokes.
pub fn arc(c: Vec2, r: f32, from: f32, span: f32, w: f32, col: Color) {
    let n = ((span.abs() * r / 7.0) as usize).clamp(6, 90);
    let dot = |a: f32, r: f32| c + vec2(a.cos(), a.sin()) * r;
    let mut m = Mesh { vertices: Vec::with_capacity(n * 2 + 2), indices: Vec::with_capacity(n * 6), texture: None };
    for i in 0..=n {
        let a = from + span * i as f32 / n as f32;
        for e in [dot(a, r - w / 2.0), dot(a, r + w / 2.0)] {
            m.vertices.push(Vertex::new(e.x, e.y, 0.0, 0.0, 0.0, col));
        }
        if i < n {
            let k = i as u16 * 2;
            m.indices.extend([k, k + 1, k + 3, k, k + 3, k + 2]);
        }
    }
    draw_mesh(&m);
}

/// A cave mouth in a meteor: dark deepening inward, under a lip of lit rock.
fn mouth(p: Vec2, d: Vec2, sc: f32, art: &dyn Fn(Vec2) -> Vec2) {
    let o = p + d * R * 0.35;
    for k in 0..6 {
        let f = k as f32 / 5.0;
        let c = art(o + d * (5.0 * f));
        draw_circle(c.x, c.y, (R + 3.0 - 2.0 * f) * sc, Color::new(0.015, 0.012, 0.03, 0.6 + 0.4 * f));
    }
    let from = (-d).y.atan2(-d.x) - PI * 0.525;
    for (r, w, g, a) in [(R + 5.5, 5.0, 0.035, 0.9), (R + 5.0, 2.6, 0.31, 1.0), (R + 3.8, 0.9, 0.54, 1.0)] {
        arc(art(o), r * sc, from, PI * 1.05, w * sc, Color::new(g * 0.97, g, g * 1.1, a));
    }
}

/// An empty picture the size of `img`, to be filled in strips.
fn blank(img: &Image) -> Texture2D {
    let gl = unsafe { get_internal_gl() };
    let id = gl.quad_context.new_render_texture(miniquad::TextureParams { width: img.width as u32, height: img.height as u32, min_filter: miniquad::FilterMode::Linear, mag_filter: miniquad::FilterMode::Linear, ..Default::default() });
    Texture2D::from_miniquad_texture(id)
}

/// Draw something twice, on black and on white, to get a picture of it with clean
/// see-through edges for the menus (colours already multiplied by how solid they are).
pub fn bake(px: u32, paint: impl Fn(f32)) -> Texture2D {
    let shoot = |bg: Color| {
        let rt = render_target(px, px);
        let s = px as f32;
        let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, s, s));
        cam.render_target = Some(rt.clone());
        set_camera(&cam);
        clear_background(bg);
        paint(s);
        set_default_camera();
        rt.texture.get_texture_data()
    };
    let (dark, lite) = (shoot(BLACK), shoot(WHITE));
    let mut bytes = Vec::with_capacity((px * px * 4) as usize);
    for (a, b) in dark.bytes.chunks_exact(4).zip(lite.bytes.chunks_exact(4)) {
        let see = (0..3).map(|i| b[i].saturating_sub(a[i])).min().unwrap_or(0);
        bytes.extend([a[0], a[1], a[2], 255 - see]);
    }
    let t = Texture2D::from_rgba8(px as u16, px as u16, &bytes);
    t.set_filter(FilterMode::Linear);
    // shown anywhere from a card to a tiny life marker: smooth at every size
    let gl = unsafe { get_internal_gl() };
    let id = t.raw_miniquad_id();
    gl.quad_context.texture_generate_mipmaps(id);
    gl.quad_context.texture_set_min_filter(id, miniquad::FilterMode::Linear, miniquad::MipmapFilterMode::Linear);
    t
}
