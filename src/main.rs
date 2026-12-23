//! Horizon Breaker: a marble-chain game in deep space. Run it plainly to play.
//!
//! Extra options, mostly for checking a build:
//!   --screenshot <file.png>   draw the chosen screen, save a picture of it and exit
//!   --selftest                have an automatic player try every level, then exit
//!   --tour <file>             work through a script of clicks and keys, then exit
//!   --bench                   play by itself at full speed and report frame times
//!   --scene <name[:n]>, --size <WxH>, --demo <seconds>, --unlock   choose what's shown
//!   --icon <file.png>         draw the app icon
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[cfg(target_os = "android")]
mod android;
mod app;
mod art;
mod audio;
mod awake;
mod badge;
mod bench;
mod blackhole;
mod finale;
mod music;
mod board;
mod bosses;
mod bot;
mod cannontex;
mod controls;
mod diag;
mod draw;
mod game;
mod gate;
mod gui;
mod level;
mod levels;
mod nav;
mod pad;
mod padtex;
mod path;
mod power;
mod rng;
mod rocktex;
mod save;
mod shapes;
mod space;
mod synth;
mod tex;
mod update;
mod victory;
mod view;

use macroquad::prelude::*;

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}
fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}
/// Runs that check something, and shouldn't make a sound or touch the player's save.
fn checking() -> bool {
    ["--screenshot", "--tour", "--bench", "--icon"].iter().any(|f| flag(f)) || diag::setting("bench").is_some()
}

/// (HB_SKY=n tries another sky behind the menus)
pub fn menu_sky() -> u64 {
    diag::setting("sky").and_then(|s| s.parse().ok()).unwrap_or(levels::MENU_SKY)
}
fn benching() -> bool {
    flag("--bench") || diag::setting("bench").is_some()
}

fn conf() -> Conf {
    let (mut w, mut h) = (1280, 720);
    if let Some((a, b)) = arg("--size").as_deref().and_then(|v| v.split_once('x')) {
        (w, h) = (a.parse().unwrap_or(w), b.parse().unwrap_or(h));
    }
    Conf {
            window_title: "Horizon Breaker".to_owned(),
            window_width: w,
            window_height: h,
            high_dpi: true,
            // (Android: none, as not every device offers a multisampled screen and asking
            // for one where there isn't any stops the game from starting)
            sample_count: if cfg!(target_os = "android") { 0 } else { 4 },
            window_resizable: true,
            fullscreen: flag("--full"),
            icon: Some(miniquad::conf::Icon {
                small: *include_bytes!("../assets/icon-16.rgba"),
                medium: *include_bytes!("../assets/icon-32.rgba"),
                big: *include_bytes!("../assets/icon-64.rgba"),
            }),
            platform: miniquad::conf::Platform {
                // (reading the frame back for pictures only works on X11)
                linux_backend: if std::env::var_os("HORIZON_BREAKER_X11").is_some() || checking() { miniquad::conf::LinuxBackend::X11Only } else { miniquad::conf::LinuxBackend::WaylandWithX11Fallback },
                linux_wm_class: "horizon-breaker",
                swap_interval: if flag("--bench") { Some(0) } else { None },
                ..Default::default()
            },
            ..Default::default()
    }
}

fn save_png(path: &str) {
    let img = get_screen_data();
    let mut bytes = img.bytes.clone();
    for px in bytes.chunks_mut(4) {
        px[3] = 255;
    }
    if let Some(dir) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    Image { bytes, width: img.width, height: img.height }.export_png(path);
}

