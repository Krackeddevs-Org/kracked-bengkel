//! Where the board is and how large it is drawn. Both are live values, so moving and zooming
//! never rebuild the cards. [`Glide`] takes a moment to get somewhere else.

use std::cell::Cell;

use rune::{Live, LiveText};

pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 3.0;
/// Board points between two dots of the background at 100 %.
const DOT_GAP: f32 = 40.0;

pub type Rect = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub zoom: f32,
    pub pan: [f32; 2],
}

/// On the way from one place to another. Moves that need no hand on the board take a moment, so
/// that it stays clear what went where.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    from: Place,
    to: Place,
    begun: f64,
}

/// Seconds.
const GLIDE: f64 = 0.3;

impl Glide {
    pub fn new(camera: &Camera, to: Place, now: f64) -> Glide {
        Glide { from: camera.place(), to, begun: now }
    }

    /// Moves the camera to where it should be `now`; false once it has arrived.
    pub fn step(&self, camera: &Camera, now: f64) -> bool {
        let t = ((now - self.begun) / GLIDE).clamp(0.0, 1.0) as f32;
        if t >= 1.0 {
            camera.set(self.to.zoom, self.to.pan);
            return false;
        }
        let eased = 1.0 - (1.0 - t).powi(3);
        let (a, b) = (self.from, self.to);
        let zoom = a.zoom * (b.zoom / a.zoom).powf(eased);
        // Moving in step with the zoom keeps the point zoomed into still.
        let part = if (b.zoom - a.zoom).abs() > 0.001 * a.zoom {
            (zoom - a.zoom) / (b.zoom - a.zoom)
        } else {
            eased
        };
        camera.set(zoom, [0, 1].map(|i| a.pan[i] + (b.pan[i] - a.pan[i]) * part));
        true
    }
}

pub struct Camera {
    pub pan: Live<[f32; 2]>,
    pub zoom: Live<f32>,
    pub percent: LiveText,
    pub dots_pan: Live<[f32; 2]>,
    pub dots_zoom: Live<f32>,
    view: Cell<[f32; 2]>,
    /// What the bars cover: top, right, bottom, left.
    edges: Cell<[f32; 4]>,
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
            edges: Cell::new([0.0; 4]),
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

    pub fn cover(&self, edges: [f32; 4]) {
        self.edges.set(edges);
    }

    pub fn place(&self) -> Place {
        Place { zoom: self.zoom.get(), pan: self.pan.get() }
    }

    /// The point of the board in the middle of what the bars leave free.
    pub fn middle(&self) -> [f32; 2] {
        let ([x, y, w, h], Place { zoom, pan }) = (self.free([0.0; 4]), self.place());
        [(x + w / 2.0 - pan[0]) / zoom, (y + h / 2.0 - pan[1]) / zoom]
    }

