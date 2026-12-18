//! Runs the egui menus on macroquad: feeds it the mouse, touch, keys and controller,
//! and draws what it produces with one premultiplied-alpha material, in as few draw
//! calls as there are textures and clip boxes.
use crate::pad::Frame;
use egui::{epaint::ImageDelta, epaint::Primitive, pos2, vec2, Event, Key, Modifiers, PointerButton, RawInput, TextureId};
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
use macroquad::prelude::*;
use std::collections::HashMap;

pub struct Gui {
    pub ctx: egui::Context,
    mat: Material,
    tex: HashMap<TextureId, Texture2D>,
    shapes: Vec<egui::ClippedPrimitive>,
    ppp: f32,
    last: Vec2,
    pub hide_mouse: bool,
    pub quit: bool,
    /// Arrow keys pressed this frame in a menu.
    pub arrows: (i32, i32),
}

const VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec4 color;
varying highp vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}"#;
const FRAG: &str = r#"#version 100
precision mediump float;
varying lowp vec4 color;
varying highp vec2 uv;
uniform sampler2D Texture;
void main() {
    gl_FragColor = color * texture2D(Texture, uv);
}"#;

const KEYS: [(KeyCode, Key); 14] = [
    (KeyCode::Escape, Key::Escape),
    (KeyCode::Enter, Key::Enter),
    (KeyCode::KpEnter, Key::Enter),
    (KeyCode::Space, Key::Space),
    (KeyCode::Tab, Key::Tab),
    (KeyCode::Left, Key::ArrowLeft),
    (KeyCode::Right, Key::ArrowRight),
    (KeyCode::Up, Key::ArrowUp),
    (KeyCode::Down, Key::ArrowDown),
    (KeyCode::A, Key::A),
    (KeyCode::D, Key::D),
    (KeyCode::W, Key::W),
    (KeyCode::P, Key::P),
    (KeyCode::F11, Key::F11),
];

fn mods() -> Modifiers {
    let d = |a, b| is_key_down(a) || is_key_down(b);
    Modifiers { alt: false, ctrl: d(KeyCode::LeftControl, KeyCode::RightControl), shift: d(KeyCode::LeftShift, KeyCode::RightShift), mac_cmd: false, command: false }
}

impl Gui {
    pub fn new() -> Gui {
        let mix = BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
        let mat = load_material(
            ShaderSource::Glsl { vertex: VERT, fragment: FRAG },
            MaterialParams { pipeline_params: PipelineParams { color_blend: Some(mix), alpha_blend: Some(mix), ..Default::default() }, ..Default::default() },
        )
        .expect("interface shader");
        Gui { ctx: egui::Context::default(), mat, tex: HashMap::new(), shapes: vec![], ppp: 1.0, last: Vec2::ZERO, hide_mouse: false, quit: false, arrows: (0, 0) }
    }

    /// Let the menus use one of the game's own pictures.
    pub fn picture(&mut self, n: u64, t: Texture2D) -> crate::view::Pic {
        let size = egui::vec2(t.width(), t.height());
        self.tex.insert(TextureId::User(n), t);
        crate::view::Pic(TextureId::User(n), size)
    }