/// The app icon: a black hole ringed by a steel rail of meteors.
fn draw_icon(t: &tex::Tex) {
    let (w, h) = (screen_width(), screen_height());
    let wide = w > h * 1.3;
    let s = h * if wide { 0.92 } else { 1.0 };
    let c = if wide { vec2(w * 0.765, h * 0.5) } else { vec2(w, h) / 2.0 };
    clear_background(Color::from_rgba(5, 8, 18, 255));
    if wide {
        draw_texture_ex(&t.bg, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
    }
    draw::glow(t, c, s * 1.5, Color::new(0.20, 0.42, 0.85, 0.50));
    if !wide {
        for k in 0..70u32 {
            let n = k.wrapping_mul(2654435761);
            let (x, y) = ((n % 997) as f32 / 997.0, ((n / 997) % 991) as f32 / 991.0);
            let b = 0.3 + 0.7 * ((n >> 20) % 100) as f32 / 100.0;
            draw_circle(x * s, y * s, s * 0.003 * (0.5 + b), Color::new(0.85, 0.94, 1.0, 0.6 * b));
        }
    }
    let k = s * 0.36 / 115.0;
    blackhole::draw_disk(&t.hole, &t.glow, c, k, 3.0, 0.0);
    blackhole::draw_horizon(&t.hole, &t.glow, c, k * 1.25, 3.0, 0.0);
    let r = s * 0.385;
    for (w, col) in [(0.088, Color::new(0.02, 0.03, 0.06, 1.0)), (0.074, Color::new(0.62, 0.70, 0.80, 1.0)), (0.056, Color::new(0.11, 0.13, 0.18, 1.0)), (0.012, Color::new(0.55, 0.88, 1.0, 1.0))] {
        board::arc(c, r, 0.0, std::f32::consts::TAU, s * w, col);
    }
    let list: Vec<_> = (0..12)
        .filter(|i| i % 4 != 3)
        .map(|i| {
            let a = i as f32 / 12.0 * std::f32::consts::TAU - 1.9;
            let q = Quat::from_rotation_x(i as f32) * Quat::from_rotation_y(i as f32 * 1.7);
            ([0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2][i], c + vec2(a.cos(), a.sin()) * r, s * 0.086, q, 1.0)
        })
        .collect();
    tex::draw_marbles_batched(t, &list);
    if wide {
        let x = w * 0.055;
        for (i, (s, c)) in [("HORIZON", Color::new(0.92, 0.95, 1.0, 1.0)), ("BREAKER", Color::new(0.66, 0.91, 1.0, 1.0))].into_iter().enumerate() {
            let y = h * (0.50 + 0.17 * i as f32);
            tex::text_left(t, s, vec2(x, y + h * 0.010), h * 0.152, Color::new(0.0, 0.0, 0.0, 0.7));
            tex::text_left(t, s, vec2(x, y), h * 0.152, c);
        }
    }
}

/// Pictures of the meteors, bosses and cannon for the menus.
fn pictures(gui: &mut gui::Gui, t: &tex::Tex) -> (Vec<view::Pic>, Vec<view::Pic>, [view::Pic; 2], Vec<view::Pic>) {
    // (the meteors, then the same in glass)
    let big = (0..12)
        .map(|i| {
            let c = i % 6;
            t.glass.set(i >= 6);
            let q = Quat::from_rotation_x(0.5 + c as f32) * Quat::from_rotation_y(c as f32 * 1.3);
            let pic = board::bake(128, |s| tex::draw_marbles_batched(t, &[(c, vec2(s, s) / 2.0, s * 0.26, q, 1.0)]));
            gui.picture(if i < 6 { i } else { 24 + i } as u64, pic)
        })
        .collect();
    let bosses = board::BOSSES
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let pic = board::bake(256, |s| {
                let p = vec2(s, s) / 2.0;
                let pose = bosses::Pose { p, sc: s / 250.0, t: 2.0, aim: p + vec2(0.0, s), charge: 0.0, recoil: 0.0, enraged: false, flash: 0.0, morph: 1.0, from: None };
                bosses::draw(*k, &t.boss, &t.glow, &pose, level::BOSS_R);
            });
            gui.picture(10 + i as u64, pic)
        })
        .collect();
    let mut gun = |glass: bool| {
        t.glass.set(glass);
        let pic = board::bake(256, |s| {
        let (p, k) = (vec2(s, s * 1.12) / 2.0, s / 150.0);
        cannontex::draw_cannon_with(&t.cannon, p, -std::f32::consts::FRAC_PI_2, k, level::SHOOTER_R, 0.0, |q| tex::draw_marble(t, 3, q, 13.0 * k, 0.0, 1.0));
        tex::draw_marble(t, 1, p - vec2(0.0, board::MUZZLE * k), 16.0 * k, 0.0, 1.0);
        });
        gui.picture(20 + glass as u64, pic)
    };
    let guns = [false, true].map(&mut gun);
    t.glass.set(false);
    let badges = t.badge.base.iter().chain(&t.badge.emblem).enumerate().map(|(i, x)| gui.picture(40 + i as u64, x.clone())).collect();
    (big, bosses, guns, badges)
}

