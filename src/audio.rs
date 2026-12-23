//! Horizon Breaker's synthesized music and effects, played for this game's events.
//! The screens post what they want to hear to `Audio`; `Player` makes the sound.
use crate::synth::*;
use macroquad::audio::*;
use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    Fire, Swap, Click, Pop, Chime, Boom, Power, Comet, CometHit, Full, Win, Lose, Doom, Hit, Block, Spit, Hex, Beam, Tap, Star, BossDown, Rocket, Splat,
}

pub enum Msg {
    /// Back to calm music: a new level, or the menus.
    Scene,
    /// A boss level's music.
    Boss(bool),
    Danger(f32),
    Volume { music: f32, sfx: f32 },
    /// Marbles are glass (or meteors): which sounds they make.
    Glass(bool),
    /// The ending's own score, from its start (or stopped).
    Finale(bool),
    /// The last level starts falling into its black hole.
    Pull(bool),
    /// Which world's song belongs to this screen.
    World(usize),
}

#[derive(Default)]
struct Post {
    play: Vec<(Sfx, f32, f32)>,
    danger: f32,
    boss: bool,
    music: f32,
    sfx: f32,
    glass: bool,
    finale: bool,
    pull: bool,
    /// The ending's score is composed and loaded.
    ready: bool,
    world: usize,
}

#[derive(Default)]
pub struct Audio(RefCell<Post>);

impl Audio {
    pub fn send(&self, m: Msg) {
        let mut p = self.0.borrow_mut();
        match m {
            Msg::Scene => (p.danger, p.boss, p.pull) = (0.0, false, false),
            Msg::Boss(b) => p.boss = b,
            Msg::Danger(d) => p.danger = d,
            Msg::Glass(g) => p.glass = g,
            Msg::Finale(f) => p.finale = f,
            Msg::Pull(on) => p.pull = on,
            Msg::World(w) => p.world = w.min(crate::levels::WORLDS - 1),
            Msg::Volume { music, sfx } => (p.music, p.sfx) = (music, sfx),
        }
    }
    pub fn play(&self, s: Sfx, pitch: f32, vol: f32) {
        self.0.borrow_mut().play.push((s, pitch, vol));
    }
    pub fn finale_ready(&self) -> bool {
        self.0.borrow().ready
    }
}

