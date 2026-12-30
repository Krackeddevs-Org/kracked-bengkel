//! Showing the board to others, one frame after the other. The screen is a window on the board: its form changes
//! from one frame's to the next one's, while the board glides by underneath.

use std::time::Duration;

use bengkel_kit::{icon_tool, icons, theme::*};
use bengkel_model::{Id, What};
use rune::{Color, El, Key, KeyEvent, LiveRegion, Phase, Shape, Tx, WakeKey, el, row, text};

use crate::camera::{GLIDE, MAX_ZOOM, Place, Rect};
use crate::device;
use crate::places::At;
use crate::state::State;

pub const STILL: WakeKey = WakeKey::new(7);
/// Seconds without a move of the hand until the bar goes away.
const LEAVE: f64 = 2.6;

pub struct Show {
    /// Which of the frames.
    pub at: usize,
    /// The window on screen when the last step began, and when that was.
    from: Rect,
    begun: f64,
    /// Where the board was before.
    before: Place,
    /// Until when the bar stays.
    until: f64,
    pub bar: bool,
    /// The browser gave it the whole screen.
    full: bool,
}

impl State {
    /// Begins with the frame `from`, or the first one.
    pub fn present(&mut self, from: Option<Id>, tx: &mut Tx) {
        let frames = self.board.desk().frames();
        if frames.is_empty() {
            return self.tell("Presenting goes from frame to frame. Draw a frame around what you want to show first.", false, tx);
        }
        self.go_to(At::Board, tx);
        self.finish(tx);
        self.take_tool(crate::draw::Tool::Select, tx);
        self.choose(Vec::new());
        (self.settings, self.told) = (false, None);
        let at = from.and_then(|id| frames.iter().position(|f| *f == id)).unwrap_or(0);
        let [w, h] = self.camera.view();
        self.show = Some(Show {
            at, from: [0.0, 0.0, w, h], begun: tx.clock(), before: self.camera.place(), until: 0.0, bar: true, full: false,
        });
        self.scene.whole = true;
        self.cover();
        tx.set_full_screen(true);
        self.show_frame(at, tx);
        self.show_bar(tx);
        tx.focus_when_shown("stage", false);
    }

    fn rect_shown(&self) -> Option<Rect> {
        let at = self.show.as_ref()?.at;
        let desk = self.board.desk();
        desk.frames().get(at).and_then(|id| desk.get(*id)).map(|i| i.rect())
    }

    /// The window on screen as it is now: on its way from the last one, or there.
    fn window(&self, now: f64) -> Rect {
        let (Some(show), Some(rect)) = (&self.show, self.rect_shown()) else { return [0.0; 4] };
        let Place { zoom, pan } = self.camera.fitted(rect, 0.0, MAX_ZOOM);
        let to = [rect[0] * zoom + pan[0], rect[1] * zoom + pan[1], rect[2] * zoom, rect[3] * zoom];
        let t = if device::calm() { 1.0 } else { ((now - show.begun) / GLIDE).clamp(0.0, 1.0) as f32 };
        let eased = 1.0 - (1.0 - t).powi(3);
        [0, 1, 2, 3].map(|i| show.from[i] + (to[i] - show.from[i]) * eased)
    }

    pub fn show_frame(&mut self, at: usize, tx: &mut Tx) {
        let now = tx.clock();
        let from = self.window(now);
        let desk = self.board.desk();
        let frames = desk.frames();
        let at = at.min(frames.len() - 1);
        let title = desk.get(frames[at]).map_or("", |i| i.title()).to_string();
        let Some(show) = &mut self.show else { return };
        (show.at, show.from, show.begun) = (at, from, now);
        if let Some(rect) = self.rect_shown() {
            self.go(self.camera.fitted(rect, 0.0, MAX_ZOOM), tx);
        }
        self.draw_window(now);
        tx.announce(format!("{title}. {} of {}", at + 1, frames.len()), LiveRegion::Polite);
    }

    /// Everything around the frame is dark.
    pub fn draw_window(&self, now: f64) {
        let [vw, vh] = self.camera.view();
        let [x, y, w, h] = self.window(now);
        let night = Color::srgb(0x08090B);
        self.draw.live.update(|shape: Shape| {
            [[0.0, 0.0, vw, y], [0.0, y + h, vw, vh - y - h], [0.0, y - 1.0, x, h + 2.0], [x + w, y - 1.0, vw - x - w, h + 2.0]].into_iter()
                .filter(|r| r[2] > 0.0 && r[3] > 0.0).fold(shape, |shape, r| shape.rounded_rect(r, 0.0, night))
        });
    }