/// Android: miniquad's activity calls this when the app starts.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn quad_main() {
    main();
}

fn main() {
    // --update [check|install]: the in-game updater without a window (testing)
    if flag("--update") {
        std::process::exit(update::headless(arg("--update").as_deref() == Some("install")));
    }
    explain_crashes();
    // --render-music <folder>: write every world song's stems as WAV (tools/render-music.sh
    // turns them into the Ogg files the game ships with)
    if let Some(dir) = arg("--render-music") {
        music::render_all(std::path::Path::new(&dir));
        return;
    }
    if flag("--selftest") {
        std::process::exit(if bot::selftest() { 0 } else { 1 });
    }
    // bigger batches than usual: the menus and a full chain fit in fewer draw calls
    let c = macroquad::conf::Conf { miniquad_conf: conf(), draw_call_vertex_capacity: 10000, draw_call_index_capacity: 15000, ..Default::default() };
    macroquad::Window::from_config(c, play());
}

/// On Windows the game has no console, so a crash would close it without a word.
/// Show what went wrong in a message box instead (the usual cause is a graphics
/// driver without OpenGL, e.g. a virtual machine or a missing GPU driver). When
/// there is no OpenGL, the game first restarts itself with the bundled software
/// renderer, which is slower but works anywhere.
fn explain_crashes() {
    #[cfg(windows)]
    {
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            default(info);
            let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
            let gl = msg.contains("WGL") || msg.contains("GL") || msg.contains("OpenGL") || msg.contains("pixel format");
            // no usable OpenGL driver: start again with the bundled software renderer
            // (Mesa llvmpipe, in the "software" folder next to the game), if it's there
            if gl && std::env::var_os("HORIZON_BREAKER_SOFTWARE").is_none() {
                if let Some(sw) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("software").join("horizon-breaker.exe"))).filter(|p| p.exists()) {
                    let started = std::process::Command::new(&sw)
                        .args(std::env::args().skip(1))
                        .env("HORIZON_BREAKER_SOFTWARE", "1")
                        .env("GALLIUM_DRIVER", "llvmpipe")
                        .current_dir(sw.parent().unwrap())
                        .spawn()
                        .is_ok();
                    if started {
                        return;
                    }
                }
            }
            let text = if gl {
                format!("Horizon Breaker needs OpenGL graphics, which this PC's display driver doesn't provide.\n\nInstall or update the graphics driver from your PC or GPU maker (NVIDIA, AMD or Intel) and try again. Virtual machines often lack OpenGL.\n\nDetails: {}", msg)
            } else {
                format!("Horizon Breaker hit a problem and has to close.\n\nDetails: {}", msg)
            };
            message_box("Horizon Breaker", &text);
        }));
    }
}

#[cfg(windows)]
fn message_box(title: &str, text: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: *mut std::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, c) = (w(text), w(title));
    // MB_OK | MB_ICONERROR
    unsafe {
        MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), 0x10);
    }
}