pub struct Player {
    /// The song of the world on screen: calm, tension and danger layers (same length,
    /// played in sync). Each world's song is written when it's first needed.
    world: Option<(usize, [Sound; 3])>,
    world_job: Option<(usize, std::thread::JoinHandle<[Vec<u8>; 3]>)>,
    /// An unpacked song going into the mixer, one layer per frame.
    loading: Option<(usize, Vec<Vec<u8>>, Vec<Sound>)>,
    /// The last world's song, fading out under the new one.
    fading: Vec<(Sound, f32)>,
    xfade: bool,
    boss: [Sound; 3],
    playing: Option<Tune>, // which set of layers runs
    layer_vol: [f32; 3],
    shoot: Sound,
    clacks: Vec<Sound>,
    clack_i: usize,
    pops: Vec<Sound>,
    /// Meteor versions of the hit and the pop (glass marbles keep the ones above)
    rock_clacks: Vec<Sound>,
    rock_pops: Vec<Sound>,
    combo: Sound,
    /// rising tones for the links of a chain reaction
    chain_tones: Vec<Sound>,
    swap: Sound,
    click: Sound,
    power: Sound,
    power_in: Sound,
    coin_in: Sound,
    weapon: Sound,
    fireball: Sound,
    missile: Sound,
    splat: Sound,
    zap: Sound,
    laser: Sound,
    boom: Sound,
    boss_hit: Sound,
    boss_die: Sound,
    orb: Sound,
    stun: Sound,
    hop: Sound,
    heartbeat: Sound,
    lose: Sound,
    swallow: [Sound; 2],
    clear: Sound,
    achieve: Sound,
    game_over: Sound,
    heart_t: f32,
    laser_t: f32,
    /// effects volume chosen in the settings
    sfx_mult: f32,
    /// The ending's score: being composed, then loaded, and whether it's playing.
    finale_job: Option<std::thread::JoinHandle<[Vec<u8>; 2]>>,
    finale: Option<Sound>,
    /// What plays as the last level falls into its black hole, and how loud the boss's
    /// music still is under it. It rings on into the ending.
    pull: Option<Sound>,
    pull_on: bool,
    under: f32,
    finale_on: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Tune {
    Boss,
    World(usize),
}

async fn load(samples: Vec<f32>) -> Sound {
    load_sound_from_bytes(&wav(&samples)).await.expect("sound")
}

const MUSIC_VOLUME: f32 = 0.45;
const SFX_VOLUME: f32 = 0.8;
const FINALE_VOLUME: f32 = 0.85;
/// Leading marble's share of the track where the tension layer starts / is full.
const TENSION_START: f32 = 0.45;
const TENSION_FULL: f32 = 0.7;
/// Where the danger layer (deep drums, drone, woodblock) starts / is full.
const DANGER_START: f32 = 0.7;
const DANGER_FULL: f32 = 0.9;
/// How fast layers fade, in volume per second.
const LAYER_FADE: f32 = 0.6;

impl Player {
    pub async fn new() -> Player {
        // every sound effect is worked out first, on every core at once (on a TV box,
        // one after another took seconds); they're then loaded in this same order
        let jobs: Vec<Box<dyn Fn() -> Vec<f32> + Sync>> = vec![
            Box::new(|| sfx_pop(0)),
            Box::new(|| sfx_rock_pop(0)),
            Box::new(|| sfx_pop(1)),
            Box::new(|| sfx_rock_pop(1)),
            Box::new(|| sfx_pop(2)),
            Box::new(|| sfx_rock_pop(2)),
            Box::new(|| sfx_pop(3)),
            Box::new(|| sfx_rock_pop(3)),
            Box::new(|| sfx_pop(4)),
            Box::new(|| sfx_rock_pop(4)),
            Box::new(|| sfx_rock_click(0)),
            Box::new(|| sfx_rock_click(1)),
            Box::new(|| sfx_rock_click(2)),
            Box::new(|| sfx_rock_click(3)),
            Box::new(|| sfx_rock_click(4)),
            Box::new(|| sfx_rock_click(5)),
            Box::new(|| sfx_shoot()),
            Box::new(|| sfx_marble_click(0)),
            Box::new(|| sfx_marble_click(1)),
            Box::new(|| sfx_marble_click(2)),
            Box::new(|| sfx_marble_click(3)),
            Box::new(|| sfx_marble_click(4)),
            Box::new(|| sfx_marble_click(5)),
            Box::new(|| sfx_combo()),
            Box::new(|| sfx_swap()),
            Box::new(|| sfx_click()),
            Box::new(|| sfx_power()),
            Box::new(|| sfx_power_in()),
            Box::new(|| sfx_coin_in()),
            Box::new(|| sfx_weapon()),
            Box::new(|| sfx_fireball()),
            Box::new(|| sfx_missile()),
            Box::new(|| sfx_splat()),
            Box::new(|| sfx_zap()),
            Box::new(|| sfx_laser()),
            Box::new(|| sfx_boom()),
            Box::new(|| sfx_boss_hit()),
            Box::new(|| sfx_boss_die()),
            Box::new(|| sfx_orb()),
            Box::new(|| sfx_stun()),
            Box::new(|| sfx_hop()),
            Box::new(|| sfx_heartbeat()),
            Box::new(|| sfx_lose()),
            Box::new(|| sfx_swallow(1)),
            Box::new(|| sfx_swallow(2)),
            Box::new(|| sfx_clear()),
            Box::new(|| sfx_achieve()),
            Box::new(|| sfx_game_over()),
            Box::new(|| sfx_chain_tone(0)),
            Box::new(|| sfx_chain_tone(1)),
            Box::new(|| sfx_chain_tone(2)),
            Box::new(|| sfx_chain_tone(3)),
            Box::new(|| sfx_chain_tone(4)),
            Box::new(|| sfx_chain_tone(5)),
            Box::new(|| sfx_chain_tone(6)),
            Box::new(|| sfx_chain_tone(7)),
            Box::new(|| sfx_chain_tone(8)),
            Box::new(|| sfx_chain_tone(9)),
        ];
        let mut fx = crate::tex::par_map(jobs.len(), |k| jobs[k]()).into_iter();
        let mut pops = vec![];
        let mut rock_pops = vec![];
        for _ in 0..5 {
            pops.push(load(fx.next().unwrap()).await);
            rock_pops.push(load(fx.next().unwrap()).await);
        }
        // the boss music's stems are the heavy part: compose and encode them on worker threads
        // (each world's own song is written when that world first appears)
        let jobs: Vec<_> = [boss_song]
            .into_iter()
            .flat_map(|song| [Stem::Calm, Stem::Tension, Stem::Danger].map(move |st| std::thread::spawn(move || wav(&compose_stem(&song(), st)))))
            .collect();
        let mut music = jobs.into_iter();
        async fn stem(it: &mut std::vec::IntoIter<std::thread::JoinHandle<Vec<u8>>>) -> Sound {
            load_sound_from_bytes(&it.next().unwrap().join().expect("music thread")).await.expect("sound")
        }
        let mut rock_clacks = vec![];
        for _ in 0..6 {
            rock_clacks.push(load_sound_from_bytes(&wav_sr(&fx.next().unwrap(), SR_HI)).await.expect("sound"));
        }
        Player {
            world: None,
            world_job: None,
            loading: None,
            fading: vec![],
            xfade: false,
            boss: [stem(&mut music).await, stem(&mut music).await, stem(&mut music).await],
            playing: None,
            layer_vol: [1.0, 0.0, 0.0],
            shoot: load(fx.next().unwrap()).await,
            clacks: {
                let mut v = vec![];
                for _ in 0..6 {
                    v.push(load_sound_from_bytes(&wav_sr(&fx.next().unwrap(), SR_HI)).await.expect("sound"));
                }
                v
            },
            clack_i: 0,
            pops,
            rock_clacks,
            rock_pops,
            combo: load(fx.next().unwrap()).await,
            swap: load(fx.next().unwrap()).await,
            click: load(fx.next().unwrap()).await,
            power: load(fx.next().unwrap()).await,
            power_in: load(fx.next().unwrap()).await,
            coin_in: load(fx.next().unwrap()).await,
            weapon: load(fx.next().unwrap()).await,
            fireball: load(fx.next().unwrap()).await,
            missile: load(fx.next().unwrap()).await,
            splat: load(fx.next().unwrap()).await,
            zap: load(fx.next().unwrap()).await,
            laser: load(fx.next().unwrap()).await,
            boom: load(fx.next().unwrap()).await,
            boss_hit: load(fx.next().unwrap()).await,
            boss_die: load(fx.next().unwrap()).await,
            orb: load(fx.next().unwrap()).await,
            stun: load(fx.next().unwrap()).await,
            hop: load(fx.next().unwrap()).await,
            heartbeat: load(fx.next().unwrap()).await,
            lose: load(fx.next().unwrap()).await,
            swallow: [load(fx.next().unwrap()).await, load(fx.next().unwrap()).await],
            clear: load(fx.next().unwrap()).await,
            achieve: load(fx.next().unwrap()).await,
            game_over: load(fx.next().unwrap()).await,
            chain_tones: {
                let mut v = vec![];
                for _ in 0..10 {
                    v.push(load(fx.next().unwrap()).await);
                }
                v
            },
            heart_t: 0.0,
            laser_t: 0.0,
            sfx_mult: 1.0,
            // (a minute and a half of music: written on a spare core while the game runs)
            finale_job: Some(std::thread::spawn(|| [wav(&finale_score()), wav(&pull_score())])),
            finale: None,
            pull: None,
            pull_on: false,
            under: 1.0,
            finale_on: false,
        }
    }

