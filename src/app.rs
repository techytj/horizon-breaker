//! Screens, menus and the flow of a run.
use crate::art::{self, col, fade, hex, light, mix, smooth, C3, THEME};
use crate::audio::{Audio, Msg, Sfx};
use crate::bot::Bot;
use crate::controls::{self, Controls, ACTIONS, FIRE, HOP, LEFT, PADS, PAUSE, RIGHT, SWAP};
use crate::game::{Ev, Game, Load, Phase, Power, DT};
use crate::levels::{Level, LevelId, PER_WORLD, WORLD, WORLDS};
use crate::pad::Frame;
use crate::path::{Mount, Path, H, W};
use crate::rng;
use crate::save::{perk_cost, Best, Players, Save};
use crate::update::{self, Phase as Up, Updater};
use crate::victory::{Kind, Run};
use crate::view::{self, body, shade_text, sprite, strong, title_font, Assets, Fx, View, CREAM, ICE};
use egui::{
    self, pos2, text::LayoutJob, vec2, Align2, Color32, FontId, Key, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextFormat, Ui, Vec2,
};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

#[path = "people.rs"]
mod people;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Journey,
    Endless,
    Trial,
    Iron,
    Rush,
}

impl Mode {
    fn kind(self) -> Kind {
        match self {
            Mode::Journey => Kind::Journey,
            Mode::Endless => Kind::Endless,
            Mode::Trial => Kind::Trial,
            Mode::Iron => Kind::Iron,
            Mode::Rush => Kind::Rush,
        }
    }
    const ALL: [Mode; 5] = [Mode::Journey, Mode::Endless, Mode::Trial, Mode::Iron, Mode::Rush];
    fn name(self) -> &'static str {
        match self {
            Mode::Journey => "Adventure",
            Mode::Endless => "Endless",
            Mode::Trial => "Against the Clock",
            Mode::Iron => "Unbroken",
            Mode::Rush => "Boss Run",
        }
    }
    fn about(self) -> &'static str {
        match self {
            Mode::Journey => "Sixty tracks and six bosses, out to the edge of space.",
            Mode::Endless => "One track, no end. It only gets faster.",
            Mode::Trial => "Any track you've cleared. Set your fastest time.",
            Mode::Iron => "Ten new tracks. One life. No second chances.",
            Mode::Rush => "All six bosses, back to back, on the clock.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen {
    Title,
    /// Picking a track: for the journey, perpetual or time trial.
    Map(Mode),
    Modes,
    Perks,
    Settings,
    Controls,
    Help,
    Victories,
    Players,
    /// Naming a player.
    Name(usize),
    Play,
    /// The end of the adventure: the black hole collapses, then the credits.
    Finale,
}

struct Play {
    game: Game,
    mode: Mode,
    fx: Fx,
    acc: f32,
    paused: bool,
    worst: f32,
    run: Run,
    /// Stars won and whether this was a best, worked out once when the level ends.
    result: Option<Outcome>,
    end_t: f32,
    /// Seconds since the last boss's black hole began pulling the level in.
    pull: f32,
}

#[derive(Clone, Copy, Default)]
struct Outcome {
    won: bool,
    stars: u8,
    fresh: u8,
    best: bool,
    over: bool,
    score: u32,
}

pub struct Opts {
    pub shot: Option<String>,
    pub scene: Option<String>,
    /// Let the automatic player run this many seconds before the first frame.
    pub demo: f32,
    pub unlock: bool,
    /// Play by itself, to measure how fast it draws.
    pub bench: bool,
    /// A list of scripted actions that work the real buttons, for testing.
    pub tour: Vec<String>,
}

pub struct App {
    a: Assets,
    pub audio: Audio,
    /// The progress of whoever is playing, and everyone's as last saved.
    save: Save,
    slot: usize,
    players: Players,
    /// The player about to be erased, if they say so.
    forget: Option<usize>,
    /// The name being typed.
    name: String,
    /// The group of victories on show.
    group: usize,
    toasts: VecDeque<people::Toast>,
    toast_t: f32,
    screen: Screen,
    back: Screen,
    play: Option<Play>,
    world: usize,
    run_score: u32,
    run_time: f32,
    maps: HashMap<usize, Vec<Path>>,
    time: f32,
    fade: f32,
    frames: u32,
    /// The controller this frame, and whether it was the last thing used.
    pub pad: Frame,
    pub by_pad: bool,
    /// A menu step this frame, from the controller or the arrow keys.
    pub step: (i32, i32),
    /// Buttons on screen, for moving between them with a controller: name, place, and
    /// whether it's the one to start on.
    places: RefCell<Vec<(egui::Id, Rect, bool)>>,
    here: Option<Screen>,
    /// How long the d-pad has been held while aiming.
    held: f32,
    /// What main draws under the interface.
    pub field: View,
    pub hole: Option<(Pos2, f32)>,
    pub shots: Vec<String>,
    pub updater: Updater,
    auto: Bot,
    confirm_reset: bool,
    confirm_quit: bool,
    /// The action waiting for a new key, or (true) controller button.
    listen: Option<(usize, bool)>,
    help_page: usize,
    opts: Opts,
    error: Option<String>,
    /// Where each button was last drawn; the tour uses it to find them.
    spots: RefCell<HashMap<String, Rect>>,
    tour_at: usize,
    cost: Vec<f32>,
    tour_wait: f32,
    /// How far into the ending, how long it has waited for its music, and how long
    /// "press again to skip" stays up.
    finale_t: f32,
    finale_wait: f32,
    skip_ask: f32,
}

const PANEL: C3 = hex(0x0C1322);
const DIM: C3 = hex(0x9FB0C8);

impl App {
    pub fn new(ctx: &egui::Context, a: Assets, opts: Opts) -> App {
        let quiet = opts.shot.is_some() || !opts.tour.is_empty();
        let players = crate::save::folder().filter(|_| !opts.unlock).map_or_else(Players::blank, |d| Players::load(&d));
        let slot = players.last;
        let mut save = players.saves[slot].clone().unwrap_or_default();
        if opts.unlock {
            save.open = crate::save::STOPS - 1;
            for (i, b) in save.best.iter_mut().enumerate() {
                *b = Best { stars: [7, 3, 5, 1, 7][i % 5], score: 4200 + i as u32 * 130, time: 48.0 };
            }
            save.perks = [2, 1, 0, 3];
        }
        let audio = Audio::default();
        if opts.unlock && crate::diag::setting("glass").is_some() {
            save.glass = true; // (pictures and measurements of the glass marbles)
        }
        audio.send(Msg::Volume { music: save.music, sfx: save.sfx });
        audio.send(Msg::Scene);
        let world = (save.open / 11).min(WORLDS - 1);
        audio.send(Msg::World(world));
        let mut app = App {
            a,
            audio,
            screen: Screen::Title,
            back: Screen::Title,
            play: None,
            world,
            run_score: save.run_score,
            run_time: 0.0,
            save,
            slot,
            players,
            forget: None,
            name: String::new(),
            group: 0,
            toasts: VecDeque::new(),
            toast_t: 0.0,
            maps: HashMap::new(),
            time: 0.0,
            fade: 0.0,
            frames: 0,
            pad: Frame::default(),
            by_pad: false,
            step: (0, 0),
            places: RefCell::default(),
            here: None,
            held: 0.0,
            field: View { scale: 1.0, origin: Pos2::ZERO },
            hole: None,
            shots: vec![],
            updater: Updater::new(),
            auto: Bot::new(0.5, 0.5, 4),
            confirm_reset: false,
            confirm_quit: false,
            listen: None,
            help_page: 0,
            opts,
            error: None,
            spots: RefCell::default(),
            tour_at: 0,
            cost: vec![],
            tour_wait: 1.0,
            finale_t: 0.0,
            finale_wait: 0.0,
            skip_ask: 0.0,
        };
        if app.opts.unlock {
            app.sample();
        }
        // (progress from before there were victories counts too)
        app.award();
        if !quiet && app.save.fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
        if let Some(s) = app.opts.scene.clone() {
            app.jump(&s);
        }
        app
    }

    /// Open a given screen directly; used for checking pictures of each one.
    pub fn jump(&mut self, s: &str) {
        let (k, n) = s.split_once(':').unwrap_or((s, "0"));
        let n: usize = n.parse().unwrap_or(0);
        match k {
            "title" => self.go(Screen::Title),
            "map" => {
                self.play = None;
                self.world = n.min(WORLDS - 1);
                self.screen = Screen::Map(Mode::Journey);
            }
            "pick" => self.screen = Screen::Map(Mode::Endless),
            "modes" => self.screen = Screen::Modes,
            "perks" => self.screen = Screen::Perks,
            "settings" => self.screen = Screen::Settings,
            "controls" => self.screen = Screen::Controls,
            "victories" => {
                self.screen = Screen::Victories;
                self.group = n.min(4);
            }
            "players" => self.screen = Screen::Players,
            // (pull:n is the last boss beaten, n tenths of a second into its hole's pull; pull:0
            // plays it from the moment the boss goes down, once the ending's music has loaded)
            "pull" => {
                self.start(LevelId::Boss(WORLDS - 1), Mode::Journey);
                if let Some(p) = &mut self.play {
                    let mut bot = Bot::new(1.0, 0.2, 4);
                    for _ in 0..(8.0 / DT) as usize {
                        bot.act(&mut p.game);
                        p.game.step();
                        for e in p.game.events.drain(..).collect::<Vec<_>>() {
                            p.fx.event(&e, &p.game);
                        }
                        p.fx.step(DT, &p.game);
                    }
                    if n > 0 {
                        p.game.beat_boss();
                        for _ in 0..(3.0 / DT) as usize {
                            p.game.step();
                            for e in p.game.events.drain(..).collect::<Vec<_>>() {
                                p.fx.event(&e, &p.game);
                            }
                            p.fx.step(DT, &p.game);
                        }
                        p.pull = n as f32 / 10.0;
                    }
                }
            }
            // (finale:n starts n seconds into the ending, for pictures)
            "finale" => {
                self.begin_finale();
                self.finale_t = n as f32;
            }
            "name" => self.screen = Screen::Name(n.min(2)),
            "toast" => {
                if n >= 10 {
                    self.start(LevelId::Normal(0, 5), Mode::Journey);
                }
                self.toasts.push_back(people::Toast::One(n));
                self.toast_t = 1.0;
            }
            "help" => {
                self.screen = Screen::Help;
                self.help_page = n;
            }
            "level" | "endless" | "iron" | "pause" | "end" => {
                let (id, mode) = match k {
                    "iron" => (LevelId::Iron(n), Mode::Iron),
                    "endless" => (LevelId::from_stop(n).unwrap_or(LevelId::Normal(0, 0)), Mode::Endless),
                    _ => (LevelId::from_stop(n).unwrap_or(LevelId::Normal(0, 0)), Mode::Journey),
                };
                self.start(id, mode);
                let demo = self.opts.demo;
                if let Some(p) = &mut self.play {
                    let mut bot = Bot::new(1.0, 0.2, 4);
                    for _ in 0..(demo / DT) as usize {
                        bot.act(&mut p.game);
                        p.game.step();
                        let ev: Vec<Ev> = p.game.events.drain(..).collect();
                        for e in &ev {
                            p.fx.event(e, &p.game);
                        }
                        p.fx.step(DT, &p.game);
                    }
                    // (HB_POWERS=n puts every power on the track, for pictures)
                    if let Some(n) = crate::diag::setting("powers").and_then(|s| s.parse::<usize>().ok()) {
                        let balls = p.game.tracks.iter_mut().flat_map(|t| &mut t.balls);
                        for (i, b) in balls.skip(n).step_by(2).enumerate() {
                            b.power = Some((Power::ALL[i % Power::ALL.len()], 14.0));
                        }
                    }
                    // (HB_SLIDE=0 to 100 puts a sliding cannon that far along its rail)
                    if let Some(n) = crate::diag::setting("slide").and_then(|s| s.parse::<f32>().ok()) {
                        match p.game.level.mount {
                            Mount::Rail { x0, x1, .. } => p.game.pos.x = x0 + (x1 - x0) * n / 100.0,
                            Mount::Column { y0, y1, .. } => p.game.pos.y = y0 + (y1 - y0) * n / 100.0,
                            _ => {}
                        }
                    }
                    // (HB_LOAD=laser, cannon, lightning, rockets or paint puts a special shot in the
                    // cannon; HB_FIRE=n fires it and runs n steps)
                    if let Some(l) = crate::diag::setting("load") {
                        p.game.load = match l.as_str() { "laser" => Load::Laser(4), "cannon" => Load::Cannon, "rockets" => Load::Rockets, "paint" => Load::Paint, _ => Load::Lightning };
                        p.game.load_c = n as u8 % 5;
                        let run = crate::diag::setting("fire").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
                        if crate::diag::setting("swap").is_some() {
                            p.game.swap();
                        }
                        if run > 0 {
                            p.game.reload = 0.0;
                            p.game.fire();
                        }
                        for _ in 0..run {
                            p.game.step();
                            for e in p.game.events.drain(..).collect::<Vec<_>>() {
                                p.fx.event(&e, &p.game);
                            }
                            p.fx.step(DT, &p.game);
                        }
                    }
                    p.paused = k == "pause";
                }
            }
            _ => {}
        }
    }

    fn go(&mut self, s: Screen) {
        self.screen = s;
        self.fade = 0.0;
        self.confirm_reset = false;
        self.confirm_quit = false;
        self.listen = None;
        self.forget = None;
        if s != Screen::Play {
            // (leaving a game half way keeps what was counted in it)
            if self.play.take().is_some() {
                self.store();
            }
            self.audio.send(Msg::Scene);
            self.audio.send(Msg::Danger(0.0));
        }
    }

    /// Closing the game.
    pub fn leave(&mut self) {
        self.store();
    }

    fn start(&mut self, id: LevelId, mode: Mode) {
        let level = match Level::load(id) {
            Ok(l) => l,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        let seed = if self.opts.shot.is_some() { 3 } else { rng::time_seed() };
        let mut game = Game::new(level, self.save.perks(), mode == Mode::Endless, seed);
        game.last = mode == Mode::Journey && id == LevelId::Boss(WORLDS - 1);
        self.audio.send(Msg::Scene);
        self.audio.send(Msg::Boss(matches!(id, LevelId::Boss(_))));
        self.play = Some(Play {
            game,
            mode,
            fx: Fx::new(self.save.calm),
            acc: 0.0,
            paused: false,
            worst: 0.0,
            run: Run::default(),
            result: None,
            end_t: 0.0,
            pull: 0.0,
        });
        self.screen = Screen::Play;
        self.fade = 0.0;
    }

    fn unlocked(&self, m: Mode) -> Result<(), &'static str> {
        match m {
            Mode::Journey => Ok(()),
            Mode::Endless | Mode::Trial if self.save.cleared(LevelId::Normal(0, 0)) => Ok(()),
            Mode::Endless | Mode::Trial => Err("Clear the first track to open"),
            Mode::Iron if self.save.open >= 11 => Ok(()),
            Mode::Iron => Err("Beat the first boss to open"),
            Mode::Rush if self.save.worlds_cleared() >= 2 => Ok(()),
            Mode::Rush => Err("Beat two bosses to open"),
        }
    }