async fn play() {
    let t0 = std::time::Instant::now();
    let quiet = checking();
    let mut load = tex::Loading::new();
    load.show(0.0).await;
    // the first sky is painted while the rest is made
    let (bw, bh) = space::backdrop_size();
    let sky = std::thread::spawn(move || space::space_image(menu_sky(), bw, bh));
    let mut tex = tex::make_textures(&mut load).await;
    diag::log(&format!("textures made in {:.0} ms", t0.elapsed().as_secs_f32() * 1000.0));
    let mut player = if quiet { None } else { load.show(0.8).await; Some(audio::Player::new().await) };
    while !sky.is_finished() {
        load.show(0.9).await;
    }
    if let Ok(img) = sky.join() {
        tex.bg = space::upload_space(&img);
    }
    load.show(1.0).await;
    diag::log(&format!("ready in {:.0} ms", t0.elapsed().as_secs_f32() * 1000.0));

    if let Some(p) = arg("--icon") {
        // a square window makes the app icon, a wide one the TV banner
        for _ in 0..4 {
            draw_icon(&tex);
            next_frame().await;
        }
        draw_icon(&tex);
        save_png(&p);
        return;
    }
    let mut gui = gui::Gui::new();
    app::fonts(&gui.ctx);
    let (big, bosses, gun, badges) = pictures(&mut gui, &tex);
    let assets = view::Assets::new(&gui.ctx, big, bosses, gun, badges);
    let shot = arg("--screenshot");
    let tour = arg("--tour").and_then(|f| std::fs::read_to_string(f).ok()).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default();
    let opts = app::Opts { shot: shot.clone(), scene: arg("--scene").or_else(|| diag::setting("scene")), demo: arg("--demo").and_then(|s| s.parse().ok()).unwrap_or(0.0), // (HB_KEEP lets a scripted tour save, to test that; give it a folder of its own)
        // (HB_SCENE is for a TV, which has no command line; like --unlock, it never touches the save)
        unlock: flag("--unlock") || diag::setting("scene").is_some() || (quiet && diag::setting("keep").is_none()), bench: benching(), tour };
    let touring = !opts.tour.is_empty();
    let mut app = app::App::new(&gui.ctx, assets, opts);
    let mut board = board::Board::new(tex, menu_sky());
    let mut pad = pad::Pad::new();
    let mut awake = awake::Awake::new("horizon-breaker", "Horizon Breaker");
    let mut cursor = true;
    let (mut frames, mut show_fps, mut slow, mut fps) = (0u32, diag::setting("fps").is_some(), 0.0f32, 60.0f32);

    let mut bench = benching().then(bench::Bench::new);

    loop {
        let dt = get_frame_time().min(0.05);
        frames += 1;
        if let Some(b) = &mut bench {
            if !b.frame(&mut app) {
                break;
            }
        }
        let f = pad.poll(dt);
        let menus = app.in_menu();
        let mut raw = gui.input(&f, menus, dt);
        app.pad = f;
        app.step = if f.step != (0, 0) { f.step } else { gui.arrows };
        app.by_pad = gui.hide_mouse;
        if touring {
            let ctx = gui.ctx.clone();
            app.tour(&ctx, &mut raw);
            gui.hide_mouse = app.by_pad;
        }
        gui.run(raw, |ui| app.frame(ui));
        if cursor == gui.hide_mouse {
            cursor = !gui.hide_mouse;
            show_mouse(cursor);
        }

        board.tex.glass.set(app.glass());
        board.want_sky(app.sky(), dt);
        if shot.is_some() {
            board.settle();
        }
        clear_background(Color::from_rgba(4, 6, 14, 255));
        match (app.finale(), app.level()) {
            (Some(t), _) => board.finale(t),
            (None, Some((g, fx))) => board.draw(&app.field, g, fx, app.pull()),
            (None, None) => board.menu(app.hole.map(|(c, r)| (vec2(c.x, c.y), r)), app.calm()),
        }
        if app.finale().is_none() && !app.level().is_some_and(|(g, _)| g.last) {
            board.cine = None;
        }
        gui.paint();

        if let Some(p) = &mut player {
            p.update(&app.audio, dt);
            p.ready(&app.audio).await;
        }
        awake.set(!app.in_menu());
        if is_key_pressed(KeyCode::F) && (is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl)) && (is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift)) {
            show_fps = !show_fps;
        }
        if show_fps {
            fps += (1.0 / get_frame_time().max(0.0001) - fps) * 0.08;
            slow = (slow * 0.985).max(get_frame_time() * 1000.0);
            tex::text_left(&board.tex, &format!("{fps:.0} FPS   slowest {slow:.1} ms"), vec2(12.0, screen_height() - 14.0), 16.0, Color::new(0.66, 0.91, 1.0, 0.95));
        }
        if let Some(p) = &shot {
            if frames == arg("--frames").and_then(|n| n.parse().ok()).unwrap_or(30) {
                save_png(p);
                return;
            }
        }
        for p in std::mem::take(&mut app.shots) {
            save_png(&p);
        }
        diag::frame("game");
        if gui.quit || is_quit_requested() {
            break;
        }
        next_frame().await;
    }
    app.leave();
    #[cfg(target_os = "android")]
    android::finish_app();
}
