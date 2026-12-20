//! Who is playing, and what they have won: the Players, Name and Victories screens.
use super::*;
use crate::save::{self, NAME, PLAYERS};
use crate::victory::{self, GROUPS};

/// A message that slides in when a victory is earned.
pub(super) enum Toast {
    One(usize),
    Many(usize),
}

const TOAST: f32 = 4.2;

/// The keys of the on-screen keyboard; the last row ends with two wide ones.
const ROWS: [&str; 4] = ["ABCDEFGHIJ", "KLMNOPQRST", "UVWXYZ0123", "456789"];

/// Capitals where a word starts, so a name looks right however it's typed.
fn tidy(name: &str) -> String {
    let mut start = true;
    name.chars()
        .map(|c| {
            let c = if start { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() };
            start = c == ' ';
            c
        })
        .collect()
}

fn add(name: &mut String, c: char) {
    // (no space at the start, and never two together)
    if name.chars().count() < NAME && !(c == ' ' && (name.is_empty() || name.ends_with(' '))) {
        name.push(c);
        *name = tidy(name);
    }
}

/// The medal of a victory: a steel hexagon with the sign of its group. `far` is how much
/// of it is done, from 0 to 1.
fn medal(p: &Painter, c: Pos2, r: f32, group: usize, won: bool, far: f32) {
    let hexagon = |r: f32| -> Vec<Pos2> { (0..6).map(|i| c + Vec2::angled(-PI / 2.0 + i as f32 * TAU / 6.0) * r).collect() };
    // a bevelled rim: each edge lit by which way it faces
    for i in 0..6 {
        let (a, b) = (i as f32, i as f32 + 1.0);
        let at = |k: f32, r: f32| c + Vec2::angled(-PI / 2.0 + k * TAU / 6.0) * r;
        let lit = 0.5 + 0.5 * ((a + 0.5) * TAU / 6.0 - PI / 2.0 + 2.2).cos();
        let metal = if won { mix(hex(0x4C6C8C), hex(0xF1FAFF), lit) } else { mix(hex(0x1B2436), hex(0x46546E), lit) };
        p.add(Shape::convex_polygon(vec![at(a, r), at(b, r), at(b, r * 0.84), at(a, r * 0.84)], col(metal), Stroke::NONE));
    }
    p.add(Shape::convex_polygon(hexagon(r * 0.84), col(if won { hex(0x10365C) } else { hex(0x0A101C) }), Stroke::NONE));
    if won {
        p.add(Shape::convex_polygon(hexagon(r * 0.66), fade(hex(0x2C78B4), 0.45), Stroke::NONE));
    } else if far > 0.0 {
        // how far along, as an arc
        let n = (far * 40.0).ceil().max(2.0) as usize;
        let arc = (0..=n).map(|i| c + Vec2::angled(-PI / 2.0 + i as f32 / n as f32 * far * TAU) * r * 0.62).collect();
        p.add(Shape::line(arc, Stroke::new(r * 0.07, fade(ICE, 0.75))));
    }
    let ink = if won { col(hex(0xEAF8FF)) } else { fade(DIM, 0.55) };
    let s = r * 0.40;
    let line = Stroke::new(r * 0.09, ink);
    match group {
        0 => star(p, c, s * 1.05, ink),
        1 => {
            p.circle_stroke(c, s * 0.68, line);
            p.circle_filled(c, s * 0.18, ink);
            for i in 0..4 {
                let d = Vec2::angled(i as f32 * PI / 2.0) * s;
                p.line_segment([c + d * 0.5, c + d * 1.12], line);
            }
        }
        2 => {
            let at = |x: f32, y: f32| c + vec2(x, y) * s;
            p.add(Shape::convex_polygon(vec![at(0.25, -1.15), at(0.12, 0.12), at(-0.65, 0.12)], ink, Stroke::NONE));
            p.add(Shape::convex_polygon(vec![at(-0.25, 1.15), at(-0.12, -0.12), at(0.65, -0.12)], ink, Stroke::NONE));
        }
        3 => {
            p.circle_stroke(c, s * 0.95, line);
            p.line_segment([c, c - vec2(0.0, s * 0.62)], line);
            p.line_segment([c, c + vec2(s * 0.45, s * 0.22)], line);
        }
        _ => {
            p.circle_filled(c, s * 0.62, ink);
            let ring = (0..=36)
                .map(|i| {
                    let (y, x) = (i as f32 / 36.0 * TAU).sin_cos();
                    c + egui::emath::Rot2::from_angle(-0.4) * vec2(x * s * 1.25, y * s * 0.36)
                })
                .collect();
            p.add(Shape::line(ring, Stroke::new(r * 0.07, ink)));
        }
    }
}

