// Moving a menu highlight with a d-pad, arrow keys or a TV remote.
//
// Pressing a direction picks the button that lies that way on screen, the way a TV
// remote is expected to behave (these are Android TV's focus rules):
// - only buttons that are really that way count (Right never lands on something
//   below and to the left, Down never on something beside you);
// - a button lined up with the current one (sharing some of its height for
//   left / right, some of its width for up / down) beats one off to the side;
// - Left / Right stay on the same row: they never jump up or down to another one;
// - otherwise the nearest wins, distance along the press counting 13 times as much
//   as distance to the side, so for Up / Down a diagonal neighbour only wins when
//   nothing is straight that way.
// With nothing that way it returns None, and the highlight stays where it is.
use macroquad::prelude::Rect;

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Left,
    Right,
    Up,
    Down,
}

impl Way {
    /// `step` is (x, y) with up = +1.
    fn from(step: (i32, i32)) -> Option<Way> {
        match step {
            (x, _) if x < 0 => Some(Way::Left),
            (x, _) if x > 0 => Some(Way::Right),
            (_, y) if y > 0 => Some(Way::Up),
            (_, y) if y < 0 => Some(Way::Down),
            _ => None,
        }
    }
    fn sideways(self) -> bool {
        matches!(self, Way::Left | Way::Right)
    }
}

fn r(a: Rect) -> f32 {
    a.x + a.w
}
fn b(a: Rect) -> f32 {
    a.y + a.h
}

/// Does `d` lie the way we're going from `s` (it may overlap a little)?
fn candidate(w: Way, s: Rect, d: Rect) -> bool {
    match w {
        Way::Left => (r(s) > r(d) || s.x >= r(d)) && s.x > d.x,
        Way::Right => (s.x < d.x || r(s) <= d.x) && r(s) < r(d),
        Way::Up => (b(s) > b(d) || s.y >= b(d)) && s.y > d.y,
        Way::Down => (s.y < d.y || b(s) <= d.y) && b(s) < b(d),
    }
}

/// Is `d` lined up with `s` across the direction of travel?
fn in_beam(w: Way, s: Rect, d: Rect) -> bool {
    if w.sideways() {
        b(d) > s.y && d.y < b(s)
    } else {
        r(d) > s.x && d.x < r(s)
    }
}

/// Is `d` entirely past `s`'s leading edge?
fn wholly_beyond(w: Way, s: Rect, d: Rect) -> bool {
    match w {
        Way::Left => s.x >= r(d),
        Way::Right => r(s) <= d.x,
        Way::Up => s.y >= b(d),
        Way::Down => b(s) <= d.y,
    }
}

/// Gap from `s`'s leading edge to `d`'s near edge.
fn major(w: Way, s: Rect, d: Rect) -> f32 {
    match w {
        Way::Left => s.x - r(d),
        Way::Right => d.x - r(s),
        Way::Up => s.y - b(d),
        Way::Down => d.y - b(s),
    }
    .max(0.0)
}

/// Gap from `s`'s leading edge to `d`'s far edge.
fn major_far(w: Way, s: Rect, d: Rect) -> f32 {
    match w {
        Way::Left => s.x - d.x,
        Way::Right => r(d) - r(s),
        Way::Up => s.y - d.y,
        Way::Down => b(d) - b(s),
    }
    .max(1.0)
}

/// How far off to the side `d`'s centre is.
fn minor(w: Way, s: Rect, d: Rect) -> f32 {
    let (sc, dc) = (s.center(), d.center());
    if w.sideways() {
        (sc.y - dc.y).abs()
    } else {
        (sc.x - dc.x).abs()
    }
}

fn weighted(w: Way, s: Rect, d: Rect) -> f32 {
    let (ma, mi) = (major(w, s, d), minor(w, s, d));
    13.0 * ma * ma + mi * mi
}

/// Does lined-up `a` beat `c` (which is not lined up)?
fn beam_beats(w: Way, s: Rect, a: Rect, c: Rect) -> bool {
    let (a_in, c_in) = (in_beam(w, s, a), in_beam(w, s, c));
    if c_in || !a_in {
        return false;
    }
    if !wholly_beyond(w, s, c) || w.sideways() {
        return true;
    }
    major(w, s, a) < major_far(w, s, c)
}

fn better(w: Way, s: Rect, a: Rect, best: Rect) -> bool {
    if beam_beats(w, s, a, best) {
        return true;
    }
    if beam_beats(w, s, best, a) {
        return false;
    }
    weighted(w, s, a) < weighted(w, s, best)
}