    /// Load the ending's score once it's been composed.
    pub async fn ready(&mut self, a: &Audio) {
        if self.finale_job.as_ref().is_some_and(|j| j.is_finished()) {
            if let Ok([ending, pull]) = self.finale_job.take().unwrap().join() {
                let t0 = std::time::Instant::now();
                self.pull = load_sound_from_bytes(&pull).await.ok();
                self.finale = load_sound_from_bytes(&ending).await.ok();
                crate::diag::log(&format!("music: the ending loaded in {} ms", t0.elapsed().as_millis()));
            }
        }
        a.0.borrow_mut().ready = self.finale.is_some();
        // fetch this world's song if it isn't here or on its way, and unpack it on worker threads
        let want = a.0.borrow().world;
        if self.world.as_ref().map(|w| w.0) != Some(want) && self.world_job.is_none() && self.loading.is_none() {
            let oggs = crate::music::shipped(want).await;
            self.world_job = Some((want, std::thread::spawn(move || crate::music::world_song_wavs(oggs))));
        }
        // a world's song is unpacked: hand it to the mixer one layer per frame (each takes a
        // moment on a TV box), then fade over from the last one
        if self.world_job.as_ref().is_some_and(|(_, j)| j.is_finished()) {
            let (w, job) = self.world_job.take().unwrap();
            if let Ok(bytes) = job.join() {
                self.loading = Some((w, bytes.into_iter().rev().collect(), vec![]));
            }
        }
        if let Some((w, bytes, done)) = &mut self.loading {
            if *w != a.0.borrow().world {
                self.loading = None;
                return;
            }
            if let Some(b) = bytes.pop() {
                let t0 = std::time::Instant::now();
                done.push(load_sound_from_bytes(&b).await.expect("sound"));
                crate::diag::log(&format!("music: world {} layer {} loaded in {} ms", *w + 1, done.len(), t0.elapsed().as_millis()));
                return;
            }
            let (w, _, done) = self.loading.take().unwrap();
            let Ok(new) = <[Sound; 3]>::try_from(done) else { return };
            crate::diag::log(&format!("music: world {} song ready", w + 1));
            if let Some((_, old)) = self.world.take() {
                if matches!(self.playing, Some(Tune::World(_))) {
                    for (i, s) in old.into_iter().enumerate() {
                        self.fading.push((s, self.layer_vol[i]));
                    }
                    self.playing = None;
                    self.xfade = true;
                }
            }
            self.world = Some((w, new));
        }
    }