    fn enter(&mut self, m: Mode) {
        self.run_time = 0.0;
        match m {
            Mode::Journey | Mode::Endless | Mode::Trial => {
                self.world = self.world.min(self.save.open / 11);
                self.go(Screen::Map(m));
            }
            Mode::Iron => {
                self.run_score = 0;
                self.start(LevelId::Iron(0), m);
            }
            Mode::Rush => {
                self.run_score = 0;
                self.start(LevelId::Boss(0), m);
            }
        }
    }

    // ----- the ending -----

    fn begin_finale(&mut self) {
        self.go(Screen::Finale);
        self.finale_t = 0.0;
        self.finale_wait = 0.0;
        self.skip_ask = 0.0;
    }

    fn end_finale(&mut self) {
        self.audio.send(Msg::Finale(false));
        self.go(Screen::Title);
    }

    fn finale_screen(&mut self, ui: &mut Ui, r: Rect, dt: f32) {
        use crate::finale::*;
        let quiet = self.opts.shot.is_some() || !self.opts.tour.is_empty();
        // the music and the pictures are timed together: wait (a little) for it to be ready
        if self.finale_t == 0.0 && !quiet && !self.audio.finale_ready() && self.finale_wait < 8.0 {
            self.finale_wait += dt;
            return;
        }
        if self.finale_t == 0.0 {
            self.audio.send(Msg::Finale(true));
        }
        // (pictures step exactly a frame at a time, so `finale:n` lands where asked)
        self.finale_t += if quiet { 1.0 / 60.0 } else { dt };
        let t = self.finale_t;
        let ask = ui.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter) || i.key_pressed(Key::Space) || i.pointer.primary_pressed());
        let pad = self.pad.hit.start || self.pad.hit.a || self.pad.hit.b || self.pad.back || self.pad.hit.back;
        if (ask || pad) && t > 0.3 {
            if self.skip_ask > 0.0 {
                self.end_finale();
                return;
            }
            self.skip_ask = 3.0;
        }
        self.skip_ask = (self.skip_ask - dt).max(0.0);
        if t >= END {
            self.end_finale();
            return;
        }
        self.credits(ui, r, t);
        if self.skip_ask > 0.0 {
            let u = unit(r);
            let a = (self.skip_ask * 2.0).min(1.0);
            ui.painter().text(r.right_bottom() - vec2(26.0, 22.0) * u, Align2::RIGHT_BOTTOM, if self.by_pad { "Press again to skip" } else { "Press again to skip the ending" }, body(14.0 * u), fade(DIM, 0.85 * a));
        }
    }

    /// The words of the ending: the credits rolling over the new galaxy, then the dedication.
    fn credits(&self, ui: &Ui, r: Rect, t: f32) {
        use crate::finale::*;
        let u = unit(r);
        let p = ui.painter();
        let h = r.height();
        enum Roll {
            Logo,
            Role(&'static str, String),
            Line(String, f32),
            Gap(f32),
        }
        use Roll::*;
        let stars = self.save.stars();
        let won = crate::victory::count(&self.save);
        let list = [
            Logo,
            Line("The horizon is broken.".into(), 19.0),
            Gap(120.0),
            Role("A GAME BY", "TechyTJ".into()),
            Role("DESIGN & PROGRAMMING", "TechyTJ".into()),
            Role("ART & VISUAL EFFECTS", "Painted in code, pixel by pixel".into()),
            Role("MUSIC & SOUND", "Synthesized in code, note by note".into()),
            Role("BUILT WITH", "Rust   ·   macroquad   ·   egui".into()),
            Gap(40.0),
            Role("THE SIX WHO STOOD IN THE WAY", "Kraken   ·   Titan   ·   Dreadnought".into()),
            Line("Shardheart   ·   Star Eater   ·   Tyrant".into(), 25.0),
            Gap(80.0),
            Role("YOUR JOURNEY", self.save.called(self.slot)),
            Line(format!("{stars} of 198 stars   ·   {won} of {} victories", crate::victory::ALL.len()), 18.0),
            Line(format!("Best adventure score   {}", commas(self.save.journey_best)), 18.0),
            Gap(150.0),
            Line("Thank you for playing".into(), 34.0),
        ];
        let size = |e: &Roll| match e {
            Logo => 150.0,
            Role(..) => 92.0,
            Line(_, s) => s * 2.1,
            Gap(g) => *g,
        } * u;
        let total: f32 = list.iter().map(size).sum();
        let speed = (h + total) / (DEDICATION - 1.0 - CREDITS);
        let scroll = (t - CREDITS) * speed;
        if (0.0..total + h).contains(&scroll) {
            // a soft shade down the middle keeps the words clear of the galaxy
            let shade = smooth(CREDITS - 1.0, CREDITS + 2.0, t) * (1.0 - smooth(DEDICATION - 2.0, DEDICATION, t));
            sprite(p, self.a.glow.id(), r.center(), r.height() * 1.3, 0.0, Color32::from_black_alpha((150.0 * shade) as u8));
            let mut y = r.bottom() - scroll;
            for e in &list {
                let tall = size(e);
                let mid = y + tall / 2.0;
                y += tall;
                if mid < r.top() - 100.0 * u || mid > r.bottom() + 100.0 * u {
                    continue;
                }
                // fading in at the bottom and out at the top
                let a = smooth(r.top() + h * 0.07, r.top() + h * 0.24, mid) * (1.0 - smooth(r.bottom() - h * 0.2, r.bottom() - h * 0.05, mid));
                let x = r.center().x;
                match e {
                    Logo => {
                        sprite(p, self.a.glow.id(), pos2(x, mid), 520.0 * u, 0.0, light(ICE, 0.16 * a));
                        spaced(p, pos2(x, mid - 18.0 * u), Align2::CENTER_CENTER, "HORIZON", title_font(62.0 * u), 14.0 * u, fade(CREAM, a));
                        spaced(p, pos2(x, mid + 40.0 * u), Align2::CENTER_CENTER, "BREAKER", title_font(38.0 * u), 22.0 * u, fade(ICE, a));
                    }
                    Role(role, name) => {
                        spaced(p, pos2(x, mid - 18.0 * u), Align2::CENTER_CENTER, role, strong(13.0 * u), 4.0 * u, fade(ICE, 0.8 * a));
                        p.text(pos2(x, mid + 14.0 * u), Align2::CENTER_CENTER, name, strong(25.0 * u), fade(CREAM, a));
                    }
                    Line(text, s) => {
                        let f = if *s > 30.0 { title_font(s * u) } else if *s > 20.0 { strong(s * u) } else { body(s * u) };
                        p.text(pos2(x, mid), Align2::CENTER_CENTER, text, f, fade(if *s > 30.0 { ICE } else { CREAM }, if *s < 20.0 { 0.85 * a } else { a }));
                    }
                    Gap(_) => {}
                }
            }
        }
        // the dedication, line by line
        let out = 1.0 - smooth(END - 5.0, END - 2.2, t);
        let show = |from: f32| smooth(DEDICATION + from, DEDICATION + from + 2.0, t) * out;
        let c = r.center() - vec2(0.0, 10.0 * u);
        let a0 = show(0.0);
        if a0 > 0.0 {
            sprite(p, self.a.glow.id(), c, 640.0 * u, 0.0, light(ICE, 0.12 * show(1.0)));
            spaced(p, c - vec2(0.0, 92.0 * u), Align2::CENTER_CENTER, "DEDICATED TO MY WIFE AND MY SON", strong(14.0 * u), 6.0 * u, fade(ICE, 0.85 * a0));
            // the names rise a little as they appear: Susan, then Gavin, joined by an ampersand
            let name_y = |a: f32| c.y - 22.0 * u - 10.0 * u * (1.0 - a);
            let a1 = show(1.4);
            spaced(p, pos2(c.x - 46.0 * u, name_y(a1)), Align2::RIGHT_CENTER, "Susan", title_font(76.0 * u), 5.0 * u, fade(CREAM, a1));
            let amp = show(2.4);
            p.text(pos2(c.x, name_y(amp)), Align2::CENTER_CENTER, "&", title_font(44.0 * u), fade(ICE, 0.8 * amp));
            let a2 = show(2.9);
            spaced(p, pos2(c.x + 46.0 * u, name_y(a2)), Align2::LEFT_CENTER, "Gavin", title_font(76.0 * u), 5.0 * u, fade(CREAM, a2));
            let a3 = show(4.8);
            p.text(c + vec2(0.0, 52.0 * u), Align2::CENTER_CENTER, "The brightest lights in any galaxy.", body(21.0 * u), fade(CREAM, 0.92 * a3));
            let a4 = show(7.0);
            p.text(c + vec2(0.0, 92.0 * u), Align2::CENTER_CENTER, "With all my love.", body(17.0 * u), fade(ICE, 0.85 * a4));
        }
    }

    // ----- the end of a level -----

    fn finish(&mut self) {
        let Some(p) = &mut self.play else { return };
        let g = &p.game;
        let won = g.phase == Phase::Won;
        let id = g.level.id;
        let stop = id.stop();
        let mut o = Outcome { won, score: g.score, ..Default::default() };
        match p.mode {
            Mode::Journey => {
                if won {
                    o.stars = 1 | if g.time <= g.level.par { 2 } else { 0 } | if p.worst < 0.74 { 4 } else { 0 };
                    let b = &mut self.save.best[stop];
                    o.fresh = o.stars & !b.stars;
                    b.stars |= o.stars;
                    o.best = g.score > b.score;
                    b.score = b.score.max(g.score);
                    b.time = if b.time > 0.0 { b.time.min(g.time) } else { g.time };
                    let before = self.run_score / 25_000;
                    self.run_score += g.score;
                    if self.run_score / 25_000 > before && self.save.lives < 9 {
                        self.save.lives += 1;
                    }
                    self.save.journey_best = self.save.journey_best.max(self.run_score);
                    self.save.open = self.save.open.max((stop + 1).min(crate::save::STOPS - 1));
                } else {
                    self.save.lives = self.save.lives.saturating_sub(1);
                    if self.save.lives == 0 {
                        o.over = true;
                        o.score = self.run_score;
                        self.save.out_of_lives();
                        self.run_score = 0;
                    }
                }
                self.save.run_score = self.run_score;
            }
            Mode::Endless => {
                o.over = true;
                o.best = g.score > self.save.endless_best[stop];
                self.save.endless_best[stop] = self.save.endless_best[stop].max(g.score);
            }
            Mode::Trial => {
                let b = &mut self.save.trial_best[stop];
                if won && (*b == 0.0 || g.time < *b) {
                    *b = g.time;
                    o.best = true;
                }
            }
            Mode::Iron => {
                self.run_score += g.score;
                o.score = self.run_score;
                let last = id == LevelId::Iron(9);
                o.over = !won || last;
                if o.over {
                    o.best = self.run_score > self.save.iron_best;
                    self.save.iron_best = self.save.iron_best.max(self.run_score);
                }
            }
            Mode::Rush => {
                self.run_time += g.time;
                let last = id == LevelId::Boss(WORLDS - 1);
                o.over = !won || last;
                if won && last {
                    o.best = self.save.rush_best == 0.0 || self.run_time < self.save.rush_best;
                    if o.best {
                        self.save.rush_best = self.run_time;
                    }
                }
            }
        }
        p.run.done(p.mode.kind(), &p.game, p.worst, &mut self.save.tally);
        p.result = Some(o);
        self.store();
        self.award();
    }

    fn next_level(&mut self) {
        let Some(p) = &self.play else { return };
        let (id, mode) = (p.game.level.id, p.mode);
        let next = match id {
            LevelId::Iron(i) => (i < 9).then_some(LevelId::Iron(i + 1)),
            LevelId::Boss(w) if mode == Mode::Rush => (w + 1 < WORLDS).then_some(LevelId::Boss(w + 1)),
            _ => LevelId::from_stop(id.stop() + 1),
        };
        match next {
            Some(n) => {
                self.world = n.world();
                self.start(n, mode);
            }
            None => self.go(Screen::Title),
        }
    }

    fn sounds(&self, e: &Ev) {
        let a = &self.audio;
        let tone = |n: u32| 2f32.powf([0.0, 2.0, 4.0, 7.0, 9.0, 12.0, 14.0, 16.0, 19.0][(n as usize).min(8)] / 12.0);
        match *e {
            Ev::Fire(Load::Laser(_)) => a.play(Sfx::Beam, 1.0, 0.7),
            Ev::Fire(Load::Rockets) => a.play(Sfx::Rocket, 1.0, 0.9),
            Ev::Painted(..) | Ev::Hit(..) => {}
            Ev::Splash(..) => a.play(Sfx::Splat, 1.0, 0.9),
            Ev::Fire(_) => a.play(Sfx::Fire, 1.0, 0.6),
            Ev::Swap | Ev::Hop => a.play(Sfx::Swap, 1.0, 0.7),
            Ev::Insert(_) | Ev::Clack(_) => a.play(Sfx::Click, 1.0, 0.6),
            Ev::Match { combo, n, .. } => {
                a.play(Sfx::Pop, tone(combo), 0.9);
                if combo > 0 || n > 4 {
                    a.play(Sfx::Chime, tone(combo), 0.6);
                }
            }
            Ev::Gap(..) | Ev::Streak(_) | Ev::ClearSky => a.play(Sfx::Star, 1.0, 0.6),
            Ev::Got(..) => a.play(Sfx::Power, 1.0, 0.9),
            Ev::Blast(..) => a.play(Sfx::Boom, 1.0, 0.9),
            Ev::Comet => a.play(Sfx::Comet, 1.0, 0.8),
            Ev::CometHit(..) => a.play(Sfx::CometHit, 1.0, 1.0),
            Ev::BarFull | Ev::LevelUp => a.play(Sfx::Full, 1.0, 1.0),
            Ev::Spark(..) => a.play(Sfx::Tap, 1.4, 0.35),
            Ev::Won => a.play(Sfx::Win, 1.0, 1.0),
            Ev::Frozen(_) => a.play(Sfx::Star, 0.6, 0.5),
            Ev::Doom => a.play(Sfx::Doom, 1.0, 1.0),
            Ev::Lost => a.play(Sfx::Lose, 1.0, 1.0),
            Ev::BossHit(..) => a.play(Sfx::Hit, 1.0, 1.0),
            Ev::BossBlock(_) => a.play(Sfx::Block, 1.0, 0.7),
            Ev::BossFire => a.play(Sfx::Spit, 1.0, 0.6),
            Ev::BossPhase => a.play(Sfx::Doom, 1.5, 0.7),
            Ev::BossDown(_) => a.play(Sfx::BossDown, 1.0, 1.0),
            Ev::Hexed(_) => a.play(Sfx::Hex, 1.0, 0.9),
            Ev::Pop(..) | Ev::Beam(..) | Ev::Bolt(..) => {}
        }
    }

    // ----- frame -----

    pub fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        self.time += dt;
        self.fade = (self.fade + dt * 4.0).min(1.0);
        // each world has its own song: the one being played, or the one on the map
        match (&self.play, self.screen) {
            (Some(p), _) => self.audio.send(Msg::World(p.game.level.id.world())),
            (None, Screen::Map(_)) => self.audio.send(Msg::World(self.world)),
            _ => {}
        }
        self.frames += 1;
        self.walk(&ctx);
        self.hole = None;
        if ctx.input(|i| i.key_pressed(Key::F11)) {
            self.save.fullscreen = !self.save.fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.save.fullscreen));
            self.store();
        }
        let r = ui.max_rect();
        if self.in_menu() {
            self.places.borrow_mut().clear();
        }
        match self.screen {
            Screen::Title => self.title(ui, r),
            Screen::Map(m) => self.map(ui, r, m),
            Screen::Modes => self.modes(ui, r),
            Screen::Perks => self.perks(ui, r),
            Screen::Settings => self.settings(ui, r),
            Screen::Controls => self.controls(ui, r),
            Screen::Help => self.help(ui, r),
            Screen::Victories => self.victories(ui, r),
            Screen::Players => self.people(ui, r),
            Screen::Name(n) => self.naming(ui, r, n),
            Screen::Play => self.playing(ui, r, dt),
            Screen::Finale => self.finale_screen(ui, r, dt),
        }
        if self.fade < 1.0 {
            ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha((255.0 * (1.0 - self.fade)) as u8));
        }
        self.toast(ui, r, dt);
        if let Some(e) = &self.error {
            ui.painter().text(r.center_bottom() - vec2(0.0, 12.0), Align2::CENTER_BOTTOM, format!("That track couldn't be opened: {e}"), body(14.0), col(hex(0xFFB0A0)));
        }
        self.settle_focus(&ctx);
    }

    /// Is the controller working a menu (and not the cannon, or being given a new button)?
    pub fn in_menu(&self) -> bool {
        self.screen != Screen::Finale && self.listen.is_none() && self.play.as_ref().is_none_or(|p| self.screen != Screen::Play || p.paused || p.result.is_some())
    }

    /// The level on screen, for the board to draw.
    /// How far into the ending, while it plays.
    pub fn finale(&self) -> Option<f32> {
        (self.screen == Screen::Finale).then_some(self.finale_t)
    }

    /// The ending's clock, below 0, while the last level falls into its black hole.
    pub fn pull(&self) -> Option<f32> {
        self.play.as_ref().filter(|p| self.screen == Screen::Play && p.pull > 0.0).map(|p| (p.pull - crate::finale::PULL).min(0.0))
    }

    pub fn level(&self) -> Option<(&Game, &Fx)> {
        self.play.as_ref().filter(|_| self.screen == Screen::Play).map(|p| (&p.game, &p.fx))
    }

    /// Which sky belongs behind this screen.
    pub fn sky(&self) -> u64 {
        match &self.play {
            Some(p) => crate::levels::SKY[p.game.level.id.world()],
            None => match self.screen {
                Screen::Map(_) => crate::levels::SKY[self.world],
                // the last world's sky until it shatters, then the galaxy beyond
                Screen::Finale if self.finale_t < crate::finale::FLY + 1.5 => crate::levels::SKY[WORLDS - 1],
                Screen::Finale => crate::finale::beyond_sky(),
                _ => crate::menu_sky(),
            },
        }
    }

    /// Marbles of glass, or meteors? (Asked every frame, so a change shows at once.)
    pub fn glass(&mut self) -> bool {
        self.a.glass = self.save.glass;
        self.audio.send(Msg::Glass(self.save.glass));
        self.save.glass
    }

    pub fn calm(&self) -> bool {
        self.save.calm
    }

    /// Note a button, so the controller can reach it.
    fn place(&self, id: egui::Id, r: Rect, first: bool) {
        self.places.borrow_mut().push((id, r, first));
    }

    /// Move the highlight the way the stick or d-pad was pushed.
    fn walk(&mut self, ctx: &egui::Context) {
        if self.step == (0, 0) || !self.in_menu() {
            return;
        }
        let list = self.places.borrow();
        let now = ctx.memory(|m| m.focused());
        let Some(from) = list.iter().position(|p| Some(p.0) == now) else {
            if let Some(p) = list.iter().find(|p| p.2).or(list.iter().min_by(|a, b| a.1.top().total_cmp(&b.1.top()))) {
                ctx.memory_mut(|m| m.request_focus(p.0));
            }
            return;
        };
        let rects: Vec<macroquad::prelude::Rect> = list.iter().map(|p| macroquad::prelude::Rect::new(p.1.left(), p.1.top(), p.1.width(), p.1.height())).collect();
        if let Some(i) = crate::nav::pick(&rects, from, (self.step.0, -self.step.1)) {
            ctx.memory_mut(|m| m.request_focus(list[i].0));
            self.audio.play(Sfx::Tap, 1.6, 0.35);
        }
    }

    /// With a controller in hand something is always highlighted: on a new screen, the
    /// button you'd most likely want.
    fn settle_focus(&mut self, ctx: &egui::Context) {
        let list = std::mem::take(&mut *self.places.borrow_mut());
        if self.by_pad && self.in_menu() {
            let now = ctx.memory(|m| m.focused());
            if self.here != Some(self.screen) || !list.iter().any(|p| Some(p.0) == now) {
                if let Some(p) = list.iter().rev().find(|p| p.2).or(list.get(1)).or(list.first()) {
                    ctx.memory_mut(|m| m.request_focus(p.0));
                }
            }
            self.here = Some(self.screen);
        } else if let Some(id) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        self.places.replace(list);
    }

    // ----- title -----

    fn title(&mut self, ui: &mut Ui, r: Rect) {
        let u = unit(r);
        let tall = r.height() > r.width();
        let p = ui.painter().clone();
        let (c, size) = if tall { (pos2(r.center().x, r.top() + r.height() * 0.27), r.width() * 0.50) } else { (pos2(r.left() + r.width() * 0.68, r.center().y), (r.height() * 0.52).min(r.width() * 0.36)) };
        self.hole = Some((c, size));

        let x = if tall { r.center().x } else { r.left() + (r.width() * 0.075).max(28.0 * u) };
        let al = if tall { Align2::CENTER_CENTER } else { Align2::LEFT_CENTER };
        let y = if tall { r.top() + r.height() * 0.535 } else { r.center().y - 172.0 * u };
        for (i, (t, c)) in [("HORIZON", CREAM), ("BREAKER", ICE)].into_iter().enumerate() {
            let at = pos2(x, y - (56.0 - 62.0 * i as f32) * u);
            let f = title_font(60.0 * u);
            spaced(&p, at + vec2(0.0, 4.0 * u), al, t, f.clone(), 5.0 * u, Color32::from_black_alpha(150));
            spaced(&p, at, al, t, f, 5.0 * u, col(c));
        }
        p.text(pos2(x, y + if tall { 46.0 } else { 62.0 } * u), al, "Hold the line at the edge of space", body(if tall { 15.0 } else { 18.0 } * u), col(DIM));

        let who = format!("{}   {} of {} victories", self.save.called(self.slot), crate::victory::count(&self.save), crate::victory::ALL.len());
        p.text(pos2(x, y - 112.0 * u), al, who, strong(15.0 * u), col(ICE));

        let w = if tall { (r.width() - 48.0 * u).min(340.0 * u) } else { 300.0 * u };
        let h = (50.0 * u).max(44.0);
        let left = if tall { r.center().x - w / 2.0 } else { x };
        let mut top = y + if tall { 82.0 } else { 108.0 } * u;
        let next = LevelId::from_stop(self.save.open).unwrap_or(LevelId::Normal(0, 0));
        let fresh = self.save.open == 0 && self.save.best[0].stars == 0;
        let main = if fresh { "Begin".to_string() } else { format!("Continue  {}", next.label()) };
        if self.button(ui, Rect::from_min_size(pos2(left, top), vec2(w, h * 1.12)), &main, Look::Main, true) || enter_alone(ui) {
            self.world = next.world();
            self.start(next, Mode::Journey);
            return;
        }
        top += h * 1.12 + 10.0 * u;
        let half = (w - 10.0 * u) / 2.0;
        let items = [
            ("Adventure", Screen::Map(Mode::Journey)),
            ("Modes", Screen::Modes),
            ("Workshop", Screen::Perks),
            ("Victories", Screen::Victories),
            ("Players", Screen::Players),
            ("How to play", Screen::Help),
            ("Settings", Screen::Settings),
        ];
        for (i, (t, s)) in items.into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(left + (i % 2) as f32 * (half + 10.0 * u), top + (i / 2) as f32 * (h + 10.0 * u)), vec2(half, h));
            if self.button(ui, q, t, Look::Glass, true) {
                self.world = (self.save.open / 11).min(WORLDS - 1);
                self.back = Screen::Title;
                self.go(s);
            }
        }
        let q = Rect::from_min_size(pos2(left + half + 10.0 * u, top + 3.0 * (h + 10.0 * u)), vec2(half, h));
        if self.button(ui, q, "Quit", Look::Glass, true) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    // ----- shared pieces -----

    fn button(&self, ui: &mut Ui, r: Rect, text: &str, look: Look, on: bool) -> bool {
        if !self.opts.tour.is_empty() && on {
            self.spots.borrow_mut().insert(text.to_string(), r);
        }
        let id = ui.scope_id().with((text, r.min.x as i32, r.min.y as i32));
        let res = ui.interact(r, id, if on { Sense::click() } else { Sense::hover() });
        if on {
            self.place(id, r, look == Look::Main);
        }
        let u = unit(ui.max_rect());
        let p = ui.painter();
        let h = ui.ctx().animate_bool(id, on && (res.hovered() || res.has_focus()));
        let down = res.is_pointer_button_down_on() && on;
        let r = if down { r.shrink(1.5) } else { r };
        let round = 10.0 * u;
        let ink = match look {
            Look::Main => {
                p.rect_filled(r.translate(vec2(0.0, 4.0 * u)), round, Color32::from_black_alpha(110));
                gradient(p, r, round, mix(hex(0xC9E6FA), hex(0xEFFAFF), h), mix(hex(0x5C93C4), hex(0x7FB9E8), h));
                p.rect_stroke(r.shrink(0.5), round, Stroke::new(1.2, fade(hex(0xF4FCFF), 0.85)), StrokeKind::Inside);
                hex(0x06121F)
            }
            Look::Glass => {
                p.rect_filled(r, round, fade(mix(PANEL, hex(0x24406A), h), 0.80));
                p.rect_stroke(r.shrink(0.5), round, Stroke::new(1.0 + 0.4 * h, fade(ICE, 0.30 + 0.55 * h)), StrokeKind::Inside);
                CREAM
            }
        };
        let a = if on { 1.0 } else { 0.4 };
        let mut f = if text.chars().count() == 1 { strong(34.0 * u) } else { strong(17.0 * u) };
        let w = p.layout_no_wrap(text.into(), f.clone(), Color32::WHITE).size().x;
        if w > r.width() - 14.0 * u {
            f.size *= (r.width() - 14.0 * u) / w;
        }
        p.text(r.center(), Align2::CENTER_CENTER, text, f, fade(ink, a));
        if res.has_focus() {
            p.rect_stroke(r.expand(3.0), round + 3.0, Stroke::new(2.0, fade(hex(0x9FE8FF), 0.9)), StrokeKind::Outside);
        }
        if res.hovered() && on {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let hit = res.clicked() && on;
        if hit {
            self.audio.play(Sfx::Tap, 1.0, 0.8);
        }
        hit
    }

    /// Screen heading with a back button. Returns the space left underneath.
    fn heading(&mut self, ui: &mut Ui, r: Rect, title: &str, sub: &str) -> (Rect, bool) {
        let u = unit(r);
        let pad = (28.0 * u).min(r.width() * 0.05);
        let h = (46.0 * u).max(44.0);
        let q = Rect::from_min_size(r.min + vec2(pad, 18.0 * u), vec2(h * 1.75, h));
        let back = self.button(ui, q, "Back", Look::Glass, true) || ui.input(|i| i.key_pressed(Key::Escape));
        let p = ui.painter();
        let narrow = r.width() < 620.0 * u;
        let (at, al) = if narrow { (pos2(r.right() - pad, q.center().y - 9.0 * u), Align2::RIGHT_CENTER) } else { (pos2(r.center().x, q.center().y - 8.0 * u), Align2::CENTER_CENTER) };
        p.text(at, al, title, title_font(if narrow { 25.0 } else { 32.0 } * u), col(ICE));
        p.text(at + vec2(0.0, if narrow { 22.0 } else { 27.0 } * u), al, sub, body(if narrow { 12.0 } else { 14.5 } * u), col(DIM));
        (Rect::from_min_max(pos2(r.left() + pad, q.bottom() + 18.0 * u), r.max - vec2(pad, 18.0 * u)), back)
    }

    fn paths(&mut self, stop: usize) -> &Vec<Path> {
        self.maps.entry(stop).or_insert_with(|| LevelId::from_stop(stop).and_then(|id| Level::load(id).ok()).map(|l| l.paths).unwrap_or_default())
    }

    // ----- choosing a track -----

    fn map(&mut self, ui: &mut Ui, r: Rect, mode: Mode) {
        let u = unit(r);
        let w = self.world;
        let th = &THEME[w];
        sprite(ui.painter(), self.a.glow.id(), r.center(), r.width().max(r.height()) * 0.8, 0.0, light(th.glow, 0.16));
        let sub = match mode {
            Mode::Journey => format!("{} of 198 stars", self.save.stars()),
            Mode::Endless => "Pick a track you've cleared".into(),
            _ => "Pick a track and beat your time".to_string(),
        };
        let (area, back) = self.heading(ui, r, if mode == Mode::Journey { "Adventure" } else { mode.name() }, &sub);
        if back {
            self.go(if mode == Mode::Journey { Screen::Title } else { Screen::Modes });
            return;
        }
        // once the adventure is won, its ending can be watched again from the last world
        if mode == Mode::Journey && w == WORLDS - 1 && self.save.cleared(LevelId::Boss(WORLDS - 1)) && r.width() >= 620.0 * u {
            let h = (46.0 * u).max(44.0);
            let pad = (28.0 * u).min(r.width() * 0.05);
            let q = Rect::from_min_size(pos2(r.right() - pad - h * 3.6, r.top() + 18.0 * u), vec2(h * 3.6, h));
            if self.button(ui, q, "Watch the ending", Look::Glass, true) {
                self.begin_finale();
                return;
            }
        }
        // World switcher.
        let h = (52.0 * u).max(46.0);
        let bar = Rect::from_min_size(area.min, vec2(area.width(), h));
        let can = |w: usize| w * 11 <= self.save.open;
        let (lr, rr) = (Rect::from_min_size(bar.min, vec2(h, h)), Rect::from_min_size(pos2(bar.right() - h, bar.top()), vec2(h, h)));
        let key = |k: Key| ui.input(|i| i.key_pressed(k));
        let (kl, kr) = (key(Key::ArrowLeft), key(Key::ArrowRight));
        if (self.button(ui, lr, "‹", Look::Glass, w > 0) || kl) && w > 0 {
            self.world -= 1;
        }
        let more = w + 1 < WORLDS && can(w + 1);
        if (self.button(ui, rr, "›", Look::Glass, more) || kr) && more {
            self.world += 1;
        }
        let p = ui.painter().clone();
        p.text(bar.center() - vec2(0.0, 10.0 * u), Align2::CENTER_CENTER, WORLD[w].name, title_font(25.0 * u), col(mix(th.glow, CREAM, 0.35)));
        p.text(bar.center() + vec2(0.0, 14.0 * u), Align2::CENTER_CENTER, WORLD[w].line, body(13.0 * u), col(DIM));
        for k in 0..WORLDS {
            let x = bar.center().x + (k as f32 - 2.5) * 15.0 * u;
            let c = if k == w { fade(ICE, 1.0) } else if can(k) { fade(ICE, 0.42) } else { fade(DIM, 0.22) };
            p.circle_filled(pos2(x, bar.bottom() + 8.0 * u), if k == w { 4.0 } else { 3.0 } * u, c);
        }

        let grid = Rect::from_min_max(pos2(area.left(), bar.bottom() + 24.0 * u), area.max);
        let tall = grid.height() > grid.width();
        let (cols, lines) = if tall { (3, 4) } else { (6, 2) };
        let gap = 11.0 * u;
        let mut cell = vec2((grid.width() - gap * (cols - 1) as f32) / cols as f32, (grid.height() - gap * (lines - 1) as f32) / lines as f32);
        cell.y = cell.y.min(cell.x * 1.35);
        let used = vec2(cell.x * cols as f32 + gap * (cols - 1) as f32, cell.y * lines as f32 + gap * (lines - 1) as f32);
        let o = pos2(grid.center().x - used.x / 2.0, grid.top() + ((grid.height() - used.y) / 2.0).max(0.0).min(40.0 * u));
        for k in 0..=PER_WORLD {
            let id = if k == PER_WORLD { LevelId::Boss(w) } else { LevelId::Normal(w, k) };
            let stop = id.stop();
            let mut q = Rect::from_min_size(o + vec2((k % cols) as f32 * (cell.x + gap), (k / cols) as f32 * (cell.y + gap)), cell);
            if k == PER_WORLD {
                q.max.x = o.x + used.x;
            }
            let open = match mode {
                Mode::Journey => stop <= self.save.open,
                Mode::Endless => k != PER_WORLD && self.save.cleared(id),
                _ => self.save.cleared(id),
            };
            if self.card(ui, q, id, mode, open) {
                if mode == Mode::Journey {
                    self.run_score = self.save.run_score;
                }
                self.start(id, mode);
                return;
            }
        }
    }

    fn card(&mut self, ui: &mut Ui, q: Rect, id: LevelId, mode: Mode, open: bool) -> bool {
        let u = unit(ui.max_rect());
        let stop = id.stop();
        let th = &THEME[id.world()];
        if !self.opts.tour.is_empty() && open {
            self.spots.borrow_mut().insert(id.label(), q);
        }
        let key = ui.scope_id().with(("card", stop));
        let res = ui.interact(q, key, if open { Sense::click() } else { Sense::hover() });
        if open {
            self.place(key, q, mode != Mode::Journey || stop <= self.save.open);
        }
        let h = ui.ctx().animate_bool(key, open && (res.hovered() || res.has_focus()));
        let p = ui.painter().with_clip_rect(q.expand(6.0));
        let q = q.translate(vec2(0.0, -3.0 * h * u));
        let round = 12.0 * u;
        p.rect_filled(q.translate(vec2(0.0, 4.0 * u)), round, Color32::from_black_alpha(90));
        let a = if open { 1.0 } else { 0.45 };
        gradient(&p, q, round, mix(mix(PANEL, th.lo, 0.30), th.glow, 0.10 * h), mix(PANEL, th.deep, 0.4));
        let now = mode == Mode::Journey && stop == self.save.open && open;
        let edge = if now { fade(ICE, 0.95) } else { fade(ICE, if open { 0.28 + 0.5 * h } else { 0.10 }) };
        p.rect_stroke(q, round, Stroke::new(if now { 1.8 } else { 1.0 }, edge), StrokeKind::Inside);

        let foot = 50.0 * u;
        let pic = Rect::from_min_max(q.min + vec2(8.0, 22.0) * u, pos2(q.right() - 8.0 * u, q.bottom() - foot));
        if let LevelId::Boss(w) = id {
            let rr = (pic.height() * 0.62).min(pic.width() * 0.40);
            sprite(&p, self.a.glow.id(), pic.center(), rr * 2.1, 0.0, light(th.glow, 0.34 * a));
            sprite(&p, self.a.bosses[w].id(), pic.center(), rr, 0.0, if open { Color32::WHITE } else { Color32::from_rgb(34, 36, 52) });
        } else {
            // The shape of the track, in miniature.
            let k = (pic.width() / W).min(pic.height() / H);
            let o = pic.center() - vec2(W, H) * k / 2.0;
            let lines: Vec<(Vec<Pos2>, Pos2)> = self
                .paths(stop)
                .iter()
                .map(|t| (t.pts.iter().step_by(14).map(|v| o + v.to_vec2() * k).collect(), o + t.at(t.len()).to_vec2() * k))
                .collect();
            for (l, end) in lines {
                p.add(Shape::line(l.clone(), Stroke::new(30.0 * k, fade(th.deep, 0.9))));
                p.add(Shape::line(l, Stroke::new(13.0 * k, fade(mix(th.metal, th.glow, h), 0.95 * a))));
                p.circle_filled(end, 26.0 * k, fade(hex(0x05040A), 1.0));
                p.circle_stroke(end, 26.0 * k, Stroke::new(1.2, fade(th.glow, a)));
            }
        }
        let label = if let LevelId::Boss(_) = id { "Boss".into() } else { id.label() };
        p.text(q.left_top() + vec2(10.0, 8.0) * u, Align2::LEFT_TOP, label, strong(12.5 * u), fade(DIM, a));
        fit_text(&p, pos2(q.center().x, q.bottom() - 34.0 * u), Align2::CENTER_CENTER, &id.title(), strong(14.5 * u), fade(CREAM, a), q.width() - 12.0 * u);
        let at = pos2(q.center().x, q.bottom() - 15.0 * u);
        if !open {
            lock(&p, at, 6.0 * u, fade(DIM, 0.6));
        } else {
            match mode {
                Mode::Journey => stars(&p, at, 6.2 * u, self.save.best[stop].stars, 7),
                Mode::Endless => {
                    let b = self.save.endless_best[stop];
                    p.text(at, Align2::CENTER_CENTER, if b > 0 { commas(b) } else { "Not played".into() }, body(12.5 * u), col(DIM));
                }
                _ => {
                    let b = self.save.trial_best[stop];
                    p.text(at, Align2::CENTER_CENTER, if b > 0.0 { clock(b) } else { "No time yet".into() }, body(12.5 * u), col(DIM));
                }
            }
        }
        if res.hovered() && open {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if res.clicked() && open {
            self.audio.play(Sfx::Tap, 1.2, 0.9);
        }
        res.clicked() && open
    }

    // ----- modes -----

    fn modes(&mut self, ui: &mut Ui, r: Rect) {
        let u = unit(r);
        let (area, back) = self.heading(ui, r, "Modes", "Five ways to play");
        if back {
            self.go(Screen::Title);
            return;
        }
        let tall = area.height() > area.width() * 0.9;
        let gap = 13.0 * u;
        let n = Mode::ALL.len() as f32;
        for (i, m) in Mode::ALL.into_iter().enumerate() {
            let q = if tall {
                let h = ((area.height() - gap * (n - 1.0)) / n).min(132.0 * u);
                Rect::from_min_size(area.min + vec2(0.0, i as f32 * (h + gap)), vec2(area.width(), h))
            } else {
                let w = (area.width() - gap * (n - 1.0)) / n;
                let h = area.height().min(w * 1.95);
                Rect::from_min_size(pos2(area.left() + i as f32 * (w + gap), area.center().y - h / 2.0), vec2(w, h))
            };
            let state = self.unlocked(m);
            let open = state.is_ok();
            if !self.opts.tour.is_empty() && open {
                self.spots.borrow_mut().insert(m.name().to_string(), q);
            }
            let id = ui.scope_id().with(("mode", i));
            let res = ui.interact(q, id, if open { Sense::click() } else { Sense::hover() });
            if open {
                self.place(id, q, i == 0);
            }
            let h = ui.ctx().animate_bool(id, open && (res.hovered() || res.has_focus()));
            let p = ui.painter().clone();
            let th = &THEME[[0, 2, 4, 3, 5][i]];
            let round = 14.0 * u;
            p.rect_filled(q.translate(vec2(0.0, 5.0 * u)), round, Color32::from_black_alpha(90));
            gradient(&p, q, round, mix(PANEL, th.lo, 0.45 + 0.25 * h), mix(PANEL, th.deep, 0.3));
            p.rect_stroke(q, round, Stroke::new(1.0, fade(ICE, if open { 0.3 + 0.6 * h } else { 0.12 })), StrokeKind::Inside);
            let a = if open { 1.0 } else { 0.5 };
            let best = match m {
                Mode::Journey => format!("{} stars", self.save.stars()),
                Mode::Endless => best_of(self.save.endless_best.iter().copied().max().unwrap_or(0)),
                Mode::Trial => match self.save.trial_best.iter().filter(|t| **t > 0.0).count() {
                    0 => "No times yet".into(),
                    1 => "1 time set".into(),
                    n => format!("{n} times set"),
                },
                Mode::Iron => best_of(self.save.iron_best),
                Mode::Rush => if self.save.rush_best > 0.0 { format!("Best {}", clock(self.save.rush_best)) } else { "Not finished yet".into() },
            };
            let foot = match state {
                Ok(()) => best,
                Err(e) => e.into(),
            };
            let icon = |p: &Painter, c: Pos2, s: f32| {
                sprite(p, self.a.glow.id(), c, s * 1.9, 0.0, light(th.glow, 0.35 * a));
                let tint = if open { Color32::WHITE } else { Color32::from_gray(90) };
                match m {
                    Mode::Rush => sprite(p, self.a.bosses[5].id(), c, s * 1.5, 0.0, tint),
                    Mode::Iron => view::meteor(p, &self.a, 0, c, s * 1.05, tint),
                    Mode::Trial => {
                        p.circle_filled(c, s * 0.86, fade(hex(0x0A1120), 0.95));
                        for (r, w, c2) in [(0.92, 0.13, hex(0x2B3648)), (0.94, 0.06, view::STEEL), (0.80, 0.02, ICE)] {
                            p.circle_stroke(c, s * r, Stroke::new(s * w, fade(c2, a)));
                        }
                        for k in 0..12 {
                            let d = Vec2::angled(k as f32 * TAU / 12.0);
                            p.line_segment([c + d * s * 0.62, c + d * s * 0.72], Stroke::new(s * 0.04, fade(view::STEEL, 0.8 * a)));
                        }
                        for (v, l) in [(self.time * 0.9, 0.58), (self.time * 0.09, 0.38)] {
                            p.line_segment([c, c + Vec2::angled(v - PI / 2.0) * s * l], Stroke::new(s * 0.06, fade(ICE, a)));
                        }
                        p.circle_filled(c, s * 0.08, fade(CREAM, a));
                    }
                    Mode::Endless => {
                        for k in 0..6 {
                            let at = c + Vec2::angled(k as f32 * TAU / 6.0 + self.time * 0.35) * s * 0.68;
                            view::meteor(p, &self.a, k, at, s * 0.36, tint);
                        }
                    }
                    Mode::Journey => sprite(p, self.a.cannon[self.a.glass as usize].id(), c, s * 1.5, (self.time * 0.5).sin() * 0.4, tint),
                }
            };
            if tall {
                icon(&p, pos2(q.left() + q.height() * 0.52, q.center().y), q.height() * 0.33);
                let x = q.left() + q.height() * 1.04;
                let w = q.right() - x - 14.0 * u;
                fit_text(&p, pos2(x, q.top() + q.height() * 0.24), Align2::LEFT_CENTER, m.name(), title_font(21.0 * u), fade(ICE, a), w);
                para(&p, Rect::from_min_size(pos2(x, q.top() + q.height() * 0.38), vec2(w, 60.0 * u)), m.about(), body(13.5 * u), fade(CREAM, a * 0.9), false);
                p.text(pos2(x, q.bottom() - q.height() * 0.14), Align2::LEFT_CENTER, foot, strong(12.5 * u), fade(DIM, 1.0));
            } else {
                let s = q.width() * 0.29;
                icon(&p, pos2(q.center().x, q.top() + q.width() * 0.46), s);
                let y = q.top() + q.width() * 0.96;
                fit_text(&p, pos2(q.center().x, y), Align2::CENTER_CENTER, m.name(), title_font(22.0 * u), fade(ICE, a), q.width() - 18.0 * u);
                para(&p, Rect::from_min_size(pos2(q.left() + 14.0 * u, y + 22.0 * u), vec2(q.width() - 28.0 * u, 100.0 * u)), m.about(), body(14.0 * u), fade(CREAM, a * 0.9), true);
                fit_text(&p, pos2(q.center().x, q.bottom() - 22.0 * u), Align2::CENTER_CENTER, &foot, strong(13.0 * u), fade(DIM, 1.0), q.width() - 16.0 * u);
            }
            if res.hovered() && open {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if res.clicked() && open {
                self.audio.play(Sfx::Tap, 1.2, 0.9);
                self.enter(m);
                return;
            }
        }
    }

    // ----- workshop -----

    fn perks(&mut self, ui: &mut Ui, r: Rect) {
        let u = unit(r);
        let free = self.save.free_stars();
        let (area, back) = self.heading(ui, r, "Workshop", &format!("{free} stars to spend"));
        if back {
            self.go(Screen::Title);
            return;
        }
        let items = [
            ("Comet Beacon", "Comets come more often and stay longer.", hex(0x9FE8FF)),
            ("Comet Core", "Every comet is worth more.", hex(0xFFD98A)),
            ("Power Array", "Power marbles appear more often.", hex(0xC9A8FF)),
            ("Overcharge", "Powers reach further and last longer.", hex(0xFFA070)),
        ];
        let tall = area.width() < 700.0 * u;
        let gap = 13.0 * u;
        let cols = if tall { 1 } else { 2 };
        let lines = 4 / cols;
        let cell = vec2((area.width() - gap * (cols - 1) as f32) / cols as f32, ((area.height() - 40.0 * u - gap * (lines - 1) as f32) / lines as f32).min(190.0 * u));
        let mut buy = None;
        for (i, (name, about, c)) in items.into_iter().enumerate() {
            let spare = (area.height() - 40.0 * u - cell.y * lines as f32 - gap * (lines - 1) as f32).max(0.0);
            let q = Rect::from_min_size(area.min + vec2((i % cols) as f32 * (cell.x + gap), spare * 0.4 + (i / cols) as f32 * (cell.y + gap)), cell);
            let p = ui.painter().clone();
            panel(&p, q, u, 0.82);
            let o = pos2(q.left() + 52.0 * u, q.center().y);
            sprite(&p, self.a.glow.id(), o, 58.0 * u, 0.0, light(c, 0.5));
            p.circle_filled(o, 27.0 * u, fade(hex(0x0A1120), 0.95));
            p.circle_stroke(o, 29.0 * u, Stroke::new(5.0 * u, col(hex(0x2B3648))));
            p.circle_stroke(o, 30.0 * u, Stroke::new(2.0 * u, col(view::STEEL)));
            p.circle_stroke(o, 24.5 * u, Stroke::new(1.2 * u, fade(c, 0.9)));
            sprite(&p, self.a.star.id(), o, 30.0 * u, self.time * 0.4, light(mix(c, [1.0; 3], 0.4), 1.0));
            let x = q.left() + 100.0 * u;
            let level = self.save.perks[i] as u32;
            let bw = 118.0 * u;
            let w = q.right() - x - bw - 24.0 * u;
            fit_text(&p, pos2(x, q.top() + cell.y * 0.24), Align2::LEFT_CENTER, name, title_font(21.0 * u), col(ICE), w);
            para(&p, Rect::from_min_size(pos2(x, q.top() + cell.y * 0.37), vec2(w, 60.0 * u)), about, body(14.0 * u), col(CREAM), false);
            for k in 0..3 {
                let at = pos2(x + 7.0 * u + k as f32 * 24.0 * u, q.bottom() - cell.y * 0.16);
                if k < level {
                    p.circle_filled(at, 6.5 * u, col(c));
                }
                p.circle_stroke(at, 6.5 * u, Stroke::new(1.3, fade(ICE, 0.6)));
            }
            let h = (46.0 * u).max(44.0);
            let b = Rect::from_center_size(pos2(q.right() - 14.0 * u - bw / 2.0, q.center().y), vec2(bw, h));
            if level >= 3 {
                p.text(b.center(), Align2::CENTER_CENTER, "Complete", strong(15.0 * u), col(ICE));
            } else {
                let cost = perk_cost(level);
                if self.button(ui, b, &format!("{cost} stars"), if free >= cost { Look::Main } else { Look::Glass }, free >= cost) {
                    buy = Some(i);
                }
            }
        }
        ui.painter().text(pos2(area.center().x, area.bottom() - 6.0 * u), Align2::CENTER_CENTER, "Earn up to three stars on every stop of the adventure.", body(13.5 * u), col(DIM));
        if let Some(i) = buy {
            self.save.perks[i] += 1;
            self.audio.play(Sfx::Power, 1.0, 1.0);
            self.store();
            self.award();
        }
    }

    // ----- settings and help -----

    fn settings(&mut self, ui: &mut Ui, r: Rect) {
        let u = unit(r);
        let (area, back) = self.heading(ui, r, "Settings", "Saved as you change them");
        if back {
            self.store();
            let b = self.back;
            self.go(b);
            return;
        }
        let w = area.width().min(620.0 * u);
        let row = (62.0 * u).max(52.0);
        let box_ = Rect::from_min_size(pos2(area.center().x - w / 2.0, area.top()), vec2(w, row * 6.0 + 24.0 * u));
        panel(ui.painter(), box_, u, 0.85);
        let line = |i: usize| Rect::from_min_size(box_.min + vec2(22.0 * u, 12.0 * u + i as f32 * row), vec2(w - 44.0 * u, row));
        let mut changed = false;
        for (i, name) in ["Music", "Effects"].into_iter().enumerate() {
            let q = line(i);
            let p = ui.painter().clone();
            p.text(q.left_center(), Align2::LEFT_CENTER, name, strong(16.5 * u), col(CREAM));
            let t = Rect::from_min_max(pos2(q.center().x - 10.0 * u, q.top()), q.max - vec2(8.0 * u, 0.0));
            let res = ui.interact(t.expand2(vec2(10.0 * u, 0.0)), ui.scope_id().with(name), Sense::click_and_drag());
            self.place(res.id, q, i == 0);
            let nudge = if res.has_focus() { self.step.0 as f32 * 0.1 } else { 0.0 };
            let v = if i == 0 { &mut self.save.music } else { &mut self.save.sfx };
            if nudge != 0.0 {
                *v = (*v + nudge).clamp(0.0, 1.0);
                changed = true;
                self.audio.play(Sfx::Tap, 1.0, 0.8);
            }
            if res.has_focus() {
                p.rect_stroke(q.expand2(vec2(8.0 * u, -4.0 * u)), 10.0 * u, Stroke::new(2.0, fade(hex(0x9FE8FF), 0.9)), StrokeKind::Outside);
            }
            if let (true, Some(at)) = (res.dragged() || res.clicked() || res.drag_started(), res.interact_pointer_pos()) {
                *v = ((at.x - t.left()) / t.width()).clamp(0.0, 1.0);
                changed = true;
            }
            let x = t.left() + t.width() * *v;
            let y = t.center().y;
            p.line_segment([pos2(t.left(), y), pos2(t.right(), y)], Stroke::new(5.0 * u, fade(DIM, 0.25)));
            p.line_segment([pos2(t.left(), y), pos2(x, y)], Stroke::new(5.0 * u, col(ICE)));
            view::meteor(&p, &self.a, if i == 0 { 2 } else { 0 }, pos2(x, y), 13.0 * u, Color32::WHITE);
            if res.drag_stopped() || res.clicked() {
                self.audio.play(Sfx::Chime, 1.0, 0.8);
            }
        }
        let toggles = [("Glass marbles", "The original look, instead of meteors"), ("Calm effects", "Less shaking and fewer sparks"), ("Full screen", "Or press F11")];
        for (i, (name, about)) in toggles.into_iter().enumerate() {
            let q = line(i + 2);
            let res = ui.interact(q, ui.scope_id().with(name), Sense::click());
            self.place(res.id, q, false);
            if res.has_focus() {
                ui.painter().rect_stroke(q.expand2(vec2(8.0 * u, -4.0 * u)), 10.0 * u, Stroke::new(2.0, fade(hex(0x9FE8FF), 0.9)), StrokeKind::Outside);
            }
            let v = match i { 0 => &mut self.save.glass, 1 => &mut self.save.calm, _ => &mut self.save.fullscreen };
            if res.clicked() {
                *v = !*v;
                changed = true;
                self.audio.play(Sfx::Tap, 1.0, 0.8);
                if i == 2 {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(*v));
                }
            }
            let on = ui.ctx().animate_bool(res.id, *v);
            let p = ui.painter();
            p.line_segment([q.left_top(), q.right_top()], Stroke::new(1.0, fade(DIM, 0.12)));
            p.text(q.left_center() - vec2(0.0, 9.0 * u), Align2::LEFT_CENTER, name, strong(16.5 * u), col(CREAM));
            p.text(q.left_center() + vec2(0.0, 12.0 * u), Align2::LEFT_CENTER, about, body(13.0 * u), col(DIM));
            let s = Rect::from_center_size(pos2(q.right() - 32.0 * u, q.center().y), vec2(50.0, 28.0) * u);
            p.rect_filled(s, 14.0 * u, fade(mix(hex(0x2A3050), hex(0x3F93CF), on), 1.0));
            p.circle_filled(pos2(s.left() + 14.0 * u + 22.0 * u * on, s.center().y), 10.5 * u, col(CREAM));
        }
        self.updates_row(ui, line(5), u);
        if changed {
            self.audio.send(Msg::Volume { music: self.save.music, sfx: self.save.sfx });
            self.store();
        }
        let h = (46.0 * u).max(44.0);
        let y = box_.bottom() + 22.0 * u;
        if self.confirm_reset {
            ui.painter().text(pos2(area.center().x, y + 8.0 * u), Align2::CENTER_CENTER, format!("Erase all of {}'s stars, times and victories? This can't be undone.", self.save.called(self.slot)), body(14.5 * u), col(CREAM));
            let y = y + 28.0 * u;
            if self.button(ui, Rect::from_min_size(pos2(area.center().x - 170.0 * u, y), vec2(160.0 * u, h)), "Keep it", Look::Main, true) {
                self.confirm_reset = false;
            }
            if self.button(ui, Rect::from_min_size(pos2(area.center().x + 10.0 * u, y), vec2(160.0 * u, h)), "Erase", Look::Glass, true) {
                let old = self.save.clone();
                self.save = Save { music: old.music, sfx: old.sfx, glass: old.glass, calm: old.calm, fullscreen: old.fullscreen, controls: old.controls, name: old.name, ..Save::default() };
                self.toasts.clear();
                self.run_score = 0;
                self.world = 0;
                self.confirm_reset = false;
                self.store();
            }
        } else {
            let half = (w - 14.0 * u) / 2.0;
            if self.button(ui, Rect::from_min_size(pos2(box_.left(), y), vec2(half, h)), "Controls", Look::Glass, true) {
                self.go(Screen::Controls);
            } else if self.button(ui, Rect::from_min_size(pos2(box_.right() - half, y), vec2(half, h)), "Reset progress", Look::Glass, true) {
                self.confirm_reset = true;
            }
        }
    }

    /// Choosing keys and controller buttons.
    fn controls(&mut self, ui: &mut Ui, r: Rect) {
        let u = unit(r);
        // While waiting for a key, whatever is pressed is the answer and works nothing else.
        let waiting = self.listen;
        let mut refocus = false;
        if let Some((act, pad)) = waiting {
            let key = ui.input(|i| i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, .. } => Some(*key),
                _ => None,
            }));
            let hit = self.pad.hit;
            let stop = key == Some(Key::Escape) || hit.start || hit.back || self.pad.back || ui.input(|i| i.pointer.any_pressed());
            let new = if pad { controls::pressed(&hit) } else { key.filter(|k| !controls::fixed(*k)).map(|k| k.name()) };
            if stop {
                self.listen = None;
                refocus = true;
            } else if let Some(n) = new {
                self.save.controls.bind(act, pad, n);
                self.store();
                self.audio.play(Sfx::Chime, 1.0, 0.8);
                self.listen = None;
                refocus = true;
            }
        }
        let live = waiting.is_none();
        let (area, back) = self.heading(ui, r, "Controls", "Pick a box, then press what you want instead");
        if back && live {
            self.go(Screen::Settings);
            return;
        }
        // (a TV has no keyboard to set up)
        let sides: &[bool] = if cfg!(target_os = "android") { &[true] } else { &[false, true] };
        let w = area.width().min(820.0 * u);
        let h = (46.0 * u).max(44.0);
        let foot = h + 52.0 * u;
        let top = 40.0 * u;
        let row = ((area.height() - foot - top - 12.0 * u) / ACTIONS.len() as f32).min(62.0 * u);
        let q = Rect::from_min_size(pos2(area.center().x - w / 2.0, area.top()), vec2(w, top + row * ACTIONS.len() as f32 + 12.0 * u));
        panel(ui.painter(), q, u, 0.86);
        let inner = q.shrink2(vec2(22.0 * u, 0.0));
        let name_w = inner.width() * if sides.len() == 2 { 0.30 } else { 0.45 };
        let cell_w = (inner.width() - name_w) / sides.len() as f32;
        let p = ui.painter().clone();
        for (k, pad) in sides.iter().enumerate() {
            let x = inner.left() + name_w + (k as f32 + 0.5) * cell_w;
            p.text(pos2(x, q.top() + top / 2.0 + 4.0 * u), Align2::CENTER_CENTER, if *pad { "Controller" } else { "Keyboard" }, title_font(16.0 * u), col(ICE));
        }
        for (i, name) in ACTIONS.into_iter().enumerate() {
            let y = q.top() + top + i as f32 * row;
            p.line_segment([pos2(inner.left(), y), pos2(inner.right(), y)], Stroke::new(1.0, fade(DIM, 0.12)));
            p.text(pos2(inner.left(), y + row / 2.0), Align2::LEFT_CENTER, name, strong(16.0 * u), col(CREAM));
            for (k, pad) in sides.iter().copied().enumerate() {
                let c = Rect::from_min_size(pos2(inner.left() + name_w + k as f32 * cell_w, y), vec2(cell_w, row)).shrink2(vec2(6.0 * u, 5.0 * u));
                if pad && i >= PADS {
                    let t = if i == PAUSE { "Start" } else { "Left stick or d-pad" };
                    p.text(c.center(), Align2::CENTER_CENTER, t, body(14.5 * u), col(DIM));
                    continue;
                }
                let res = ui.interact(c, ui.scope_id().with(("bind", i, pad)), Sense::click());
                self.place(res.id, c, i == 0 && k == 0);
                if !self.opts.tour.is_empty() {
                    self.spots.borrow_mut().insert(format!("{name} {}", if pad { "button" } else { "key" }), c);
                }
                if live && res.clicked() {
                    self.listen = Some((i, pad));
                    self.audio.play(Sfx::Tap, 1.0, 0.8);
                }
                if refocus && waiting == Some((i, pad)) {
                    res.request_focus();
                }
                let on = self.listen == Some((i, pad));
                let lit = on || (self.listen.is_none() && (res.hovered() || res.has_focus()));
                p.rect_filled(c, 9.0 * u, fade(if lit { hex(0x24406A) } else { PANEL }, 0.85));
                p.rect_stroke(c, 9.0 * u, Stroke::new(if on { 2.0 } else { 1.0 }, fade(ICE, if lit { 0.9 } else { 0.28 })), StrokeKind::Inside);
                let t = if !on { self.save.controls.names(i, pad) } else if pad { "Press a button...".into() } else { "Press a key...".into() };
                let mut f = strong(15.0 * u);
                let wide = p.layout_no_wrap(t.clone(), f.clone(), Color32::WHITE).size().x;
                f.size *= ((c.width() - 16.0 * u) / wide).min(1.0);
                p.text(c.center(), Align2::CENTER_CENTER, t, f, if on { col(ICE) } else { col(CREAM) });
                if res.hovered() && live {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        }
        let note = match self.listen {
            Some(_) if cfg!(target_os = "android") => "Back or Start cancels.",
            Some(_) => "Esc or Start cancels.",
            None if cfg!(target_os = "android") => "D-pad down also swaps, and d-pad up hops.",
            None => "Click always fires, right-click swaps and Esc pauses. D-pad down also swaps, and d-pad up hops.",
        };
        let g = p.layout(note.into(), body(13.5 * u), col(DIM), w);
        p.galley(pos2(area.center().x - g.size().x / 2.0, q.bottom() + 12.0 * u), g, Color32::WHITE);
        let b = Rect::from_min_size(pos2(area.center().x - 110.0 * u, q.bottom() + 46.0 * u), vec2(220.0 * u, h));
        if self.button(ui, b, "Reset controls", Look::Glass, true) && live {
            self.save.controls = Controls::default();
            self.store();
        }
    }

    /// The last line of the settings: this version, and how an update is going.
    fn updates_row(&mut self, ui: &mut Ui, q: Rect, u: f32) {
        let at = self.updater.poll();
        let (about, act) = match &at {
            Up::Idle => (format!("This is version {}", update::CURRENT), "Check"),
            Up::Checking => ("Looking for a newer version".to_string(), ""),
            Up::Latest => (format!("Version {} is the newest", update::CURRENT), "Check"),
            Up::Found { version, .. } => (format!("Version {version} is ready"), if self.updater.kind.can_install() { "Install" } else { "Open page" }),
            Up::Downloading { version, got, total } => (format!("Downloading {version}: {}%", got * 100 / (*total).max(1)), "Cancel"),
            Up::Installing { version, note } => (if note.is_empty() { format!("Installing {version}") } else { note.clone() }, ""),
            Up::Restarting => ("Restarting as the new version".to_string(), ""),
            Up::Failed { msg } => (msg.clone(), "Try again"),
        };
        let p = ui.painter().clone();
        let bw = 130.0 * u;
        p.line_segment([q.left_top(), q.right_top()], Stroke::new(1.0, fade(DIM, 0.12)));
        p.text(q.left_center() - vec2(0.0, 11.0 * u), Align2::LEFT_CENTER, "Updates", strong(16.5 * u), col(CREAM));
        let room = q.width() - bw - 30.0 * u;
        let long = p.layout_no_wrap(about.clone(), body(13.0 * u), Color32::WHITE).size().x > room;
        para(&p, Rect::from_min_size(q.left_center() + vec2(0.0, if long { -1.0 } else { 3.0 } * u), vec2(room, 40.0 * u)), &about, body(if long { 11.5 } else { 13.0 } * u), col(DIM), false);
        if let Up::Downloading { got, total, .. } = &at {
            let f = *got as f32 / (*total).max(1) as f32;
            p.line_segment([q.left_bottom() - vec2(0.0, 5.0 * u), pos2(q.left() + room * f, q.bottom() - 5.0 * u)], Stroke::new(3.0 * u, col(ICE)));
        }
        let b = Rect::from_center_size(pos2(q.right() - bw / 2.0, q.center().y), vec2(bw, 40.0 * u));
        if at == Up::Restarting {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if !act.is_empty() && self.button(ui, b, act, if act == "Install" { Look::Main } else { Look::Glass }, true) {
            match at {
                Up::Found { .. } if act == "Install" => self.updater.install(),
                Up::Found { .. } => update::open_page(&update::release_page()),
                Up::Downloading { .. } => self.updater.cancel(),
                _ => self.updater.check(),
            }
        }
        if let Up::Found { notes, .. } = &at {
            // what's new, beside the settings when there's room
            let r = ui.max_rect();
            let x = q.right() + 44.0 * u;
            let w = (r.right() - x - 24.0 * u).min(280.0 * u);
            if w > 180.0 * u && !notes.is_empty() {
                let text = notes.iter().take(7).map(|n| format!("\u{2022} {n}")).collect::<Vec<_>>().join("\n");
                let g = p.layout(text, body(13.0 * u), col(CREAM), w - 36.0 * u);
                let h = (g.size().y + 60.0 * u).min(380.0 * u);
                let c = Rect::from_min_size(pos2(x, q.bottom() - h), vec2(w, h));
                panel(&p, c, u, 0.92);
                p.text(c.min + vec2(18.0, 24.0) * u, Align2::LEFT_CENTER, "What's new", strong(15.0 * u), col(ICE));
                p.with_clip_rect(c.shrink(8.0 * u)).galley(c.min + vec2(18.0, 42.0) * u, g, Color32::WHITE);
            }
        }
    }

    fn help(&mut self, ui: &mut Ui, r: Rect) {
        let u = unit(r);
        let (area, back) = self.heading(ui, r, "How to play", ["The basics", "Power marbles"][self.help_page.min(1)]);
        if back {
            let b = self.back;
            self.go(b);
            return;
        }
        let w = area.width().min(820.0 * u);
        let h = (46.0 * u).max(44.0);
        let q = Rect::from_min_max(pos2(area.center().x - w / 2.0, area.top()), pos2(area.center().x + w / 2.0, area.bottom() - h - 16.0 * u));
        panel(ui.painter(), q, u, 0.86);
        let p = ui.painter().clone();
        let inner = q.shrink(24.0 * u);
        if self.help_page == 0 {
            let c = &self.save.controls;
            let way = |mouse: &str, act: usize| {
                if cfg!(target_os = "android") {
                    format!("Press {}.", c.names(act, true))
                } else {
                    format!("{mouse}, or press {}. Controller: {}.", c.names(act, false), c.names(act, true))
                }
            };
            let (aim, fire, swap) = (
                if cfg!(target_os = "android") { "Use the left stick or d-pad." } else { "Move the mouse. Controller: left stick or d-pad." },
                way("Click", FIRE),
                way("Right-click", SWAP) + " Saves a power for later, too.",
            );
            let hop = format!("Some tracks have two pads. {}", way("Click the empty one to switch", HOP));
            let rows = [
                ("Aim", aim),
                ("Fire", &fire),
                ("Swap", &swap),
                ("Hop", &hop),
                ("Match", "Three or more of one colour vanish."),
                ("Chain", "If the ends left behind match, they snap together. Set these up for big scores."),
                ("Thread", "Shoot through gaps in the chain for a bonus."),
                ("Horizon", "Fill it and no more marbles roll in. Then clear the rest."),
                ("Stars", "One to clear it, one for speed, one for never letting the chain get close."),
            ];
            let step = inner.height() / rows.len() as f32;
            let lead = 108.0 * u;
            for (i, (a, b)) in rows.into_iter().enumerate() {
                let y = inner.top() + (i as f32 + 0.5) * step;
                p.text(pos2(inner.left(), y), Align2::LEFT_CENTER, a, title_font(18.0 * u), col(ICE));
                let g = p.layout(b.into(), body(15.0 * u), col(CREAM), inner.width() - lead);
                p.galley(pos2(inner.left() + lead, y - g.size().y / 2.0), g, Color32::WHITE);
            }
        } else {
            let cols = if inner.width() > 560.0 * u { 2 } else { 1 };
            let lines = Power::ALL.len().div_ceil(cols);
            let cell = vec2(inner.width() / cols as f32, inner.height() / lines as f32);
            for (i, pw) in Power::ALL.into_iter().enumerate() {
                let o = inner.min + vec2((i % cols) as f32 * cell.x, (i / cols) as f32 * cell.y);
                let c = view::power_color(pw);
                let m = o + vec2(26.0 * u, cell.y / 2.0);
                // the same badge as on the track (badge.rs)
                let (cr, cg, cb) = crate::level::PALETTE[i % 5];
                let e = [cr, cg, cb].map(|v| v as f32 / 255.0);
                sprite(&p, self.a.glow.id(), m, 40.0 * u, 0.0, light(e, 0.6));
                view::badge(&p, &self.a, pw, i % 5, m, 19.0 * u);
                let x = o.x + 58.0 * u;
                let g = p.layout(pw.about().into(), body(14.0 * u), col(CREAM), cell.x - 72.0 * u);
                let top = m.y - (g.size().y + 22.0 * u) / 2.0;
                p.text(pos2(x, top), Align2::LEFT_TOP, pw.name(), title_font(17.0 * u), col(c));
                p.galley(pos2(x, top + 23.0 * u), g, Color32::WHITE);
            }
        }
        let b = Rect::from_center_size(pos2(area.center().x, area.bottom() - h / 2.0), vec2(220.0 * u, h));
        if self.button(ui, b, ["Power marbles", "The basics"][self.help_page.min(1)], Look::Main, true) {
            self.help_page ^= 1;
        }
    }

    // ----- playing -----

    fn playing(&mut self, ui: &mut Ui, r: Rect, dt: f32) {
        let Some(mut p) = self.play.take() else {
            self.go(Screen::Title);
            return;
        };
        let u = unit(r);
        let ctx = ui.ctx().clone();
        // Layout: a strip on top for the score, the rest for the field.
        let tall = r.height() > r.width();
        let hud_h = if tall { 104.0 } else { 62.0 } * u;
        let hud = Rect::from_min_size(r.min, vec2(r.width(), hud_h));
        let margin = if tall { 4.0 } else { 6.0 } * u;
        let v = View::fit(Rect::from_min_max(pos2(r.left() + margin, hud.bottom()), r.max - vec2(margin, margin)));
        self.field = v;

        let pause_r = Rect::from_min_size(pos2(r.right() - (46.0 * u).max(44.0) - 12.0 * u, r.top() + 9.0 * u), Vec2::splat((44.0 * u).max(44.0)));
        let over = p.result.is_some();
        let focus = ctx.input(|i| i.focused);
        if !focus && self.opts.shot.is_none() && !over && !p.paused && self.time > 1.0 && matches!(p.game.phase, Phase::Play) {
            p.paused = true;
        }
        if (ctx.input(|i| i.key_pressed(Key::Escape) || self.save.controls.key_hit(PAUSE, i)) || self.pad.hit.start || self.pad.back || self.pad.hit.back) && !over {
            p.paused = !p.paused;
            self.confirm_quit = false;
        }

        // Input.
        let pointer = ctx.input(|i| i.pointer.latest_pos());
        if !p.paused && !over && self.opts.shot.is_none() {
            let c = &self.save.controls;
            let (press, second, swap) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.secondary_pressed(), c.key_hit(SWAP, i)));
            let (fire, hop) = ctx.input(|i| (c.key_hit(FIRE, i), c.key_hit(HOP, i)));
            let turn = ctx.input(|i| c.key_held(RIGHT, i) as i32 - c.key_held(LEFT, i) as i32) as f32;
            if let Some(q) = pointer.filter(|_| !self.by_pad) {
                let at = v.from(q);
                if !pause_r.expand(4.0).contains(q) && !hud.contains(q) {
                    p.game.aim_at(at, dt);
                    if press {
                        if p.game.other_stand().is_some_and(|s| s.distance(at) < 56.0) {
                            p.game.hop();
                        } else {
                            p.game.fire();
                        }
                    }
                }
            }
            self.pad_play(&mut p, dt);
            if second || swap {
                p.game.swap();
            }
            if hop {
                p.game.hop();
            }
            if turn != 0.0 {
                match p.game.level.mount {
                    Mount::Rail { x0, x1, .. } => p.game.pos.x = (p.game.pos.x + turn * 560.0 * dt).clamp(x0, x1),
                    Mount::Column { y0, y1, .. } => p.game.pos.y = (p.game.pos.y + turn * 560.0 * dt).clamp(y0, y1),
                    _ => p.game.dir = Vec2::angled(p.game.dir.angle() + turn * 2.6 * dt),
                }
            }
            if fire {
                p.game.fire();
            }
        }

        if self.opts.scene.as_deref() == Some("pull:0") && self.audio.finale_ready() && p.game.time > 0.0 {
            p.game.beat_boss();
        }

        // Time.
        if !p.paused && self.opts.shot.is_none() {
            p.acc += dt;
            while p.acc >= DT {
                p.acc -= DT;
                if self.opts.bench {
                    self.auto.act(&mut p.game);
                }
                p.game.step();
                p.worst = p.worst.max(p.game.tracks.iter().map(|t| t.front_frac()).fold(0.0, f32::max) * if p.game.time > 0.0 { 1.0 } else { 0.0 });
            }
            let ev: Vec<Ev> = p.game.events.drain(..).collect();
            for e in &ev {
                p.fx.event(e, &p.game);
                // (no fanfare for the very last boss: its black hole has other plans)
                if !(p.game.last && matches!(e, Ev::Won)) {
                    self.sounds(e);
                }
            }
            if !ev.is_empty() && !self.opts.bench {
                p.run.see(&ev, &p.game, &mut self.save.tally);
                self.award();
            }
            p.fx.step(dt, &p.game);
            let calm = matches!(p.game.phase, Phase::Won | Phase::Lost | Phase::Sweep);
            self.audio.send(Msg::Danger(if calm { 0.0 } else { p.game.danger() }));
        }
        if matches!(p.game.phase, Phase::Won | Phase::Lost) && !over {
            self.play = Some(p);
            self.finish();
            p = self.play.take().unwrap();
        }

        // the score fades as the last level falls into its black hole
        let solid = ui.opacity();
        ui.set_opacity(solid * (1.0 - p.pull * 1.6).max(0.0));
        view::draw(&ui.painter().with_clip_rect(r), &v, &p.fx);
        self.hud(ui, hud, &p, tall);
        ui.set_opacity(solid);
        if !over && !p.paused {
            let res = ui.interact(pause_r, ui.scope_id().with("pause"), Sense::click());
            let h = ctx.animate_bool(res.id, res.hovered());
            let q = ui.painter();
            q.rect_filled(pause_r, 10.0 * u, fade(mix(PANEL, hex(0x24406A), h), 0.8));
            q.rect_stroke(pause_r, 10.0 * u, Stroke::new(1.0, fade(ICE, 0.35 + 0.5 * h)), StrokeKind::Inside);
            for s in [-1.0, 1.0] {
                q.rect_filled(Rect::from_center_size(pause_r.center() + vec2(5.0 * s * u, 0.0), vec2(4.5, 17.0) * u), 1.5, col(CREAM));
            }
            if res.clicked() {
                p.paused = true;
                self.audio.play(Sfx::Tap, 1.0, 0.8);
            }
            self.captions(ui, r, &v, &p);
        }
        self.play = Some(p);
        let Some(p) = &mut self.play else { return };
        if let Some(o) = p.result {
            p.end_t += dt;
            // beating the last boss of the adventure: the ending, once the dust settles
            // its black hole grows into the ending's (which waits a little for its music)
            if o.won && p.game.last {
                let quiet = self.opts.shot.is_some() || !self.opts.tour.is_empty();
                if self.opts.shot.is_none() && (p.pull > 0.0 || (p.end_t > 0.7 && (quiet || p.end_t > 8.0 || self.audio.finale_ready()))) {
                    if p.pull == 0.0 {
                        self.audio.send(Msg::Pull(true));
                    }
                    p.pull += if quiet { 1.0 / 60.0 } else { dt };
                }
                if p.pull >= crate::finale::PULL {
                    self.begin_finale();
                    // (it's the same picture: no fade from black)
                    self.fade = 1.0;
                    self.audio.send(Msg::Finale(true));
                }
                return;
            }
            self.end_card(ui, r);
        } else if p.paused {
            self.pause_card(ui, r);
        }
    }

    /// Aim, fire, swap and hop with a controller or a TV remote.
    fn pad_play(&mut self, p: &mut Play, dt: f32) {
        let (f, h) = (self.pad, self.pad.held);
        let g = &mut p.game;
        if !self.by_pad {
            return;
        }
        // the d-pad starts gently for fine aim, then picks up speed
        let (dx, dy) = (h.dx as f32, h.dy as f32);
        self.held = if h.dx != 0 || h.dy != 0 { self.held + dt } else { 0.0 };
        let ramp = 0.22 + 0.78 * (self.held / 0.55).min(1.0);
        match g.level.mount {
            Mount::Rail { x0, x1, .. } => g.pos.x = (g.pos.x + (h.lx * 780.0 + h.rx * 240.0 + dx * 620.0 * ramp) * dt).clamp(x0, x1),
            Mount::Column { y0, y1, .. } => {
                g.pos.y = (g.pos.y + (h.ly * 780.0 + h.ry * 240.0 + dy * 620.0 * ramp) * dt).clamp(y0, y1);
                // left and right turn a middle column's cannon round
                let side = if dx != 0.0 { dx } else { h.lx };
                if side.abs() > 0.45 && side.abs() > h.ly.abs() {
                    g.face(side);
                }
            }
            _ => {
                let mut a = g.dir.angle();
                if h.lx.hypot(h.ly) > 0.45 {
                    // point the stick where the shot should go
                    let d = (h.ly.atan2(h.lx) - a + PI).rem_euclid(TAU) - PI;
                    a += d * (dt * 22.0).min(1.0);
                }
                a += (h.rx * 1.2 + dx * 2.6 * ramp) * dt;
                g.dir = Vec2::angled(a);
            }
        }
        let twin = matches!(g.level.mount, Mount::Twin(..));
        if self.save.controls.hit(HOP, &f.hit) || (twin && f.hit.dpad.1 < 0) {
            g.hop();
        }
        if self.save.controls.hit(SWAP, &f.hit) || (f.hit.dpad.1 > 0 && !matches!(g.level.mount, Mount::Column { .. })) {
            g.swap();
        }
        if self.save.controls.hit(FIRE, &f.hit) {
            g.fire();
        }
    }

    fn hud(&self, ui: &Ui, hud: Rect, play: &Play, tall: bool) {
        let g = &play.game;
        let u = unit(ui.max_rect());
        let p = ui.painter();
        let th = &THEME[g.level.id.world()];
        // A soft shade so text reads over any floor.
        let mut m = egui::Mesh::default();
        let (top, low) = (fade(th.deep, 0.92), fade(th.deep, 0.0));
        let e = hud.bottom() + 14.0 * u;
        for (q, c) in [(hud.left_top(), top), (hud.right_top(), top), (pos2(hud.right(), e), low), (pos2(hud.left(), e), low)] {
            m.colored_vertex(q, c);
        }
        m.indices.extend([0, 1, 2, 0, 2, 3]);
        p.add(Shape::mesh(m));

        let pad = 18.0 * u;
        let y = hud.top() + 31.0 * u;
        let right = hud.right() - 72.0 * u;
        let name = match play.mode {
            Mode::Endless => format!("{}  stage {}", g.level.id.title(), g.stage),
            _ => format!("{}  {}", g.level.id.label(), g.level.id.title()),
        };
        // Score.
        let score = if matches!(play.mode, Mode::Iron) { self.run_score + g.score } else { g.score };
        let sx = if tall { right } else { right - 4.0 * u };
        p.text(pos2(sx, y - 7.0 * u), Align2::RIGHT_CENTER, commas(score), title_font(25.0 * u), col(ICE));
        let small = match play.mode {
            Mode::Trial | Mode::Rush => clock(g.time + if play.mode == Mode::Rush && play.result.is_none() { self.run_time } else { 0.0 }),
            _ => "score".into(),
        };
        p.text(pos2(sx, y + 14.0 * u), Align2::RIGHT_CENTER, small, body(12.5 * u), col(DIM));
        // Name and lives.
        p.text(pos2(hud.left() + pad, y - 7.0 * u), Align2::LEFT_CENTER, name, strong(15.5 * u), col(CREAM));
        let at = pos2(hud.left() + pad, y + 14.0 * u);
        if play.mode == Mode::Journey {
            // lives: a small cannon for each try left
            let label = p.text(at, Align2::LEFT_CENTER, "Lives", body(12.5 * u), col(DIM));
            let cannon = self.a.cannon[self.a.glass as usize].id();
            for k in 0..self.save.lives as usize {
                sprite(p, cannon, pos2(label.right() + (13.0 + k as f32 * 19.0) * u, at.y), 9.5 * u, 0.0, Color32::WHITE);
            }
        } else {
            let t = match play.mode {
                Mode::Endless => format!("Best {}", commas(self.save.endless_best[g.level.id.stop()])),
                Mode::Iron => "One life".into(),
                Mode::Trial => { let b = self.save.trial_best[g.level.id.stop()]; if b > 0.0 { format!("Best {}", clock(b)) } else { "Set a time".into() } }
                _ => "One life".into(),
            };
            p.text(at, Align2::LEFT_CENTER, t, body(12.5 * u), col(DIM));
        }
        // The bar: light gathered, or the boss's strength.
        let bar = if tall {
            Rect::from_min_size(pos2(hud.left() + pad, hud.top() + 70.0 * u), vec2(hud.width() - pad * 2.0, 15.0 * u))
        } else {
            let w = (hud.width() * 0.36).min(460.0 * u);
            Rect::from_center_size(pos2(hud.center().x - 10.0 * u, y), vec2(w, 17.0 * u))
        };
        let round = bar.height() / 2.0;
        p.rect_filled(bar.expand(3.0 * u), round + 3.0 * u, fade(art::mul(th.metal, 0.5), 1.0));
        p.rect_filled(bar.expand(1.5 * u), round + 1.5 * u, fade(hex(0xC4D8F0), 0.55));
        p.rect_filled(bar, round, col(th.deep));
        let (f, c, label) = match &g.boss {
            Some(b) => (b.hp / 100.0, hex(0xFF6A4A), WORLD[b.kind].boss),
            None if !g.spawning => (1.0, th.glow, "Clear the rest"),
            None => (play.fx.bar(), th.glow, "Horizon"),
        };
        if f > 0.0 {
            let q = Rect::from_min_size(bar.min, vec2((bar.width() * f).max(bar.height()), bar.height()));
            gradient(p, q, round, mix(c, [1.0; 3], 0.35), art::mul(c, 0.72));
            let glow = if g.spawning && g.boss.is_none() { 0.5 } else { 0.4 + 0.3 * (self.time * 5.0).sin() };
            sprite(p, self.a.glow.id(), pos2(q.right() - round, q.center().y), 24.0 * u, 0.0, light(c, glow));
        }
        shade_text(p, bar.center(), Align2::CENTER_CENTER, label, strong(11.5 * u), col(CREAM), 0.9);
    }

    /// Opening title, short lessons and big announcements.
    fn captions(&self, ui: &Ui, r: Rect, v: &View, play: &Play) {
        let (g, u) = (&play.game, unit(r));
        let p = ui.painter();
        let id = g.level.id;
        let mid = v.to(pos2(W / 2.0, H / 2.0));
        if g.phase == Phase::Intro {
            let t = g.phase_t;
            let a = smooth(0.0, 0.25, t) * smooth(1.7, 1.35, t);
            let boss = matches!(id, LevelId::Boss(_));
            let h = if boss { 150.0 } else { 120.0 } * u;
            let q = Rect::from_center_size(mid, vec2(r.width(), h));
            let mut m = egui::Mesh::default();
            for (x, k) in [(0.0, 0.0), (0.22, 0.86), (0.78, 0.86), (1.0, 0.0)] {
                for y in [q.top(), q.bottom()] {
                    m.colored_vertex(pos2(q.left() + x * q.width(), y), fade(hex(0x05060E), k * a));
                }
            }
            for i in 0..3u32 {
                let b = i * 2;
                m.indices.extend([b, b + 1, b + 2, b + 1, b + 2, b + 3]);
            }
            p.add(Shape::mesh(m));
            let lead = if boss { "Boss".to_string() } else { format!("{}   {}", WORLD[id.world()].name, id.label()) };
            p.text(mid - vec2(0.0, if boss { 50.0 } else { 32.0 } * u), Align2::CENTER_CENTER, lead, body(15.0 * u), fade(DIM, a));
            fit_text(p, mid + vec2(0.0, if boss { -14.0 } else { 10.0 } * u), Align2::CENTER_CENTER, &id.title(), title_font(44.0 * u), fade(ICE, a), r.width() * 0.9);
            if boss {
                fit_text(p, mid + vec2(0.0, 26.0 * u), Align2::CENTER_CENTER, WORLD[id.world()].boss_line, title_font(18.0 * u), fade(CREAM, a), r.width() * 0.9);
            }
            return;
        }
        let c = &self.save.controls;
        let (fire, swap, hop);
        let lesson = match id {
            LevelId::Boss(w) if g.time < 8.0 => Some(WORLD[w].hint),
            LevelId::Normal(0, 0) if g.time < 7.0 => Some(if self.by_pad {
                fire = format!("Aim with the left stick, fire with {}. Match three or more.", c.brief(FIRE, true));
                fire.as_str()
            } else { "Aim with the mouse and click to fire. Match three or more." }),
            LevelId::Normal(0, 0) if g.time < 14.0 => Some("Fill the bar to stop new marbles, then clear the rest."),
            LevelId::Normal(0, 1) if g.time < 8.0 => Some({
                swap = if self.by_pad { format!("Press {} to swap your two marbles.", c.brief(SWAP, true)) } else { format!("Right-click or {} swaps your two marbles.", c.brief(SWAP, false)) };
                swap.as_str()
            }),
            LevelId::Normal(0, 2) if g.time < 8.0 => Some("Glowing marbles hold powers. Match them to set them off."),
            LevelId::Normal(0, 3) if g.time < 8.0 => Some("Hit a comet when one appears. It fills the bar faster."),
            _ => match g.level.mount {
                m if m.two_sided() && self.by_pad && g.time < 6.0 => Some("This cannon slides. Push left or right to turn it round."),
                Mount::Rail { .. } | Mount::Column { .. } if g.time < 6.0 => Some("This cannon slides. Line up and fire."),
                Mount::Twin(..) if g.time < 7.0 => Some({
                    hop = if self.by_pad { format!("Press {} to hop to the other pad.", c.brief(HOP, true)) } else { format!("Click the other pad, or press {}, to hop across.", c.brief(HOP, false)) };
                    hop.as_str()
                }),
                _ => None,
            },
        };
        if let Some(t) = lesson {
            let a = smooth(0.0, 0.5, g.time);
            let f = strong(15.5 * u);
            let gal = p.layout(t.into(), f, fade(CREAM, a), r.width() * 0.82);
            let size = gal.size() + vec2(34.0, 18.0) * u;
            // at the bottom, or under the bar where the cannon's rail runs along the bottom
            let y = if matches!(g.level.mount, Mount::Rail { .. }) { r.top() + 64.0 * u + size.y / 2.0 } else { r.bottom() - size.y / 2.0 - 14.0 * u };
            let q = Rect::from_center_size(pos2(r.center().x, y), size);
            p.rect_filled(q, 12.0 * u, fade(PANEL, 0.88 * a));
            p.rect_stroke(q, 12.0 * u, Stroke::new(1.0, fade(ICE, 0.45 * a)), StrokeKind::Inside);
            p.galley(q.center() - gal.size() / 2.0, gal, Color32::WHITE);
        }
    }

    fn pause_card(&mut self, ui: &mut Ui, r: Rect) {
        let Some((id, mode, cost)) = self.play.as_ref().map(|p| (p.game.level.id, p.mode, p.mode == Mode::Journey && p.game.begun && matches!(p.game.phase, Phase::Play | Phase::Losing))) else { return };
        let u = unit(r);
        // No starting over in the adventure (that would dodge losing a life), nor in a one-life run.
        let again = matches!(mode, Mode::Endless | Mode::Trial);
        let slots = if self.confirm_quit || again { 3 } else { 2 };
        let h = (48.0 * u).max(44.0);
        ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(150));
        let q = Rect::from_center_size(r.center(), vec2((360.0 * u).min(r.width() - 32.0), 86.0 * u + slots as f32 * (h + 12.0 * u) + 16.0 * u));
        block(ui, q);
        panel(ui.painter(), q, u, 0.96);
        ui.painter().text(pos2(q.center().x, q.top() + 44.0 * u), Align2::CENTER_CENTER, if self.confirm_quit { "Quit this track?" } else { "Paused" }, title_font(29.0 * u), col(ICE));
        let w = q.width() - 56.0 * u;
        let at = |i: usize| Rect::from_min_size(pos2(q.left() + 28.0 * u, q.top() + 86.0 * u + i as f32 * (h + 12.0 * u)), vec2(w, h));
        if self.confirm_quit {
            let t = if matches!(mode, Mode::Iron | Mode::Rush) {
                "You'll lose your progress. This run isn't saved.".to_string()
            } else if cost && self.save.lives <= 1 {
                format!("You'll lose your progress and your last life, and go back to {}.", LevelId::Normal(self.save.open / 11, 0).label())
            } else if cost {
                "You'll lose your progress on this track, and a life.".to_string()
            } else {
                "You'll lose your progress on this track.".to_string()
            };
            para(ui.painter(), at(0).translate(vec2(0.0, -6.0 * u)), &t, body(15.0 * u), col(CREAM), true);
            if self.button(ui, at(1), "Stay", Look::Main, true) {
                self.confirm_quit = false;
            }
            if self.button(ui, at(2), "Quit", Look::Glass, true) {
                self.confirm_quit = false;
                if cost {
                    // (out of lives: the end card says so, and leads back to the world's first track)
                    self.finish();
                    if self.play.as_ref().and_then(|p| p.result).is_some_and(|o| o.over) {
                        return;
                    }
                }
                self.go(if matches!(mode, Mode::Iron | Mode::Rush) { Screen::Modes } else { Screen::Map(mode) });
            }
            return;
        }
        if self.button(ui, at(0), "Resume", Look::Main, true) {
            if let Some(p) = &mut self.play {
                p.paused = false;
            }
        }
        if again && self.button(ui, at(1), "Restart track", Look::Glass, true) {
            self.start(id, mode);
            return;
        }
        if self.button(ui, at(slots - 1), "Quit", Look::Glass, true) {
            self.confirm_quit = true;
        }
    }

    fn end_card(&mut self, ui: &mut Ui, r: Rect) {
        let u = unit(r);
        let Some(p) = &self.play else { return };
        let Some(o) = p.result else { return };
        let (id, mode, time, t) = (p.game.level.id, p.mode, p.game.time, p.end_t);
        let (par, combo) = (p.game.level.par, p.game.best_combo);
        let a = smooth(0.1, 0.6, t);
        let last = id == LevelId::Boss(WORLDS - 1);
        ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha((165.0 * a) as u8));
        if t < 0.35 {
            return;
        }
        let q = Rect::from_center_size(r.center() + vec2(0.0, 18.0 * u * (1.0 - smooth(0.35, 0.7, t))), vec2((430.0 * u).min(r.width() - 28.0), 440.0 * u));
        block(ui, q);
        panel(ui.painter(), q, u, 0.96);
        let pt = ui.painter().clone();
        let head = match (mode, o.won, o.over) {
            (Mode::Journey, true, _) if last => "Horizon broken",
            (Mode::Iron, true, true) => "Unbroken",
            (Mode::Rush, true, true) => "Every boss down",
            (Mode::Endless, ..) => "The chain got through",
            (_, true, _) => if matches!(id, LevelId::Boss(_)) { "Boss down" } else { "Track cleared" },
            (Mode::Journey, false, true) => "The run ends here",
            _ => "Swallowed",
        };
        fit_text(&pt, pos2(q.center().x, q.top() + 42.0 * u), Align2::CENTER_CENTER, head, title_font(31.0 * u), col(ICE), q.width() - 30.0 * u);
        pt.text(pos2(q.center().x, q.top() + 70.0 * u), Align2::CENTER_CENTER, format!("{}  {}", id.label(), id.title()), body(14.0 * u), col(DIM));
        let mut y = q.top() + 112.0 * u;
        if mode == Mode::Journey && o.won {
            for k in 0..3 {
                let bit = 1u8 << k;
                let on = o.stars & bit != 0;
                let show = smooth(0.6 + k as f32 * 0.25, 0.85 + k as f32 * 0.25, t);
                let c = pos2(q.center().x + (k as f32 - 1.0) * 112.0 * u, y + 10.0 * u);
                star(&pt, c, 23.0 * u, if on { fade(ICE, show) } else { fade(hex(0x2A3050), 1.0) });
                if on {
                    sprite(&pt, self.a.glow.id(), c, 50.0 * u * show, 0.0, light(ICE, 0.35));
                }
                pt.text(c + vec2(0.0, 37.0 * u), Align2::CENTER_CENTER, ["Cleared", "Swift", "Untouched"][k as usize], body(13.0 * u), if on { col(CREAM) } else { col(DIM) });
                if o.fresh & bit != 0 {
                    pt.text(c + vec2(0.0, 54.0 * u), Align2::CENTER_CENTER, "New", strong(12.0 * u), col(hex(0x9FE8FF)));
                }
            }
            y += 88.0 * u;
        } else {
            let line = match (mode, o.won, o.over) {
                (Mode::Journey, false, true) => format!("Out of lives. {} starts again from {}. You keep your stars.", WORLD[self.save.open / 11].name, LevelId::Normal(self.save.open / 11, 0).label()),
                (Mode::Journey, false, false) => format!("{} {} left", self.save.lives, if self.save.lives == 1 { "life" } else { "lives" }),
                (Mode::Rush, true, true) => format!("Total time {}{}", clock(self.run_time), if o.best { ", a new best" } else { "" }),
                (Mode::Trial, true, _) => clock(time),
                _ if o.best => "A new best".into(),
                _ => "The chain reached the black hole.".into(),
            };
            para(&pt, Rect::from_min_size(pos2(q.left() + 30.0 * u, y - 4.0 * u), vec2(q.width() - 60.0 * u, 60.0 * u)), &line, strong(17.0 * u), col(CREAM), true);
            y += 60.0 * u;
        }
        let mut rows = vec![("Score", commas(o.score)), ("Time", if mode == Mode::Journey && o.won { format!("{}  (swift {})", clock(time), clock(par)) } else { clock(time) }), ("Longest chain", format!("x{}", combo.max(1)))];
        // Mark the number this mode actually keeps; runs say it in the line above.
        if o.best && !matches!(mode, Mode::Iron | Mode::Rush) {
            rows[(mode == Mode::Trial) as usize].1 += "  best";
        }
        for (k, (n, v)) in rows.into_iter().enumerate() {
            let y = y + k as f32 * 27.0 * u;
            pt.text(pos2(q.left() + 40.0 * u, y), Align2::LEFT_CENTER, n, body(15.0 * u), col(DIM));
            pt.text(pos2(q.right() - 40.0 * u, y), Align2::RIGHT_CENTER, v, strong(15.5 * u), col(CREAM));
        }
        let h = (48.0 * u).max(44.0);
        let w = q.width() - 56.0 * u;
        let main = Rect::from_min_size(pos2(q.left() + 28.0 * u, q.bottom() - h * 2.0 - 38.0 * u), vec2(w, h));
        let half = (w - 10.0 * u) / 2.0;
        let (b1, b2) = (Rect::from_min_size(pos2(main.left(), main.bottom() + 12.0 * u), vec2(half, h)), Rect::from_min_size(pos2(main.left() + half + 10.0 * u, main.bottom() + 12.0 * u), vec2(half, h)));
        let enter = enter_alone(ui) && t > 0.8;
        let forward = o.won && !o.over && mode != Mode::Trial && !(mode == Mode::Journey && last);
        // out of lives: back to the first track of the world you'd reached
        let back = (mode == Mode::Journey && !o.won && o.over).then_some(LevelId::Normal(self.save.open / 11, 0));
        let to_start = back.map(|b| format!("Start again at {}", b.label()));
        let label = if let Some(t) = &to_start { t.as_str() } else if forward { "Next" } else if mode == Mode::Journey && o.won { "Main menu" } else if matches!(mode, Mode::Iron | Mode::Rush) { "Run again" } else { "Try again" };
        if self.button(ui, main, label, Look::Main, t > 0.6) || enter {
            if let Some(b) = back {
                self.world = b.world();
                self.start(b, mode);
            } else if forward {
                self.next_level();
            } else if mode == Mode::Journey && o.won {
                self.go(Screen::Title);
            } else if matches!(mode, Mode::Iron | Mode::Rush) {
                self.enter(mode);
            } else {
                self.start(id, mode);
            }
            return;
        }
        let redo = mode == Mode::Journey && o.won;
        let b2 = if redo { b2 } else { b1.union(b2) };
        if redo && self.button(ui, b1, "Replay", Look::Glass, t > 0.6) {
            self.start(id, mode);
            return;
        }
        if self.button(ui, b2, if matches!(mode, Mode::Iron | Mode::Rush) { "Modes" } else { "Map" }, Look::Glass, t > 0.6) {
            if let Some(b) = back {
                self.world = b.world();
            }
            self.go(if matches!(mode, Mode::Iron | Mode::Rush) { Screen::Modes } else { Screen::Map(mode) });
        }
    }
}

