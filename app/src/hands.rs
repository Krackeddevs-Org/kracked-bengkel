//! How a hand moves the board: what the wheel does, and whether the right mouse button drags. People choose, and the
//! choice stays in this browser like the look (`looks.rs`).

use std::cell::Cell;

use bengkel_model::Shelf;
use rune::{MagnifyEvent, PointerButton, WheelEvent};

use crate::camera::Camera;
use crate::device::{self, Device};

const WHEEL: &str = "kracked-bengkel.wheel";
const RIGHT: &str = "kracked-bengkel.right-button";
/// What is kept when the right button only opens the menu.
const MENU_ONLY: &str = "Menu";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wheel {
    /// A mouse wheel zooms, two fingers on a trackpad move.
    #[default]
    Auto,
    Zooms,
    Moves,
}

impl Wheel {
    pub const ALL: [Wheel; 3] = [Wheel::Auto, Wheel::Zooms, Wheel::Moves];

    /// What people see, and what is kept in the browser: never change these.
    pub fn name(self) -> &'static str {
        match self {
            Wheel::Auto => "Automatic",
            Wheel::Zooms => "Mouse",
            Wheel::Moves => "Trackpad",
        }
    }

    pub fn means(self) -> &'static str {
        match self {
            Wheel::Auto => "A mouse wheel zooms, two fingers on a trackpad move the board",
            Wheel::Zooms => "Scrolling always zooms",
            Wheel::Moves => "Scrolling moves the board, and zooms while you hold Ctrl or Cmd",
        }
    }
}

thread_local! {
    static HOW: Cell<(Wheel, bool)> = const { Cell::new((Wheel::Auto, true)) };
}

pub fn wheel() -> Wheel {
    HOW.get().0
}

/// Whether the board moves with the right mouse button held down.
pub fn right_drags() -> bool {
    HOW.get().1
}

/// Takes up what was chosen here before.
pub fn remember() {
    let kept = |name| Device::of("").get(name).ok().flatten().unwrap_or_default();
    let wheel = Wheel::ALL.into_iter().find(|w| w.name() == kept(WHEEL)).unwrap_or_default();
    HOW.set((wheel, kept(RIGHT) != MENU_ONLY));
}

/// A browser that keeps nothing still does as chosen, until the app closes.
pub fn choose_wheel(wheel: Wheel) {
    HOW.set((wheel, right_drags()));
    let _ = Device::of("").set(WHEEL, wheel.name());
}

pub fn choose_right(drags: bool) {
    HOW.set((wheel(), drags));
    let _ = Device::of("").set(RIGHT, if drags { "Drag" } else { MENU_ONLY });
}

/// The browser's names for both, so that other windows follow.
#[cfg_attr(not(target_arch = "wasm32"), expect(dead_code))]
pub const KEPT: [&str; 2] = [WHEEL, RIGHT];

/// The buttons that move the board, whatever lies under the pointer.
pub fn buttons() -> Vec<PointerButton> {
    let mut all = vec![PointerButton::Middle];
    all.extend(right_drags().then_some(PointerButton::Secondary));
    all
}

/// Closer by this much with every click of a wheel.
const STEP: f32 = 1.2;
/// How far one click of a wheel goes, in points, where a browser says no more than that.
const CLICK: f32 = 100.0;

/// The wheel turned over a board, or two fingers moved. It may still be on its way afterwards.
pub fn turned(camera: &Camera, e: &WheelEvent, now: f64) {
    let clicks = e.notch || e.ticks.is_some() || e.ticks_x.is_some();
    let zooms = !e.touch && !e.mods.shift && match wheel() {
        Wheel::Auto => clicks,
        Wheel::Zooms => true,
        Wheel::Moves => false,
    };
    let (at, sideways) = ([e.x, e.y], e.mods.shift && e.dx == 0.0);
    if zooms {
        let turns = e.ticks.unwrap_or(e.dy / CLICK);
        camera.turn(STEP.powf(turns), [e.dx, 0.0], at, now);
    } else {
        let by = if sideways { [e.dy, 0.0] } else { [e.dx, e.dy] };
        if !clicks {
            // Fingers move it themselves, and nothing runs after them.
            camera.stop();
            return camera.pan_by(by[0], by[1]);
        }
        camera.turn(1.0, by, at, now);
    }
    if device::calm() {
        camera.arrive();
    }
}

/// Two fingers came closer or went apart, or the wheel turned with Ctrl held.
pub fn pinched(camera: &Camera, e: &MagnifyEvent, now: f64) {
    match e.ticks {
        Some(ticks) => {
            camera.turn(STEP.powf(ticks), [0.0; 2], [e.x, e.y], now);
            if device::calm() {
                camera.arrive();
            }
        }
        None => {
            camera.stop();
            camera.zoom_at((1.0 + e.delta).max(0.01), [e.x, e.y]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_is_kept_and_nonsense_is_the_first_one() {
        rune::web::storage::enable_memory_store(true);
        Device::of("").remove(WHEEL);
        Device::of("").remove(RIGHT);
        remember();
        assert_eq!((wheel(), right_drags()), (Wheel::Auto, true));
        choose_wheel(Wheel::Moves);
        choose_right(false);
        HOW.set(Default::default());
        remember();
        assert_eq!((wheel(), right_drags()), (Wheel::Moves, false));
        assert_eq!(buttons(), [PointerButton::Middle]);
        choose_right(true);
        Device::of("").set(WHEEL, "Trackball").unwrap();
        remember();
        assert_eq!((wheel(), right_drags()), (Wheel::Auto, true));
    }
}
