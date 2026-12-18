// Keep the screen awake while a game is being played.
//
// A game controller doesn't count as activity to the desktop, so without this the
// screensaver or screen lock can kick in mid-game. While `set(true)` is in force:
// - Linux: an "idle" inhibitor is held through every route that exists here:
//   gnome-session-inhibit (GNOME, Ubuntu, Zorin, Pop) and systemd-inhibit
//   (logind, honoured by KDE Plasma and others). Each runs as a helper process
//   that also exits by itself if the game goes away, so nothing is left behind.
// - Windows: SetThreadExecutionState keeps the display on.
// - macOS: a `caffeinate -d -i -w <pid>` helper, which also ends with the game.
// `set(false)` (pause, menus) hands control back to the normal idle timers.

pub struct Awake {
    on: bool,
    /// desktop app id (as in the .desktop file) and the name shown to the system
    #[allow(dead_code)]
    app_id: &'static str,
    #[allow(dead_code)]
    name: &'static str,
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    helpers: Vec<std::process::Child>,
}

impl Awake {
    pub fn new(app_id: &'static str, name: &'static str) -> Self {
        Awake {
            on: false,
            app_id,
            name,
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            helpers: Vec::new(),
        }
    }

    pub fn set(&mut self, want: bool) {
        if want == self.on {
            return;
        }
        self.on = want;
        if want {
            self.hold();
        } else {
            self.release();
        }
    }

    #[cfg(target_os = "linux")]
    fn hold(&mut self) {
        use std::process::{Command, Stdio};
        // the helper's command: wait while the game runs, then exit
        let watch = format!("while kill -0 {} 2>/dev/null; do sleep 5; done", std::process::id());
        let why = format!("Playing {}", self.name);
        let who = format!("--who={}", self.name);
        let tries: [(&str, Vec<&str>); 2] = [
            ("gnome-session-inhibit", vec!["--inhibit", "idle", "--app-id", self.app_id, "--reason", &why, "sh", "-c", &watch]),
            ("systemd-inhibit", vec!["--what=idle", &who, "--why", &why, "--mode=block", "sh", "-c", &watch]),
        ];
        for (cmd, args) in tries {
            if let Ok(child) = Command::new(cmd).args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                self.helpers.push(child);
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn hold(&mut self) {
        use std::process::{Command, Stdio};
        let pid = std::process::id().to_string();
        if let Ok(child) = Command::new("caffeinate").args(["-d", "-i", "-w", &pid]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            self.helpers.push(child);
        }
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn release(&mut self) {
        for mut c in self.helpers.drain(..) {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    #[cfg(windows)]
    fn hold(&mut self) {
        // ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        unsafe {
            SetThreadExecutionState(0x8000_0000 | 0x2 | 0x1);
        }
    }

    #[cfg(windows)]
    fn release(&mut self) {
        // ES_CONTINUOUS alone: back to normal
        unsafe {
            SetThreadExecutionState(0x8000_0000);
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    fn hold(&mut self) {}

    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    fn release(&mut self) {}
}

impl Drop for Awake {
    fn drop(&mut self) {
        self.set(false);
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}