impl App {
    /// Feed the next scripted action in as if a person had done it.
    pub fn tour(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        use egui::{Event, Modifiers, PointerButton};
        raw.focused = true;
        self.tour_wait -= raw.predicted_dt;
        if self.tour_wait > 0.0 {
            return;
        }
        let Some(step) = self.opts.tour.get(self.tour_at).cloned() else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        };
        self.tour_at += 1;
        self.tour_wait = 0.12;
        let (verb, arg) = step.split_once(' ').unwrap_or((&step, ""));
        let mut click = |at: Pos2, button| {
            raw.events.push(Event::PointerMoved(at));
            for pressed in [true, false] {
                raw.events.push(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
            }
        };
        let field = |a: &str| -> Pos2 {
            let (x, y) = a.split_once(',').unwrap_or(("0.5", "0.5"));
            let r = ctx.content_rect();
            r.min + vec2(x.parse::<f32>().unwrap_or(0.5) * r.width(), y.parse::<f32>().unwrap_or(0.5) * r.height())
        };
        match verb {
            "wait" => self.tour_wait = arg.parse().unwrap_or(1.0),
            "click" => match self.spots.borrow().get(arg) {
                Some(r) => click(r.center(), PointerButton::Primary),
                None => println!("MISSING button {arg}"),
            },
            "at" => click(field(arg), PointerButton::Primary),
            "right" => click(field(arg), PointerButton::Secondary),
            "cost" => {
                let mut c = std::mem::take(&mut self.cost);
                c.sort_by(f32::total_cmp);
                if !c.is_empty() {
                    println!("{arg}: {} frames, typical {:.2} ms, slowest 1% {:.2} ms", c.len(), c[c.len() / 2] * 1e3, c[c.len() * 99 / 100] * 1e3);
                }
            }
            "pad" => {
                let p = &mut self.pad;
                match arg {
                    "left" => self.step = (-1, 0),
                    "right" => self.step = (1, 0),
                    "up" => self.step = (0, -1),
                    "down" => self.step = (0, 1),
                    "a" => p.hit.a = true,
                    "b" => p.hit.b = true,
                    "x" => p.hit.x = true,
                    "y" => p.hit.y = true,
                    "start" => p.hit.start = true,
                    _ => println!("unknown button {arg}"),
                }
                self.by_pad = true;
                if self.in_menu() && (arg == "a" || arg == "b") {
                    let key = if arg == "a" { Key::Enter } else { Key::Escape };
                    for pressed in [true, false] {
                        raw.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
                    }
                }
            }
            "key" => {
                if let Some(key) = Key::from_name(arg) {
                    for pressed in [true, false] {
                        raw.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
                    }
                }
            }
            "bot" | "idle" => {
                if let Some(p) = &mut self.play {
                    let mut bot = Bot::new(0.6, 0.0, 9);
                    for _ in 0..60_000 {
                        if matches!(p.game.phase, Phase::Won | Phase::Lost) {
                            break;
                        }
                        if verb == "bot" {
                            bot.act(&mut p.game);
                        }
                        p.game.step();
                        p.game.events.clear();
                    }
                }
            }
            "shot" => self.shots.push(arg.to_string()),
            "say" => {
                let g = self.play.as_ref().map(|p| format!("{:?} {} {:?} score {} swap {}/{} shots {}", p.mode, p.game.level.id.label(), p.game.phase, p.game.score, p.game.cur, p.game.next, p.game.shots.len()));
                println!("{arg}: {:?} {} | {} in {}, victories {} marbles {} | stars {} open {} lives {} spent {}", self.screen, g.unwrap_or_default(), self.save.called(self.slot), self.slot + 1, crate::victory::count(&self.save), self.save.tally.marbles, self.save.stars(), self.save.open, self.save.lives, self.save.spent());
            }
            _ => println!("unknown step {step}"),
        }
        self.spots.borrow_mut().clear();
    }
}

