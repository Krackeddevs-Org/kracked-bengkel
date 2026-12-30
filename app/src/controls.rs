//! Controls that several screens share.

use bengkel_kit::{icons, theme::*};
use rune::{Cursor, El, Icon, Tx, el, icon, row, text};
use rune_kit::{Kit, Select, SelectAppearance, SelectOption, SelectState};

use crate::state::State;

pub fn faded(e: El, on: bool) -> El {
    if on { e } else { e.opacity(0.4).disabled(true) }
}

pub fn small_heading(words: &str) -> El {
    text(words.to_string()).font(SMALL).color(muted()).role("heading").level(3)
}

/// A whole line to press: an icon and a name.
pub fn link_row(key: String, i: &'static Icon, name: &str) -> El {
    row().key(key).role("button").label(name.to_string()).focusable(true).w_full().h(44.0).px(10.0).gap(10.0)
        .items_center().radius(10.0).hover_fill(raised()).cursor(Cursor::Pointer).motion(SNAPPY).press_on_return()
        .child(icon(i, 18.0).color(ink_2()))
        .child(text(name.to_string()).font(WORDS).color(ink()).truncate().grow(1.0).min_w(0.0).shrink())
}

/// Something quiet to press, with an icon in front.
pub fn quiet(key: impl Into<String>, name: &str, i: &'static Icon) -> El {
    row().key(key.into()).role("button").label(name.to_string()).focusable(true).h(44.0).px(10.0).gap(8.0)
        .items_center().radius(10.0).hover_fill(raised()).cursor(Cursor::Pointer).motion(SNAPPY).press_on_return()
        .child(icon(i, 18.0).color(green())).child(text(name.to_string()).font(WORDS).color(ink_2()))
}

/// One of several, in a list that opens: `options` are what is kept, and what is shown for it.
#[expect(clippy::too_many_arguments)]
pub fn pick(
    s: &State, key: &str, label: &str, options: impl IntoIterator<Item = (String, String)>, now: &str,
    choose: impl Fn(&mut State, &str, &mut Tx) + Clone + 'static, k: &Kit, layer: &mut Vec<El>,
) -> El {
    let (closed, own) = (SelectState::default(), key.to_string());
    Select::options(key, options.into_iter().map(|(id, name)| SelectOption::new(id, name)))
        .appearance(SelectAppearance::Field).fill().label(label).current(Some(now)).max_height(320.0)
        .open_state(s.picks.get(key).unwrap_or(&closed), move |s: &mut State| s.picks.entry(own.clone()).or_default())
        .on_choose(choose)
        .build(k, layer)
        .border(1.0, line_2())
}

/// Something that is on or off: the whole line switches it.
pub fn switch(key: String, name: &str, on: bool) -> El {
    let knob = el().absolute(if on { 21.0 } else { 3.0 }, 3.0).size(18.0, 18.0).radius(9.0).motion(SNAPPY)
        .fill(if on { on_green() } else { ink_2() });
    let track = el().size(42.0, 24.0).radius(12.0).motion(SNAPPY).fill(if on { green() } else { bg() })
        .border(1.5, if on { green() } else { muted() }).child(knob);
    row().key(key).role("switch").label(name.to_string()).checked(on).focusable(true).w_full().h(44.0).gap(12.0)
        .items_center().radius(10.0).cursor(Cursor::Pointer).press_on_return()
        .child(text(name.to_string()).font(WORDS).color(ink()).truncate().grow(1.0).min_w(0.0).shrink()).child(track)
}

/// The icon a layout of a database has.
pub fn layout_icon(layout: bengkel_model::Layout) -> &'static Icon {
    use bengkel_model::Layout;
    match layout {
        Layout::Table => &icons::TABLE,
        Layout::List => &icons::ROWS,
        Layout::Board => &icons::COLUMNS,
        Layout::Calendar => &icons::CALENDAR,
    }
}