impl App {
    // ----- keeping everyone's progress -----

    pub(super) fn store(&mut self) {
        self.players.saves[self.slot] = Some(self.save.clone());
        if let Some(d) = self.keep() {
            self.save.store(&d, self.slot);
        }
    }

    /// Where to save, or nowhere for pictures and tests.
    fn keep(&self) -> Option<std::path::PathBuf> {
        if self.opts.shot.is_none() && !self.opts.unlock { save::folder() } else { None }
    }

    /// Hand the game to another player (a new one if the place is empty).
    fn switch(&mut self, slot: usize) {
        self.store();
        let old = self.save.clone();
        self.slot = slot;
        // (a new player starts with the sound and picture as they are)
        let new = || Save { music: old.music, sfx: old.sfx, glass: old.glass, calm: old.calm, ..Save::default() };
        self.save = self.players.saves[slot].clone().unwrap_or_else(new);
        self.save.fullscreen = old.fullscreen;
        self.run_score = self.save.run_score;
        self.run_time = 0.0;
        self.world = (self.save.open / 11).min(WORLDS - 1);
        self.toasts.clear();
        self.audio.send(Msg::Volume { music: self.save.music, sfx: self.save.sfx });
        self.store();
        if let Some(d) = self.keep() {
            save::remember(&d, slot);
        }
        self.award();
    }

    fn erase(&mut self, slot: usize) {
        let Some(other) = (0..PLAYERS).find(|i| *i != slot && self.players.saves[*i].is_some()) else { return };
        if slot == self.slot {
            self.switch(other);
        }
        self.players.saves[slot] = None;
        if let Some(d) = self.keep() {
            // (note who is playing first: it also marks the folder as in use)
            save::remember(&d, self.slot);
            save::remove(&d, slot);
        }
    }

    // ----- earning victories -----

    /// Hand out any victories just earned.
    pub(super) fn award(&mut self) {
        if self.opts.bench {
            return;
        }
        let new = victory::award(&mut self.save);
        if new.is_empty() {
            return;
        }
        if new.len() > 3 {
            self.toasts.push_back(Toast::Many(new.len()));
        } else {
            self.toasts.extend(new.into_iter().map(Toast::One));
        }
        self.store();
    }