/// Enter with nothing highlighted means the screen's main button.
fn enter_alone(ui: &Ui) -> bool {
    ui.input(|i| i.key_pressed(Key::Enter)) && ui.memory(|m| m.focused().is_none())
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Main,
    Glass,
}

/// Interface scale: follows the window.
fn unit(r: Rect) -> f32 {
    (r.width() / 1120.0).min(r.height() / 690.0).clamp(0.6, 3.2)
}

/// Swallow clicks under a card so they can't reach the game.
fn block(ui: &Ui, q: Rect) {
    ui.interact(q, ui.scope_id().with("card-block"), Sense::click());
}

fn panel(p: &Painter, q: Rect, u: f32, a: f32) {
    let round = 16.0 * u;
    p.rect_filled(q.translate(vec2(0.0, 8.0 * u)), round, Color32::from_black_alpha(110));
    p.rect_filled(q, round, fade(PANEL, a));
    p.rect_stroke(q, round, Stroke::new(1.2, fade(ICE, 0.42)), StrokeKind::Inside);
    p.rect_stroke(q.shrink(5.0 * u), round - 4.0 * u, Stroke::new(0.8, fade(ICE, 0.13)), StrokeKind::Inside);
}

/// Rounded box with a top-to-bottom blend.
fn gradient(p: &Painter, r: Rect, round: f32, top: C3, low: C3) {
    let round = round.min(r.height() / 2.0).min(r.width() / 2.0);
    let mut m = egui::Mesh::default();
    let c = r.center();
    m.colored_vertex(c, col(mix(top, low, 0.5)));
    let n = 8;
    let mut add = |q: Pos2| m.colored_vertex(q, col(mix(top, low, (q.y - r.top()) / r.height())));
    for (o, a) in [(pos2(r.right() - round, r.top() + round), -PI / 2.0), (pos2(r.right() - round, r.bottom() - round), 0.0), (pos2(r.left() + round, r.bottom() - round), PI / 2.0), (pos2(r.left() + round, r.top() + round), PI)] {
        for i in 0..=n {
            add(o + Vec2::angled(a + i as f32 / n as f32 * PI / 2.0) * round);
        }
    }
    let k = 4 * (n + 1) as u32;
    for i in 0..k {
        m.indices.extend([0, 1 + i, 1 + (i + 1) % k]);
    }
    p.add(Shape::mesh(m));
}

