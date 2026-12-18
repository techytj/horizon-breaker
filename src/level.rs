//! Sizes and colours the Horizon Breaker artwork is drawn with.
use macroquad::prelude::*;

/// Marble radius and spacing the artwork was made for. The playfield uses smaller
/// marbles (game::D), so everything is drawn at ART times the field's scale.
pub const R: f32 = 18.0;
pub const ART: f32 = crate::path::D / (R * 2.0);
pub const BOSS_R: f32 = 56.0;
pub const SHOOTER_R: f32 = 44.0;

/// Ruby, sapphire, emerald, topaz, amethyst, pearl.
pub const PALETTE: [(u8, u8, u8); 6] = [(255, 38, 38), (30, 120, 255), (40, 235, 70), (255, 200, 0), (235, 50, 225), (235, 240, 255)];

pub fn pal(c: usize) -> Color {
    let (r, g, b) = PALETTE[c];
    Color::from_rgba(r, g, b, 255)
}
