//! Where the board is and how large it is drawn. Both are live values, so moving and zooming
//! never rebuild the cards.

use std::cell::Cell;

use rune::{Live, LiveText};

pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 3.0;
/// Board points between two dots of the background at 100 %.
const DOT_GAP: f32 = 40.0;

pub type Rect = [f32; 4];

pub struct Camera {
    pub pan: Live<[f32; 2]>,
    pub zoom: Live<f32>,
    pub percent: LiveText,
    pub dots_pan: Live<[f32; 2]>,
    pub dots_zoom: Live<f32>,
    view: Cell<[f32; 2]>,
    held: Cell<[f32; 2]>,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pan: Live::new([0.0; 2]),
            zoom: Live::new(1.0),
            percent: LiveText::new("100%"),
            dots_pan: Live::new([0.0; 2]),
            dots_zoom: Live::new(1.0),
            view: Cell::new([0.0; 2]),
            held: Cell::new([0.0; 2]),
        }
    }
}

impl Camera {
    pub fn view(&self) -> [f32; 2] {
        self.view.get()
    }

    /// Records the board's size on screen; true the first time, when nothing is placed yet.
    pub fn resize(&self, size: [f32; 2]) -> bool {
        self.view.replace(size) == [0.0; 2]
    }

    pub fn set(&self, zoom: f32, pan: [f32; 2]) {
        if !(zoom.is_finite() && pan[0].is_finite() && pan[1].is_finite()) {
            return;
        }
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.zoom.set(zoom);
        self.pan.set(pan);
        self.percent.set(format!("{:.0}%", zoom * 100.0));
        // The dots repeat, so one screenful of them stands for an endless board: draw it at
        // between one and two times its size and shift it by less than one gap.
        let step = zoom / 2f32.powf(zoom.log2().floor());
        let gap = DOT_GAP * step;
        self.dots_zoom.set(step);
        self.dots_pan.set([pan[0].rem_euclid(gap) - gap, pan[1].rem_euclid(gap) - gap]);
    }

    pub fn pan_by(&self, dx: f32, dy: f32) {
        let [x, y] = self.pan.get();
        self.set(self.zoom.get(), [x + dx, y + dy]);
    }