    /// The window has another size, or the frames are others.
    pub fn fit_show(&mut self, tx: &mut Tx) {
        let frames = self.board.desk().frames().len();
        let left = self.show.as_ref().is_some_and(|s| s.full) && !self.full.get();
        if frames == 0 || left {
            return self.stop_show(tx);
        }
        let Some(show) = &mut self.show else { return };
        (show.at, show.begun) = (show.at.min(frames - 1), f64::MIN);
        show.full |= self.full.get();
        if let Some(rect) = self.rect_shown() {
            let to = self.camera.fitted(rect, 0.0, MAX_ZOOM);
            self.camera.stop();
            self.camera.set(to.zoom, to.pan);
        }
        self.scene.follow(&self.camera);
        self.draw_window(0.0);
        tx.instant();
    }

    pub fn step_show(&mut self, by: isize, tx: &mut Tx) {
        let Some(at) = self.show.as_ref().map(|s| s.at as isize + by) else { return };
        let of = self.board.desk().frames().len() as isize;
        if (0..of).contains(&at) {
            self.show_frame(at as usize, tx);
        } else if at >= of {
            self.show_bar(tx);
            tx.announce("That was the last one", LiveRegion::Polite);
        }
    }

    pub fn stop_show(&mut self, tx: &mut Tx) {
        let Some(show) = self.show.take() else { return };
        self.scene.whole = false;
        self.draw_live();
        self.cover();
        tx.set_full_screen(false);
        self.go(show.before, tx);
        tx.focus("board", false);
    }

    fn show_bar(&mut self, tx: &mut Tx) {
        let Some(show) = &mut self.show else { return };
        show.until = tx.clock() + LEAVE;
        show.bar = true;
        tx.wake_after_key(STILL, Duration::from_secs_f64(LEAVE));
    }

    /// True when the bar has gone.
    pub fn bar_leaves(&mut self, now: f64) -> bool {
        self.show.as_mut().is_some_and(|show| std::mem::replace(&mut show.bar, show.until > now) != show.bar)
    }

    pub fn show_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let last = self.board.desk().frames().len().saturating_sub(1);
        match &e.key {
            Key::Escape => self.stop_show(tx),
            Key::Right | Key::Down | Key::PageDown | Key::Enter => self.step_show(1, tx),
            Key::Text(t) if t == " " => self.step_show(1, tx),
            Key::Left | Key::Up | Key::PageUp | Key::Backspace => self.step_show(-1, tx),
            Key::Home => self.show_frame(0, tx),
            Key::End => self.show_frame(last, tx),
            Key::Tab => return false,
            // Nothing else may change the board behind it.
            _ => {}
        }
        true
    }
}

pub fn stage(s: &State) -> Option<El> {
    let show = s.show.as_ref()?;
    let of = s.board.desk().frames().len();
    let step = |key, name, i, by: isize, on: bool| {
        crate::controls::faded(icon_tool(key, name, i), on).on_press(move |s: &mut State, tx: &mut Tx| s.step_show(by, tx))
    };
    let bar = bengkel_kit::bar("show-bar", "Presenting").motion(SMOOTH).opacity(if show.bar { 1.0 } else { 0.0 })
        .child(step("show-back", "Back", &icons::LEFT, -1, show.at > 0))
        .child(text(format!("{} of {of}", show.at + 1)).font(NUMBER).color(ink()).px(8.0))
        .child(step("show-next", "Next", &icons::RIGHT, 1, show.at + 1 < of))
        .child(icon_tool("show-stop", "Stop presenting", &icons::CLOSE).on_press(State::stop_show));
    Some(el().key("stage").absolute(0.0, 0.0).w_full().h_full().role("group").label("Presentation").focusable(true)
        .on_pointer_move_local(|s: &mut State, _: rune::PointerEvent, tx: &mut Tx| {
            let there = s.show.as_ref().is_some_and(|show| show.bar);
            s.show_bar(tx);
            if there { tx.live_only() }
        })
        // A press goes on, a swipe goes either way.
        .on_drag(|s: &mut State, d, tx| {
            if d.phase != Phase::Up || d.cancelled() {
                return tx.live_only();
            }
            let back = d.dx > 40.0 && d.dx.abs() > d.dy.abs();
            if back { s.step_show(-1, tx) } else { s.step_show(1, tx) }
            if d.touch { s.show_bar(tx) }
        })
        .on_secondary_press_local(|s: &mut State, _, tx: &mut Tx| s.step_show(-1, tx))
        .child(row().pin(Some(0.0), None, Some(0.0), Some(20.0)).justify_center().child(bar)))
}

/// Whether there is anything to present.
pub fn can(s: &State) -> bool {
    s.board.desk().items.iter().any(|i| matches!(i.what, What::Frame { .. }))
}