fn spaced(p: &Painter, at: Pos2, al: Align2, t: &str, f: FontId, gap: f32, c: Color32) {
    let job = LayoutJob::single_section(t.into(), TextFormat { font_id: f, extra_letter_spacing: gap, color: c, ..Default::default() });
    let g = p.layout_job(job);
    let q = al.anchor_size(at, g.size());
    p.galley(q.min, g, c);
}

fn fit_text(p: &Painter, at: Pos2, al: Align2, t: &str, mut f: FontId, c: Color32, w: f32) {
    let now = p.layout_no_wrap(t.into(), f.clone(), c).size().x;
    if now > w {
        f.size *= w / now;
    }
    p.text(at, al, t, f, c);
}

fn para(p: &Painter, r: Rect, t: &str, f: FontId, c: Color32, center: bool) {
    let mut job = LayoutJob::simple(t.into(), f, c, r.width());
    if center {
        job.halign = egui::Align::Center;
    }
    let g = p.layout_job(job);
    p.galley(if center { pos2(r.center().x, r.top()) } else { r.min }, g, c);
}

fn star(p: &Painter, c: Pos2, r: f32, color: Color32) {
    // A five-pointed star is not convex, so fan it from the middle.
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, color);
    for i in 0..10 {
        let k = if i % 2 == 0 { 1.0 } else { 0.46 };
        m.colored_vertex(c + Vec2::angled(-PI / 2.0 + i as f32 * TAU / 10.0) * r * k, color);
    }
    for i in 0..10u32 {
        m.indices.extend([0, 1 + i, 1 + (i + 1) % 10]);
    }
    p.add(Shape::mesh(m));
}