    fn fx(&self, s: &Sound, vol: f32) {
        play_sound(s, PlaySoundParams { looped: false, volume: vol * SFX_VOLUME * self.sfx_mult });
    }

    /// Play what was asked for, keep the right music running with its layers following
    /// the danger, and pulse a heartbeat while a chain is close to its hole.
    pub fn update(&mut self, a: &Audio, dt: f32) {
        let mut p = a.0.borrow_mut();
        self.sfx_mult = p.sfx;
        self.laser_t -= dt;
        for (s, pitch, vol) in std::mem::take(&mut p.play) {
            // the link of a chain reaction, from the note it was asked to ring at
            let step = ((pitch.max(1.0).log2() * 12.0 / 2.2).round() as usize).min(self.chain_tones.len());
            match s {
                Sfx::Fire => self.fx(&self.shoot, vol),
                Sfx::Swap => self.fx(&self.swap, vol * 0.7),
                Sfx::Click => {
                    self.clack_i = (self.clack_i + 1 + macroquad::rand::gen_range(0, 2)) % self.rock_clacks.len();
                    if p.glass {
                        self.fx(&self.clacks[self.clack_i % self.clacks.len()], vol);
                    } else {
                        self.fx(&self.rock_clacks[self.clack_i], vol * 1.2);
                    }
                }
                Sfx::Pop => {
                    self.fx(&if p.glass { &self.pops } else { &self.rock_pops }[step.min(4)], vol * 0.95);
                    if step >= 1 {
                        self.fx(&self.chain_tones[step - 1], 0.55);
                    }
                }
                Sfx::Chime => self.fx(&self.combo, vol),
                Sfx::Star => self.fx(&self.combo, vol * 0.8),
                Sfx::Boom => self.fx(&self.boom, vol),
                Sfx::Rocket => self.fx(&self.missile, vol),
                Sfx::Splat => self.fx(&self.splat, vol),
                Sfx::Power => self.fx(&self.power, vol * 0.8),
                Sfx::Comet => self.fx(&self.coin_in, vol),
                Sfx::CometHit => self.fx(&self.power_in, vol),
                Sfx::Full => self.fx(&self.achieve, vol * 0.8),
                Sfx::Win => self.fx(&self.clear, vol * 0.9),
                Sfx::Lose => self.fx(&self.game_over, vol * 0.9),
                Sfx::Doom => self.fx(&self.lose, vol * 0.9),
                Sfx::Hit => self.fx(&self.boss_hit, vol * 0.7),
                Sfx::Block => self.fx(&self.clacks[0], vol),
                Sfx::Spit => self.fx(&self.orb, vol),
                Sfx::Hex => self.fx(&self.stun, vol),
                Sfx::Tap => self.fx(&self.click, vol * 0.75),
                Sfx::BossDown => self.fx(&self.boss_die, vol),
                Sfx::Beam => {
                    if self.laser_t <= 0.0 {
                        self.fx(&self.laser, vol * 0.8);
                        self.laser_t = 0.07;
                    }
                }
            }
        }
        if p.pull != self.pull_on {
            self.pull_on = p.pull;
            if let Some(s) = self.pull.as_ref().filter(|_| p.pull) {
                crate::diag::log("ending: the pull begins");
                play_sound(s, PlaySoundParams { looped: false, volume: FINALE_VOLUME * p.music });
            }
        }
        // the boss's music gives way to it
        self.under = if p.pull { (self.under - dt * 1.4).max(0.0) } else { 1.0 };
        if p.finale != self.finale_on {
            if self.finale.is_some() {
                if p.finale {
                    self.stop_music();
                }
                let f = self.finale.as_ref().unwrap();
                if p.finale {
                    play_sound(f, PlaySoundParams { looped: false, volume: FINALE_VOLUME * p.music });
                } else {
                    stop_sound(f);
                }
                self.finale_on = p.finale;
            }
        }
        if p.finale {
            if let Some(f) = &self.finale {
                set_sound_volume(f, FINALE_VOLUME * p.music);
            }
            return;
        }
        let music = p.music;
        self.fading.retain_mut(|(s, v)| {
            *v -= dt * 0.5;
            if *v <= 0.0 {
                stop_sound(s);
                return false;
            }
            set_sound_volume(s, *v * MUSIC_VOLUME * music);
            true
        });
        // the boss music, or the world's song (the last world's plays on while the next is written)
        let target = if p.boss { Some(Tune::Boss) } else { self.world.as_ref().map(|w| Tune::World(w.0)) };
        if self.playing != target {
            self.stop_music();
            if let Some(t) = target {
                for (i, s) in self.set(t).iter().enumerate() {
                    self.layer_vol[i] = if i == 0 && !self.xfade { 1.0 } else { 0.0 };
                    play_sound(s, PlaySoundParams { looped: true, volume: self.layer_vol[i] * MUSIC_VOLUME * p.music });
                }
            }
            self.xfade = false;
            self.playing = target;
        }
        let rise = |a: f32, b: f32| {
            let t = ((p.danger - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let want = [1.0, rise(TENSION_START, TENSION_FULL).max(if p.boss { 0.45 } else { 0.0 }), rise(DANGER_START, DANGER_FULL)];
        let set = self.playing.map(|t| self.set(t));
        for (i, s) in set.iter().flatten().enumerate() {
            let d = (want[i] - self.layer_vol[i]).clamp(-LAYER_FADE * dt, LAYER_FADE * dt);
            self.layer_vol[i] += d;
            set_sound_volume(s, self.layer_vol[i] * self.under * MUSIC_VOLUME * p.music);
        }
        if p.danger > 0.8 {
            self.heart_t -= dt;
            if self.heart_t <= 0.0 {
                self.heart_t = 0.95 - 0.5 * ((p.danger - 0.8) / 0.2).clamp(0.0, 1.0);
                self.fx(&self.heartbeat, 0.8);
            }
        }
    }

    fn set(&self, t: Tune) -> [Sound; 3] {
        match (t, &self.world) {
            (Tune::World(_), Some((_, w))) => w.clone(),
            _ => self.boss.clone(),
        }
    }

    fn stop_music(&mut self) {
        if self.playing.take().is_some() {
            for s in self.boss.iter().chain(self.world.iter().flat_map(|w| w.1.iter())) {
                stop_sound(s);
            }
        }
    }
}
