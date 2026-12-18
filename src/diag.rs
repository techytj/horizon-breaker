//! A few lines in the system log on Android (adb logcat -s HorizonBreaker2): how long
//! startup took and, every few seconds, the frame rate. On a TV box there is no other
//! way to see why the game might be slow. Elsewhere this does nothing.

#[cfg(target_os = "android")]
pub fn log(msg: &str) {
    extern "C" {
        fn __android_log_write(prio: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32;
    }
    let tag = c"HorizonBreaker2";
    if let Ok(text) = std::ffi::CString::new(msg) {
        unsafe {
            __android_log_write(4, tag.as_ptr(), text.as_ptr());
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn log(msg: &str) {
    if std::env::var_os("HB_DIAG").is_some() {
        eprintln!("{msg}");
    }
}

struct Meter {
    since: std::time::Instant,
    last: std::time::Instant,
    frames: u32,
    worst: f32,
}

static METER: std::sync::Mutex<Option<Meter>> = std::sync::Mutex::new(None);

/// Call once a frame, just before next_frame().
pub fn frame(what: &str) {
    let now = std::time::Instant::now();
    let mut m = METER.lock().unwrap();
    let m = m.get_or_insert(Meter { since: now, last: now, frames: 0, worst: 0.0 });
    m.worst = m.worst.max((now - m.last).as_secs_f32());
    m.last = now;
    m.frames += 1;
    let span = (now - m.since).as_secs_f32();
    if span >= 5.0 {
        use macroquad::prelude::*;
        log(&format!("{what}: {:.1} fps, worst frame {:.0} ms, screen {}x{} (dpi x{})", m.frames as f32 / span, m.worst * 1000.0, screen_width(), screen_height(), screen_dpi_scale()));
        m.since = now;
        m.frames = 0;
        m.worst = 0.0;
    }
}

/// A testing switch: the environment variable HB_<NAME> on a computer, or on Android
/// the system property debug.hb.<name> (adb shell setprop debug.hb.<name> <value>).
pub fn setting(name: &str) -> Option<String> {
    #[cfg(target_os = "android")]
    {
        extern "C" {
            fn __system_property_get(name: *const std::ffi::c_char, value: *mut std::ffi::c_char) -> i32;
        }
        let key = std::ffi::CString::new(format!("debug.hb.{name}")).ok()?;
        let mut buf = [0 as std::ffi::c_char; 92];
        let n = unsafe { __system_property_get(key.as_ptr(), buf.as_mut_ptr()) };
        if n <= 0 {
            return None;
        }
        let v = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned();
        // (a property can't be emptied again, so "none" means unset)
        (!v.is_empty() && v != "none").then_some(v)
    }
    #[cfg(not(target_os = "android"))]
    {
        std::env::var(format!("HB_{}", name.to_uppercase())).ok()
    }
}
