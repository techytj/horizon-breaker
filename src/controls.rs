//! Which keys and controller buttons do what. The mouse, sticks and d-pad are fixed.
use crate::pad::Pressed;
use egui::Key;
use serde::{Deserialize, Serialize};

pub const FIRE: usize = 0;
pub const SWAP: usize = 1;
pub const HOP: usize = 2;
pub const LEFT: usize = 3;
pub const RIGHT: usize = 4;
pub const PAUSE: usize = 5;

/// Names of the actions. Only the first `PADS` can be moved to another controller button.
pub const ACTIONS: [&str; 6] = ["Fire", "Swap marbles", "Hop to the other pad", "Aim left", "Aim right", "Pause"];
pub const PADS: usize = 3;

const BUTTONS: [&str; 8] = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT"];

/// Kept as names, so a save with one this version doesn't know still opens.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Controls {
    keys: Vec<Vec<String>>,
    pad: Vec<Vec<String>>,
}

impl Default for Controls {
    fn default() -> Self {
        let own = |l: &[&[&str]]| l.iter().map(|v| v.iter().map(|s| s.to_string()).collect()).collect();
        Controls {
            keys: own(&[&["W", "Up", "Enter"], &["Space"], &["Tab"], &["A", "Left"], &["D", "Right"], &["P"]]),
            pad: own(&[&["A", "RT", "LT"], &["B", "X", "LB", "RB"], &["Y"]]),
        }
    }
}

/// The controller button pressed this frame, if it's one that can be chosen.
pub fn pressed(p: &Pressed) -> Option<&'static str> {
    BUTTONS.into_iter().find(|b| down(p, b))
}

fn down(p: &Pressed, name: &str) -> bool {
    match name {
        "A" => p.a,
        "B" => p.b,
        "X" => p.x,
        "Y" => p.y,
        "LB" => p.lb,
        "RB" => p.rb,
        "LT" => p.lt,
        "RT" => p.rt,
        _ => false,
    }
}

/// Keys that always do the same thing.
pub fn fixed(k: Key) -> bool {
    matches!(k, Key::Escape | Key::F11)
}

/// "B, X or Y"
fn said(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} or {last}", most.join(", ")),
    }
}

impl Controls {
    fn list(&self, pad: bool) -> &Vec<Vec<String>> {
        if pad { &self.pad } else { &self.keys }
    }

    /// Drop anything unknown from a save; go back to the defaults if an action is left with nothing.
    pub fn check(&mut self) {
        self.keys.iter_mut().for_each(|v| v.retain(|n| Key::from_name(n).is_some_and(|k| !fixed(k))));
        self.pad.iter_mut().for_each(|v| v.retain(|n| BUTTONS.contains(&n.as_str())));
        let bad = |l: &Vec<Vec<String>>, n: usize| l.len() != n || l.iter().any(|v| v.is_empty());
        if bad(&self.keys, ACTIONS.len()) {
            self.keys = Controls::default().keys;
        }
        if bad(&self.pad, PADS) {
            self.pad = Controls::default().pad;
        }
    }

    /// Give an action one new key or button. If that leaves another action with none,
    /// the two trade places.
    pub fn bind(&mut self, act: usize, pad: bool, name: &str) {
        let list = if pad { &mut self.pad } else { &mut self.keys };
        let old = std::mem::replace(&mut list[act], vec![name.to_string()]);
        for (i, v) in list.iter_mut().enumerate() {
            if i != act {
                v.retain(|n| n != name);
                if v.is_empty() {
                    v.extend(old.first().cloned());
                }
            }
        }
    }

    pub fn names(&self, act: usize, pad: bool) -> String {
        said(&self.list(pad)[act])
    }

    /// At most two of them, for the short hints.
    pub fn brief(&self, act: usize, pad: bool) -> String {
        let v = &self.list(pad)[act];
        said(&v[..v.len().min(2)])
    }

    pub fn hit(&self, act: usize, p: &Pressed) -> bool {
        self.pad[act].iter().any(|n| down(p, n))
    }

    pub fn key_hit(&self, act: usize, i: &egui::InputState) -> bool {
        self.keys[act].iter().filter_map(|n| Key::from_name(n)).any(|k| i.key_pressed(k))
    }

    pub fn key_held(&self, act: usize, i: &egui::InputState) -> bool {
        self.keys[act].iter().filter_map(|n| Key::from_name(n)).any(|k| i.key_down(k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let mut c = Controls::default();
        c.check();
        assert_eq!(c, Controls::default());
        assert_eq!(c.names(SWAP, true), "B, X, LB or RB");
    }

    #[test]
    fn every_key_survives_a_save() {
        for (_, k) in crate::gui::KEYS {
            assert_eq!(Key::from_name(k.name()), Some(k));
        }
    }

    #[test]
    fn a_taken_button_moves_over() {
        let mut c = Controls::default();
        c.bind(HOP, true, "X");
        assert_eq!((c.names(HOP, true), c.names(SWAP, true)), ("X".into(), "B, LB or RB".into()));
        // nothing is ever left without a button
        c.bind(FIRE, true, "X");
        assert_eq!((c.names(FIRE, true), c.names(HOP, true)), ("X".into(), "A".into()));
        let was = c.clone();
        c.bind(FIRE, true, "X");
        assert_eq!(c, was);
    }

    #[test]
    fn old_and_odd_saves_open() {
        let mut c: Controls = serde_json::from_str(r#"{"keys":[["Nonsense"]],"pad":[["Y"],["B"],["A","Paddle"]]}"#).unwrap();
        c.check();
        assert_eq!(c.keys, Controls::default().keys);
        assert_eq!((c.names(FIRE, true), c.names(HOP, true)), ("Y".into(), "A".into()));
    }
}