    pub(super) fn toast(&mut self, ui: &Ui, r: Rect, dt: f32) {
        let Some(t) = self.toasts.front() else { return };
        if self.toast_t == 0.0 {
            self.audio.play(Sfx::Star, 1.0, 1.0);
        }
        self.toast_t += dt;
        let t0 = self.toast_t;
        let u = unit(r);
        let (head, name, group) = match *t {
            Toast::One(i) => ("Victory", victory::ALL[i].name.to_string(), i / 10),
            Toast::Many(n) => ("Victories", format!("{n} earned so far"), 0),
        };
        let show = smooth(0.0, 0.35, t0) * (1.0 - smooth(TOAST - 0.35, TOAST, t0));
        // in a game: down over the Horizon bar, where there's never a marble to hide;
        // in the menus: the top right corner
        let play = self.screen == Screen::Play;
        let size = vec2(286.0, if play { 56.0 } else { 66.0 }) * u;
        let out = (size.y + 24.0 * u) * (1.0 - show);
        let at = if play { pos2(r.center().x - size.x / 2.0, r.top() + 4.0 * u - out) } else { pos2(r.right() - 16.0 * u - size.x, r.top() + 12.0 * u - out) };
        let q = Rect::from_min_size(at, size);
        let p = ui.painter();
        panel(p, q, u, 0.95);
        let c = pos2(q.left() + 40.0 * u, q.center().y);
        sprite(p, self.a.glow.id(), c, 46.0 * u, 0.0, light(ICE, 0.35 + 0.35 * (1.0 - smooth(0.3, 1.3, t0))));
        medal(p, c, if play { 21.0 } else { 24.0 } * u, group, true, 1.0);
        let x = q.left() + 76.0 * u;
        p.text(pos2(x, q.center().y - 11.0 * u), Align2::LEFT_CENTER, head, body(13.0 * u), col(DIM));
        fit_text(p, pos2(x, q.center().y + 9.0 * u), Align2::LEFT_CENTER, &name, title_font(18.0 * u), col(ICE), q.right() - x - 14.0 * u);
        if t0 >= TOAST {
            self.toasts.pop_front();
            self.toast_t = 0.0;
        }
    }

    // ----- the Victories screen -----