    /// Everything that happened since the last frame.
    pub fn input(&mut self, pad: &Frame, menus: bool, dt: f32) -> RawInput {
        let m = mods();
        let mut ev = vec![];
        let at: Vec2 = mouse_position().into();
        let spot = pos2(at.x, at.y);
        if at != self.last {
            self.last = at;
            self.hide_mouse = false;
            ev.push(Event::PointerMoved(spot));
        }
        for (b, e) in [(MouseButton::Left, PointerButton::Primary), (MouseButton::Right, PointerButton::Secondary)] {
            if is_mouse_button_pressed(b) {
                ev.push(Event::PointerMoved(spot));
                ev.push(Event::PointerButton { pos: spot, button: e, pressed: true, modifiers: m });
            }
            if is_mouse_button_released(b) {
                ev.push(Event::PointerButton { pos: spot, button: e, pressed: false, modifiers: m });
            }
        }
        let w = mouse_wheel();
        if w.0 != 0.0 || w.1 != 0.0 {
            ev.push(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(w.0.signum(), w.1.signum()), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: m });
        }
        let mut key = |k: Key, pressed: bool| ev.push(Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: m });
        self.arrows = (0, 0);
        for (k, e) in KEYS {
            // in the menus the arrows move the highlight (app.rs does that itself)
            let way = match e {
                Key::ArrowLeft => (-1, 0),
                Key::ArrowRight => (1, 0),
                Key::ArrowUp => (0, -1),
                Key::ArrowDown => (0, 1),
                _ => (0, 0),
            };
            if menus && way != (0, 0) {
                if is_key_pressed(k) {
                    self.arrows = way;
                    self.hide_mouse = true;
                }
                continue;
            }
            if is_key_pressed(k) {
                key(e, true);
            }
            if is_key_released(k) {
                key(e, false);
            }
        }
        if menus {
            // the controller works the menus as Enter and Escape
            let mut tap = |k: Key| {
                key(k, true);
                key(k, false);
            };
            if pad.hit.a {
                tap(Key::Enter);
            }
            if pad.hit.b || pad.hit.back || pad.back {
                tap(Key::Escape);
            }
        }
        if pad.any {
            self.hide_mouse = true;
        }
        let mut raw = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(screen_width(), screen_height()))),
            max_texture_side: Some(4096),
            time: Some(get_time()),
            predicted_dt: dt,
            events: ev,
            focused: true,
            ..Default::default()
        };
        if let Some(v) = raw.viewports.get_mut(&egui::ViewportId::ROOT) {
            v.native_pixels_per_point = Some(screen_dpi_scale());
        }
        raw
    }

    fn upload(&mut self, id: TextureId, d: ImageDelta) {
        let egui::ImageData::Color(im) = &d.image;
        let [w, h] = im.resolution();
        let bytes: Vec<u8> = im.pixels().iter().flat_map(|c| c.to_array()).collect();
        let part = Image { bytes, width: w as u16, height: h as u16 };
        match (d.pos, self.tex.get(&id)) {
            (Some([x, y]), Some(t)) => t.update_part(&part, x as i32, y as i32, w as i32, h as i32),
            _ => {
                let t = Texture2D::from_image(&part);
                t.set_filter(FilterMode::Linear);
                self.tex.insert(id, t);
            }
        }
    }

    pub fn run(&mut self, raw: RawInput, f: impl FnMut(&mut egui::Ui)) {
        let mut out = self.ctx.run_ui(raw, f);
        let (set, free) = (std::mem::take(&mut out.textures_delta.set), std::mem::take(&mut out.textures_delta.free));
        self.ppp = out.pixels_per_point;
        for (id, all) in set {
            for d in all {
                self.upload(id, d);
            }
        }
        for c in out.viewport_output.values().flat_map(|v| v.commands.iter()) {
            match c {
                egui::ViewportCommand::Close => self.quit = true,
                egui::ViewportCommand::Fullscreen(on) => set_fullscreen(*on),
                _ => {}
            }
        }
        self.shapes = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        for id in free {
            self.tex.remove(&id);
        }
    }

    /// Draw the last `run` over whatever is on screen.
    pub fn paint(&mut self) {
        // u16 indices, and macroquad's buffers: pieces no bigger than this
        const MAX_V: usize = 9000;
        const MAX_I: usize = 14000;
        let dpi = screen_dpi_scale();
        gl_use_material(&self.mat);
        for q in std::mem::take(&mut self.shapes) {
            let Primitive::Mesh(m) = q.primitive else { continue };
            let Some(t) = self.tex.get(&m.texture_id) else { continue };
            let c = q.clip_rect.intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(screen_width(), screen_height())));
            if c.width() <= 0.0 || c.height() <= 0.0 {
                continue;
            }
            let px = |v: f32| (v * dpi).round() as i32;
            unsafe { get_internal_gl() }.quad_gl.scissor(Some((px(c.min.x), px(c.min.y), px(c.width()), px(c.height()))));
            let vert = |i: u32| {
                let v = &m.vertices[i as usize];
                Vertex { position: vec3(v.pos.x, v.pos.y, 0.0), uv: macroquad::prelude::vec2(v.uv.x, v.uv.y), color: v.color.to_array(), normal: Vec4::ZERO }
            };
            if m.vertices.len() <= MAX_V && m.indices.len() <= MAX_I {
                draw_mesh(&Mesh { vertices: (0..m.vertices.len() as u32).map(vert).collect(), indices: m.indices.iter().map(|i| *i as u16).collect(), texture: Some(t.clone()) });
                continue;
            }
            let mut seen: HashMap<u32, u16> = HashMap::new();
            let (mut vs, mut is) = (vec![], vec![]);
            for tri in m.indices.chunks_exact(3) {
                if vs.len() + 3 > MAX_V || is.len() + 3 > MAX_I {
                    draw_mesh(&Mesh { vertices: std::mem::take(&mut vs), indices: std::mem::take(&mut is), texture: Some(t.clone()) });
                    seen.clear();
                }
                for i in tri {
                    let k = *seen.entry(*i).or_insert_with(|| {
                        vs.push(vert(*i));
                        (vs.len() - 1) as u16
                    });
                    is.push(k);
                }
            }
            draw_mesh(&Mesh { vertices: vs, indices: is, texture: Some(t.clone()) });
        }
        unsafe { get_internal_gl() }.quad_gl.scissor(None);
        gl_use_default_material();
    }
}