fn stars(p: &Painter, c: Pos2, r: f32, have: u8, of: u8) {
    for k in 0..3 {
        if of & (1 << k) != 0 {
            star(p, c + vec2((k as f32 - 1.0) * r * 2.7, 0.0), r, if have & (1 << k) != 0 { col(ICE) } else { fade(DIM, 0.25) });
        }
    }
}

fn lock(p: &Painter, c: Pos2, r: f32, color: Color32) {
    p.rect_filled(Rect::from_center_size(c + vec2(0.0, r * 0.35), vec2(r * 1.8, r * 1.4)), r * 0.25, color);
    let arch: Vec<Pos2> = (0..=10).map(|i| c + vec2(0.0, -r * 0.35) + Vec2::angled(PI + i as f32 / 10.0 * PI) * r * 0.6).collect();
    p.add(Shape::line(arch, Stroke::new(r * 0.28, color)));
}

fn commas(n: u32) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}

fn best_of(n: u32) -> String {
    if n > 0 { format!("Best {}", commas(n)) } else { "Not played yet".into() }
}

fn clock(t: f32) -> String {
    format!("{}:{:04.1}", (t / 60.0) as u32, (t % 60.0).min(59.9))
}

pub fn fonts(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions, FontFamily};
    let mut f = FontDefinitions::default();
    let mut add = |name: &str, data: &'static [u8], fam: FontFamily, first: bool| {
        f.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
        let base = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        let list = f.families.entry(fam).or_insert(base);
        if first {
            list.insert(0, name.into());
        }
    };
    add("body", include_bytes!("../assets/fonts/OpenSans-Regular.ttf"), FontFamily::Proportional, true);
    add("strong", include_bytes!("../assets/fonts/OpenSans-Semibold.ttf"), FontFamily::Name("strong".into()), true);
    add("title", include_bytes!("../assets/NotoSans-Bold.ttf"), FontFamily::Name("title".into()), true);
    ctx.set_fonts(f);
}
