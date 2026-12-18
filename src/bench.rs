//! Measures drawing speed: the automatic player works through the heaviest screens
//! with no wait for the display, and each one's frame times are reported (printed, and
//! in the log on Android; debug.hb.bench 1 starts it there).
use crate::app::App;
use crate::diag;
use std::time::Instant;

/// What to show and for how many seconds.
const SCENES: [(&str, &str, f32); 7] = [
    ("title", "title", 5.0),
    ("map", "map:2", 4.0),
    ("long track", "level:53", 14.0),
    ("loops", "level:62", 14.0),
    ("two tracks", "level:63", 14.0),
    ("last boss", "level:65", 14.0),
    ("endless", "endless:52", 14.0),
];

pub struct Bench {
    at: usize,
    start: Instant,
    last: Instant,
    times: Vec<f32>,
    all: Vec<f32>,
}

impl Bench {
    pub fn new() -> Bench {
        Bench { at: usize::MAX, start: Instant::now(), last: Instant::now(), times: vec![], all: vec![] }
    }

    /// Call at the start of every frame. False when it's all been measured.
    pub fn frame(&mut self, app: &mut App) -> bool {
        let now = Instant::now();
        let first = self.at == usize::MAX;
        let gone = (now - self.start).as_secs_f32();
        // (each scene's first second is it settling in: the sky and rails being made)
        if !first && gone > 1.0 {
            self.times.push((now - self.last).as_secs_f32() * 1000.0);
        }
        self.last = now;
        if !first && gone < SCENES[self.at].2 {
            return true;
        }
        if !first {
            self.all.extend(&self.times);
            report(SCENES[self.at].0, &mut self.times);
        } else {
            uncap();
        }
        self.at = self.at.wrapping_add(1);
        let Some(s) = SCENES.get(self.at) else {
            report("everything", &mut self.all);
            return false;
        };
        app.jump(s.1);
        self.start = Instant::now();
        self.last = self.start;
        true
    }
}

fn report(name: &str, t: &mut Vec<f32>) {
    if t.is_empty() {
        return;
    }
    t.sort_by(f32::total_cmp);
    let avg = t.iter().sum::<f32>() / t.len() as f32;
    let late = t.iter().filter(|x| **x > 16.7).count();
    let line = format!("bench {name}: {:.0} fps, average {avg:.2} ms, slowest 1% {:.2} ms, worst {:.2} ms, {late} of {} over 16.7 ms", 1000.0 / avg, t[t.len() * 99 / 100], t[t.len() - 1], t.len());
    println!("{line}");
    diag::log(&line);
    t.clear();
}

/// Android: stop waiting for the screen between frames.
fn uncap() {
    #[cfg(target_os = "android")]
    {
        #[link(name = "EGL")]
        extern "C" {
            fn eglGetCurrentDisplay() -> *mut std::ffi::c_void;
            fn eglSwapInterval(display: *mut std::ffi::c_void, interval: i32) -> u32;
        }
        unsafe {
            eglSwapInterval(eglGetCurrentDisplay(), 0);
        }
    }
}
