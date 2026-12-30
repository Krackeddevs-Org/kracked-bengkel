//! Where the board is and how large it is drawn. Both are live values, so moving and zooming
//! never rebuild the cards. Getting somewhere else takes a moment: a [`Glide`] knows where it ends, and
//! a [`Chase`] runs after the wheel.

use std::cell::Cell;

use rune::{Live, LiveText};

pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 3.0;
/// From here on small words are words; farther away soft lines stand for them.
pub const READABLE: f32 = 0.6;

pub type Rect = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub zoom: f32,
    pub pan: [f32; 2],
}

/// On the way from one place to another. Moves that need no hand on the board take a moment, so
/// that it stays clear what went where.
#[derive(Clone, Copy, Debug)]
struct Glide {
    from: Place,
    to: Place,
    begun: f64,
}

/// Seconds.
pub const GLIDE: f64 = 0.3;

impl Glide {
    /// Moves the camera to where it should be `now`; false once it has arrived.
    fn step(&self, camera: &Camera, now: f64) -> bool {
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

/// After the wheel: every turn moves the goal, so that many small jumps become one smooth move.
#[derive(Clone, Copy, Debug)]
struct Chase {
    zoom: f32,
    /// The point on screen that stays where it is.
    at: [f32; 2],
    /// How far there still is to move, besides zooming.
    left: [f32; 2],
    seen: f64,
}

/// Seconds until about two thirds of the way are behind it.
const CATCH_UP: f64 = 0.065;

impl Chase {
    fn step(&mut self, camera: &Camera, now: f64) -> bool {
        // A frame that came late is no reason to jump.
        let since = (now - self.seen).clamp(0.0, 0.05);
        self.seen = now;
        let rest = (self.zoom / camera.zoom.get()).ln();
        if rest.abs() < 0.002 && self.left[0].hypot(self.left[1]) < 0.3 {
            camera.zoom_at(rest.exp(), self.at);
            camera.pan_by(self.left[0], self.left[1]);
            return false;
        }
        let part = 1.0 - (-since / CATCH_UP).exp() as f32;
        let [dx, dy] = self.left.map(|d| d * part);
        camera.zoom_at((rest * part).exp(), self.at);
        camera.pan_by(dx, dy);
        self.left = [self.left[0] - dx, self.left[1] - dy];
        true
    }
}

#[derive(Clone, Copy, Debug)]
enum Way {
    Glide(Glide),
    Chase(Chase),
}

pub struct Camera {
    pub pan: Live<[f32; 2]>,
    pub zoom: Live<f32>,
    pub percent: LiveText,
    /// Where the lamp hangs, on screen. It follows the hand.
    pub lamp: Live<[f32; 2]>,
    view: Cell<[f32; 2]>,
    /// The size everything was last laid out for.
    laid: Cell<[f32; 2]>,
    /// What the bars cover: top, right, bottom, left.
    edges: Cell<[f32; 4]>,
    held: Cell<[f32; 2]>,
    way: Cell<Option<Way>>,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pan: Live::new([0.0; 2]),
            zoom: Live::new(1.0),
            percent: LiveText::new("100%"),
            lamp: Live::new([0.0; 2]),
            view: Cell::new([0.0; 2]),
            laid: Cell::new([0.0; 2]),
            edges: Cell::new([0.0; 4]),
            held: Cell::new([0.0; 2]),
            way: Cell::new(None),
        }
    }
}

impl Camera {
    pub fn view(&self) -> [f32; 2] {
        self.view.get()
    }

    /// The window as it is now, before anything is laid out in it: what is open for writing has the
    /// right height at once, and the line with the cursor stays in sight when a keyboard comes.
    pub fn window(&self, size: [f32; 2]) {
        if self.laid.get() != [0.0; 2] {
            self.view.set(size);
        }
    }