    pub(super) fn victories(&mut self, ui: &mut Ui, r: Rect) {
        let u = unit(r);
        let who = self.save.called(self.slot);
        let (area, back) = self.heading(ui, r, "Victories", &format!("{} of {} earned by {who}", victory::count(&self.save), victory::ALL.len()));
        if back {
            self.go(Screen::Title);
            return;
        }
        let w = area.width().min(900.0 * u);
        let (left, gap, h) = (area.center().x - w / 2.0, 8.0 * u, (44.0 * u).max(40.0));
        let tab = (w - gap * 4.0) / 5.0;
        for (i, g) in GROUPS.into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(left + i as f32 * (tab + gap), area.top()), vec2(tab, h));
            if self.button(ui, q, g, if i == self.group { Look::Main } else { Look::Glass }, true) {
                self.group = i;
            }
        }
        let q = Rect::from_min_max(pos2(left, area.top() + h + 12.0 * u), pos2(left + w, area.bottom()));
        panel(ui.painter(), q, u, 0.86);
        let inner = q.shrink2(vec2(22.0, 12.0) * u);
        let p = ui.painter();
        let cell = vec2(inner.width() / 2.0, inner.height() / 5.0);
        for (k, v) in victory::ALL.iter().skip(self.group * 10).take(10).enumerate() {
            // (down the first column, then the second: easiest first)
            let o = inner.min + vec2((k / 5) as f32 * cell.x, (k % 5) as f32 * cell.y);
            let (won, have) = (v.won(&self.save), v.have(&self.save));
            let far = have as f32 / v.goal as f32;
            let c = o + vec2(32.0 * u, cell.y / 2.0);
            if won {
                sprite(p, self.a.glow.id(), c, 48.0 * u, 0.0, light(ICE, 0.30));
            }
            medal(p, c, 25.0 * u, self.group, won, far);
            let x = o.x + 70.0 * u;
            let room = cell.x - 84.0 * u;
            let count = !won && v.goal > 1;
            let g = p.layout(v.about.into(), body(13.5 * u), if won { col(CREAM) } else { col(DIM) }, room);
            let tall = 24.0 * u + g.size().y + if count { 13.0 * u } else { 0.0 };
            let top = o.y + (cell.y - tall) / 2.0;
            p.text(pos2(x, top), Align2::LEFT_TOP, v.name, title_font(17.0 * u), if won { col(ICE) } else { col(CREAM) });
            let under = top + 24.0 * u + g.size().y;
            p.galley(pos2(x, top + 23.0 * u), g, Color32::WHITE);
            if count {
                let y = under + 9.0 * u;
                let n = p.text(pos2(x + room, y), Align2::RIGHT_CENTER, format!("{} / {}", commas(have), commas(v.goal)), strong(12.0 * u), col(DIM));
                let bar = [pos2(x, y), pos2(n.left() - 10.0 * u, y)];
                p.line_segment(bar, Stroke::new(4.0 * u, fade(DIM, 0.22)));
                if have > 0 {
                    p.line_segment([bar[0], pos2(bar[0].x + (bar[1].x - bar[0].x) * far, y)], Stroke::new(4.0 * u, col(ICE)));
                }
            }
        }
    }

    // ----- the Players screen -----

    pub(super) fn people(&mut self, ui: &mut Ui, r: Rect) {
        let u = unit(r);
        let (area, back) = self.heading(ui, r, "Players", "Everyone keeps their own progress");
        if back {
            if self.forget.take().is_none() {
                self.go(Screen::Title);
            }
            return;
        }
        let gap = 18.0 * u;
        let w = ((area.width() - gap * 2.0) / 3.0).min(300.0 * u);
        let tall = (430.0 * u).min(area.height());
        let left = area.center().x - (w * 3.0 + gap * 2.0) / 2.0;
        let h = (46.0 * u).max(42.0);
        let many = self.players.saves.iter().flatten().count() > 1;
        for i in 0..PLAYERS {
            let q = Rect::from_min_size(pos2(left + i as f32 * (w + gap), area.top() + (area.height() - tall) * 0.35), vec2(w, tall));
            let now = i == self.slot;
            panel(ui.painter(), q, u, 0.88);
            if now {
                ui.painter().rect_stroke(q, 16.0 * u, Stroke::new(2.0, fade(ICE, 0.9)), StrokeKind::Inside);
            }
            let row = |k: f32| Rect::from_min_size(pos2(q.left() + 20.0 * u, q.bottom() - 20.0 * u - h - k * (h + 10.0 * u)), vec2(w - 40.0 * u, h));
            let half = |k: usize| Rect::from_min_size(row(0.0).min + vec2(k as f32 * (w - 30.0 * u) / 2.0, 0.0), vec2((w - 50.0 * u) / 2.0, h));
            let face = pos2(q.center().x, q.top() + 74.0 * u);
            let p = ui.painter().clone();
            let saved = if now { Some(&self.save) } else { self.players.saves[i].as_ref() };
            let Some(s) = saved else {
                p.circle_filled(face, 38.0 * u, fade(hex(0x0A101C), 0.8));
                p.circle_stroke(face, 38.0 * u, Stroke::new(1.5 * u, fade(DIM, 0.4)));
                for d in [vec2(12.0, 0.0), vec2(0.0, 12.0)] {
                    p.line_segment([face - d * u, face + d * u], Stroke::new(3.0 * u, col(DIM)));
                }
                p.text(pos2(face.x, face.y + 64.0 * u), Align2::CENTER_CENTER, format!("Player {}", i + 1), title_font(22.0 * u), col(DIM));
                p.text(pos2(face.x, face.y + 92.0 * u), Align2::CENTER_CENTER, "Free", body(14.0 * u), col(DIM));
                if self.button(ui, row(0.0), "New player", Look::Glass, self.forget.is_none()) {
                    self.name.clear();
                    self.go(Screen::Name(i));
                    return;
                }
                continue;
            };
            let name = s.called(i);
            sprite(&p, self.a.glow.id(), face, 62.0 * u, 0.0, light(ICE, if now { 0.45 } else { 0.15 }));
            p.circle_filled(face, 38.0 * u, col(hex(0x10365C)));
            p.circle_stroke(face, 38.0 * u, Stroke::new(3.0 * u, col(if now { hex(0xD8F0FF) } else { hex(0x6C86A4) })));
            p.text(face, Align2::CENTER_CENTER, name.chars().next().unwrap_or('?'), title_font(36.0 * u), col(CREAM));
            fit_text(&p, pos2(face.x, face.y + 64.0 * u), Align2::CENTER_CENTER, &name, title_font(22.0 * u), col(ICE), w - 40.0 * u);
            let at = LevelId::from_stop(s.open).map(|l| l.label()).unwrap_or_default();
            let rows = [("Reached", at), ("Stars", format!("{} of 198", s.stars())), ("Victories", format!("{} of {}", victory::count(s), victory::ALL.len()))];
            for (k, (a, b)) in rows.into_iter().enumerate() {
                let y = face.y + (98.0 + k as f32 * 25.0) * u;
                p.text(pos2(q.left() + 26.0 * u, y), Align2::LEFT_CENTER, a, body(14.5 * u), col(DIM));
                p.text(pos2(q.right() - 26.0 * u, y), Align2::RIGHT_CENTER, b, strong(14.5 * u), col(CREAM));
            }
            if self.forget == Some(i) {
                fit_text(&p, pos2(q.center().x, row(1.0).center().y), Align2::CENTER_CENTER, "Erase this player for good?", strong(15.0 * u), col(CREAM), w - 36.0 * u);
                if self.button(ui, half(0), "Keep", Look::Main, true) {
                    self.forget = None;
                } else if self.button(ui, half(1), "Erase", Look::Glass, true) {
                    self.forget = None;
                    self.erase(i);
                    return;
                }
                continue;
            }
            let on = self.forget.is_none();
            if self.button(ui, row(1.0), if now { "Playing" } else { "Play" }, if now { Look::Main } else { Look::Glass }, on) {
                if !now {
                    self.switch(i);
                }
                self.go(Screen::Title);
                return;
            }
            if self.button(ui, if many { half(0) } else { row(0.0) }, "Rename", Look::Glass, on) {
                self.name = if let Some(s) = if now { Some(&self.save) } else { self.players.saves[i].as_ref() } { s.name.clone() } else { String::new() };
                self.go(Screen::Name(i));
                return;
            }
            if many && self.button(ui, half(1), "Remove", Look::Glass, on) {
                self.forget = Some(i);
            }
        }
    }

    /// Typing a name: on a keyboard, or by picking letters with the mouse, a controller or
    /// a TV remote.
    pub(super) fn naming(&mut self, ui: &mut Ui, r: Rect, slot: usize) {
        let u = unit(r);
        let fresh = self.players.saves[slot].is_none();
        let sub = if cfg!(target_os = "android") { "Pick the letters" } else { "Type it, or pick the letters" };
        let (area, back) = self.heading(ui, r, if fresh { "New player" } else { "Rename" }, sub);
        if back {
            self.go(Screen::Players);
            return;
        }
        let free = ui.memory(|m| m.focused().is_none());
        let typed: Vec<Key> = ui.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Key { key, pressed: true, .. } = e { Some(*key) } else { None }).collect());
        for k in typed {
            match k {
                Key::Backspace | Key::Delete => {
                    self.name.pop();
                }
                // (with a button highlighted, Space presses it)
                Key::Space if free => add(&mut self.name, ' '),
                _ => {
                    let n = k.name();
                    if let (1, Some(c)) = (n.len(), n.chars().next().filter(|c| c.is_ascii_alphanumeric())) {
                        add(&mut self.name, c);
                    }
                }
            }
        }
        let w = area.width().min(660.0 * u);
        let gap = 8.0 * u;
        let key = ((w - gap * 9.0) / 10.0).min((area.height() - 190.0 * u) / 4.0 - gap);
        let w = key * 10.0 + gap * 9.0;
        let left = area.center().x - w / 2.0;
        let top = area.top() + (area.height() - (key + gap) * 4.0 - 160.0 * u).max(0.0) * 0.35;
        // the name so far
        let q = Rect::from_min_size(pos2(left, top), vec2(w, 72.0 * u));
        panel(ui.painter(), q, u, 0.9);
        let p = ui.painter();
        let hint = format!("Player {}", slot + 1);
        let (text, ink) = if self.name.is_empty() { (hint, fade(DIM, 0.5)) } else { (self.name.clone(), col(ICE)) };
        let g = p.layout_no_wrap(text, title_font(30.0 * u), ink);
        let x = q.center().x - g.size().x / 2.0;
        let end = if self.name.is_empty() { x - 6.0 * u } else { x + g.size().x + 5.0 * u };
        p.galley(pos2(x, q.center().y - g.size().y / 2.0), g, ink);
        if (self.time * 1.6).fract() < 0.55 {
            p.line_segment([pos2(end, q.center().y - 17.0 * u), pos2(end, q.center().y + 17.0 * u)], Stroke::new(2.0 * u, col(ICE)));
        }
        let y0 = q.bottom() + 16.0 * u;
        let at = |row: usize, i: usize, wide: f32| Rect::from_min_size(pos2(left + i as f32 * (key + gap), y0 + row as f32 * (key + gap)), vec2(key * wide + gap * (wide - 1.0), key));
        for (n, letters) in ROWS.into_iter().enumerate() {
            for (i, c) in letters.chars().enumerate() {
                if self.button(ui, at(n, i, 1.0), &c.to_string(), Look::Glass, true) {
                    add(&mut self.name, c);
                }
            }
        }
        if self.button(ui, at(3, 6, 2.0), "Space", Look::Glass, true) {
            add(&mut self.name, ' ');
        }
        if self.button(ui, at(3, 8, 2.0), "Delete", Look::Glass, true) {
            self.name.pop();
        }
        let h = (48.0 * u).max(42.0);
        let b = Rect::from_min_size(pos2(area.center().x - 110.0 * u, y0 + 4.0 * (key + gap) + 8.0 * u), vec2(220.0 * u, h));
        if self.button(ui, b, "Done", Look::Main, true) || enter_alone(ui) {
            let name = self.name.trim().to_string();
            if fresh {
                self.switch(slot);
                self.save.name = name;
                self.store();
                self.go(Screen::Title);
            } else {
                if slot == self.slot {
                    self.save.name = name;
                    self.store();
                } else if let Some(mut s) = self.players.saves[slot].take() {
                    s.name = name;
                    if let Some(d) = self.keep() {
                        s.store(&d, slot);
                    }
                    self.players.saves[slot] = Some(s);
                }
                self.go(Screen::Players);
            }
        }
    }

    /// Made-up players, for pictures of the screens.
    pub(super) fn sample(&mut self) {
        self.save.name = "Nova".into();
        self.save.tally = victory::Tally { marbles: 6400, powers: 72, gaps: 19, comets: 25, best_match: 8, best_combo: 4, best_streak: 13, best_storm: 8, best_volley: 3, kinds: 0x1ff, mounts: 7, modes: 11, endless_stage: 7, iron_far: 3, rush_far: 3, saved_shot: true, close_call: true, ..Default::default() };
        victory::award(&mut self.save);
        let mut two = Save { name: "Orion".into(), open: 14, ..Save::default() };
        for b in &mut two.best[..14] {
            b.stars = 3;
        }
        victory::award(&mut two);
        self.players.saves[1] = Some(two);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_out_tidy() {
        let typed = |s: &str| {
            let mut n = String::new();
            s.chars().for_each(|c| add(&mut n, c));
            n
        };
        assert_eq!(typed("ANN"), "Ann");
        assert_eq!(typed("  MARY  ANN"), "Mary Ann");
        assert_eq!(typed("R2D2"), "R2d2");
        assert_eq!(typed("ABCDEFGHIJKLMNOP").chars().count(), NAME);
    }
}
