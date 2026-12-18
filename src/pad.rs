//! Controllers and the TV remote. On Android the buttons come from the activity
//! (android.rs); everywhere else from gilrs.
use gilrs::{Axis, Button, EventType, Gilrs};

pub const DEAD_ZONE: f32 = 0.22;

/// A round dead zone: keeps both axes, so aims just off straight still register.
pub fn radial(x: f32, y: f32, dead: f32) -> (f32, f32) {
    let l = x.hypot(y);
    if l < dead {
        return (0.0, 0.0);
    }
    let k = ((l - dead) / (1.0 - dead)).min(1.0) / l;
    (x * k, y * k)
}

/// Buttons pressed this frame.
#[derive(Default, Clone, Copy, Debug)]
pub struct Pressed {
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub start: bool,
    pub lb: bool,
    pub rb: bool,
    pub rt: bool,
    pub lt: bool,
    pub back: bool,
    pub dpad: (i32, i32),
}

/// Sticks and d-pad as they are held now.
#[derive(Default, Clone, Copy, Debug)]
pub struct Held {
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub dx: i32,
    pub dy: i32,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Frame {
    pub hit: Pressed,
    pub held: Held,
    /// Anything touched this frame.
    pub any: bool,
    /// Android's Back.
    pub back: bool,
    /// A menu step: a fresh push of the stick or d-pad, repeating while held.
    pub step: (i32, i32),
}

pub struct Pad {
    g: Option<Gilrs>,
    last: (i32, i32),
    wait: f32,
}

impl Pad {
    pub fn new() -> Pad {
        Pad { g: if cfg!(target_os = "android") { None } else { Gilrs::new().ok() }, last: (0, 0), wait: 0.0 }
    }

    #[cfg(target_os = "android")]
    fn raw(&mut self) -> Frame {
        let (mut hit, mut held, any, back) = crate::android::take(DEAD_ZONE);
        // (android.rs counts up as positive; here, like the screen, down is)
        hit.dpad.1 = -hit.dpad.1;
        (held.ly, held.ry, held.dy) = (-held.ly, -held.ry, -held.dy);
        Frame { hit, held, any, back, step: (0, 0) }
    }

    #[cfg(not(target_os = "android"))]
    fn raw(&mut self) -> Frame {
        let mut f = Frame::default();
        let Some(g) = &mut self.g else { return f };
        while let Some(e) = g.next_event() {
            if let EventType::ButtonPressed(b, _) = e.event {
                f.any = true;
                match b {
                    Button::South => f.hit.a = true,
                    Button::East => f.hit.b = true,
                    Button::West => f.hit.x = true,
                    Button::North => f.hit.y = true,
                    Button::Start => f.hit.start = true,
                    Button::Select => f.hit.back = true,
                    Button::LeftTrigger => f.hit.lb = true,
                    Button::RightTrigger => f.hit.rb = true,
                    Button::LeftTrigger2 => f.hit.lt = true,
                    Button::RightTrigger2 => f.hit.rt = true,
                    _ => {}
                }
            }
        }
        for (_, p) in g.gamepads() {
            let (lx, ly) = radial(p.value(Axis::LeftStickX), -p.value(Axis::LeftStickY), DEAD_ZONE);
            let (rx, ry) = radial(p.value(Axis::RightStickX), -p.value(Axis::RightStickY), DEAD_ZONE);
            let on = |b| p.is_pressed(b) as i32;
            let h = Held { lx, ly, rx, ry, dx: on(Button::DPadRight) - on(Button::DPadLeft), dy: on(Button::DPadDown) - on(Button::DPadUp) };
            if h.lx != 0.0 || h.ly != 0.0 || h.rx != 0.0 || h.ry != 0.0 || h.dx != 0 || h.dy != 0 {
                f.any = true;
                f.held = h;
            }
        }
        f
    }

    pub fn poll(&mut self, dt: f32) -> Frame {
        let mut f = self.raw();
        // a d-pad tap shorter than a frame still counts
        let d = |held: i32, tap: i32, stick: f32| if held != 0 { held } else if tap != 0 { tap } else if stick.abs() > 0.55 { stick.signum() as i32 } else { 0 };
        let now = (d(f.held.dx, f.hit.dpad.0, f.held.lx), d(f.held.dy, f.hit.dpad.1, f.held.ly));
        self.wait -= dt;
        if now != (0, 0) && (now != self.last || self.wait <= 0.0) {
            self.wait = if now != self.last { 0.38 } else { 0.13 };
            f.step = now;
        }
        self.last = now;
        f
    }
}
