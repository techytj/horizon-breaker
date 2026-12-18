//! The power-up artwork's own names for things (see powertex.rs).
use macroquad::prelude::*;
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Weapon {
    Fireball,
    Lightning,
    Laser,
    Missiles,
    Paint,
    Bomb,
}
impl Weapon {
    pub fn name(self) -> &'static str {
        match self {
            Weapon::Fireball => "FIREBALL",
            Weapon::Lightning => "LIGHTNING",
            Weapon::Laser => "LASER",
            Weapon::Missiles => "MISSILES",
            Weapon::Paint => "PAINT SPLASH",
            Weapon::Bomb => "BOMB",
        }
    }
    pub fn color(self) -> Color {
        match self {
            Weapon::Fireball => Color::from_rgba(255, 120, 40, 255),
            Weapon::Lightning => Color::from_rgba(150, 220, 255, 255),
            Weapon::Laser => Color::from_rgba(255, 60, 90, 255),
            Weapon::Missiles => Color::from_rgba(255, 196, 96, 255),
            Weapon::Paint => Color::from_rgba(255, 120, 215, 255),
            Weapon::Bomb => Color::from_rgba(255, 110, 60, 255),
        }
    }
}
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power {
    None,
    Slow,
    Reverse,
    Bomb,
    Paint,
    Prism,
    Arm(Weapon),
}
