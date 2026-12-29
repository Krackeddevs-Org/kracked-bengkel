//! KrackedDevs' look for Rune: colours, type, icons and controls, in one place.

#![forbid(unsafe_code)]

pub mod icons;
pub mod theme;

use rune::{Color, Cursor, El, Icon, Shadow, el, icon, row, text};
use rune_kit::{
    BySize, ButtonMetrics, CheckboxColors, FieldMetrics, Kit, PaletteFocus, PaletteSeed,
    PopupRowMetrics, Radius,
};

use theme::*;

/// rune-kit in our colours, corners and sizes. Controls are 44 points tall: a finger's width.
/// `with_touch_controls` makes the rest that tall too: closed pickers, rows, switches and boxes.
pub fn kit() -> Kit {
    let mut k = Kit::from_palette_focus(
        PaletteSeed { bg: bg(), fg: ink(), accent: green() },
        PaletteFocus::Custom(green_bright()),
    );
    k.c.layer_01 = panel_2();
    k.c.bg_button_neutral = raised();
    k.c.bg_contrast = green();
    k.c.text_contrast = on_green();
    k.c.icon_contrast = on_green();
    k.c.text_muted = ink_2();
    k.c.text_faint = muted();
    // Edges of an empty box or a switch that is off have to be seen: 3 to 1 or more.
    k.c.border_weak = muted().alpha(0.75);
    k.c.layer_03 = line_2();
    k.c.std_text = ink();
    k.radius = Radius { xs: 4.0, sm: 6.0, md: 10.0, lg: 12.0, xl: RADIUS };
    let size = |height, padding_x| ButtonMetrics { height, padding_x, radius: 10.0, icon: 18.0 };
    k.metrics.button = Some(BySize {
        mini: size(28.0, 10.0),
        small: size(36.0, 12.0),
        regular: size(44.0, 16.0),
        large: size(48.0, 18.0),
        extra_large: size(52.0, 20.0),
    });
    k.metrics.field = Some(FieldMetrics {
        height: 44.0,
        large_height: 48.0,
        padding_x: 12.0,
        focus_width: 2.0,
        ..FieldMetrics::kit(&k)
    });
    k.metrics.popup_row = Some(PopupRowMetrics { height: 44.0, ..PopupRowMetrics::kit(&k) });
    k.metrics.checkbox = Some(CheckboxColors {
        fill: green(),
        border: green(),
        mark: on_green(),
        size: 20.0,
        radius: 6.0,
        ..CheckboxColors::kit(&k)
    });
    k.motion.control = SNAPPY;
    k.motion.overlay = SNAPPY;
    k.with_fill_fields(true).with_touch_controls(true).legible_text()
}

/// The shadow under everything that lies on the board or floats above it.
pub fn lift(e: El) -> El {
    let shadow = Shadow { x: 0.0, y: 8.0, blur: 20.0, spread: -12.0, color: shade(), inset: false };
    e.box_shadow(shadow)
}

/// A label's word on its own tint.
pub fn chip(words: &str, color: Color) -> El {
    el().h(22.0).px(8.0).center().radius(6.0).fill(color.alpha(0.14))
        .child(text(words.to_string()).font(SMALL).color(color))
}

/// A button for a bar on the board: an icon, words, or both.
pub fn tool(key: &'static str, name: &'static str) -> El {
    row().key(key).role("button").label(name).focusable(true).h(44.0).min_w(44.0).px(12.0).gap(8.0)
        .items_center().justify_center().radius(10.0).fill(panel_2()).hover_fill(raised())
        .press_scale(0.96).motion(SNAPPY).cursor(Cursor::Pointer).press_on_return()
}

pub fn icon_tool(key: &'static str, name: &'static str, i: &'static Icon) -> El {
    tool(key, name).px(12.0).help(name).child(icon(i, 20.0).color(ink()))
}

/// The one button that matters most.
pub fn main_tool(key: &'static str, name: &'static str) -> El {
    tool(key, name).px(16.0).fill(green()).hover_fill(green_bright())
}

/// The surface of a bar that floats above the board. It keeps its own touches.
pub fn bar(key: &'static str, name: &'static str) -> El {
    lift(row().key(key).role("toolbar").label(name)).no_window_drag().padding(6.0).gap(4.0)
        .items_center().radius(RADIUS + 2.0).fill(panel()).border(1.0, line_2())
}