    /// The part of the screen no bar covers, less `more` on each side.
    fn free(&self, more: [f32; 4]) -> Rect {
        let ([w, h], e) = (self.view.get(), self.edges.get());
        let [top, right, bottom, left] = [0, 1, 2, 3].map(|i| e[i] + more[i]);
        [left, top, (w - left - right).max(1.0), (h - top - bottom).max(1.0)]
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

    /// Zoomed by `factor`, with the board under `at` (a point on screen) where it is.
    pub fn zoomed(&self, factor: f32, at: [f32; 2]) -> Place {
        let Place { zoom: from, pan: [x, y] } = self.place();
        let zoom = (from * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let ratio = zoom / from;
        Place { zoom, pan: [at[0] - (at[0] - x) * ratio, at[1] - (at[1] - y) * ratio] }
    }

    pub fn zoom_at(&self, factor: f32, at: [f32; 2]) {
        let Place { zoom, pan } = self.zoomed(factor, at);
        self.set(zoom, pan);
    }

    pub fn zoomed_middle(&self, factor: f32) -> Place {
        let [w, h] = self.view.get();
        self.zoomed(factor, [w / 2.0, h / 2.0])
    }

    /// All of `rect` (in board points), no larger than `max`.
    pub fn fitted(&self, [x, y, w, h]: Rect, margin: f32, max: f32) -> Place {
        let [fx, fy, fw, fh] = self.free([margin; 4]);
        let zoom = (fw / w).min(fh / h).clamp(MIN_ZOOM, max);
        let pan = [fx + fw / 2.0 - (x + w / 2.0) * zoom, fy + fh / 2.0 - (y + h / 2.0) * zoom];
        Place { zoom, pan }
    }

    /// Moved only as far as it takes to show `rect`, at `zoom`, with `below` points at the
    /// bottom left free for a keyboard.
    pub fn revealed(&self, [x, y, w, h]: Rect, zoom: f32, below: f32) -> Place {
        let [fx, fy, fw, fh] = self.free([0.0, 0.0, below, 0.0]);
        let Place { zoom: from, pan } = self.place();
        // A new zoom keeps the middle of the rect where it is.
        let pan = [pan[0] - (x + w / 2.0) * (zoom - from), pan[1] - (y + h / 2.0) * (zoom - from)];
        let shift = |at: f32, size: f32, pan: f32, start: f32, room: f32| {
            let (from, size) = (at * zoom + pan - start, size * zoom);
            let margin = ((room - size) / 2.0).clamp(12.0, 40.0);
            if from < margin || size > room - 2.0 * margin {
                pan + margin - from
            } else if from + size > room - margin {
                pan + room - margin - size - from
            } else {
                pan
            }
        };
        Place { zoom, pan: [shift(x, w, pan[0], fx, fw), shift(y, h, pan[1], fy, fh)] }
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

    fn go(c: &Camera, p: Place) {
        c.set(p.zoom, p.pan);
    }

    #[test]
    fn fitting_shows_the_whole_rect_between_the_bars() {
        let c = camera();
        c.cover([60.0, 0.0, 80.0, 0.0]);
        let r = [-500.0, 200.0, 4000.0, 900.0];
        go(&c, c.fitted(r, 20.0, 1.0));
        let (a, b) = (on_screen(&c, [r[0], r[1]]), on_screen(&c, [r[0] + r[2], r[1] + r[3]]));
        assert!(a[0] >= 19.9 && a[1] >= 79.9 && b[0] <= 980.1 && b[1] <= 500.1, "{a:?} {b:?}");
    }

    #[test]
    fn revealing_moves_only_when_needed() {
        let c = camera();
        go(&c, c.revealed([300.0, 200.0, 100.0, 100.0], 1.0, 0.0));
        assert_eq!(c.pan.get(), [0.0, 0.0]);
        go(&c, c.revealed([2000.0, 200.0, 100.0, 100.0], 1.0, 0.0));
        let edge = on_screen(&c, [2100.0, 200.0]);
        assert!(edge[0] <= 1000.0 - 39.9 && c.pan.get()[1] == 0.0);
        // Wider than a phone: its start stays in view, and above the keyboard.
        let phone = Camera::default();
        phone.resize([360.0, 600.0]);
        phone.cover([60.0, 0.0, 80.0, 0.0]);
        go(&phone, phone.revealed([0.0, 900.0, 340.0, 100.0], 1.0, 200.0));
        let at = on_screen(&phone, [0.0, 900.0]);
        assert!(at[0] == 12.0 && at[1] >= 60.0 && at[1] + 100.0 <= 320.0, "{at:?}");
    }

    #[test]
    fn a_glide_ends_where_it_should_and_keeps_the_zoomed_point_still() {
        let c = camera();
        c.set(0.5, [40.0, 10.0]);
        let at = [300.0, 200.0];
        let world = [(at[0] - 40.0) / 0.5, (at[1] - 10.0) / 0.5];
        let to = c.zoomed(3.0, at);
        let glide = Glide::new(&c, to, 10.0);
        let mut now = 10.0;
        while glide.step(&c, now) {
            let p = on_screen(&c, world);
            assert!((p[0] - at[0]).abs() < 0.1 && (p[1] - at[1]).abs() < 0.1, "{p:?}");
            now += 1.0 / 60.0;
        }
        assert_eq!(c.place(), to);
        assert!(now < 10.4);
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