    /// Records the board's size on screen, and gives the one before: 0 the first time, when nothing is placed yet.
    pub fn resize(&self, size: [f32; 2]) -> [f32; 2] {
        self.view.set(size);
        self.laid.replace(size)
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

    /// The point of the board that lies at `at` on screen.
    pub fn on_board(&self, at: [f32; 2]) -> [f32; 2] {
        let Place { zoom, pan } = self.place();
        [(at[0] - pan[0]) / zoom, (at[1] - pan[1]) / zoom]
    }

    /// The part of the board on screen, also under the bars.
    pub fn on_screen(&self) -> Rect {
        let ([w, h], zoom, [px, py]) = (self.view.get(), self.zoom.get(), self.pan.get());
        [-px / zoom, -py / zoom, w / zoom, h / zoom]
    }

    /// The part of the board on screen, between the bars.
    pub fn seen(&self) -> Rect {
        let ([x, y, w, h], Place { zoom, pan }) = (self.free([0.0; 4]), self.place());
        [(x - pan[0]) / zoom, (y - pan[1]) / zoom, w / zoom, h / zoom]
    }

    /// How tall the part is that no bar covers.
    pub fn room(&self) -> f32 {
        self.free([0.0; 4])[3]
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

    /// The zoom at which all of `rect` fits between the bars: the one there is wherever that will do.
    /// `None` when it would have to be too far away to be read.
    pub fn zoom_for(&self, [_, _, w, h]: Rect) -> Option<f32> {
        let ([_, _, fw, fh], zoom) = (self.free([0.0; 4]), self.zoom.get());
        if w * zoom <= fw && h * zoom <= fh {
            return Some(zoom);
        }
        let [_, _, fw, fh] = self.free([12.0; 4]);
        Some((fw / w).min(fh / h)).filter(|zoom| *zoom >= READABLE)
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

    // ---- Taking a moment ---------------------------------------------------------------------

    /// Goes to `to` from here on: [`Camera::travel`] takes it there.
    pub fn go(&self, to: Place, now: f64) {
        self.way.set(Some(Way::Glide(Glide { from: self.place(), to, begun: now })));
    }

    /// The wheel turned: `factor` closer to what is under `at`, and `by` to the side.
    pub fn turn(&self, factor: f32, by: [f32; 2], at: [f32; 2], now: f64) {
        if !(factor.is_finite() && factor > 0.0 && by[0].is_finite() && by[1].is_finite()) {
            return;
        }
        let mut chase = match self.way.get() {
            Some(Way::Chase(chase)) => chase,
            _ => Chase { zoom: self.zoom.get(), at, left: [0.0; 2], seen: now },
        };
        chase.zoom = (chase.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        chase.at = at;
        chase.left = [chase.left[0] + by[0], chase.left[1] + by[1]];
        self.way.set(Some(Way::Chase(chase)));
    }

    pub fn is_on_its_way(&self) -> bool {
        self.way.get().is_some()
    }

    /// One frame further; false once it is there.
    pub fn travel(&self, now: f64) -> bool {
        let (on, way) = match self.way.get() {
            Some(Way::Glide(glide)) => (glide.step(self, now), Way::Glide(glide)),
            Some(Way::Chase(mut chase)) => (chase.step(self, now), Way::Chase(chase)),
            None => return false,
        };
        self.way.set(on.then_some(way));
        on
    }

    /// There at once, for those who want nothing to move.
    pub fn arrive(&self) {
        match self.way.take() {
            Some(Way::Glide(Glide { to, .. })) => self.set(to.zoom, to.pan),
            Some(Way::Chase(chase)) => {
                self.zoom_at(chase.zoom / self.zoom.get(), chase.at);
                self.pan_by(chase.left[0], chase.left[1]);
            }
            None => {}
        }
    }

    /// Stays where it is now.
    pub fn stop(&self) {
        self.way.set(None);
    }

    pub fn hold(&self) {
        self.held.set(self.pan.get());
    }

    /// Follows a finger or the mouse that has travelled `dx`, `dy` since [`Camera::hold`].
    pub fn follow(&self, dx: f32, dy: f32) {
        let [x, y] = self.held.get();
        self.set(self.zoom.get(), [x + dx, y + dy]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera {
        let c = Camera::default();
        assert_eq!(c.resize([1000.0, 600.0]), [0.0; 2]);
        assert_eq!(c.resize([1000.0, 600.0]), [1000.0, 600.0]);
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
    fn what_doesnt_fit_is_seen_from_farther_away_but_not_too_far() {
        let c = camera();
        c.cover([76.0, 0.0, 148.0, 0.0]); // 376 are left between the bars
        assert_eq!(c.zoom_for([0.0, 0.0, 340.0, 376.0]), Some(1.0));
        let r = [0.0, 0.0, 340.0, 500.0];
        go(&c, c.revealed(r, c.zoom_for(r).unwrap(), 0.0));
        let (a, b) = (on_screen(&c, [r[0], r[1]]), on_screen(&c, [r[2], r[3]]));
        assert!(a[1] >= 87.9 && b[1] <= 440.1 && c.zoom.get() < 0.71, "{a:?} {b:?}");
        assert_eq!(c.zoom_for([0.0, 0.0, 340.0, 700.0]), None);
        // From far away already, it isn't brought closer.
        c.set(0.3, [0.0; 2]);
        assert_eq!(c.zoom_for([0.0, 0.0, 340.0, 700.0]), Some(0.3));
    }

    #[test]
    fn a_glide_ends_where_it_should_and_keeps_the_zoomed_point_still() {
        let c = camera();
        c.set(0.5, [40.0, 10.0]);
        let at = [300.0, 200.0];
        let world = [(at[0] - 40.0) / 0.5, (at[1] - 10.0) / 0.5];
        let to = c.zoomed(3.0, at);
        c.go(to, 10.0);
        let mut now = 10.0;
        while c.travel(now) {
            let p = on_screen(&c, world);
            assert!((p[0] - at[0]).abs() < 0.1 && (p[1] - at[1]).abs() < 0.1, "{p:?}");
            now += 1.0 / 60.0;
        }
        assert_eq!(c.place(), to);
        assert!(now < 10.4);
    }

    #[test]
    fn the_wheel_is_followed_smoothly_and_the_point_under_it_stays() {
        let c = camera();
        c.set(0.8, [130.0, -40.0]);
        let at = [420.0, 333.0];
        let world = [(at[0] - 130.0) / 0.8, (at[1] + 40.0) / 0.8];
        let (mut now, mut before) = (5.0, 0.8);
        // Three turns, one after the other, while it is still moving.
        for i in 0..90 {
            if i < 30 && i % 10 == 0 {
                c.turn(1.2, [0.0; 2], at, now);
            }
            now += 1.0 / 60.0;
            c.travel(now);
            let (zoom, p) = (c.zoom.get(), on_screen(&c, world));
            assert!(zoom >= before && zoom / before < 1.1, "{before} to {zoom}");
            assert!((p[0] - at[0]).abs() < 0.1 && (p[1] - at[1]).abs() < 0.1, "{p:?}");
            before = zoom;
        }
        assert!(!c.is_on_its_way() && (c.zoom.get() - 0.8 * 1.2f32.powi(3)).abs() < 0.001);
        // Sideways it covers the whole way, and with calm motion at once.
        let [x, y] = c.pan.get();
        c.turn(1.0, [300.0, 0.0], at, now);
        c.arrive();
        assert!((c.pan.get()[0] - x - 300.0).abs() < 0.1 && c.pan.get()[1] == y && !c.is_on_its_way());
        // It ends at the limits.
        c.turn(1000.0, [0.0; 2], at, now);
        c.arrive();
        assert_eq!(c.zoom.get(), MAX_ZOOM);
    }

    #[test]
    fn nonsense_is_ignored() {
        let c = camera();
        c.set(f32::NAN, [1.0, 1.0]);
        c.zoom_at(1.0, [f32::INFINITY, 0.0]);
        c.turn(f32::NAN, [0.0; 2], [1.0; 2], 0.0);
        c.turn(0.0, [0.0; 2], [1.0; 2], 0.0);
        assert!(!c.is_on_its_way());
        assert!(c.pan.get()[0].is_finite() && c.zoom.get() == 1.0);
    }
}