    /// Zooms by `factor`, keeping the board under `at` (a point on screen) where it is.
    pub fn zoom_at(&self, factor: f32, at: [f32; 2]) {
        let from = self.zoom.get();
        let to = (from * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let ratio = to / from;
        let [x, y] = self.pan.get();
        self.set(to, [at[0] - (at[0] - x) * ratio, at[1] - (at[1] - y) * ratio]);
    }

    pub fn zoom_middle(&self, factor: f32) {
        let [w, h] = self.view.get();
        self.zoom_at(factor, [w / 2.0, h / 2.0]);
    }

    /// Shows all of `rect` (in board points), no larger than `max`.
    pub fn fit(&self, [x, y, w, h]: Rect, margin: f32, max: f32) {
        let [vw, vh] = self.view.get();
        let room = [(vw - 2.0 * margin).max(1.0), (vh - 2.0 * margin).max(1.0)];
        let zoom = (room[0] / w).min(room[1] / h).clamp(MIN_ZOOM, max);
        self.set(zoom, [vw / 2.0 - (x + w / 2.0) * zoom, vh / 2.0 - (y + h / 2.0) * zoom]);
    }

    /// Moves the board only as far as it takes to show `rect`, for keyboard focus.
    pub fn reveal(&self, [x, y, w, h]: Rect) {
        let zoom = self.zoom.get();
        let view = self.view.get();
        let pan = self.pan.get();
        let shift = |at: f32, size: f32, pan: f32, view: f32| {
            let (from, size) = (at * zoom + pan, size * zoom);
            let margin = ((view - size) / 2.0).clamp(12.0, 72.0);
            if from < margin || size > view - 2.0 * margin {
                margin - from
            } else if from + size > view - margin {
                view - margin - size - from
            } else {
                0.0
            }
        };
        let (dx, dy) = (shift(x, w, pan[0], view[0]), shift(y, h, pan[1], view[1]));
        if dx != 0.0 || dy != 0.0 {
            self.pan_by(dx, dy);
        }
    }

    pub fn hold(&self) {
        self.held.set(self.pan.get());
    }

    /// Follows a finger or the mouse that has travelled `dx`, `dy` since [`Camera::hold`].
    pub fn follow(&self, dx: f32, dy: f32) {
        let [x, y] = self.held.get();
        self.set(self.zoom.get(), [x + dx, y + dy]);
    }

    pub fn dot_gap() -> f32 {
        DOT_GAP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        let c = Camera::default();
        assert!(c.resize([1000.0, 600.0]));
        assert!(!c.resize([1000.0, 600.0]));
        c
    }

    fn on_screen(c: &Camera, p: [f32; 2]) -> [f32; 2] {
        let ([x, y], z) = (c.pan.get(), c.zoom.get());
        [p[0] * z + x, p[1] * z + y]
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let c = camera();
        c.set(0.8, [130.0, -40.0]);
        let at = [420.0, 333.0];
        let ([x, y], z) = (c.pan.get(), c.zoom.get());
        let world = [(at[0] - x) / z, (at[1] - y) / z];
        for factor in [1.3, 0.5, 9.0, 0.01] {
            c.zoom_at(factor, at);
            let now = on_screen(&c, world);
            assert!((now[0] - at[0]).abs() < 0.05 && (now[1] - at[1]).abs() < 0.05, "{now:?}");
        }
        assert_eq!(c.zoom.get(), MIN_ZOOM);
    }

    #[test]
    fn fitting_shows_the_whole_rect() {
        let c = camera();
        let r = [-500.0, 200.0, 4000.0, 900.0];
        c.fit(r, 20.0, 1.0);
        let (a, b) = (on_screen(&c, [r[0], r[1]]), on_screen(&c, [r[0] + r[2], r[1] + r[3]]));
        assert!(a[0] >= 19.9 && a[1] >= 19.9 && b[0] <= 980.1 && b[1] <= 580.1, "{a:?} {b:?}");
    }

    #[test]
    fn revealing_moves_only_when_needed() {
        let c = camera();
        c.reveal([300.0, 200.0, 100.0, 100.0]);
        assert_eq!(c.pan.get(), [0.0, 0.0]);
        c.reveal([2000.0, 200.0, 100.0, 100.0]);
        let edge = on_screen(&c, [2100.0, 200.0]);
        assert!(edge[0] <= 1000.0 - 71.9 && c.pan.get()[1] == 0.0);
        // Wider than a phone: its start stays in view.
        let phone = Camera::default();
        phone.resize([360.0, 600.0]);
        phone.reveal([0.0, 200.0, 340.0, 100.0]);
        assert_eq!(phone.pan.get()[0], 12.0);
    }

    #[test]
    fn dots_stay_within_one_gap() {
        let c = camera();
        for (zoom, pan) in [(0.1, [-9999.0, 12.0]), (1.0, [3.0, 3.0]), (2.7, [555.5, -1.0])] {
            c.set(zoom, pan);
            let (k, [x, y]) = (c.dots_zoom.get(), c.dots_pan.get());
            assert!((1.0..2.0).contains(&k), "{k}");
            assert!(x <= 0.0 && x >= -DOT_GAP * k && y <= 0.0 && y >= -DOT_GAP * k);
        }
    }

    #[test]
    fn nonsense_is_ignored() {
        let c = camera();
        c.set(f32::NAN, [1.0, 1.0]);
        c.zoom_at(1.0, [f32::INFINITY, 0.0]);
        assert!(c.pan.get()[0].is_finite() && c.zoom.get() == 1.0);
    }
}
