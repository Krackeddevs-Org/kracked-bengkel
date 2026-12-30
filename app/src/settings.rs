//! The panel beside the board where people choose how the app looks and how it is moved, and see how much room is used. The board stays in
//! sight, so every choice shows at once.

use bengkel_kit::{icon_tool, icons, theme::*};
use rune::{Cursor, El, Tx, col, el, row, text};

use crate::controls::switch;
use crate::hands::{self, Wheel};
use crate::looks;
use crate::places::At;
use crate::state::State;

/// How wide it is beside the board, and how much of a phone it takes from below.
pub const WIDE: f32 = 348.0;
pub const LOWER: f32 = 0.56;

impl State {
    pub fn show_settings(&mut self, on: bool, tx: &mut Tx) {
        if on {
            // On the board there is most to see of it.
            self.go_to(At::Board, tx);
            self.finish(tx);
            self.take_tool(crate::draw::Tool::Select, tx);
            self.choose(Vec::new());
            tx.focus_when_shown("settings-close", false);
        } else if self.settings {
            tx.focus("more-button", false);
        }
        self.settings = on;
        self.cover();
    }
}

fn heading(words: &'static str) -> El {
    text(words).font(CARD_TITLE).color(ink()).role("heading").level(3)
}

/// One of several ways, with what it means.
fn way(w: Wheel) -> El {
    let on = hands::wheel() == w;
    let dot = el().size(20.0, 20.0).radius(10.0).center().motion(SNAPPY).fill(bg())
        .border(if on { 6.0 } else { 1.5 }, if on { green() } else { muted() });
    row().key(format!("wheel-{}", w.name())).role("radio").label(w.name()).description(w.means()).checked(on).focusable(true)
        .w_full().min_h(56.0).px(12.0).py(9.0).gap(12.0).items_center().radius(12.0).motion(SNAPPY).cursor(Cursor::Pointer)
        .press_on_return().hover_fill(raised()).fill(if on { raised() } else { panel_2() })
        .border(1.0, if on { green() } else { line() })
        .on_press(move |_: &mut State| hands::choose_wheel(w))
        .child(dot)
        .child(col().grow(1.0).min_w(0.0).gap(2.0)
            .child(text(w.name()).font(CARD_TITLE).color(ink()))
            .child(text(w.means()).font(SMALL.lh(16.0)).color(ink_2()).wrap()))
}

pub fn panel_of(s: &State, phone: bool) -> El {
    let head = row().w_full().h(58.0).pl(18.0).pr(8.0).gap(8.0).items_center()
        .child(text("Look and controls").font(TITLE).color(ink()).role("heading").level(2).grow(1.0))
        .child(icon_tool("settings-close", "Close", &icons::CLOSE).on_press(|s: &mut State, tx: &mut Tx| s.show_settings(false, tx)));
    let looks = col().w_full().gap(10.0).child(heading("Look")).child(looks::tiles());
    let patterns = col().w_full().gap(10.0).child(heading("Pattern on the ground")).child(looks::patterns());
    let ways = col().key("wheel").role("radiogroup").label("What scrolling does").w_full().gap(8.0)
        .children(Wheel::ALL.map(way));
    let right = switch("right-drags".into(), "Hold it to drag the board", hands::right_drags())
        .on_press(|_: &mut State| hands::choose_right(!hands::right_drags()));
    let more = text("With this on, the left button draws a box around things to pick them up. A right click without moving opens the menu either way, and holding Space or the wheel drags the board too.")
        .font(SMALL.lh(17.0)).color(ink_2()).wrap();
    let mouse = col().w_full().gap(10.0).child(heading("Scrolling")).child(ways);
    let map = switch("map-shown".into(), "Small map in the corner", crate::map::shown())
        .on_press(|_: &mut State| crate::map::choose(!crate::map::shown()));
    let map = col().w_full().gap(4.0).child(heading("Map")).child(map)
        .child(text("Shown where there is room for it, on a laptop or a tablet.").font(SMALL.lh(17.0)).color(ink_2()).wrap());
    let button = col().w_full().gap(4.0).child(heading("Right button")).child(right).child(more);
    bengkel_kit::over(col().key("settings"), panel()).role("group").label("Look and controls").no_window_drag()
        .w_full().h_full().radius(RADIUS + 2.0).clip_rounded(RADIUS + 2.0)
        .transition(if phone { rune::Transition::offset(0.0, 24.0) } else { rune::Transition::offset(24.0, 0.0) })
        .on_escape(|s: &mut State, tx| s.show_settings(false, tx))
        .child(head)
        .child(col().key("settings-parts").w_full().grow(1.0).min_h(0.0).scroll(Default::default())
            .child(col().w_full().px(16.0).pt(2.0).pb(22.0).gap(22.0).children([looks, patterns, mouse, button, map, crate::pictures::room(s)])))
}
