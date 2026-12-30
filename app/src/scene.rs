//! Which cards are drawn, and how much of each. Moving and zooming stay live values; the cards
//! are only laid out again when the screen nears the edge of what is there, or when they become
//! too small, or large enough again, to read.

use crate::camera::{Camera, Rect};

/// Below the first zoom a card's title is too small to read, below the second its small text.
const SHRINKING: [f32; 2] = [0.36, 0.58];
/// The same while zooming in. The difference keeps a pinch that hovers around a limit from
/// switching back and forth.
const GROWING: [f32; 2] = [0.42, 0.66];
/// How far past each edge of the screen cards are kept ready, in screens.
const READY: f32 = 0.4;

/// From the least to the most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Detail {
    /// Every card, as a tinted block without text.
    Blocks,
    /// The cards near the screen, with lines in place of their small text.
    Titles,
    /// The cards near the screen, with everything.
    #[default]
    Full,
}

impl Detail {
    fn at(zoom: f32, now: Detail) -> Detail {
        let level = |[titles, full]: [f32; 2]| match zoom {
            z if z < titles => Detail::Blocks,
            z if z < full => Detail::Titles,
            _ => Detail::Full,
        };
        now.clamp(level(GROWING), level(SHRINKING))
    }
}

#[derive(Debug, Default)]
pub struct Scene {
    pub detail: Detail,
    /// Everything can be read, from however far away: on a screen that is shown to others.
    pub whole: bool,
    /// The part of the board, in board points, whose cards are there when not all are.
    ready: Rect,
}

impl Scene {
    /// Follows the camera; true when the cards have to be laid out again.
    pub fn follow(&mut self, camera: &Camera) -> bool {
        let (zoom, [px, py], [vw, vh]) = (camera.zoom.get(), camera.pan.get(), camera.view());
        let detail = if self.whole { Detail::Full } else { Detail::at(zoom, self.detail) };
        let changed = detail != self.detail;
        self.detail = detail;
        if detail == Detail::Blocks {
            return changed;
        }
        let [x, y, w, h] = [-px / zoom, -py / zoom, vw / zoom, vh / zoom];
        let [rx, ry, rw, rh] = self.ready;
        let inside = x >= rx && y >= ry && x + w <= rx + rw && y + h <= ry + rh;
        // After zooming in, far more cards than needed are left over: let them go.
        let roomy = rw * rh > 9.0 * (1.0 + 2.0 * READY).powi(2) * w * h;
        if inside && !roomy && !changed {
            return false;
        }
        self.ready = [x - w * READY, y - h * READY, w * (1.0 + 2.0 * READY), h * (1.0 + 2.0 * READY)];
        true
    }

    pub fn shows(&self, [x, y, w, h]: Rect) -> bool {
        let [rx, ry, rw, rh] = self.ready;
        self.detail == Detail::Blocks || (x < rx + rw && x + w > rx && y < ry + rh && y + h > ry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(zoom: f32, pan: [f32; 2]) -> Camera {
        let c = Camera::default();
        c.resize([400.0, 800.0]);
        c.set(zoom, pan);
        c
    }

    #[test]
    fn small_moves_keep_the_cards_and_large_ones_lay_them_out_again() {
        let mut s = Scene::default();
        assert!(s.follow(&camera(1.0, [0.0, 0.0])));
        assert!(!s.follow(&camera(1.0, [100.0, -200.0])));
        assert!(s.follow(&camera(1.0, [-400.0, 0.0])));
        assert!(s.shows([500.0, 100.0, 240.0, 136.0]));
        assert!(!s.shows([2000.0, 100.0, 240.0, 136.0]));
    }

    #[test]
    fn cards_turn_into_blocks_once_while_a_pinch_hovers_around_the_limit() {
        let mut s = Scene::default();
        s.follow(&camera(1.0, [0.0; 2]));
        assert!(s.follow(&camera(0.35, [0.0; 2])));
        assert_eq!(s.detail, Detail::Blocks);
        assert!(!s.follow(&camera(0.4, [0.0; 2])));
        assert!(!s.follow(&camera(0.3, [900.0; 2])));
        assert!(s.shows([9000.0, 9000.0, 1.0, 1.0]));
        assert!(s.follow(&camera(0.5, [0.0; 2])));
        assert_eq!(s.detail, Detail::Titles);
        assert!(!s.follow(&camera(0.62, [0.0; 2])));
        assert_eq!(s.detail, Detail::Titles);
        assert!(s.follow(&camera(0.7, [0.0; 2])));
        assert_eq!(s.detail, Detail::Full);
        assert!(!s.follow(&camera(0.62, [0.0; 2])));
        assert_eq!(s.detail, Detail::Full);
    }

    #[test]
    fn everything_on_screen_is_always_there() {
        let mut s = Scene::default();
        for i in 0..400 {
            let t = i as f32;
            let zoom = 0.1 + 1.4 * (0.5 + 0.5 * (t * 0.05).sin());
            let c = camera(zoom, [600.0 * (t * 0.11).sin(), 900.0 * (t * 0.07).cos()]);
            s.follow(&c);
            let [px, py] = c.pan.get();
            for [sx, sy] in [[1.0, 1.0], [399.0, 1.0], [1.0, 799.0], [399.0, 799.0], [200.0, 400.0]] {
                assert!(s.shows([(sx - px) / zoom, (sy - py) / zoom, 0.1, 0.1]), "frame {i}");
            }
        }
    }
}