/// The index of the button reached from `from` by one press of `step` ((x, y), up = +1),
/// or None when there is nothing that way.
pub fn pick(rects: &[Rect], from: usize, step: (i32, i32)) -> Option<usize> {
    let w = Way::from(step)?;
    let s = *rects.get(from)?;
    let mut best: Option<usize> = None;
    for (i, &d) in rects.iter().enumerate() {
        if i == from || !candidate(w, s, d) || (w.sideways() && !in_beam(w, s, d)) {
            continue;
        }
        if best.map_or(true, |k| better(w, s, d, rects[k])) {
            best = Some(i);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: (i32, i32) = (1, 0);
    const L: (i32, i32) = (-1, 0);
    const U: (i32, i32) = (0, 1);
    const D: (i32, i32) = (0, -1);

    fn rr(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(x, y, w, h)
    }

    #[test]
    fn column_then_row() {
        // [0 wide]
        // [1 wide]
        // [2][3]
        // [4][5][6]
        let v = [
            rr(0., 0., 300., 40.),
            rr(0., 50., 300., 40.),
            rr(0., 100., 145., 40.),
            rr(155., 100., 145., 40.),
            rr(0., 150., 90., 40.),
            rr(105., 150., 90., 40.),
            rr(210., 150., 90., 40.),
        ];
        assert_eq!(pick(&v, 0, D), Some(1));
        assert_eq!(pick(&v, 1, D), Some(2));
        assert_eq!(pick(&v, 2, R), Some(3));
        assert_eq!(pick(&v, 3, L), Some(2));
        assert_eq!(pick(&v, 3, R), None);
        assert_eq!(pick(&v, 2, L), None);
        assert_eq!(pick(&v, 3, D), Some(6));
        assert_eq!(pick(&v, 2, D), Some(4));
        assert_eq!(pick(&v, 6, U), Some(3));
        assert_eq!(pick(&v, 5, L), Some(4));
        assert_eq!(pick(&v, 5, R), Some(6));
        assert_eq!(pick(&v, 0, U), None);
        assert_eq!(pick(&v, 6, D), None);
        // a full-width button: right / left go nowhere
        assert_eq!(pick(&v, 1, R), None);
    }

    #[test]
    fn right_prefers_lined_up_over_closer_diagonal() {
        // [0]            [2]
        //     [1]
        let v = [rr(0., 0., 80., 40.), rr(90., 45., 80., 40.), rr(400., 0., 80., 40.)];
        assert_eq!(pick(&v, 0, R), Some(2));
        // down from 0 is 1 (lined up partly), not 2
        assert_eq!(pick(&v, 0, D), Some(1));
    }

    #[test]
    fn diagonal_only_up_and_down() {
        // [0]
        //        [1]
        let v = [rr(0., 0., 80., 40.), rr(200., 100., 80., 40.)];
        assert_eq!(pick(&v, 0, R), None);
        assert_eq!(pick(&v, 1, L), None);
        assert_eq!(pick(&v, 0, D), Some(1));
        assert_eq!(pick(&v, 1, U), Some(0));
    }

    #[test]
    fn right_from_end_of_row_stays() {
        // [tab][tab][tab]
        //
        //   [play] [menu]
        let v = [rr(0., 0., 60., 30.), rr(70., 0., 60., 30.), rr(140., 0., 60., 30.), rr(20., 200., 70., 30.), rr(100., 200., 70., 30.)];
        assert_eq!(pick(&v, 4, R), None);
        assert_eq!(pick(&v, 3, L), None);
        assert_eq!(pick(&v, 3, R), Some(4));
        assert_eq!(pick(&v, 4, U), Some(1));
    }

    #[test]
    fn two_columns() {
        // [0][2]
        // [1][3]
        //  [4 ]
        let v = [
            rr(0., 0., 100., 30.),
            rr(0., 40., 100., 30.),
            rr(120., 0., 100., 30.),
            rr(120., 40., 100., 30.),
            rr(60., 90., 100., 30.),
        ];
        assert_eq!(pick(&v, 1, R), Some(3));
        assert_eq!(pick(&v, 3, L), Some(1));
        assert_eq!(pick(&v, 1, D), Some(4));
        assert_eq!(pick(&v, 3, D), Some(4));
        assert_eq!(pick(&v, 1, U), Some(0));
        assert_eq!(pick(&v, 2, D), Some(3));
    }
}
